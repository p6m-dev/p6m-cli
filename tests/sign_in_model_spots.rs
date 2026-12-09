//! Model tests for models/sign_in.qnt r2-r10, r11-r13 (task 78) and
//! r14-r15 (task 79), instance `decided`.
//!
//! These are SPOTs, not a generated-trace replay. The model's actions draw what Auth0, the
//! platform's apps API and AWS SSO answer (ExtIn), and p6m reaches those at fixed addresses
//! that nothing points elsewhere. So a generated trace would mostly ask for answers no test can
//! arrange, and p6m has no `view()` to compare with the model's state. Instead, each `run` of
//! `decided` that can happen offline is played here against the binary, checking the state the
//! run asserts, read back from disk: the token folders under ~/.p6m/auth, ~/.kube, ~/.aws/config.
//!
//! The model's state maps to disk like this. tokens: a folder is "fresh" when it holds tokens
//! whose exp is in 2100, "stale" when exp has passed, "absent" when it has no ID_TOKEN. The
//! top folder is ~/.p6m/auth, organization acme's is ~/.p6m/auth/org_123 (acme's id in the
//! claims), application app123's is org_123/app_app123. kubeDir: ~/.kube is a directory.
//! kube: ~/.kube/config. awsConfig "user": ~/.aws/config is still the developer's; "p6m-empty":
//! it holds [sso-session p6m] and no profile. out.stderr: the model's parts joined by ": ".
//! terminal false: stdin isn't a terminal (the harness gives /dev/null). out.exit: ERROR_EXIT 1 on
//! an error and OK_EXIT 0 otherwise (models r17 ASSUME-9 and ExitStatus: exit = if ok 0 else
//! ERROR_EXIT).
//!
//! Runs played here: loginNoTerminalTest, loginOrgFirstRefusedTest, whoamiTest,
//! whoamiK8sNoOrgTest, whoamiUnknownOrgTest, kuberlrTest, signInNeedsTerminalTest,
//! ssoAwsRefusesTest, ssoAwsNoTokenTest, ssoAzureTest, ssoAzureNoAzTest; from r11-r13,
//! ssoNoTerminalTest and ssoAwsRefusesKeyTest, and SsoAwsRefuses over every set of AWS_VARS
//! (awsVars is now a set; the error names the first set one in AWS_VARS order); from r14-r15,
//! ssoAuth0NoTerminalTest, with plain sso's side of the same branch of ssoAuth0Body (no saved
//! tokens, no terminal). `expire` is played by seeding a past exp.
//!
//! Not played, because each needs an outside answer: tokensOnDiskTest, loginTest and
//! loginRefreshTest (Auth0 device code or refresh), whoamiK8sTest (the organization folder
//! starts absent, so it signs in), whoamiFallbackTest, whoamiAppTest (the apps API),
//! ssoAloneTest and ssoAuth0ReplacesTest (the apps API), ssoAwsTest (a valid AWS SSO token).
//! r11-r13's lastRefresh clause (login -r touches only its folder) needs Auth0's refresh too.
#![cfg(unix)]
mod common;
use base64::Engine;
use common::*;
use serde_json::{json, Value};

/// ERROR_EXIT in `decided`: context/config.error_exit_status, 1 since the fixes.
const ERROR_EXIT: i32 = 1;
/// The exit status of a run that reports no error.
const OK_EXIT: i32 = 0;

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::URL_SAFE_NO_PAD;
/// 2100-01-01T00:00:00Z: a fresh folder.
const FRESH: i64 = 4102444800;
/// 2001-09-09: a stale folder (the model's `expire`).
const STALE: i64 = 1_000_000_000;

const TOP: &str = ".p6m/auth";
const ACME: &str = ".p6m/auth/org_123";
const ACME_APP: &str = ".p6m/auth/org_123/app_app123";

