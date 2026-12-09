//! Spec tests for spec/repos.allium r31-r33: PushNeedsToken and
//! DeleteOutsideOrgs. One test per acceptance example, named after the clause. They run the
//! binary the way the pins do (see tests/common/mod.rs).
//!
//! Not tested: the new "pull --prune --dry-run" example of PruneRepositories. It needs GitHub to
//! list the organization's repositories before anything is offered, and nothing points octocrab
//! anywhere but api.github.com (the same limit tests/repos_spec.rs records for "pruning").
#![cfg(unix)]
mod common;
use common::*;

/// config error_exit_status = 1, from context.allium (it was 0
/// through the import).
const ERROR_EXIT_STATUS: i32 = 1;

const ENTER: &str = "\r";

const TOKEN_ERROR: &str =
    "ERROR: GITHUB_TOKEN env variable must be set with a classic personal token.";

// ---------------------------------------------------------------- PushNeedsToken

#[test]
fn push_needs_token_push_without_a_token() {
    for args in [&["repos", "push"][..], &["repos", "push", "--dry-run"]] {
        let s = Sandbox::new();
        let repo = s.dir("orgs/acme/web");
        s.file("orgs/acme/web/README.md", "web\n");
        // The confirmation defaults to yes, so Enter confirms.
        let r = s.run_tty(&repo, args, &[ENTER]);
        let out = &r.stdout;
        assert_eq!(
            r.code,
            Some(ERROR_EXIT_STATUS),
            "{args:?}: {}",
            r.transcript()
        );
        assert!(
            out.contains("Are you sure you want to push https://github.com/acme/web?"),
            "{:?}: {}",
            args,
            out
        );
        assert!(out.contains(TOKEN_ERROR), "{:?}: {}", args, out);
        assert!(
            !out.contains("INFO: Initializing"),
            "{:?}: nothing initialized: {}",
            args,
            out
        );
        assert!(
            !out.contains("INFO: Pushing"),
            "{:?}: nothing pushed: {}",
            args,
            out
        );
        assert!(
            !s.exists("orgs/acme/web/.git"),
            "{:?}: nothing committed",
            args
        );
    }
}

#[test]
fn push_needs_token_push_without_a_token_declined() {
    let s = Sandbox::new();
    let repo = s.dir("orgs/acme/web");
    let r = s.run_tty(&repo, &["repos", "push"], &["n", ENTER]);
    let out = &r.stdout;
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    assert!(
        out.contains("Are you sure you want to push https://github.com/acme/web?"),
        "{}",
        out
    );
    assert!(!out.contains("ERROR"), "no error reported: {}", out);
    assert!(!out.contains("INFO: Creating"), "nothing happens: {}", out);
    assert!(!s.exists("orgs/acme/web/.git"));
}

// ---------------------------------------------------------------- DeleteOutsideOrgs

#[test]
fn delete_outside_orgs_outside_orgs() {
    let mut s = Sandbox::new();
    s.env("GITHUB_TOKEN", "spec-placeholder-not-a-token");
    let elsewhere = s.dir("tmp/web");
    s.file("tmp/web/README.md", "web\n");

    let r = s.run_in(&elsewhere, &["repos", "delete"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    assert_eq!(r.stderr, "", "no error reported");
    assert_eq!(r.stdout, "");

    let r = s.run_in(&elsewhere, &["repos", "delete", "--dry-run"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    assert_eq!(
        r.stderr,
        "WARN: Dry run mode... nothing will actually be deleted\n"
    );
    assert_eq!(r.stdout, "");

    assert_eq!(s.read("tmp/web/README.md"), "web\n", "nothing deleted");
}
