//! Spec tests for spec/local-tools.allium r48: `p6m tilt generate`. One test per acceptance example, named after the clause. They run
//! the binary the way the pins do (see tests/common/mod.rs); the prompt runs in a terminal made
//! by script(1).
//!
//! Selecting applications writes the Tiltfile; selecting none writes nothing and warns
//! "Tiltfile not written". Before the fix the condition was inverted and the warning misspelt.
#![cfg(unix)]
mod common;
use common::*;

/// config error_exit_status = 1, from context.allium (it was 0
/// through the import).
const ERROR_EXIT_STATUS: i32 = 1;

const ENTER: &str = "\r";
const SPACE: &str = " ";
const DOWN: &str = "\x1b[B";
const ESC: &str = "\x1b";

const EARLIER: &str = "# an earlier Tiltfile\n";

/// ~/orgs/acme with web and api, which hold a Tiltfile, and docs, which doesn't. The prompt
/// lists them sorted: acme/api, then acme/web.
fn acme() -> Sandbox {
    let s = Sandbox::new();
    s.file("orgs/acme/web/Tiltfile", "# web\n");
    s.file("orgs/acme/api/Tiltfile", "# api\n");
    s.dir("orgs/acme/docs");
    s
}

fn no_log_lines(r: &Run) -> bool {
    !["INFO:", "WARN:", "ERROR:"]
        .iter()
        .any(|p| r.stdout.contains(p) || r.stderr.contains(p))
}

// TiltGenerate, example "applications selected": in ~/orgs/acme (or ~/orgs/acme/web), with web
// and api holding a Tiltfile, p6m tilt generate with web and api selected writes
// ~/orgs/acme/Tiltfile from the template with include("web/Tiltfile") and
// include("api/Tiltfile"), replacing any earlier one, and logs "Tiltfile written.  Execute
// 'tilt up' within" and the folder.
#[test]
fn tilt_generate_writes_selected_applications() {
    for place in ["orgs/acme", "orgs/acme/web"] {
        let s = acme();
        s.file("orgs/acme/Tiltfile", EARLIER);
        let r = s.run_tty(
            &s.home.join(place),
            &["tilt", "generate"],
            &[SPACE, DOWN, SPACE, ENTER],
        );
        assert!(
            s.exists("orgs/acme/Tiltfile"),
            "{place}: {}",
            r.transcript()
        );
        let tiltfile = s.read("orgs/acme/Tiltfile");
        assert!(
            !tiltfile.contains(EARLIER.trim()),
            "{}: the earlier Tiltfile is replaced: {}",
            place,
            tiltfile
        );
        assert!(
            tiltfile.starts_with("# List of services to stand up using tilt"),
            "{}: from the template: {}",
            place,
            tiltfile
        );
        for app in ["web", "api"] {
            let line = format!("include(\"{app}/Tiltfile\")");
            assert!(
                tiltfile.contains(&line),
                "{}: {} in {}",
                place,
                line,
                tiltfile
            );
        }
        assert!(
            !tiltfile.contains("docs"),
            "{}: only selected applications: {}",
            place,
            tiltfile
        );
        assert!(
            r.stdout
                .contains("Tiltfile written.  Execute 'tilt up' within"),
            "{place}: {}",
            r.transcript()
        );
        assert!(
            r.stdout.contains("orgs/acme"),
            "{place}: logs the folder: {}",
            r.transcript()
        );
        assert_eq!(r.code, Some(0), "{place}: {}", r.transcript());
    }
}

// TiltNothingSelected, example "nothing selected": in ~/orgs/acme, p6m tilt generate with
// nothing selected warns "No applications selected. Tiltfile not written", and
// ~/orgs/acme/Tiltfile is left as it was, or still doesn't exist.
#[test]
fn tilt_nothing_selected_warns_and_writes_nothing() {
    for earlier in [Some(EARLIER), None] {
        let s = acme();
        if let Some(text) = earlier {
            s.file("orgs/acme/Tiltfile", text);
        }
        let r = s.run_tty(&s.home.join("orgs/acme"), &["tilt", "generate"], &[ENTER]);
        assert!(
            r.stdout
                .contains("No applications selected. Tiltfile not written"),
            "{}",
            r.transcript()
        );
        assert!(
            !r.stdout.contains("Tiltfile written."),
            "{}",
            r.transcript()
        );
        match earlier {
            Some(text) => assert_eq!(s.read("orgs/acme/Tiltfile"), text, "left as it was"),
            None => assert!(!s.exists("orgs/acme/Tiltfile"), "still doesn't exist"),
        }
    }
}

// TiltNoPrompt, example "no prompt": in ~/orgs/acme, with no terminal, or when the developer
// cancels the prompt, p6m tilt generate writes nothing and reports nothing.
#[test]
fn tilt_no_prompt_writes_and_reports_nothing() {
    let s = acme();
    let org = s.home.join("orgs/acme");
    let r = s.run_in(&org, &["tilt", "generate"]);
    assert!(
        !s.exists("orgs/acme/Tiltfile"),
        "no terminal: {}",
        r.transcript()
    );
    assert!(
        r.stdout.trim().is_empty() && r.stderr.trim().is_empty(),
        "no terminal: {}",
        r.transcript()
    );

    let r = s.run_tty(&org, &["tilt", "generate"], &[SPACE, ESC]);
    assert!(
        !s.exists("orgs/acme/Tiltfile"),
        "cancelled: {}",
        r.transcript()
    );
    assert!(no_log_lines(&r), "cancelled: {}", r.transcript());
}

// TiltNoPrompt, example "in ~/orgs itself": p6m tilt generate in ~/orgs writes nothing and
// reports nothing.
#[test]
fn tilt_no_prompt_in_orgs_itself() {
    let s = acme();
    let r = s.run_in(&s.home.join("orgs"), &["tilt", "generate"]);
    assert!(
        !s.exists("orgs/Tiltfile") && !s.exists("orgs/acme/Tiltfile"),
        "{}",
        r.transcript()
    );
    assert!(
        r.stdout.trim().is_empty() && r.stderr.trim().is_empty(),
        "{}",
        r.transcript()
    );
}

// TiltOutsideOrgs, example "outside ~/orgs": p6m tilt generate in /tmp puts "ERROR: You must be
// within your local ~/orgs/ directory." on stderr, exits with error_exit_status and writes
// nothing.
#[test]
fn tilt_outside_orgs_reports_error() {
    let s = acme();
    let tmp = s.dir("tmp");
    let r = s.run_in(&tmp, &["tilt", "generate"]);
    assert!(
        r.stderr
            .contains("ERROR: You must be within your local ~/orgs/ directory."),
        "{}",
        r.transcript()
    );
    assert_eq!(r.code, Some(ERROR_EXIT_STATUS), "{}", r.transcript());
    assert!(
        !s.exists("tmp/Tiltfile") && !s.exists("orgs/acme/Tiltfile"),
        "{}",
        r.transcript()
    );
}
