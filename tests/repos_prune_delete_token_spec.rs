//! Spec tests for spec/repos.allium r49-r52: the prune dry run (PruneDryRun and the
//! `prune [--dry-run|-d]` surface), deletes only from 'example' organizations, and the
//! GITHUB_TOKEN error (ReposNeedToken). They run the binary the way the pins do (see tests/common/mod.rs).
//!
//! Not tested: PruneDryRun's two examples past the GitHub listing ("Would remove ~/orgs/acme/Old",
//! no prompt). Finding the stale folders needs GitHub to list the organization's repositories, and
//! nothing points octocrab anywhere but api.github.com (the limit tests/repos_spec.rs records). What
//! is tested is that prune takes --dry-run and -d, and what a dry run does before that request.
#![cfg(unix)]
mod common;
use common::*;

/// config error_exit_status = 1, from context.allium.
const ERROR_EXIT_STATUS: i32 = 1;

/// config docs_prefix, from workstation.allium.
const DOCS_PREFIX: &str = "https://developer.p6m.dev/docs/workstation";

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
fn repos_need_token_names_the_docs() {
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
        assert_eq!(
            // One line, with the error's cause after it on the same line (ErrorReporting).
            r.stderr.lines().next().unwrap_or_default(),
            format!(
                "ERROR: GITHUB_TOKEN env variable must be set with a classic personal token. See {DOCS_PREFIX}: environment variable not found"
            ),
            "{args:?}: {}",
            r.stderr
        );
        assert_eq!(
            r.stderr.lines().count(),
            1,
            "{args:?}: one line: {}",
            r.stderr
        );
        assert!(
            !r.stderr.contains("{DOCS_PREFIX}"),
            "{args:?}: no literal {{DOCS_PREFIX}}: {}",
            r.stderr
        );
        assert_eq!(r.stdout, "", "{args:?}");
    }
}

// ---------------------------------------------------------------- PruneDryRun

#[test]
fn prune_dry_run_is_accepted() {
    // prune [--org|-o ORG] [--dry-run|-d]. With no checkout there's nothing to list, so the dry
    // run reports that and stops before GitHub, as a real prune does.
    let s = with_token();
    for flag in ["--dry-run", "-d"] {
        let r = s.run(&["repos", "prune", "--org", "acme", flag]);
        assert_eq!(r.code, Some(0), "{flag}: {}", r.transcript());
        assert_eq!(
            r.stderr, "INFO: No local checkout for acme; nothing to prune.\n",
            "{}",
            flag
        );
        assert_eq!(r.stdout, "", "{}", flag);
    }
    let r = s.run(&["repos", "prune", "--help"]);
    assert!(r.stdout.contains("-d, --dry-run"), "{}", r.stdout);
}

#[test]
fn prune_dry_run_needs_token() {
    let s = Sandbox::new();
    s.dir("orgs/acme/Old/.git");
    let r = s.run(&["repos", "prune", "--org", "acme", "--dry-run"]);
    assert_eq!(r.code, Some(ERROR_EXIT_STATUS), "{}", r.transcript());
    assert!(
        r.stderr
            .starts_with("ERROR: GITHUB_TOKEN env variable must be set"),
        "{}",
        r.stderr
    );
    assert!(s.exists("orgs/acme/Old/.git"));
}

// ---------------------------------------------------------------- DeleteRepositories

#[test]
fn delete_repositories_refused_for_playstation() {
    // The playstation allowance is gone, from the organization's folder too.
    let s = with_token();
    for dir in ["orgs/acme", "orgs/playstation-x", "orgs/playstation-x/web"] {
        let d = s.dir(dir);
        s.dir("orgs/playstation-x/web");
        let r = s.run_in(&d, &["repos", "delete"]);
        assert_error(
            &r,
            "Repositories can only be deleted from 'example' organizations",
        );
    }
    assert!(s.exists("orgs/playstation-x/web"));
}
