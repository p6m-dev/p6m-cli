//! Spec tests for spec/repos.allium r18-r27: `p6m repos`. One test per
//! acceptance example that can run offline, named after the clause. They run the binary the way
//! the pins do (see tests/common/mod.rs).
//!
//! Every GitHub call goes to api.github.com through octocrab, and nothing (no variable, no flag)
//! points it elsewhere. So the examples that need GitHub to answer are not tested here: all of
//! PullRepositories and PullFailureGoesOn, the first two PruneRepositories examples, the real
//! create/commit/push of PushRepositories and the real delete of DeleteRepositories. What is
//! tested is everything before the first request: the token check, the folder checks, the
//! prompts (through a terminal from script(1)), and the dry-run paths that never call GitHub.
//! `GITHUB_TOKEN` is a placeholder; octocrab is built but never called on these paths.
#![cfg(unix)]
mod common;
use common::*;

/// config error_exit_status = 1, from context.allium (it was 0
/// through the import).
const ERROR_EXIT_STATUS: i32 = 1;
/// config usage_exit_status = 2.
const USAGE_EXIT_STATUS: i32 = 2;

const ENTER: &str = "\r";

fn with_token() -> Sandbox {
    let mut s = Sandbox::new();
    s.env("GITHUB_TOKEN", "spec-placeholder-not-a-token");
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

// ---------------------------------------------------------------- ReposNeedToken

#[test]
fn repos_need_token_for_pull_prune_and_delete() {
    let s = Sandbox::new();
    s.dir("orgs/my-example-org/web");
    let org = s.home.join("orgs/my-example-org");
    for args in [
        &["repos", "pull"][..],
        &["repos", "prune", "--org", "acme"],
        &["repos", "delete"],
    ] {
        let r = s.run_in(&org, args);
        assert_eq!(
            r.code,
            Some(ERROR_EXIT_STATUS),
            "{args:?}: {}",
            r.transcript()
        );
        assert!(
            r.stderr.starts_with(
                "ERROR: GITHUB_TOKEN env variable must be set with a classic personal token."
            ),
            "{args:?}: {}",
            r.stderr
        );
        // Nothing else happens: one ERROR line and no other log line.
        let logged = |p: &str| r.stderr.lines().filter(|l| l.starts_with(p)).count();
        assert_eq!(
            (logged("ERROR: "), logged("WARN: "), logged("INFO: ")),
            (1, 0, 0),
            "{}",
            r.stderr
        );
        assert_eq!(r.stdout, "", "{}", format!("{args:?}"));
    }
    assert!(!s.exists("orgs/my-example-org/web/.git"));
}

#[test]
fn repos_need_token_but_not_for_push() {
    // requires: command != "push": push checks its folder first, not the token.
    let s = Sandbox::new();
    assert_error(
        &s.run(&["repos", "push"]),
        "You must be within your local ~/orgs/ directory.",
    );
}

// ---------------------------------------------------------------- ReposAlone

#[test]
fn repos_alone_is_an_error() {
    let s = Sandbox::new();
    assert_error(&s.run(&["repos"]), "No repo command given");
}

// ---------------------------------------------------------------- PruneRepositories

#[test]
fn prune_repositories_no_checkout() {
    let s = with_token();
    let r = s.run(&["repos", "prune", "--org", "acme"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    assert_eq!(
        r.stderr,
        "INFO: No local checkout for acme; nothing to prune.\n"
    );
    assert!(!s.exists("orgs/acme"));
}

// ---------------------------------------------------------------- PruneNeedsOrganization

#[test]
fn prune_needs_organization_outside_an_organization() {
    let s = with_token();
    let msg =
        "Could not determine organization. Pass --org <name> or run from within ~/orgs/<org>/.";
    assert_error(&s.run(&["repos", "prune"]), msg);
    let root = s.dir("orgs");
    assert_error(&s.run_in(&root, &["repos", "prune"]), msg);
}

// ---------------------------------------------------------------- PushRepositories

#[test]
fn push_repositories_new_repository_dry_run() {
    // The real create, commit and push need GitHub; --dry-run walks the same steps and logs them.
    let s = with_token();
    let repo = s.dir("orgs/acme/web");
    s.file("orgs/acme/web/README.md", "web\n");
    let r = s.run_tty(&repo, &["repos", "push", "--dry-run"], &[ENTER]);
    let out = &r.stdout;
    assert!(
        out.contains("Are you sure you want to push https://github.com/acme/web?"),
        "{}",
        format!("{out}")
    );
    let creating = out
        .find("INFO: Creating https://github.com/acme/web")
        .unwrap_or_else(|| panic!("{out}"));
    let init = out
        .find("INFO: Initializing")
        .unwrap_or_else(|| panic!("not a git repository yet: {out}"));
    let push = out.find("INFO: Pushing").unwrap_or_else(|| panic!("{out}"));
    assert!(creating < init && init < push, "{}", format!("{out}"));
    assert!(!s.exists("orgs/acme/web/.git"), "a dry run changes nothing");
}

#[test]
fn push_repositories_from_an_organization() {
    let s = Sandbox::new();
    s.dir("orgs/acme/web");
    s.dir("orgs/acme/api/.git");
    let org = s.home.join("orgs/acme");

    // Select nothing, then take the confirmation's default.
    let r = s.run_tty(&org, &["repos", "push"], &[ENTER, ENTER]);
    let out = &r.stdout;
    assert!(out.contains("Repos to push:"), "{}", format!("{out}"));
    assert!(out.contains("web"), "{}", format!("web is offered: {out}"));
    assert!(
        !out.contains("api"),
        "{}",
        format!("api is a git repository, so it isn't offered: {out}")
    );
    assert!(
        out.contains("Are you sure you want to push these directories?"),
        "{}",
        format!("{out}")
    );
    assert!(
        out.contains("(y/N)"),
        "{}",
        format!("the confirmation defaults to no: {out}")
    );
    assert!(
        !out.contains("INFO: Creating"),
        "{}",
        format!("nothing pushed: {out}")
    );
    assert!(!s.exists("orgs/acme/web/.git"));

    let r = s.run_tty(&org, &["repos", "push", "--all"], &[ENTER, ENTER]);
    assert!(
        r.stdout.contains("web") && r.stdout.contains("api"),
        "--all offers both: {}",
        r.stdout
    );
}

// PushRepositories, example "no --org" (r55): p6m repos push --org acme is a
// usage error (exit 2), from anywhere; push takes no --org.
#[test]
fn push_repositories_no_org_flag() {
    let s = Sandbox::new();
    let org = s.dir("orgs/acme");
    s.dir("orgs/acme/web");
    for place in [s.home.clone(), org.clone(), org.join("web")] {
        for args in [
            &["repos", "push", "--org", "acme"][..],
            &["repos", "push", "-o", "acme"],
        ] {
            let r = s.run_in(&place, args);
            let at = format!("{args:?} in {}", place.display());
            assert_eq!(
                r.code,
                Some(USAGE_EXIT_STATUS),
                "{}",
                format!("{at}: {}", r.transcript())
            );
            assert!(
                !r.stderr.contains("ERROR:"),
                "{}",
                format!("{at}: a usage error, not an error: {}", r.transcript())
            );
            assert!(
                !s.exists("orgs/acme/web/.git"),
                "{}",
                format!("{at}: nothing pushed")
            );
        }
    }
}

// ---------------------------------------------------------------- PushNeedsFolder

#[test]
fn push_needs_folder_nowhere_to_push_from() {
    let s = Sandbox::new();
    let root = s.dir("orgs");
    assert_error(
        &s.run_in(&root, &["repos", "push"]),
        "You must be within an organization or repository within ~/orgs/ for this command to work.",
    );
    assert_error(
        &s.run(&["repos", "push"]),
        "You must be within your local ~/orgs/ directory.",
    );
}

// ---------------------------------------------------------------- DeleteRepositories

#[test]
fn delete_repositories_in_an_example_organization_dry_run() {
    // The real delete needs GitHub; --dry-run confirms and logs it without the request.
    let s = with_token();
    let repo = s.dir("orgs/my-example-org/web");
    let r = s.run_tty(&repo, &["repos", "delete", "--dry-run"], &["y", ENTER]);
    let out = &r.stdout;
    assert!(
        out.contains("Are you sure you want to delete https://github.com/my-example-org/web?"),
        "{}",
        format!("{out}")
    );
    assert!(
        out.contains("WARN: Deleting https://github.com/my-example-org/web"),
        "{}",
        format!("{out}")
    );
}

#[test]
fn delete_repositories_refused() {
    let s = with_token();
    for dir in ["orgs/acme", "orgs/playstation-x/web"] {
        let d = s.dir(dir);
        assert_error(
            &s.run_in(&d, &["repos", "delete"]),
            "Repositories can only be deleted from 'example' organizations",
        );
    }
}

#[test]
fn delete_repositories_outside_orgs() {
    let s = with_token();
    let r = s.run(&["repos", "delete", "--dry-run"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    assert_eq!(
        r.stderr,
        "WARN: Dry run mode... nothing will actually be deleted\n"
    );
    assert_eq!(r.stdout, "");
}
