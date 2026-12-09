//! Spec tests for spec/workstation.allium r31-r33: the quote r33 adds to
//! CheckEcosystems, "`dotnet` checks `dotnet`; `java` checks Java, Maven and
//! `~/.m2/settings.xml`; `javascript` checks Node.js and npm; `python` checks `python3` and
//! `pip3`; `kubernetes` checks `kubectl`, Tilt and k9s."
//!
//! The quote names what each ecosystem checks, not the headings it prints, so each test takes
//! one thing away and expects a 🔴 line in that ecosystem's run and nowhere else in it. Tools come
//! from stubs on a controlled PATH, as in tests/workstation_spec.rs.
//!
//! The other quotes r33 adds (SsoAuth0's kubeconfig entries, SsoAws's ~/.aws/config) describe
//! paths that need Auth0, the platform's apps API or AWS SSO to answer, which nothing points
//! elsewhere, so they stay untested here, as tests/sign_in_spec.rs records.
#![cfg(unix)]
mod common;
use common::*;

/// Every tool the five ecosystems below run.
const TOOLS: [&str; 10] = [
    "dotnet", "java", "mvn", "node", "npm", "kubectl", "tilt", "k9s", "python3", "pip3",
];

fn all_present() -> Sandbox {
    let s = Sandbox::new();
    for t in TOOLS {
        s.stub(t, &format!("echo \"{t} 1.2.3\""));
    }
    s.file(".m2/settings.xml", "");
    s
}

fn failures(r: &Run) -> usize {
    r.stdout
        .lines()
        .filter(|l| l.trim_start().starts_with("🔴"))
        .count()
}

/// `ecosystem` passes with everything present, and each of `checks` fails it once taken away.
fn checks(ecosystem: &str, checks: &[&str]) {
    let s = all_present();
    let r = s.run(&["workstation", "check", ecosystem]);
    assert_eq!(r.code, Some(0), "{}", r.transcript());
    assert_eq!(
        failures(&r),
        0,
        "{ecosystem} passes with everything present: {}",
        r.stdout
    );
    assert_eq!(
        r.stdout
            .lines()
            .filter(|l| l.starts_with("🔍 Checking "))
            .count(),
        checks.len(),
        "{ecosystem} runs one check per thing it checks: {}",
        r.stdout
    );
    for missing in checks {
        let s = all_present();
        if missing.starts_with('~') {
            std::fs::remove_file(s.home.join(missing.trim_start_matches("~/"))).unwrap();
        } else {
            s.stub(missing, "exit 127");
        }
        let r = s.run(&["workstation", "check", ecosystem]);
        assert_eq!(r.code, Some(0), "{}", r.transcript());
        assert_eq!(
            failures(&r),
            1,
            "{ecosystem} without {missing}: {}",
            r.stdout
        );
    }
}

#[test]
fn check_ecosystems_dotnet_checks_dotnet() {
    checks("dotnet", &["dotnet"]);
}

#[test]
fn check_ecosystems_java_checks_java_maven_and_settings() {
    checks("java", &["java", "mvn", "~/.m2/settings.xml"]);
}

#[test]
fn check_ecosystems_javascript_checks_node_and_npm() {
    checks("javascript", &["node", "npm"]);
}

#[test]
fn check_ecosystems_python_checks_python3_and_pip3() {
    checks("python", &["python3", "pip3"]);
}

#[test]
fn check_ecosystems_kubernetes_checks_kubectl_tilt_and_k9s() {
    checks("kubernetes", &["kubectl", "tilt", "k9s"]);
}
