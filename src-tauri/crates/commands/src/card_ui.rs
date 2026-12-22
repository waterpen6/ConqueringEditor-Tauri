use std::{
    fs,
    path::{Path, PathBuf},
};

use adapters::{
    asset_references, card_ui_inspection_fingerprint, card_ui_title_asset_path,
    encode_card_ui_layout_files, inspect_card_ui_resource, inspect_external_card_ui_asset,
    generate_transparent_card_ui_title_background, inspect_external_card_ui_title_assets,
    inspect_generated_card_ui_title_text, materialize_original_card_ui_asset,
    read_card_ui_state_files, render_card_ui_asset_preview,
    render_card_ui_decoration_preview, render_card_ui_title_asset_preview, set_asset_reference,
    validate_card_ui_layout, CardUiInspection, CardUiPreviewDecoration, CardUiResourceContract,
};
use domain::{
    CanonicalCardDefinitionCatalog, CanonicalCardUiLayout, CanonicalCardUiProject,
    CanonicalCardUiTitle, CanonicalStringTableProject, CapabilityEntry, CapabilityStatus,
    CardDefinitionIdentity, CardUiAssetSlot, CardUiTitleLayer, CardUiTitleTextSource, CommandError,
    ManagedProjectResourceDescriptor, StringTableDevice, StringTableLocale, ValidationIssue,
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

pub(super) const CARD_UI_IMPORT_ID: &str = "project-card-ui";
pub(super) const CARD_UI_FORMAT: &str = "card-ui-v1";
pub(super) const CARD_UI_TITLE_RENDERER_IDENTITY: &str = "webview2-canvas-v1";

#[derive(Debug, Clone)]
pub(super) struct ImportedCardUi {
    pub(super) source_assets_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) source_baseline_sha256: Option<String>,
    pub(super) contract: CardUiResourceContract,
    pub(super) project: CanonicalCardUiProject,
}

#[derive(Debug, Clone)]
pub(super) enum CardUiMutation {
    ReplaceLayout(Box<CanonicalCardUiLayout>),
    PutAsset {
        slot: CardUiAssetSlot,
        source_path: PathBuf,
    },
    RemoveAsset {
        slot: CardUiAssetSlot,
    },
    PutTitleAssets {
        card_id: u8,
        background_source_path: PathBuf,
        text_source_path: PathBuf,
    },
    GenerateTitleAssets {
        card_id: u8,
        text_png_bytes: Vec<u8>,
    },
    RemoveTitleAssets {
        card_id: u8,
    },
}

#[derive(Debug)]
pub(super) struct MaterializedCardUiEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) contract: CardUiResourceContract,
    pub(super) project: CanonicalCardUiProject,
    pub(super) changed: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CardUiPreviewSelector {
    #[serde(default)]
    slot: Option<CardUiAssetSlot>,
    #[serde(default)]
    card_id: Option<u8>,
    #[serde(default)]
    layer: Option<CardUiTitleLayer>,
    #[serde(default)]
    decoration: Option<CardUiPreviewDecoration>,
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: CARD_UI_IMPORT_ID,
        source_root: ManagedResourceSourceRoot::Assets,
        prepare: prepare_registered_card_ui,
        restore: restore_registered_card_ui,
    }
}

fn prepare_registered_card_ui(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ManagedResourcePreparation, CommandError> {
    let resource = prepare_project_card_ui(working_copy_root, assets_root, operation_id)?;
    let initialized = resource.project.initialized;
    let title_pair_count = resource
        .contract
        .files
        .keys()
        .filter(|path| path.starts_with("card_custom_title_bg_"))
        .count();
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: "card-ui-working-copy".into(),
            status: CapabilityStatus::Supported,
            message: if initialized {
                format!(
                    "Card UI JSON、XML、固定槽位与 {title_pair_count} 组运行时标题资源已进入项目级受控工作副本"
                )
            } else if title_pair_count > 0 {
                format!(
                    "工程未提供 Card UI 布局，但 {title_pair_count} 组运行时标题资源已进入受控工作副本；布局保持未初始化"
                )
            } else {
                "工程未提供 Card UI 配置；编辑器提供未标脏的规范默认投影，首次真实修改后初始化"
                    .into()
            },
        }],
        warnings: Vec::new(),
    })
}

