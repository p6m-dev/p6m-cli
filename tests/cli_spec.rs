//! Spec tests for spec/cli.allium r18-r27: the CLI shell every p6m command
//! shares. One test per acceptance example, named after the clause. They run the binary the way
//! the pins do (see tests/common/mod.rs).
//!
//! Completions is a contract: the code decides each script's text. So PrintCompletions checks
//! that a script is printed on stdout, distinct per shell and the same every run, never what it
//! says.
#![cfg(unix)]
mod common;
use common::*;

/// config error_exit_status = 1, from context.allium (it was 0
/// through the import).
const ERROR_EXIT_STATUS: i32 = 1;
/// config usage_exit_status = 2.
const USAGE_EXIT_STATUS: i32 = 2;

const SHELLS: [&str; 5] = ["bash", "elvish", "fish", "powershell", "zsh"];

/// The lines of `text` that start with `prefix`.
fn lines_starting<'a>(text: &'a str, prefix: &str) -> Vec<&'a str> {
    text.lines().filter(|l| l.starts_with(prefix)).collect()
}

// ---------------------------------------------------------------- StateFolderFirst
// cli.allium r47: only the commands that keep sign-in tokens
// (keeps_tokens: p6m login, p6m whoami, p6m sso auth0 and plain p6m sso) make the state folder.
// None of these runs with a terminal here, so each stops at its prompt with an error; the folder
// is made before that.

/// The commands that keep sign-in tokens.
const TOKEN_COMMANDS: [&[&str]; 4] = [&["login"], &["whoami"], &["sso", "auth0"], &["sso"]];
/// Commands that don't, from the StateFolderLeftAlone example.
const OTHER_COMMANDS: [&[&str]; 2] = [&["completions", "bash"], &["jwt", "insecure"]];

// StateFolderFirst, example "a token command makes the state folder".
#[test]
fn state_folder_first_a_token_command_makes_the_state_folder() {
    for args in TOKEN_COMMANDS {
        let s = Sandbox::new();
        assert!(!s.exists(".p6m"));
        let r = s.run(args);
        assert!(
            s.home.join(".p6m").is_dir(),
            "{}",
            format!("{args:?}: ~/.p6m exists afterwards: {}", r.transcript())
        );
        assert!(
            !s.exists(".p6m-dev"),
            "{}",
            format!("{args:?}: ~/.p6m-dev isn't made without --dev")
        );
    }
}

// StateFolderFirst, example "development mode": p6m --dev whoami makes ~/.p6m-dev instead, and
// "Using development environment" is on stdout before anything else.
#[test]
fn state_folder_first_development_mode() {
    let s = Sandbox::new();
    let r = s.run(&["--dev", "whoami"]);
    assert!(
        s.home.join(".p6m-dev").is_dir(),
        "~/.p6m-dev is created instead: {}",
        r.transcript()
    );
    assert!(!s.exists(".p6m"), "~/.p6m isn't made with --dev");
    assert!(
        r.stdout.starts_with("Using development environment\n"),
        "the notice comes first on stdout: {:?}",
        r.stdout
    );
}

// StateFolderLeftAlone, example "other commands leave it alone": p6m completions bash, p6m jwt
// insecure and p6m --dev jwt insecure make neither ~/.p6m nor ~/.p6m-dev.
#[test]
fn state_folder_left_alone_by_other_commands() {
    let dev: &[&str] = &["--dev", "jwt", "insecure"];
    for args in OTHER_COMMANDS.iter().copied().chain(std::iter::once(dev)) {
        let s = Sandbox::new();
        let r = s.run(args);
        assert_eq!(
            r.code,
            Some(0),
            "{}",
            format!("{args:?}: {}", r.transcript())
        );
        assert!(
            !s.exists(".p6m") && !s.exists(".p6m-dev"),
            "{}",
            format!("{args:?}: neither state folder exists afterwards")
        );
    }
}

