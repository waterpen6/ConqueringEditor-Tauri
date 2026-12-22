use serde::{Deserialize, Serialize};





#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalAppBuildIdentityProject {
    pub initialized: bool,
    pub complete: bool,
    pub synchronized: bool,
    pub package_name: String,
    pub version_code: u32,
    pub version_name: String,
    pub manifest_package_name: String,
    pub manifest_version_code: u32,
    pub manifest_version_name: String,
    pub gradle_application_id: String,
    pub gradle_version_code: u32,
    pub gradle_version_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coexist_application_id: Option<String>,
    #[serde(default)]
    pub conflicts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApplicationBuildIdentityFileContract {
    pub path: String,
    pub byte_length: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppBuildIdentityProjectUpdate {
    pub import_id: String,
    pub project: CanonicalAppBuildIdentityProject,
}