fn jwt(claims: Value) -> String {
    format!(
        "{}.{}.spec-signature",
        B64.encode(br#"{"alg":"none","typ":"JWT"}"#),
        B64.encode(claims.to_string())
    )
}

/// rootOrgs = {acme}: the top token's claims name acme only.
fn claims(exp: i64) -> Value {
    json!({
        "exp": exp,
        "email": "spot@example.com",
        "https://p6m.dev/v1/org": "acme",
        "https://p6m.dev/v1/orgs": {"org_123": "acme"},
        "https://p6m.dev/v1/permission": ["read:things"],
        "https://p6m.dev/v1/roles": ["member"],
        "https://p6m.dev/v1/permission/login/kubernetes": "true",
    })
}

/// Sets folder `dir` to "fresh" or "stale".
fn seed(s: &Sandbox, dir: &str, exp: i64) {
    s.file(&format!("{dir}/ID_TOKEN"), &jwt(claims(exp)));
    s.file(
        &format!("{dir}/ACCESS_TOKEN"),
        &jwt(json!({"exp": exp, "scope": "openid email"})),
    );
    s.file(&format!("{dir}/REFRESH_TOKEN"), "spot-refresh");
}

/// A folder's state as the model sees it.
fn state(s: &Sandbox, dir: &str) -> &'static str {
    if !s.exists(&format!("{dir}/ID_TOKEN")) {
        return "absent";
    }
    let id = s.read(&format!("{dir}/ID_TOKEN"));
    let payload = id
        .split('.')
        .nth(1)
        .unwrap_or_else(|| panic!("{dir}/ID_TOKEN isn't a JWT: {id}"));
    let c: Value = serde_json::from_slice(&B64.decode(payload).unwrap()).unwrap();
    if c["exp"].as_i64().unwrap() > FRESH - 1 {
        "fresh"
    } else {
        "stale"
    }
}

/// The token files' contents, to show `tokens == tokensBefore` byte for byte.
fn token_bytes(s: &Sandbox) -> Vec<(String, Option<String>)> {
    let mut v = vec![];
    for dir in [TOP, ACME, ACME_APP] {
        for f in ["ID_TOKEN", "ACCESS_TOKEN", "REFRESH_TOKEN"] {
            let rel = format!("{dir}/{f}");
            let content = if s.exists(&rel) {
                Some(s.read(&rel))
            } else {
                None
            };
            v.push((rel, content));
        }
    }
    v
}

fn assert_stderr(r: &Run, parts: &[&str]) {
    assert_eq!(r.code, Some(ERROR_EXIT), "{}", r.transcript());
    assert_eq!(
        r.stderr,
        format!("{}\n", parts.join(": ")),
        "{}",
        r.transcript()
    );
    assert_eq!(r.stdout, "", "{}", r.transcript());
}

// ---------------------------------------------------------------- Login

#[test]
fn login_no_terminal_test_spot() {
    // initWith(SCOPES.mapBy(_ => "fresh")), login("", false, terminal: false)
    let s = Sandbox::new();
    for dir in [TOP, ACME, ACME_APP] {
        seed(&s, dir, FRESH);
    }
    let r = s.run(&["login"]);
    assert_stderr(
        &r,
        &[
            "ERROR: Please re-run `p6m login`",
            "Please run `<p6m> login` in an interactive session.",
        ],
    );
    // tokens == NO_TOKENS: the top folder and every folder below it.
    for dir in [TOP, ACME, ACME_APP] {
        assert_eq!(state(&s, dir), "absent", "{dir} is cleared");
    }
}

#[test]
fn login_org_first_refused_test_spot() {
    // initWith(NO_TOKENS), login("acme", false, NO_EXT): refused before any token changes.
    // The refusal is printed alone, with no "Please re-run" (models r15, after finding #249).
    let s = Sandbox::new();
    let r = s.run(&["login", "--org", "acme"]);
    assert_stderr(
        &r,
        &["ERROR: Please run `p6m login` before acquiring an organization token."],
    );
    for dir in [TOP, ACME] {
        assert_eq!(state(&s, dir), "absent", "{dir}: no token written");
    }
}

// ---------------------------------------------------------------- Whoami

#[test]
fn whoami_test_spot() {
    // top fresh; whoami("default"): one line of output, tokens unchanged.
    let s = Sandbox::new();
    seed(&s, TOP, FRESH);
    let before = token_bytes(&s);
    let r = s.run(&["whoami"]);
    assert_eq!(r.code, Some(OK_EXIT), "{}", r.transcript());
    assert_eq!(r.stderr, "", "{}", r.transcript());
    assert!(!r.stdout.is_empty(), "{}", r.transcript());
    assert_eq!(token_bytes(&s), before, "tokens == tokensBefore");
}

#[test]
fn whoami_k8s_no_org_test_spot() {
    let s = Sandbox::new();
    seed(&s, TOP, FRESH);
    let before = token_bytes(&s);
    let r = s.run(&["whoami", "--output", "k8s-auth"]);
    assert_stderr(&r, &["ERROR", "--org is a required for --output k8s-auth"]);
    assert_eq!(token_bytes(&s), before);
}

