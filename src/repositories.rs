use anyhow::{Context, Error};
use clap::ArgMatches;
use inquire::{Confirm, MultiSelect};
use log::{error, info, warn};
use octocrab::models::orgs::Organization;
use octocrab::{Octocrab, Page};
use std::process::Stdio;
use tokio::fs;
use tokio::process::Command;

use crate::models::git::{org_directory, GithubLevel, OrgRepository, Repository};

pub async fn execute(matches: &ArgMatches) -> Result<(), Error> {
    match matches.subcommand() {
        Some(("pull", subargs)) => pull(subargs).await,
        Some(("push", subargs)) => push(subargs).await,
        Some(("prune", subargs)) => prune(subargs).await,
        Some(("delete", subargs)) => delete(subargs).await,
        Some((command, _)) => Err(Error::msg(format!(
            "Unimplemented repos command: '{}'",
            command
        ))),
        None => Err(Error::msg("No repo command given")),
    }?;

    Ok(())
}

async fn pull(matches: &ArgMatches) -> Result<(), Error> {
    let client = create_octocrab()?;

    if let Some(org_name) = matches.get_one::<String>("organization-name") {
        pull_organization(&client, matches, org_name).await?
    } else if let Ok(org_path) = GithubLevel::current() {
        match org_path {
            GithubLevel::Enterprise => pull_organizations(&client, matches).await?,
            GithubLevel::Organization(organization) => {
                pull_organization(&client, matches, organization.name()).await?
            }
            GithubLevel::Repository(repository) => {
                pull_organization(&client, matches, repository.organization().name()).await?
            }
        }
    } else {
        pull_organizations(&client, matches).await?
    }

    Ok(())
}

async fn pull_organizations(client: &Octocrab, matches: &ArgMatches) -> Result<(), Error> {
    let org_first_page = client.list_orgs().await?;

    let orgs: Vec<Organization> = client
        .all_pages(org_first_page)
        .await?
        .into_iter()
        .filter(|org| org.login != "p6m-dev") // Skip p6m-dev
        .collect();

    for org in orgs {
        pull_organization(client, matches, &org.login).await?;
    }

    Ok(())
}

async fn pull_organization(
    client: &Octocrab,
    matches: &ArgMatches,
    org_name: &str,
) -> Result<(), Error> {
    let dry_run = matches.get_flag("dry-run");
    let all = matches.get_flag("all");
    let prune_flag = matches.get_flag("prune");

    let org_directory = org_directory(org_name);
    fs::create_dir_all(&org_directory).await?;

    let repos_first_page = client
        .orgs(org_name)
        .list_repos()
        .repo_type(octocrab::params::repos::Type::All)
        .per_page(25)
        .send()
        .await?;

    let repos = client.all_pages(repos_first_page).await?;
    let mut failures = 0;

    for repo in &repos {
        let repository = Repository::new(org_name, &repo.name);

        if !repository.local_path().exists() {
            info!("Cloning {}", repository);
            if !dry_run {
                let result = Command::new("git")
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .arg("-C")
                    .arg(repository.local_path().parent().unwrap())
                    .arg("clone")
                    .arg(repo.ssh_url.as_ref().unwrap())
                    .arg(repository.local_path())
                    .status()
                    .await;

                match result {
                    Ok(code) => match code.code() {
                        Some(code) if code != 0 => {
                            let cmd = format!(
                                "git -C {:?} clone {:?} {:?}",
                                repository.local_path().parent().unwrap(),
                                &repo.ssh_url.as_ref().unwrap(),
                                repository.local_path()
                            );
                            error!("Error cloning {:?}: Code {}. Try running command directly for more detailed error message. {}", repository.local_path(), code, cmd);
                            failures += 1;
                        }
                        _ => {}
                    },
                    Err(err) => {
                        error!("Error cloning {:?}: {}", repository.local_path(), err);
                        failures += 1;
                    }
                }
            }
        } else if all {
            info!("Pulling {}", repository);
            if !dry_run {
                let result = Command::new("git")
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .arg("-C")
                    .arg(repository.local_path())
                    .arg("pull")
                    .status()
                    .await;
                match result {
                    Ok(code) => match code.code() {
                        Some(code) if code != 0 => {
                            error!("Error pulling {:?}: Code {}", repository.local_path(), code);
                            failures += 1;
                        }
                        _ => {}
                    },
                    Err(err) => {
                        error!("Error pulling {:?}: {}", repository.local_path(), err);
                        failures += 1;
                    }
                }
            }
        }
    }

    if prune_flag {
        prune_organization(client, org_name, dry_run).await?;
    }

    if failures > 0 {
        return Err(Error::msg(format!(
            "{} of {} repositories in {} failed to clone or pull",
            failures,
            repos.len(),
            org_name
        )));
    }

    Ok(())
}

