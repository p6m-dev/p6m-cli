//! Pins: `p6m whoami`, `p6m login` and `p6m sso`, on paths that need no network: stored tokens
//! that are still valid, and every refusal that happens before a request. Tokens here are
//! unsigned placeholders whose claims p6m decodes without verifying. See tests/common/mod.rs.
#![cfg(unix)]
mod common;
use base64::Engine;
use common::*;
use serde_json::{json, Value};

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::URL_SAFE_NO_PAD;
/// 2100-01-01: far enough that p6m never wants to refresh.
const EXP: i64 = 4102444800;

fn jwt(claims: Value) -> String {
    format!(
        "{}.{}.pin-signature",
        B64.encode(br#"{"alg":"none","typ":"JWT"}"#),
        B64.encode(claims.to_string())
    )
}

fn id_claims() -> Value {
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

/// Seeds token files the way p6m writes them: one raw token per file under `dir`.
fn seed(s: &Sandbox, dir: &str, id: Value) {
    s.file(&format!("{dir}/ID_TOKEN"), &jwt(id));
    s.file(
        &format!("{dir}/ACCESS_TOKEN"),
        &jwt(json!({"exp": EXP, "scope": "openid email"})),
    );
    s.file(&format!("{dir}/REFRESH_TOKEN"), "pin-refresh");
}

fn logged_in() -> Sandbox {
    let s = Sandbox::new();
    seed(&s, ".p6m/auth", id_claims());
    s
}

#[test]
fn pin_whoami_default_prints_identity() {
    let s = logged_in();
    pin_run("whoami_default", &s.run(&["whoami"]));
}

#[test]
fn pin_whoami_email_only_when_no_org_claim() {
    let s = Sandbox::new();
    seed(
        &s,
        ".p6m/auth",
        json!({"exp": EXP, "email": "pin@example.com"}),
    );
    pin_run("whoami_email_only", &s.run(&["whoami"]));
}

#[test]
fn pin_whoami_permissions_none() {
    let s = Sandbox::new();
    seed(
        &s,
        ".p6m/auth",
        json!({"exp": EXP, "email": "pin@example.com", "https://p6m.dev/v1/org": "acme"}),
    );
    pin_run("whoami_permissions_none", &s.run(&["whoami"]));
}

#[test]
fn pin_whoami_json_prints_claims() {
    let s = logged_in();
    pin_run("whoami_json", &s.run(&["whoami", "--output", "json"]));
}

#[test]
fn pin_whoami_id_and_access_token_print_raw_tokens() {
    let s = logged_in();
    let r = s.run(&["whoami", "-o", "id-token"]);
    assert_eq!(r.stdout, format!("{}\n", s.read(".p6m/auth/ID_TOKEN")));
    let r = s.run(&["whoami", "-o", "access-token"]);
    assert_eq!(r.stdout, format!("{}\n", s.read(".p6m/auth/ACCESS_TOKEN")));
}

#[test]
fn pin_whoami_writes_client_id_after_reading_tokens() {
    let s = logged_in();
    s.run(&["whoami"]);
    assert_eq!(
        s.read(".p6m/auth/CLIENT_ID"),
        "j4jEhWwe2od1eacxuocy0sfmbf7V4H8V"
    );
}

#[test]
fn pin_whoami_k8s_auth_requires_org() {
    let s = logged_in();
    pin_run(
        "whoami_k8s_auth_no_org",
        &s.run(&["whoami", "-o", "k8s-auth"]),
    );
}

#[test]
fn pin_whoami_k8s_auth_prints_exec_credential() {
    let s = logged_in();
    seed(&s, ".p6m/auth/org_123", id_claims());
    pin_run(
        "whoami_k8s_auth",
        &s.run(&["whoami", "-o", "k8s-auth", "--org", "acme"]),
    );
}

#[test]
fn pin_whoami_org_by_id_or_name() {
    let s = logged_in();
    seed(&s, ".p6m/auth/org_123", id_claims());
    let by_name = s.run(&["whoami", "-o", "k8s-auth", "--org", "acme"]);
    let by_id = s.run(&["whoami", "-o", "k8s-auth", "--org", "org_123"]);
    assert_eq!(by_name.code, Some(0));
    // Asking by id asserts the org claim equals the id, which it doesn't: refused.
    pin_run("whoami_org_by_id", &by_id);
}

#[test]
fn pin_whoami_unknown_org_is_an_error() {
    let s = logged_in();
    pin_run("whoami_unknown_org", &s.run(&["whoami", "--org", "other"]));
}

#[test]
fn pin_whoami_org_requires_login() {
    let s = Sandbox::new();
    pin_run(
        "whoami_org_not_logged_in",
        &s.run(&["whoami", "--org", "acme"]),
    );
}

#[test]
fn pin_whoami_not_logged_in_without_terminal() {
    let s = Sandbox::new();
    pin_run("whoami_no_tokens_no_tty", &s.run(&["whoami"]));
    assert!(s.home.join(".p6m/auth").is_dir());
}

#[test]
fn pin_whoami_expired_tokens_without_terminal() {
    let s = Sandbox::new();
    let mut c = id_claims();
    c["exp"] = json!(1_000_000_000);
    seed(&s, ".p6m/auth", c);
    std::fs::remove_file(s.home.join(".p6m/auth/REFRESH_TOKEN")).unwrap();
    pin_run("whoami_expired_no_tty", &s.run(&["whoami"]));
}

#[test]
fn pin_login_without_terminal_clears_tokens_and_fails() {
    let s = logged_in();
    pin_run("login_no_tty", &s.run(&["login"]));
    assert!(
        !s.exists(".p6m/auth/ID_TOKEN"),
        "forced login clears the token dir first"
    );
}

#[test]
fn pin_sso_without_tokens_or_terminal_fails() {
    let s = Sandbox::new();
    pin_run("sso_no_tokens", &s.run(&["sso"]));
    assert!(s.home.join(".kube").is_dir(), "sso creates ~/.kube first");
    pin_run("sso_auth0_no_tokens", &s.run(&["sso", "auth0"]));
}

#[test]
fn pin_sso_aws_writes_config_then_needs_sso_token() {
    let s = Sandbox::new();
    s.file(".aws/config", "[profile mine]\n");
    pin_run("sso_aws_no_token", &s.run(&["sso", "aws"]));
    golden("sso_aws_config_written", &s.read(".aws/config"));
}

#[test]
fn pin_sso_aws_expired_sso_token() {
    // The cache file is ~/.aws/sso/cache/<sha1("p6m")>.json.
    let s = Sandbox::new();
    use sha1::{Digest, Sha1};
    let name = hex::encode(Sha1::digest(b"p6m"));
    s.file(
        &format!(".aws/sso/cache/{name}.json"),
        r#"{"startUrl":"https://ybor.awsapps.com/start#","region":"us-east-2","accessToken":"pin","expiresAt":"2001-01-01T00:00:00Z"}"#,
    );
    pin_run("sso_aws_expired_token", &s.run(&["sso", "aws"]));
}

#[test]
fn pin_sso_azure_without_az_warns() {
    let s = Sandbox::new();
    pin_run("sso_azure_no_az", &s.run(&["sso", "azure"]));
}

#[test]
fn pin_sso_azure_no_accounts_warns() {
    let s = Sandbox::new();
    s.stub("az", "echo '[]'");
    pin_run("sso_azure_empty", &s.run(&["sso", "azure"]));
}