#[test]
fn whoami_unknown_org_test_spot() {
    // rootOrgs = {acme}; --org globex changes nothing and starts no sign-in.
    let s = Sandbox::new();
    seed(&s, TOP, FRESH);
    let before = token_bytes(&s);
    let r = s.run(&["whoami", "--org", "globex"]);
    assert_stderr(
        &r,
        &[
            "ERROR",
            "Unknown organizatization: missing desired organization in access token claims",
        ],
    );
    assert_eq!(token_bytes(&s), before, "tokens == tokensBefore");
    assert_eq!(state(&s, ".p6m/auth/org_globex"), "absent");
}

// ---------------------------------------------------------------- WhoamiApplication

#[test]
fn kuberlr_test_spot() {
    // top and acme fresh; whoami("k8s_auth", "acme", "app123", kuberlr): no apps call, the
    // application folder stays absent, one line of output.
    let mut s = Sandbox::new();
    seed(&s, TOP, FRESH);
    seed(&s, ACME, FRESH);
    s.env("KUBERLR_RESOLVING_VERSION", "1");
    let before = token_bytes(&s);
    let r = s.run(&[
        "whoami", "--org", "acme", "--output", "k8s-auth", "--auth", "app123",
    ]);
    assert_eq!(r.code, Some(OK_EXIT), "{}", r.transcript());
    assert_eq!(r.stderr, "", "{}", r.transcript());
    assert_eq!(r.stdout.lines().count(), 1, "{}", r.transcript());
    assert_eq!(state(&s, ACME_APP), "absent");
    assert_eq!(token_bytes(&s), before);
}

// ---------------------------------------------------------------- SignInNeedsTerminal

#[test]
fn sign_in_needs_terminal_test_spot() {
    // top stale (expire), refreshOk false, no terminal: the error, no device code, and the
    // fallback sign-in clears the top folder (ASSUME-3). The refresh fails offline because
    // there is no refresh token to send.
    let s = Sandbox::new();
    seed(&s, TOP, STALE);
    std::fs::remove_file(s.home.join(TOP).join("REFRESH_TOKEN")).unwrap();
    assert_eq!(state(&s, TOP), "stale");
    let r = s.run(&["whoami"]);
    assert_stderr(
        &r,
        &[
            "ERROR",
            "Please run `<p6m> whoami` in an interactive session.",
        ],
    );
    assert_eq!(
        state(&s, TOP),
        "absent",
        "the fallback cleared the top folder"
    );
}

// ---------------------------------------------------------------- SsoAuth0

#[test]
fn sso_auth0_cannot_sign_in_spot() {
    // ssoAuth0Body's first branch: no tokens, no terminal. ~/.kube is created, ~/.aws/config
    // and the kubeconfig are untouched. The sso auth0 half is ssoAuth0NoTerminalTest (models
    // r15): only sso auth0 leads with "Unable to SSO using Auth0" (ssoPrefix), and each command
    // names itself in the no-terminal text (errText, cmdWord).
    let plain =
        "ERROR: Please re-run `p6m login`: Please run `<p6m> sso` in an interactive session.";
    let auth0 = "ERROR: Unable to SSO using Auth0: Please re-run `p6m login`: \
                 Please run `<p6m> sso auth0` in an interactive session.";
    for (args, message) in [(&["sso"][..], plain), (&["sso", "auth0"], auth0)] {
        let s = Sandbox::new();
        s.file(".aws/config", "[profile mine]\n");
        s.file(".kube/config", "user-kubeconfig\n");
        let r = s.run(args);
        assert_stderr(&r, &[message]);
        assert!(s.home.join(".kube").is_dir(), "{:?}: kubeDir", args);
        assert_eq!(
            s.read(".aws/config"),
            "[profile mine]\n",
            "{args:?}: awsConfig == awsBefore"
        );
        assert_eq!(
            s.read(".kube/config"),
            "user-kubeconfig\n",
            "{args:?}: kube == kubeBefore"
        );
        assert_eq!(state(&s, TOP), "absent", "{args:?}");
    }
}

