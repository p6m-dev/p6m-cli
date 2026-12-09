//! Spec tests for spec/sign-in.allium r18-r27: `p6m login`, `p6m whoami` and
//! `p6m sso`. One test per acceptance example that can run offline, named after the clause. They
//! run the binary the way the pins do (see tests/common/mod.rs).
//!
//! Auth0 (auth.p6m.run), the platform's apps API (auth.p6m.dev), AWS SSO and EKS are reached over
//! the network at fixed addresses that nothing points elsewhere. So these examples are not tested
//! here: Login with a terminal (the device code sign-in), SsoAuth0's "auth0 clusters", SsoAws's
//! profiles per account and its EKS and vcluster entries, and the writing of per-organization and
//! per-application token folders (TokenFiles). The tokens used here are unsigned placeholders
//! whose claims p6m decodes without verifying, far from expiry so p6m never refreshes them.
//!
//! The Azure CLI is a tool on the PATH, so SsoAzure runs against a stub `az`.
#![cfg(unix)]
mod common;
use base64::Engine;
use common::*;
use serde_json::{json, Value};

/// config error_exit_status = 1, from context.allium (it was 0
/// through the import).
const ERROR_EXIT_STATUS: i32 = 1;

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::URL_SAFE_NO_PAD;
/// 2100-01-01T00:00:00Z.
const EXP: i64 = 4102444800;

