//! Pins: `p6m repositories` and `p6m tilt`, on every path that stops before the network or
//! before a prompt needs a terminal. `GITHUB_TOKEN` is a placeholder; octocrab is built but
//! never called on these paths. See tests/common/mod.rs.
#![cfg(unix)]
mod common;
use common::*;

fn with_token() -> Sandbox {
    let mut s = Sandbox::new();
    s.env("GITHUB_TOKEN", "pin-placeholder-not-a-token");
    s
}

#[test]
fn pin_repos_prune_needs_an_organization() {
    let s = with_token();
    pin_run("repos_prune_no_org", &s.run(&["repos", "prune"]));
    let root = s.dir("orgs");
    pin_run(
        "repos_prune_at_orgs_root",
        &s.run_in(&root, &["repos", "prune"]),
    );
}

#[test]
fn pin_repos_prune_without_local_checkout_does_nothing() {
    let s = with_token();
    pin_run(
        "repos_prune_no_checkout",
        &s.run(&["repos", "prune", "--org", "acme"]),
    );
}

#[test]
fn pin_repos_push_outside_orgs_is_an_error() {
    let s = Sandbox::new();
    pin_run("repos_push_outside_orgs", &s.run(&["repos", "push"]));
}

#[test]
fn pin_repos_push_at_orgs_root_is_an_error() {
    let s = Sandbox::new();
    let root = s.dir("orgs");
    pin_run(
        "repos_push_at_orgs_root",
        &s.run_in(&root, &["repos", "push"]),
    );
}

#[test]
/// Without a terminal the prompt fails, and that is an error, as for a single repository.
fn pin_repos_push_org_without_terminal_is_a_prompt_error() {
    let s = Sandbox::new();
    s.dir("orgs/acme/new-repo");
    let org = s.home.join("orgs/acme");
    pin_run("repos_push_org_no_tty", &s.run_in(&org, &["repos", "push"]));
    assert!(!s.exists("orgs/acme/new-repo/.git"));
}

#[test]
fn pin_repos_push_repo_without_terminal_is_a_prompt_error() {
    let s = Sandbox::new();
    let repo = s.dir("orgs/acme/new-repo");
    pin_run(
        "repos_push_repo_no_tty",
        &s.run_in(&repo, &["repos", "push"]),
    );
    assert!(!s.exists("orgs/acme/new-repo/.git"));
}

#[test]
fn pin_repos_delete_refused_outside_example_orgs() {
    let s = with_token();
    let org = s.dir("orgs/acme");
    pin_run(
        "repos_delete_refused_org",
        &s.run_in(&org, &["repos", "delete"]),
    );
    let repo = s.dir("orgs/acme/r");
    pin_run(
        "repos_delete_refused_repo",
        &s.run_in(&repo, &["repos", "delete"]),
    );
}

#[test]
fn pin_tilt_without_subcommand_is_an_error() {
    let s = Sandbox::new();
    pin_run("tilt_no_subcommand", &s.run(&["tilt"]));
}

#[test]
fn pin_tilt_generate_at_orgs_root_does_nothing() {
    let s = Sandbox::new();
    let root = s.dir("orgs");
    pin_run(
        "tilt_generate_at_orgs_root",
        &s.run_in(&root, &["tilt", "generate"]),
    );
}

#[test]
fn pin_tilt_generate_without_terminal_writes_nothing() {
    let s = Sandbox::new();
    s.file("orgs/acme/app/Tiltfile", "# app\n");
    let org = s.home.join("orgs/acme");
    pin_run("tilt_generate_no_tty", &s.run_in(&org, &["tilt", "gen"]));
    assert!(!s.exists("orgs/acme/Tiltfile"));
}

// tilt generate with a terminal, through script(1). Which selection writes the Tiltfile is
// tested in tests/local_tools_spec_tilt.rs (TiltGenerate, TiltNothingSelected; pins #120, #121
// retired).

const ENTER: &str = "\r";
const SPACE: &str = " ";

fn tilt_org() -> Sandbox {
    let s = Sandbox::new();
    s.file("orgs/acme/app/Tiltfile", "# app\n");
    s.file("orgs/acme/api/Tiltfile", "# api\n");
    s.dir("orgs/acme/no-tilt");
    s
}

/// The last line of the terminal output: the log line after the prompt closes.
fn last_line(r: &Run) -> String {
    r.stdout
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .last()
        .unwrap_or("")
        .to_string()
}

#[test]
fn pin_tilt_generate_offers_only_repos_with_a_tiltfile() {
    let s = tilt_org();
    let org = s.home.join("orgs/acme");
    let r = s.run_tty(&org, &["tilt", "generate"], &[ENTER]);
    assert!(
        r.stdout.contains("Applications to include:"),
        "{}",
        r.stdout
    );
    assert!(
        r.stdout.contains("acme/api") && r.stdout.contains("acme/app"),
        "{}",
        r.stdout
    );
    assert!(!r.stdout.contains("no-tilt"), "{}", r.stdout);
    // Sorted: api is listed before app.
    assert!(
        r.stdout.find("acme/api").unwrap() < r.stdout.find("acme/app").unwrap(),
        "{}",
        r.stdout
    );
}