fn restore_registered_card_ui(
    request: ManagedResourceRestoreRequest,
) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    restore_project_card_ui(
        request.source_path,
        request.working_copy_path,
        request.saved_working_copy_path,
        request.source_baseline_sha256,
    )
    .map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>)
}

fn prepare_project_card_ui(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ImportedCardUi, CommandError> {
    let source_assets_root = fs::canonicalize(assets_root).map_err(|error| {
        CommandError::new(
            "CARD_UI_WORKING_COPY_FAILED",
            format!("无法规范化 Card UI 资产根目录：{error}"),
            true,
        )
    })?;
    let source = inspect_card_ui_resource(&source_assets_root)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(CARD_UI_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    for state in read_card_ui_state_files(&source_assets_root, &source.contract)? {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let copied = inspect_card_ui_resource(transaction.staging_root())?;
    if copied != source {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "Card UI 进入受控工作副本时布局、库存或文件身份发生变化",
            false,
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedCardUi {
        source_assets_root,
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        source_baseline_sha256: Some(card_ui_inspection_fingerprint(&source)),
        contract: source.contract,
        project: source.project,
    })
}

fn restore_project_card_ui(
    source_assets_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
    source_baseline_sha256: Option<String>,
) -> Result<ImportedCardUi, CommandError> {
    if let Some(source_baseline_sha256) = &source_baseline_sha256 {
        validate_source_baseline_sha256(source_baseline_sha256)?;
    }
    let current = inspect_card_ui_resource(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect_card_ui_resource(&saved_working_copy_path)?;
    }
    Ok(ImportedCardUi {
        source_assets_root,
        working_copy_path,
        saved_working_copy_path,
        source_baseline_sha256,
        contract: current.contract,
        project: current.project,
    })
}

pub(super) fn verify_imported_card_ui(
    imported: &ImportedCardUi,
) -> Result<CardUiInspection, CommandError> {
    let actual = inspect_card_ui_resource(&imported.working_copy_path)?;
    if actual.contract != imported.contract || actual.project != imported.project {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "Card UI 工作副本的磁盘合约与注册状态不一致",
            false,
        ));
    }
    Ok(actual)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn validate_card_ui_title_generation(
    card_ui: &ImportedCardUi,
    card_definitions: &CanonicalCardDefinitionCatalog,
    string_tables: Option<&CanonicalStringTableProject>,
    card_identity: &CardDefinitionIdentity,
    source: CardUiTitleTextSource,
    title_text: &str,
    style: &CanonicalCardUiTitle,
    renderer_identity: &str,
) -> Result<u8, CommandError> {
    if renderer_identity != CARD_UI_TITLE_RENDERER_IDENTITY {
        return Err(CommandError::new(
            "CARD_UI_TITLE_RENDERER_UNSUPPORTED",
            "Card UI 标题文字必须由受支持的 WebView2 Canvas 栅格器生成",
            false,
        )
        .field("rendererIdentity"));
    }
    if style != &card_ui.project.layout.title {
        return Err(CommandError::new(
            "CARD_UI_TITLE_STYLE_STALE",
            "标题栅格化期间 Card UI 标题样式已经变化，请按当前样式重新生成",
            true,
        )
        .field("style"));
    }
    if title_text.trim().is_empty()
        || title_text.chars().count() > 256
        || title_text.chars().any(char::is_control)
    {
        return Err(CommandError::new(
            "CARD_UI_TITLE_TEXT_INVALID",
            "Card UI 标题文字必须为 1 到 256 个非控制字符",
            false,
        )
        .field("titleText"));
    }

    let card_id = card_identity.id.parse::<u8>().map_err(|_| {
        CommandError::new(
            "CARD_UI_TITLE_RUNTIME_ID_INVALID",
            "所选卡片 ID 不是 0 到 127 的规范十进制运行时 ID",
            false,
        )
        .field("cardIdentity.id")
    })?;
    if card_id > 127 || card_identity.id != card_id.to_string() {
        return Err(CommandError::new(
            "CARD_UI_TITLE_RUNTIME_ID_INVALID",
            "所选卡片 ID 必须使用 0 到 127 的无前导零十进制形式",
            false,
        )
        .field("cardIdentity.id"));
    }
    let group = card_definitions
        .groups
        .iter()
        .find(|group| group.country_id == card_identity.country_id)
        .ok_or_else(|| title_source_stale("所选卡片国家组已经不存在"))?;
    let definition = group
        .definitions
        .iter()
        .find(|definition| definition.identity(&group.country_id) == *card_identity)
        .ok_or_else(|| title_source_stale("所选卡片身份已经变化或不存在"))?;
    let chinese_desktop_value = string_tables.and_then(|project| {
        project
            .documents
            .iter()
            .find(|document| {
                document.locale == StringTableLocale::Cn
                    && document.device == StringTableDevice::Desktop
            })
            .and_then(|document| {
                document
                    .entries
                    .iter()
                    .find(|entry| entry.key == definition.name)
            })
            .map(|entry| entry.value.as_str())
            .filter(|value| !value.is_empty())
    });
    let expected = match source {
        CardUiTitleTextSource::DefinitionTitle => {
            if definition.title.is_empty() {
                return Err(title_source_stale("所选卡片已经不再提供显式 title 属性"));
            }
            definition.title.as_str()
        }
        CardUiTitleTextSource::ChineseDesktopStringTable => {
            if !definition.title.is_empty() {
                return Err(title_source_stale(
                    "所选卡片现在提供显式 title，不能继续使用字符串表回退",
                ));
            }
            chinese_desktop_value.ok_or_else(|| {
                title_source_stale("中文桌面字符串表已不再提供所选卡片名称键")
            })?
        }
        CardUiTitleTextSource::DefinitionName => {
            if !definition.title.is_empty() || chinese_desktop_value.is_some() {
                return Err(title_source_stale(
                    "所选卡片现在存在更高优先级的显式标题或中文字符串值",
                ));
            }
            definition.name.as_str()
        }
    };
    if expected != title_text {
        return Err(title_source_stale(
            "卡片标题来源在栅格化期间已经变化，请重新选择并生成",
        ));
    }
    Ok(card_id)
}

fn title_source_stale(message: impl Into<String>) -> CommandError {
    CommandError::new("CARD_UI_TITLE_SOURCE_STALE", message, true).field("cardIdentity")
}

pub(super) fn materialize_card_ui_edit(
    working_copy_root: &Path,
    imported: &ImportedCardUi,
    operation_id: &str,
    mutation: CardUiMutation,
) -> Result<MaterializedCardUiEdit, CommandError> {
    verify_imported_card_ui(imported)?;
    let mut layout = imported.project.layout.clone();
    let mut asset_writes = Vec::new();
    let mut removable_assets = Vec::new();
    let mut removable_title_assets = Vec::new();
    let write_layout = match mutation {
        CardUiMutation::ReplaceLayout(next) => {
            validate_card_ui_layout(&next)?;
            if asset_references(&next) != asset_references(&layout) {
                return Err(CommandError::new(
                    "CARD_UI_ASSET_REFERENCE_LOCKED",
                    "布局命令不能修改素材路径；请通过固定素材槽位命令导入或移除图片",
                    false,
                )
                .field("layout"));
            }
            layout = *next;
            true
        }
        CardUiMutation::PutAsset { slot, source_path } => {
            let asset = inspect_external_card_ui_asset(&source_path, slot)?;
            let previous = asset_references(&layout)
                .get(&slot)
                .cloned()
                .unwrap_or_default();
            set_asset_reference(&mut layout, slot, asset.relative_path.clone());
            if !previous.is_empty() && previous != asset.relative_path {
                removable_assets.push(previous);
            }
            asset_writes.push(asset);
            true
        }
        CardUiMutation::RemoveAsset { slot } => {
            let previous = asset_references(&layout)
                .get(&slot)
                .cloned()
                .unwrap_or_default();
            if previous.is_empty() {
                return Ok(unchanged(imported));
            }
            set_asset_reference(&mut layout, slot, String::new());
            removable_assets.push(previous);
            true
        }
        CardUiMutation::PutTitleAssets {
            card_id,
            background_source_path,
            text_source_path,
        } => {
            let pair = inspect_external_card_ui_title_assets(
                &background_source_path,
                &text_source_path,
                card_id,
            )?;
            asset_writes.extend([pair.background, pair.text]);
            false
        }
        CardUiMutation::GenerateTitleAssets {
            card_id,
            text_png_bytes,
        } => {
            let text = inspect_generated_card_ui_title_text(&text_png_bytes, card_id)?;
            let background_path =
                card_ui_title_asset_path(card_id, CardUiTitleLayer::Background)?;
            if !imported.contract.files.contains_key(&background_path) {
                asset_writes.push(generate_transparent_card_ui_title_background(card_id)?);
            }
            asset_writes.push(text);
            false
        }
        CardUiMutation::RemoveTitleAssets { card_id } => {
            let paths = [
                card_ui_title_asset_path(card_id, CardUiTitleLayer::Background)?,
                card_ui_title_asset_path(card_id, CardUiTitleLayer::Text)?,
            ];
            let present = [
                imported.contract.files.contains_key(&paths[0]),
                imported.contract.files.contains_key(&paths[1]),
            ];
            if !present[0] && !present[1] {
                return Ok(unchanged(imported));
            }
            if present[0] != present[1] {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    format!("Card UI 运行时 ID {card_id} 的标题资源库存不是完整配对"),
                    false,
                ));
            }
            removable_title_assets.extend(paths);
            false
        }
    };

    if write_layout {
        for slot in [
            CardUiAssetSlot::ElementBackground,
            CardUiAssetSlot::ElementDescription,
        ] {
            let reference = asset_references(&layout)
                .get(&slot)
                .cloned()
                .unwrap_or_default();
            if reference.is_empty() {
                let asset = materialize_original_card_ui_asset(&imported.source_assets_root, slot)?;
                set_asset_reference(&mut layout, slot, asset.relative_path.clone());
                asset_writes.push(asset);
            }
        }
    }

    if (imported.project.initialized || !write_layout)
        && layout == imported.project.layout
        && asset_writes.is_empty()
        && removable_assets.is_empty()
        && removable_title_assets.is_empty()
    {
        return Ok(unchanged(imported));
    }

    let versions_root = working_copy_root.join("versions").join(CARD_UI_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    for asset in &asset_writes {
        write_atomic(
            &transaction.staging_root().join(&asset.relative_path),
            &asset.bytes,
        )?;
    }
    for path in removable_assets {
        let still_referenced = asset_references(&layout)
            .values()
            .any(|reference| reference == &path);
        if !still_referenced {
            remove_staged_asset(transaction.staging_root(), &path)?;
        }
    }
    for path in removable_title_assets {
        remove_staged_title_asset(transaction.staging_root(), &path)?;
    }
    if write_layout {
        for state in encode_card_ui_layout_files(&layout)? {
            write_atomic(
                &transaction.staging_root().join(&state.relative_path),
                &state.bytes,
            )?;
        }
    }
    let inspected = inspect_card_ui_resource(transaction.staging_root())?;
    if inspected.project.layout != layout
        || (write_layout && !inspected.project.initialized)
        || (!write_layout && inspected.project.initialized != imported.project.initialized)
    {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "Card UI 派生工作副本与声明式变更不一致",
            false,
        ));
    }
    if inspected.project == imported.project {
        return Ok(unchanged(imported));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedCardUiEdit {
        working_copy_path,
        contract: inspected.contract,
        project: inspected.project,
        changed: true,
    })
}