fn jwt(claims: Value) -> String {
    format!(
        "{}.{}.spec-signature",
        B64.encode(br#"{"alg":"none","typ":"JWT"}"#),
        B64.encode(claims.to_string())
    )
}

fn claims() -> Value {
    json!({
        "exp": EXP,
        "email": "pin@example.com",
        "https://p6m.dev/v1/org": "acme",
        "https://p6m.dev/v1/orgs": {"org_123": "acme"},
        "https://p6m.dev/v1/permission": ["read:things", "write:things"],
        "https://p6m.dev/v1/roles": ["member"],
        "https://p6m.dev/v1/permission/login/kubernetes": "true",
    })
}

/// Saved tokens under `dir`, one raw value per file. Returns the ID token.
fn seed(s: &Sandbox, dir: &str, id: Value) -> String {
    let id = jwt(id);
    s.file(&format!("{dir}/ID_TOKEN"), &id);
    s.file(
        &format!("{dir}/ACCESS_TOKEN"),
        &jwt(json!({"exp": EXP, "scope": "openid email"})),
    );
    s.file(&format!("{dir}/REFRESH_TOKEN"), "spec-refresh");
    id
}

fn signed_in() -> Sandbox {
    let s = Sandbox::new();
    seed(&s, ".p6m/auth", claims());
    s
}

fn assert_error(r: &Run, message: &str) {
    assert_eq!(r.code, Some(ERROR_EXIT_STATUS), "{}", r.transcript());
    assert_eq!(
        r.stderr,
        format!("ERROR: {message}\n"),
        "{}",
        r.transcript()
    );
    assert_eq!(r.stdout, "");
}

// ---------------------------------------------------------------- TokenFiles

#[test]
fn token_files_one_raw_value_per_file() {
    let s = signed_in();
    // A distinct token for the organization, so the test can tell which folder was read.
    let mut c = claims();
    c["nonce"] = json!("org");
    let id_for_org = seed(&s, ".p6m/auth/org_123", c);
    let r = s.run(&["whoami"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    for f in ["ACCESS_TOKEN", "ID_TOKEN", "REFRESH_TOKEN", "CLIENT_ID"] {
        let v = s.read(&format!(".p6m/auth/{f}"));
        assert!(
            !v.is_empty() && !v.contains('\n') && !v.starts_with('"') && !v.starts_with('{'),
            "{}",
            format!("{f} is one raw value: {v:?}")
        );
    }
    // The organization's folder below it holds that organization's tokens.
    let r = s.run(&["whoami", "--org", "acme", "--output", "k8s-auth"]);
    let cred: Value =
        serde_json::from_str(r.stdout.trim()).unwrap_or_else(|e| panic!("{e}: {}", r.transcript()));
    assert_eq!(
        cred["status"]["token"],
        json!(id_for_org),
        "read from ~/.p6m/auth/org_123"
    );
}

// ---------------------------------------------------------------- Login

#[test]
fn login_no_terminal() {
    let s = signed_in();
    assert_error(
        &s.run(&["login"]),
        "Please re-run `p6m login`: Please run `<p6m> login` in an interactive session.",
    );
    for f in ["ACCESS_TOKEN", "ID_TOKEN", "REFRESH_TOKEN"] {
        assert!(
            !s.exists(&format!(".p6m/auth/{f}")),
            "{}",
            format!("the saved {f} is cleared")
        );
    }
}

// ---------------------------------------------------------------- Whoami

#[test]
fn whoami_who_am_i() {
    let s = signed_in();
    let r = s.run(&["whoami"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    assert_eq!(
        r.stdout,
        "Email: pin@example.com\nOrganization: acme\nPermissions: read:things, write:things\n"
    );

    let s = Sandbox::new();
    seed(
        &s,
        ".p6m/auth",
        json!({"exp": EXP, "email": "pin@example.com"}),
    );
    assert_eq!(
        s.run(&["whoami"]).stdout,
        "Email: pin@example.com\n",
        "no organization claim"
    );

    let s = Sandbox::new();
    seed(
        &s,
        ".p6m/auth",
        json!({"exp": EXP, "email": "pin@example.com", "https://p6m.dev/v1/org": "acme"}),
    );
    assert!(
        s.run(&["whoami"]).stdout.ends_with("Permissions: None\n"),
        "no permissions"
    );
}

#[test]
fn whoami_a_kubernetes_credential() {
    let s = signed_in();
    let id = seed(&s, ".p6m/auth/org_123", claims());
    let r = s.run(&["whoami", "--org", "acme", "--output", "k8s-auth"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    assert_eq!(r.stdout.lines().count(), 1, "one line: {}", r.stdout);
    let cred: Value = serde_json::from_str(r.stdout.trim()).unwrap();
    assert_eq!(cred["kind"], "ExecCredential");
    assert_eq!(cred["apiVersion"], "client.authentication.k8s.io/v1beta1");
    assert_eq!(cred["spec"]["interactive"], false);
    assert_eq!(cred["status"]["token"], json!(id));
    assert_eq!(
        cred["status"]["expirationTimestamp"],
        "2100-01-01T00:00:00Z"
    );
}

#[test]
fn whoami_k8s_auth_without_org() {
    let s = signed_in();
    assert_error(
        &s.run(&["whoami", "--output", "k8s-auth"]),
        "--org is a required for --output k8s-auth",
    );
}

#[test]
fn whoami_an_organization_the_token_doesnt_name() {
    let s = signed_in();
    assert_error(
        &s.run(&["whoami", "--org", "globex"]),
        "Unknown organizatization: missing desired organization in access token claims",
    );
}

// ---------------------------------------------------------------- WhoamiApplication

#[test]
fn whoami_application_kuberlr() {
    // With KUBERLR_RESOLVING_VERSION set, the application sign-in (a call to the apps API) is
    // skipped, so this runs offline and prints the credential.
    let mut s = signed_in();
    let id = seed(&s, ".p6m/auth/org_123", claims());
    s.env("KUBERLR_RESOLVING_VERSION", "1");
    let r = s.run(&[
        "whoami", "--org", "acme", "--output", "k8s-auth", "--auth", "app123",
    ]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    assert_eq!(r.stderr, "");
    let cred: Value =
        serde_json::from_str(r.stdout.trim()).unwrap_or_else(|e| panic!("{e}: {}", r.transcript()));
    assert_eq!(cred["status"]["token"], json!(id));
    assert!(
        !s.exists(".p6m/auth/org_123/app_app123"),
        "no application sign-in"
    );
}

// ---------------------------------------------------------------- SignInNeedsTerminal

#[test]
fn sign_in_needs_terminal() {
    let msg = "Please run `<p6m> whoami` in an interactive session.";
    // No saved tokens.
    let s = Sandbox::new();
    assert_error(&s.run(&["whoami"]), msg);
    // Tokens that can't be refreshed: expired, with no refresh token.
    let s = Sandbox::new();
    let mut c = claims();
    c["exp"] = json!(1_000_000_000);
    seed(&s, ".p6m/auth", c);
    std::fs::remove_file(s.home.join(".p6m/auth/REFRESH_TOKEN")).unwrap();
    assert_error(&s.run(&["whoami"]), msg);
}

// ---------------------------------------------------------------- SsoAuth0

#[test]
fn sso_auth0_sso_alone() {
    // Without saved tokens and a terminal, both stop at the sign-in. sso alone does what
    // sso auth0 does, and never touches AWS or Azure.
    let s = Sandbox::new();
    s.stub(
        "az",
        &format!("touch {}/az-was-run; echo '[]'", s.home.display()),
    );
    s.stub("aws", &format!("touch {}/aws-was-run", s.home.display()));
    let alone = s.run(&["sso"]);
    let auth0 = s.run(&["sso", "auth0"]);
    assert_eq!(
        alone.code,
        Some(ERROR_EXIT_STATUS),
        "{}",
        alone.transcript()
    );
    assert!(
        alone.stderr.starts_with("ERROR: ") && alone.stderr.contains("interactive session"),
        "{}",
        alone.stderr
    );
    assert!(
        auth0.stderr.starts_with("ERROR: ") && auth0.stderr.contains("interactive session"),
        "{}",
        auth0.stderr
    );
    assert!(
        s.home.join(".kube").is_dir(),
        "the kube folder is created first"
    );
    assert!(!s.exists(".aws/config"), "nothing for AWS");
    assert!(
        !s.exists("az-was-run") && !s.exists("aws-was-run"),
        "nothing for Azure or AWS"
    );
}

#[test]
fn sso_auth0_sso_alone_error_lacks_the_auth0_prefix() {
    // r46, example "sso alone": on failure plain sso prints "ERROR: <cause>", where sso auth0
    // prints "ERROR: Unable to SSO using Auth0: <cause>". Here the cause is the sign-in that
    // can't run without saved tokens or a terminal; each command names itself in it.
    let s = Sandbox::new();
    let cause = |cmd: &str| {
        format!("Please re-run `p6m login`: Please run `<p6m> {cmd}` in an interactive session.")
    };
    assert_error(&s.run(&["sso"]), &cause("sso"));
    assert_error(
        &s.run(&["sso", "auth0"]),
        &format!("Unable to SSO using Auth0: {}", cause("sso auth0")),
    );
}

// ---------------------------------------------------------------- SsoAwsRefuses

#[test]
fn sso_aws_refuses_with_aws_variables_set() {
    for var in [
        "AWS_PROFILE",
        "AWS_ACCESS_KEY_ID",
        "AWS_SECRET_ACCESS_KEY",
        "AWS_SESSION_TOKEN",
    ] {
        let mut s = Sandbox::new();
        s.file(".aws/config", "[profile mine]\n");
        s.env(var, "spec");
        let r = s.run(&["sso", "aws"]);
        assert_eq!(r.code, Some(ERROR_EXIT_STATUS), "{var}: {}", r.transcript());
        assert!(
            // The message names the variable that is set (the example shows AWS_PROFILE's).
            r.stderr.starts_with(&format!(
                "ERROR: {var} must be unset for this to work correctly."
            )),
            "{var}: {}",
            r.stderr
        );
        assert!(
            r.stderr.contains(&format!("unset {var}")),
            "{var}: the unset command: {}",
            r.stderr
        );
        assert_eq!(
            s.read(".aws/config"),
            "[profile mine]\n",
            "{}",
            format!("{var}: nothing is written")
        );
        assert!(!s.exists(".kube/config"), "{}", format!("{var}"));
    }
}

// ---------------------------------------------------------------- SsoAws

#[test]
fn sso_aws_no_sso_token() {
    use sha1::{Digest, Sha1};
    let expired = Sandbox::new();
    let cache = format!(".aws/sso/cache/{}.json", hex::encode(Sha1::digest(b"p6m")));
    expired.file(
        &cache,
        r#"{"startUrl":"https://ybor.awsapps.com/start#","region":"us-east-2","accessToken":"spec","expiresAt":"2001-01-01T00:00:00Z"}"#,
    );
    for s in [Sandbox::new(), expired] {
        s.file(".aws/config", "[profile mine]\nregion = eu-west-1\n");
        let r = s.run(&["sso", "aws"]);
        assert_eq!(r.code, Some(ERROR_EXIT_STATUS), "{}", r.transcript());
        assert!(r.stderr.starts_with("ERROR: "), "{}", r.stderr);
        assert!(
            r.stderr.contains("aws sso login --sso-session p6m"),
            "{}",
            r.stderr
        );
        let config = s.read(".aws/config");
        assert!(
            !config.contains("profile mine"),
            "{}",
            format!("replaced whole: {config}")
        );
        assert!(
            config.contains("[sso-session p6m]"),
            "{}",
            format!("{config}")
        );
    }
}

// ---------------------------------------------------------------- SsoAwsConfigUnwritable

// SsoAwsConfigUnwritable, example "~/.aws/config can't be written": with none of the AWS
// variables set and a folder where ~/.aws/config should be, p6m sso aws reports an ERROR line,
// exits with error_exit_status and adds no cluster.
#[test]
fn sso_aws_config_unwritable_reports_an_error() {
    let s = Sandbox::new();
    s.dir(".aws/config");
    let r = s.run(&["sso", "aws"]);
    assert!(
        !r.stderr.contains("panicked"),
        "no panic: {}",
        r.transcript()
    );
    assert_eq!(r.code, Some(ERROR_EXIT_STATUS), "{}", r.transcript());
    assert_eq!(
        r.stderr
            .lines()
            .filter(|l| l.starts_with("ERROR: "))
            .count(),
        1,
        "one ERROR line: {}",
        r.transcript()
    );
    assert!(
        s.home.join(".aws/config").is_dir(),
        "the folder is left as it was"
    );
    assert!(!s.exists(".kube/config"), "no cluster is added");
}

// ---------------------------------------------------------------- SsoAzure

/// A stub `az` that logs each call to ~/az.log and answers like the real CLI: two accounts,
/// one cluster in sub-1 and two in sub-2.
fn az_stub(s: &Sandbox) {
    s.stub(
        "az",
        &format!(
            r#"echo "$*" >> {log}
case "$1 $2" in
  "account list") echo '[{{"id":"sub-1","name":"One","state":"Enabled"}},{{"id":"sub-2","name":"Two","state":"Enabled"}}]' ;;
  "account get-access-token") echo '{{"accessToken":"t","expiresOn":"2100-01-01 00:00:00.000000","subscription":"x","tenant":"y","tokenType":"Bearer"}}' ;;
  "aks list")
    case "$*" in
      *sub-1*) echo '[{{"ClusterName":"aks-a","ResourceGroup":"rg-1"}}]' ;;
      *) echo '[{{"ClusterName":"aks-b","ResourceGroup":"rg-2"}},{{"ClusterName":"aks-c","ResourceGroup":"rg-2"}}]' ;;
    esac ;;
  "aks get-credentials") ;;
esac"#,
            log = s.home.join("az.log").display()
        ),
    );
}

#[test]
fn sso_azure_adds_every_accounts_clusters() {
    let s = Sandbox::new();
    az_stub(&s);
    let r = s.run(&["sso", "azure"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    let log = s.read("az.log");
    let creds: Vec<&str> = log
        .lines()
        .filter(|l| l.starts_with("aks get-credentials"))
        .collect();
    assert_eq!(creds.len(), 3, "{}", format!("{log}"));
    for (cluster, group, sub) in [
        ("aks-a", "rg-1", "sub-1"),
        ("aks-b", "rg-2", "sub-2"),
        ("aks-c", "rg-2", "sub-2"),
    ] {
        assert!(
            creds
                .iter()
                .any(|l| l.contains(&format!("--name {cluster} "))
                    && l.contains(&format!("--resource-group {group} "))
                    && l.contains(&format!("--subscription {sub}"))),
            "{}",
            format!("{cluster} is added to ~/.kube/config: {log}")
        );
    }
}

#[test]
fn sso_azure_no_az_or_no_accounts() {
    let none = Sandbox::new();
    let empty = Sandbox::new();
    empty.stub("az", "echo '[]'");
    for s in [none, empty] {
        let r = s.run(&["sso", "azure"]);
        assert_eq!(r.code, Some(0), "{}", r.transcript());
        assert!(r.stderr.starts_with("WARN: "), "{}", r.stderr);
        assert!(r.stderr.contains("az login"), "{}", r.stderr);
        assert_eq!(r.stdout, "");
    }
}
