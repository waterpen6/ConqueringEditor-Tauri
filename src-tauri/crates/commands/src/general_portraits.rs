use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use adapters::{
    general_portrait_inspection_fingerprint, generate_general_portrait_addition,
    generate_general_portrait_identity_rename, generate_general_portrait_update,
    inspect_general_portraits, inspect_general_portraits_for_checkpoint_restore,
    read_general_portrait_state_files, render_general_portrait_preview, GeneralPortraitInspection,
    GENERAL_PORTRAITS_CONFIG_FILE,
};
use domain::{
    CanonicalGeneralPortrait, CapabilityEntry, CapabilityStatus, CommandError,
    GeneralPortraitAssetScale, ManagedProjectResourceDescriptor, ValidationIssue,
};
use serde::Deserialize;
use serde_json::Value;
use storage::{prepare_derived_working_copy, prepare_working_copy, write_atomic};

use crate::managed_resources::{
    export_managed_directory, ManagedDirectoryExportRequest, ManagedProjectResource,
    ManagedResourceExportReceipt, ManagedResourcePreparation, ManagedResourceProviderRegistration,
    ManagedResourceRestoreRequest, ManagedResourceSessionState, ManagedResourceSourceRoot,
    ManagedResourceStateFile,
};

pub(super) const GENERAL_PORTRAITS_IMPORT_ID: &str = "project-general-portraits";
pub(super) const GENERAL_PORTRAITS_FORMAT: &str = "general-portraits-v1";

const MAX_SOURCE_DIRECTORY_ENTRIES: usize = 131_072;

#[derive(Debug, Clone)]
pub(super) struct ImportedGeneralPortraits {
    pub(super) source_assets_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) source_baseline_sha256: Option<String>,
    pub(super) inspection: GeneralPortraitInspection,
}

#[derive(Debug)]
pub(super) struct MaterializedGeneralPortraitEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) inspection: GeneralPortraitInspection,
    pub(super) changed: bool,
}

#[derive(Debug)]
pub(super) enum GeneralPortraitMutation {
    Replace { name: String, source_path: PathBuf },
    Add { name: String, source_path: PathBuf },
    Rename { current_name: String, new_name: String },
}

impl GeneralPortraitMutation {
    pub(super) fn stored_issue(&self) -> ValidationIssue {
        match self {
            Self::Replace { name, .. } => ValidationIssue::info(
                "GENERAL_PORTRAIT_STORED",
                format!("将领 {name} 的立绘已按冻结物理尺寸生成 WebP 并写入项目级受控工作副本"),
            ),
            Self::Add { name, .. } => ValidationIssue::info(
                "GENERAL_PORTRAIT_ADDED",
                format!("将领 {name} 的身份、WebP 与 generalphotos.xml 已写入同一受控工作副本"),
            ),
            Self::Rename {
                current_name,
                new_name,
            } => ValidationIssue::info(
                "GENERAL_PORTRAIT_IDENTITY_RENAMED",
                format!("将领立绘身份已从 {current_name} 重命名为 {new_name}"),
            ),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GeneralPortraitPreviewSelector {
    name: String,
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: GENERAL_PORTRAITS_IMPORT_ID,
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
    let project = &resource.inspection.project;
    let mut warnings = Vec::new();
    if project.initialized && !project.complete {
        warnings.push(ValidationIssue::warning(
            "GENERAL_PORTRAITS_INCOMPLETE",
            format!(
                "将领立绘库存缺少 {} 个已声明 WebP；导出、编辑和部署已阻断",
                project.missing_assets.len()
            ),
        ));
    }
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: GENERAL_PORTRAITS_FORMAT.into(),
            status: CapabilityStatus::Supported,
            message:
                "支持严格解析 generalphotos.xml、确定性解析 1x/@2x WebP、受控预览、固定尺寸替换与原子新增"
                    .into(),
        }],
        warnings,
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
        request.checkpoint_verified,
    )
    .map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>)
}

