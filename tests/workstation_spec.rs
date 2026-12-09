//! Spec tests for spec/workstation.allium r18-r27: `p6m workstation`. One test
//! per acceptance example that can run offline, named after the clause. Tools come from stubs on
//! a controlled PATH; prompts get a terminal from script(1). See tests/common/mod.rs.
//!
//! EcosystemChecks is a contract: the code decides which checks an ecosystem runs. So the tests
//! compare runs with each other (core then java is core's checks, then java's) rather than list
//! the checks.
//!
//! CheckSelf asks the GitHub releases API at api.github.com, which nothing points elsewhere, so
//! neither of its examples is tested here, and the prompt test deselects self before it checks.
#![cfg(unix)]
mod common;
use common::*;

/// config docs_prefix.
const DOCS_PREFIX: &str = "https://developer.p6m.dev/docs/workstation";
/// config error_exit_status = 1, from context.allium.
const ERROR_EXIT_STATUS: i32 = 1;

const ENTER: &str = "\r";
const SPACE: &str = " ";
const DOWN: &str = "\x1b[B";

/// Every tool any offline check runs.
const TOOLS: [&str; 13] = [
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
    "pip3",
];

/// Every tool present and configured, except those in `missing`.
fn tools_except(missing: &[&str]) -> Sandbox {
    let mut s = Sandbox::new();
    for t in TOOLS.iter().filter(|t| !missing.contains(t)) {
        s.stub(t, &format!("echo \"{t} 1.2.3\""));
    }
    s.file(
        ".gitconfig",
        "[user]\n\tname = Spec Person\n\temail = spec@example.com\n",
    );
    s.file(".archetect/etc/archetect.yaml", "");
    s.file(".m2/settings.xml", "");
    s.env("ARTIFACTORY_USERNAME", "u")
        .env("ARTIFACTORY_IDENTITY_TOKEN", "t");
    s
}

/// The "🔍 Checking <name>" headings, in order.
fn headings(out: &str) -> Vec<String> {
    out.lines()
        .filter_map(|l| l.strip_prefix("🔍 Checking "))
        .map(str::to_string)
        .collect()
}

/// The lines printed under the heading `name`, up to the next heading.
fn section(out: &str, name: &str) -> Vec<String> {
    let mut lines = out
        .lines()
        .skip_while(|l| *l != format!("🔍 Checking {name}"));
    lines
        .next()
        .unwrap_or_else(|| panic!("no heading for {name}: {out}"));
    lines
        .take_while(|l| !l.starts_with("🔍 Checking "))
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect()
}

// ---------------------------------------------------------------- CheckEcosystems

