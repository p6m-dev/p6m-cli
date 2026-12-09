# p6m Developer CLI

This command line utility provides a number of cross-platform conveniences for local development, and encourages
conventions, standards, and speed.

## Installation

Direct download links can be found [here][p6m binaries azure bin]

### Windows

Only available as a direct download for now.
<!-- Add winget command when appropriate -->

### MacOS / Linux

Install using brew:

```sh
brew install p6m-dev/tap/p6m
p6m --version
```

Also available through direct download.

## Install from source code
```sh
sudo cargo install --force --git ssh://git@github.com/p6m-dev/p6m-cli.git --root /usr/local
p6m --version
```

## Post Configuration

Some commands rely on environment variables being set in your shell:

For Artifactory-related commands (`p6m context`), you need the following set:

```shell
ARTIFACTORY_USERNAME         # your e-mail address
ARTIFACTORY_IDENTITY_TOKEN   # Generate an Identity Token in Artifactory ("Edit Settings" menu option)
```

For Github-related command (`p6m repos`), you need the follow set:

```shell 
GITHUB_TOKEN  # Generate a classic Personal Access Token in your Github account
```

## Commands

### Managing Repositories

_Make sure you have configured your `GITHUB_TOKEN` environment variable, before using these commands._

From the root or outside of your local `~/orgs` directory, you can pull all repos from all organizations you have access to:

```shell
p6m repos pull  # Pulls all repos from all organizations 
```

From inside an organization within `~/orgs` (Ex: ~/orgs/p6m-example), you can pull all repos from within that organization:

```shell
p6m repos pull  # Pulls all repos for the organization you are currently in 
```

From any directory, you can specify which organization to pull repos from:

```shell
p6m repos pull --org p6m-example  # Pulls all p6m-example repos to ~/orgs/p6m-example 
```

By default, `pull` clones only repositories that are missing locally; repositories you already have are left alone.
Add `--all` (`-a`) to also update (`git pull`) the repositories that already exist locally:

```shell
p6m repos pull --all  # Clone missing repos and git-pull existing ones
```

Pull and also prune local repos that no longer exist on GitHub (interactive selection):

```shell
p6m repos pull --prune  # Pull, then prompt to remove local repos no longer on GitHub
```

Pruning local repositories that no longer exist on GitHub:

```shell
p6m repos prune  # From inside ~/orgs/<org>, lists stale local repos and prompts before deleting
# or
p6m repos prune --org p6m-example  # From anywhere
```

The `prune` subcommand only considers directories with a `.git` folder, presents a multi-select prompt
(all stale repos preselected), and asks for a final confirmation before any deletion.

### Changing Contexts

_Make sure you have configured your `ARTIFACTORY_USERNAME` & `ARTIFACTORY_IDENTITY_TOKEN` environment variable, before using these commands._

When changing between organizations, you may need to change local configuration to work specifically with that organization.

For example, you may need to change your `~/.m2/settings.xml` to pull artifacts from your organization.  You can easily do so by executing the following command:

```shell
p6m context # From within an organization within ~/orgs
# or
p6m context --org p6m-example  # From anywhere
```

### Looking up Resources

You can quickly view external resources, such as the current GitHub page for the organization or repository you are currently
in, or viewing the Artifactory repositories for the organization you are currently in.

```shell
# Github
p6m open github
p6m open gh

# Artifactory
p6m open artifactory
p6m open af

#ArgoCD
p6m open argocd
p6m open argo
p6m open acd
```

### Purging Local Caches

```shell
p6m purge ide-files # Removes all IDE files from the current directory, recursively, allowing an IDE reset

p6m purge maven {groupId prefix} # Removes all Java Artifacts for the given groupId prefix
# Ex: p6m purge maven p6m
# Ex: p6m purge maven p6m.platform
```

### Automatic SSO Configuration

You can automate configuration of your AWS SSO profiles and credentials to Kubernetes clusters available to you.

* Aws subcommand requires installation of the [AWS cli](https://docs.aws.amazon.com/cli/latest/userguide/getting-started-install.html)

* Azure subcommand requires installation of the [Azure CLI](https://learn.microsoft.com/en-us/cli/azure/install-azure-cli)

```shell
p6m sso # Runs the auth0 subcommand

p6m sso aws # Replaces your ~/.aws/config and updates ~/.kube/config with entries for EKS clusters.

p6m sso azure # updates ~/.kube/config with entries for AKS clusters.
```

### Shell Completions

`p6m completions <shell>` prints a completion script for `bash`, `elvish`, `fish`, `powershell` or `zsh` on standard output.
A note that it is generating them goes to standard error, so redirecting standard output captures only the script.

Install it for your shell:

```shell
# bash
mkdir -p ~/.local/share/bash-completion/completions
p6m completions bash > ~/.local/share/bash-completion/completions/p6m

# zsh: then add `fpath=(~/.zfunc $fpath)` before `compinit` in ~/.zshrc
mkdir -p ~/.zfunc
p6m completions zsh > ~/.zfunc/_p6m

# fish
p6m completions fish > ~/.config/fish/completions/p6m.fish

# elvish
p6m completions elvish >> ~/.config/elvish/rc.elv

# powershell
p6m completions powershell >> $PROFILE
```

Open a new shell to pick up the completions.

<!-- Spec: PrintCompletions, CliShell (draft). See docs/cli.md. -->

[p6m binaries azure bin]: https://naxpublicstuffs.blob.core.windows.net/binaries?comp=list&restype=container