#[test]
fn sso_no_terminal_test_spot() {
    // r13 ssoNoTerminalTest: top stale, refreshOk false, no terminal, kubeApps {app123};
    // ssoAuth0("sso"). It fails with no device code and no apps call, and keeps the stale
    // folder: sso auth0 has no clearing fallback (ASSUME-3). kube unchanged, kubeDir true.
    // The model's stderr is ["ERROR", "Unable to SSO using Auth0", "Please re-run `p6m login`",
    // "Please run `<p6m> sso` in an interactive session."]; the code (which wins during the
    // import) drops "Unable to SSO using Auth0" for plain sso, as in sso_auth0_cannot_sign_in_spot
    // (finding #249). The refresh fails offline because there is no refresh token to send.
    let s = Sandbox::new();
    seed(&s, TOP, STALE);
    std::fs::remove_file(s.home.join(TOP).join("REFRESH_TOKEN")).unwrap();
    assert_eq!(state(&s, TOP), "stale");
    s.file(".kube/config", "user-kubeconfig\n");
    let r = s.run(&["sso"]);
    assert_stderr(
        &r,
        &[
            "ERROR: Please re-run `p6m login`",
            "Please run `<p6m> sso` in an interactive session.",
        ],
    );
    assert_eq!(
        state(&s, TOP),
        "stale",
        "tokens.get(TOP) == \"stale\": no clearing fallback"
    );
    assert_eq!(
        s.read(".kube/config"),
        "user-kubeconfig\n",
        "kube == NOKUBE (unchanged)"
    );
    assert!(s.home.join(".kube").is_dir(), "kubeDir");
}

// ---------------------------------------------------------------- SsoAwsRefuses, SsoAws

/// AWS_VARS, in the order sso aws checks them.
const AWS_VARS: [&str; 4] = [
    "AWS_PROFILE",
    "AWS_ACCESS_KEY_ID",
    "AWS_SECRET_ACCESS_KEY",
    "AWS_SESSION_TOKEN",
];

/// `sso aws` with `set` in the environment refuses, naming `named` and nothing else, and writes
/// nothing (awsConfig == awsBefore, kube == kubeBefore). The model's message lines are
/// "<VAR> must be unset for this to work correctly." and "unset <VAR>"; the code puts "Try this
/// in your current terminal session:" between them (reviewer's note #255).
fn assert_aws_refuses(set: &[&str], named: &str) {
    let mut s = Sandbox::new();
    s.file(".aws/config", "[profile mine]\n");
    for v in set {
        s.env(v, "spot");
    }
    let r = s.run(&["sso", "aws"]);
    let at = format!("{set:?}");
    assert_eq!(r.code, Some(ERROR_EXIT), "{at}: {}", r.transcript());
    assert_eq!(r.stdout, "", "{at}: {}", r.transcript());
    assert!(
        r.stderr.starts_with(&format!(
            "ERROR: {named} must be unset for this to work correctly."
        )),
        "{at}: names {named}: {}",
        r.transcript()
    );
    assert!(
        r.stderr.contains(&format!("unset {named}")),
        "{at}: says to unset {named}: {}",
        r.transcript()
    );
    for other in AWS_VARS.iter().filter(|v| **v != named) {
        assert!(
            !r.stderr.contains(other),
            "{at}: names only {named}, not {other}: {}",
            r.transcript()
        );
    }
    assert_eq!(
        s.read(".aws/config"),
        "[profile mine]\n",
        "{at}: awsConfig == awsBefore"
    );
    assert!(!s.exists(".kube/config"), "{at}: kube == kubeBefore");
}

#[test]
fn sso_aws_refuses_key_test_spot() {
    // r13 ssoAwsRefusesKeyTest: AWS_ACCESS_KEY_ID and AWS_SESSION_TOKEN set; the error names
    // AWS_ACCESS_KEY_ID.
    assert_aws_refuses(
        &["AWS_ACCESS_KEY_ID", "AWS_SESSION_TOKEN"],
        "AWS_ACCESS_KEY_ID",
    );
}

#[test]
fn sso_aws_refuses_names_first_set_variable() {
    // Invariant SsoAwsRefuses (r13) over every non-empty awsVars: the error names
    // firstAwsVar(awsVars), which is one that is set, and nothing is written.
    for mask in 1u32..16 {
        let set: Vec<&str> = AWS_VARS
            .iter()
            .enumerate()
            .filter(|(i, _)| mask & (1 << i) != 0)
            .map(|(_, v)| *v)
            .collect();
        let first = AWS_VARS.iter().find(|v| set.contains(v)).unwrap();
        assert_aws_refuses(&set, first);
    }
}

