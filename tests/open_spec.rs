//! Spec tests for spec/orgs.allium r13-r15: the `p6m open` rules those
//! revisions changed. One test per acceptance example, named after the clause. They run the
//! binary the way the pins do (see tests/common/mod.rs), alongside tests/orgs_spec.rs (task 26).
//!
//! r13-r15 closed both of r12's open questions (r55 then dropped argocd's environment): OpenOutsideOrgs replaced OpenGitHubOutsideOrgs
//! (every `p6m open` outside ~/orgs is an error), OpenArgoCDPage ignores the environment, and
//! OpenNeedsOrganization now covers only ~/orgs itself. OpenGitHubPage changed only a `from:`
//! line, so it has no new test here.
//!
//! The browser is a stub. On Linux, webbrowser runs `$BROWSER <url>`, and `BROWSER` names a
//! stub on the sandbox PATH that writes the URL to `~/opened`; with the sandbox PATH nothing
//! else can open. On macOS webbrowser goes through LaunchServices, which no stub can stand in
//! for, so these tests are Linux-only: run them in a Linux container on a Mac.
//!
//! PageAddress is a contract: the code decides each page's address. So the tests check which
//! organization a page is for, and which pages are the same page, never the address itself.
//!
//! Debug builds: `p6m open argocd` used to read an argument id that was never defined, which
//! clap's debug assertions turned into a panic (survey oddity 6; pins #53, #54). Work order 29
//! removes that read, so these tests run in every build profile again.
#![cfg(target_os = "linux")]
mod common;
use common::*;
use std::path::Path;
use std::time::{Duration, Instant};

/// config error_exit_status = 1, from context.allium (it was 0
/// through the import).
const ERROR_EXIT_STATUS: i32 = 1;
/// config usage_exit_status = 2.
const USAGE_EXIT_STATUS: i32 = 2;

/// Organization and repository names chosen so neither appears inside any fixed text of an
/// address by accident.
const ORG: &str = "zqacme";
const REPO: &str = "zqrocket";

