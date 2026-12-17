# Organizations and repositories

The `~/orgs` layout, and pulling, pruning, pushing and opening repositories.

## The layout

Every repository lives at `~/orgs/<org>/<repo>`. The tool reads where you are in that tree: inside `~/orgs/<org>` you mean that organization, inside one of its repositories you mean that repository, and at `~/orgs` or outside it you mean every organization you can see (the enterprise). The repository and organization commands work this way. `context` always needs one organization: run outside an organization's folder without `--org`, it reports an error and writes nothing.

## Pulling

`p6m repos pull` clones repositories from GitHub into the layout. From `~/orgs` or outside it, it covers every organization the developer has access to; inside an organization, just that one; with `--org`, the named one from anywhere. The enterprise means every organization the token can see except `p6m-dev`. By default it clones, over SSH, only the repositories missing locally, creating `~/orgs/<org>` if needed; `--all` (`-a`) also runs `git pull` in the ones already there. A clone or pull that fails is logged as an error, and the rest go on. `--dry-run` (`-d`) logs what it would clone or pull and changes nothing. With `--prune` (`-p`), it then prunes as below, as a dry run too when `--dry-run` is given.

Every repository command needs `GITHUB_TOKEN`, a classic personal access token. Without it, the command reports an error that points to the developer docs at `https://developer.p6m.dev/docs/workstation`, and does nothing else. `p6m repos` (or `p6m repo`) with no subcommand is an error.

## Pruning

`p6m repos prune` removes local repositories that no longer exist on GitHub, for the organization you're in or the one `--org` names. It only considers directories that are git repositories. It lists the stale ones in a multi-select prompt with all of them selected, and asks for a final confirmation before it deletes anything. Names are compared without regard to case. If the organization has no folder under `~/orgs`, there is nothing to prune. From `~/orgs` or outside it without `--org`, it reports an error. With `--dry-run` (`-d`), it asks nothing: it logs `Would remove <folder>` as a warning for each stale repository and removes nothing.

## Pushing

The tool can also push local repositories to GitHub, creating them in the organization. `p6m repos push` works on the folder you're in; it takes no `--org`. It asks its questions before it checks for `GITHUB_TOKEN`; without the token, it reports the same error when it reaches the first repository to push, and pushes nothing.

Inside a repository folder it asks for confirmation (default yes), then creates the repository in the organization as private; if that fails, it warns that the repository may already exist and goes on. If the folder isn't a git repository yet, it runs `git init`, commits everything as `initial commit` and adds `git@github.com:<org>/<repo>.git` as `origin`. Then it pushes the current branch to `origin`. Inside an organization folder it offers the folders that aren't git repositories yet (every folder, with `--all`) in a multi-select prompt, asks for confirmation (default no), and pushes each one chosen the same way. `--dry-run` logs the steps and changes nothing. At `~/orgs` or outside it, it reports an error.

## Deleting

A hidden `p6m repos delete` deletes repositories on GitHub. Inside a repository folder it asks to confirm deleting that repository; inside an organization folder it offers that organization's local folders in a multi-select prompt and asks to confirm. It refuses with an error unless the organization's name contains `example`. Outside `~/orgs` it does nothing. `--dry-run` logs what it would delete and deletes nothing.

## Opening pages

`p6m open` opens a web page for the organization or repository you're in: its GitHub page (`github`, `gh`), its Artifactory repositories (`artifactory`, `af`) or its ArgoCD (`argocd`, `argo`, `acd`). Each organization has one ArgoCD, so `argocd` takes no environment. Unlike the other commands, `p6m open` needs you inside `~/orgs`: outside it, it reports an error and opens nothing. At `~/orgs` itself, `github` opens the enterprise's GitHub page.
