# Local Tools: `p6m purge`, `p6m jwt` and `p6m tilt`

Three small commands help on your own machine. `p6m purge` clears out files that get in the way: IDE project files, or cached Java artifacts. `p6m jwt insecure` makes a throwaway token for local development. `p6m tilt generate` writes a Tiltfile for running an organization's applications together under Tilt.

> **Draft** — every behavior on this page is specified but not yet settled. It describes what the tool does, including the fixes from the import's things-to-fix list.

## Clearing IDE Files With `p6m purge ide-files`

```
p6m purge ide-files [--dry-run]
```

`p6m purge ide-files` removes IDE files from the current folder and everything below it, so an IDE can start fresh. It removes anything named `*.iml`, `.idea` or `.settings`, and logs each one it removes.

Two things are left alone:

- Files and folders inside hidden folders (ones whose name starts with `.`, such as `.hidden/`) are skipped.
- `.project` and `.classpath` files stay, even though they're Eclipse files.

<!-- example: PurgeIdeFiles / IDE files go, other files stay -->
For example, say the current folder holds `a.iml`, `.idea/`, `.settings/`, `.project`, `.classpath`, `keep.txt`, `sub/b.iml`, `sub/.idea/` and `.hidden/c.iml`. Running `p6m purge ide-files` removes and logs `a.iml`, `.idea`, `.settings`, `sub/b.iml` and `sub/.idea`. `.project`, `.classpath`, `keep.txt` and everything in `.hidden` stay.

<small>Spec: PurgeIdeFiles, PurgeCommand</small>

### Trying It First With `--dry-run`

With `--dry-run`, it lists what it would remove and removes nothing.

<!-- example: PurgeIdeFilesDryRun / a dry run -->
For example, in the same folder, `p6m purge ide-files --dry-run` logs the same paths, warns that nothing will be deleted, and leaves every file where it is.

<small>Spec: PurgeIdeFilesDryRun</small>

## Clearing Cached Java Artifacts With `p6m purge maven`

```
p6m purge maven <prefix>
```

`p6m purge maven <prefix>` removes the cached Java artifacts for a group id prefix, such as `p6m` or `p6m.platform`. The prefix's dots become folders under `~/.m2/repository`, and that folder is removed and logged. Other folders stay.

<!-- example: PurgeMaven / a dotted prefix -->
For example, if `~/.m2/repository/com/example` and `~/.m2/repository/com/other` both exist, `p6m purge maven com.example` removes and logs `~/.m2/repository/com/example`. `com/other` stays.

<small>Spec: PurgeMaven, PurgeCommand</small>

### Nothing Cached for the Prefix

If no folder matches the prefix, it warns that the folder doesn't exist and removes nothing. This isn't an error.

<!-- example: PurgeMavenMissing / nothing cached for the prefix -->
For example, if `~/.m2/repository/org/nothing` doesn't exist, `p6m purge maven org.nothing` warns, removes nothing and exits with status 0.

<small>Spec: PurgeMavenMissing</small>

### A Prefix That Starts With `.` or `/`

A prefix that starts with `.` or `/` is refused. It reports an invalid purge path and removes nothing.

<!-- example: PurgeMavenRefusesPath / a prefix that starts with . or / -->
For example, `p6m purge maven .com` or `p6m purge maven /etc` reports an invalid purge path, exits with status 1, and removes nothing.

<small>Spec: PurgeMavenRefusesPath, error_exit_status</small>

## When a Removal Fails

If `p6m purge` can't remove something, it reports an error naming the path and stops: nothing more is removed. That happens when an IDE file can't be removed, when a folder below the current one can't be read, or when `p6m purge maven` can't remove its folder.

<!-- example: PurgeFailureErrors / a removal fails -->
For example, if an IDE file under the current folder can't be removed, `p6m purge ide-files` prints an `ERROR` line naming the path on standard error, exits with status 1, and removes nothing more. So does `p6m purge maven com.example` when its folder can't be removed.

<small>Spec: PurgeFailureErrors, error_exit_status</small>

## Usage Errors

`p6m purge` needs a subcommand, and `p6m purge maven` needs a prefix. `p6m purge` alone, or `p6m purge maven` with no prefix, is a usage error.

<small>Spec: PurgeCommand</small>

## Making a Local Token With `p6m jwt insecure`

```
p6m jwt insecure [--expire-days|--expire|-e DAYS]
```

