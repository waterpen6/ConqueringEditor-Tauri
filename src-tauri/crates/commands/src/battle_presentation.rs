use std::{
    fs,
    path::{Path, PathBuf},
};

use adapters::{
    generate_battle_global_rules_update, generate_battle_panel_cover_update,
    generate_battle_presentation_update,
    inspect_battle_presentation, read_verified_battle_presentation_files,
    render_battle_panel_cover_preview, render_source_battle_intro_board_preview,
    render_source_battle_intro_confirm_preview, render_source_battle_panel_map_preview,
    render_source_battle_panel_marker_preview, BATTLE_PANEL_COVER_HEIGHT,
    BATTLE_PANEL_COVER_WIDTH, BATTLE_PRESENTATION_FILE,
};
use domain::{
    BattlePresentationIdentity, CanonicalBattleGlobalRules, CanonicalBattlePresentation,
    CanonicalBattlePresentationProject, CapabilityEntry, CapabilityStatus, CommandError,
    ManagedProjectResourceDescriptor, ValidationIssue,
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

pub(super) const BATTLE_PRESENTATION_IMPORT_ID: &str = "project-battle-presentation";
pub(super) const BATTLE_PRESENTATION_FORMAT: &str = "battle-presentation-v1";

#[derive(Debug, Clone)]
pub(super) struct ImportedBattlePresentation {
    pub(super) source_assets_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) project: CanonicalBattlePresentationProject,
}

#[derive(Debug)]
pub(super) struct MaterializedBattlePresentationEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) project: CanonicalBattlePresentationProject,
    pub(super) changed: bool,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum BattlePresentationPreviewSelector {
    Map,
    IntroBoard,
    IntroConfirm,
    Marker {
        #[serde(rename = "markerKind")]
        marker_kind: BattlePanelMarkerKind,
        name: String,
    },
    Cover {
        identity: BattlePresentationIdentity,
    },
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
enum BattlePanelMarkerKind {
    Flag,
    Arrow,
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: BATTLE_PRESENTATION_IMPORT_ID,
        source_root: ManagedResourceSourceRoot::Assets,
        prepare: prepare_registered_battle_presentation,
        restore: restore_registered_battle_presentation,
    }
}

fn prepare_registered_battle_presentation(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ManagedResourcePreparation, CommandError> {
    let resource = prepare_battle_presentation(working_copy_root, assets_root, operation_id)?;
    let initialized = resource.project.initialized;
    let battle_count = resource.project.battles.len();
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: "battle-presentation-v1".into(),
            status: CapabilityStatus::Supported,
            message: if initialized {
                format!(
                    "battlelist.xml 的 {battle_count} 个战役条目、舞台字段、旗帜和箭头已进入受控工作副本"
                )
            } else {
                "当前工程没有 battlelist.xml；编辑器不会隐式创建战役清单".into()
            },
        }],
        warnings: Vec::new(),
    })
}

fn restore_registered_battle_presentation(
    request: ManagedResourceRestoreRequest,
) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    restore_battle_presentation(
        request.source_path,
        request.working_copy_path,
        request.saved_working_copy_path,
    )
    .map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>)
}

