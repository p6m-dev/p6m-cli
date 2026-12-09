//! Spec tests for spec/local-tools.allium r16-r17: `p6m purge` and
//! `p6m jwt`. One test per acceptance example, named after the clause. They run the binary the
//! way the pins do (see tests/common/mod.rs).
//!
//! InsecureClaims is a contract: the code decides the claims. So the tests check that every
//! token carries the same claims apart from its expiry, never which claims they are.
//!
//! PurgeFailureErrors makes a folder read-only so a removal fails. A privileged user (root in a
//! container) can remove it anyway; the test notices that and checks nothing, rather than fail
//! for a reason the spec doesn't cover.
#![cfg(unix)]
mod common;
use base64::Engine;
use common::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// config error_exit_status = 1, from context.allium (it was 0
/// through the import).
const ERROR_EXIT_STATUS: i32 = 1;
/// config default_expire_days = 1.
const DEFAULT_EXPIRE_DAYS: i64 = 1;
const DAY: i64 = 86400;
/// Rust's exit status for a panic.
const PANIC_EXIT_STATUS: i32 = 101;

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::URL_SAFE_NO_PAD;

// ---------------------------------------------------------------- purge ide-files

/// The folder from the PurgeIdeFiles example, under ~/work. Returns ~/work.
fn ide_folder(s: &Sandbox) -> PathBuf {
    for f in [
        "work/a.iml",
        "work/.idea/workspace.xml",
        "work/.settings/x.prefs",
        "work/.project",
        "work/.classpath",
        "work/keep.txt",
        "work/sub/b.iml",
        "work/sub/.idea/y.xml",
        "work/.hidden/c.iml",
    ] {
        s.file(f, "x");
    }
    s.home.join("work")
}

/// Every path under `dir`, relative to it, sorted.
fn listing(dir: &Path) -> Vec<String> {
    fn walk(root: &Path, d: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            out.push(p.strip_prefix(root).unwrap().display().to_string());
            if p.is_dir() && !p.is_symlink() {
                walk(root, &p, out);
            }
        }
    }
    let mut out = vec![];
    walk(dir, dir, &mut out);
    out.sort();
    out
}

/// The paths a run logged as removed, as written relative to the current folder ("./a.iml"
/// becomes "a.iml"), sorted.
fn logged_removals(r: &Run) -> Vec<String> {
    let mut v: Vec<String> = r
        .stdout
        .lines()
        .chain(r.stderr.lines())
        .filter_map(|l| {
            l.split_once("Removing ")
                .map(|(_, p)| p.trim().trim_start_matches("./").to_string())
        })
        .collect();
    v.sort();
    v
}

const REMOVED: [&str; 5] = [".idea", ".settings", "a.iml", "sub/.idea", "sub/b.iml"];
const KEPT: [&str; 5] = [".project", ".classpath", "keep.txt", "sub", ".hidden/c.iml"];

