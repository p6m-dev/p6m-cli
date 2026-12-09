# Organization context

Writing package-manager credentials for the organization you're in.

A developer who moves between organizations often has to change local configuration to work with the new one; for example, `~/.m2/settings.xml`, so Maven pulls artifacts from that organization. `p6m context` does it in one step: inside `~/orgs/<org>` it sets up that organization, and `--org` names one from anywhere.

It writes the settings for Maven, npm, Poetry and Cargo, each rendered from a template kept in the repository. Each file is replaced whole; nothing already in it is kept. The templates support two artifact stores, Artifactory and Cloudsmith. `--provider` (or `-p`) chooses one, `artifactory` or `cloudsmith`; without it, the store is Artifactory.

For Artifactory it needs `ARTIFACTORY_USERNAME` (the developer's email address) and `ARTIFACTORY_IDENTITY_TOKEN` (an identity token generated in Artifactory). For Cloudsmith it needs `CLOUDSMITH_USERNAME` and `CLOUDSMITH_API_KEY`. Cargo's credentials always take Artifactory's form, even with Cloudsmith. When a variable it needs is missing, it names the variable in an error and writes nothing.

Like every `p6m` error, a `context` error exits with status 1.
