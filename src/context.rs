#[cfg(target_os = "windows")]
use std::path::PathBuf;

use anyhow::Error;
use base64::{engine, Engine};
use clap::ArgMatches;
use log::{info, warn};
use minijinja::render;
use serde::Serialize;
use tokio::fs;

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

struct OrgConfig {
    name: String,
    provider: StorageProvider,
}

impl OrgConfig {
    fn hostname(&self) -> &str {
        match &self.provider {
            StorageProvider::Artifactory(h) => h,
            StorageProvider::Cloudsmith(_) => "",
        }
    }

    fn cloudsmith_org(&self) -> &str {
        match &self.provider {
            StorageProvider::Artifactory(_) => "",
            StorageProvider::Cloudsmith(org) => org,
        }
    }

    fn kind(&self) -> &str {
        match &self.provider {
            StorageProvider::Artifactory(_) => "artifactory",
            StorageProvider::Cloudsmith(_) => "cloudsmith",
        }
    }
}

impl Serialize for OrgConfig {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut s = serializer.serialize_struct("OrgConfig", 4)?;
        s.serialize_field("name", &self.name)?;
        s.serialize_field("hostname", self.hostname())?;
        s.serialize_field("cloudsmith_org", self.cloudsmith_org())?;
        s.serialize_field("kind", self.kind())?;
        s.end()
    }
}

#[derive(serde::Deserialize)]
struct GithubVariable {
    value: String,
}

pub async fn execute(_matches: &ArgMatches) -> Result<(), Error> {
    let client = create_octocrab()?;

    let first_page = client.list_orgs().await?;
    let orgs = client
        .all_pages(first_page)
        .await?
        .into_iter()
        .filter(|org| org.login != "p6m-dev")
        .collect::<Vec<_>>();

    let mut org_configs: Vec<OrgConfig> = Vec::new();

    for org in orgs {
        let org_name = &org.login;

        let provider = if let Some(h) =
            probe_github_variable(&client, org_name, "P6M_ARTIFACTORY_HOSTNAME").await
        {
            Some(StorageProvider::Artifactory(h))
        } else if let Some(h) =
            probe_github_variable(&client, org_name, "ARTIFACTORY_HOSTNAME").await
        {
            Some(StorageProvider::Artifactory(h))
        } else {
            None
        };

        if let Some(provider) = provider {
            org_configs.push(OrgConfig {
                name: org_name.to_ascii_lowercase(),
                provider: provider.clone(),
            });
            info!("storage provider found for org {org_name}; {provider}");
        } else {
            warn!("No storage provider found for org {org_name}; skipping");
        }
    }

    set_context(&org_configs).await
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

async fn set_context(org_configs: &[OrgConfig]) -> Result<(), Error> {
    let has_artifactory = org_configs
        .iter()
        .any(|o| matches!(o.provider, StorageProvider::Artifactory(_)));
    let has_cloudsmith = org_configs
        .iter()
        .any(|o| matches!(o.provider, StorageProvider::Cloudsmith(_)));

    let artifactory_username = if has_artifactory {
        std::env::var("ARTIFACTORY_USERNAME")
            .map_err(|_| Error::msg("ARTIFACTORY_USERNAME environment variable must be set."))?
    } else {
        String::new()
    };
    let artifactory_identity_token = if has_artifactory {
        std::env::var("ARTIFACTORY_IDENTITY_TOKEN").map_err(|_| {
            Error::msg("ARTIFACTORY_IDENTITY_TOKEN environment variable must be set.")
        })?
    } else {
        String::new()
    };
    let cloudsmith_username = if has_cloudsmith {
        std::env::var("CLOUDSMITH_USERNAME")
            .map_err(|_| Error::msg("CLOUDSMITH_USERNAME environment variable must be set."))?
    } else {
        String::new()
    };
    let cloudsmith_api_key = if has_cloudsmith {
        std::env::var("CLOUDSMITH_API_KEY")
            .map_err(|_| Error::msg("CLOUDSMITH_API_KEY environment variable must be set."))?
    } else {
        String::new()
    };

    let b64engine = engine::general_purpose::STANDARD;
    let artifactory_auth_config = if has_artifactory {
        let encoded = b64engine
            .encode(format!("{}:{}", artifactory_username, artifactory_identity_token).as_bytes());
        format!("_auth={}", encoded)
    } else {
        String::new()
    };
    let cloudsmith_auth_config = if has_cloudsmith {
        format!("_authToken={}", cloudsmith_api_key)
    } else {
        String::new()
    };

    let home_dir = dirs::home_dir().ok_or(Error::msg("Unable to obtain home directory path"))?;

    let platform_registry_url = "p6m.jfrog.io";

    // Maven

    let mut m2_dir = home_dir.to_path_buf();
    m2_dir.push(".m2");

    new_file_with_content!(
        m2_dir,
        "settings.xml",
        render!(
            include_str!("../resources/settings.xml"),
            org_configs,
            artifactory_username,
            artifactory_identity_token,
            cloudsmith_username,
            cloudsmith_api_key,
        )
    );

    // NPM

    new_file_with_content!(
        home_dir,
        ".npmrc",
        render!(
            include_str!("../resources/npmrc"),
            org_configs,
            platform_registry_url,
            artifactory_auth_config,
            cloudsmith_auth_config,
        )
    );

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
            artifactory_username,
            artifactory_identity_token,
            cloudsmith_username,
            cloudsmith_api_key,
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
            artifactory_identity_token,
            cloudsmith_api_key,
        )
    );

    Ok(())
}
