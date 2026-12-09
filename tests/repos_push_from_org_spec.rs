//! Spec tests for spec/repos.allium r35-r36: the quote r36 gives
//! PushNeedsToken, "It asks its questions before it checks for `GITHUB_TOKEN`; without the token,
//! it reports the same error when it reaches the first repository to push, and pushes nothing."
//!
//! The repository-level examples are in tests/repos_push_delete_spec.rs. This adds the organization level:
//! both questions come first, then one error at the first selected repository, and the second is
//! never reached. Prompts get a terminal from script(1); see tests/common/mod.rs.
#![cfg(unix)]
mod common;
use common::*;

/// config error_exit_status = 1, from context.allium (it was 0
/// through the import).
const ERROR_EXIT_STATUS: i32 = 1;

const ENTER: &str = "\r";
/// Selects every option in an inquire multi-select.
const RIGHT: &str = "\x1b[C";

const TOKEN_ERROR: &str =
    "ERROR: GITHUB_TOKEN env variable must be set with a classic personal token.";

#[test]
fn push_needs_token_from_an_organization() {
    let s = Sandbox::new();
    s.dir("orgs/acme/api");
    s.dir("orgs/acme/web");
    let org = s.home.join("orgs/acme");
    let r = s.run_tty_after(
        &org,
        &["repos", "push"],
        &[
            ("Repos to push:", 1, RIGHT),
            ("[x] acme/web", 1, ENTER),
            ("(y/N)", 1, "y"),
            ("(y/N)", 1, ENTER),
        ],
    );
    let out = &r.stdout;
    assert_eq!(r.code, Some(ERROR_EXIT_STATUS), "{}", r.transcript());
    let select = out
        .find("Repos to push:")
        .unwrap_or_else(|| panic!("{}", out));
    let confirm = out
        .find("Are you sure you want to push these directories?")
        .unwrap_or_else(|| panic!("{}", out));
    let error = out
        .find(TOKEN_ERROR)
        .unwrap_or_else(|| panic!("no token error: {}", out));
    assert!(
        select < confirm && confirm < error,
        "both questions come before the token check: {}",
        out
    );
    assert_eq!(
        out.matches(TOKEN_ERROR).count(),
        1,
        "one error, at the first repository: {}",
        out
    );
    assert_eq!(
        out.matches("INFO: Creating").count(),
        1,
        "the second repository is never reached: {}",
        out
    );
    assert!(
        !out.contains("INFO: Initializing") && !out.contains("INFO: Pushing"),
        "nothing pushed: {}",
        out
    );
    assert!(
        !s.exists("orgs/acme/api/.git") && !s.exists("orgs/acme/web/.git"),
        "nothing committed"
    );
}
