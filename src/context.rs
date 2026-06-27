#[cfg(target_os = "windows")]
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Error;
use base64::{engine, Engine};
use clap::ArgMatches;
use itertools::Itertools;
use log::{info, warn};
use minijinja::{context, render, Environment};
use tokio::fs;
use tokio::task::JoinSet;

use crate::credentials::{resolve, CredentialStore, RegistryCredentials};
use crate::models::artifact::StorageProvider;
use crate::repositories::{create_octocrab, OctocrabExtensions};

macro_rules! new_file_with_content {
    ($dir: expr, $file_name: literal, $content: expr) => {
        if !$dir.exists() {
            fs::create_dir_all($dir.clone()).await?;
        }

        let mut file = $dir.clone();
        file.push($file_name);

        fs::write(file, $content).await?;
    };
}

#[derive(serde::Serialize)]
struct OrgConfig {
    name: String,
    provider: StorageProvider,
    credentials: OrgCredentials,
}

#[derive(serde::Serialize)]
struct OrgCredentials {
    username: String,
    token: String,
}

impl From<RegistryCredentials> for OrgCredentials {
    fn from(creds: RegistryCredentials) -> Self {
        Self {
            username: creds.username,
            token: creds.token,
        }
    }
}

#[derive(serde::Deserialize)]
struct GithubVariable {
    value: String,
}

/// Artifactory instance backing the shared `@p6m` platform registry.
const PLATFORM_REGISTRY_URL: &str = "p6m.jfrog.io";

pub async fn execute(matches: &ArgMatches) -> Result<(), Error> {
    let reauth = matches.get_flag("reauth");

    let client = Arc::new(create_octocrab()?);

    let first_page = client.list_orgs().await?;
    let orgs = client
        .all_pages(first_page)
        .await?
        .into_iter()
        .filter(|org| org.login != "p6m-dev")
        .collect::<Vec<_>>();

    // Discover each org's storage provider.
    let mut tasks = JoinSet::new();
    for org in orgs {
        tasks.spawn(discover_storage_provider(client.clone(), org.login));
    }

    let discovered = tasks
        .join_all()
        .await
        .iter()
        .filter_map(|x| x.clone())
        .collect_vec();

    let mut store = CredentialStore::load()?;

    // Resolve credentials once per unique provider (and once for the platform registry),
    // prompting on a cache miss or when --reauth is given. Deduplicating first ensures
    // --reauth re-prompts each registry only once even when multiple orgs share it.
    let platform_provider = StorageProvider::Artifactory(PLATFORM_REGISTRY_URL.to_string());
    let platform_credentials: OrgCredentials =
        resolve(&mut store, &platform_provider, reauth)?.into();

    let mut resolved: Vec<(StorageProvider, RegistryCredentials)> = Vec::new();
    for (_, provider) in &discovered {
        if resolved.iter().any(|(p, _)| p == provider) {
            continue;
        }
        let creds = resolve(&mut store, provider, reauth)?;
        resolved.push((provider.clone(), creds));
    }

    let org_configs: Vec<OrgConfig> = discovered
        .into_iter()
        .map(|(name, provider)| {
            let credentials = resolved
                .iter()
                .find(|(p, _)| *p == provider)
                .map(|(_, c)| c.clone())
                .expect("provider resolved above")
                .into();
            OrgConfig {
                name,
                provider,
                credentials,
            }
        })
        .collect();

    set_context(&org_configs, &platform_credentials).await
}

async fn discover_storage_provider(
    client: Arc<octocrab::Octocrab>,
    org_name: String,
) -> Option<(String, StorageProvider)> {
    if let Some(h) =
        probe_github_variable(&client, org_name.as_str(), "P6M_ARTIFACTORY_HOSTNAME").await
    {
        let provider = StorageProvider::Artifactory(h);
        info!("storage provider found for org {org_name}; {provider}");
        Some((org_name.to_ascii_lowercase(), provider))
    } else if let Some(h) =
        probe_github_variable(&client, org_name.as_str(), "ARTIFACTORY_HOSTNAME").await
    {
        let provider = StorageProvider::Artifactory(h);
        info!("storage provider found for org {org_name}; {provider}");
        Some((org_name.to_ascii_lowercase(), provider))
    } else {
        warn!("No storage provider found for org {org_name}; skipping");
        None
    }
}

async fn probe_github_variable(
    client: &octocrab::Octocrab,
    org: &str,
    var_name: &str,
) -> Option<String> {
    let url = format!(
        "https://api.github.com/orgs/{}/actions/variables/{}",
        org, var_name
    );
    match client.get::<GithubVariable, _, ()>(&url, None::<&()>).await {
        Ok(var) => Some(var.value),
        // TODO: upgrade octocrab ≥0.36 to match on source.status_code == 404 and skip silently
        Err(e) => {
            log::debug!(
                "Failed to read variable {} for org {}: {}",
                var_name,
                org,
                e
            );
            None
        }
    }
}

async fn set_context(
    org_configs: &[OrgConfig],
    platform_credentials: &OrgCredentials,
) -> Result<(), Error> {
    let home_dir = dirs::home_dir().ok_or(Error::msg("Unable to obtain home directory path"))?;

    // TODO: The different files can be created in parallel.

    // Maven

    let mut m2_dir = home_dir.to_path_buf();
    m2_dir.push(".m2");

    new_file_with_content!(
        m2_dir,
        "settings.xml",
        render!(include_str!("../resources/settings.xml"), org_configs,)
    );

    // NPM
    //
    // npmrc needs base64-encoded basic-auth strings, so it renders through a dedicated
    // Environment with a custom `b64encode` filter rather than the `render!` macro.

    let mut npm_env = Environment::new();
    npm_env.add_filter("b64encode", |value: String| {
        engine::general_purpose::STANDARD.encode(value.as_bytes())
    });
    let npmrc = npm_env.render_str(
        include_str!("../resources/npmrc"),
        context! {
            org_configs,
            platform_registry_url => PLATFORM_REGISTRY_URL,
            platform_credentials,
        },
    )?;
    new_file_with_content!(home_dir, ".npmrc", npmrc);

    // Python

    #[cfg(target_os = "windows")]
    let poetry_config_dir = {
        let mut config = PathBuf::from(
            std::env::var("APPDATA")
                .expect("No APPDATA environment variable. Are you sure you are on Windows?"),
        );
        config.push("pypoetry");
        config
    };
    #[cfg(target_os = "macos")]
    let poetry_config_dir = {
        let mut config = home_dir.to_path_buf();
        config.push("Library");
        config.push("Application Support");
        config.push("pypoetry");
        config
    };
    #[cfg(all(target_family = "unix", not(target_os = "macos")))]
    let poetry_config_dir = {
        let mut config = home_dir.to_path_buf();
        config.push(".config");
        config.push("pypoetry");
        config
    };

    new_file_with_content!(
        poetry_config_dir,
        "auth.toml",
        render!(
            include_str!("../resources/poetry/auth.toml.j2"),
            org_configs,
        )
    );

    new_file_with_content!(
        poetry_config_dir,
        "config.toml",
        render!(
            include_str!("../resources/poetry/config.toml.j2"),
            org_configs,
        )
    );

    // Cargo

    let cargo_config_dir = {
        let mut config = home_dir.to_path_buf();
        config.push(".cargo");
        config
    };

    new_file_with_content!(
        cargo_config_dir,
        "credentials.toml",
        render!(
            include_str!("../resources/cargo/credentials.toml.j2"),
            org_configs,
        )
    );

    Ok(())
}
