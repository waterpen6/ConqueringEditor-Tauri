use std::{
    fs,
    path::{Path, PathBuf},
};

use adapters::{
    encode_battle_music_config, generate_main_menu_backgrounds, inspect_battle_music,
    inspect_external_battle_music, inspect_external_scoped_battle_music,
    inspect_main_menu_backgrounds, inspect_main_menu_backgrounds_for_checkpoint_restore,
    read_battle_music_files, read_battle_music_preview,
    read_main_menu_background_files, read_scoped_battle_music_preview,
    render_main_menu_background_preview, BattleMusicInspection, MainMenuBackgroundInspection,
    BATTLE_MUSIC_CONFIG_FILE, BATTLE_MUSIC_CUSTOM_DIRECTORY, BATTLE_MUSIC_FILES,
};
use domain::{
    BattleMusicScopeKind, BattleMusicSlot, CapabilityEntry, CapabilityStatus, CommandError,
    MainMenuBackgroundSlot, ManagedProjectResourceDescriptor, ValidationIssue,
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

pub(super) const MAIN_MENU_BACKGROUNDS_IMPORT_ID: &str = "project-main-menu-backgrounds";
pub(super) const MAIN_MENU_BACKGROUNDS_FORMAT: &str = "main-menu-backgrounds-v1";
pub(super) const BATTLE_MUSIC_IMPORT_ID: &str = "project-battle-music";
pub(super) const BATTLE_MUSIC_FORMAT: &str = "battle-music-v2";

#[derive(Debug, Clone)]
pub(super) struct ImportedMainMenuBackgrounds {
    pub(super) source_assets_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) inspection: MainMenuBackgroundInspection,
}

#[derive(Debug, Clone)]
pub(super) struct ImportedBattleMusic {
    pub(super) source_assets_root: PathBuf,
    pub(super) reset_source_path: Option<PathBuf>,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) inspection: BattleMusicInspection,
}

#[derive(Debug)]
pub(super) struct MaterializedMainMenuBackgroundEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) inspection: MainMenuBackgroundInspection,
    pub(super) changed: bool,
}

#[derive(Debug)]
pub(super) struct MaterializedBattleMusicEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) inspection: BattleMusicInspection,
    pub(super) changed: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MainMenuBackgroundPreviewSelector {
    slot: MainMenuBackgroundSlot,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GlobalBattleMusicPreviewSelector {
    slot: BattleMusicSlot,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ScopedBattleMusicPreviewSelector {
    scope_kind: BattleMusicScopeKind,
    scope_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum BattleMusicPreviewSelector {
    Global(GlobalBattleMusicPreviewSelector),
    Scoped(ScopedBattleMusicPreviewSelector),
}

pub(super) fn main_menu_background_provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: MAIN_MENU_BACKGROUNDS_IMPORT_ID,
        source_root: ManagedResourceSourceRoot::Assets,
        prepare: prepare_registered_main_menu_backgrounds,
        restore: restore_registered_main_menu_backgrounds,
    }
}

pub(super) fn battle_music_provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: BATTLE_MUSIC_IMPORT_ID,
        source_root: ManagedResourceSourceRoot::Assets,
        prepare: prepare_registered_battle_music,
        restore: restore_registered_battle_music,
    }
}

fn prepare_registered_main_menu_backgrounds(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ManagedResourcePreparation, CommandError> {
    let resource = prepare_main_menu_backgrounds(working_copy_root, assets_root, operation_id)?;
    let project = &resource.inspection.project;
    let mut warnings = Vec::new();
    if project.initialized && !project.complete {
        warnings.push(ValidationIssue::warning(
            "MAIN_MENU_BACKGROUNDS_INCOMPLETE",
            "主菜单背景仅包含部分固定尺寸；可继续修复，但导出和部署已阻断",
        ));
    }
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: "main-menu-backgrounds-v1".into(),
            status: CapabilityStatus::Supported,
            message: "支持从一张 PNG/JPEG/WebP 源图生成并复检四个 WC2 固定尺寸 WebP".into(),
        }],
        warnings,
    })
}

fn prepare_registered_battle_music(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ManagedResourcePreparation, CommandError> {
    let resource = prepare_battle_music(working_copy_root, assets_root, operation_id)?;
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: "battle-music-v2".into(),
            status: CapabilityStatus::Supported,
            message: "支持四个可独立启停的全局 MP3 音乐槽，并保留全帧扫描、历史恢复与原子部署".into(),
        }],
        warnings: Vec::new(),
    })
}

