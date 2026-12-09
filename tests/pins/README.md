# Import pins

The `tests/pin_*.rs` files and the 13 existing unit tests in `src/auth/token_repository.rs` pin what p6m did when it was imported, bugs included. Pins hold behavior steady. They don't approve it. Where a fix changed a behavior on purpose, its pin was re-recorded and the spec test for that fix checks the new behavior.

- **Run:** `cargo test`. The binary-driven pins are Unix-only, because `dirs::home_dir` ignores `HOME` on Windows.
- **Re-record:** `P6M_PIN_BLESS=1 cargo test` rewrites `tests/golden/`. Re-record only when a person has decided the behavior should change.
- **Terminal prompts:** `Sandbox::run_tty` runs p6m under script(1) in a pseudo-terminal and types keys once the prompt is drawn. The `tilt generate` pins use it.

## Not yet pinned

These parts of the surface need the network, a browser or a terminal, or a function that only `src/` can reach. Pinning them needs a seam or a fake server, and adding either changes p6m-cli.

| Surface | Why it isn't pinned |
| --- | --- |
| `repos pull`, the GitHub calls and `git` in `repos push`, prune's listing, the deletes in `repos delete` | GitHub API. Prune's dry run is covered by a unit test in `src/repositories.rs` |
| `open github`, `open argocd` and `open artifactory` inside `~/orgs` | Opens a browser. |
| `workstation` and `workstation check` prompts; `workstation check self` | Needs a terminal; GitHub releases API |
| `login` device-code and PKCE flows, token refresh, `whoami --auth`, `KUBERLR_RESOLVING_VERSION` | Auth0 and the apps API |
| `sso auth0` from apps to kubeconfig; `sso aws` from accounts to EKS and vcluster; `sso azure` past an empty account list | Apps API, AWS SSO and EKS, the Kubernetes API, `az` |
| `generate_kubeconfig`, `uniqueify_kubeconfig`, the AWS role pick, `email_to_org_slug` | Private to modules that use `crate::` items |
| Windows: `HOME`, Poetry under `APPDATA` (panics if unset) | Pins are Unix-only |
