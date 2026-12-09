//! Pins: `p6m purge` and the parts of `p6m open` that don't open a browser.
//! See tests/common/mod.rs.
#![cfg(unix)]
mod common;
use common::*;

fn ide_tree(s: &Sandbox) -> std::path::PathBuf {
    for f in [
        "work/a.iml",
        "work/keep.txt",
        "work/.project",
        "work/.classpath",
        "work/.idea/workspace.xml",
        "work/.settings/x.prefs",
        "work/sub/b.iml",
        "work/sub/.idea/y.xml",
        "work/sub/.project",
        "work/sub/keep.java",
        "work/.hidden/c.iml",
        "work/.hidden/.idea/z.xml",
    ] {
        s.file(f, "x");
    }
    s.home.join("work")
}

fn listing(s: &Sandbox) -> String {
    let mut v: Vec<String> = walk(&s.home.join("work"))
        .into_iter()
        .map(|p| p.strip_prefix(&s.home).unwrap().display().to_string())
        .collect();
    v.sort();
    v.join("\n")
}

fn walk(d: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = vec![];
    for e in std::fs::read_dir(d).unwrap() {
        let p = e.unwrap().path();
        out.push(p.clone());
        if p.is_dir() {
            out.extend(walk(&p));
        }
    }
    out
}

/// Walk order is the filesystem's, so the log lines are recorded sorted.
fn sorted(r: &Run) -> String {
    let mut out: Vec<&str> = r.stdout.lines().collect();
    let mut err: Vec<&str> = r.stderr.lines().collect();
    out.sort();
    err.sort();
    format!(
        "exit: {:?}\n--- stdout\n{}\n--- stderr\n{}\n",
        r.code,
        out.join("\n"),
        err.join("\n")
    )
}

#[test]
fn pin_purge_ide_files_deletes_ide_files_skipping_hidden_dirs() {
    let s = Sandbox::new();
    let work = ide_tree(&s);
    let r = s.run_in(&work, &["purge", "ide-files"]);
    golden("purge_ide_files_log", &sorted(&r));
    golden("purge_ide_files_left", &listing(&s));
}

#[test]
fn pin_purge_ide_files_dry_run_deletes_nothing() {
    let s = Sandbox::new();
    let work = ide_tree(&s);
    let before = listing(&s);
    let r = s.run_in(&work, &["purge", "ide-files", "--dry-run"]);
    assert_eq!(listing(&s), before);
    golden("purge_ide_files_dry_run_log", &sorted(&r));
}

#[test]
fn pin_purge_without_subcommand_prints_help_exit_2() {
    let s = Sandbox::new();
    pin_run("purge_no_subcommand", &s.run(&["purge"]));
}

#[test]
fn pin_purge_maven_deletes_dotted_path() {
    let s = Sandbox::new();
    s.file(".m2/repository/com/example/lib/1.0/lib.jar", "x");
    s.file(".m2/repository/com/other/keep.jar", "x");
    let r = s.run(&["purge", "maven", "com.example"]);
    pin_run("purge_maven_deletes", &r);
    assert!(!s.exists(".m2/repository/com/example"));
    assert!(s.exists(".m2/repository/com/other/keep.jar"));
}

#[test]
fn pin_purge_maven_missing_dir_warns() {
    let s = Sandbox::new();
    pin_run(
        "purge_maven_missing",
        &s.run(&["purge", "maven", "org.nothing"]),
    );
}

#[test]
fn pin_purge_maven_rejects_leading_dot_or_slash() {
    let s = Sandbox::new();
    s.file(".m2/repository/keep.jar", "x");
    pin_run(
        "purge_maven_leading_dot",
        &s.run(&["purge", "maven", ".com"]),
    );
    pin_run(
        "purge_maven_leading_slash",
        &s.run(&["purge", "maven", "/etc"]),
    );
    assert!(s.exists(".m2/repository/keep.jar"));
}

#[test]
fn pin_purge_maven_requires_path() {
    let s = Sandbox::new();
    pin_run("purge_maven_no_path", &s.run(&["purge", "maven"]));
}

#[test]
fn pin_open_without_subcommand_prints_help_exit_2() {
    let s = Sandbox::new();
    pin_run("open_no_subcommand", &s.run(&["open"]));
}

#[test]
fn pin_open_github_outside_orgs_is_an_error() {
    let s = Sandbox::new();
    pin_run("open_github_outside_orgs", &s.run(&["open", "github"]));
}
