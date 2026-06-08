use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::{Context, Error};
use inquire::{Password, PasswordDisplayMode, Text};

use crate::models::artifact::StorageProvider;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct RegistryCredentials {
    pub username: String,
    pub token: String,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct CredentialStore {
    #[serde(flatten)]
    entries: HashMap<String, RegistryCredentials>,
}

fn store_path() -> Result<PathBuf, Error> {
    let mut path = dirs::home_dir().ok_or(Error::msg("Unable to obtain home directory path"))?;
    path.push(".p6m");
    path.push("registry-credentials.toml");
    Ok(path)
}

/// Cache key uniquely identifying a registry: `{provider_type}:{registry_identifier}`.
fn provider_key(provider: &StorageProvider) -> String {
    match provider {
        StorageProvider::Artifactory(hostname) => format!("artifactory:{hostname}"),
        StorageProvider::Cloudsmith(org) => format!("cloudsmith:{org}"),
    }
}

impl CredentialStore {
    /// Reads `~/.p6m/registry-credentials.toml`; returns an empty store if the file is absent.
    pub fn load() -> Result<Self, Error> {
        let path = store_path()?;
        if !path.exists() {
            return Ok(Self::default());
        }
        let contents = std::fs::read_to_string(&path)
            .with_context(|| format!("Failed to read {}", path.display()))?;
        toml::from_str(&contents).with_context(|| format!("Failed to parse {}", path.display()))
    }

    /// Writes the store to disk with `0o600` permissions.
    pub fn save(&self) -> Result<(), Error> {
        let path = store_path()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create {}", parent.display()))?;
        }
        let contents = toml::to_string_pretty(self)?;
        std::fs::write(&path, contents)
            .with_context(|| format!("Failed to write {}", path.display()))?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
                .with_context(|| format!("Failed to set permissions on {}", path.display()))?;
        }

        Ok(())
    }

    pub fn get(&self, provider: &StorageProvider) -> Option<&RegistryCredentials> {
        self.entries.get(&provider_key(provider))
    }

    pub fn set(&mut self, provider: &StorageProvider, creds: RegistryCredentials) {
        self.entries.insert(provider_key(provider), creds);
    }
}

/// Returns credentials for `provider`, prompting and caching on a miss. `reauth` forces a re-prompt.
pub fn resolve(
    store: &mut CredentialStore,
    provider: &StorageProvider,
    reauth: bool,
) -> Result<RegistryCredentials, Error> {
    if !reauth {
        if let Some(creds) = store.get(provider) {
            return Ok(creds.clone());
        }
    }

    let creds = prompt(provider)?;
    store.set(provider, creds.clone());
    store.save()?;
    Ok(creds)
}

fn prompt(provider: &StorageProvider) -> Result<RegistryCredentials, Error> {
    match provider {
        StorageProvider::Artifactory(hostname) => {
            println!("Credentials required for Artifactory ({hostname}):");
            let username = Text::new("Username:").prompt()?;
            let token = Password::new("Token (identity token or reference token):")
                .with_display_mode(PasswordDisplayMode::Masked)
                .without_confirmation()
                .prompt()?;
            Ok(RegistryCredentials { username, token })
        }
        StorageProvider::Cloudsmith(org) => {
            println!("Credentials required for Cloudsmith ({org}):");
            let username = Text::new("Username:").prompt()?;
            let token = Password::new("API key:")
                .with_display_mode(PasswordDisplayMode::Masked)
                .without_confirmation()
                .prompt()?;
            Ok(RegistryCredentials { username, token })
        }
    }
}
