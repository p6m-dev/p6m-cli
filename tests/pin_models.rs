//! Pins: pure functions in src/models/git.rs and src/auth0/types.rs. p6m is a binary crate
//! with no library target, so these files are compiled into this test by path; they use no
//! `crate::` items. Nothing in src/ changes.
#![allow(dead_code, unused_imports)]

#[path = "../src/models/git.rs"]
mod git;
#[path = "../src/auth0/types.rs"]
mod types;

use git::GithubLevel;
use std::collections::BTreeMap;
use std::path::PathBuf;
use types::{App, Apps, AuthN};

fn home() -> PathBuf {
    dirs::home_dir().unwrap()
}

fn level(rel: &str) -> Result<GithubLevel, anyhow::Error> {
    GithubLevel::from_path(home().join(rel))
}

fn describe(l: &GithubLevel) -> String {
    let kind = match l {
        GithubLevel::Enterprise => "enterprise",
        GithubLevel::Organization(_) => "organization",
        GithubLevel::Repository(_) => "repository",
    };
    format!(
        "{kind} url={} local={} org={:?} repo={:?}",
        l.github_url(),
        // One separator everywhere, so the recording holds on Windows too.
        l.local_path()
            .strip_prefix(home())
            .unwrap()
            .display()
            .to_string()
            .replace('\\', "/"),
        l.organization().map(|o| o.name().to_string()),
        l.repository().map(|r| r.to_string()),
    )
}

#[test]
fn pin_github_level_from_path() {
    assert_eq!(
        describe(&level("orgs").unwrap()),
        "enterprise url=https://github.com/enterprises/ybor local=orgs org=None repo=None"
    );
    assert_eq!(
        describe(&level("orgs/acme").unwrap()),
        "organization url=https://github.com/acme local=orgs/acme org=Some(\"acme\") repo=None"
    );
    assert_eq!(
        describe(&level("orgs/acme/app").unwrap()),
        "repository url=https://github.com/acme/app local=orgs/acme/app org=Some(\"acme\") repo=Some(\"acme/app\")"
    );
    // Deeper paths are the repository two levels down.
    assert_eq!(
        describe(&level("orgs/acme/app/src/main").unwrap()),
        "repository url=https://github.com/acme/app local=orgs/acme/app org=Some(\"acme\") repo=Some(\"acme/app\")"
    );
}

#[test]
fn pin_github_level_outside_orgs_is_an_error() {
    for p in ["", "work", "orgsx/acme"] {
        let e = level(p).err().expect(p);
        assert_eq!(
            e.to_string(),
            "You must be within your local ~/orgs/ directory."
        );
    }
}

#[test]
fn pin_github_level_with_organization_argument_wins() {
    let l = GithubLevel::with_organization(Some(&"acme".to_string())).unwrap();
    assert_eq!(
        describe(&l),
        "organization url=https://github.com/acme local=orgs/acme org=Some(\"acme\") repo=None"
    );
}

#[test]
fn pin_repository_order_and_display() {
    // Repositories sort by org then name, byte order (uppercase first).
    let mut v = vec![
        git::Repository::new("acme", "zeta"),
        git::Repository::new("acme", "alpha"),
        git::Repository::new("acme", "Mid"),
    ];
    v.sort();
    let names: Vec<String> = v.iter().map(|r| r.to_string()).collect();
    assert_eq!(names, ["acme/Mid", "acme/alpha", "acme/zeta"]);
}

#[test]
fn pin_repository_serializes_private_without_wiki_or_issues() {
    let r = git::Repository::new("acme", "app");
    assert_eq!(
        serde_json::to_value(&r).unwrap(),
        serde_json::json!({"org": "acme", "name": "app", "private": true, "has_wiki": false, "has_issues": false})
    );
}

fn app(name: &str, metadata: &[(&str, &str)], origins: &[&str]) -> App {
    App {
        name: name.into(),
        org: Some("acme".into()),
        client_id: "cid".into(),
        url: "https://k8s.example".into(),
        origins: origins.iter().map(|s| s.to_string()).collect(),
        scopes: vec!["login:kubernetes".into()],
        metadata: metadata
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        auth_n: None,
    }
}

#[test]
fn pin_app_machine_name() {
    assert_eq!(
        app("My Cluster (dev)", &[], &[]).machine_name(),
        "My-Cluster--dev-"
    );
    assert_eq!(
        app("ignored", &[("ClaimName", "acme_dev-auth0")], &[]).machine_name(),
        "acme-dev-auth0"
    );
}

#[test]
fn pin_app_ca_from_origin_fragment() {
    let a = app(
        "x",
        &[],
        &[
            "https://other",
            "https://meta.p6m.dev/certificate-authority#LS0t%0AQ0E%3D",
        ],
    );
    assert_eq!(a.ca().unwrap(), "LS0t\nQ0E=");
    let e = app("x", &[], &["https://other"]).ca().unwrap_err();
    assert_eq!(e.to_string(), "unable to find certificate authority");
    let e = app("x", &[], &["https://meta.p6m.dev/certificate-authority"])
        .ca()
        .unwrap_err();
    assert_eq!(e.to_string(), "missing ca");
}