#[test]
fn check_ecosystems_named() {
    let s = tools_except(&["docker"]);
    let r = s.run(&["workstation", "check", "core", "java"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    let core = headings(&s.run(&["workstation", "check", "core"]).stdout);
    let java = headings(&s.run(&["workstation", "check", "java"]).stdout);
    assert!(!core.is_empty() && !java.is_empty());
    assert_eq!(
        headings(&r.stdout),
        [core, java].concat(),
        "core's checks, then java's"
    );
    assert_eq!(
        section(&r.stdout, "Docker"),
        [
            "🔴 Docker is required, but was not found on the PATH".to_string(),
            format!("See: {DOCS_PREFIX}/core/docker/"),
        ]
    );
}

#[test]
fn check_ecosystems_a_tool_that_fails_its_version_command() {
    let s = tools_except(&["docker"]);
    s.stub("docker", "exit 3");
    let r = s.run(&["ws", "check", "core"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    assert_eq!(
        section(&r.stdout, "Docker"),
        [
            "🔴 Docker was found, but returned an unexpected Status Code: 3".to_string(),
            format!("See: {DOCS_PREFIX}/core/docker/"),
        ]
    );
}

// ---------------------------------------------------------------- CheckPrompt

#[test]
fn check_prompt_with_a_terminal() {
    // The cursor starts on self: unselect it (self needs GitHub), then check what's left.
    let s = tools_except(&[]);
    // Each key waits for the full screen it answers: the help line closes every frame.
    let help = "space to select one";
    let r = s.run_tty_after(
        &s.home.clone(),
        &["workstation", "check"],
        &[(help, 1, SPACE), (help, 2, ENTER)],
    );
    let out = &r.stdout;
    let prompt = &out[..out
        .find("🔍")
        .unwrap_or_else(|| panic!("nothing was checked: {out}"))];
    // The first screen, before the space: the seven ecosystems by their display names, with
    // self and core chosen.
    let first: Vec<&str> = prompt
        .lines()
        .skip_while(|l| !l.contains("Ecosystems:"))
        .skip(1)
        .take_while(|l| !l.starts_with('['))
        .map(|l| l.trim_start_matches('>').trim())
        .collect();
    assert_eq!(
        first,
        [
            "[x] Self",
            "[x] Core",
            "[ ] DotNet",
            "[ ] JavaScript",
            "[ ] Java",
            "[ ] Python",
            "[ ] Kubernetes"
        ],
        "{}",
        format!("{out}")
    );
    let core = headings(&s.run(&["workstation", "check", "core"]).stdout);
    assert_eq!(
        headings(out),
        core,
        "{}",
        format!("core alone is checked: {out}")
    );
}

#[test]
fn check_prompt_no_terminal() {
    let s = Sandbox::new();
    let r = s.run(&["workstation", "check"]);
    assert_eq!(
        (r.code, r.stdout.as_str(), r.stderr.as_str()),
        (Some(0), "", "")
    );
}

// ---------------------------------------------------------------- ChecksNeverFail

#[test]
fn checks_never_fail_the_command() {
    let s = Sandbox::new();
    let r = s.run(&[
        "workstation",
        "check",
        "core",
        "dotnet",
        "java",
        "javascript",
        "python",
        "kubernetes",
    ]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    let names = headings(&r.stdout);
    assert!(names.len() > 6, "{}", format!("{names:?}"));
    for name in &names {
        let lines = section(&r.stdout, name);
        assert!(
            lines.iter().any(|l| l.starts_with("🔴")),
            "{}",
            format!("{name} prints a 🔴 line: {lines:?}")
        );
    }
    assert!(!r.stdout.contains("🟢"), "{}", r.stdout);
}

// ---------------------------------------------------------------- CoreCheckOddities

#[test]
fn core_check_oddities_an_empty_artifactory_variable() {
    let mut s = tools_except(&[]);
    s.env("ARTIFACTORY_IDENTITY_TOKEN", "");
    let r = s.run(&["workstation", "check", "core"]);
    let lines = section(&r.stdout, "Artifact Management Tokens");
    assert_eq!(lines.len(), 3, "{}", format!("{lines:?}"));
    assert!(lines[0].starts_with("🔴 "), "{}", format!("{lines:?}"));
    assert!(lines[1].starts_with("See: "), "{}", format!("{lines:?}"));
    assert_eq!(lines[2], "🟢 Artifactory Tokens Found");
}

#[test]
fn core_check_oddities_an_empty_git_author() {
    let s = tools_except(&[]);
    s.file(
        ".gitconfig",
        "[user]\n\tname = \"\"\n\temail = spec@example.com\n",
    );
    let r = s.run(&["workstation", "check", "core"]);
    assert!(
        headings(&r.stdout).contains(&"Git User Name and Email".to_string()),
        "{}",
        r.stdout
    );
    assert_eq!(
        section(&r.stdout, "Git User Name and Email"),
        Vec::<String>::new(),
        "heading and nothing else"
    );
}

// ---------------------------------------------------------------- WorkstationPrompt

#[test]
fn workstation_prompt_check_or_setup() {
    let s = Sandbox::new();
    // Escape closes the prompt without choosing.
    let r = s.run_tty(&s.home.clone(), &["workstation"], &["\x1b"]);
    assert!(r.stdout.contains("Workstation Command:"), "{}", r.stdout);
    assert!(
        r.stdout.contains("Check") && r.stdout.contains("Setup"),
        "{}",
        r.stdout
    );
    assert!(
        !r.stdout.contains("🔍"),
        "nothing chosen, nothing checked: {}",
        r.stdout
    );

    let r = s.run(&["ws"]);
    assert_eq!(
        (r.code, r.stdout.as_str(), r.stderr.as_str()),
        (Some(0), "", ""),
        "without a terminal"
    );
}

// ---------------------------------------------------------------- WorkstationSetup

#[test]
fn workstation_setup_setup() {
    // Work order 28: an error, never a panic, and nothing is set up.
    let s = Sandbox::new();
    let before = listing(&s);
    let r = s.run(&["workstation", "setup"]);
    assert_eq!(r.code, Some(ERROR_EXIT_STATUS), "{}", r.transcript());
    assert_eq!(
        r.stderr,
        "ERROR: not implemented yet\n",
        "{}",
        r.transcript()
    );
    assert_eq!(r.stdout, "");
    assert!(!r.stderr.contains("panicked"), "{}", r.stderr);
    assert_eq!(listing(&s), before, "nothing is set up");

    // Choosing Setup at the prompt does the same.
    let r = s.run_tty(&s.home.clone(), &["workstation"], &[DOWN, ENTER]);
    assert!(
        r.stdout.contains("ERROR: not implemented yet"),
        "{}",
        r.transcript()
    );
    assert!(!r.stdout.contains("panicked"), "{}", r.transcript());
    assert_eq!(r.code, Some(ERROR_EXIT_STATUS), "{}", r.transcript());
}

/// Every path under the sandbox home, except the stubs' folder.
fn listing(s: &Sandbox) -> Vec<String> {
    fn walk(root: &std::path::Path, d: &std::path::Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            let rel = p.strip_prefix(root).unwrap().display().to_string();
            if rel == ".pin-bin" {
                continue;
            }
            out.push(rel);
            if p.is_dir() {
                walk(root, &p, out);
            }
        }
    }
    let mut out = vec![];
    walk(&s.home, &s.home, &mut out);
    out.sort();
    out
}
