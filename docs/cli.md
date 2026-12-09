# What Every `p6m` Command Shares

Every `p6m` command runs the same way: it reads the command line and runs one command. This page covers what they all have in common: the global flags, the state folder, errors and exit statuses, logs, `p6m --version` and `p6m completions`.

> **Draft** — every behavior on this page is specified but not yet settled. It describes what the tool does, including the fixes from the import's things-to-fix list.

## The Command Line

```
p6m [-v|--verbose ...] [--dev] <command>
p6m --version
p6m completions bash|elvish|fish|powershell|zsh
```

`-v` (`--verbose`) and `--dev` work on every command. `--dev` is hidden: it doesn't appear in `--help`.

<small>Spec: CliShell</small>

## The State Folder

`p6m` keeps its own state in `~/.p6m`. Only the commands that keep sign-in tokens create that folder: `p6m login`, `p6m whoami`, `p6m sso auth0` and plain `p6m sso`. Each creates it, if it isn't there, before doing anything else. Every other command leaves it alone, and doesn't create it.

<!-- example: StateFolderFirst / a token command makes the state folder -->
For example, if `~/.p6m` doesn't exist, running `p6m login`, `p6m whoami`, `p6m sso auth0` or `p6m sso` leaves `~/.p6m` in place afterwards. `~/.p6m-dev` isn't created.

<!-- example: StateFolderLeftAlone / other commands leave it alone -->
If `~/.p6m` doesn't exist, running `p6m completions bash`, `p6m jwt insecure` or `p6m --dev jwt insecure` creates neither `~/.p6m` nor `~/.p6m-dev`.

`--help` exits before any of this.

<!-- example: StateFolderLeftAlone / help comes before -->
For example, `p6m --help` creates no state folder.

<small>Spec: StateFolderFirst, StateFolderLeftAlone, CliShell</small>

### Development Mode With `--dev`

The hidden `--dev` flag points `p6m` at the platform's development environment instead. The token commands then keep their state in `~/.p6m-dev` rather than `~/.p6m`.

<!-- example: StateFolderFirst / development mode -->
For example, if `~/.p6m-dev` doesn't exist, `p6m --dev whoami` creates `~/.p6m-dev` instead of `~/.p6m`.

With `--dev`, every command, not only the token commands, prints `Using development environment` on standard output before its own output.

<!-- example: DevNotice / the development notice -->
For example, `p6m --dev jwt insecure` prints `Using development environment` on standard output before the token.

<small>Spec: StateFolderFirst, DevNotice</small>

### When the Folder Can't Be Made

If a token command can't create the state folder, it reports an error and stops: it signs nothing in. Other commands don't touch the folder, so they aren't affected.

<!-- example: StateFolderFails / the state folder can't be made -->
For example, if `~/.p6m` is a file rather than a folder, `p6m whoami` (or `p6m login`, `p6m sso auth0`, plain `p6m sso`) reports an `ERROR` line, exits with status 1, and signs nothing in.

<!-- example: StateFolderFails / no effect on other commands -->
With the same file in the way, `p6m jwt insecure` runs as usual.

<small>Spec: StateFolderFails, error_exit_status</small>

## Errors

An error is printed once, on standard error, as a single line. The line starts with `ERROR: `, followed by the error and its chain of causes, joined by `: `.

<!-- example: ErrorReporting / an error with causes -->
For example, if `GITHUB_TOKEN` isn't set, `p6m repos pull` prints one line on standard error starting with `ERROR: `, holding the error and its causes joined by `: `.

Running `p6m` with no command is an error too. It doesn't show help.

<!-- example: ErrorReporting / no command -->
For example, `p6m` on its own prints `ERROR: No command given` on standard error.

<small>Spec: ErrorReporting</small>

## Exit Statuses

`p6m` exits with status 1 after an error. Only these exit differently:

| What happened | Exit status |
| --- | --- |
| An error | 1 |
| `--help` or `--version` | 0 |
| A usage error: a bad flag, value or subcommand | 2 |
| A crash (a Rust panic) | 101 |

<!-- example: ErrorReporting / an error with causes -->
<!-- example: ErrorReporting / no command -->
For example, the `GITHUB_TOKEN` error above exits with status 1, and so does `p6m` with no command.

<!-- example: UsageErrorExit / a usage error -->
`p6m completions tcsh`, or `p6m purge` with no subcommand, prints the usage error or help on standard error and exits with status 2.

<!-- example: PanicExit / a panic -->
A command that panics exits with status 101. A panic is a bug: no command is meant to panic.

<small>Spec: ErrorReporting, UsageErrorExit, PanicExit, error_exit_status, usage_exit_status, panic_exit_status</small>

## Logs

Every log message goes to standard error, prefixed with its level, such as `ERROR: ` or `WARN: `. `-v` shows more detail, and repeating it shows more still.

<!-- example: LogOutput / logs on stderr -->
For example, if `~/.m2/repository/com/example` doesn't exist, `p6m -v purge maven com.example` prints a line starting `WARN: Maven cache directory does not exist:` on standard error, and nothing on standard output.

<small>Spec: LogOutput, CliShell</small>

## `p6m --version`

`p6m --version` prints the version number on standard output, after a single space, and exits with status 0.

<!-- example: PrintVersion / the version -->
For example, for version 0.10.1, `p6m --version` prints ` 0.10.1`.

<small>Spec: PrintVersion</small>

## Shell Completions With `p6m completions`

`p6m completions <shell>` prints shell completions on standard output, for `bash`, `elvish`, `fish`, `powershell` or `zsh`. The script's exact text isn't specified; the tool decides it. Any other shell is a usage error.

<!-- example: PrintCompletions / bash completions -->
For example, `p6m completions bash` prints the bash completion script on standard output, and a note on standard error that it's generating them.

<small>Spec: PrintCompletions, Completions, CliShell</small>