/// A sandbox whose browser is the recording stub.
fn sandbox() -> Sandbox {
    let mut s = Sandbox::new();
    s.stub("browser", r#"printf '%s\n' "$@" > "$HOME/opened""#);
    let stub = format!("{}/browser", s.path);
    s.env("BROWSER", &stub);
    s
}

/// What `p6m open <args>` run in `cwd` opened, or `None` when it opened no page.
struct Opened {
    run: Run,
    page: Option<String>,
}

fn open_in(s: &Sandbox, cwd: &Path, args: &[&str]) -> Opened {
    let _ = std::fs::remove_file(s.home.join("opened"));
    let mut full = vec!["open"];
    full.extend_from_slice(args);
    let run = s.run_in(cwd, &full);
    // The browser is spawned in the background: wait for its line, or long enough to be sure
    // there won't be one.
    let wait = Instant::now();
    let page = loop {
        if let Ok(text) = std::fs::read_to_string(s.home.join("opened")) {
            if text.ends_with('\n') {
                break Some(text.trim_end().to_string());
            }
        }
        if wait.elapsed() > Duration::from_millis(1500) {
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    Opened { run, page }
}

/// The page `p6m open <args>` opened from `cwd`; fails the test if it opened none.
fn page(s: &Sandbox, cwd: &Path, args: &[&str]) -> String {
    let o = open_in(s, cwd, args);
    match o.page {
        Some(p) => p,
        None => panic!(
            "p6m open {args:?} in {} opened no page: {}",
            cwd.display(),
            o.run.transcript()
        ),
    }
}

/// Checks that `p6m open <args>` in `place` reported an error, exited with error_exit_status
/// and opened no page.
fn assert_open_refused(s: &Sandbox, place: &Path, args: &[&str]) {
    let o = open_in(s, place, args);
    let at = format!("{args:?} in {}", place.display());
    assert!(
        o.run.stderr.contains("ERROR:"),
        "{at}: error reported: {}",
        o.run.transcript()
    );
    assert_eq!(
        o.run.code,
        Some(ERROR_EXIT_STATUS),
        "{at}: exit status: {}",
        o.run.transcript()
    );
    assert_eq!(o.page, None, "{at}: no page opened");
}

// OpenOutsideOrgs, example "GitHub outside ~/orgs": in /tmp, p6m open github (or any other
// p6m open subcommand) reports an error, exits with error_exit_status (1) and opens no page.
// ~/orgs exists and holds an organization, so nothing is missing but the developer's place.
#[test]
fn open_outside_orgs_reports_error_and_opens_nothing() {
    let s = sandbox();
    s.dir(&format!("orgs/{ORG}/{REPO}"));
    let tmp = s.dir("tmp");
    for which in ["github", "gh", "artifactory", "af", "argocd", "argo", "acd"] {
        assert_open_refused(&s, &tmp, &[which]);
    }
    assert_open_refused(&s, &s.home.clone(), &["github"]);
}

// OpenNeedsOrganization, example "no organization to open" (r15: ~/orgs itself only): in
// ~/orgs, p6m open artifactory or p6m open argocd reports an error, exits with
// error_exit_status and opens no page.
#[test]
fn open_needs_organization_at_orgs_itself() {
    let s = sandbox();
    let orgs = s.dir("orgs");
    s.dir(&format!("orgs/{ORG}"));
    for which in ["artifactory", "argocd"] {
        assert_open_refused(&s, &orgs, &[which]);
    }
}

// OpenArgoCDPage, example "ArgoCD for an organization": in ~/orgs/acme, p6m open argocd (or
// argo, or acd) opens acme's ArgoCD.
#[test]
fn open_argocd_page_for_an_organization() {
    let s = sandbox();
    let org = s.dir(&format!("orgs/{ORG}"));
    let argocd = page(&s, &org, &["argocd"]);
    assert!(argocd.contains(ORG), "{}", argocd);
    assert!(argocd.starts_with("https://"), "a web page: {}", argocd);
    assert_ne!(
        argocd,
        page(&s, &org, &["github"]),
        "ArgoCD is not the GitHub page"
    );
    assert_ne!(
        argocd,
        page(&s, &org, &["artifactory"]),
        "ArgoCD is not Artifactory"
    );
    for alias in ["argo", "acd"] {
        assert_eq!(
            page(&s, &org, &[alias]),
            argocd,
            "{alias} opens the same page"
        );
    }
    assert_eq!(
        open_in(&s, &org, &["argocd"]).run.code,
        Some(0),
        "success exits 0"
    );
}

// OpenArgoCDPage, example "no environment" (r55): in ~/orgs/acme, p6m open
// argocd prod (or dev, or staging) is a usage error (exit 2) and no page opens.
#[test]
fn open_argocd_page_no_environment() {
    let s = sandbox();
    let org = s.dir(&format!("orgs/{ORG}"));
    for env in ["prod", "dev", "staging"] {
        let o = open_in(&s, &org, &["argocd", env]);
        assert_eq!(
            o.run.code,
            Some(USAGE_EXIT_STATUS),
            "argocd {env}: {}",
            o.run.transcript()
        );
        assert_eq!(o.page, None, "argocd {env}: no page opened");
    }
}

// OpenCommand, guarantee CommandLine (r55): p6m open argocd|argo|acd opens the page for the
// folder and takes no argument, from a repository too.
#[test]
fn open_command_argocd_takes_no_argument() {
    let s = sandbox();
    let repo = s.dir(&format!("orgs/{ORG}/{REPO}"));
    let argocd = page(&s, &repo, &["argocd"]);
    assert!(
        argocd.contains(ORG),
        "for the folder's organization: {}",
        argocd
    );
    for args in [
        &["argocd", "dev"][..],
        &["argo", "staging"],
        &["acd", "prod"],
    ] {
        let o = open_in(&s, &repo, args);
        assert_eq!(
            o.run.code,
            Some(USAGE_EXIT_STATUS),
            "{args:?}: {}",
            o.run.transcript()
        );
        assert_eq!(o.page, None, "{args:?}: no page opened");
    }
}
