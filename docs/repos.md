# Working With Repositories: `p6m repos`

`p6m repos` keeps your `~/orgs` folder in step with GitHub. It clones and pulls repositories, removes local ones that are gone from GitHub, and pushes local folders up as new repositories. Its other names are `p6m repositories` and `p6m repo`.

> **Draft** — every behavior on this page is specified but not yet settled. It describes what the tool does, including the fixes from the import's things-to-fix list.

## Usage

```
p6m repos pull  [--org|-o ORG] [--all|-a] [--dry-run|-d] [--prune|-p]
p6m repos prune [--org|-o ORG] [--dry-run|-d]
p6m repos push  [--all|-a] [--dry-run|-d]
```

There is also a hidden `p6m repos delete [--dry-run|-d]`, left out of `--help` (see [Deleting](#deleting)).

Which organization a command means comes from the folder you're in, as described in [The `~/orgs` Layout](orgs.md).

<!-- example: ReposAlone / repos alone -->
`p6m repos` with no subcommand is an error, not help. For example, it prints `ERROR: No repo command given` and exits with status 1.

<small>Spec: ReposCommand, ReposAlone, error_exit_status</small>

## You Need `GITHUB_TOKEN`

`pull`, `prune` and `delete` need `GITHUB_TOKEN` set to a classic personal access token. Without it, they report an error and change nothing. `push` checks for it later, once it has asked its confirmation; see [Pushing Without `GITHUB_TOKEN`](#pushing-without-github_token).

<!-- example: ReposNeedToken / no token -->
For example, without `GITHUB_TOKEN`, `p6m repos pull`, `p6m repos prune --org acme` or `p6m repos delete` prints one line: `ERROR: GITHUB_TOKEN env variable must be set with a classic personal token. See https://developer.p6m.dev/docs/workstation: environment variable not found`. Nothing else happens, and the exit status is 1.

<small>Spec: ReposNeedToken, error_exit_status</small>

## Pulling With `p6m repos pull`

`p6m repos pull` clones repositories from GitHub into the layout, over SSH. Which organizations it covers depends on where you are:

| Where you are | What it pulls |
| --- | --- |
| inside `~/orgs/<org>` | that organization |
| `~/orgs` itself, or outside `~/orgs` | every organization you have access to, except `p6m-dev` |
| anywhere, with `--org ORG` | organization `ORG` |

By default it clones only the repositories you don't have yet, and leaves existing ones alone. `--all` also pulls the ones you have.

<!-- example: PullRepositories / pulling an organization -->
For example, say `acme` has repositories `web` and `api` on GitHub, and `~/orgs/acme/web` exists. In `~/orgs/acme`, or anywhere with `--org acme`, `p6m repos pull` clones `api` into `~/orgs/acme/api` and leaves `web` as it is.

<!-- example: PullRepositories / --all -->
With the same setup, `p6m repos pull --all` clones `api` and pulls `web`.

<!-- example: PullRepositories / the enterprise -->
If your token sees organizations `acme`, `globex` and `p6m-dev`, `p6m repos pull` in `~/orgs` or `/tmp` pulls `acme` and `globex` as above, and skips `p6m-dev`.

There's no `--new` flag: cloning only what's missing is already the default.

<small>Spec: PullRepositories, skipped_organization</small>

### Trying It First With `--dry-run`

<!-- example: PullRepositories / dry run -->
With `--dry-run`, `p6m repos pull` logs each clone or pull it would make, and changes nothing.

<small>Spec: PullRepositories</small>

### Pruning After a Pull With `--prune`

With `--prune`, `p6m repos pull` prunes afterwards, as `p6m repos prune` does. With `--dry-run` too, it prunes as a [dry run](#trying-a-prune-first-with---dry-run): it lists what it would remove, asks nothing and removes nothing.

<!-- example: PruneDryRun / pull --prune --dry-run -->
For example, take the folders from the [pruning example](#pruning-with-p6m-repos-prune): `~/orgs/acme` holds git repositories `web` and `Old`, and GitHub has `web` and `api`. Running `p6m repos pull --prune --dry-run` in `~/orgs/acme` logs what it would clone or pull, then `Would remove ~/orgs/acme/Old` as a warning. There's no prompt, and nothing changes.

<small>Spec: PullRepositories, PruneRepositories, PruneDryRun</small>

### When a Clone or Pull Fails

A failed clone or pull doesn't stop the others.

<!-- example: PullFailureGoesOn / a failed clone -->
For example, if cloning `api` fails with exit code 128, `p6m repos pull` in `~/orgs/acme` logs an `ERROR` line naming the folder, the exit code and the git command to run, and still clones the other repositories.

<small>Spec: PullFailureGoesOn</small>

## Pruning With `p6m repos prune`

`p6m repos prune` removes local repositories that no longer exist on GitHub, for the organization you're in or the one `--org` names. It works like this:

1. It considers only folders that are git repositories. Other folders are never offered.
2. It compares names without regard to case, so `Web` locally matches `web` on GitHub.
3. It lists the stale ones in a multi-select prompt, with all of them selected.
4. It asks for a final confirmation before it removes anything, and logs each folder it removes.

<!-- example: PruneRepositories / pruning -->
For example, say `~/orgs/acme` holds git repositories `web` and `Old`, and `acme` on GitHub has `web` and `api`. Running `p6m repos prune` in `~/orgs/acme`, keeping `Old` selected and confirming, removes and logs `~/orgs/acme/Old`. `web` stays.

<!-- example: PruneRepositories / case doesn't matter -->
If `~/orgs/acme/Web` is a git repository and GitHub has `web`, `p6m repos prune` in `~/orgs/acme` doesn't offer `Web`.

<!-- example: PruneRepositories / no checkout -->
If `~/orgs/acme` doesn't exist, `p6m repos prune --org acme` logs `No local checkout for acme; nothing to prune.` and exits with status 0.

<small>Spec: PruneRepositories</small>

### Trying a Prune First With `--dry-run`

With `--dry-run` (`-d`), `p6m repos prune` lists each stale repository it would remove, as a warning starting `Would remove `. It shows no prompt and removes nothing. It picks the stale repositories the same way: git repositories only, names compared without regard to case.

<!-- example: PruneDryRun / prune --dry-run -->
For example, with the same folders, `p6m repos prune --dry-run` (or `-d`) in `~/orgs/acme` logs `Would remove ~/orgs/acme/Old` as a warning and shows no prompt. `Old` is still there afterwards.

<small>Spec: PruneDryRun, ReposCommand</small>

### When There's No Organization

`p6m repos prune` always needs one organization.

<!-- example: PruneNeedsOrganization / no organization to prune -->
For example, `p6m repos prune` in `~/orgs` or `/tmp`, without `--org`, prints `ERROR: Could not determine organization. Pass --org <name> or run from within ~/orgs/<org>/.` and exits with status 1.

<small>Spec: PruneNeedsOrganization, error_exit_status</small>

## Pushing With `p6m repos push`

`p6m repos push` pushes local folders to GitHub, creating each one as a private repository in the organization. For a folder that isn't a git repository yet, it makes it one: it commits everything with the message `initial commit`, sets `origin` to `git@github.com:<org>/<repo>.git`, and pushes the current branch.

- Inside a repository's folder, it pushes that folder.
- In an organization's folder, a prompt offers the folders that aren't git repositories yet. With `--all`, it offers the existing git repositories too.

Either way, it asks for a confirmation first. Inside a repository's folder that confirmation defaults to yes; in an organization's folder it defaults to no.

<!-- example: PushRepositories / pushing a new repository -->
For example, if `~/orgs/acme/web` isn't a git repository yet, running `p6m repos push` there and confirming creates `acme/web` on GitHub as private, commits the folder as `initial commit` with `origin` set to `git@github.com:acme/web.git`, and pushes its current branch.

<!-- example: PushRepositories / pushing from an organization -->
If `~/orgs/acme` holds `web` (with no `.git`) and `api` (a git repository), `p6m repos push` in `~/orgs/acme` offers `web` only; with `--all`, both. The chosen ones are pushed after a confirmation that defaults to no.

<small>Spec: PushRepositories, initial_commit_message</small>

### No `--org`

Unlike `pull` and `prune`, `p6m repos push` takes no `--org`. It always works from the folder you're in.

<!-- example: PushRepositories / no --org -->
For example, `p6m repos push --org acme` is a usage error and exits with status 2.

<small>Spec: PushRepositories, ReposCommand, usage_exit_status</small>

### Where You Can Push From

`p6m repos push` needs you inside an organization's folder or a repository's.

<!-- example: PushNeedsFolder / nowhere to push from -->
For example, in `~/orgs` it prints `ERROR: You must be within an organization or repository within ~/orgs/ for this command to work.` In `/tmp` it prints `ERROR: You must be within your local ~/orgs/ directory.` Both exit with status 1.

<small>Spec: PushNeedsFolder, error_exit_status</small>

### Pushing Without `GITHUB_TOKEN`

`p6m repos push` doesn't check `GITHUB_TOKEN` up front. It asks its questions first: the confirmation, and in an organization's folder the folder selection too. Only when it reaches the first repository to push does it report the missing token, with the same error as the other repository commands. It then creates, commits and pushes nothing.

<!-- example: PushNeedsToken / push without a token -->
For example, without `GITHUB_TOKEN`, running `p6m repos push` (with or without `--dry-run`) in `~/orgs/acme/web` from a terminal and confirming prints the `GITHUB_TOKEN` error on standard error. Nothing is created, committed or pushed, and the exit status is 1.

<!-- example: PushNeedsToken / push without a token, declined -->
If you decline the confirmation instead, nothing happens and no error is reported.

<small>Spec: PushNeedsToken, ReposNeedToken, error_exit_status</small>

## Deleting With `p6m repos delete` {#deleting}

The hidden `p6m repos delete` deletes a GitHub repository, after a confirmation. It needs `GITHUB_TOKEN`, like `pull` and `prune`. It works only inside `~/orgs`, and only in organizations allowed for deletion: today, those whose names contain `example`. Exactly which organizations are allowed is the tool's choice.

<!-- example: DeleteRepositories / deleting in an example organization -->
For example, in `~/orgs/my-example-org/web`, `p6m repos delete` deletes `my-example-org/web` on GitHub once you confirm.

<!-- example: DeleteRepositories / refused -->
In `~/orgs/acme`, `~/orgs/playstation-x` or `~/orgs/playstation-x/web`, `p6m repos delete` prints `ERROR: Repositories can only be deleted from 'example' organizations` and deletes nothing.

<small>Spec: DeleteRepositories, DeleteAllowed</small>

### Outside `~/orgs`

Outside `~/orgs`, `p6m repos delete` does nothing, and it isn't an error.

<!-- example: DeleteOutsideOrgs / outside ~/orgs -->
For example, with `GITHUB_TOKEN` set, `p6m repos delete` in `/tmp` deletes nothing, reports no error and exits with status 0. With `--dry-run`, it first warns that it's a dry run.

<small>Spec: DeleteOutsideOrgs</small>
