#[derive(Clone, Debug, PartialEq, Eq, strum_macros::Display, serde::Serialize)]
pub enum StorageProvider {
    Artifactory(String),
    Cloudsmith(String),
}
