# p6m CLI — architecture

`p6m` is a command-line tool for developers on the p6m platform. It gives them cross-platform conveniences for local development, and encourages conventions, standards and speed. It keeps their GitHub repositories in one layout, sets up package-manager credentials for the organization they're working in, opens that organization's web pages, signs them in to the platform and its Kubernetes clusters, and checks that their workstation has the tools it needs.

## Goals

- One binary that works the same on Windows, macOS and Linux.
- The directory you're in says which organization and repository you mean, so most commands need no arguments. `--org` names an organization from anywhere.
- Moving between organizations is one command, not hand-editing settings files.
- The credentials the tool needs come from environment variables the developer sets, or from signing in.
- The README stays in step with the commands: a change to a command, flag or default updates the README in the same change.

## How it's built

`p6m` is one Rust program. It parses the command line, sets up its environment and runs one command. An error is printed once, at the top, as a single message that carries its chain of causes. Settings files are rendered from templates kept in the repository. The build stamps the binary with the git commit it was built from.

The tool keeps its own state in `~/.p6m`. A hidden development mode points it at the platform's development environment instead, with its state in `~/.p6m-dev`.

Only the commands that keep sign-in tokens in the state folder (`~/.p6m`, or `~/.p6m-dev` with the hidden `--dev` flag) create it: `login`, `whoami` and `sso auth0` (plain `sso` too). If one of them can't, it reports an error and stops. No other command creates it, not even `completions`. With `--dev` the tool prints `Using development environment` on standard output before any command runs. `--help` exits before any of this.

Every log message goes to standard error, prefixed with its level, such as `ERROR: ` or `WARN: `. `-v` (`--verbose`) works on every command and, repeated, shows more detail. An error is reported as one `ERROR: ` line, its causes joined by `: `, and the tool exits 1. Only a usage error (exit 2), `--help` and `--version` (exit 0) and a panic (exit 101) differ. `p6m` with no command is an error too, not help.

`p6m --version` prints the version number alone, after a space. `p6m completions <shell>` prints shell completions for bash, elvish, fish, powershell or zsh on standard output.

## Installing and releasing

Developers install a prebuilt binary from the direct-download links, or build from source with `cargo install`. A person releases a new version by running the "Publish new version" workflow and choosing a major, minor or patch release. It builds natively for Linux and macOS (x86_64 and arm64) and Windows (x86_64), and publishes to GitHub Releases, the p6m Homebrew tap and winget.

## Topics

- [Organizations and repositories](orgs-and-repositories.md): The `~/orgs` layout, and pulling, pruning, pushing and opening repositories.
- [Organization context](org-context.md): Writing package-manager credentials for the organization you're in.
- [Signing in and clusters](sign-in-and-clusters.md): Signing in to the platform, and setting up access to its Kubernetes clusters.
- [Workstation and local tools](workstation-and-local-tools.md): Checking a workstation, clearing caches, Tiltfiles and local tokens.

## Decisions

None recorded yet.