fn prepare(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ImportedGeneralPortraits, CommandError> {
    let source_assets_root = canonical_assets_root(assets_root)?;
    let source = inspect_general_portraits(&source_assets_root)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(GENERAL_PORTRAITS_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    for state in read_general_portrait_state_files(&source_assets_root, &source)? {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let copied = inspect_general_portraits(transaction.staging_root())?;
    if copied != source {
        return Err(working_copy_error(
            "将领立绘进入受控工作副本时配置、文件身份或像素合同发生变化",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedGeneralPortraits {
        source_assets_root,
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        source_baseline_sha256: Some(general_portrait_inspection_fingerprint(&source)),
        inspection: source,
    })
}

fn restore(
    source_assets_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
    source_baseline_sha256: Option<String>,
    checkpoint_verified: bool,
) -> Result<ImportedGeneralPortraits, CommandError> {
    if let Some(source_baseline_sha256) = &source_baseline_sha256 {
        validate_source_baseline_sha256(source_baseline_sha256)?;
    }
    let inspect = if checkpoint_verified {
        inspect_general_portraits_for_checkpoint_restore
    } else {
        inspect_general_portraits
    };
    let inspection = inspect(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect(&saved_working_copy_path)?;
    }
    Ok(ImportedGeneralPortraits {
        source_assets_root,
        working_copy_path,
        saved_working_copy_path,
        source_baseline_sha256,
        inspection,
    })
}

pub(super) fn verify_imported(
    imported: &ImportedGeneralPortraits,
) -> Result<GeneralPortraitInspection, CommandError> {
    let actual = inspect_general_portraits(&imported.working_copy_path)?;
    if actual != imported.inspection {
        return Err(working_copy_error(
            "将领立绘工作副本的磁盘内容与注册状态不一致",
        ));
    }
    Ok(actual)
}

pub(super) fn materialize_edit(
    working_copy_root: &Path,
    imported: &ImportedGeneralPortraits,
    operation_id: &str,
    mutation: &GeneralPortraitMutation,
) -> Result<MaterializedGeneralPortraitEdit, CommandError> {
    verify_imported(imported)?;
    let (state_files, changed, added_file) = match mutation {
        GeneralPortraitMutation::Replace { name, source_path } => {
            let generated = generate_general_portrait_update(
                &imported.working_copy_path,
                &imported.inspection,
                name,
                source_path,
            )?;
            (vec![generated.state_file], generated.changed, None)
        }
        GeneralPortraitMutation::Add { name, source_path } => {
            let generated = generate_general_portrait_addition(
                &imported.working_copy_path,
                &imported.inspection,
                name,
                source_path,
                &[imported.source_assets_root.as_path()],
            )?;
            (
                generated.state_files,
                true,
                Some(generated.logical_file_name),
            )
        }
        GeneralPortraitMutation::Rename {
            current_name,
            new_name,
        } => {
            let generated = generate_general_portrait_identity_rename(
                &imported.working_copy_path,
                &imported.inspection,
                current_name,
                new_name,
            )?;
            (vec![generated.state_file], generated.changed, None)
        }
    };
    if !changed {
        return Ok(MaterializedGeneralPortraitEdit {
            working_copy_path: imported.working_copy_path.clone(),
            inspection: imported.inspection.clone(),
            changed: false,
        });
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(GENERAL_PORTRAITS_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    for state_file in &state_files {
        write_atomic(
            &transaction.staging_root().join(&state_file.relative_path),
            &state_file.bytes,
        )?;
    }
    let inspected = inspect_general_portraits(transaction.staging_root())?;
    match (mutation, added_file.as_deref()) {
        (GeneralPortraitMutation::Replace { name, .. }, None) => {
            let target_path = state_files
                .first()
                .map(|state| state.relative_path.as_str())
                .ok_or_else(|| working_copy_error("将领立绘替换缺少生成文件"))?;
            verify_materialized_replacement(&imported.inspection, &inspected, name, target_path)?;
        }
        (GeneralPortraitMutation::Add { name, .. }, Some(added_file)) => {
            verify_materialized_addition(&imported.inspection, &inspected, name, added_file)?;
        }
        (
            GeneralPortraitMutation::Rename {
                current_name,
                new_name,
            },
            None,
        ) => verify_materialized_rename(
            &imported.inspection,
            &inspected,
            current_name,
            new_name,
        )?,
        _ => return Err(working_copy_error("将领立绘生成结果与编辑类型不一致")),
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedGeneralPortraitEdit {
        working_copy_path,
        inspection: inspected,
        changed: true,
    })
}

impl ManagedProjectResource for ImportedGeneralPortraits {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        let project = &self.inspection.project;
        let exportable = project.initialized && project.complete;
        let file_names = if project.initialized {
            self.inspection.contract.file_names()
        } else {
            vec![GENERAL_PORTRAITS_CONFIG_FILE.into()]
        };
        ManagedProjectResourceDescriptor {
            resource_id: GENERAL_PORTRAITS_IMPORT_ID.into(),
            import_id: GENERAL_PORTRAITS_IMPORT_ID.into(),
            kind: "general-portraits".into(),
            format: GENERAL_PORTRAITS_FORMAT.into(),
            file_names,
            exportable,
            export_blocked_reason: (!exportable).then(|| {
                if project.initialized {
                    "将领立绘缺少 generalphotos.xml 声明的 WebP 文件".into()
                } else {
                    "当前工程没有 generalphotos.xml，不能凭空创建将领身份".into()
                }
            }),
            export_blocked_reason_key: (!exportable)
                .then(|| "general-portraits.export.incomplete".into()),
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
        self.source_baseline_sha256 =
            Some(general_portrait_inspection_fingerprint(&self.inspection));
    }

    fn deployment_blocker(&self) -> Option<String> {
        (self.inspection.project.initialized && !self.inspection.project.complete)
            .then(|| "将领立绘库存不完整，必须补齐已声明 WebP 后才能部署".into())
    }

    fn validate(&self) -> Result<ValidationIssue, CommandError> {
        let actual = verify_imported(self)?;
        verify_source_publish_preconditions(self, &actual)?;
        Ok(if actual.project.complete {
            ValidationIssue::info(
                "GENERAL_PORTRAITS_VALID",
                format!(
                    "{} 个将领立绘的 XML、WebP、像素尺寸、长度与 SHA-256 已通过复检",
                    actual.project.portraits.len()
                ),
            )
        } else if actual.project.initialized {
            ValidationIssue::warning(
                "GENERAL_PORTRAITS_INCOMPLETE",
                "将领立绘库存不完整，可检查配置但不能编辑、导出或部署",
            )
        } else {
            ValidationIssue::info(
                "GENERAL_PORTRAITS_UNINITIALIZED",
                "当前工程没有 generalphotos.xml；编辑器不会推测或创建将领身份",
            )
        })
    }

    fn image_preview_png(&self, selector: &Value) -> Result<Vec<u8>, CommandError> {
        let selector =
            serde_json::from_value::<GeneralPortraitPreviewSelector>(selector.clone())
                .map_err(|error| preview_error(format!("将领立绘预览 selector 无效：{error}")))?;
        render_general_portrait_preview(&self.working_copy_path, &self.inspection, &selector.name)
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        read_general_portrait_state_files(&self.working_copy_path, &self.inspection).map(|files| {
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
        let staged = inspect_general_portraits(root)?;
        if staged != self.inspection {
            return Err(deployment_error(
                "部署暂存目录中的将领立绘与受控工作副本不一致",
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
        if !self.inspection.project.complete {
            return Err(CommandError::new(
                "GENERAL_PORTRAITS_INCOMPLETE",
                "将领立绘库存不完整，拒绝有损导出",
                false,
            ));
        }
        let protected_roots = [
            self.working_copy_path.as_path(),
            self.source_assets_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "将领立绘",
                backup_issue_code: "GENERAL_PORTRAITS_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |root| {
                let staged = inspect_general_portraits(root)?;
                if staged != self.inspection {
                    return Err(export_error("将领立绘导出暂存内容与受控工作副本不一致"));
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

fn verify_source_publish_preconditions(
    imported: &ImportedGeneralPortraits,
    current: &GeneralPortraitInspection,
) -> Result<(), CommandError> {
    let source_baseline_sha256 = imported
        .source_baseline_sha256
        .as_deref()
        .ok_or_else(source_baseline_missing_error)?;
    let source = inspect_general_portraits(&imported.source_assets_root).map_err(|error| {
        source_drift_error(format!(
            "无法按发布来源基线复检 WC2 将领立绘来源：{}",
            error.message
        ))
    })?;
    let actual = general_portrait_inspection_fingerprint(&source);
    if actual != source_baseline_sha256 && actual != general_portrait_inspection_fingerprint(current) {
        return Err(source_drift_error(
            "WC2 将领立绘受管来源已在打开工程或上次部署后改变；请重新打开工程并显式合并修改",
        ));
    }

    let added_paths = current
        .contract
        .files
        .keys()
        .filter(|path| {
            path.as_str() != GENERAL_PORTRAITS_CONFIG_FILE
                && !source.contract.files.contains_key(path.as_str())
        })
        .cloned()
        .collect::<Vec<_>>();
    if added_paths.is_empty() {
        return Ok(());
    }

    let mut collision_keys = BTreeSet::new();
    for path in &added_paths {
        collision_keys.insert(path.to_ascii_lowercase());
        collision_keys.insert(high_resolution_name(path).to_ascii_lowercase());
    }
    let source_root = fs::canonicalize(&imported.source_assets_root)
        .map_err(|error| source_drift_error(format!("无法规范化 WC2 assets 根目录：{error}")))?;
    let occupants = matching_source_entries(&source_root, &collision_keys)?;
    for path in added_paths {
        let path_key = path.to_ascii_lowercase();
        if let Some(entries) = occupants.get(&path_key) {
            return Err(source_collision_error(
                &path,
                format!(
                    "来源目录已有 {} 个未进入发布来源基线的大小写不敏感同名路径",
                    entries
                ),
            ));
        }

        let high_resolution = high_resolution_name(&path);
        if high_resolution != path && occupants.contains_key(&high_resolution.to_ascii_lowercase())
        {
            return Err(source_collision_error(
                &high_resolution,
                "来源目录已有未受管 @2x 文件，部署后会造成运行时解析歧义",
            ));
        }
    }
    Ok(())
}

fn matching_source_entries(
    root: &Path,
    target_keys: &BTreeSet<String>,
) -> Result<BTreeMap<String, usize>, CommandError> {
    let mut matches = BTreeMap::<String, usize>::new();
    for (index, entry) in fs::read_dir(root)
        .map_err(|error| source_drift_error(format!("无法扫描 WC2 assets 根目录：{error}")))?
        .enumerate()
    {
        if index >= MAX_SOURCE_DIRECTORY_ENTRIES {
            return Err(source_drift_error(
                "WC2 assets 根目录条目超过 131072 个安全上限",
            ));
        }
        let entry = entry.map_err(|error| {
            source_drift_error(format!("无法读取 WC2 assets 目录项：{error}"))
        })?;
        let key = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if target_keys.contains(&key) {
            *matches.entry(key).or_default() += 1;
        }
    }
    Ok(matches)
}

fn high_resolution_name(value: &str) -> String {
    let lower = value.to_ascii_lowercase();
    let Some(stem_length) = lower.strip_suffix(".webp").map(str::len) else {
        return value.to_owned();
    };
    let stem = &value[..stem_length];
    if stem.to_ascii_lowercase().ends_with("@2x") {
        value.to_owned()
    } else {
        format!("{stem}@2x.webp")
    }
}

fn verify_materialized_replacement(
    before: &GeneralPortraitInspection,
    after: &GeneralPortraitInspection,
    target_name: &str,
    target_path: &str,
) -> Result<(), CommandError> {
    let before_project = &before.project;
    let after_project = &after.project;
    if !after_project.initialized
        || !after_project.complete
        || before_project.config_file != after_project.config_file
        || before_project.missing_assets != after_project.missing_assets
        || before_project.portraits.len() != after_project.portraits.len()
        || before.contract.files.len() != after.contract.files.len()
    {
        return Err(working_copy_error(
            "将领立绘派生工作副本改变了配置、库存边界或完整状态",
        ));
    }

    let mut target_seen = false;
    for (previous, current) in before_project
        .portraits
        .iter()
        .zip(&after_project.portraits)
    {
        if !same_portrait_identity(previous, current) {
            return Err(working_copy_error(
                "将领立绘派生工作副本改变了将领身份、文件映射或像素合同",
            ));
        }
        if previous.name == target_name {
            target_seen = true;
            if previous.resolved_file_name.as_deref() != Some(target_path) {
                return Err(working_copy_error("将领立绘替换目标与物理文件映射不一致"));
            }
        } else if previous != current {
            return Err(working_copy_error(
                "将领立绘派生工作副本修改了目标以外的立绘",
            ));
        }
    }
    if !target_seen {
        return Err(working_copy_error("将领立绘派生工作副本缺少替换目标"));
    }

    for (path, previous) in &before.contract.files {
        let current = after
            .contract
            .files
            .get(path)
            .ok_or_else(|| working_copy_error("将领立绘派生工作副本丢失受管文件"))?;
        if path == target_path {
            if previous.relative_path != current.relative_path
                || previous.pixel_width != current.pixel_width
                || previous.pixel_height != current.pixel_height
            {
                return Err(working_copy_error(
                    "将领立绘替换改变了物理路径或冻结像素尺寸",
                ));
            }
        } else if previous != current {
            return Err(working_copy_error(
                "将领立绘派生工作副本的非目标文件发生变化",
            ));
        }
    }
    Ok(())
}

fn verify_materialized_addition(
    before: &GeneralPortraitInspection,
    after: &GeneralPortraitInspection,
    target_name: &str,
    target_path: &str,
) -> Result<(), CommandError> {
    verify_addition_transition(before, after)?;
    let added = after
        .project
        .portraits
        .last()
        .ok_or_else(|| working_copy_error("新增将领立绘结果缺少新增身份"))?;
    if added.name != target_name
        || added.logical_file_name != target_path
        || added.resolved_file_name.as_deref() != Some(target_path)
        || added.asset_scale != Some(GeneralPortraitAssetScale::OneX)
        || added.logical_width
            != added
                .pixel_width
                .map(|value| value.to_string())
                .unwrap_or_default()
        || added.logical_height
            != added
                .pixel_height
                .map(|value| value.to_string())
                .unwrap_or_default()
        || added.reference_x
            != added
                .pixel_width
                .map(|value| (value / 2).to_string())
                .unwrap_or_default()
    {
        return Err(working_copy_error(
            "新增将领立绘结果与请求身份或像素合同不一致",
        ));
    }
    Ok(())
}

pub(super) fn verify_materialized_rename(
    before: &GeneralPortraitInspection,
    after: &GeneralPortraitInspection,
    current_name: &str,
    new_name: &str,
) -> Result<(), CommandError> {
    if !before.project.initialized
        || !after.project.initialized
        || !before.project.complete
        || !after.project.complete
        || before.project.portraits.len() != after.project.portraits.len()
        || before.contract.files.len() != after.contract.files.len()
    {
        return Err(working_copy_error(
            "将领立绘身份重命名改变了库存边界或完整状态",
        ));
    }
    let mut changed = 0usize;
    for (previous, current) in before.project.portraits.iter().zip(&after.project.portraits) {
        if previous.name == current_name {
            let mut expected = previous.clone();
            expected.name = new_name.into();
            if current != &expected {
                return Err(working_copy_error(
                    "将领立绘身份重命名后的目标状态不一致",
                ));
            }
            changed = changed.saturating_add(1);
        } else if previous != current {
            return Err(working_copy_error(
                "将领立绘身份重命名改变了非目标立绘",
            ));
        }
    }
    if changed != 1 {
        return Err(working_copy_error(
            "将领立绘身份重命名后的目标数量不为 1",
        ));
    }
    for (path, previous) in &before.contract.files {
        let current = after
            .contract
            .files
            .get(path)
            .ok_or_else(|| working_copy_error("将领立绘身份重命名丢失受管文件"))?;
        if path == GENERAL_PORTRAITS_CONFIG_FILE {
            if previous.relative_path != current.relative_path
                || previous.pixel_width != current.pixel_width
                || previous.pixel_height != current.pixel_height
            {
                return Err(working_copy_error(
                    "将领立绘身份重命名改变了配置文件身份边界",
                ));
            }
        } else if previous != current {
            return Err(working_copy_error(
                "将领立绘身份重命名改变了图片文件",
            ));
        }
    }
    Ok(())
}

pub(super) fn verify_history_transition(
    before: &GeneralPortraitInspection,
    after: &GeneralPortraitInspection,
) -> Result<(), CommandError> {
    if before == after {
        return Err(invalid_history_transition());
    }
    verify_replacement_transition(before, after)
        .or_else(|_| verify_addition_transition(before, after))
        .map_err(|_| invalid_history_transition())
}

fn verify_replacement_transition(
    before: &GeneralPortraitInspection,
    after: &GeneralPortraitInspection,
) -> Result<(), CommandError> {
    if !before.project.initialized
        || !after.project.initialized
        || !before.project.complete
        || !after.project.complete
        || before.project.config_file != after.project.config_file
        || before.project.missing_assets != after.project.missing_assets
        || before.project.portraits.len() != after.project.portraits.len()
        || before.contract.files.len() != after.contract.files.len()
    {
        return Err(invalid_history_transition());
    }
    let mut changed_portrait = None;
    for (previous, current) in before
        .project
        .portraits
        .iter()
        .zip(&after.project.portraits)
    {
        if !same_portrait_identity(previous, current) {
            return Err(invalid_history_transition());
        }
        if previous != current {
            if changed_portrait.is_some() {
                return Err(invalid_history_transition());
            }
            changed_portrait = Some(previous.resolved_file_name.clone());
        }
    }
    let target_path = changed_portrait
        .flatten()
        .ok_or_else(invalid_history_transition)?;
    for (path, previous) in &before.contract.files {
        let current = after
            .contract
            .files
            .get(path)
            .ok_or_else(invalid_history_transition)?;
        if path != &target_path && previous != current {
            return Err(invalid_history_transition());
        }
        if path == &target_path
            && (previous.relative_path != current.relative_path
                || previous.pixel_width != current.pixel_width
                || previous.pixel_height != current.pixel_height)
        {
            return Err(invalid_history_transition());
        }
    }
    Ok(())
}

fn verify_addition_transition(
    before: &GeneralPortraitInspection,
    after: &GeneralPortraitInspection,
) -> Result<(), CommandError> {
    if !before.project.initialized
        || !after.project.initialized
        || !before.project.complete
        || !after.project.complete
        || before.project.missing_assets != after.project.missing_assets
        || after.project.portraits.len() != before.project.portraits.len() + 1
        || before.contract.files.len() + 1 != after.contract.files.len()
    {
        return Err(invalid_history_transition());
    }
    if before.project.config_file.as_ref().map(|file| &file.path)
        != after.project.config_file.as_ref().map(|file| &file.path)
    {
        return Err(invalid_history_transition());
    }
    for (previous, current) in before
        .project
        .portraits
        .iter()
        .zip(&after.project.portraits)
    {
        if previous != current {
            return Err(invalid_history_transition());
        }
    }
    let added = after
        .project
        .portraits
        .last()
        .ok_or_else(invalid_history_transition)?;
    let target_path = added
        .resolved_file_name
        .as_deref()
        .ok_or_else(invalid_history_transition)?;
    if added.asset_scale != Some(GeneralPortraitAssetScale::OneX)
        || added.logical_file_name != target_path
        || added.logical_width
            != added
                .pixel_width
                .map(|value| value.to_string())
                .unwrap_or_default()
        || added.logical_height
            != added
                .pixel_height
                .map(|value| value.to_string())
                .unwrap_or_default()
        || added.reference_x
            != added
                .pixel_width
                .map(|value| (value / 2).to_string())
                .unwrap_or_default()
    {
        return Err(invalid_history_transition());
    }
    for (path, previous) in &before.contract.files {
        let current = after
            .contract
            .files
            .get(path)
            .ok_or_else(invalid_history_transition)?;
        if path == GENERAL_PORTRAITS_CONFIG_FILE {
            if previous.relative_path != current.relative_path
                || previous.pixel_width != current.pixel_width
                || previous.pixel_height != current.pixel_height
                || previous == current
            {
                return Err(invalid_history_transition());
            }
        } else if previous != current {
            return Err(invalid_history_transition());
        }
    }
    let added_file = after
        .contract
        .files
        .get(target_path)
        .ok_or_else(invalid_history_transition)?;
    if added_file.relative_path != target_path
        || added_file.pixel_width != added.pixel_width
        || added_file.pixel_height != added.pixel_height
    {
        return Err(invalid_history_transition());
    }
    Ok(())
}

fn invalid_history_transition() -> CommandError {
    working_copy_error("将领立绘 History 只能记录单槽替换或单身份原子新增")
}

fn same_portrait_identity(
    previous: &CanonicalGeneralPortrait,
    current: &CanonicalGeneralPortrait,
) -> bool {
    previous.name == current.name
        && previous.logical_file_name == current.logical_file_name
        && previous.logical_width == current.logical_width
        && previous.logical_height == current.logical_height
        && previous.reference_x == current.reference_x
        && previous.resolved_file_name == current.resolved_file_name
        && previous.asset_scale == current.asset_scale
        && previous.pixel_width == current.pixel_width
        && previous.pixel_height == current.pixel_height
}

fn canonical_assets_root(path: &Path) -> Result<PathBuf, CommandError> {
    fs::canonicalize(path).map_err(|error| {
        CommandError::new(
            "GENERAL_PORTRAITS_WORKING_COPY_FAILED",
            format!("无法规范化 WC2 assets 根目录：{error}"),
            true,
        )
    })
}

fn preview_error(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_MANAGED_RESOURCE_PREVIEW", message, false).field("selector")
}

fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}

fn deployment_error(message: impl Into<String>) -> CommandError {
    CommandError::new("DEPLOYMENT_VERIFICATION_FAILED", message, false)
}

fn validate_source_baseline_sha256(value: &str) -> Result<(), CommandError> {
    if value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
    {
        return Ok(());
    }
    Err(working_copy_error(
        "将领立绘发布来源基线必须是 64 位小写 SHA-256",
    ))
}

fn source_baseline_missing_error() -> CommandError {
    CommandError::new(
        "GENERAL_PORTRAIT_SOURCE_BASELINE_MISSING",
        "当前恢复会话没有将领立绘外部来源摘要；请重新打开工程后再自动部署",
        false,
    )
    .field("sourcePath")
}

fn source_drift_error(message: impl Into<String>) -> CommandError {
    CommandError::new("GENERAL_PORTRAIT_SOURCE_DRIFT", message, true).field("sourcePath")
}

fn source_collision_error(path: &str, message: impl Into<String>) -> CommandError {
    CommandError::new(
        "GENERAL_PORTRAIT_SOURCE_COLLISION",
        format!("新增将领立绘路径 {path} 冲突：{}", message.into()),
        true,
    )
    .field("path")
}

fn export_error(message: impl Into<String>) -> CommandError {
    CommandError::new("EXPORT_VERIFICATION_FAILED", message, false)
}
