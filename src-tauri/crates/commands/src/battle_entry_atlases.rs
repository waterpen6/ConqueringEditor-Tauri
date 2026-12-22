use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use adapters::{
    generate_battle_entry_atlas_removal_files, generate_battle_entry_sprite_edit_files,
    generate_battle_entry_title_raster_files,
    inspect_battle_entry_atlases, read_battle_entry_atlas_files,
    render_battle_entry_sprite_preview, BattleEntryAtlasInspection,
};
use domain::{
    BattleEntryAtlasKind, BattleEntryTitleLocale, BattlePresentationIdentity, CapabilityEntry,
    BattleEntryTitleTextSource, CanonicalBattleEntrySprite, CanonicalBattlePresentationProject,
    CapabilityStatus, CommandError, ManagedProjectResourceDescriptor, ValidationIssue,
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

pub(super) const BATTLE_ENTRY_ATLASES_IMPORT_ID: &str = "project-battle-entry-atlases";
pub(super) const BATTLE_ENTRY_ATLASES_FORMAT: &str = "battle-entry-atlases-v1";
pub(super) const BATTLE_ENTRY_TITLE_RENDERER_IDENTITY: &str = "webview2-canvas-v1";

#[derive(Debug, Clone)]
pub(super) struct ImportedBattleEntryAtlases {
    pub(super) source_assets_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) inspection: BattleEntryAtlasInspection,
}

#[derive(Debug)]
pub(super) struct MaterializedBattleEntryAtlasEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) inspection: BattleEntryAtlasInspection,
    pub(super) changed: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BattleEntryAtlasPreviewSelector {
    identity: BattlePresentationIdentity,
    kind: BattleEntryAtlasKind,
    #[serde(default)]
    locale: Option<BattleEntryTitleLocale>,
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: BATTLE_ENTRY_ATLASES_IMPORT_ID,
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
            "BATTLE_ENTRY_ATLASES_INCOMPLETE",
            "战役入口按钮与六种语言标题 Atlas 库存不完整；替换、导出和部署已阻断",
        ));
    }
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: BATTLE_ENTRY_ATLASES_FORMAT.into(),
            status: CapabilityStatus::Supported,
            message: "支持按 XML 实际精灵几何替换按钮和六种语言标题，保留按钮 Alpha 轮廓并复检共享纹理非目标像素".into(),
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
    )
    .map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>)
}

