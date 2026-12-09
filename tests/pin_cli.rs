//! Pins: the command-line shell — help, version, clap errors, completions, the startup side
//! effect, the hidden --dev flag, and exit codes. See tests/common/mod.rs.
#![cfg(unix)]
mod common;
use common::*;

// The version's format is checked in cli_spec.rs (print_version_after_a_space) against
// CARGO_PKG_VERSION. A recording here would hard-code the version and fail every release.

#[test]
fn pin_cli_top_level_help() {
    let s = Sandbox::new();
    pin_run("cli_help", &s.run(&["--help"]));
}

// Regenerated after the fixes: OpenArgoCDPage drops open argocd's environment
// argument and PushRepositories drops repos push's --org; the golden holds both.
#[test]
fn pin_cli_help_of_every_subcommand() {
    let s = Sandbox::new();
    let mut all = String::new();
    for cmd in [
        &["completions", "--help"][..],
        &["workstation", "--help"],
        &["workstation", "check", "--help"],
        &["workstation", "setup", "--help"],
        &["context", "--help"],
        &["jwt", "--help"],
        &["jwt", "insecure", "--help"],
        &["open", "--help"],
        &["open", "github", "--help"],
        &["open", "argocd", "--help"],
        &["open", "artifactory", "--help"],
        &["purge", "--help"],
        &["purge", "ide-files", "--help"],
        &["purge", "maven", "--help"],
        &["repositories", "--help"],
        &["repositories", "pull", "--help"],
        &["repositories", "push", "--help"],
        &["repositories", "prune", "--help"],
        &["repositories", "delete", "--help"],
        &["tilt", "--help"],
        &["tilt", "generate", "--help"],
        &["sso", "--help"],
        &["sso", "aws", "--help"],
        &["sso", "azure", "--help"],
        &["sso", "auth0", "--help"],
        &["login", "--help"],
        &["whoami", "--help"],
    ] {
        all.push_str(&format!(
            "=== p6m {}\n{}",
            cmd.join(" "),
            s.run(cmd).transcript()
        ));
    }
    golden("cli_help_subcommands", &all);
}

#[test]
fn pin_cli_aliases_resolve() {
    // Every alias runs the same command as its name: compare help text.
    let s = Sandbox::new();
    for (alias, name) in [
        (&["ws", "--help"][..], &["workstation", "--help"][..]),
        (&["jwt", "u", "--help"], &["jwt", "insecure", "--help"]),
        (&["open", "gh", "--help"], &["open", "github", "--help"]),
        (&["open", "argo", "--help"], &["open", "argocd", "--help"]),
        (&["open", "acd", "--help"], &["open", "argocd", "--help"]),
        (
            &["open", "af", "--help"],
            &["open", "artifactory", "--help"],
        ),
        (&["repos", "--help"], &["repositories", "--help"]),
        (&["repo", "--help"], &["repositories", "--help"]),
        (&["tilt", "gen", "--help"], &["tilt", "generate", "--help"]),
    ] {
        let a = s.run(alias);
        let n = s.run(name);
        assert_eq!(a.code, Some(0), "{alias:?}");
        assert_eq!(a.stdout, n.stdout, "{alias:?} vs {name:?}");
    }
}

#[test]
fn pin_cli_no_command_logs_error_and_exits_one() {
    let s = Sandbox::new();
    pin_run("cli_no_command", &s.run(&[]));
}

#[test]
fn pin_cli_unknown_subcommand_is_clap_usage_error() {
    let s = Sandbox::new();
    pin_run("cli_unknown_subcommand", &s.run(&["frobnicate"]));
}

#[test]
fn pin_cli_bad_value_is_clap_usage_error() {
    let s = Sandbox::new();
    pin_run("cli_bad_value", &s.run(&["whoami", "--output", "yaml"]));
}

#[test]
fn pin_cli_help_does_not_create_config_dir() {
    let s = Sandbox::new();
    s.run(&["--help"]);
    assert!(!s.exists(".p6m"), "--help exits in clap before startup");
}

#[test]
fn pin_cli_dev_flag_is_global() {
    let s = Sandbox::new();
    let r = s.run(&["jwt", "--dev"]);
    assert_eq!(r.stdout, "Using development environment\n");
}

#[test]
fn pin_cli_verbose_flag_is_global() {
    // -v/--verbose is accepted after the subcommand; at -vv debug and trace lines appear on stderr.
    let s = Sandbox::new();
    let r = s.run(&["purge", "maven", "com.example", "-vv"]);
    pin_run("cli_verbose_purge_maven", &r);
    s.file("tree/.hidden/x", "");
    let r = s.run_in(&s.home.join("tree"), &["purge", "ide-files", "-vv"]);
    pin_run("cli_verbose_purge_ide_files", &r);
}

// Regenerated after the fixes: no environment values for open argocd
// (OpenArgoCDPage) and no -o/--org for repos push (PushRepositories) in any shell.
#[test]
fn pin_completions_every_shell() {
    let s = Sandbox::new();
    for shell in ["bash", "elvish", "fish", "powershell", "zsh"] {
        let r = s.run(&["completions", shell]);
        golden(&format!("completions_{shell}"), &r.transcript());
    }
}

#[test]
fn pin_completions_without_shell_prints_help_exit_2() {
    let s = Sandbox::new();
    pin_run("completions_no_shell", &s.run(&["completions"]));
}

#[test]
fn pin_completions_unknown_shell_is_usage_error() {
    let s = Sandbox::new();
    pin_run("completions_bad_shell", &s.run(&["completions", "tcsh"]));
}
