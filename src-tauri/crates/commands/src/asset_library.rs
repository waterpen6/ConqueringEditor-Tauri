use std::{
    fs,
    path::{Path, PathBuf},
};

use adapters::{
    inspect_asset_library, mutate_asset_library, read_asset_library_state_files,
    read_verified_asset_library_item, validate_asset_library_import_request, AssetLibraryInspection,
};
use domain::{
    AssetLibraryMutation, CanonicalAssetLibraryItem, CapabilityEntry, CapabilityStatus,
    CommandError, CommandResult, ExportResult, ManagedProjectResourceDescriptor, ValidationIssue,
};
use storage::{
    prepare_atomic_file_write, prepare_working_copy, write_atomic,
};

use crate::managed_resources::{
    export_managed_directory, ManagedDirectoryExportRequest, ManagedProjectResource,
    ManagedResourceExportReceipt, ManagedResourcePreparation, ManagedResourceProviderRegistration,
    ManagedResourceRestoreRequest, ManagedResourceSessionState, ManagedResourceSourceRoot,
    ManagedResourceStateFile,
};

pub(super) const ASSET_LIBRARY_IMPORT_ID: &str = "project-asset-library";
pub(super) const ASSET_LIBRARY_FORMAT: &str = "asset-library-v1";

#[derive(Debug, Clone)]
pub(super) struct ImportedAssetLibrary {
    pub(super) source_assets_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) source_baseline_sha256: Option<String>,
    pub(super) inspection: AssetLibraryInspection,
}

#[derive(Debug)]
pub(super) struct MaterializedAssetLibraryEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) inspection: AssetLibraryInspection,
    pub(super) changed: bool,
}

#[derive(Debug)]
pub struct PreparedAssetLibraryItem {
    resource: ImportedAssetLibrary,
    asset_id: String,
}

#[derive(Debug)]
pub struct AssetLibraryItemContent {
    pub item: CanonicalAssetLibraryItem,
    pub bytes: Vec<u8>,
}

#[derive(Debug)]
pub struct PreparedAssetLibraryItemExport {
    operation_id: String,
    revision: u64,
    target_path: PathBuf,
    resource: ImportedAssetLibrary,
    asset_id: String,
}

impl PreparedAssetLibraryItem {
    pub fn run(self) -> Result<AssetLibraryItemContent, CommandError> {
        let (item, bytes) = adapters::read_frozen_asset_library_item(
            &self.resource.working_copy_path,
            &self.resource.inspection,
            &self.asset_id,
        )?;
        Ok(AssetLibraryItemContent { item, bytes })
    }

    pub fn resolve_source_path(self) -> Result<PathBuf, CommandError> {
        let (item, _bytes) = read_verified_asset_library_item(
            &self.resource.working_copy_path,
            &self.resource.inspection,
            &self.asset_id,
        )?;
        let root = fs::canonicalize(&self.resource.working_copy_path).map_err(|error| {
            CommandError::internal(format!("无法解析素材库工作副本根目录：{error}"))
        })?;
        let source = fs::canonicalize(root.join(Path::new(&item.path))).map_err(|error| {
            CommandError::new(
                "ASSET_LIBRARY_ITEM_NOT_FOUND",
                format!("无法解析素材原始文件：{error}"),
                false,
            )
            .field("assetId")
        })?;
        if !source.starts_with(&root) {
            return Err(CommandError::new(
                "UNSAFE_PATH",
                "素材原始文件越出受控工作副本",
                false,
            )
            .field("assetId"));
        }
        Ok(source)
    }
}

impl PreparedAssetLibraryItemExport {
    pub fn run(self) -> Result<CommandResult<ExportResult>, CommandError> {
        let (item, bytes) = read_verified_asset_library_item(
            &self.resource.working_copy_path,
            &self.resource.inspection,
            &self.asset_id,
        )?;
        let expected_extension = Path::new(&item.path)
            .extension()
            .and_then(|value| value.to_str())
            .ok_or_else(|| CommandError::internal("素材库文件缺少扩展名"))?;
        if self
            .target_path
            .extension()
            .and_then(|value| value.to_str())
            .is_none_or(|value| !value.eq_ignore_ascii_case(expected_extension))
        {
            return Err(CommandError::new(
                "INVALID_EXPORT_TARGET",
                format!("素材原文件必须保留 .{expected_extension} 扩展名"),
                false,
            )
            .field("targetPath"));
        }
        let transaction = prepare_atomic_file_write(&self.target_path, &self.operation_id)?;
        if transaction
            .target_path()
            .starts_with(&self.resource.working_copy_path)
            || transaction
                .target_path()
                .starts_with(&self.resource.source_assets_root)
        {
            return Err(CommandError::new(
                "UNSAFE_PATH",
                "素材另存目标不能位于受控工作副本或当前 WC2 assets 内部",
                false,
            )
            .field("targetPath"));
        }
        transaction.write_bytes(&bytes)?;
        let artifact_path = transaction.commit()?;
        Ok(CommandResult {
            operation_id: self.operation_id,
            revision: self.revision,
            value: ExportResult {
                import_id: ASSET_LIBRARY_IMPORT_ID.into(),
                format: "asset-library-item-original".into(),
                artifact_path: artifact_path.to_string_lossy().into_owned(),
                entry_count: 1,
                archive_bytes: bytes.len() as u64,
            },
            warnings: Vec::new(),
        })
    }
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: ASSET_LIBRARY_IMPORT_ID,
        source_root: ManagedResourceSourceRoot::Assets,
        prepare: prepare_registered,
        restore: restore_registered,
    }
}

