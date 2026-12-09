//! Spec tests for spec/orgs.allium r9-r12: the ~/orgs layout and `p6m open`.
//! One test per acceptance example, named after the clause. They run the binary the way the pins
//! do (see tests/common/mod.rs).
//!
//! OpenGitHubOutsideOrgs and OpenArgoCDPage are tested in open_spec.rs and open_undefined_argument_spec.rs.
//!
//! The browser is a stub. On Linux, webbrowser runs `$BROWSER <url>`, and `BROWSER` names a
//! stub on the sandbox PATH that writes the URL to `~/opened`; with the sandbox PATH nothing
//! else can open. On macOS webbrowser goes through LaunchServices, which no stub can stand in
//! for, so these tests are Linux-only: run them in a Linux container on a Mac.
//!
//! PageAddress is a contract: the code decides each page's address. So the tests check which
//! organization and repository a page is for, and which pages are the same page, never the
//! address itself.
//!
//! Debug builds: `p6m open artifactory` and `p6m open argocd` used to read an argument id that
//! was never defined, which clap's debug assertions turned into a panic (survey oddity 6; pins
//! #53, #54). Work order 29 removes that read, so these tests run in every build profile again
//! (tests/open_undefined_argument_spec.rs shows the fix on any unix).
#![cfg(target_os = "linux")]
mod common;
use common::*;
use std::path::Path;
use std::time::{Duration, Instant};

/// config error_exit_status = 1, from context.allium (it was 0
/// through the import).
const ERROR_EXIT_STATUS: i32 = 1;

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

// FolderLevel, example "inside a repository": in ~/orgs/acme/web, or a folder below it, the
// level is repository web in organization acme. Seen through p6m open github, whose page
// depends on the level.
#[test]
fn folder_level_inside_a_repository() {
    let s = sandbox();
    let repo = s.dir(&format!("orgs/{ORG}/{REPO}"));
    let below = s.dir(&format!("orgs/{ORG}/{REPO}/src/deep"));
    let at_repo = page(&s, &repo, &["github"]);
    assert!(
        at_repo.contains(ORG) && at_repo.contains(REPO),
        "repository page names both: {}",
        at_repo
    );
    assert_eq!(
        page(&s, &below, &["github"]),
        at_repo,
        "a folder below the repository means the repository"
    );
}

// FolderLevel, example "inside an organization": in ~/orgs/acme the level is organization acme.
#[test]
fn folder_level_inside_an_organization() {
    let s = sandbox();
    s.dir(&format!("orgs/{ORG}/{REPO}"));
    let org = s.home.join(format!("orgs/{ORG}"));
    let at_org = page(&s, &org, &["github"]);
    assert!(
        at_org.contains(ORG),
        "organization page names it: {}",
        at_org
    );
    assert!(
        !at_org.contains(REPO),
        "organization page names no repository: {}",
        at_org
    );
    let at_repo = page(&s, &org.join(REPO), &["github"]);
    assert_ne!(
        at_org, at_repo,
        "organization and repository are different levels"
    );
}

// FolderLevel, example "at ~/orgs or outside it": the level is the enterprise. At ~/orgs that
// shows as the enterprise's GitHub page; in /tmp it shows as having no organization, the same as at ~/orgs.
#[test]
fn folder_level_at_orgs_or_outside_is_the_enterprise() {
    let s = sandbox();
    let orgs = s.dir("orgs");
    s.dir(&format!("orgs/{ORG}"));
    let enterprise = page(&s, &orgs, &["github"]);
    assert!(
        !enterprise.contains(ORG),
        "enterprise page names no organization: {}",
        enterprise
    );
    assert_ne!(
        enterprise,
        page(&s, &orgs.join(ORG), &["github"]),
        "enterprise is not the organization"
    );
    let tmp = s.dir("tmp");
    for place in [&orgs, &tmp] {
        let o = open_in(&s, place, &["artifactory"]);
        assert!(
            o.page.is_none(),
            "{}: no organization, so no page: {:?}",
            place.display(),
            o.page
        );
        assert!(
            o.run.stderr.contains("ERROR:"),
            "{}: {}",
            place.display(),
            o.run.transcript()
        );
    }
}

// OpenGitHubPage, example "GitHub for a repository": in ~/orgs/acme/web, p6m open github (or gh)
// opens web's GitHub page.
#[test]
fn open_github_page_for_a_repository() {
    let s = sandbox();
    let repo = s.dir(&format!("orgs/{ORG}/{REPO}"));
    let github = page(&s, &repo, &["github"]);
    assert!(github.contains(ORG) && github.contains(REPO), "{}", github);
    assert_eq!(page(&s, &repo, &["gh"]), github, "gh opens the same page");
    assert_eq!(
        open_in(&s, &repo, &["github"]).run.code,
        Some(0),
        "success exits 0"
    );
}