fn unchanged(imported: &ImportedCardUi) -> MaterializedCardUiEdit {
    MaterializedCardUiEdit {
        working_copy_path: imported.working_copy_path.clone(),
        contract: imported.contract.clone(),
        project: imported.project.clone(),
        changed: false,
    }
}

fn remove_staged_asset(root: &Path, relative_path: &str) -> Result<(), CommandError> {
    let Some(file_name) = relative_path.strip_prefix("card_ui/") else {
        return Err(CommandError::new(
            "UNSAFE_PATH",
            "Card UI 待删除素材越出 card_ui 目录",
            false,
        ));
    };
    if file_name.is_empty()
        || file_name.contains('/')
        || file_name.contains('\\')
        || file_name.contains("..")
        || file_name.contains(':')
    {
        return Err(CommandError::new(
            "UNSAFE_PATH",
            "Card UI 待删除素材路径不安全",
            false,
        ));
    }
    let path = root.join("card_ui").join(file_name);
    match fs::symlink_metadata(&path) {
        Ok(metadata) if !metadata.file_type().is_symlink() && metadata.is_file() => {
            fs::remove_file(&path).map_err(|error| {
                CommandError::new(
                    "CARD_UI_WORKING_COPY_FAILED",
                    format!("无法从派生工作副本移除旧素材：{error}"),
                    true,
                )
            })
        }
        Ok(_) => Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "Card UI 待删除素材不是普通文件",
            false,
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(CommandError::new(
            "CARD_UI_WORKING_COPY_FAILED",
            format!("无法检查 Card UI 旧素材：{error}"),
            true,
        )),
    }
}

