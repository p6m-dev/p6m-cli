# Workstation and local tools

Checking a workstation, clearing caches, Tiltfiles and local tokens.

## Checking a workstation

`p6m workstation check` checks that a developer's machine has what each ecosystem needs: Docker, Java, JavaScript, Python, .NET, Kubernetes and Git, and whether `p6m` itself is up to date. It's a check, so it reports; it changes nothing.

`p6m workstation check` takes the ecosystems to check by name: `self`, `core`, `dotnet`, `javascript`, `java`, `python` and `kubernetes`. Without a name it asks in a multi-select prompt, with `self` and `core` already chosen; without a terminal, or if the prompt is cancelled, it checks nothing. `p6m workstation` alone (or `p6m ws`) asks whether to check or set up. `p6m workstation setup` isn't implemented: it reports the error `not implemented yet` and sets nothing up.

`self` compares the running version with the latest p6m CLI release on GitHub; if it can't read the latest release, it logs an error and goes on. `core` checks Archetect and its configuration file, Git and the git author name and email, Docker, and the Artifactory variables. `dotnet` checks `dotnet`; `java` checks Java, Maven and `~/.m2/settings.xml`; `javascript` checks Node.js and npm; `python` checks `python3` and `pip3`; `kubernetes` checks `kubectl`, Tilt and k9s. A tool passes when it's on the `PATH` and its version command succeeds.

Each check prints a `🔍 Checking <name>` heading on standard output, then a line marked 🟢 when it passes, 🔴 when it fails, or 🟡 when a newer p6m is available. A failing line is followed by `See:` and a page under `https://developer.p6m.dev/docs/workstation/`; a missing git author is followed instead by the `git config` commands that set it. A failed check never fails the command: it exits 0. When an Artifactory variable is set but empty, `core` prints its failing line and then a success line anyway; and the git author check prints nothing when the name or email is set but empty.

## Clearing caches

- `p6m purge ide-files` removes IDE files from the current directory and everything below it, so an IDE can start fresh.
- `p6m purge maven <prefix>` removes the cached Java artifacts for a group id prefix, such as `p6m` or `p6m.platform`.

`purge ide-files` removes `*.iml` files and `.idea` and `.settings` folders. It never removes `.project` or `.classpath`, and it doesn't look inside other hidden folders. It logs each path it removes; with `--dry-run` it logs the same paths and removes nothing. If reading a folder or removing a path fails, it reports an error and stops.

`purge maven` turns the prefix's dots into folders under `~/.m2/repository` and removes that folder. A prefix that starts with `.` or `/` is refused with an error, and nothing is removed. If the folder doesn't exist, it warns and removes nothing. If the removal fails, it reports an error.

## Tiltfiles

`p6m tilt generate` writes a Tiltfile for an organization from a template, for running its applications together under Tilt. Run in `~/orgs/<org>` or one of its repositories, it lists the repositories in `~/orgs/<org>` that have a `Tiltfile` and asks which to include. It writes `~/orgs/<org>/Tiltfile`, including each selected application's `Tiltfile`, and logs that `tilt up` can be run there. When none is selected, it warns `No applications selected. Tiltfile not written` and writes nothing. If the prompt can't run or is cancelled, it writes nothing. Outside `~/orgs` it reports an error.

## Local tokens

`p6m jwt insecure` makes a JWT for local development. It is signed with a known key, so it must never be trusted outside a developer's machine.

The token is signed with HS256 and the key `insecure`, and carries the same fixed claims every time; only its expiry changes. It expires after one day, or after the number of days `--expire-days` (`-e`) gives, which must be at least 1, as its help says. It is printed with no trailing newline. `p6m jwt` alone does nothing.