// OpenGitHubPage, example "GitHub for an organization": in ~/orgs/acme, p6m open gh opens acme's
// GitHub page.
#[test]
fn open_github_page_for_an_organization() {
    let s = sandbox();
    let org = s.dir(&format!("orgs/{ORG}"));
    let gh = page(&s, &org, &["gh"]);
    assert!(gh.contains(ORG), "{}", gh);
    assert_eq!(
        page(&s, &org, &["github"]),
        gh,
        "github opens the same page"
    );
}

// OpenGitHubPage, example "GitHub at ~/orgs": in ~/orgs, p6m open github opens the enterprise's
// GitHub page.
#[test]
fn open_github_page_at_orgs_is_the_enterprise() {
    let s = sandbox();
    let orgs = s.dir("orgs");
    s.dir(&format!("orgs/{ORG}/{REPO}"));
    let enterprise = page(&s, &orgs, &["github"]);
    assert!(
        !enterprise.contains(ORG) && !enterprise.contains(REPO),
        "{}",
        enterprise
    );
    assert!(
        enterprise.starts_with("https://"),
        "a web page: {}",
        enterprise
    );
}

// OpenArtifactoryPage, example "Artifactory for an organization": in ~/orgs/acme, p6m open
// artifactory (or af) opens acme's Artifactory repositories.
#[test]
fn open_artifactory_page_for_an_organization() {
    let s = sandbox();
    let org = s.dir(&format!("orgs/{ORG}"));
    let af = page(&s, &org, &["artifactory"]);
    assert!(af.contains(ORG), "{}", af);
    assert_ne!(
        af,
        page(&s, &org, &["github"]),
        "Artifactory is not the GitHub page"
    );
    assert_eq!(page(&s, &org, &["af"]), af, "af opens the same page");
}

// OpenArtifactoryPage, example "Artifactory from a repository": in ~/orgs/acme/web, p6m open af
// opens acme's Artifactory repositories, the same page as from ~/orgs/acme.
#[test]
fn open_artifactory_page_from_a_repository_is_the_organizations() {
    let s = sandbox();
    let repo = s.dir(&format!("orgs/{ORG}/{REPO}"));
    let from_repo = page(&s, &repo, &["af"]);
    assert_eq!(
        from_repo,
        page(&s, &s.home.join(format!("orgs/{ORG}")), &["af"])
    );
    assert!(
        !from_repo.contains(REPO),
        "organization level: {}",
        from_repo
    );
}

// OpenNeedsOrganization, example "no organization to open": in ~/orgs, or in /tmp, p6m open
// artifactory or p6m open argocd reports an error, exits with error_exit_status and opens no page.
#[test]
fn open_needs_organization_reports_error_and_opens_nothing() {
    let s = sandbox();
    let orgs = s.dir("orgs");
    s.dir(&format!("orgs/{ORG}"));
    let tmp = s.dir("tmp");
    for place in [&orgs, &tmp] {
        for which in ["artifactory", "argocd"] {
            let o = open_in(&s, place, &[which]);
            let at = format!("{which} in {}", place.display());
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
    }
}

// OpenCommand, guarantee CommandLine: github|gh, artifactory|af and argocd|argo|acd each open
// the page for the folder; every alias opens what its long name opens. (Which ArgoCD page is
// OpenArgoCDPage's; this checks only that it is for the folder's organization and that the
// aliases agree.)
#[test]
fn open_command_aliases_open_the_same_page() {
    let s = sandbox();
    let repo = s.dir(&format!("orgs/{ORG}/{REPO}"));
    for (name, aliases) in [
        ("github", &["gh"][..]),
        ("artifactory", &["af"]),
        ("argocd", &["argo", "acd"]),
    ] {
        let long = page(&s, &repo, &[name]);
        assert!(
            long.contains(ORG),
            "{} is for the folder's organization: {}",
            name,
            long
        );
        for alias in aliases {
            assert_eq!(
                page(&s, &repo, &[alias]),
                long,
                "{alias} opens what {name} opens"
            );
        }
    }
    let argocd = page(&s, &repo, &["argocd"]);
    assert_ne!(
        argocd,
        page(&s, &repo, &["artifactory"]),
        "ArgoCD is its own page"
    );
}
