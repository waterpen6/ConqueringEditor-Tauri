use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum AssetLibraryKind {
    Image,
    Sound,
    Music,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalAssetLibraryGroup {
    pub id: String,
    pub name: String,
    pub order: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AssetLibraryTrimMetadata {
    pub source_asset_id: String,
    pub requested_start_ms: u64,
    pub requested_end_ms: u64,
    pub actual_start_micros: u64,
    pub actual_end_micros: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalAssetLibraryItem {
    pub id: String,
    pub name: String,
    pub group_id: Option<String>,
    pub kind: AssetLibraryKind,
    pub path: String,
    pub mime_type: String,
    pub byte_length: u64,
    pub sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_count: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trim: Option<AssetLibraryTrimMetadata>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalAssetLibraryProject {
    pub initialized: bool,
    #[serde(default)]
    pub groups: Vec<CanonicalAssetLibraryGroup>,
    #[serde(default)]
    pub items: Vec<CanonicalAssetLibraryItem>,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum AssetLibraryMutation {
    ImportFiles {
        source_paths: Vec<String>,
        kind: AssetLibraryKind,
        group_id: Option<String>,
    },
    RenameAsset {
        asset_id: String,
        name: String,
    },
    MoveAsset {
        asset_id: String,
        group_id: Option<String>,
    },
    TrimMusic {
        asset_id: String,
        start_ms: u64,
        end_ms: u64,
        name: String,
    },
    RemoveAssets {
        asset_ids: Vec<String>,
    },
    CreateGroup {
        name: String,
    },
    RenameGroup {
        group_id: String,
        name: String,
    },
    RemoveGroup {
        group_id: String,
        move_assets_to: Option<String>,
    },
    MergeDirectory {
        source_path: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetLibraryProjectUpdate {
    pub import_id: String,
    pub project: CanonicalAssetLibraryProject,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AssetLibraryItemPayload {
    pub import_id: String,
    pub asset_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportAssetLibraryItemPayload {
    pub import_id: String,
    pub asset_id: String,
    pub target_path: String,
}
