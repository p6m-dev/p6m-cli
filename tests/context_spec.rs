//! Spec tests for spec/context.allium, one per acceptance example, named after the clause.
//! They run the binary the way the pins do (see tests/common/mod.rs).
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

/// Every settings file p6m context can write, relative to the home directory.
fn settings_files() -> Vec<String> {
    vec![
        ".m2/settings.xml".into(),
        ".npmrc".into(),
        format!("{}/auth.toml", POETRY),
        format!("{}/config.toml", POETRY),
        ".cargo/credentials.toml".into(),
    ]
}

// ContextOutsideOrgs, example "outside an organization's folder": in /tmp (any folder outside
// ~/orgs), or in ~/orgs itself, p6m context with no --org reports an error, exits with
// error_exit_status, and writes no settings file.
#[test]
fn context_outside_orgs_reports_error_and_writes_nothing() {
    for place in ["outside", "orgs root"] {
        let mut s = Sandbox::new();
        // Credentials are set, so nothing but the missing organization stops it.
        s.env("ARTIFACTORY_USERNAME", "dev@example.com")
            .env("ARTIFACTORY_IDENTITY_TOKEN", "t0k");
        let dir = if place == "outside" {
            s.dir("tmp")
        } else {
            s.dir("orgs")
        };
        let r = s.run_in(&dir, &["context"]);
        assert!(
            r.stderr.contains("ERROR:"),
            "{}: an error is reported: {:?}",
            place,
            r.stderr
        );
        assert_eq!(r.code, Some(ERROR_EXIT_STATUS), "{}: exit status", place);
        for f in settings_files() {
            assert!(!s.exists(&f), "{}: {} must not be written", place, f);
        }
    }
}

fn artifactory(s: &mut Sandbox) {
    s.env("ARTIFACTORY_USERNAME", "dev@example.com")
        .env("ARTIFACTORY_IDENTITY_TOKEN", "t0k");
}

fn cloudsmith(s: &mut Sandbox) {
    s.env("CLOUDSMITH_USERNAME", "cs-user")
        .env("CLOUDSMITH_API_KEY", "cs-key");
}

// SwitchContext, example "an existing file is replaced whole": ~/.m2/settings.xml already holds
// settings for another repository; p6m context in ~/orgs/acme leaves only acme's settings.
#[test]
fn switch_context_replaces_an_existing_file_whole() {
    let mut s = Sandbox::new();
    artifactory(&mut s);
    let old = "<settings><servers><server><id>other-repo</id></server></servers></settings>\n";
    s.file(".m2/settings.xml", old);
    let acme = s.dir("orgs/acme");
    s.run_in(&acme, &["context"]);
    let now = s.read(".m2/settings.xml");
    assert!(
        now.contains("acme-libs-release"),
        "rendered for acme: {}",
        now
    );
    assert!(
        !now.contains("other-repo"),
        "nothing it held before is kept: {}",
        now
    );
}

// ContextOrganization, example "Artifactory unless the developer names a store": in ~/orgs/acme,
// p6m context and p6m context --provider artifactory use Artifactory; --provider cloudsmith and
// -p cloudsmith use Cloudsmith. The store shows in the npm registry ~/.npmrc names.
#[test]
fn context_organization_artifactory_unless_a_store_is_named() {
    for (args, want) in [
        (
            &["context"][..],
            "registry=https://p6m.jfrog.io/artifactory/api/npm/acme-npm/",
        ),
        (
            &["context", "--provider", "artifactory"][..],
            "registry=https://p6m.jfrog.io/artifactory/api/npm/acme-npm/",
        ),
        (
            &["context", "--provider", "cloudsmith"][..],
            "registry=https://npm.cloudsmith.io/p6m-dev/acme/",
        ),
        (
            &["context", "-p", "cloudsmith"][..],
            "registry=https://npm.cloudsmith.io/p6m-dev/acme/",
        ),
    ] {
        let mut s = Sandbox::new();
        artifactory(&mut s);
        cloudsmith(&mut s);
        let acme = s.dir("orgs/acme");
        let r = s.run_in(&acme, args);
        assert!(
            s.exists(".npmrc"),
            "{:?}: ~/.npmrc written; stderr {:?}",
            args,
            r.stderr
        );
        let npmrc = s.read(".npmrc");
        assert!(
            npmrc.lines().any(|l| l == want),
            "{:?}: want {:?} in {}",
            args,
            want,
            npmrc
        );
    }
}