#[test]
fn pin_apps_contain_scope() {
    let mut other = app("b", &[], &[]);
    other.scopes = vec!["login:cli".into()];
    let apps: Apps =
        serde_json::from_value(serde_json::json!([app("a", &[], &[]), other])).unwrap();
    let names: Vec<String> = apps
        .contain_scope("login:kubernetes")
        .into_iter()
        .map(|a| a.name)
        .collect();
    assert_eq!(names, ["a"]);
}

fn authn(client_id: &str, params: &[(&str, &str)], scopes: Option<Vec<&str>>) -> AuthN {
    AuthN {
        client_id: Some(client_id.into()),
        discovery_uri: None,
        token_preference: None,
        params: Some(
            params
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect::<BTreeMap<_, _>>(),
        ),
        apps_uri: None,
        scopes: scopes.map(|v| v.into_iter().map(String::from).collect()),
    }
}

#[test]
fn pin_authn_is_interactive() {
    assert!(authn("c", &[("redirect_uri", "http://localhost:8400/cb")], None).is_interactive());
    assert!(!authn("c", &[("redirect_uri", "https://example.com/cb")], None).is_interactive());
    assert!(!authn("c", &[], None).is_interactive());
    // The AKS AAD client is never interactive.
    assert!(!authn(
        "80faf920-1908-4b52-b5ef-a8e7bedfc67a",
        &[("redirect_uri", "http://localhost")],
        None
    )
    .is_interactive());
}

#[test]
fn pin_authn_additional_scopes() {
    assert_eq!(
        authn("c", &[("scopes", "a b")], Some(vec!["x"])).additional_scopes(),
        ["x"]
    );
    assert_eq!(
        authn("c", &[("scopes", "a  b")], Some(vec![])).additional_scopes(),
        ["a", "b"]
    );
    assert_eq!(
        authn("c", &[("scopes", "a b")], None).additional_scopes(),
        ["a", "b"]
    );
    assert!(authn("c", &[], None).additional_scopes().is_empty());
}

#[test]
fn pin_authn_form_data() {
    let a = authn("cid", &[("audience", "aud")], None);
    let f = a.login_form_data(&"openid email".to_string()).unwrap();
    assert_eq!(
        format!("{f:?}"),
        r#"{"audience": "aud", "client_id": "cid", "scope": "openid email"}"#
    );
    let f = a.login_form_data(&"  ".to_string()).unwrap();
    assert_eq!(
        format!("{f:?}"),
        r#"{"audience": "aud", "client_id": "cid"}"#
    );
    let f = a.device_code_form_data(&"dc".to_string()).unwrap();
    assert_eq!(
        format!("{f:?}"),
        r#"{"client_id": "cid", "code": "dc", "device_code": "dc", "grant_type": "urn:ietf:params:oauth:grant-type:device_code"}"#
    );
    let f = a.refresh_form_data(&"rt".to_string()).unwrap();
    assert_eq!(
        format!("{f:?}"),
        r#"{"client_id": "cid", "grant_type": "refresh_token", "refresh_token": "rt"}"#
    );
    let mut none = a.clone();
    none.client_id = None;
    assert_eq!(
        none.refresh_form_data(&"rt".into())
            .unwrap_err()
            .to_string(),
        "missing client_id"
    );
}

#[test]
fn pin_authn_serde_shape() {
    let a: AuthN = serde_json::from_value(serde_json::json!({
        "clientId": "c", "discoveryUri": "d", "tokenPreference": "access_token",
        "params": {"k": "v"}, "appsUri": "u", "scopes": ["s"]
    }))
    .unwrap();
    assert_eq!(a.apps_uri(), Some("u".into()));
    assert_eq!(types::AuthToken::Access.to_string(), "ACCESS_TOKEN");
    assert_eq!(types::AuthToken::Id.to_string(), "ID_TOKEN");
    assert_eq!(types::AuthToken::Refresh.to_string(), "REFRESH_TOKEN");
    assert_eq!(types::AuthToken::ClientId.to_string(), "CLIENT_ID");
}

// ---------------------------------------------------------------- PushRepositories
// Work order 31 (Q12): the create-repository body (POST /orgs/{org}/repos) must ask for a private
// repository consistently. Today it sends private:false beside visibility:"private".
#[test]
fn push_repositories_creates_a_private_repository() {
    let body = serde_json::to_value(git::OrgRepository::from(git::Repository::new(
        "acme", "web",
    )))
    .unwrap();
    assert_eq!(
        body,
        serde_json::json!({
            "org": "acme", "name": "web", "private": true,
            "has_wiki": false, "has_issues": false, "visibility": "private"
        }),
        "PushRepositories ensures private: true; the body must not contradict visibility"
    );
}
