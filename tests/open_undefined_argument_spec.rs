//! `p6m open argocd` and `p6m open artifactory` read
//! an argument id, `organization`, that the command never defines. clap's debug assertions turn
//! that read into a panic (exit 101), so a debug build breaks OpenArgoCDPage,
//! OpenArtifactoryPage, OpenNeedsOrganization and OpenOutsideOrgs (pins #53, #54, now retired).
//!
//! These tests need no browser: each runs where no page can open, so the command must report an
//! error and exit with error_exit_status, in any build profile. They run on every unix, unlike
//! tests/orgs_spec.rs and tests/open_spec.rs, whose browser stub works only on Linux.
#![cfg(unix)]
mod common;
use common::*;
use std::path::Path;

/// config error_exit_status = 1, from context.allium (it was 0
/// through the import).
const ERROR_EXIT_STATUS: i32 = 1;
/// config usage_exit_status = 2.
const USAGE_EXIT_STATUS: i32 = 2;

fn assert_refused_without_panic(s: &Sandbox, place: &Path, which: &str) {
    let r = s.run_in(place, &["open", which]);
    let at = format!("open {which} in {}", place.display());
    assert!(
        !r.stderr.contains("panicked"),
        "{at}: no panic: {}",
        r.transcript()
    );
    assert!(
        !r.stderr.contains("Mismatch between definition and access"),
        "{at}: {}",
        r.transcript()
    );
    assert!(
        r.stderr.contains("ERROR:"),
        "{at}: error reported: {}",
        r.transcript()
    );
    assert_eq!(
        r.code,
        Some(ERROR_EXIT_STATUS),
        "{at}: exit status: {}",
        r.transcript()
    );
}

// OpenNeedsOrganization, example "no organization to open": in ~/orgs, p6m open artifactory or
// p6m open argocd (and their aliases) reports an error and exits with error_exit_status. It
// reads no `organization` argument to find out (OpenArgoCDPage, OpenArtifactoryPage).
#[test]
fn open_needs_organization_reads_no_undefined_argument() {
    let s = Sandbox::new();
    let orgs = s.dir("orgs");
    s.dir("orgs/zqacme/zqrocket");
    for which in ["argocd", "argo", "acd", "artifactory", "af"] {
        assert_refused_without_panic(&s, &orgs, which);
    }
}

// OpenOutsideOrgs, example "GitHub outside ~/orgs": in /tmp, p6m open argocd or p6m open
// artifactory reports an error and exits with error_exit_status, in a debug build too.
#[test]
fn open_outside_orgs_argocd_and_artifactory_do_not_panic() {
    let s = Sandbox::new();
    s.dir("orgs/zqacme/zqrocket");
    let tmp = s.dir("tmp");
    for which in ["argocd", "artifactory"] {
        assert_refused_without_panic(&s, &tmp, which);
    }
}

// OpenArgoCDPage, example "no environment": p6m open argocd
// prod (or dev, or staging) is a usage error (exit 2). Run where no page could open (~/orgs
// itself and /tmp), so a build that still takes the argument reports the folder error instead
// and opens nothing. tests/open_spec.rs checks it in ~/orgs/acme on Linux.
#[test]
fn open_argocd_page_no_environment() {
    let s = Sandbox::new();
    let orgs = s.dir("orgs");
    s.dir("orgs/zqacme");
    let tmp = s.dir("tmp");
    for place in [&orgs, &tmp] {
        for args in [
            &["open", "argocd", "prod"][..],
            &["open", "argocd", "dev"],
            &["open", "argo", "staging"],
            &["open", "acd", "qa"],
        ] {
            let r = s.run_in(place, args);
            let at = format!("{args:?} in {}", place.display());
            assert_eq!(
                r.code,
                Some(USAGE_EXIT_STATUS),
                "{}",
                format!("{at}: usage error: {}", r.transcript())
            );
            assert!(
                !r.stderr.contains("ERROR:"),
                "{}",
                format!("{at}: no folder error: {}", r.transcript())
            );
            assert_eq!(r.stdout, "", "{}", format!("{at}"));
        }
    }
}