// CloudsmithContext, example "Cloudsmith": with CLOUDSMITH_USERNAME and CLOUDSMITH_API_KEY set,
// p6m context --provider cloudsmith in ~/orgs/acme writes Maven, npm and Poetry settings for acme
// and Cloudsmith, and Cargo's credentials in Artifactory's form, each file replaced whole.
#[test]
fn cloudsmith_context_writes_cloudsmith_settings_and_artifactory_cargo() {
    let mut s = Sandbox::new();
    cloudsmith(&mut s);
    for f in settings_files() {
        s.file(&f, "existing content the developer had\n");
    }
    let acme = s.dir("orgs/acme");
    s.run_in(&acme, &["context", "--provider", "cloudsmith"]);

    let maven = s.read(".m2/settings.xml");
    assert!(
        maven.contains("<activeProfile>cloudsmith</activeProfile>"),
        "Maven uses Cloudsmith: {}",
        maven
    );
    assert!(
        maven.contains("https://maven.cloudsmith.io/p6m-dev/acme/"),
        "Maven for acme: {}",
        maven
    );
    assert!(
        maven.contains("<username>cs-user</username>")
            && maven.contains("<password>cs-key</password>")
    );
    let npm = s.read(".npmrc");
    assert!(
        npm.contains("registry=https://npm.cloudsmith.io/p6m-dev/acme/"),
        "npm for acme on Cloudsmith: {}",
        npm
    );
    assert!(npm.contains("_authToken=cs-key"), "npm credential: {}", npm);
    let auth = s.read(&format!("{}/auth.toml", POETRY));
    assert!(
        auth.contains("username = \"cs-user\"") && auth.contains("password = \"cs-key\""),
        "Poetry credentials: {}",
        auth
    );
    let config = s.read(&format!("{}/config.toml", POETRY));
    assert!(
        config.contains("https://python.cloudsmith.io/p6m-dev/acme/"),
        "Poetry for acme on Cloudsmith: {}",
        config
    );

    let cargo = s.read(".cargo/credentials.toml");
    assert!(
        cargo.contains("[registries.acme]") && cargo.contains("[registries.acme-cargo-local]"),
        "Cargo in Artifactory's form: {}",
        cargo
    );
    assert!(
        !cargo.contains("cs-key") && !cargo.contains("cloudsmith"),
        "Cargo isn't given Cloudsmith's credential: {}",
        cargo
    );

    for f in settings_files() {
        assert!(
            !s.read(&f).contains("existing content"),
            "{} replaced whole",
            f
        );
    }
}

// ContextMissingCredentials, example: ARTIFACTORY_IDENTITY_TOKEN isn't set; p6m context in
// ~/orgs/acme reports an error naming it, exits with error_exit_status (1), writes no file.
#[test]
fn context_missing_credentials_names_the_variable_and_writes_nothing() {
    let mut s = Sandbox::new();
    s.env("ARTIFACTORY_USERNAME", "dev@example.com");
    let acme = s.dir("orgs/acme");
    let r = s.run_in(&acme, &["context"]);
    assert!(
        r.stderr.contains("ERROR:") && r.stderr.contains("ARTIFACTORY_IDENTITY_TOKEN"),
        "error names the variable: {:?}",
        r.stderr
    );
    assert_eq!(r.code, Some(ERROR_EXIT_STATUS), "exit status");
    for f in settings_files() {
        assert!(!s.exists(&f), "{} must not be written", f);
    }
}

// ContextMissingCloudsmithCredentials, example: CLOUDSMITH_API_KEY isn't set; p6m context
// --provider cloudsmith in ~/orgs/acme reports an error naming it, exits with error_exit_status
// (1), and writes no settings file.
#[test]
fn context_missing_cloudsmith_credentials_names_the_variable_and_writes_nothing() {
    let mut s = Sandbox::new();
    s.env("CLOUDSMITH_USERNAME", "cs-user");
    let acme = s.dir("orgs/acme");
    let r = s.run_in(&acme, &["context", "--provider", "cloudsmith"]);
    assert!(
        r.stderr.contains("ERROR:") && r.stderr.contains("CLOUDSMITH_API_KEY"),
        "error names the variable: {:?}",
        r.stderr
    );
    assert_eq!(r.code, Some(ERROR_EXIT_STATUS), "exit status");
    for f in settings_files() {
        assert!(!s.exists(&f), "{} must not be written", f);
    }
}

/// Every settings file, concatenated, so two runs can be compared whole.
fn written(s: &Sandbox) -> String {
    settings_files()
        .iter()
        .map(|f| format!("=== ~/{}\n{}\n", f, s.read(f)))
        .collect()
}

