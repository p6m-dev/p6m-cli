//! Shared harness for the import pins (ADR 0023, stage 3: pin everything).
//!
//! Pins record what `p6m` does today, bugs included. They hold behavior steady; they approve
//! nothing. Each test runs the built binary hermetically:
//!
//! - `HOME` is a fresh temporary directory (so `~/.p6m`, `~/orgs`, `~/.m2`, ... are sandboxed),
//! - the environment is cleared, except a controlled `PATH`,
//! - stdin is `/dev/null`, so every interactive prompt fails the way it does without a TTY,
//! - nothing touches the network or a browser.
//!
//! Recorded outputs live in `tests/golden/<name>.txt`. Run with `P6M_PIN_BLESS=1` to (re)write
//! them from the current binary; a normal run compares against them. In recorded text the sandbox
//! home is written `~` and the binary's path `<p6m>`.
//!
//! These pins are Unix-only: `dirs::home_dir` ignores `HOME` on Windows.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

pub const BIN: &str = env!("CARGO_BIN_EXE_p6m");

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A sandboxed home directory, removed on drop.
pub struct Sandbox {
    pub home: PathBuf,
    pub path: String,
    pub env: Vec<(String, String)>,
}

pub struct Run {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Run {
    /// The run as recorded text: exit code, stdout, stderr.
    pub fn transcript(&self) -> String {
        format!(
            "exit: {}\n--- stdout\n{}\n--- stderr\n{}\n",
            self.code
                .map(|c| c.to_string())
                .unwrap_or_else(|| "signal".into()),
            self.stdout,
            self.stderr
        )
    }
}

impl Sandbox {
    pub fn new() -> Sandbox {
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        let base = std::env::temp_dir().join(format!("p6m-pin-{}-{}", std::process::id(), n));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        // Canonical, so the path the binary sees in its cwd matches the one we normalize.
        let home = base.canonicalize().unwrap();
        let bin = home.join(".pin-bin");
        std::fs::create_dir_all(&bin).unwrap();
        Sandbox {
            path: bin.display().to_string(),
            home,
            env: vec![],
        }
    }

    /// Adds an environment variable for every run from this sandbox.
    pub fn env(&mut self, k: &str, v: &str) -> &mut Self {
        self.env.push((k.into(), v.into()));
        self
    }

    /// A directory under the sandbox home, created.
    pub fn dir(&self, rel: &str) -> PathBuf {
        let d = self.home.join(rel);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Writes a file under the sandbox home, creating its parents.
    pub fn file(&self, rel: &str, content: &str) -> PathBuf {
        let f = self.home.join(rel);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, content).unwrap();
        f
    }