fn prepare_registered(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ManagedResourcePreparation, CommandError> {
    let resource = prepare(working_copy_root, assets_root, operation_id)?;
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: ASSET_LIBRARY_FORMAT.into(),
            status: CapabilityStatus::Supported,
            message: "支持图片、音效和音乐批量导入、稳定 ID、分组、自动去重命名、原始媒体预览、整库迁移与原子部署".into(),
        }],
        warnings: Vec::new(),
    })
}

fn restore_registered(
    request: ManagedResourceRestoreRequest,
) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    restore(
        request.source_path,
        request.working_copy_path,
        request.saved_working_copy_path,
        request.source_baseline_sha256,
    )
    .map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>)
}

fn prepare(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ImportedAssetLibrary, CommandError> {
    let source_assets_root = canonical_assets_root(assets_root)?;
    let source = inspect_asset_library(&source_assets_root)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(ASSET_LIBRARY_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    for state in read_asset_library_state_files(&source_assets_root, &source)? {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let copied = inspect_asset_library(transaction.staging_root())?;
    if copied != source {
        return Err(working_copy_error(
            "素材库进入受控工作副本时清单、库存或媒体身份发生变化",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedAssetLibrary {
        source_assets_root,
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        source_baseline_sha256: Some(source.fingerprint.clone()),
        inspection: source,
    })
}

fn restore(
    source_assets_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
    source_baseline_sha256: Option<String>,
) -> Result<ImportedAssetLibrary, CommandError> {
    if let Some(fingerprint) = &source_baseline_sha256 {
        validate_fingerprint(fingerprint)?;
    }
    let inspection = inspect_asset_library(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect_asset_library(&saved_working_copy_path)?;
    }
    Ok(ImportedAssetLibrary {
        source_assets_root,
        working_copy_path,
        saved_working_copy_path,
        source_baseline_sha256,
        inspection,
    })
}

pub(super) fn verify_imported(
    imported: &ImportedAssetLibrary,
) -> Result<AssetLibraryInspection, CommandError> {
    let actual = inspect_asset_library(&imported.working_copy_path)?;
    if actual != imported.inspection {
        return Err(working_copy_error(
            "素材库工作副本的磁盘清单与注册状态不一致",
        ));
    }
    Ok(actual)
}

pub(super) fn materialize_edit(
    working_copy_root: &Path,
    imported: &ImportedAssetLibrary,
    operation_id: &str,
    mutation: &AssetLibraryMutation,
) -> Result<MaterializedAssetLibraryEdit, CommandError> {
    verify_imported(imported)?;
    if let AssetLibraryMutation::ImportFiles {
        source_paths,
        group_id,
        ..
    } = mutation
    {
        validate_asset_library_import_request(
            &imported.inspection.project,
            source_paths,
            group_id.as_deref(),
        )?;
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(ASSET_LIBRARY_IMPORT_ID);
    let transaction = storage::prepare_derived_working_copy_with_changes(
        &imported.working_copy_path, &versions_root, operation_id, &writable_paths(imported, Some(mutation)))?;
    let inspection = mutate_asset_library(transaction.staging_root(), mutation)?;
    if inspection == imported.inspection {
        return Ok(MaterializedAssetLibraryEdit {
            working_copy_path: imported.working_copy_path.clone(),
            inspection,
            changed: false,
        });
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedAssetLibraryEdit {
        working_copy_path,
        inspection,
        changed: true,
    })
}

pub(super) fn writable_paths(resource: &ImportedAssetLibrary, mutation: Option<&AssetLibraryMutation>) -> std::collections::BTreeSet<String> {
    let mut paths = std::collections::BTreeSet::from([adapters::ASSET_LIBRARY_MANIFEST.into()]);
    match mutation {
        Some(AssetLibraryMutation::RemoveAssets { asset_ids }) => {
            paths.extend(resource.inspection.project.items.iter()
                .filter(|item| asset_ids.contains(&item.id)).map(|item| item.path.clone()));
        }
        None | Some(AssetLibraryMutation::ImportFiles { .. }
            | AssetLibraryMutation::RenameAsset { .. } | AssetLibraryMutation::MoveAsset { .. }
            | AssetLibraryMutation::TrimMusic { .. } | AssetLibraryMutation::CreateGroup { .. }
            | AssetLibraryMutation::RenameGroup { .. } | AssetLibraryMutation::RemoveGroup { .. }
            | AssetLibraryMutation::MergeDirectory { .. }) => {}
    }
    
    
    paths
}

pub(super) fn prepare_item(
    imported: &ImportedAssetLibrary,
    asset_id: String,
) -> Result<PreparedAssetLibraryItem, CommandError> {
    verify_imported(imported)?;
    prepare_preview_item(imported, asset_id)
}

pub(super) fn prepare_preview_item(
    imported: &ImportedAssetLibrary,
    asset_id: String,
) -> Result<PreparedAssetLibraryItem, CommandError> {
    if !imported
        .inspection
        .project
        .items
        .iter()
        .any(|item| item.id == asset_id)
    {
        return Err(CommandError::new(
            "ASSET_LIBRARY_ITEM_NOT_FOUND",
            "素材不存在或已被删除",
            false,
        )
        .field("assetId"));
    }
    Ok(PreparedAssetLibraryItem {
        resource: imported.clone(),
        asset_id,
    })
}

pub(super) fn prepare_item_export(
    operation_id: String,
    revision: u64,
    imported: &ImportedAssetLibrary,
    asset_id: String,
    target_path: String,
) -> Result<PreparedAssetLibraryItemExport, CommandError> {
    verify_imported(imported)?;
    let target = target_path.trim();
    if target.is_empty() || target != target_path {
        return Err(CommandError::new(
            "INVALID_EXPORT_TARGET",
            "素材另存目标不能为空或包含首尾空白",
            false,
        )
        .field("targetPath"));
    }
    if !imported
        .inspection
        .project
        .items
        .iter()
        .any(|item| item.id == asset_id)
    {
        return Err(CommandError::new(
            "ASSET_LIBRARY_ITEM_NOT_FOUND",
            "素材不存在或已被删除",
            false,
        )
        .field("assetId"));
    }
    Ok(PreparedAssetLibraryItemExport {
        operation_id,
        revision,
        target_path: PathBuf::from(target),
        resource: imported.clone(),
        asset_id,
    })
}

impl ManagedProjectResource for ImportedAssetLibrary {
    fn image_preview_png(&self, selector: &serde_json::Value) -> Result<Vec<u8>, CommandError> {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct Selector { asset_id: String }
        let selector: Selector = serde_json::from_value(selector.clone()).map_err(|error| {
            CommandError::new("INVALID_MANAGED_RESOURCE_PREVIEW", format!("素材缩略图参数无效：{error}"), false)
        })?;
        adapters::render_asset_library_image_preview(&self.working_copy_path, &self.inspection, &selector.asset_id)
    }

    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        let initialized = self.inspection.project.initialized;
        ManagedProjectResourceDescriptor {
            resource_id: ASSET_LIBRARY_IMPORT_ID.into(),
            import_id: ASSET_LIBRARY_IMPORT_ID.into(),
            kind: "asset-library".into(),
            format: ASSET_LIBRARY_FORMAT.into(),
            file_names: self.inspection.files.keys().cloned().collect(),
            exportable: initialized,
            export_blocked_reason: (!initialized).then(|| "素材库尚未初始化".into()),
            export_blocked_reason_key: (!initialized)
                .then(|| "asset-library.export.uninitialized".into()),
        }
    }

    fn session_state(&self) -> ManagedResourceSessionState {
        ManagedResourceSessionState {
            descriptor: self.descriptor(),
            source_path: self.source_assets_root.clone(),
            working_copy_path: self.working_copy_path.clone(),
            saved_working_copy_path: self.saved_working_copy_path.clone(),
        }
    }

    fn source_baseline_sha256(&self) -> Option<&str> {
        self.source_baseline_sha256.as_deref()
    }

    fn is_dirty(&self) -> bool {
        self.working_copy_path != self.saved_working_copy_path
    }

    fn checkpoint(&mut self) {
        self.saved_working_copy_path = self.working_copy_path.clone();
    }

    fn deployment_checkpoint(&mut self) {
        self.checkpoint();
        self.source_baseline_sha256 = Some(self.inspection.fingerprint.clone());
    }

    fn verify_deployment_source(&self) -> Result<(), CommandError> {
        verify_source_unchanged(self).map(|_| ())
    }

    fn deployment_removals(&self) -> Result<Vec<String>, CommandError> {
        let source = verify_source_unchanged(self)?;
        Ok(source
            .files
            .keys()
            .filter(|path| !self.inspection.files.contains_key(path.as_str()))
            .cloned()
            .collect())
    }

    fn validate(&self) -> Result<ValidationIssue, CommandError> {
        let actual = verify_imported(self)?;
        verify_source_unchanged(self)?;
        Ok(if actual.project.initialized {
            ValidationIssue::info(
                "ASSET_LIBRARY_VALID",
                format!(
                    "素材库 {} 个分组、{} 个素材、清单、媒体格式、长度与 SHA-256 已通过复检",
                    actual.project.groups.len(),
                    actual.project.items.len()
                ),
            )
        } else {
            ValidationIssue::info(
                "ASSET_LIBRARY_UNINITIALIZED",
                "当前工程尚未初始化统一素材库",
            )
        })
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        read_asset_library_state_files(&self.working_copy_path, &self.inspection).map(|files| {
            files
                .into_iter()
                .map(|file| ManagedResourceStateFile {
                    relative_path: file.relative_path,
                    bytes: file.bytes,
                })
                .collect()
        })
    }

    fn verify_staged(&self, root: &Path) -> Result<(), CommandError> {
        let staged = inspect_asset_library(root)?;
        if staged != self.inspection {
            return Err(deployment_error(
                "部署暂存目录中的素材库与受控工作副本不一致",
            ));
        }
        Ok(())
    }

    fn export(
        &self,
        target: &Path,
        transaction_root: &Path,
        operation_id: &str,
    ) -> Result<ManagedResourceExportReceipt, CommandError> {
        if !self.inspection.project.initialized {
            return Err(CommandError::new(
                "ASSET_LIBRARY_UNINITIALIZED",
                "素材库尚未初始化，不能导出空占位目录",
                false,
            ));
        }
        let protected_roots = [
            self.working_copy_path.as_path(),
            self.source_assets_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "统一素材库",
                backup_issue_code: "ASSET_LIBRARY_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |root| {
                let staged = inspect_asset_library(root)?;
                if staged != self.inspection {
                    return Err(export_error("素材库导出暂存内容与受控工作副本不一致"));
                }
                Ok(())
            },
        )
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

fn verify_source_unchanged(
    imported: &ImportedAssetLibrary,
) -> Result<AssetLibraryInspection, CommandError> {
    let baseline = imported
        .source_baseline_sha256
        .as_deref()
        .ok_or_else(|| {
            CommandError::new(
                "ASSET_LIBRARY_SOURCE_BASELINE_MISSING",
                "恢复会话缺少素材库外部来源摘要；请重新打开工程后再部署",
                false,
            )
            .field("sourcePath")
        })?;
    let source = inspect_asset_library(&imported.source_assets_root).map_err(|error| {
        source_drift_error(format!("无法复检素材库来源：{}", error.message))
    })?;
    if source.fingerprint != baseline && source.fingerprint != imported.inspection.fingerprint {
        return Err(source_drift_error(
            "素材库来源已在打开工程或上次部署后改变；请重新打开工程并显式合并修改",
        ));
    }
    Ok(source)
}

fn validate_fingerprint(value: &str) -> Result<(), CommandError> {
    if value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
    {
        return Ok(());
    }
    Err(working_copy_error(
        "素材库发布来源基线必须是 64 位小写 SHA-256",
    ))
}

fn canonical_assets_root(path: &Path) -> Result<PathBuf, CommandError> {
    let canonical = fs::canonicalize(path).map_err(|error| {
        CommandError::new(
            "ASSET_LIBRARY_WORKING_COPY_FAILED",
            format!("无法规范化 WC2 assets 根目录：{error}"),
            true,
        )
    })?;
    let metadata = fs::symlink_metadata(&canonical).map_err(|error| {
        CommandError::new(
            "ASSET_LIBRARY_WORKING_COPY_FAILED",
            format!("无法检查 WC2 assets 根目录：{error}"),
            true,
        )
    })?;
    if !metadata.file_type().is_dir() || metadata.file_type().is_symlink() {
        return Err(CommandError::new(
            "ASSET_LIBRARY_WORKING_COPY_FAILED",
            "WC2 assets 根目录必须是非符号链接普通目录",
            false,
        ));
    }
    Ok(canonical)
}

fn source_drift_error(message: impl Into<String>) -> CommandError {
    CommandError::new("ASSET_LIBRARY_SOURCE_DRIFT", message, true).field("sourcePath")
}

fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}

fn deployment_error(message: impl Into<String>) -> CommandError {
    CommandError::new("DEPLOYMENT_VERIFICATION_FAILED", message, false)
}

fn export_error(message: impl Into<String>) -> CommandError {
    CommandError::new("EXPORT_VERIFICATION_FAILED", message, false)
}