// PurgeIdeFiles, example "IDE files go, other files stay".
#[test]
fn purge_ide_files_removes_ide_files_and_keeps_the_rest() {
    let s = Sandbox::new();
    let work = ide_folder(&s);
    let r = s.run_in(&work, &["purge", "ide-files"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    assert_eq!(
        logged_removals(&r),
        REMOVED,
        "each removal is logged: {}",
        r.transcript()
    );
    for gone in REMOVED {
        assert!(
            !work.join(gone).exists(),
            "{gone} is removed: {:?}",
            listing(&work)
        );
    }
    for kept in KEPT {
        assert!(
            work.join(kept).exists(),
            "{kept} stays: {:?}",
            listing(&work)
        );
    }
    assert_eq!(
        listing(&work),
        [
            ".classpath",
            ".hidden",
            ".hidden/c.iml",
            ".project",
            "keep.txt",
            "sub"
        ],
        "nothing else is removed"
    );
}

// PurgeIdeFilesDryRun, example "a dry run".
#[test]
fn purge_ide_files_dry_run_lists_and_removes_nothing() {
    let s = Sandbox::new();
    let work = ide_folder(&s);
    let before = listing(&work);
    let r = s.run_in(&work, &["purge", "ide-files", "--dry-run"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    assert_eq!(
        logged_removals(&r),
        REMOVED,
        "the same paths are logged: {}",
        r.transcript()
    );
    assert!(
        r.stderr
            .lines()
            .chain(r.stdout.lines())
            .any(|l| l.starts_with("WARN") && l.contains("No files will be deleted")),
        "warns that nothing will be deleted: {}",
        r.transcript()
    );
    assert_eq!(listing(&work), before, "every file is still there");
}

// ---------------------------------------------------------------- removal failures

/// Makes `dir` read-only, so nothing in it can be removed, and gives it back on drop so the
/// sandbox can be cleaned up.
struct ReadOnly(PathBuf);

impl ReadOnly {
    fn new(dir: PathBuf) -> ReadOnly {
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        ReadOnly(dir)
    }

    /// True when this user can still write in the folder (root): then no removal fails.
    fn bypassed(&self) -> bool {
        let probe = self.0.join(".probe");
        let ok = std::fs::write(&probe, "x").is_ok();
        let _ = std::fs::remove_file(&probe);
        ok
    }
}

impl Drop for ReadOnly {
    fn drop(&mut self) {
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
    }
}

/// PurgeFailureErrors: one ERROR line naming the path, exit
/// error_exit_status, no panic.
fn assert_reported(r: &Run, what: &str, path: &str) {
    assert!(
        !r.stderr.contains("panicked"),
        "{}",
        format!("{what}: no panic: {}", r.transcript())
    );
    assert_ne!(
        r.code,
        Some(PANIC_EXIT_STATUS),
        "{}",
        format!("{what}: no panic: {}", r.transcript())
    );
    assert_eq!(
        r.code,
        Some(ERROR_EXIT_STATUS),
        "{}",
        format!("{what}: {}", r.transcript())
    );
    let errors: Vec<&str> = r
        .stderr
        .lines()
        .filter(|l| l.starts_with("ERROR: "))
        .collect();
    assert_eq!(
        errors.len(),
        1,
        "{}",
        format!("{what}: one ERROR line: {}", r.transcript())
    );
    assert!(
        errors[0].contains(path),
        "{}",
        format!("{what}: the error names {path}: {}", errors[0])
    );
}

// PurgeFailureErrors, example "a removal fails": an IDE file that can't be removed.
#[test]
fn purge_failure_errors_when_an_ide_file_cant_be_removed() {
    let s = Sandbox::new();
    s.file("work/locked/a.iml", "x");
    let work = s.home.join("work");
    let lock = ReadOnly::new(work.join("locked"));
    if lock.bypassed() {
        eprintln!("skipped: this user can remove files from a read-only folder");
        return;
    }
    let r = s.run_in(&work, &["purge", "ide-files"]);
    assert_reported(&r, "ide-files", "locked/a.iml");
    assert!(
        s.exists("work/locked/a.iml"),
        "the locked file is still there"
    );
}

// PurgeFailureErrors, example "a removal fails": a folder that can't be read.
#[test]
fn purge_failure_errors_when_a_folder_cant_be_read() {
    let s = Sandbox::new();
    s.file("work/unreadable/keep.txt", "x");
    let work = s.home.join("work");
    let dir = work.join("unreadable");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o000)).unwrap();
    let _restore = ReadOnly(dir.clone());
    if std::fs::read_dir(&dir).is_ok() {
        eprintln!("skipped: this user can read a folder with no permissions");
        return;
    }
    let r = s.run_in(&work, &["purge", "ide-files"]);
    assert_reported(&r, "ide-files", "unreadable");
}

// PurgeFailureErrors, example "a removal fails": p6m purge maven com.example whose folder
// can't be removed.
#[test]
fn purge_failure_errors_when_the_maven_folder_cant_be_removed() {
    let s = Sandbox::new();
    s.file(".m2/repository/com/example/lib/1.0/lib.jar", "x");
    let lock = ReadOnly::new(s.home.join(".m2/repository/com/example/lib/1.0"));
    if lock.bypassed() {
        eprintln!("skipped: this user can remove files from a read-only folder");
        return;
    }
    let r = s.run(&["purge", "maven", "com.example"]);
    assert_reported(&r, "maven", "com/example");
}

// ---------------------------------------------------------------- purge maven

// PurgeMaven, example "a dotted prefix".
#[test]
fn purge_maven_removes_the_dotted_prefix_folder() {
    let s = Sandbox::new();
    s.file(".m2/repository/com/example/lib/1.0/lib.jar", "x");
    s.file(".m2/repository/com/other/keep.jar", "x");
    let r = s.run(&["purge", "maven", "com.example"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    assert!(
        !s.exists(".m2/repository/com/example"),
        "com/example is removed"
    );
    assert!(
        s.exists(".m2/repository/com/other/keep.jar"),
        "com/other stays"
    );
    assert!(
        r.stderr
            .lines()
            .chain(r.stdout.lines())
            .any(|l| l.contains("~/.m2/repository/com/example")),
        "the removal is logged: {}",
        r.transcript()
    );
}

// PurgeMavenMissing, example "nothing cached for the prefix".
#[test]
fn purge_maven_missing_warns_and_removes_nothing() {
    let s = Sandbox::new();
    s.file(".m2/repository/org/other/keep.jar", "x");
    let before = listing(&s.home.join(".m2"));
    let r = s.run(&["purge", "maven", "org.nothing"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    assert!(
        r.stderr
            .lines()
            .chain(r.stdout.lines())
            .any(|l| l.starts_with("WARN") && l.contains("does not exist")),
        "warns that the folder doesn't exist: {}",
        r.transcript()
    );
    assert_eq!(listing(&s.home.join(".m2")), before, "nothing is removed");
}

// PurgeMavenRefusesPath, example "a prefix that starts with . or /".
#[test]
fn purge_maven_refuses_path_starting_with_dot_or_slash() {
    let s = Sandbox::new();
    s.file(".m2/repository/keep.jar", "x");
    s.file(".m2/repository/com/keep.jar", "x");
    let before = listing(&s.home.join(".m2"));
    for prefix in [".com", "/etc"] {
        let r = s.run(&["purge", "maven", prefix]);
        assert_eq!(
            r.code,
            Some(ERROR_EXIT_STATUS),
            "{prefix}: {}",
            r.transcript()
        );
        assert!(
            r.stderr.lines().any(|l| l.starts_with("ERROR")
                && l.contains("Invalid purge path")
                && l.contains(prefix)),
            "{prefix}: an invalid purge path is reported: {}",
            r.transcript()
        );
        assert_eq!(
            listing(&s.home.join(".m2")),
            before,
            "{prefix}: nothing is removed"
        );
    }
}

// ---------------------------------------------------------------- jwt

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

fn hmac_sha256(key: &[u8], msg: &[u8]) -> Vec<u8> {
    let mut k = [0u8; 64];
    k[..key.len()].copy_from_slice(key);
    let ipad: Vec<u8> = k.iter().map(|b| b ^ 0x36).collect();
    let opad: Vec<u8> = k.iter().map(|b| b ^ 0x5c).collect();
    let inner = Sha256::new()
        .chain_update(&ipad)
        .chain_update(msg)
        .finalize();
    Sha256::new()
        .chain_update(&opad)
        .chain_update(inner)
        .finalize()
        .to_vec()
}

struct Token {
    header: Value,
    /// Every claim but `exp`.
    claims: Value,
    exp: i64,
    signature_ok: bool,
}

/// Runs `p6m args` and decodes the token it prints, along with the window the run took.
fn token(s: &Sandbox, args: &[&str]) -> (Token, i64, i64) {
    let before = now();
    let r = s.run(args);
    let after = now();
    assert_eq!(r.code, Some(0), "{args:?}: {}", r.transcript());
    assert!(
        !r.stdout.ends_with('\n'),
        "{args:?}: no trailing newline: {:?}",
        r.stdout
    );
    let parts: Vec<&str> = r.stdout.split('.').collect();
    assert_eq!(
        parts.len(),
        3,
        "{args:?}: a JWT is three dot-separated parts: {:?}",
        r.stdout
    );
    let header: Value = serde_json::from_slice(&B64.decode(parts[0]).unwrap()).unwrap();
    let mut claims: Value = serde_json::from_slice(&B64.decode(parts[1]).unwrap()).unwrap();
    let exp = claims
        .as_object_mut()
        .unwrap()
        .remove("exp")
        .and_then(|e| e.as_i64())
        .expect("an exp claim");
    let signing_input = format!("{}.{}", parts[0], parts[1]);
    let signature_ok = parts[2] == B64.encode(hmac_sha256(b"insecure", signing_input.as_bytes()));
    (
        Token {
            header,
            claims,
            exp,
            signature_ok,
        },
        before,
        after,
    )
}

// InsecureToken, example "a token for local development".
#[test]
fn insecure_token_for_local_development() {
    let s = Sandbox::new();
    let (t, before, after) = token(&s, &["jwt", "insecure"]);
    assert_eq!(t.header, json!({"alg": "HS256", "typ": "JWT"}));
    assert!(t.signature_ok, "signed HS256 with the key insecure");
    let days = DEFAULT_EXPIRE_DAYS * DAY;
    assert!(
        t.exp >= before + days && t.exp <= after + days,
        "expires one day from now: {}",
        t.exp
    );
    assert!(
        !t.claims.as_object().unwrap().is_empty(),
        "carries InsecureClaims.claims()"
    );
    let (again, _, _) = token(&s, &["jwt", "insecure", "-e", "3"]);
    assert_eq!(
        again.claims, t.claims,
        "InsecureClaims.claims() are fixed: only the expiry differs"
    );
}

// InsecureToken, example "a longer expiry".
#[test]
fn insecure_token_with_a_longer_expiry() {
    let s = Sandbox::new();
    for args in [
        &["jwt", "insecure", "--expire-days", "7"][..],
        &["jwt", "insecure", "-e", "7"],
        &["jwt", "insecure", "--expire", "7"],
    ] {
        let (t, before, after) = token(&s, args);
        assert!(t.signature_ok, "{:?}: signed with the key insecure", args);
        assert!(
            t.exp >= before + 7 * DAY && t.exp <= after + 7 * DAY,
            "{args:?}: expires in seven days: {}",
            t.exp
        );
    }
}

// InsecureToken, example "one day is the least".
#[test]
fn insecure_token_one_day_is_the_least() {
    let s = Sandbox::new();
    let (t, before, after) = token(&s, &["jwt", "insecure", "-e", "1"]);
    assert!(
        t.exp >= before + DAY && t.exp <= after + DAY,
        "-e 1 expires in one day: {}",
        t.exp
    );
    let r = s.run(&["jwt", "insecure", "-e", "0"]);
    assert_eq!(r.code, Some(2), "-e 0 is a usage error: {}", r.transcript());
    assert_eq!(r.stdout, "", "-e 0 prints no token");
}

// JwtAlone, example "jwt alone".
#[test]
fn jwt_alone_prints_nothing() {
    let s = Sandbox::new();
    let r = s.run(&["jwt"]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    assert_eq!(r.stdout, "", "prints nothing");
    assert_eq!(r.stderr, "", "prints nothing");
}