#[test]
fn sso_aws_refuses_test_spot() {
    let mut s = Sandbox::new();
    s.file(".aws/config", "[profile mine]\n");
    s.env("AWS_PROFILE", "spot");
    let r = s.run(&["sso", "aws"]);
    assert_eq!(r.code, Some(ERROR_EXIT), "{}", r.transcript());
    assert!(
        r.stderr
            .starts_with("ERROR: AWS_PROFILE must be unset for this to work correctly."),
        "{}",
        r.transcript()
    );
    assert!(r.stderr.contains("unset AWS_PROFILE"), "{}", r.transcript());
    assert_eq!(
        s.read(".aws/config"),
        "[profile mine]\n",
        "awsConfig == \"user\""
    );
    assert!(!s.exists(".kube/config"), "kube == NOKUBE");
}

#[test]
fn sso_aws_no_token_test_spot() {
    // awsToken "missing": ~/.aws/config becomes "p6m-empty", kube unchanged, then the error.
    let s = Sandbox::new();
    s.file(".aws/config", "[profile mine]\n");
    let r = s.run(&["sso", "aws"]);
    assert_eq!(r.code, Some(ERROR_EXIT), "{}", r.transcript());
    assert!(r.stderr.starts_with("ERROR: "), "{}", r.transcript());
    assert!(
        r.stderr.contains("aws sso login --sso-session p6m"),
        "{}",
        r.transcript()
    );
    let config = s.read(".aws/config");
    assert!(config.contains("[sso-session p6m]"), "p6m's: {}", config);
    assert!(!config.contains("[profile"), "no profiles: {}", config);
    assert!(s.home.join(".kube").is_dir(), "kubeDir");
    assert!(!s.exists(".kube/config"), "kube == NOKUBE");
}

// ---------------------------------------------------------------- SsoAzure

#[test]
fn sso_azure_test_spot() {
    // az lists one account with cluster aks-a: it is added, no warning or error, ~/.aws/config
    // is untouched. stderr holds AZ_ACCOUNT_INFO, then AKS_INFO for each cluster (models r15).
    let s = Sandbox::new();
    s.file(".aws/config", "[profile mine]\n");
    let log = s.home.join("az.log");
    s.stub(
        "az",
        &format!(
            r#"echo "$*" >> {log}
case "$1 $2" in
  "account list") echo '[{{"id":"sub-1","name":"One","state":"Enabled"}}]' ;;
  "account get-access-token") echo '{{"accessToken":"t","expiresOn":"2100-01-01 00:00:00.000000","subscription":"x","tenant":"y","tokenType":"Bearer"}}' ;;
  "aks list") echo '[{{"ClusterName":"aks-a","ResourceGroup":"rg-1"}}]' ;;
esac"#,
            log = log.display()
        ),
    );
    let r = s.run(&["sso", "azure"]);
    assert_eq!(r.code, Some(OK_EXIT), "{}", r.transcript());
    assert_eq!(
        r.stderr,
        "INFO: list-clusters: One\nINFO: aks: update-kubectx: aks-a\n",
        "{}",
        r.transcript()
    );
    let calls = s.read("az.log");
    assert_eq!(
        calls
            .lines()
            .filter(|l| l.starts_with("aks get-credentials"))
            .count(),
        1,
        "{calls}"
    );
    assert!(calls.contains("--name aks-a "), "aks-a is added: {}", calls);
    assert!(s.home.join(".kube").is_dir(), "kubeDir");
    assert_eq!(
        s.read(".aws/config"),
        "[profile mine]\n",
        "awsConfig == awsBefore"
    );
}

#[test]
fn sso_azure_no_az_test_spot() {
    // az "missing" and "none": a warning, kube unchanged, exit 0. The warning is AZ_WARN
    // (models r15).
    let missing = Sandbox::new();
    let none = Sandbox::new();
    none.stub("az", "echo '[]'");
    for s in [missing, none] {
        s.file(".aws/config", "[profile mine]\n");
        s.file(".kube/config", "user-kubeconfig\n");
        let r = s.run(&["sso", "azure"]);
        assert_eq!(r.code, Some(OK_EXIT), "{}", r.transcript());
        assert_eq!(
            r.stderr,
            "WARN: No Azure accounts found, make sure that you have run \n\n\taz login\nand have access to at least one Azure account.\n",
            "{}",
            r.transcript()
        );
        assert_eq!(r.stdout, "");
        assert_eq!(
            s.read(".kube/config"),
            "user-kubeconfig\n",
            "kube == kubeBefore"
        );
        assert_eq!(
            s.read(".aws/config"),
            "[profile mine]\n",
            "awsConfig == awsBefore"
        );
    }
}
