use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum AppIconDensity {
    Mdpi,
    Hdpi,
    Xhdpi,
    Xxhdpi,
    Xxxhdpi,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum AppIconShape {
    Standard,
    Round,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalAppIcon {
    pub density: AppIconDensity,
    pub shape: AppIconShape,
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub byte_length: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalAppIconProject {
    pub initialized: bool,
    pub complete: bool,
    #[serde(default)]
    pub icons: Vec<CanonicalAppIcon>,
    #[serde(default)]
    pub missing_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppIconProjectUpdate {
    pub import_id: String,
    pub project: CanonicalAppIconProject,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum AppNameLocale {
    Default,
    ZhCn,
    ZhTw,
    Ja,
    Ko,
    Ru,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalAppNameLocalization {
    pub locale: AppNameLocale,
    pub path: String,
    pub value: String,
    pub byte_length: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalAppNameProject {
    pub initialized: bool,
    pub complete: bool,
    pub synchronized: bool,
    #[serde(default)]
    pub localizations: Vec<CanonicalAppNameLocalization>,
    #[serde(default)]
    pub missing_locales: Vec<AppNameLocale>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppNameProjectUpdate {
    pub import_id: String,
    pub project: CanonicalAppNameProject,
}