fn prepare_battle_presentation(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ImportedBattlePresentation, CommandError> {
    let source_assets_root = canonical_assets_root(assets_root)?;
    let source = inspect_battle_presentation(&source_assets_root)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(BATTLE_PRESENTATION_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    for (relative_path, bytes) in
        read_verified_battle_presentation_files(&source_assets_root, &source)?
    {
        write_atomic(&transaction.staging_root().join(relative_path), &bytes)?;
    }
    let copied = inspect_battle_presentation(transaction.staging_root())?;
    if copied != source {
        return Err(working_copy_error(
            "战役呈现进入受控工作副本时领域值或文件身份发生变化",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedBattlePresentation {
        source_assets_root,
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        project: source,
    })
}

fn restore_battle_presentation(
    source_assets_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
) -> Result<ImportedBattlePresentation, CommandError> {
    let project = inspect_battle_presentation(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect_battle_presentation(&saved_working_copy_path)?;
    }
    Ok(ImportedBattlePresentation {
        source_assets_root,
        working_copy_path,
        saved_working_copy_path,
        project,
    })
}

pub(super) fn verify_imported_battle_presentation(
    imported: &ImportedBattlePresentation,
) -> Result<CanonicalBattlePresentationProject, CommandError> {
    let actual = inspect_battle_presentation(&imported.working_copy_path)?;
    if actual != imported.project {
        return Err(working_copy_error(
            "战役呈现工作副本的磁盘内容与注册状态不一致",
        ));
    }
    Ok(actual)
}

pub(super) fn materialize_battle_presentation_edit(
    working_copy_root: &Path,
    imported: &ImportedBattlePresentation,
    operation_id: &str,
    battle: &CanonicalBattlePresentation,
) -> Result<MaterializedBattlePresentationEdit, CommandError> {
    let current = verify_imported_battle_presentation(imported)?;
    let generated =
        generate_battle_presentation_update(&imported.working_copy_path, &current, battle)?;
    if !generated.changed {
        return Ok(MaterializedBattlePresentationEdit {
            working_copy_path: imported.working_copy_path.clone(),
            project: generated.project,
            changed: false,
        });
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(BATTLE_PRESENTATION_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    write_atomic(
        &transaction.staging_root().join(BATTLE_PRESENTATION_FILE),
        &generated.bytes,
    )?;
    let project = inspect_battle_presentation(transaction.staging_root())?;
    if project != generated.project {
        return Err(working_copy_error(
            "战役呈现派生工作副本与局部 XML 写回结果不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedBattlePresentationEdit {
        working_copy_path,
        project,
        changed: true,
    })
}

pub(super) fn materialize_battle_global_rules_edit(
    working_copy_root: &Path,
    imported: &ImportedBattlePresentation,
    operation_id: &str,
    rules: CanonicalBattleGlobalRules,
) -> Result<MaterializedBattlePresentationEdit, CommandError> {
    let current = verify_imported_battle_presentation(imported)?;
    let generated =
        generate_battle_global_rules_update(&imported.working_copy_path, &current, rules)?;
    if !generated.changed {
        return Ok(MaterializedBattlePresentationEdit {
            working_copy_path: imported.working_copy_path.clone(),
            project: generated.project,
            changed: false,
        });
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(BATTLE_PRESENTATION_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    write_atomic(
        &transaction.staging_root().join(BATTLE_PRESENTATION_FILE),
        &generated.bytes,
    )?;
    let project = inspect_battle_presentation(transaction.staging_root())?;
    if project != generated.project {
        return Err(working_copy_error(
            "战役全局规则派生工作副本与 XML 写回结果不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedBattlePresentationEdit {
        working_copy_path,
        project,
        changed: true,
    })
}

pub(super) fn materialize_battle_panel_cover_edit(
    working_copy_root: &Path,
    imported: &ImportedBattlePresentation,
    operation_id: &str,
    identity: &BattlePresentationIdentity,
    source_path: &Path,
) -> Result<MaterializedBattlePresentationEdit, CommandError> {
    let current = verify_imported_battle_presentation(imported)?;
    let generated = generate_battle_panel_cover_update(
        &imported.working_copy_path,
        &current,
        &identity.series,
        identity.level,
        source_path,
    )?;
    if !generated.changed {
        return Ok(MaterializedBattlePresentationEdit {
            working_copy_path: imported.working_copy_path.clone(),
            project: current,
            changed: false,
        });
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(BATTLE_PRESENTATION_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    write_atomic(
        &transaction.staging_root().join(BATTLE_PRESENTATION_FILE),
        &generated.battlelist_bytes,
    )?;
    write_atomic(
        &transaction.staging_root().join(&generated.cover_path),
        &generated.cover_bytes,
    )?;
    let project = inspect_battle_presentation(transaction.staging_root())?;
    let battle = project
        .battles
        .iter()
        .find(|battle| battle.series == identity.series && battle.level == identity.level)
        .ok_or_else(|| working_copy_error("封面派生工作副本缺少目标战役"))?;
    let asset = battle
        .cover_asset
        .as_ref()
        .ok_or_else(|| working_copy_error("封面派生工作副本缺少受管封面身份"))?;
    if battle.panel_mode.as_deref() != Some("image")
        || battle.background.as_deref() != Some(generated.cover_path.as_str())
        || !asset.managed
        || !asset.available
        || asset.format.as_deref() != Some("webp")
        || asset.width != Some(BATTLE_PANEL_COVER_WIDTH)
        || asset.height != Some(BATTLE_PANEL_COVER_HEIGHT)
        || asset.byte_length != Some(generated.cover_bytes.len() as u64)
    {
        return Err(working_copy_error(
            "封面派生工作副本未通过 XML 引用、格式、尺寸与长度复检",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedBattlePresentationEdit {
        working_copy_path,
        project,
        changed: true,
    })
}

impl ManagedProjectResource for ImportedBattlePresentation {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        let initialized = self.project.initialized;
        let blocked_reason = battle_presentation_publish_blocker(&self.project);
        ManagedProjectResourceDescriptor {
            resource_id: BATTLE_PRESENTATION_IMPORT_ID.into(),
            import_id: BATTLE_PRESENTATION_IMPORT_ID.into(),
            kind: "battle-presentation".into(),
            format: BATTLE_PRESENTATION_FORMAT.into(),
            file_names: battle_presentation_file_names(&self.project),
            exportable: initialized && blocked_reason.is_none(),
            export_blocked_reason: if initialized {
                blocked_reason
            } else {
                Some("尚未载入 battlelist.xml，不能导出空战役呈现".into())
            },
            export_blocked_reason_key: (!initialized)
                .then(|| "campaign.presentation.export.uninitialized".into()),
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

    fn is_dirty(&self) -> bool {
        self.working_copy_path != self.saved_working_copy_path
    }

    fn checkpoint(&mut self) {
        self.saved_working_copy_path = self.working_copy_path.clone();
    }

    fn deployment_blocker(&self) -> Option<String> {
        battle_presentation_publish_blocker(&self.project)
    }

    fn validate(&self) -> Result<ValidationIssue, CommandError> {
        let actual = verify_imported_battle_presentation(self)?;
        Ok(
            if let Some(reason) = battle_presentation_publish_blocker(&actual) {
                ValidationIssue::error("BATTLE_PRESENTATION_ASSET_INVALID", reason)
            } else if actual.initialized {
                ValidationIssue::info(
                "BATTLE_PRESENTATION_VALID",
                format!(
                    "battlelist.xml 的 {} 个战役条目及 {} 个受管单图封面的词法、格式、尺寸、长度与 SHA-256 已通过复检",
                    actual.battles.len(),
                    battle_presentation_file_names(&actual).len().saturating_sub(1)
                ),
            )
            } else {
                ValidationIssue::info(
                    "BATTLE_PRESENTATION_UNINITIALIZED",
                    "当前工程未配置 battlelist.xml；编辑器不会用默认值伪造战役呈现",
                )
            },
        )
    }

    fn image_preview_png(&self, selector: &Value) -> Result<Vec<u8>, CommandError> {
        let selector = serde_json::from_value::<BattlePresentationPreviewSelector>(selector.clone())
            .map_err(|error| preview_error(format!("战役面板预览 selector 无效：{error}")))?;
        match selector {
            BattlePresentationPreviewSelector::Map => render_source_battle_panel_map_preview(
                &self.source_assets_root,
                "原版战役面板世界地图",
            ),
            BattlePresentationPreviewSelector::IntroBoard => {
                render_source_battle_intro_board_preview(&self.source_assets_root)
            }
            BattlePresentationPreviewSelector::IntroConfirm => {
                render_source_battle_intro_confirm_preview(&self.source_assets_root)
            }
            BattlePresentationPreviewSelector::Marker { marker_kind, name } => {
                let marker_kind = match marker_kind {
                    BattlePanelMarkerKind::Flag => "flag",
                    BattlePanelMarkerKind::Arrow => "arrow",
                };
                render_source_battle_panel_marker_preview(
                    &self.source_assets_root,
                    marker_kind,
                    &name,
                    "原版战役面板标记",
                )
            }
            BattlePresentationPreviewSelector::Cover { identity } => {
                render_battle_panel_cover_preview(
                    &self.working_copy_path,
                    &self.project,
                    &identity.series,
                    identity.level,
                )
            }
        }
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        read_verified_battle_presentation_files(&self.working_copy_path, &self.project).map(
            |files| {
                files
                    .into_iter()
                    .map(|(relative_path, bytes)| ManagedResourceStateFile {
                        relative_path,
                        bytes,
                    })
                    .collect()
            },
        )
    }

    fn verify_staged(&self, root: &Path) -> Result<(), CommandError> {
        let staged = inspect_battle_presentation(root)?;
        if staged != self.project {
            return Err(deployment_error(
                "部署暂存目录中的战役呈现与受控工作副本不一致",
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
        if !self.descriptor().exportable {
            return Err(CommandError::new(
                "EXPORT_BLOCKED",
                self.descriptor()
                    .export_blocked_reason
                    .unwrap_or_else(|| "当前战役呈现资源不完整，不能导出".into()),
                false,
            ));
        }
        let protected_roots = [
            self.working_copy_path.as_path(),
            self.source_assets_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "战役呈现",
                backup_issue_code: "BATTLE_PRESENTATION_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |root| {
                let staged = inspect_battle_presentation(root)?;
                if staged != self.project {
                    return Err(export_error("战役呈现导出暂存内容与受控工作副本不一致"));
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

fn battle_presentation_file_names(project: &CanonicalBattlePresentationProject) -> Vec<String> {
    if !project.initialized {
        return Vec::new();
    }
    let mut names = vec![BATTLE_PRESENTATION_FILE.into()];
    names.extend(
        project
            .battles
            .iter()
            .filter_map(|battle| battle.cover_asset.as_ref())
            .filter(|asset| asset.managed && asset.available)
            .map(|asset| asset.path.clone()),
    );
    names.sort_by_key(|name| name.to_ascii_lowercase());
    names.dedup_by(|left, right| left.eq_ignore_ascii_case(right));
    names
}

fn battle_presentation_publish_blocker(
    project: &CanonicalBattlePresentationProject,
) -> Option<String> {
    for battle in &project.battles {
        let Some(background) = battle.background.as_deref() else {
            continue;
        };
        let Some(asset) = battle.cover_asset.as_ref() else {
            return Some(format!(
                "战役 {} {} 的 background={background} 缺少可复检的封面资产投影",
                battle.series, battle.level
            ));
        };
        if !asset.managed {
            return Some(format!(
                "战役 {} {} 引用未受管封面 {background}；为防止不完整导出或部署，必须先转换为 battle_cover_*.webp",
                battle.series, battle.level
            ));
        }
        if !asset.available {
            return Some(format!(
                "战役 {} {} 引用的受管封面 {background} 不存在或不可读取",
                battle.series, battle.level
            ));
        }
        if asset.format.as_deref() != Some("webp")
            || asset.width != Some(BATTLE_PANEL_COVER_WIDTH)
            || asset.height != Some(BATTLE_PANEL_COVER_HEIGHT)
            || asset.sha256.is_none()
        {
            return Some(format!(
                "战役 {} {} 的受管封面 {background} 未通过 WebP、{}x{}、长度与 SHA-256 复检",
                battle.series, battle.level, BATTLE_PANEL_COVER_WIDTH, BATTLE_PANEL_COVER_HEIGHT
            ));
        }
        if asset
            .editing_blocked_reason
            .as_deref()
            .is_some_and(|reason| {
                reason
                    .split("; ")
                    .any(|part| !part.starts_with("SHARED_REFERENCE:"))
            })
        {
            return Some(format!(
                "战役 {} {} 的受管封面 {background} 存在未解决的完整性问题",
                battle.series, battle.level
            ));
        }
    }
    None
}

fn canonical_assets_root(assets_root: &Path) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(assets_root).map_err(|error| {
        CommandError::new(
            "INVALID_BATTLE_PRESENTATION",
            format!("无法读取 WC2 assets 目录：{error}"),
            true,
        )
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(CommandError::new(
            "INVALID_BATTLE_PRESENTATION",
            "WC2 assets 根必须是非符号链接目录",
            false,
        ));
    }
    fs::canonicalize(assets_root).map_err(|error| {
        CommandError::new(
            "INVALID_BATTLE_PRESENTATION",
            format!("无法规范化 WC2 assets 目录：{error}"),
            true,
        )
    })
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

fn preview_error(message: impl Into<String>) -> CommandError {
    CommandError::new("MANAGED_RESOURCE_PREVIEW_FAILED", message, false).field("selector")
}