// StateFolderLeftAlone: sso aws and sso azure keep no p6m tokens, so they make no state folder,
// whether or not they succeed.
#[test]
fn state_folder_left_alone_by_sso_aws_and_azure() {
    for args in [
        &["sso", "aws"][..],
        &["sso", "azure"],
        &["--dev", "sso", "aws"],
    ] {
        let s = Sandbox::new();
        let r = s.run(args);
        assert!(
            !s.exists(".p6m") && !s.exists(".p6m-dev"),
            "{args:?}: no state folder afterwards: {}",
            r.transcript()
        );
    }
}

// StateFolderLeftAlone, example "help comes before": p6m --help makes no state folder.
#[test]
fn state_folder_left_alone_help_comes_before() {
    let s = Sandbox::new();
    let r = s.run(&["--help"]);
    assert_eq!(r.code, Some(0));
    assert!(
        !s.exists(".p6m") && !s.exists(".p6m-dev"),
        "no state folder is created"
    );
}

// ---------------------------------------------------------------- DevNotice

// DevNotice, example "the development notice": p6m --dev jwt insecure prints "Using development
// environment" on stdout before the command's own output (the token).
#[test]
fn dev_notice_before_the_commands_output() {
    let s = Sandbox::new();
    let r = s.run(&["--dev", "jwt", "insecure"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    let token = r
        .stdout
        .strip_prefix("Using development environment\n")
        .unwrap_or_else(|| panic!("the notice comes first on stdout: {:?}", r.stdout));
    assert_eq!(
        token.trim_end().split('.').count(),
        3,
        "{}",
        format!("then the token: {token:?}")
    );
}

// ---------------------------------------------------------------- StateFolderFails

// StateFolderFails, example "the state folder can't be made": with ~/.p6m a file, p6m whoami
// (or login, sso auth0, plain sso) reports an ERROR line, exits with error_exit_status and signs
// nothing in.
#[test]
fn state_folder_fails_when_p6m_is_a_file() {
    for args in TOKEN_COMMANDS {
        let s = Sandbox::new();
        s.file(".p6m", "a file where the folder should be");
        let r = s.run(args);
        let at = format!("{args:?}");
        assert_eq!(
            r.code,
            Some(ERROR_EXIT_STATUS),
            "{}",
            format!("{at}: {}", r.transcript())
        );
        assert_eq!(
            lines_starting(&r.stderr, "ERROR: ").len(),
            1,
            "{}",
            format!("{at}: an ERROR line: {}", r.stderr)
        );
        assert_eq!(
            r.stdout,
            "",
            "{}",
            format!("{at}: nothing signed in, nothing printed")
        );
        assert_eq!(
            s.read(".p6m"),
            "a file where the folder should be",
            "{}",
            format!("{at}: the file is left as it was")
        );
    }
}

// StateFolderFails, example "no effect on other commands": with ~/.p6m a file, p6m jwt insecure
// runs as usual.
#[test]
fn state_folder_fails_no_effect_on_other_commands() {
    let s = Sandbox::new();
    s.file(".p6m", "a file where the folder should be");
    let r = s.run(&["jwt", "insecure"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    assert!(
        lines_starting(&r.stderr, "ERROR: ").is_empty(),
        "no error: {}",
        r.stderr
    );
    assert_eq!(
        r.stdout.trim_end().split('.').count(),
        3,
        "the token is printed: {:?}",
        r.stdout
    );
    assert!(s.home.join(".p6m").is_file(), "the file is left as it was");
}

// ---------------------------------------------------------------- ErrorReporting

#[test]
fn error_reporting_an_error_with_causes() {
    let s = Sandbox::new();
    let r = s.run(&["repos", "pull"]);
    assert_eq!(r.code, Some(ERROR_EXIT_STATUS), "{}", r.transcript());
    assert_eq!(r.stdout, "");
    let errors = lines_starting(&r.stderr, "ERROR: ");
    assert_eq!(errors.len(), 1, "one ERROR line: {}", r.stderr);
    assert!(
        r.stderr.starts_with("ERROR: GITHUB_TOKEN"),
        "the error leads: {}",
        r.stderr
    );
    // The cause (the missing variable) follows the error after ": ".
    assert!(
        r.stderr
            .trim_end()
            .ends_with(": environment variable not found"),
        "{}",
        r.stderr
    );
}

#[test]
fn error_reporting_no_command() {
    let s = Sandbox::new();
    let r = s.run(&[]);
    assert_eq!(r.code, Some(ERROR_EXIT_STATUS));
    assert_eq!(r.stderr, "ERROR: No command given\n");
    assert_eq!(r.stdout, "");
}

// ---------------------------------------------------------------- UsageErrorExit

#[test]
fn usage_error_exit_bad_value_or_missing_subcommand() {
    let s = Sandbox::new();
    for args in [&["completions", "tcsh"][..], &["purge"]] {
        let r = s.run(args);
        assert_eq!(
            r.code,
            Some(USAGE_EXIT_STATUS),
            "{args:?}: {}",
            r.transcript()
        );
        assert!(
            !r.stderr.is_empty(),
            "{}",
            format!("{args:?}: the usage error or help is on stderr")
        );
        assert_eq!(r.stdout, "", "{}", format!("{args:?}"));
    }
}

// PanicExit: not tested. Its example is a bug (no command is meant to panic), and since work
// order 28 no command panics on purpose, so nothing triggers it.

// ---------------------------------------------------------------- LogOutput

#[test]
fn log_output_on_stderr() {
    let s = Sandbox::new();
    let r = s.run(&["-v", "purge", "maven", "com.example"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    assert_eq!(r.stdout, "", "stdout is empty");
    let warns = lines_starting(&r.stderr, "WARN: Maven cache directory does not exist: ");
    assert_eq!(warns.len(), 1, "{}", r.stderr);
    assert!(
        warns[0].contains(".m2/repository/com/example"),
        "{}",
        warns[0]
    );
}

// ---------------------------------------------------------------- PrintVersion

#[test]
fn print_version_after_a_space() {
    let s = Sandbox::new();
    let r = s.run(&["--version"]);
    assert_eq!(r.code, Some(0));
    assert_eq!(r.stdout, format!(" {}\n", env!("CARGO_PKG_VERSION")));
}

// ---------------------------------------------------------------- PrintCompletions

#[test]
fn print_completions_bash() {
    let s = Sandbox::new();
    let r = s.run(&["completions", "bash"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    assert!(!r.stdout.trim().is_empty(), "the script is on stdout");
    assert!(
        r.stderr.contains("Generating completion file for bash"),
        "stderr says so: {}",
        r.stderr
    );
    assert_eq!(
        s.run(&["completions", "bash"]).stdout,
        r.stdout,
        "the same script every run"
    );
}

#[test]
fn print_completions_one_script_per_shell() {
    let s = Sandbox::new();
    let scripts: Vec<String> = SHELLS
        .iter()
        .map(|sh| {
            let r = s.run(&["completions", sh]);
            assert_eq!(r.code, Some(0), "{}", format!("{sh}"));
            assert!(!r.stdout.trim().is_empty(), "{}", format!("{sh}"));
            r.stdout
        })
        .collect();
    for i in 0..scripts.len() {
        for j in i + 1..scripts.len() {
            assert_ne!(
                scripts[i], scripts[j],
                "{} and {} differ",
                SHELLS[i], SHELLS[j]
            );
        }
    }
}

// ---------------------------------------------------------------- CliShell

#[test]
fn cli_shell_verbose_and_dev_on_every_command() {
    // -v and --dev are accepted after a subcommand; --dev is hidden from help.
    let s = Sandbox::new();
    let r = s.run(&["jwt", "insecure", "-v", "--dev"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    assert!(
        r.stdout.starts_with("Using development environment\n"),
        "{}",
        r.stdout
    );
    let help = s.run(&["--help"]).stdout;
    assert!(help.contains("--verbose"), "{}", format!("{help}"));
    assert!(
        !help.contains("--dev"),
        "{}",
        format!("--dev is hidden: {help}")
    );
}
