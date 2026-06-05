#[derive(Clone, Debug, PartialEq, Eq, strum_macros::Display)]
pub enum StorageProvider {
    Artifactory(String),
    Cloudsmith(String),
}