fn prepare(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ImportedBattleEntryAtlases, CommandError> {
    let source_assets_root = canonical_assets_root(assets_root)?;
    let source = inspect_battle_entry_atlases(&source_assets_root)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(BATTLE_ENTRY_ATLASES_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    for state in read_battle_entry_atlas_files(&source_assets_root, &source)? {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let copied = inspect_battle_entry_atlases(transaction.staging_root())?;
    if copied != source {
        return Err(working_copy_error(
            "战役入口 Atlas 进入受控工作副本时库存或文件身份发生变化",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedBattleEntryAtlases {
        source_assets_root,
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        inspection: source,
    })
}

fn restore(
    source_assets_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
) -> Result<ImportedBattleEntryAtlases, CommandError> {
    let inspection = inspect_battle_entry_atlases(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect_battle_entry_atlases(&saved_working_copy_path)?;
    }
    Ok(ImportedBattleEntryAtlases {
        source_assets_root,
        working_copy_path,
        saved_working_copy_path,
        inspection,
    })
}

pub(super) fn verify_imported(
    imported: &ImportedBattleEntryAtlases,
) -> Result<BattleEntryAtlasInspection, CommandError> {
    let actual = inspect_battle_entry_atlases(&imported.working_copy_path)?;
    if actual != imported.inspection {
        return Err(working_copy_error(
            "战役入口 Atlas 工作副本的磁盘内容与注册状态不一致",
        ));
    }
    Ok(actual)
}

pub(super) fn materialize_button_edit(
    working_copy_root: &Path,
    imported: &ImportedBattleEntryAtlases,
    operation_id: &str,
    identity: &BattlePresentationIdentity,
    source_path: &Path,
) -> Result<MaterializedBattleEntryAtlasEdit, CommandError> {
    materialize_edit(
        working_copy_root,
        imported,
        operation_id,
        identity,
        None,
        source_path,
    )
}

pub(super) fn materialize_title_edit(
    working_copy_root: &Path,
    imported: &ImportedBattleEntryAtlases,
    operation_id: &str,
    identity: &BattlePresentationIdentity,
    locale: BattleEntryTitleLocale,
    source_path: &Path,
) -> Result<MaterializedBattleEntryAtlasEdit, CommandError> {
    materialize_edit(
        working_copy_root,
        imported,
        operation_id,
        identity,
        Some(locale),
        source_path,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn validate_generated_title_request(
    presentation: &CanonicalBattlePresentationProject,
    atlases: &BattleEntryAtlasInspection,
    identity: &BattlePresentationIdentity,
    locale: BattleEntryTitleLocale,
    source: BattleEntryTitleTextSource,
    title_text: &str,
    expected_sprite: &CanonicalBattleEntrySprite,
    template_sprite: &CanonicalBattleEntrySprite,
    renderer_identity: &str,
) -> Result<(), CommandError> {
    if renderer_identity != BATTLE_ENTRY_TITLE_RENDERER_IDENTITY {
        return Err(CommandError::new(
            "UNSUPPORTED_BATTLE_ENTRY_TITLE_RENDERER",
            "战役入口标题只能使用已锁定的 WebView2 Canvas v1 渲染器",
            false,
        )
        .field("rendererIdentity"));
    }
    let mut matching = presentation
        .battles
        .iter()
        .filter(|battle| battle.series == identity.series && battle.level == identity.level);
    let battle = matching.next().ok_or_else(|| {
        CommandError::new(
            "BATTLE_PRESENTATION_NOT_FOUND",
            "当前 battlelist.xml 中不存在标题生成所引用的战役",
            false,
        )
        .field("identity")
    })?;
    if matching.next().is_some() {
        return Err(CommandError::new(
            "AMBIGUOUS_BATTLE_PRESENTATION",
            "当前 battlelist.xml 对同一战役身份包含重复条目",
            false,
        )
        .field("identity"));
    }
    let explicit_title = battle
        .title
        .as_deref()
        .map(trim_ecmascript_whitespace)
        .filter(|value| !value.is_empty());
    let (expected_source, expected_text) = if let Some(value) = explicit_title {
        (BattleEntryTitleTextSource::PresentationTitle, value)
    } else {
        (
            BattleEntryTitleTextSource::PresentationName,
            trim_ecmascript_whitespace(&battle.name),
        )
    };
    if source != expected_source || title_text != expected_text {
        return Err(CommandError::new(
            "STALE_BATTLE_ENTRY_TITLE_SOURCE",
            "标题文本或来源与当前 battlelist.xml 不一致",
            false,
        )
        .field("titleText"));
    }
    if title_text.is_empty()
        || title_text.chars().count() > 256
        || title_text.chars().any(char::is_control)
    {
        return Err(CommandError::new(
            "INVALID_BATTLE_ENTRY_TITLE_TEXT",
            "标题文本必须为 1 到 256 个无控制字符的可见字符",
            false,
        )
        .field("titleText"));
    }
    let current_target = atlases.project.sprites.iter().find(|sprite| {
        sprite.identity == *identity
            && sprite.kind == BattleEntryAtlasKind::Title
            && sprite.locale == Some(locale)
    });
    if current_target != Some(expected_sprite) {
        return Err(CommandError::new(
            "STALE_BATTLE_ENTRY_TITLE_TARGET",
            "标题生成所基于的目标精灵已经失效",
            false,
        )
        .field("expectedSprite"));
    }
    let template_identity = BattlePresentationIdentity::new("axis", 1);
    let current_template = atlases.project.sprites.iter().find(|sprite| {
        sprite.identity == template_identity
            && sprite.kind == BattleEntryAtlasKind::Title
            && sprite.locale == Some(locale)
    });
    if current_template != Some(template_sprite) {
        return Err(CommandError::new(
            "STALE_BATTLE_ENTRY_TITLE_TEMPLATE",
            "标题宽度计算所基于的 axis_01 模板已经失效",
            false,
        )
        .field("templateSprite"));
    }
    Ok(())
}

fn trim_ecmascript_whitespace(value: &str) -> &str {
    value.trim_matches(is_ecmascript_whitespace)
}

fn is_ecmascript_whitespace(character: char) -> bool {
    matches!(
        character,
        '\u{0009}'
            | '\u{000A}'
            | '\u{000B}'
            | '\u{000C}'
            | '\u{000D}'
            | '\u{0020}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
            | '\u{FEFF}'
    )
}

pub(super) fn materialize_generated_title_edit(
    working_copy_root: &Path,
    imported: &ImportedBattleEntryAtlases,
    operation_id: &str,
    identity: &BattlePresentationIdentity,
    locale: BattleEntryTitleLocale,
    expected_sprite: &CanonicalBattleEntrySprite,
    png_bytes: &[u8],
) -> Result<MaterializedBattleEntryAtlasEdit, CommandError> {
    let before = verify_imported(imported)?;
    let generated = generate_battle_entry_title_raster_files(
        png_bytes,
        identity,
        locale,
        expected_sprite,
        &imported.working_copy_path,
        &before,
    )?;
    if generated.is_empty() || generated.len() > 2 {
        return Err(working_copy_error(
            "标题生成没有形成受控的纹理或 XML + 纹理文件集合",
        ));
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(BATTLE_ENTRY_ATLASES_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    for file in generated {
        write_atomic(
            &transaction.staging_root().join(&file.relative_path),
            &file.bytes,
        )?;
    }
    let inspected = inspect_battle_entry_atlases(transaction.staging_root())?;
    if !inspected.project.complete {
        return Err(working_copy_error(
            "标题生成后的战役入口 Atlas 未形成完整聚合",
        ));
    }
    if inspected == before {
        return Ok(MaterializedBattleEntryAtlasEdit {
            working_copy_path: imported.working_copy_path.clone(),
            inspection: inspected,
            changed: false,
        });
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedBattleEntryAtlasEdit {
        working_copy_path,
        inspection: inspected,
        changed: true,
    })
}

pub(super) fn materialize_orphan_removal(
    working_copy_root: &Path,
    imported: &ImportedBattleEntryAtlases,
    operation_id: &str,
    identity: &BattlePresentationIdentity,
) -> Result<MaterializedBattleEntryAtlasEdit, CommandError> {
    let before = verify_imported(imported)?;
    if before.project.source_extensions_present
        || before
            .project
            .atlases
            .iter()
            .any(|atlas| atlas.source_extensions_present)
    {
        return Err(CommandError::new(
            "BATTLE_ENTRY_ORPHAN_EXTENSIONS_PRESENT",
            "战役入口 Atlas 包含未知扩展，无法证明孤立精灵没有扩展引用",
            false,
        )
        .localized("campaign.entry-atlases.error.cleanup-extensions"));
    }
    let target_sprites = before
        .project
        .sprites
        .iter()
        .filter(|sprite| sprite.identity == *identity)
        .collect::<Vec<_>>();
    let exact_target_set = target_sprites.len() == 7
        && target_sprites
            .iter()
            .filter(|sprite| {
                sprite.kind == BattleEntryAtlasKind::Button && sprite.locale.is_none()
            })
            .count()
            == 1
        && BattleEntryTitleLocale::ALL.into_iter().all(|locale| {
            target_sprites
                .iter()
                .filter(|sprite| {
                    sprite.kind == BattleEntryAtlasKind::Title && sprite.locale == Some(locale)
                })
                .count()
                == 1
        });
    if !exact_target_set {
        return Err(CommandError::new(
            "BATTLE_ENTRY_SPRITE_SET_INCOMPLETE",
            "孤立战役入口必须恰好包含一个按钮和六种语言标题精灵",
            false,
        )
        .localized("campaign.entry-atlases.error.cleanup-incomplete")
        .field("identity"));
    }
    let generated = generate_battle_entry_atlas_removal_files(
        identity,
        &imported.working_copy_path,
        &before,
    )?;
    let generated_paths = generated
        .iter()
        .map(|file| file.relative_path.as_str())
        .collect::<BTreeSet<_>>();
    let expected_paths = before.files
        .values()
        .map(|file| file.relative_path.as_str())
        .collect::<BTreeSet<_>>();
    if generated.len() != before.files.len() || generated_paths != expected_paths {
        return Err(working_copy_error(
            "孤立战役入口清理没有生成协议规定的 14 文件路径集合",
        )
        .localized("campaign.entry-atlases.error.cleanup-atlas-verification"));
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(BATTLE_ENTRY_ATLASES_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    for file in generated {
        write_atomic(
            &transaction.staging_root().join(&file.relative_path),
            &file.bytes,
        )?;
    }
    let after = inspect_battle_entry_atlases(transaction.staging_root())?;
    if !after.project.complete {
        return Err(working_copy_error(
            "孤立战役入口清理后的 Atlas 未形成完整聚合",
        )
        .localized("campaign.entry-atlases.error.cleanup-atlas-verification"));
    }
    let expected_sprites = before
        .project
        .sprites
        .iter()
        .filter(|sprite| sprite.identity != *identity)
        .cloned()
        .collect::<Vec<_>>();
    let file_paths_unchanged = after.files.keys().eq(before.files.keys())
        && after
            .project
            .files
            .iter()
            .map(|file| &file.path)
            .eq(before.project.files.iter().map(|file| &file.path));
    let atlas_layout_unchanged = after.project.atlases.len() == before.project.atlases.len()
        && after
            .project
            .atlases
            .iter()
            .zip(&before.project.atlases)
            .all(|(after_atlas, before_atlas)| {
                after_atlas.kind == before_atlas.kind
                    && after_atlas.locale == before_atlas.locale
                    && after_atlas.xml_path == before_atlas.xml_path
                    && after_atlas.texture_path == before_atlas.texture_path
                    && after_atlas.texture_format == before_atlas.texture_format
                    && after_atlas.texture_width == before_atlas.texture_width
                    && after_atlas.texture_height == before_atlas.texture_height
                    && after_atlas.source_extensions_present
                        == before_atlas.source_extensions_present
            });
    if after.project.sprites != expected_sprites
        || before.project.sprites.len().checked_sub(after.project.sprites.len()) != Some(7)
        || !file_paths_unchanged
        || !atlas_layout_unchanged
        || after.project.files.len() != before.project.files.len()
        || after.project.missing_paths != before.project.missing_paths
        || after.project.source_extensions_present
    {
        return Err(working_copy_error(
            "孤立战役入口清理后的规范投影不等于精确七精灵减量",
        )
        .localized("campaign.entry-atlases.error.cleanup-atlas-verification"));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedBattleEntryAtlasEdit {
        working_copy_path,
        inspection: after,
        changed: true,
    })
}

fn materialize_edit(
    working_copy_root: &Path,
    imported: &ImportedBattleEntryAtlases,
    operation_id: &str,
    identity: &BattlePresentationIdentity,
    locale: Option<BattleEntryTitleLocale>,
    source_path: &Path,
) -> Result<MaterializedBattleEntryAtlasEdit, CommandError> {
    verify_imported(imported)?;
    let generated = generate_battle_entry_sprite_edit_files(
        source_path,
        identity,
        if locale.is_some() { BattleEntryAtlasKind::Title } else { BattleEntryAtlasKind::Button },
        locale,
        &imported.working_copy_path,
        &imported.inspection,
    )?;
    let versions_root = working_copy_root
        .join("versions")
        .join(BATTLE_ENTRY_ATLASES_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    for file in generated {
        write_atomic(&transaction.staging_root().join(&file.relative_path), &file.bytes)?;
    }
    let inspected = inspect_battle_entry_atlases(transaction.staging_root())?;
    if !inspected.project.complete {
        return Err(working_copy_error(
            "战役入口 Atlas 派生工作副本未形成完整聚合",
        ));
    }
    if inspected == imported.inspection {
        return Ok(MaterializedBattleEntryAtlasEdit {
            working_copy_path: imported.working_copy_path.clone(),
            inspection: inspected,
            changed: false,
        });
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedBattleEntryAtlasEdit {
        working_copy_path,
        inspection: inspected,
        changed: true,
    })
}

impl ManagedProjectResource for ImportedBattleEntryAtlases {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        let complete = self.inspection.project.complete;
        ManagedProjectResourceDescriptor {
            resource_id: BATTLE_ENTRY_ATLASES_IMPORT_ID.into(),
            import_id: BATTLE_ENTRY_ATLASES_IMPORT_ID.into(),
            kind: "battle-entry-atlases".into(),
            format: BATTLE_ENTRY_ATLASES_FORMAT.into(),
            file_names: self.inspection.files
                .values()
                .map(|file| file.relative_path.clone())
                .collect(),
            exportable: complete,
            export_blocked_reason: (!complete)
                .then(|| "战役入口 Atlas 必须完整包含七份 XML 和对应纹理".into()),
            export_blocked_reason_key: (!complete)
                .then(|| "campaign.entry-atlases.export.incomplete".into()),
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
            .then(|| "战役入口 Atlas 库存不完整，必须恢复七份 XML 与对应纹理后才能部署".into())
    }

    fn validate(&self) -> Result<ValidationIssue, CommandError> {
        let actual = verify_imported(self)?;
        Ok(if actual.project.complete {
            ValidationIssue::info(
                "BATTLE_ENTRY_ATLASES_VALID",
                "战役入口七份 XML、纹理格式、精灵边界、重叠关系与 SHA-256 已通过复检",
            )
        } else if actual.project.initialized {
            ValidationIssue::warning(
                "BATTLE_ENTRY_ATLASES_INCOMPLETE",
                "战役入口 Atlas 库存不完整，不能替换、导出或部署",
            )
        } else {
            ValidationIssue::info(
                "BATTLE_ENTRY_ATLASES_UNINITIALIZED",
                "当前工程没有战役入口 Atlas；编辑器不会猜测生成共享资源",
            )
        })
    }

    fn image_preview_png(&self, selector: &Value) -> Result<Vec<u8>, CommandError> {
        let selector = serde_json::from_value::<BattleEntryAtlasPreviewSelector>(selector.clone())
            .map_err(|error| preview_error(format!("战役入口预览 selector 无效：{error}")))?;
        if (selector.kind == BattleEntryAtlasKind::Button && selector.locale.is_some())
            || (selector.kind == BattleEntryAtlasKind::Title && selector.locale.is_none())
        {
            return Err(preview_error(
                "按钮预览不能携带 locale，标题预览必须携带 locale",
            ));
        }
        render_battle_entry_sprite_preview(
            &self.working_copy_path,
            &self.inspection,
            &selector.identity,
            selector.kind,
            selector.locale,
        )
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        read_battle_entry_atlas_files(&self.working_copy_path, &self.inspection).map(|files| {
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
        let staged = inspect_battle_entry_atlases(root)?;
        if staged != self.inspection {
            return Err(deployment_error(
                "部署暂存目录中的战役入口 Atlas 与受控工作副本不一致",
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
                "BATTLE_ENTRY_ATLASES_INCOMPLETE",
                "战役入口 Atlas 库存不完整，拒绝有损导出",
                false,
            ));
        }
        let protected_roots = [
            self.working_copy_path.as_path(),
            self.source_assets_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "战役入口 Atlas",
                backup_issue_code: "BATTLE_ENTRY_ATLASES_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |root| {
                let staged = inspect_battle_entry_atlases(root)?;
                if staged != self.inspection {
                    return Err(export_error(
                        "战役入口 Atlas 导出暂存内容与受控工作副本不一致",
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

fn canonical_assets_root(path: &Path) -> Result<PathBuf, CommandError> {
    fs::canonicalize(path).map_err(|error| {
        CommandError::new(
            "BATTLE_ENTRY_ATLAS_WORKING_COPY_FAILED",
            format!("无法规范化 WC2 assets 根目录：{error}"),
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
    CommandError::new("INVALID_MANAGED_RESOURCE_PREVIEW", message, false).field("selector")
}

#[cfg(test)]
mod legacy_texture_tests {
    use super::*;

    #[test]
    fn alternate_texture_inventory_survives_export_restore_and_removal() {
        let root = tempfile::tempdir().unwrap();
        let assets = root.path().join("assets");
        fs::create_dir(&assets).unwrap();
        for (index, xml) in adapters::BATTLE_ENTRY_ATLAS_XML_FILES.into_iter().enumerate() {
            let texture = xml.replace(".xml", if index == 0 { ".png" } else { ".webp" });
            let prefix = if index == 0 { "button" } else { "text" };
            fs::write(assets.join(xml), format!(
                "<Texture name=\"{texture}\"/><Images><Image name=\"{prefix}_axis_01.png\" x=\"0\" y=\"0\" w=\"2\" h=\"2\"/><Image name=\"{prefix}_axis_02.png\" x=\"2\" y=\"0\" w=\"2\" h=\"2\"/></Images>"
            )).unwrap();
            image::RgbaImage::from_pixel(4, 2, image::Rgba([50, 100, 150, 255]))
                .save(assets.join(texture)).unwrap();
        }
        let working = root.path().join("working");
        let imported = prepare(&working, &assets, "prepare").unwrap();
        assert!(imported.inspection.project.complete);
        let states = imported.state_files().unwrap();
        let actual = states.iter().map(|file| file.relative_path.clone()).collect::<BTreeSet<_>>();
        assert_eq!(imported.descriptor().file_names.into_iter().collect::<BTreeSet<_>>(), actual);
        assert!(actual.contains("selbattle_hd.png"));
        assert!(!actual.contains("selbattle_hd.webp"));
        let exported = root.path().join("exported");
        fs::create_dir(&exported).unwrap();
        imported.export(&exported, &root.path().join("transactions"), "export").unwrap();
        assert_eq!(inspect_battle_entry_atlases(&exported).unwrap(), imported.inspection);
        let restored = restore(assets, imported.working_copy_path.clone(), imported.working_copy_path.clone()).unwrap();
        let edited = materialize_orphan_removal(&working, &restored, "remove", &BattlePresentationIdentity::new("axis", 2)).unwrap();
        assert!(edited.changed);
        assert_eq!(edited.inspection.project.sprites.len(), 7);
        assert!(edited.inspection.files.keys().eq(imported.inspection.files.keys()));
        fs::write(imported.working_copy_path.join("selbattle_hd.png"), b"damaged").unwrap();
        assert!(imported.state_files().is_err());
    }
}
