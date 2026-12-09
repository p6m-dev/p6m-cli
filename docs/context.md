# Switching Organization with `p6m context`

`p6m context` sets up your machine to work with one organization. Moving between organizations is one command, not hand-editing settings files.

> **Draft** — every behavior on this page is specified but not yet settled.

## Usage

```
p6m context [--org ORG] [--provider|-p artifactory|cloudsmith]
```

- With `--org ORG`, it sets up organization `ORG`, wherever you run it.
- Without `--org`, it sets up the organization whose folder you're in. Every repository lives at `~/orgs/<org>/<repo>`, so anywhere inside `~/orgs/<org>` means organization `<org>`.

If you give `--org` inside an organization's folder, `--org` wins.

- With `--provider` (or `-p`), it sets up the named artifact store, `artifactory` or `cloudsmith`.
- Without `--provider`, it sets up Artifactory.

<!-- example: ContextOrganization / the organization comes from the directory -->
<!-- example: ContextOrganization / --org wins -->
For example, in `~/orgs/acme` or anywhere below it, `p6m context` sets up `acme`. In `~/orgs/acme/web`, `p6m context --org globex` sets up `globex`.

<!-- example: ContextOrganization / Artifactory unless the developer names a store -->
In `~/orgs/acme`, `p6m context` and `p6m context --provider artifactory` both set up Artifactory. `p6m context --provider cloudsmith`, or `p6m context -p cloudsmith`, sets up Cloudsmith.

<small>Spec: ContextCommand, ContextOrganization, default_store</small>

## What It Writes

It writes the settings files for four package managers: Maven, npm, Poetry and Cargo. Each is rendered from a template kept in the p6m-cli repository, for the chosen organization and artifact store. The one exception is Cargo: its credentials file always takes Artifactory's form, even when you choose Cloudsmith (see [Cloudsmith Credentials](#cloudsmith-credentials)).

- Maven's settings go to `~/.m2/settings.xml`. Where the others go, and how that differs by operating system, isn't specified.
- Each file is replaced whole. Nothing an existing settings file held before is kept.

<!-- example: SwitchContext / an existing file is replaced whole -->
For example, if `~/.m2/settings.xml` holds settings for another repository, running `p6m context` in `~/orgs/acme` leaves it holding only the rendered settings for `acme`.

<small>Spec: SwitchContext, CloudsmithContext, SettingsLocation, SettingsTemplate</small>

## Artifactory Credentials

For Artifactory, set two environment variables first:

| Variable | Value |
| --- | --- |
| `ARTIFACTORY_USERNAME` | your email address |
| `ARTIFACTORY_IDENTITY_TOKEN` | an identity token you generate in Artifactory |

<!-- example: SwitchContext / switching to the organization you're in -->
For example, with `ARTIFACTORY_USERNAME=dev@example.com` and `ARTIFACTORY_IDENTITY_TOKEN=t0k` set, running `p6m context` in `~/orgs/acme/web` writes the Maven, npm, Poetry and Cargo settings for organization `acme` and Artifactory, with `dev@example.com` and `t0k` as the credentials.

<!-- example: SwitchContext / naming an organization from anywhere -->
With the same variables set, `p6m context --org acme` run in `/tmp` writes the same four files.

<!-- example: ContextMissingCredentials / a missing credential -->
If either variable is missing, `p6m context` reports an error naming the missing variable and writes no settings file. For example, without `ARTIFACTORY_IDENTITY_TOKEN`, `p6m context` in `~/orgs/acme` reports an error naming `ARTIFACTORY_IDENTITY_TOKEN` and writes nothing.

It exits with status 1, as on every `p6m context` error.

<small>Spec: SwitchContext, ContextMissingCredentials, error_exit_status</small>

## Cloudsmith Credentials

The templates support two artifact stores, Artifactory and Cloudsmith. Artifactory is the default; choose Cloudsmith with `--provider cloudsmith` (or `-p cloudsmith`). For Cloudsmith, set two environment variables first:

| Variable |
| --- |
| `CLOUDSMITH_USERNAME` |
| `CLOUDSMITH_API_KEY` |

With Cloudsmith, the Maven, npm and Poetry settings are written for Cloudsmith. Cargo's credentials file is still written in Artifactory's form. Each file is replaced whole.

<!-- example: CloudsmithContext / Cloudsmith -->
For example, with `CLOUDSMITH_USERNAME` and `CLOUDSMITH_API_KEY` set, `p6m context --provider cloudsmith` in `~/orgs/acme` writes the Maven, npm and Poetry settings for `acme` and Cloudsmith, and Cargo's credentials file in Artifactory's form.

<!-- example: ContextMissingCloudsmithCredentials / a missing Cloudsmith credential -->
If either variable is missing, it reports an error naming the missing variable, exits with status 1, and writes no settings file. For example, without `CLOUDSMITH_API_KEY`, `p6m context --provider cloudsmith` in `~/orgs/acme` reports an error naming `CLOUDSMITH_API_KEY` and writes nothing.

<small>Spec: CloudsmithContext, ContextMissingCloudsmithCredentials, default_store, error_exit_status</small>

## Outside an Organization's Folder

`p6m context` always needs one organization. Run outside an organization's folder without `--org`, it reports an error and writes nothing.

<!-- example: ContextOutsideOrgs / outside an organization's folder -->
For example, `p6m context` in `/tmp`, or in `~/orgs` itself, reports an error, exits with status 1, and writes no settings file.

<small>Spec: ContextOutsideOrgs, error_exit_status</small>