fn remove_staged_title_asset(root: &Path, relative_path: &str) -> Result<(), CommandError> {
    if relative_path.is_empty()
        || relative_path.contains('/')
        || relative_path.contains('\\')
        || relative_path.contains("..")
        || relative_path.contains(':')
        || !(relative_path.starts_with("card_custom_title_bg_")
            || relative_path.starts_with("card_custom_title_text_"))
        || !relative_path.ends_with(".png")
    {
        return Err(CommandError::new(
            "UNSAFE_PATH",
            "Card UI 待删除标题资源路径不安全",
            false,
        ));
    }
    let path = root.join(relative_path);
    match fs::symlink_metadata(&path) {
        Ok(metadata) if !metadata.file_type().is_symlink() && metadata.is_file() => {
            fs::remove_file(&path).map_err(|error| {
                CommandError::new(
                    "CARD_UI_WORKING_COPY_FAILED",
                    format!("无法从派生工作副本移除标题资源：{error}"),
                    true,
                )
            })
        }
        Ok(_) => Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "Card UI 待删除标题资源不是普通文件",
            false,
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(CommandError::new(
            "CARD_UI_WORKING_COPY_FAILED",
            format!("无法检查 Card UI 标题资源：{error}"),
            true,
        )),
    }
}

fn has_publishable_inventory(imported: &ImportedCardUi) -> bool {
    imported.project.initialized
        || imported
            .contract
            .files
            .keys()
            .any(|path| is_title_asset_path(path))
}