`p6m jwt insecure` (or its short form `p6m jwt u`) makes a JWT for local development. It's signed with a known key, `insecure`, so it must never be trusted outside a developer's machine.

The token it prints:

- has the header `{"alg": "HS256", "typ": "JWT"}` and is signed with the key `insecure`;
- carries a fixed set of claims, plus an expiry. Which claims, and their values, isn't specified; the tool decides them;
- expires one day from now, unless you give `--expire-days`;
- is printed with no newline after it.

<!-- example: InsecureToken / a token for local development -->
For example, `p6m jwt insecure` prints a token, with no trailing newline, that expires one day from now.

<small>Spec: InsecureToken, JwtCommand, InsecureClaims, default_expire_days</small>

### Choosing the Expiry

`--expire-days DAYS` sets how many days the token lasts. `--expire` and `-e` are other names for the same option.

<!-- example: InsecureToken / a longer expiry -->
For example, `p6m jwt insecure --expire-days 7`, `p6m jwt insecure -e 7` and `p6m jwt insecure --expire 7` all print a token that expires seven days from now.

The fewest days it accepts is 1; anything below 1 is a usage error.

<!-- example: InsecureToken / one day is the least -->
For example, `p6m jwt insecure -e 1` prints a token. `p6m jwt insecure -e 0` is a usage error and exits with status 2.

<!-- example: InsecureToken / the help -->
`p6m jwt insecure --help` describes `--expire-days` as `An integer in days that must be 1 or more`.

<small>Spec: InsecureToken, min_expire_days</small>

### `p6m jwt` on Its Own

`p6m jwt` with no subcommand does nothing: it prints nothing and exits with status 0. It doesn't show help.

<!-- example: JwtAlone / jwt alone -->
For example, `p6m jwt` prints nothing and exits with status 0.

<small>Spec: JwtAlone</small>

## Running Applications Together With `p6m tilt generate`

```
p6m tilt generate
```

`p6m tilt generate` writes a Tiltfile for an organization from a template, so you can run its applications together under Tilt. Run it inside an organization's folder, `~/orgs/<org>`, or inside one of its repositories.

It offers, in a prompt, every folder in `~/orgs/<org>` that holds a Tiltfile, shown as `<org>/<repo>`. It writes `~/orgs/<org>/Tiltfile` with an `include` for each application you select, replacing any Tiltfile already there, and then logs where to run `tilt up`.

<!-- example: TiltGenerate / applications selected -->
For example, say `~/orgs/acme/web` and `~/orgs/acme/api` each hold a Tiltfile. Inside `~/orgs/acme` (or `~/orgs/acme/web`), running `p6m tilt generate` and selecting `web` and `api` writes `~/orgs/acme/Tiltfile` from the template, with `include("web/Tiltfile")` and `include("api/Tiltfile")`, replacing any earlier one. It then logs `Tiltfile written.  Execute 'tilt up' within` followed by the folder.

The template's other contents aren't specified here.

<small>Spec: TiltGenerate, TiltCommand</small>

### Selecting Nothing

If you select no applications, it warns and writes nothing.

<!-- example: TiltNothingSelected / nothing selected -->
For example, inside `~/orgs/acme`, running `p6m tilt generate` and selecting nothing warns `No applications selected. Tiltfile not written`, and `~/orgs/acme/Tiltfile` is left as it was, or still doesn't exist.

<small>Spec: TiltNothingSelected</small>

### When There's No Prompt

If the prompt can't run, because there's no terminal, or you cancel it, nothing is written and nothing is reported. The same happens in `~/orgs` itself, outside any organization's folder.

<!-- example: TiltNoPrompt / no prompt -->
For example, inside `~/orgs/acme` with no terminal, `p6m tilt generate` writes nothing and reports nothing.

<!-- example: TiltNoPrompt / in ~/orgs itself -->
Run in `~/orgs` itself, it also writes nothing and reports nothing.

<small>Spec: TiltNoPrompt, TiltCommand</small>

### Outside `~/orgs`

Anywhere outside `~/orgs`, it reports an error and writes nothing. Like every error, it exits with status 1.

<!-- example: TiltOutsideOrgs / outside ~/orgs -->
For example, in `/tmp`, `p6m tilt generate` prints `ERROR: You must be within your local ~/orgs/ directory.` on standard error and writes nothing.

<small>Spec: TiltOutsideOrgs, error_exit_status</small>