async fn push(matches: &ArgMatches) -> Result<(), Error> {
    let dry_run = matches.get_flag("dry-run");
    let all = matches.get_flag("all");
    let org_path = GithubLevel::current()?;

    if let Some(repository) = org_path.repository() {
        let confirmed = Confirm::new(&format!(
            "Are you sure you want to push {}?",
            org_path.github_url()
        ))
        .with_default(true)
        .prompt()?;

        if confirmed {
            push_repository(&repository, dry_run).await?;
        }
    } else if let Some(organization) = org_path.organization() {
        let repos = organization
            .repositories()?
            .filter(|repo| all || !repo.has_path(".git"))
            .collect::<Vec<Repository>>();

        if repos.is_empty() {
            info!("No repositories to push");
            return Ok(());
        }
        let selected_repositories = MultiSelect::new("Repos to push:", repos)
            .with_page_size(25)
            .prompt()?;
        let confirmed = Confirm::new("Are you sure you want to push these directories?")
            .with_default(false)
            .prompt()?;

        if confirmed {
            for repository in selected_repositories {
                push_repository(&repository, dry_run).await?;
            }
        }
    } else {
        return Err(Error::msg("You must be within an organization or repository within ~/orgs/ for this command to work."));
    }

    Ok(())
}

async fn push_repository(repository: &Repository, dry_run: bool) -> Result<(), Error> {
    info!("Creating {}", repository.org_path().github_url());

    let octocrab = create_octocrab()?;
    let org_path = repository.org_path();

    if !dry_run {
        let create_repository = OrgRepository::from(repository.clone());
        match octocrab.create_org_repo(&create_repository).await {
            Ok(_) => {}
            Err(_) => warn!(
                "Error creating {}.  It may already exist.",
                org_path.github_url()
            ),
        }
    }

    if !repository.has_path(".git") {
        info!("Initializing {}", repository);
        if !dry_run {
            Command::new("git")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .arg("-C")
                .arg(&repository.local_path())
                .arg("init")
                .status()
                .await?;
            Command::new("git")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .arg("-C")
                .arg(&repository.local_path())
                .arg("add")
                .arg(".")
                .status()
                .await?;
            Command::new("git")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .arg("-C")
                .arg(&repository.local_path())
                .arg("commit")
                .arg("-m")
                .arg("initial commit")
                .status()
                .await?;
            Command::new("git")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .arg("-C")
                .arg(&repository.local_path())
                .arg("remote")
                .arg("add")
                .arg("origin")
                .arg(format!(
                    "git@github.com:{organization}/{repository}.git",
                    organization = repository.organization().name(),
                    repository = repository.name()
                ))
                .status()
                .await?;
        }
    }
    info!("Pushing {}", repository);
    if !dry_run {
        Command::new("git")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .arg("-C")
            .arg(&repository.local_path())
            .arg("push")
            .arg("-u")
            .arg("origin")
            .arg("HEAD")
            .status()
            .await?;
    }

    Ok(())
}

