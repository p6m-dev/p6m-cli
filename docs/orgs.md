# The `~/orgs` Layout and `p6m open`

`p6m` reads the folder you run it in to work out what you mean. Most commands need no arguments: where you stand says which organization or repository you're talking about.

> **Draft** — every behavior on this page is specified but not yet settled.

## The Layout

Every repository lives at `~/orgs/<org>/<repo>`. The folder you're in sets the level a command works at:

| Where you are | What you mean |
| --- | --- |
| `~/orgs/<org>/<repo>`, or any folder below it | that repository, in organization `<org>` |
| `~/orgs/<org>` | organization `<org>` |
| `~/orgs` itself, or any folder outside `~/orgs` | the enterprise: every organization you can see |

The repository and organization commands work this way. `p6m open` is the exception: it works only inside `~/orgs` (see [Outside `~/orgs`](#outside-orgs)).

<!-- example: FolderLevel / inside a repository -->
For example, in `~/orgs/acme/web`, or a folder below it such as `~/orgs/acme/web/src`, you mean repository `web` in organization `acme`.

<!-- example: FolderLevel / inside an organization -->
In `~/orgs/acme`, you mean organization `acme`.

<!-- example: FolderLevel / at ~/orgs or outside it -->
In `~/orgs`, or in `/tmp`, you mean the enterprise.

<small>Spec: FolderLevel</small>

## Opening Pages With `p6m open`

`p6m open` opens a web page in your browser for the organization or repository you're in.

```
p6m open github|gh
p6m open artifactory|af
p6m open argocd|argo|acd
```

| Subcommand | Short forms | Opens |
| --- | --- | --- |
| `github` | `gh` | the GitHub page |
| `artifactory` | `af` | the organization's Artifactory repositories |
| `argocd` | `argo`, `acd` | the organization's ArgoCD |

None of them takes an argument.

The exact address of each page isn't specified; the tool decides it.

<small>Spec: OpenCommand, PageAddress</small>

### GitHub

`p6m open github` opens the GitHub page for the level you're at: the repository's page inside a repository, the organization's page inside an organization, and the enterprise's page at `~/orgs`.

<!-- example: OpenGitHubPage / GitHub for a repository -->
For example, in `~/orgs/acme/web`, `p6m open github` (or `p6m open gh`) opens the GitHub page for repository `web`.

<!-- example: OpenGitHubPage / GitHub for an organization -->
In `~/orgs/acme`, `p6m open gh` opens the GitHub page for organization `acme`.

<!-- example: OpenGitHubPage / GitHub at ~/orgs -->
In `~/orgs`, `p6m open github` opens the enterprise's GitHub page.

<small>Spec: OpenGitHubPage</small>

### Artifactory

`p6m open artifactory` opens the Artifactory repositories of the organization you're in. Inside a repository, it opens its organization's page, not a page for the repository.

<!-- example: OpenArtifactoryPage / Artifactory for an organization -->
For example, in `~/orgs/acme`, `p6m open artifactory` (or `p6m open af`) opens `acme`'s Artifactory repositories.

<!-- example: OpenArtifactoryPage / Artifactory from a repository -->
In `~/orgs/acme/web`, `p6m open af` opens the same page as it does from `~/orgs/acme`.

<small>Spec: OpenArtifactoryPage</small>

### ArgoCD

`p6m open argocd` opens the ArgoCD of the organization you're in, from the organization's folder or from any of its repositories.

<!-- example: OpenArgoCDPage / ArgoCD for an organization -->
For example, in `~/orgs/acme` or `~/orgs/acme/web`, `p6m open argocd` (or `p6m open argo`, or `p6m open acd`) opens `acme`'s ArgoCD.

Each organization has one ArgoCD, so `p6m open argocd` takes no environment.

<!-- example: OpenArgoCDPage / no environment -->
For example, in `~/orgs/acme`, `p6m open argocd prod` (or `dev`, or `staging`) is a usage error: it exits with status 2 and opens no page.

<small>Spec: OpenArgoCDPage, OpenCommand, usage_exit_status</small>

### When There's No Organization

Artifactory and ArgoCD pages belong to an organization, so they need one. Run at `~/orgs` itself, `p6m open artifactory` and `p6m open argocd` report an error and open no page. (`p6m open github` works there: it opens the enterprise's page.)

<!-- example: OpenNeedsOrganization / no organization to open -->
For example, `p6m open artifactory` or `p6m open argocd` in `~/orgs` reports an error, exits with status 1, and opens no page.

<small>Spec: OpenNeedsOrganization, error_exit_status</small>

### Outside `~/orgs` {#outside-orgs}

Unlike the other commands, `p6m open` needs you inside `~/orgs`. Outside it, every `p6m open` subcommand reports an error and opens nothing, even though the layout reads a folder outside `~/orgs` as the enterprise. To open the enterprise's GitHub page, run `p6m open github` at `~/orgs` itself.

<!-- example: OpenOutsideOrgs / GitHub outside ~/orgs -->
For example, in `/tmp`, `p6m open github` (or any other `p6m open` subcommand) reports an error, exits with status 1, and opens no page.

<small>Spec: OpenOutsideOrgs, error_exit_status</small>
