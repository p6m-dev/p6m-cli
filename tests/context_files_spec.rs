//! Spec tests for spec/context.allium r8. r8 added the prose each clause
//! quotes; these test what those quotes say that tests/context_spec.rs doesn't already check.
//! Named after the clause. They run the binary the way the pins do (see tests/common/mod.rs).
#![cfg(unix)]
mod common;
use common::*;

/// config error_exit_status = 1, from context.allium (it was 0
/// through the import).
const ERROR_EXIT_STATUS: i32 = 1;

#[cfg(target_os = "macos")]
const POETRY: &str = "Library/Application Support/pypoetry";
#[cfg(not(target_os = "macos"))]
const POETRY: &str = ".config/pypoetry";

/// Every settings file p6m context writes, relative to the home directory.
fn settings_files() -> Vec<String> {
    vec![
        ".m2/settings.xml".into(),
        ".npmrc".into(),
        format!("{POETRY}/auth.toml"),
        format!("{POETRY}/config.toml"),
        ".cargo/credentials.toml".into(),
    ]
}

const ARTIFACTORY_NPM: &str = "registry=https://p6m.jfrog.io/artifactory/api/npm/acme-npm/";
const CLOUDSMITH_NPM: &str = "registry=https://npm.cloudsmith.io/p6m-dev/acme/";

fn assert_nothing_written(s: &Sandbox, what: &str) {
    for f in settings_files() {
        assert!(!s.exists(&f), "{what}: {f} must not be written");
    }
}

// SwitchContext: "Each file is replaced whole; nothing already in it is kept." Every one of the
// files written for Artifactory, not only Maven's, holds nothing it held before.
#[test]
fn switch_context_replaces_every_settings_file_whole() {
    let mut s = Sandbox::new();
    s.env("ARTIFACTORY_USERNAME", "dev@example.com")
        .env("ARTIFACTORY_IDENTITY_TOKEN", "t0k");
    for f in settings_files() {
        s.file(&f, "kept-from-before = \"developer's own line\"\n");
    }
    let acme = s.dir("orgs/acme");
    let r = s.run_in(&acme, &["context"]);
    for f in settings_files() {
        let now = s.read(&f);
        assert!(
            !now.contains("kept-from-before"),
            "{f} replaced whole; stderr {:?}: {now}",
            r.stderr
        );
        assert!(now.contains("acme"), "{f} rendered for acme: {now}");
    }
}

// ContextMissingCredentials: "When a variable it needs is missing, it names the variable in an
// error and writes nothing." Here the missing one is ARTIFACTORY_USERNAME.
#[test]
fn context_missing_credentials_names_a_missing_username() {
    let mut s = Sandbox::new();
    s.env("ARTIFACTORY_IDENTITY_TOKEN", "t0k");
    let acme = s.dir("orgs/acme");
    let r = s.run_in(&acme, &["context"]);
    assert!(
        r.stderr.contains("ERROR:") && r.stderr.contains("ARTIFACTORY_USERNAME"),
        "error names the variable: {:?}",
        r.stderr
    );
    assert_eq!(r.code, Some(ERROR_EXIT_STATUS), "exit status");
    assert_nothing_written(&s, "missing ARTIFACTORY_USERNAME");
}

// ContextMissingCloudsmithCredentials: the same, for CLOUDSMITH_USERNAME.
#[test]
fn context_missing_cloudsmith_credentials_names_a_missing_username() {
    let mut s = Sandbox::new();
    s.env("CLOUDSMITH_API_KEY", "cs-key");
    let acme = s.dir("orgs/acme");
    let r = s.run_in(&acme, &["context", "-p", "cloudsmith"]);
    assert!(
        r.stderr.contains("ERROR:") && r.stderr.contains("CLOUDSMITH_USERNAME"),
        "error names the variable: {:?}",
        r.stderr
    );
    assert_eq!(r.code, Some(ERROR_EXIT_STATUS), "exit status");
    assert_nothing_written(&s, "missing CLOUDSMITH_USERNAME");
}

// ContextOrganization / ContextCommand: "without it, the store is Artifactory", so with only
// Cloudsmith's variables set, p6m context asks for Artifactory's and writes nothing.
#[test]
fn context_organization_default_store_needs_artifactory_variables() {
    let mut s = Sandbox::new();
    s.env("CLOUDSMITH_USERNAME", "cs-user")
        .env("CLOUDSMITH_API_KEY", "cs-key");
    let acme = s.dir("orgs/acme");
    let r = s.run_in(&acme, &["context"]);
    assert!(
        r.stderr.contains("ERROR:") && r.stderr.contains("ARTIFACTORY_"),
        "asks for Artifactory's variables: {:?}",
        r.stderr
    );
    assert_eq!(r.code, Some(ERROR_EXIT_STATUS), "exit status");
    assert_nothing_written(&s, "default store without Artifactory variables");
}

// ContextOrganization / ContextCommand: the store choice works with --org from outside ~/orgs
// too: Artifactory without --provider, Cloudsmith with -p cloudsmith.
#[test]
fn context_organization_store_choice_with_org_from_anywhere() {
    for (args, want) in [
        (&["context", "--org", "acme"][..], ARTIFACTORY_NPM),
        (
            &["context", "--org", "acme", "-p", "cloudsmith"][..],
            CLOUDSMITH_NPM,
        ),
    ] {
        let mut s = Sandbox::new();
        s.env("ARTIFACTORY_USERNAME", "dev@example.com")
            .env("ARTIFACTORY_IDENTITY_TOKEN", "t0k");
        s.env("CLOUDSMITH_USERNAME", "cs-user")
            .env("CLOUDSMITH_API_KEY", "cs-key");
        let tmp = s.dir("tmp");
        let r = s.run_in(&tmp, args);
        assert!(
            s.exists(".npmrc"),
            "{args:?}: ~/.npmrc written; stderr {:?}",
            r.stderr
        );
        let npmrc = s.read(".npmrc");
        assert!(
            npmrc.lines().any(|l| l == want),
            "{args:?}: want {want:?} in {npmrc}"
        );
    }
}

// CloudsmithContext: "Cargo's credentials always take Artifactory's form, even with Cloudsmith."
// With both stores' variables set, Cloudsmith's Cargo file is the same shape as Artifactory's.
#[test]
fn cloudsmith_context_cargo_credentials_take_artifactory_form() {
    let shape = |args: &[&str]| {
        let mut s = Sandbox::new();
        s.env("ARTIFACTORY_USERNAME", "dev@example.com")
            .env("ARTIFACTORY_IDENTITY_TOKEN", "t0k");
        s.env("CLOUDSMITH_USERNAME", "cs-user")
            .env("CLOUDSMITH_API_KEY", "cs-key");
        let acme = s.dir("orgs/acme");
        s.run_in(&acme, args);
        let cargo = s.read(".cargo/credentials.toml");
        assert!(
            !cargo.contains("cs-key") && !cargo.contains("cloudsmith"),
            "{args:?}: no Cloudsmith in Cargo: {cargo}"
        );
        // The form: section headers and keys, values aside.
        cargo
            .lines()
            .map(|l| l.split('=').next().unwrap().trim().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        shape(&["context", "-p", "cloudsmith"]),
        shape(&["context"]),
        "Cargo's form under Cloudsmith matches Artifactory's"
    );
}
