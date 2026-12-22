use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum StringTableLocale {
    Cn,
    En,
    Ja,
    Kr,
    Ru,
    Tw,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum StringTableDevice {
    Desktop,
    Ipad,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalStringTableEntry {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalStringTableDocument {
    pub file_name: String,
    pub locale: StringTableLocale,
    pub device: StringTableDevice,
    pub byte_length: u64,
    pub sha256: String,
    pub entries: Vec<CanonicalStringTableEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalStringTableProject {
    pub complete: bool,
    pub documents: Vec<CanonicalStringTableDocument>,
    pub missing_file_names: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StringTableValuePatch {
    pub locale: StringTableLocale,
    pub device: StringTableDevice,
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StringTableProjectUpdate {
    pub import_id: String,
    pub project: CanonicalStringTableProject,
}