async fn prune(matches: &ArgMatches) -> Result<(), Error> {
    let client = create_octocrab()?;

    let org_name = if let Some(name) = matches.get_one::<String>("organization-name") {
        name.clone()
    } else {
        match GithubLevel::current() {
            Ok(GithubLevel::Organization(org)) => org.name().to_string(),
            Ok(GithubLevel::Repository(repo)) => repo.organization().name().to_string(),
            Ok(GithubLevel::Enterprise) | Err(_) => {
                return Err(Error::msg(
                    "Could not determine organization. Pass --org <name> or run from within ~/orgs/<org>/.",
                ));
            }
        }
    };

    prune_organization(&client, &org_name, matches.get_flag("dry-run")).await
}

async fn prune_organization(client: &Octocrab, org_name: &str, dry_run: bool) -> Result<(), Error> {
    let organization = crate::models::git::Organization::new(org_name);

    if !organization.local_path().exists() {
        info!("No local checkout for {}; nothing to prune.", org_name);
        return Ok(());
    }

    let repos_first_page = client
        .orgs(org_name)
        .list_repos()
        .repo_type(octocrab::params::repos::Type::All)
        .per_page(25)
        .send()
        .await?;

    let remote: std::collections::HashSet<String> = client
        .all_pages(repos_first_page)
        .await?
        .into_iter()
        .map(|r| r.name.to_lowercase())
        .collect();

    let stale = stale_repositories(&organization, &remote)?;
    remove_stale(org_name, stale, dry_run).await
}

/// The local checkouts under an organization's folder that GitHub no longer lists.
fn stale_repositories(
    organization: &crate::models::git::Organization,
    remote: &std::collections::HashSet<String>,
) -> Result<Vec<Repository>, Error> {
    Ok(organization
        .repositories()?
        .filter(|r| r.has_path(".git"))
        .filter(|r| !remote.contains(&r.name().to_lowercase()))
        .collect())
}

/// Removes stale checkouts after asking. A dry run only lists them and asks nothing.
async fn remove_stale(org_name: &str, stale: Vec<Repository>, dry_run: bool) -> Result<(), Error> {
    if stale.is_empty() {
        info!("No stale local repos in {}.", org_name);
        return Ok(());
    }

    if dry_run {
        for repo in &stale {
            warn!("Would remove {}", repo.local_path().display());
        }
        return Ok(());
    }

    info!(
        "The following local repos are not present in {} on GitHub:",
        org_name
    );

    let all_indices: Vec<usize> = (0..stale.len()).collect();
    let selected = match MultiSelect::new(
        &format!(
            "Select repos to delete in {} (Space toggles, Ctrl+A toggles all, Enter to confirm):",
            org_name
        ),
        stale,
    )
    .with_default(&all_indices)
    .with_page_size(25)
    .prompt()
    {
        Ok(s) => s,
        Err(_) => {
            info!("Aborted; nothing deleted in {}.", org_name);
            return Ok(());
        }
    };

    if selected.is_empty() {
        info!("No repos selected; nothing deleted in {}.", org_name);
        return Ok(());
    }

    let confirmed = Confirm::new(&format!(
        "Delete {} selected local repo(s) under ~/orgs/{}/?",
        selected.len(),
        org_name
    ))
    .with_default(false)
    .prompt()?;

    if !confirmed {
        info!("Aborted; nothing deleted in {}.", org_name);
        return Ok(());
    }

    let mut failures = 0;
    for repo in selected {
        warn!("Removing {}", repo.local_path().display());
        if let Err(err) = fs::remove_dir_all(repo.local_path()).await {
            error!("Failed to remove {}: {}", repo.local_path().display(), err);
            failures += 1;
        }
    }

    if failures > 0 {
        return Err(Error::msg(format!(
            "{} stale repositories in {} could not be removed",
            failures, org_name
        )));
    }

    Ok(())
}