fn restore_registered_main_menu_backgrounds(
    request: ManagedResourceRestoreRequest,
) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    restore_main_menu_backgrounds(
        request.source_path,
        request.working_copy_path,
        request.saved_working_copy_path,
        request.checkpoint_verified,
    )
    .map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>)
}

fn restore_registered_battle_music(
    request: ManagedResourceRestoreRequest,
) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    restore_battle_music(
        request.source_path,
        request.working_copy_path,
        request.saved_working_copy_path,
    )
    .map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>)
}

fn prepare_main_menu_backgrounds(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ImportedMainMenuBackgrounds, CommandError> {
    let source_assets_root = canonical_assets_root(assets_root)?;
    let source = inspect_main_menu_backgrounds(&source_assets_root)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(MAIN_MENU_BACKGROUNDS_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    for state in read_main_menu_background_files(&source_assets_root, &source)? {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let copied = inspect_main_menu_backgrounds(transaction.staging_root())?;
    if copied != source {
        return Err(working_copy_error(
            "主菜单背景进入受控工作副本时库存或文件身份发生变化",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedMainMenuBackgrounds {
        source_assets_root,
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        inspection: source,
    })
}

fn prepare_battle_music(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ImportedBattleMusic, CommandError> {
    let source_assets_root = canonical_assets_root(assets_root)?;
    let source = inspect_battle_music(&source_assets_root)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(BATTLE_MUSIC_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    for state in read_battle_music_files(&source_assets_root, &source)? {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let copied = inspect_battle_music(transaction.staging_root())?;
    if copied != source {
        return Err(working_copy_error(
            "战斗音乐进入受控工作副本时库存或文件身份发生变化",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedBattleMusic {
        source_assets_root,
        reset_source_path: source.project.complete.then(|| working_copy_path.clone()),
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        inspection: source,
    })
}

fn restore_main_menu_backgrounds(
    source_assets_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
    checkpoint_verified: bool,
) -> Result<ImportedMainMenuBackgrounds, CommandError> {
    let inspect = if checkpoint_verified {
        inspect_main_menu_backgrounds_for_checkpoint_restore
    } else {
        inspect_main_menu_backgrounds
    };
    let current = inspect(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect(&saved_working_copy_path)?;
    }
    Ok(ImportedMainMenuBackgrounds {
        source_assets_root,
        working_copy_path,
        saved_working_copy_path,
        inspection: current,
    })
}

fn restore_battle_music(
    source_assets_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
) -> Result<ImportedBattleMusic, CommandError> {
    let current = inspect_battle_music(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect_battle_music(&saved_working_copy_path)?;
    }
    let reset_source_path = find_battle_music_reset_source(
        &source_assets_root,
        &working_copy_path,
    );
    Ok(ImportedBattleMusic {
        source_assets_root,
        reset_source_path,
        working_copy_path,
        saved_working_copy_path,
        inspection: current,
    })
}

pub(super) fn verify_imported_main_menu_backgrounds(
    imported: &ImportedMainMenuBackgrounds,
) -> Result<MainMenuBackgroundInspection, CommandError> {
    let actual = inspect_main_menu_backgrounds(&imported.working_copy_path)?;
    if actual != imported.inspection {
        return Err(working_copy_error(
            "主菜单背景工作副本的磁盘库存与注册状态不一致",
        ));
    }
    Ok(actual)
}

pub(super) fn verify_imported_battle_music(
    imported: &ImportedBattleMusic,
) -> Result<BattleMusicInspection, CommandError> {
    let actual = inspect_battle_music(&imported.working_copy_path)?;
    if actual != imported.inspection {
        return Err(working_copy_error(
            "战斗音乐工作副本的磁盘库存与注册状态不一致",
        ));
    }
    Ok(actual)
}

pub(super) fn materialize_main_menu_background_edit(
    working_copy_root: &Path,
    imported: &ImportedMainMenuBackgrounds,
    operation_id: &str,
    source_path: &Path,
) -> Result<MaterializedMainMenuBackgroundEdit, CommandError> {
    verify_imported_main_menu_backgrounds(imported)?;
    let generated = generate_main_menu_backgrounds(source_path)?;
    if generated.inspection == imported.inspection {
        return Ok(MaterializedMainMenuBackgroundEdit {
            working_copy_path: imported.working_copy_path.clone(),
            inspection: imported.inspection.clone(),
            changed: false,
        });
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(MAIN_MENU_BACKGROUNDS_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    for state in generated.files {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let inspected = inspect_main_menu_backgrounds(transaction.staging_root())?;
    if !inspected.project.complete || inspected != generated.inspection {
        return Err(working_copy_error(
            "主菜单背景派生工作副本与声明式四尺寸生成结果不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedMainMenuBackgroundEdit {
        working_copy_path,
        inspection: inspected,
        changed: true,
    })
}

pub(super) fn materialize_battle_music_edit(
    working_copy_root: &Path,
    imported: &ImportedBattleMusic,
    operation_id: &str,
    slot: BattleMusicSlot,
    source_path: &Path,
) -> Result<MaterializedBattleMusicEdit, CommandError> {
    verify_imported_battle_music(imported)?;
    let external = inspect_external_battle_music(source_path, slot)?;
    if imported
        .inspection
        .project
        .tracks
        .iter()
        .find(|track| track.slot == slot)
        == Some(&external.track)
    {
        return Ok(MaterializedBattleMusicEdit {
            working_copy_path: imported.working_copy_path.clone(),
            inspection: imported.inspection.clone(),
            changed: false,
        });
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(BATTLE_MUSIC_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    write_atomic(
        &transaction.staging_root().join(&external.relative_path),
        &external.bytes,
    )?;
    let inspected = inspect_battle_music(transaction.staging_root())?;
    if inspected
        .project
        .tracks
        .iter()
        .find(|track| track.slot == slot)
        != Some(&external.track)
    {
        return Err(working_copy_error(
            "战斗音乐派生工作副本与声明式槽位替换结果不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedBattleMusicEdit {
        working_copy_path,
        inspection: inspected,
        changed: true,
    })
}

pub(super) fn materialize_battle_music_removal(
    working_copy_root: &Path,
    imported: &ImportedBattleMusic,
    operation_id: &str,
    slot: Option<BattleMusicSlot>,
) -> Result<MaterializedBattleMusicEdit, CommandError> {
    verify_imported_battle_music(imported)?;
    let slots = BattleMusicSlot::ALL
        .into_iter()
        .filter(|candidate| slot.is_none_or(|requested| requested == *candidate))
        .filter(|candidate| {
            imported
                .inspection
                .project
                .tracks
                .iter()
                .any(|track| track.slot == *candidate)
        })
        .collect::<Vec<_>>();
    if slots.is_empty() {
        return Ok(MaterializedBattleMusicEdit {
            working_copy_path: imported.working_copy_path.clone(),
            inspection: imported.inspection.clone(),
            changed: false,
        });
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(BATTLE_MUSIC_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    for removed_slot in &slots {
        let path = transaction
            .staging_root()
            .join(battle_music_file_name(*removed_slot));
        fs::remove_file(&path).map_err(|error| {
            working_copy_error(format!(
                "无法关闭音乐槽 {}：{error}",
                removed_slot.asset_id()
            ))
        })?;
    }
    let inspected = inspect_battle_music(transaction.staging_root())?;
    if inspected.project.assignments != imported.inspection.project.assignments
        || inspected.project.tracks.iter().any(|track| slots.contains(&track.slot))
    {
        return Err(working_copy_error(
            "关闭全局背景音乐后的派生工作副本与声明式槽位状态不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedBattleMusicEdit {
        working_copy_path,
        inspection: inspected,
        changed: true,
    })
}

pub(super) fn materialize_battle_music_restore(
    working_copy_root: &Path,
    imported: &ImportedBattleMusic,
    operation_id: &str,
) -> Result<MaterializedBattleMusicEdit, CommandError> {
    verify_imported_battle_music(imported)?;
    let reset_source_path = imported.reset_source_path.as_deref().ok_or_else(|| {
        CommandError::new(
            "BATTLE_MUSIC_RESET_SOURCE_UNAVAILABLE",
            "当前会话没有捕获到完整的原始四首背景音乐，无法执行重置",
            false,
        )
    })?;
    let baseline = inspect_battle_music(reset_source_path)?;
    if !baseline.project.complete {
        return Err(CommandError::new(
            "BATTLE_MUSIC_RESET_SOURCE_INCOMPLETE",
            "原始背景音乐基线不完整，无法恢复四个音乐槽",
            false,
        ));
    }
    if imported.inspection.project.tracks == baseline.project.tracks {
        return Ok(MaterializedBattleMusicEdit {
            working_copy_path: imported.working_copy_path.clone(),
            inspection: imported.inspection.clone(),
            changed: false,
        });
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(BATTLE_MUSIC_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    for slot in BattleMusicSlot::ALL {
        let bytes = read_battle_music_preview(reset_source_path, &baseline, slot)?;
        write_atomic(
            &transaction.staging_root().join(battle_music_file_name(slot)),
            &bytes,
        )?;
    }
    let inspected = inspect_battle_music(transaction.staging_root())?;
    if inspected.project.tracks != baseline.project.tracks
        || inspected.project.assignments != imported.inspection.project.assignments
    {
        return Err(working_copy_error(
            "重置后的全局背景音乐与初始四首基线不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedBattleMusicEdit {
        working_copy_path,
        inspection: inspected,
        changed: true,
    })
}

pub(super) fn materialize_scoped_battle_music_edit(
    working_copy_root: &Path,
    imported: &ImportedBattleMusic,
    operation_id: &str,
    scope_kind: BattleMusicScopeKind,
    scope_id: &str,
    source_path: &Path,
) -> Result<MaterializedBattleMusicEdit, CommandError> {
    verify_imported_battle_music(imported)?;
    let external = inspect_external_scoped_battle_music(source_path, scope_kind, scope_id)?;
    if imported
        .inspection
        .project
        .assignments
        .iter()
        .find(|assignment| {
            assignment.scope_kind == scope_kind && assignment.scope_id == scope_id
        })
        == Some(&external.assignment)
    {
        return Ok(MaterializedBattleMusicEdit {
            working_copy_path: imported.working_copy_path.clone(),
            inspection: imported.inspection.clone(),
            changed: false,
        });
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(BATTLE_MUSIC_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    write_atomic(
        &transaction.staging_root().join(&external.relative_path),
        &external.bytes,
    )?;
    let mut expected_project = imported.inspection.project.clone();
    expected_project.assignments.retain(|assignment| {
        assignment.scope_kind != scope_kind || assignment.scope_id != scope_id
    });
    expected_project.assignments.push(external.assignment);
    expected_project.assignments.sort_by(|left, right| {
        (left.scope_kind, left.scope_id.as_str()).cmp(&(right.scope_kind, right.scope_id.as_str()))
    });
    expected_project.initialized = true;
    let config = encode_battle_music_config(&expected_project.assignments)?;
    write_atomic(
        &transaction.staging_root().join(BATTLE_MUSIC_CONFIG_FILE),
        &config,
    )?;
    let inspected = inspect_battle_music(transaction.staging_root())?;
    if inspected.project != expected_project {
        return Err(working_copy_error(
            "独立 BGM 派生工作副本与声明式作用域配置不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedBattleMusicEdit {
        working_copy_path,
        inspection: inspected,
        changed: true,
    })
}

pub(super) fn materialize_scoped_battle_music_removal(
    working_copy_root: &Path,
    imported: &ImportedBattleMusic,
    operation_id: &str,
    scope_kind: BattleMusicScopeKind,
    scope_id: &str,
) -> Result<MaterializedBattleMusicEdit, CommandError> {
    verify_imported_battle_music(imported)?;
    let Some(removed) = imported
        .inspection
        .project
        .assignments
        .iter()
        .find(|assignment| {
            assignment.scope_kind == scope_kind && assignment.scope_id == scope_id
        })
        .cloned()
    else {
        return Ok(MaterializedBattleMusicEdit {
            working_copy_path: imported.working_copy_path.clone(),
            inspection: imported.inspection.clone(),
            changed: false,
        });
    };
    let versions_root = working_copy_root
        .join("versions")
        .join(BATTLE_MUSIC_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    fs::remove_file(transaction.staging_root().join(&removed.path)).map_err(|error| {
        working_copy_error(format!("无法删除独立 BGM {}：{error}", removed.path))
    })?;
    let mut expected_project = imported.inspection.project.clone();
    expected_project.assignments.retain(|assignment| {
        assignment.scope_kind != scope_kind || assignment.scope_id != scope_id
    });
    if expected_project.assignments.is_empty() {
        fs::remove_file(transaction.staging_root().join(BATTLE_MUSIC_CONFIG_FILE)).map_err(
            |error| working_copy_error(format!("无法删除空的 bgmconfig.xml：{error}")),
        )?;
        let custom_directory = transaction
            .staging_root()
            .join(BATTLE_MUSIC_CUSTOM_DIRECTORY);
        if custom_directory.is_dir() {
            fs::remove_dir(&custom_directory).map_err(|error| {
                working_copy_error(format!("无法清理空的 custom_bgm 目录：{error}"))
            })?;
        }
    } else {
        let config = encode_battle_music_config(&expected_project.assignments)?;
        write_atomic(
            &transaction.staging_root().join(BATTLE_MUSIC_CONFIG_FILE),
            &config,
        )?;
    }
    expected_project.initialized =
        !expected_project.tracks.is_empty() || !expected_project.assignments.is_empty();
    let inspected = inspect_battle_music(transaction.staging_root())?;
    if inspected.project != expected_project {
        return Err(working_copy_error(
            "独立 BGM 删除后的派生工作副本与声明式配置不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedBattleMusicEdit {
        working_copy_path,
        inspection: inspected,
        changed: true,
    })
}

impl ManagedProjectResource for ImportedMainMenuBackgrounds {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        let complete = self.inspection.project.complete;
        ManagedProjectResourceDescriptor {
            resource_id: MAIN_MENU_BACKGROUNDS_IMPORT_ID.into(),
            import_id: MAIN_MENU_BACKGROUNDS_IMPORT_ID.into(),
            kind: "main-menu-backgrounds".into(),
            format: MAIN_MENU_BACKGROUNDS_FORMAT.into(),
            file_names: self.inspection.files.keys().cloned().collect(),
            exportable: complete,
            export_blocked_reason: (!complete)
                .then(|| "主菜单背景缺少必要尺寸的 PNG/WebP 图片，当前库存不完整".into()),
            export_blocked_reason_key: (!complete)
                .then(|| "interface.backgrounds.export.incomplete".into()),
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
        (self.inspection.project.initialized && !self.inspection.project.complete)
            .then(|| "主菜单背景只包含部分固定尺寸，必须重新生成四尺寸集合后才能部署".into())
    }

    fn validate(&self) -> Result<ValidationIssue, CommandError> {
        let actual = verify_imported_main_menu_backgrounds(self)?;
        Ok(if actual.project.complete {
            ValidationIssue::info(
                "MAIN_MENU_BACKGROUNDS_VALID",
                "四个主菜单 WebP 的固定尺寸、真实格式、长度与 SHA-256 已通过复检",
            )
        } else {
            ValidationIssue::warning(
                "MAIN_MENU_BACKGROUNDS_INCOMPLETE",
                "主菜单背景库存不完整，可继续修复但不能导出或部署",
            )
        })
    }

    fn image_preview_png(&self, selector: &Value) -> Result<Vec<u8>, CommandError> {
        let selector =
            serde_json::from_value::<MainMenuBackgroundPreviewSelector>(selector.clone())
                .map_err(|error| preview_error(format!("主菜单背景预览 selector 无效：{error}")))?;
        render_main_menu_background_preview(
            &self.working_copy_path,
            &self.inspection,
            selector.slot,
        )
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        read_main_menu_background_files(&self.working_copy_path, &self.inspection).map(|files| {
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
        let staged = inspect_main_menu_backgrounds(root)?;
        if staged != self.inspection {
            return Err(deployment_error(
                "部署暂存目录中的主菜单背景与受控工作副本不一致",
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
        require_complete_backgrounds(&self.inspection)?;
        let protected_roots = [
            self.working_copy_path.as_path(),
            self.source_assets_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "主菜单背景集合",
                backup_issue_code: "MAIN_MENU_BACKGROUNDS_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |root| {
                let staged = inspect_main_menu_backgrounds(root)?;
                if staged != self.inspection {
                    return Err(export_error("主菜单背景导出暂存内容与受控工作副本不一致"));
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

impl ManagedProjectResource for ImportedBattleMusic {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        ManagedProjectResourceDescriptor {
            resource_id: BATTLE_MUSIC_IMPORT_ID.into(),
            import_id: BATTLE_MUSIC_IMPORT_ID.into(),
            kind: "battle-music".into(),
            format: BATTLE_MUSIC_FORMAT.into(),
            file_names: self.inspection.files.keys().cloned().collect(),
            exportable: true,
            export_blocked_reason: None,
            export_blocked_reason_key: None,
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

    fn validate(&self) -> Result<ValidationIssue, CommandError> {
        let actual = verify_imported_battle_music(self)?;
        Ok(ValidationIssue::info(
            "BATTLE_MUSIC_VALID",
            format!(
                "{} 个已启用全局音乐槽与全部独立 BGM 的 MP3 帧结构、长度、SHA-256 和作用域配置已通过复检",
                actual.project.tracks.len()
            ),
        ))
    }

    fn audio_preview_mp3(&self, selector: &Value) -> Result<Vec<u8>, CommandError> {
        let selector = serde_json::from_value::<BattleMusicPreviewSelector>(selector.clone())
            .map_err(|error| preview_error(format!("战斗音乐预览 selector 无效：{error}")))?;
        match selector {
            BattleMusicPreviewSelector::Global(selector) => read_battle_music_preview(
                &self.working_copy_path,
                &self.inspection,
                selector.slot,
            ),
            BattleMusicPreviewSelector::Scoped(selector) => read_scoped_battle_music_preview(
                &self.working_copy_path,
                &self.inspection,
                selector.scope_kind,
                &selector.scope_id,
            ),
        }
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        read_battle_music_files(&self.working_copy_path, &self.inspection).map(|files| {
            files
                .into_iter()
                .map(|file| ManagedResourceStateFile {
                    relative_path: file.relative_path,
                    bytes: file.bytes,
                })
                .collect()
        })
    }

    fn deployment_removals(&self) -> Result<Vec<String>, CommandError> {
        let mut removals = Vec::new();
        for file in BATTLE_MUSIC_FILES {
            if self.source_assets_root.join(file).is_file()
                && !self.inspection.files.contains_key(file)
            {
                removals.push(file.to_owned());
            }
        }
        Ok(removals)
    }

    fn verify_staged(&self, root: &Path) -> Result<(), CommandError> {
        let staged = inspect_battle_music(root)?;
        if staged != self.inspection {
            return Err(deployment_error(
                "部署暂存目录中的战斗音乐与受控工作副本不一致",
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
        let protected_roots = [
            self.working_copy_path.as_path(),
            self.source_assets_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "战斗音乐集合",
                backup_issue_code: "BATTLE_MUSIC_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |root| {
                let staged = inspect_battle_music(root)?;
                if staged != self.inspection {
                    return Err(export_error("战斗音乐导出暂存内容与受控工作副本不一致"));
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

fn require_complete_backgrounds(
    inspection: &MainMenuBackgroundInspection,
) -> Result<(), CommandError> {
    if inspection.project.complete {
        Ok(())
    } else {
        Err(CommandError::new(
            "MAIN_MENU_BACKGROUNDS_INCOMPLETE",
            "主菜单背景未包含全部四个固定尺寸，拒绝有损导出",
            false,
        ))
    }
}

fn battle_music_file_name(slot: BattleMusicSlot) -> String {
    format!("{}.mp3", slot.asset_id())
}

fn find_battle_music_reset_source(
    source_assets_root: &Path,
    working_copy_path: &Path,
) -> Option<PathBuf> {
    let working_copy_root = working_copy_path.ancestors().find_map(|ancestor| {
        matches!(
            ancestor.file_name().and_then(|name| name.to_str()),
            Some("versions" | "project-resources")
        )
        .then(|| ancestor.parent())
        .flatten()
    });
    if let Some(root) = working_copy_root {
        let initial_copies = root
            .join("project-resources")
            .join(BATTLE_MUSIC_IMPORT_ID);
        if let Ok(entries) = fs::read_dir(initial_copies) {
            let mut candidates = entries.filter_map(Result::ok).collect::<Vec<_>>();
            candidates.sort_by(|left, right| {
                let left_modified = left.metadata().and_then(|metadata| metadata.modified()).ok();
                let right_modified = right.metadata().and_then(|metadata| metadata.modified()).ok();
                right_modified
                    .cmp(&left_modified)
                    .then_with(|| right.file_name().cmp(&left.file_name()))
            });
            for entry in candidates {
                let path = entry.path();
                let is_directory = entry
                    .file_type()
                    .is_ok_and(|file_type| file_type.is_dir() && !file_type.is_symlink());
                if is_directory
                    && inspect_battle_music(&path)
                        .is_ok_and(|inspection| inspection.project.complete)
                {
                    return fs::canonicalize(path).ok();
                }
            }
        }
    }

    inspect_battle_music(source_assets_root)
        .is_ok_and(|inspection| inspection.project.complete)
        .then(|| fs::canonicalize(source_assets_root).ok())
        .flatten()
}

fn canonical_assets_root(path: &Path) -> Result<PathBuf, CommandError> {
    fs::canonicalize(path).map_err(|error| {
        CommandError::new(
            "INTERFACE_ASSET_WORKING_COPY_FAILED",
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

fn export_error(message: impl Into<String>) -> CommandError {
    CommandError::new("EXPORT_VERIFICATION_FAILED", message, false)
}
