//! Pins: `p6m context` — the credential files it writes for an organization. Credential values
//! here are placeholders. See tests/common/mod.rs.
#![cfg(unix)]
mod common;
use common::*;

#[cfg(target_os = "macos")]
const POETRY: &str = "Library/Application Support/pypoetry";
#[cfg(not(target_os = "macos"))]
const POETRY: &str = ".config/pypoetry";

const FILES: [&str; 5] = [
    ".m2/settings.xml",
    ".npmrc",
    "auth.toml",
    "config.toml",
    ".cargo/credentials.toml",
];

fn path(f: &str) -> String {
    if f.ends_with(".toml") && !f.starts_with(".cargo") {
        format!("{POETRY}/{f}")
    } else {
        f.to_string()
    }
}

/// The heading for a file in the recording. Poetry's folder differs by platform, so the
/// recording names it the same way everywhere.
fn label(f: &str) -> String {
    if f.ends_with(".toml") && !f.starts_with(".cargo") {
        format!("<poetry config>/{f}")
    } else {
        format!("~/{f}")
    }
}

/// Every file `context` writes, concatenated, so one recording holds them all.
fn written(s: &Sandbox) -> String {
    FILES
        .iter()
        .map(|f| format!("=== {}\n{}\n", label(f), s.read(&path(f))))
        .collect()
}

fn artifactory(s: &mut Sandbox) {
    s.env("ARTIFACTORY_USERNAME", "pin-user")
        .env("ARTIFACTORY_IDENTITY_TOKEN", "pin-token");
}

fn cloudsmith(s: &mut Sandbox) {
    s.env("CLOUDSMITH_USERNAME", "pin-cs-user")
        .env("CLOUDSMITH_API_KEY", "pin-cs-key");
}

#[test]
fn pin_context_artifactory_writes_every_file() {
    let mut s = Sandbox::new();
    artifactory(&mut s);
    let r = s.run(&["context", "--org", "acme-corp"]);
    pin_run("context_artifactory_run", &r);
    golden("context_artifactory_files", &written(&s));
}

#[test]
fn pin_context_artifactory_is_the_default_provider() {
    let mut s = Sandbox::new();
    artifactory(&mut s);
    s.run(&["context", "-o", "acme-corp"]);
    let default = written(&s);
    s.run(&["context", "-o", "acme-corp", "-p", "artifactory"]);
    assert_eq!(default, written(&s));
}

#[test]
fn pin_context_cloudsmith_writes_every_file() {
    // Also writes ~/.cargo/credentials.toml with an empty Artifactory token (survey oddity 16).
    let mut s = Sandbox::new();
    cloudsmith(&mut s);
    let r = s.run(&["context", "--org", "acme-corp", "--provider", "cloudsmith"]);
    pin_run("context_cloudsmith_run", &r);
    golden("context_cloudsmith_files", &written(&s));
}

#[test]
fn pin_context_overwrites_existing_files_whole() {
    let mut s = Sandbox::new();
    artifactory(&mut s);
    for f in FILES {
        s.file(&path(f), "existing content the user had\n");
    }
    s.run(&["context", "--org", "acme-corp"]);
    for f in FILES {
        assert!(
            !s.read(&path(f)).contains("existing content"),
            "{f} overwritten whole"
        );
    }
}

#[test]
fn pin_context_at_orgs_root_is_an_error() {
    let mut s = Sandbox::new();
    artifactory(&mut s);
    let root = s.dir("orgs");
    pin_run("context_at_orgs_root", &s.run_in(&root, &["context"]));
}

#[test]
fn pin_context_missing_artifactory_env_is_an_error() {
    let s = Sandbox::new();
    pin_run(
        "context_missing_artifactory_username",
        &s.run(&["context", "--org", "acme"]),
    );
    let mut s = Sandbox::new();
    s.env("ARTIFACTORY_USERNAME", "pin-user");
    pin_run(
        "context_missing_artifactory_token",
        &s.run(&["context", "--org", "acme"]),
    );
    assert!(!s.exists(".m2/settings.xml"));
}

#[test]
fn pin_context_missing_cloudsmith_env_is_an_error() {
    let s = Sandbox::new();
    pin_run(
        "context_missing_cloudsmith_username",
        &s.run(&["context", "--org", "acme", "-p", "cloudsmith"]),
    );
    let mut s = Sandbox::new();
    s.env("CLOUDSMITH_USERNAME", "pin-cs-user");
    pin_run(
        "context_missing_cloudsmith_key",
        &s.run(&["context", "--org", "acme", "-p", "cloudsmith"]),
    );
}

#[test]
fn pin_context_unknown_provider_is_usage_error() {
    let s = Sandbox::new();
    pin_run(
        "context_bad_provider",
        &s.run(&["context", "--org", "acme", "-p", "nexus"]),
    );
}