async fn delete(matches: &ArgMatches) -> Result<(), Error> {
    let dry_run = matches.get_flag("dry-run");
    let octocrab = create_octocrab()?;

    if dry_run {
        warn!("Dry run mode... nothing will actually be deleted");
    }

    if let Ok(org_path) = &GithubLevel::current() {
        if !(allow_deletes(org_path)) {
            return Err(Error::msg(
                "Repositories can only be deleted from 'example' organizations",
            ));
        }
        match org_path {
            GithubLevel::Repository(repository) => {
                let confirmed = Confirm::new(&format!("Are you sure you want to delete {}?", org_path.github_url()))
                    .with_default(false)
                    .prompt()?;

                if confirmed {
                    warn!("Deleting {}", org_path.github_url());
                    if !dry_run {
                        octocrab.repos(repository.organization().name(), repository.name())
                            .delete()
                            .await?;
                    }
                }
            }
            GithubLevel::Organization(organization) => {
                let repos = organization.repositories()?
                    .collect::<Vec<Repository>>();

                let selected_repositories = MultiSelect::new("Remote repos to delete:", repos)
                    .with_page_size(20)
                    .prompt()?;
                let confirmed = Confirm::new("Are you sure you want to delete these remote repositories?")
                    .with_default(false)
                    .prompt()?;

                if confirmed {
                    let mut failures = 0;
                    for repository in selected_repositories {
                        warn!("Deleting {}", repository.org_path().github_url());
                        if !dry_run {
                            if let Err(err) = octocrab.repos(repository.organization().name().to_string(), repository.name().to_string())
                                .delete()
                                .await {
                                error!("Failed to delete {}: {}", repository.org_path().github_url(), err);
                                failures += 1;
                            }
                        }
                    }
                    if failures > 0 {
                        return Err(Error::msg(format!("{} repositories could not be deleted", failures)));
                    }
                }
            }
            _ => return Err(Error::msg("You must be within an organization or repository within ~/orgs/ for this command to work."))
        }
    }

    Ok(())
}

fn allow_deletes(org_path: &GithubLevel) -> bool {
    match org_path {
        GithubLevel::Organization(organization) => organization.name().contains("example"),
        GithubLevel::Repository(repository) => repository.organization().name().contains("example"),
        _ => false,
    }
}

pub(crate) fn create_octocrab() -> Result<Octocrab, Error> {
    let token = std::env::var("GITHUB_TOKEN").with_context(|| {
        format!(
            "GITHUB_TOKEN env variable must be set with a classic personal token. See {}",
            crate::workstation::check::DOCS_PREFIX
        )
    })?;

    let client = Octocrab::builder().personal_token(token).build()?;
    Ok(client)
}

#[async_trait::async_trait]
trait OctocrabExtensions {
    async fn list_orgs(&self) -> octocrab::Result<Page<Organization>>;
    // async fn create_repo(&self, org: String, repo: String) -> octocrab::Result<()>;
    async fn create_org_repo(&self, repository: &OrgRepository) -> octocrab::Result<()>;
}

#[async_trait::async_trait]
impl OctocrabExtensions for Octocrab {
    async fn list_orgs(&self) -> octocrab::Result<Page<Organization>> {
        self.get("/user/orgs", None::<&()>).await
    }

    // async fn create_repo(&self, org: String, repo: String) -> octocrab::Result<()> {
    //     let repository = Repository::new(org.clone(), repo);

    //     let _response: octocrab::models::Repository = self
    //         .post(format!("/orgs/{}/repos", org), Some(&repository))
    //         .await?;

    //     Ok(())
    // }

    async fn create_org_repo(&self, repository: &OrgRepository) -> octocrab::Result<()> {
        let _response: octocrab::models::Repository = self
            .post(
                format!("/orgs/{}/repos", &repository.org),
                Some(&repository),
            )
            .await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A dry run never deletes: it lists the stale checkouts and asks nothing (Q13).
    #[tokio::test]
    async fn dry_run_prune_removes_nothing() {
        let home = std::env::temp_dir().join(format!("p6m-prune-dry-run-{}", std::process::id()));
        std::env::set_var("HOME", &home);
        let repo = Repository::new("acme", "gone");
        std::fs::create_dir_all(repo.local_path().join(".git")).unwrap();

        remove_stale("acme", vec![repo.clone()], true)
            .await
            .unwrap();

        assert!(repo.local_path().join(".git").exists());
        std::fs::remove_dir_all(&home).ok();
    }
}