fn is_title_asset_path(path: &str) -> bool {
    (path.starts_with("card_custom_title_bg_")
        || path.starts_with("card_custom_title_text_"))
        && path.ends_with(".png")
        && !path.contains('/')
        && !path.contains('\\')
}

impl ManagedProjectResource for ImportedCardUi {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        let exportable = has_publishable_inventory(self);
        ManagedProjectResourceDescriptor {
            resource_id: CARD_UI_IMPORT_ID.into(),
            import_id: CARD_UI_IMPORT_ID.into(),
            kind: "card-ui".into(),
            format: CARD_UI_FORMAT.into(),
            file_names: self.contract.file_names(),
            exportable,
            export_blocked_reason: (!exportable)
                .then(|| "Card UI 尚无可发布布局或标题资源".into()),
            export_blocked_reason_key: (!exportable)
                .then(|| "card-ui.export.uninitialized".into()),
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
        self.source_baseline_sha256 = Some(card_ui_inspection_fingerprint(&CardUiInspection {
            contract: self.contract.clone(),
            project: self.project.clone(),
        }));
    }

    fn verify_deployment_source(&self) -> Result<(), CommandError> {
        self.verified_deployment_source().map(|_| ())
    }

    fn deployment_removals(&self) -> Result<Vec<String>, CommandError> {
        let source = inspect_card_ui_resource(&self.source_assets_root).map_err(|error| {
            source_drift_error(format!(
                "无法按冻结基线复检 WC2 Card UI 来源：{}",
                error.message
            ))
        })?;
        let removals = source
            .contract
            .files
            .keys()
            .filter(|path| !self.contract.files.contains_key(*path))
            .cloned()
            .collect::<Vec<_>>();
        if removals.is_empty() {
            return Ok(removals);
        }
        self.verify_source_fingerprint(&source)?;
        Ok(removals)
    }

    fn validate(&self) -> Result<ValidationIssue, CommandError> {
        verify_imported_card_ui(self)?;
        Ok(ValidationIssue::info(
            "CARD_UI_WORKING_COPY_VALID",
            "Card UI JSON/XML、固定槽位、标题资源配对、真实图片格式与 SHA-256 已通过复检",
        ))
    }