    pub fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.home.join(rel))
            .unwrap_or_else(|e| panic!("reading ~/{rel}: {e}"))
    }

    pub fn exists(&self, rel: &str) -> bool {
        self.home.join(rel).exists()
    }

    /// Puts an executable shell stub named `name` on the sandbox PATH.
    #[cfg(unix)]
    pub fn stub(&self, name: &str, script: &str) {
        use std::os::unix::fs::PermissionsExt;
        let f = Path::new(&self.path).join(name);
        std::fs::write(&f, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Runs `p6m args...` from the sandbox home.
    pub fn run(&self, args: &[&str]) -> Run {
        self.run_in(&self.home.clone(), args)
    }

    /// Runs `p6m args...` from `cwd`.
    pub fn run_in(&self, cwd: &Path, args: &[&str]) -> Run {
        let out = Command::new(BIN)
            .args(args)
            .current_dir(cwd)
            .env_clear()
            .env("HOME", &self.home)
            .env("PATH", &self.path)
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::null())
            .output()
            .expect("run p6m");
        Run {
            code: out.status.code(),
            stdout: self.normalize(&String::from_utf8_lossy(&out.stdout)),
            stderr: self.normalize(&String::from_utf8_lossy(&out.stderr)),
        }
    }

    /// Runs `p6m args...` from `cwd` in a pseudo-terminal made by script(1), typing `keys`
    /// one entry at a time with a pause before each, so interactive prompts get answered.
    /// The output is the terminal's (stdout and stderr together), with ANSI escapes and
    /// carriage returns removed.
    #[cfg(unix)]
    pub fn run_tty(&self, cwd: &Path, args: &[&str], keys: &[&str]) -> Run {
        let steps: Vec<TtyStep> = keys.iter().map(|k| TtyStep::Quiet(k)).collect();
        self.run_tty_steps(cwd, args, &steps, 20)
    }

    /// Like `run_tty`, but types each key only once the terminal output (ANSI escapes removed)
    /// holds `text` at least `times` times, so a key can't arrive before the screen it answers,
    /// however slow the machine. Gives up after 60 seconds.
    #[cfg(unix)]
    pub fn run_tty_after(&self, cwd: &Path, args: &[&str], steps: &[(&str, usize, &str)]) -> Run {
        let steps: Vec<TtyStep> = steps
            .iter()
            .map(|(t, n, k)| TtyStep::After(t, *n, k))
            .collect();
        self.run_tty_steps(cwd, args, &steps, 60)
    }

    #[cfg(unix)]
    fn run_tty_steps(
        &self,
        cwd: &Path,
        args: &[&str],
        steps: &[TtyStep],
        deadline_secs: u64,
    ) -> Run {
        use std::io::Write;
        // One terminal session at a time: parallel sessions starve each other's prompts.
        static TTY: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _one = TTY.lock().unwrap_or_else(|e| e.into_inner());
        let mut cmd = Command::new("script");
        if cfg!(target_os = "macos") {
            cmd.arg("-q").arg("/dev/null").arg(BIN).args(args);
        } else {
            let line = std::iter::once(BIN)
                .chain(args.iter().copied())
                .collect::<Vec<_>>()
                .join(" ");
            cmd.arg("-qec").arg(line).arg("/dev/null");
        }
        let mut child = cmd
            .current_dir(cwd)
            .env_clear()
            .env("HOME", &self.home)
            .env("PATH", format!("{}:/usr/bin:/bin", self.path))
            .env("TERM", "xterm")
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("run script(1)");
        // Type each key only once the prompt is on screen and the output has gone quiet, and
        // give up after 20 seconds, so a missed key fails the test instead of hanging it.
        let mut stdin = child.stdin.take().unwrap();
        let mut stdout = child.stdout.take().unwrap();
        let mut stderr = child.stderr.take().unwrap();
        let buf = std::sync::Arc::new(std::sync::Mutex::new(Vec::<u8>::new()));
        let b = buf.clone();
        let reader = std::thread::spawn(move || {
            use std::io::Read;
            let mut chunk = [0u8; 4096];
            while let Ok(n) = stdout.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                b.lock().unwrap().extend_from_slice(&chunk[..n]);
            }
        });
        let err_reader = std::thread::spawn(move || {
            use std::io::Read;
            let mut e = vec![];
            let _ = stderr.read_to_end(&mut e);
            e
        });
        let start = std::time::Instant::now();
        let deadline = std::time::Duration::from_secs(deadline_secs);
        let settle = |since: usize| loop {
            let len = buf.lock().unwrap().len();
            std::thread::sleep(std::time::Duration::from_millis(300));
            let now = buf.lock().unwrap().len();
            if (now > since && now == len) || start.elapsed() > deadline {
                return now;
            }
        };
        let mut seen = 0;
        let shown = |text: &str, times: usize| loop {
            let screen = strip_ansi(&String::from_utf8_lossy(&buf.lock().unwrap()));
            if screen.matches(text).count() >= times || start.elapsed() > deadline {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        for step in steps {
            let k = match step {
                TtyStep::Quiet(k) => {
                    seen = settle(seen);
                    k
                }
                TtyStep::After(text, times, k) => {
                    shown(text, *times);
                    k
                }
            };
            stdin.write_all(k.as_bytes()).unwrap();
            stdin.flush().unwrap();
        }
        let status = loop {
            if let Some(s) = child.try_wait().unwrap() {
                break s;
            }
            if start.elapsed() > deadline {
                let _ = child.kill();
                break child.wait().unwrap();
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        drop(stdin);
        reader.join().unwrap();
        let out_bytes = buf.lock().unwrap().clone();
        let err_bytes = err_reader.join().unwrap();
        let ansi = strip_ansi;
        Run {
            code: status.code(),
            stdout: self.normalize(&ansi(&String::from_utf8_lossy(&out_bytes))),
            stderr: self.normalize(&ansi(&String::from_utf8_lossy(&err_bytes))),
        }
    }

    pub fn normalize(&self, s: &str) -> String {
        let home = self.home.display().to_string();
        let mut s = s.replace(BIN, "<p6m>").replace(&home, "~");
        if let Some(stripped) = home.strip_prefix("/private") {
            s = s.replace(stripped, "~");
        }
        s
    }
}

/// One key for `run_tty_steps`: typed once the output goes quiet, or once it shows a text.
enum TtyStep<'a> {
    Quiet(&'a str),
    After(&'a str, usize, &'a str),
}

/// Terminal output with ANSI escapes, carriage returns and control characters removed.
fn strip_ansi(s: &str) -> String {
    let mut o = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            if it.peek() == Some(&'[') {
                it.next();
                for n in it.by_ref() {
                    if n.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else if c != '\r' && c != '\u{4}' && c != '\u{8}' {
            o.push(c);
        }
    }
    o
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

fn golden_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(format!("{name}.txt"))
}

/// Compares `actual` with the recorded `tests/golden/<name>.txt`, or records it under
/// `P6M_PIN_BLESS=1`.
pub fn golden(name: &str, actual: &str) {
    let path = golden_path(name);
    if std::env::var("P6M_PIN_BLESS").is_ok() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "no recorded output {}: {e}; run with P6M_PIN_BLESS=1",
            path.display()
        )
    });
    assert_eq!(actual, expected, "output differs from {}", path.display());
}

/// Runs and compares the whole transcript with the recording `name`.
pub fn pin_run(name: &str, run: &Run) {
    golden(name, &run.transcript());
}
