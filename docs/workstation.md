# Checking Your Machine: `p6m workstation`

`p6m workstation check` checks that your machine has what each ecosystem needs: Docker, Java, JavaScript, Python, .NET, Kubernetes and Git, and whether `p6m` itself is up to date. It's a check, so it reports; it changes nothing. The short name for `p6m workstation` is `p6m ws`.

> **Draft** — every behavior on this page is specified but not yet settled. It describes what the tool does, including the fixes from the import's things-to-fix list.

## Usage

```
p6m workstation|ws check [self|core|dotnet|javascript|java|python|kubernetes ...]
p6m workstation|ws setup
```

An ecosystem name that isn't in this list is a usage error (exit status 2).

<small>Spec: WorkstationCommand, usage_exit_status</small>

## Checking Ecosystems

Name the ecosystems to check after `check`. For each, `p6m` runs that ecosystem's checks in order, and prints each check's result on standard output under a `🔍 Checking <name>` heading. Today, each ecosystem checks these:

| Ecosystem | Checks |
| --- | --- |
| `core` | Archetect and its configuration file, Git, the git author name and email, Docker, and the Artifactory variables |
| `dotnet` | `dotnet` |
| `java` | Java, Maven and `~/.m2/settings.xml` |
| `javascript` | Node.js and npm |
| `python` | `python3` and `pip3` |
| `kubernetes` | `kubectl`, Tilt and k9s |

The exact checks, their order and their names aren't promised yet: the spec leaves them to the tool.

Each result line is marked:

| Mark | Meaning |
| --- | --- |
| 🟢 | passed |
| 🔴 | failed |
| 🟡 | a newer `p6m` exists |

A failed check is followed by a `See:` line, a link under `https://developer.p6m.dev/docs/workstation` to that check's own page.

<!-- example: CheckEcosystems / named ecosystems -->
For example, if `docker` isn't on your `PATH` but everything else `core` needs is, `p6m workstation check core java` prints a `🔍 Checking <name>` heading for each of `core`'s checks and then `java`'s. Docker's line is:

```
🔴 Docker is required, but was not found on the PATH
See: https://developer.p6m.dev/docs/workstation/core/docker/
```

The exit status is 0.

<!-- example: CheckEcosystems / a tool that fails its version command -->
If `docker --version` exits with status 3, `p6m ws check core` prints `🔴 Docker was found, but returned an unexpected Status Code: 3` for Docker, with its `See:` line.

<small>Spec: CheckEcosystems, EcosystemChecks, docs_prefix</small>

### A Failed Check Doesn't Fail the Command

A failed check prints its 🔴 line and `See:` line, and checking carries on. The exit status is 0 however many checks fail.

<!-- example: ChecksNeverFail / a failed check doesn't fail the command -->
For example, with every tool missing, `p6m workstation check core dotnet java javascript python kubernetes` prints a 🔴 line for every check and still exits with status 0.

<small>Spec: ChecksNeverFail, CheckEcosystems</small>

### Choosing From a Prompt

`p6m workstation check` with no ecosystem asks which ones to check, in a multi-select prompt listing all seven, with `self` and `core` selected. Without a terminal, it does nothing.

<!-- example: CheckPrompt / the prompt -->
For example, in a terminal, `p6m workstation check` lists the seven ecosystems with `self` and `core` chosen, and checks the ones you choose.

<!-- example: CheckPrompt / no terminal -->
Without a terminal, `p6m workstation check` checks nothing, prints nothing, and exits with status 0.

<small>Spec: CheckPrompt</small>

## Is `p6m` Up to Date? Checking `self`

The `self` check compares the running `p6m` with the latest `p6m` CLI release on GitHub.

<!-- example: CheckSelf / an older p6m -->
For example, if the latest release is newer than the version you're running, `p6m workstation check self` prints a 🟡 line naming both versions, and a `See:` line.

<!-- example: CheckSelf / GitHub can't be reached -->
If GitHub can't be reached, `p6m workstation check self` logs an `ERROR` line on standard error and exits with status 0.

<small>Spec: CheckSelf</small>

## Two Oddities in the `core` Checks

Two `core` checks behave oddly today. They're kept as they are during the import.

- If `ARTIFACTORY_IDENTITY_TOKEN` is set but empty, the Artifact Management Tokens check prints its failure and then a success line as well.
- If git's `user.name` or `user.email` is set but empty, the Git User Name and Email check prints its heading and nothing else.

<!-- example: CoreCheckOddities / an empty Artifactory variable -->
For example, with `ARTIFACTORY_USERNAME` set and `ARTIFACTORY_IDENTITY_TOKEN` set but empty, `p6m workstation check core` prints the Artifact Management Tokens check's 🔴 line and `See:` line, and then `🟢 Artifactory Tokens Found`.

<!-- example: CoreCheckOddities / an empty git author -->
With git's `user.name` set but empty, `p6m workstation check core` prints the Git User Name and Email check's heading and nothing else.

<small>Spec: CoreCheckOddities</small>

## `p6m workstation` on Its Own

In a terminal, `p6m workstation` (or `p6m ws`) on its own asks whether to Check or Setup. Without a terminal, it does nothing and exits with status 0.

<!-- example: WorkstationPrompt / workstation alone -->
For example, `p6m ws` in a terminal shows a prompt with the choices Check and Setup.

<small>Spec: WorkstationPrompt</small>

## `p6m workstation setup` Isn't Implemented

`p6m workstation setup` exists, but isn't implemented. It reports an error, sets nothing up and exits with status 1. It doesn't crash.

<!-- example: WorkstationSetup / setup -->
For example, `p6m workstation setup`, or choosing Setup at the prompt, prints `ERROR: not implemented yet` on standard error and sets nothing up. It exits with status 1, like every error (see [Exit Statuses](cli.md#exit-statuses)).

<small>Spec: WorkstationSetup, error_exit_status</small>
