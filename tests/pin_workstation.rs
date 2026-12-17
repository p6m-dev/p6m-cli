//! Pins: `p6m workstation`. Tools come from stubs on a controlled PATH. `check self` calls the
//! GitHub releases API, so it isn't pinned here. See tests/common/mod.rs.
#![cfg(unix)]
mod common;
use common::*;

/// Every tool any check runs.
const TOOLS: [&str; 12] = [
    "archetect",
    "git",
    "docker",
    "dotnet",
    "java",
    "mvn",
    "node",
    "npm",
    "kubectl",
    "tilt",
    "k9s",
    "python3",
];

fn all_tools_ok(s: &Sandbox) {
    for t in TOOLS.iter().chain(["pip3"].iter()) {
        s.stub(t, &format!("echo \"{t} 1.2.3\"\necho \"second line\""));
    }
}

fn git_user(s: &Sandbox, name: &str, email: &str) {
    s.file(
        ".gitconfig",
        &format!("[user]\n\tname = {name}\n\temail = {email}\n"),
    );
}

#[test]
fn pin_workstation_check_every_tool_missing() {
    let s = Sandbox::new();
    pin_run(
        "workstation_all_missing",
        &s.run(&[
            "workstation",
            "check",
            "core",
            "dotnet",
            "java",
            "javascript",
            "python",
            "kubernetes",
        ]),
    );
}

#[test]
fn pin_workstation_check_every_tool_present() {
    let mut s = Sandbox::new();
    all_tools_ok(&s);
    git_user(&s, "Pin Person", "pin@example.com");
    s.file(".archetect/etc/archetect.yaml", "");
    s.file(".m2/settings.xml", "");
    s.env("ARTIFACTORY_USERNAME", "u")
        .env("ARTIFACTORY_IDENTITY_TOKEN", "t");
    pin_run(
        "workstation_all_present",
        &s.run(&[
            "ws",
            "check",
            "core",
            "dotnet",
            "java",
            "javascript",
            "python",
            "kubernetes",
        ]),
    );
}

#[test]
fn pin_workstation_check_tool_with_failing_status() {
    let s = Sandbox::new();
    s.stub("docker", "exit 3");
    pin_run(
        "workstation_tool_exit_3",
        &s.run(&["workstation", "check", "core"]),
    );
}

#[test]
fn pin_workstation_check_empty_artifactory_token_prints_error_then_success() {
    // Survey oddity 15: an empty token prints the error and then the success line.
    let mut s = Sandbox::new();
    s.env("ARTIFACTORY_USERNAME", "u")
        .env("ARTIFACTORY_IDENTITY_TOKEN", "");
    pin_run(
        "workstation_empty_token",
        &s.run(&["workstation", "check", "core"]),
    );
}

#[test]
fn pin_workstation_check_git_author_empty_prints_nothing() {
    // Survey oddity 15: name set but empty prints no line at all.
    let s = Sandbox::new();
    git_user(&s, "\"\"", "pin@example.com");
    pin_run(
        "workstation_git_author_empty",
        &s.run(&["workstation", "check", "core"]),
    );
}

#[test]
fn pin_workstation_check_never_fails_the_command() {
    let s = Sandbox::new();
    let r = s.run(&["workstation", "check", "java"]);
    assert_eq!(r.code, Some(0));
    assert_eq!(r.stderr, "");
}

#[test]
fn pin_workstation_check_without_ecosystem_and_terminal_does_nothing() {
    let s = Sandbox::new();
    pin_run(
        "workstation_check_no_tty",
        &s.run(&["workstation", "check"]),
    );
}

#[test]
fn pin_workstation_without_subcommand_and_terminal_does_nothing() {
    let s = Sandbox::new();
    pin_run("workstation_no_tty", &s.run(&["workstation"]));
}

#[test]
fn pin_workstation_check_unknown_ecosystem_is_usage_error() {
    let s = Sandbox::new();
    pin_run(
        "workstation_bad_ecosystem",
        &s.run(&["workstation", "check", "go"]),
    );
}
