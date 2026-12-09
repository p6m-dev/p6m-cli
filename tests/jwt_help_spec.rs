//! Spec tests for spec/local-tools.allium r52: the `--expire-days` help of
//! InsecureToken. The tilt clauses of r49 are tested in
//! tests/local_tools_spec_tilt.rs. They run the binary the way the pins do (see
//! tests/common/mod.rs).
#![cfg(unix)]
mod common;
use common::*;

// ---------------------------------------------------------------- InsecureToken

// InsecureToken, example "the help".
#[test]
fn insecure_token_the_help() {
    let s = Sandbox::new();
    let r = s.run(&["jwt", "insecure", "--help"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    let line = r
        .stdout
        .lines()
        .find(|l| l.contains("--expire-days"))
        .unwrap_or_else(|| panic!("{}", r.stdout));
    assert!(
        line.contains("An integer in days that must be 1 or more"),
        "{}",
        line
    );
    assert!(!r.stdout.contains("greater than 1"), "{}", r.stdout);
}
