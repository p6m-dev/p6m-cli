# Signing In and Clusters: `p6m login`, `p6m whoami` and `p6m sso`

`p6m login` signs you in to the p6m platform. `p6m whoami` shows who you're signed in as, and can hand `kubectl` a credential. `p6m sso` adds the Kubernetes clusters you can reach to `~/.kube/config`.

> **Draft** — every behavior on this page is specified but not yet settled. It describes what the tool does, including the fixes from the import's things-to-fix list.

## Usage

```
p6m login  [--org ORG] [-r|--refresh]
p6m whoami [-o|--output default|json|k8s-auth|access-token|id-token] [--org ORG] [--auth CLIENT_ID]
p6m sso    [auth0|aws|azure]
```

<small>Spec: SignInCommands</small>

## Where Your Tokens Live

Once you've signed in, `p6m` keeps your tokens under `~/.p6m/auth`: the files `ACCESS_TOKEN`, `ID_TOKEN`, `REFRESH_TOKEN` and `CLIENT_ID`, each holding one raw value. Below that is a folder for each organization and each application you've signed in to. `p6m` refreshes the tokens when they expire.

<!-- example: TokenFiles / tokens on disk -->
For example, after you sign in, `~/.p6m/auth` holds `ACCESS_TOKEN`, `ID_TOKEN`, `REFRESH_TOKEN` and `CLIENT_ID`, plus a folder for each organization and application.

<small>Spec: TokenFiles</small>

## Signing In With `p6m login`

`p6m login` signs you in interactively, with a device code. It clears your saved tokens first, unless you pass `--refresh`. Once you're in, it prints `Logged in!` and then what `p6m whoami` prints.

<!-- example: Login / login -->
For example, in a terminal, `p6m login` clears the saved tokens, runs a device code sign-in, and prints `Logged in!` followed by the `whoami` output.

<small>Spec: Login</small>

### Signing In Needs a Terminal

Any sign-in needs an interactive terminal. Without one, the command reports an error instead.

<!-- example: Login / no terminal -->
For example, without a terminal, `p6m login` clears the saved tokens and prints ``ERROR: Please re-run `p6m login`: Please run `<p6m> login` in an interactive session.`` The exit status is 1.

<!-- example: SignInNeedsTerminal / signing in needs a terminal -->
Likewise, with no saved tokens, or tokens that can't be refreshed, `p6m whoami` without a terminal prints ``ERROR: Please run `<p6m> whoami` in an interactive session.`` and exits with status 1.

<small>Spec: Login, SignInNeedsTerminal, error_exit_status</small>

## Who You Are: `p6m whoami`

`p6m whoami` shows who you're signed in as. It refreshes your tokens, or signs you in if it has to, first. `--output` chooses what it prints: `default`, `json`, `k8s-auth`, `access-token` or `id-token`. The default and `k8s-auth` forms are shown below; what the others print isn't specified, and the tool decides it.

<!-- example: Whoami / who am I -->
For example, with saved tokens for `pin@example.com` in organization `acme`, with permissions `read:things` and `write:things`, `p6m whoami` prints:

```
Email: pin@example.com
Organization: acme
Permissions: read:things, write:things
```

With no organization in the token, it prints only the `Email` line. With no permissions, it prints `Permissions: None`.

If no access token is saved, `--output access-token` is an error that names the access token; `--output id-token`'s errors name the ID token.

<!-- example: Whoami / no access token saved -->
For example, with saved tokens that lack an access token, `p6m whoami --output access-token` prints `ERROR: missing access token` on standard error.

<small>Spec: Whoami, WhoamiText</small>

### A Credential for `kubectl`

With `--output k8s-auth`, `p6m whoami` prints a credential in the form `kubectl` expects, so `kubectl` can call it to sign in to a cluster. It needs `--org`.

<!-- example: Whoami / a Kubernetes credential -->
For example, `p6m whoami --org acme --output k8s-auth` prints one line of JSON: an `ExecCredential` (`client.authentication.k8s.io/v1beta1`, with `interactive` false) holding the token and its expiration time.

<!-- example: Whoami / k8s-auth without --org -->
`p6m whoami --output k8s-auth` without `--org` prints `ERROR: --org is a required for --output k8s-auth`.

`--auth CLIENT_ID` with `--output k8s-auth` also signs you in to that application. When `KUBERLR_RESOLVING_VERSION` is set, that application sign-in is skipped.

<!-- example: WhoamiApplication / kuberlr -->
For example, with `KUBERLR_RESOLVING_VERSION` set, when `kubectl` runs `p6m whoami --org acme --output k8s-auth --auth app123`, the sign-in for `app123` is skipped and the credential is printed.

<small>Spec: Whoami, WhoamiApplication</small>

### An Organization the Token Doesn't Name

<!-- example: Whoami / an organization the token doesn't name -->
If your token doesn't name the organization you ask for, `p6m whoami` reports an error. For example, `p6m whoami --org globex` prints `ERROR: Unknown organizatization: missing desired organization in access token claims`. The misspelling is in the tool's message today and is kept during the import.

