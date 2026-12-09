# Signing in and clusters

Signing in to the platform, and setting up access to its Kubernetes clusters.

## Signing in

`p6m login` signs the developer in to the p6m platform interactively, with a device code. The tool keeps the resulting tokens under `~/.p6m/auth`, with a directory for each organization and each application, and refreshes them when they expire. Tokens carry the developer's p6m permissions as claims, which the tool can check.

`p6m login` always signs in afresh: it clears the saved tokens first. With `-r` (`--refresh`) it refreshes them instead. `--org` signs in to an organization too. Then it prints `Logged in!` and what `whoami` prints. Signing in needs a terminal; without one, the command reports an error.

`p6m whoami` shows who the developer is signed in as. With `--output k8s-auth` it prints a credential in the form `kubectl` expects, so `kubectl` can call it to sign in to a cluster.

`whoami` first refreshes the saved tokens, or signs in if it can't. By default it prints `Email:`, then `Organization:` if the token names one, then `Permissions:` (or `None`). `--output json` prints the token's claims; `access-token` and `id-token` print the raw token, and each one's errors name its own token. `k8s-auth` needs `--org` and prints a Kubernetes `ExecCredential` with the token and its expiry. `--org` names the organization whose token to use; an organization the token doesn't name is an error, and today an organization given by id is refused too. `--auth <client id>` also signs in to that application, except while `KUBERLR_RESOLVING_VERSION` is set.

## Clusters

`p6m sso` sets up access to the Kubernetes clusters available to the developer, by adding them to `~/.kube/config`. It has a subcommand for each way in:

- `auth0`: clusters reached through the platform's own sign-in. This is the main one.
- `aws`: replaces `~/.aws/config` with the developer's AWS SSO profiles, and adds the EKS clusters they can reach. It needs the AWS CLI.
- `azure`: adds the AKS clusters the developer can reach. It needs the Azure CLI.

The tool also reaches virtual clusters (vcluster) inside those clusters. Plain `p6m sso` runs `auth0` only. Every `sso` command creates `~/.kube` first, and none of them takes an organization.

`auth0` uses the saved sign-in, refreshing it or signing in as `whoami` does. For each platform application that allows Kubernetes sign-in, it adds a cluster, user and context named `<application>.p6m` to `~/.kube/config`; the user runs `p6m whoami --org <org> --output k8s-auth`, with `--auth <client id>` where the application needs it. An entry that already has the same name is replaced, and kubectl's current context switches to the last one added. A `~/.kube/config` that can't be read is replaced by one holding only these entries.

`aws` refuses to run while `AWS_PROFILE`, `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` or `AWS_SESSION_TOKEN` is set, and says which to unset. It writes `~/.aws/config` whole, with an SSO session named `p6m` and a profile for each account, using one role per account: `AdministratorAccess`, then `administrator`, `owner` or `developer`, whichever comes first. If it can't write `~/.aws/config`, it reports an error and adds no clusters. It needs the SSO token that `aws sso login --sso-session p6m` caches; when that's missing or expired, it reports an error naming the command. Then it adds each account's EKS clusters with the AWS CLI, and for administrator roles the virtual clusters inside them, replacing entries of the same name.

`azure` adds the AKS clusters of every account `az account list` shows. Without the Azure CLI, or with no accounts, it warns the developer to run `az login`.