/// The four tools' settings are written for organization acme and Artifactory, with
/// dev@example.com and t0k as the credentials.
fn assert_artifactory_acme(s: &Sandbox, case: &str) {
    let maven = s.read(".m2/settings.xml");
    assert!(
        maven.contains("https://p6m.jfrog.io/artifactory/acme-libs-release"),
        "{}: Maven for acme: {}",
        case,
        maven
    );
    assert!(
        maven.contains("<username>dev@example.com</username>")
            && maven.contains("<password>t0k</password>"),
        "{}: Maven credentials: {}",
        case,
        maven
    );
    let npm = s.read(".npmrc");
    assert!(
        npm.lines()
            .any(|l| l == "registry=https://p6m.jfrog.io/artifactory/api/npm/acme-npm/"),
        "{}: npm for acme: {}",
        case,
        npm
    );
    // base64("dev@example.com:t0k")
    assert!(
        npm.contains("_auth=ZGV2QGV4YW1wbGUuY29tOnQwaw=="),
        "{}: npm credentials: {}",
        case,
        npm
    );
    let auth = s.read(&format!("{}/auth.toml", POETRY));
    assert!(
        auth.contains("[http-basic.acme_pypi]")
            && auth.contains("username = \"dev@example.com\"")
            && auth.contains("password = \"t0k\""),
        "{}: Poetry credentials: {}",
        case,
        auth
    );
    let config = s.read(&format!("{}/config.toml", POETRY));
    assert!(
        config.contains("https://p6m.jfrog.io/artifactory/api/pypi/acme-pypi/"),
        "{}: Poetry for acme: {}",
        case,
        config
    );
    let cargo = s.read(".cargo/credentials.toml");
    assert!(
        cargo.contains("[registries.acme]") && cargo.contains("token = \"Bearer t0k\""),
        "{}: Cargo for acme: {}",
        case,
        cargo
    );
}

// SwitchContext, example "switching to the organization you're in": with ARTIFACTORY_USERNAME and
// ARTIFACTORY_IDENTITY_TOKEN set, p6m context in ~/orgs/acme/web writes the Maven, npm, Poetry
// and Cargo settings for acme and Artifactory, with those credentials.
#[test]
fn switch_context_writes_settings_for_the_organization_you_are_in() {
    let mut s = Sandbox::new();
    artifactory(&mut s);
    let web = s.dir("orgs/acme/web");
    let r = s.run_in(&web, &["context"]);
    assert_eq!(r.code, Some(0), "stderr {:?}", r.stderr);
    assert_artifactory_acme(&s, "in ~/orgs/acme/web");
}

// SwitchContext, example "naming an organization from anywhere": with the same variables set,
// p6m context --org acme in /tmp writes the same four settings files for acme.
#[test]
fn switch_context_names_an_organization_from_anywhere() {
    let mut s = Sandbox::new();
    artifactory(&mut s);
    let tmp = s.dir("tmp");
    let r = s.run_in(&tmp, &["context", "--org", "acme"]);
    assert_eq!(r.code, Some(0), "stderr {:?}", r.stderr);
    assert_artifactory_acme(&s, "--org acme in /tmp");
}

// ContextOrganization, example "the organization comes from the directory": in ~/orgs/acme or
// anywhere below it, p6m context with no --org sets up acme: every file is what --org acme writes.
#[test]
fn context_organization_comes_from_the_directory() {
    let mut s = Sandbox::new();
    artifactory(&mut s);
    s.run(&["context", "--org", "acme"]);
    let want = written(&s);
    assert!(
        want.contains("acme-npm"),
        "--org acme writes acme's settings: {}",
        want
    );
    for rel in ["orgs/acme", "orgs/acme/web", "orgs/acme/web/src/main"] {
        let mut s = Sandbox::new();
        artifactory(&mut s);
        let dir = s.dir(rel);
        let r = s.run_in(&dir, &["context"]);
        assert_eq!(r.code, Some(0), "in ~/{}: stderr {:?}", rel, r.stderr);
        assert_eq!(written(&s), want, "in ~/{}: the organization is acme", rel);
    }
}

// ContextOrganization, example "--org wins": in ~/orgs/acme/web, p6m context --org globex sets up
// globex: every file is what --org globex writes, and none names acme.
#[test]
fn context_organization_org_flag_wins() {
    let mut s = Sandbox::new();
    artifactory(&mut s);
    s.run(&["context", "--org", "globex"]);
    let want = written(&s);
    let mut s = Sandbox::new();
    artifactory(&mut s);
    let web = s.dir("orgs/acme/web");
    s.run_in(&web, &["context", "--org", "globex"]);
    let got = written(&s);
    assert!(
        got.contains("globex-npm") && !got.contains("acme"),
        "the organization is globex: {}",
        got
    );
    assert_eq!(
        got, want,
        "--org globex in ~/orgs/acme/web writes what --org globex writes"
    );
}