Today an organization given by its id, rather than its name, is refused the same way.

<small>Spec: Whoami</small>

## Adding Clusters With `p6m sso`

`p6m sso` sets up access to the Kubernetes clusters available to you, by adding them to `~/.kube/config`. It has a subcommand for each way in:

| Subcommand | Adds |
| --- | --- |
| `auth0` | clusters reached through the platform's own sign-in |
| `aws` | your AWS SSO profiles, and the EKS clusters they reach. Needs the AWS CLI. |
| `azure` | the AKS clusters you can reach. Needs the Azure CLI. |

`p6m sso` doesn't look at which organization folder you're in.

<small>Spec: SignInCommands, SsoAuth0, SsoAws, SsoAzure</small>

### `auth0`, and `p6m sso` on Its Own

`p6m sso auth0` adds a cluster, user and context to `~/.kube/config` for each application the platform lists with Kubernetes sign-in. Each user runs `p6m whoami ... --output k8s-auth` to sign in. An entry that already has the same name is replaced, and kubectl's current context switches to the last one added. If `~/.kube/config` can't be read, it's replaced by one holding only these entries.

`p6m sso` with no subcommand does what `p6m sso auth0` does. The README says it runs `aws` and `azure`; it doesn't. The one difference is the error when it fails: `p6m sso auth0` prints `ERROR: Unable to SSO using Auth0: <cause>`, while `p6m sso` on its own prints just `ERROR: <cause>`.

<!-- example: SsoAuth0 / sso alone -->
For example, `p6m sso` does what `p6m sso auth0` does, and nothing for AWS or Azure. If it fails, stderr holds `ERROR: <cause>`, where `p6m sso auth0` would print `ERROR: Unable to SSO using Auth0: <cause>`.

<!-- example: SsoAuth0 / auth0 clusters -->
With saved tokens, if the platform lists application `acme-dev-auth0` for organization `acme` with Kubernetes sign-in, `p6m sso auth0` adds a cluster, user and context named `acme-dev.p6m` to `~/.kube/config`. Its user runs `p6m whoami --org acme --output k8s-auth`. If an entry named `acme-dev.p6m` already exists, it's replaced, and kubectl's current context becomes `acme-dev.p6m`.

<small>Spec: SsoAuth0</small>

### `aws`

`p6m sso aws` refuses to run if any of `AWS_PROFILE`, `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` or `AWS_SESSION_TOKEN` is set.

<!-- example: SsoAwsRefuses / AWS variables set -->
For example, with `AWS_PROFILE` set, `p6m sso aws` prints `ERROR: AWS_PROFILE must be unset for this to work correctly.` and the command to unset it, and writes nothing.

Otherwise it replaces `~/.aws/config` whole, with an SSO session named `p6m` and one profile per account. For each account it picks one role, the first of these you have: `AdministratorAccess`, `administrator`, `owner`, `developer`. Then it adds each account's EKS clusters to `~/.kube/config`, and for administrator roles their virtual clusters (vcluster) too. Here too, an entry of the same name is replaced.

<!-- example: SsoAws / AWS -->
For example, with none of the AWS variables set, `p6m sso aws` replaces `~/.aws/config` with SSO session `p6m` and one profile per account.

<!-- example: SsoAws / no SSO token -->
It needs a cached, unexpired token for SSO session `p6m`. Without one, it still writes `~/.aws/config`, then prints an `ERROR` naming `aws sso login --sso-session p6m`.

<!-- example: SsoAws / clusters -->
With a valid cached token, each account's EKS clusters are added to `~/.kube/config`, and for administrator roles their virtual clusters too, replacing entries of the same name.

<small>Spec: SsoAwsRefuses, SsoAws, aws_role_order, aws_sso_session, error_exit_status</small>

#### When `~/.aws/config` Can't Be Written

If `p6m sso aws` can't write `~/.aws/config`, it reports an error and adds no clusters.

<!-- example: SsoAwsConfigUnwritable / ~/.aws/config can't be written -->
For example, with none of the AWS variables set, if a folder sits where `~/.aws/config` should be, or you lack permission to write it, `p6m sso aws` prints an `ERROR` line on standard error, exits with status 1, and adds nothing to `~/.kube/config`.

<small>Spec: SsoAwsConfigUnwritable, error_exit_status</small>

### `azure`

`p6m sso azure` adds the AKS clusters of every account `az account list` shows to `~/.kube/config`, replacing entries of the same name.

<!-- example: SsoAzure / Azure -->
For example, `p6m sso azure` adds the AKS clusters of every account `az account list` shows.

<!-- example: SsoAzure / no az, or no accounts -->
If `az` isn't on your `PATH`, or lists no accounts, it prints a `WARN` line telling you to run `az login`, and exits with status 0.

<small>Spec: SsoAzure</small>