    fn image_preview_png(&self, selector: &Value) -> Result<Vec<u8>, CommandError> {
        let selector = serde_json::from_value::<CardUiPreviewSelector>(selector.clone())
            .map_err(|error| preview_error(format!("Card UI 预览 selector 无效：{error}")))?;
        match (
            selector.slot,
            selector.card_id,
            selector.layer,
            selector.decoration,
        ) {
            (Some(slot), None, None, None) => render_card_ui_asset_preview(
                &self.working_copy_path,
                &self.source_assets_root,
                &self.contract,
                &self.project,
                slot,
            ),
            (None, Some(card_id), Some(layer), None) => render_card_ui_title_asset_preview(
                &self.working_copy_path,
                &self.contract,
                &self.project,
                card_id,
                layer,
            ),
            (None, None, None, Some(decoration)) => {
                render_card_ui_decoration_preview(&self.source_assets_root, decoration)
            }
            _ => Err(preview_error(
                "Card UI 预览必须提供 slot、decoration，或同时提供 cardId 与 layer",
            )),
        }
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        read_card_ui_state_files(&self.working_copy_path, &self.contract).map(|files| {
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
        let staged = inspect_card_ui_resource(root)?;
        if staged.contract != self.contract || staged.project != self.project {
            return Err(CommandError::new(
                "DEPLOYMENT_VERIFICATION_FAILED",
                "部署暂存目录中的 Card UI 与受控工作副本不一致",
                false,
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
        if !has_publishable_inventory(self) {
            return Err(CommandError::new(
                "CARD_UI_NOT_INITIALIZED",
                "Card UI 尚未初始化且尚无可发布标题资源，不能导出空的默认投影",
                false,
            )
            .field("importId"));
        }
        let protected_roots = [
            self.working_copy_path.as_path(),
            self.source_assets_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "Card UI 聚合",
                backup_issue_code: "CARD_UI_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |staging_root| {
                let staged = inspect_card_ui_resource(staging_root)?;
                if staged.contract != self.contract || staged.project != self.project {
                    return Err(CommandError::new(
                        "EXPORT_VERIFICATION_FAILED",
                        "Card UI 导出暂存内容与受控工作副本不一致",
                        false,
                    ));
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

fn preview_error(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_MANAGED_RESOURCE_PREVIEW", message, false).field("selector")
}

impl ImportedCardUi {
    fn verified_deployment_source(&self) -> Result<CardUiInspection, CommandError> {
        let source = inspect_card_ui_resource(&self.source_assets_root).map_err(|error| {
            source_drift_error(format!(
                "无法按冻结基线复检 WC2 Card UI 来源：{}",
                error.message
            ))
        })?;
        self.verify_source_fingerprint(&source)?;
        Ok(source)
    }

    fn verify_source_fingerprint(&self, source: &CardUiInspection) -> Result<(), CommandError> {
        let baseline = self
            .source_baseline_sha256
            .as_deref()
            .ok_or_else(source_baseline_missing_error)?;
        let actual = card_ui_inspection_fingerprint(source);
        if actual != baseline && actual != card_ui_inspection_fingerprint(&CardUiInspection {
            contract: self.contract.clone(), project: self.project.clone(),
        }) {
            return Err(source_drift_error(
                "WC2 Card UI 来源已在打开工程或上次部署后改变；请重新打开工程并显式合并修改",
            ));
        }
        Ok(())
    }
}

fn validate_source_baseline_sha256(value: &str) -> Result<(), CommandError> {
    if value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
    {
        return Ok(());
    }
    Err(CommandError::new(
        "INVALID_SESSION_SNAPSHOT",
        "Card UI 来源基线摘要不是小写 SHA-256",
        false,
    )
    .field("sourceBaselineSha256"))
}

fn source_baseline_missing_error() -> CommandError {
    CommandError::new(
        "CARD_UI_SOURCE_BASELINE_MISSING",
        "当前恢复会话没有 Card UI 外部来源摘要；请重新打开工程后再自动部署",
        false,
    )
    .field("sourcePath")
}

fn source_drift_error(message: impl Into<String>) -> CommandError {
    CommandError::new("CARD_UI_DEPLOYMENT_SOURCE_DRIFT", message, true).field("sourcePath")
}
