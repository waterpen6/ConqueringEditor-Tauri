use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use adapters::{
    canonical_country_visual_project, country_visual_resources_present,
    encode_country_visual_aliases, encode_country_visual_animation_clones,
    generate_country_visual_sprite_removal, generate_country_visual_sprite_update,
    inspect_country_visual_resources, inspect_country_visual_resources_for_checkpoint_restore,
    read_country_visual_state_files, render_card_visual_composition_preview,
    render_complete_card_visual_preview, render_country_visual_sprite_preview,
    CountryVisualAliasMutation, CountryVisualAnimationCloneMutation,
    CountryVisualResourceContract, CountryVisualSpriteMutation, CountryVisualSpriteRemoval,
    CountryVisualStateFile,
};
use domain::{
    CanonicalCountryVisualProject, CapabilityEntry, CapabilityStatus, CommandError,
    ManagedProjectResourceDescriptor, ValidationIssue,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use storage::{prepare_derived_working_copy, prepare_working_copy, write_atomic};

use crate::managed_resources::{
    export_managed_directory, ManagedDirectoryExportRequest, ManagedProjectResource,
    ManagedResourceExportReceipt, ManagedResourcePreparation, ManagedResourceProviderRegistration,
    ManagedResourceRestoreRequest, ManagedResourceSessionState, ManagedResourceSourceRoot,
    ManagedResourceStateFile,
};

pub(super) const COUNTRY_VISUALS_IMPORT_ID: &str = "project-country-visuals";
pub(super) const COUNTRY_VISUALS_FORMAT: &str = "country-visuals-v1";

#[derive(Debug, Clone)]
pub(super) struct ImportedCountryVisuals {
    pub(super) source_assets_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) contract: CountryVisualResourceContract,
}

#[derive(Debug, Clone)]
pub(super) struct RelatedCountryVisualEdit {
    pub(super) before_working_copy_path: PathBuf,
    pub(super) after_working_copy_path: PathBuf,
    pub(super) before_contract: CountryVisualResourceContract,
    pub(super) after_contract: CountryVisualResourceContract,
    pub(super) before_project: CanonicalCountryVisualProject,
    pub(super) after_project: CanonicalCountryVisualProject,
}

#[derive(Debug, Clone)]
pub(super) struct MaterializedCountryVisualEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) contract: CountryVisualResourceContract,
    pub(super) changed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct CountryVisualSpriteIdentity {
    pub(super) descriptor_file: String,
    pub(super) sprite_name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CountryVisualPreviewSelector {
    descriptor_file: String,
    sprite_name: String,
    #[serde(default)]
    inner_sprite_name: Option<String>,
    #[serde(default)]
    card_type: Option<String>,
    #[serde(default)]
    complete_card: bool,
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: COUNTRY_VISUALS_IMPORT_ID,
        source_root: ManagedResourceSourceRoot::Assets,
        prepare: prepare_registered_country_visuals,
        restore: restore_registered_country_visuals,
    }
}

fn restore_registered_country_visuals(
    request: ManagedResourceRestoreRequest,
) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    restore_project_country_visuals(
        request.source_path,
        request.working_copy_path,
        request.saved_working_copy_path,
        request.checkpoint_verified,
    )
    .map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>)
}

pub(super) fn restore_project_country_visuals(
    source_assets_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
    checkpoint_verified: bool,
) -> Result<ImportedCountryVisuals, CommandError> {
    let inspect = if checkpoint_verified {
        inspect_country_visual_resources_for_checkpoint_restore
    } else {
        inspect_country_visual_resources
    };
    let contract = inspect(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect(&saved_working_copy_path)?;
    }
    Ok(ImportedCountryVisuals {
        source_assets_root,
        working_copy_path,
        saved_working_copy_path,
        contract,
    })
}

fn prepare_registered_country_visuals(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ManagedResourcePreparation, CommandError> {
    let resource =
        match prepare_project_country_visuals(working_copy_root, assets_root, operation_id) {
            Ok(resource) => resource,
            Err(error) if is_source_country_visual_compatibility_error(&error) => {
                let message = format!(
                    "工程国家视觉资源不完整或不兼容，国家视觉编辑保持阻断：{}",
                    error.message
                );
                return Ok(ManagedResourcePreparation {
                    resource: None,
                    capabilities: vec![CapabilityEntry {
                        capability: "country-visual-working-copy".into(),
                        status: CapabilityStatus::Blocked,
                        message: message.clone(),
                    }],
                    warnings: vec![ValidationIssue::warning(
                        "COUNTRY_VISUAL_WORKING_COPY_INVALID",
                        message,
                    )],
                });
            }
            Err(error) => return Err(error),
        };
    let compatibility_warnings = resource
        .as_ref()
        .map(|resource| resource.contract.compatibility_warnings.clone())
        .unwrap_or_default();
    let available = resource.is_some();
    let mut warnings = (!available)
        .then(|| {
            ValidationIssue::warning(
                "COUNTRY_VISUAL_WORKING_COPY_UNAVAILABLE",
                "工程未提供国家核心 Atlas 与纹理；国家视觉编辑、导出和部署保持阻断",
            )
        })
        .into_iter()
        .collect::<Vec<_>>();
    warnings.extend(compatibility_warnings.iter().map(|message| {
        ValidationIssue::warning("COUNTRY_VISUAL_SOURCE_COMPATIBILITY_REPAIRED", message.clone())
    }));
    Ok(ManagedResourcePreparation {
        resource: resource.map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>),
        capabilities: vec![CapabilityEntry {
            capability: "country-visual-working-copy".into(),
            status: if available {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Blocked
            },
            message: if available && compatibility_warnings.is_empty() {
                "国家核心 Atlas、纹理与独立兵种动画已作为项目级聚合进入受控工作副本".into()
            } else if available {
                format!(
                    "国家视觉资源已进入受控工作副本，并按原版运行时语义兼容处理 {} 项来源问题",
                    compatibility_warnings.len()
                )
            } else {
                "工程未提供完整国家核心 Atlas 与纹理，国家视觉编辑保持阻断".into()
            },
        }],
        warnings,
    })
}

fn is_source_country_visual_compatibility_error(error: &CommandError) -> bool {
    matches!(
        error.code.as_str(),
        "INCOMPLETE_COUNTRY_VISUALS" | "INVALID_COUNTRY_VISUAL_RESOURCE"
    )
}

fn prepare_project_country_visuals(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<Option<ImportedCountryVisuals>, CommandError> {
    if !country_visual_resources_present(assets_root)? {
        return Ok(None);
    }

    let source_assets_root = fs::canonicalize(assets_root).map_err(|error| {
        CommandError::new(
            "COUNTRY_VISUAL_WORKING_COPY_FAILED",
            format!("无法规范化国家视觉资产目录：{error}"),
            true,
        )
    })?;
    let source_contract = inspect_country_visual_resources(&source_assets_root)?;
    let states = read_country_visual_state_files(&source_assets_root, &source_contract)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(COUNTRY_VISUALS_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    for state in states {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let copied_contract = inspect_country_visual_resources(transaction.staging_root())?;
    if copied_contract != source_contract {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家视觉资源进入受控工作副本时文件身份或 Atlas 合约发生变化",
            false,
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(Some(ImportedCountryVisuals {
        source_assets_root,
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        contract: source_contract,
    }))
}

impl ManagedProjectResource for ImportedCountryVisuals {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        ManagedProjectResourceDescriptor {
            resource_id: COUNTRY_VISUALS_IMPORT_ID.into(),
            import_id: COUNTRY_VISUALS_IMPORT_ID.into(),
            kind: "country-visuals".into(),
            format: COUNTRY_VISUALS_FORMAT.into(),
            file_names: self.contract.file_names(),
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
        verify_imported_country_visuals(self)?;
        Ok(ValidationIssue::info(
            "COUNTRY_VISUAL_WORKING_COPY_VALID",
            "国家视觉聚合已通过库存、SHA-256、真实图片格式、Atlas 边界与动画三件套复检",
        ))
    }

    fn image_preview_png(&self, selector: &Value) -> Result<Vec<u8>, CommandError> {
        let selector = serde_json::from_value::<CountryVisualPreviewSelector>(selector.clone())
            .map_err(|error| {
                CommandError::new(
                    "INVALID_COUNTRY_VISUAL_PREVIEW",
                    format!("国家视觉预览 selector 无效：{error}"),
                    false,
                )
            })?;
        if selector.complete_card {
            return render_complete_card_visual_preview(
                &self.working_copy_path,
                &self.contract,
                &selector.descriptor_file,
                &selector.sprite_name,
                selector.inner_sprite_name.as_deref(),
                selector.card_type.as_deref(),
            );
        }
        match selector.inner_sprite_name {
            Some(inner_sprite_name) => render_card_visual_composition_preview(
                &self.working_copy_path,
                &self.contract,
                &selector.descriptor_file,
                &selector.sprite_name,
                &inner_sprite_name,
                selector.card_type.as_deref(),
            ),
            None => render_country_visual_sprite_preview(
                &self.working_copy_path,
                &self.contract,
                &selector.descriptor_file,
                &selector.sprite_name,
            ),
        }
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        read_country_visual_state_files(&self.working_copy_path, &self.contract).map(|files| {
            files
                .into_iter()
                .map(|file| ManagedResourceStateFile {
                    relative_path: file.relative_path,
                    bytes: file.bytes,
                })
                .collect()
        })
    }

    fn validated_state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        
        
        self.state_files()
    }

    fn verify_staged(&self, root: &Path) -> Result<(), CommandError> {
        let staged = inspect_country_visual_resources(root)?;
        if staged != self.contract {
            return Err(CommandError::new(
                "DEPLOYMENT_VERIFICATION_FAILED",
                "部署暂存目录中的国家视觉资源与受控工作副本合约不一致",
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
        export_country_visuals(self, target, transaction_root, operation_id)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

pub(super) fn verify_imported_country_visuals(
    imported: &ImportedCountryVisuals,
) -> Result<(), CommandError> {
    let actual = inspect_country_visual_resources(&imported.working_copy_path)?;
    if actual != imported.contract {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家视觉工作副本的磁盘合约与注册状态不一致",
            false,
        ));
    }
    Ok(())
}

pub(super) fn country_visual_project(
    imported: &ImportedCountryVisuals,
) -> Result<CanonicalCountryVisualProject, CommandError> {
    canonical_country_visual_project(&imported.working_copy_path, &imported.contract)
}

pub(super) fn materialize_country_visual_sprite_edits(
    working_copy_root: &Path,
    imported: &ImportedCountryVisuals,
    operation_id: &str,
    mutations: &[CountryVisualSpriteMutation],
) -> Result<MaterializedCountryVisualEdit, CommandError> {
    if mutations.is_empty() {
        return Err(CommandError::new(
            "INVALID_COUNTRY_VISUAL_MUTATION",
            "国家视觉批事务至少需要一个目标 Sprite",
            false,
        ));
    }
    verify_imported_country_visuals(imported)?;
    let before_project = country_visual_project(imported)?;
    let versions_root = working_copy_root
        .join("versions")
        .join(COUNTRY_VISUALS_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    let (contract, changed) = stage_country_visual_sprite_edits(
        transaction.staging_root(),
        imported,
        &before_project,
        mutations,
    )?;
    if !changed {
        return Ok(MaterializedCountryVisualEdit {
            working_copy_path: imported.working_copy_path.clone(),
            contract: imported.contract.clone(),
            changed: false,
        });
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedCountryVisualEdit {
        working_copy_path,
        contract,
        changed: true,
    })
}

pub(super) fn stage_country_visual_sprite_edits(
    staging_root: &Path,
    imported: &ImportedCountryVisuals,
    before_project: &CanonicalCountryVisualProject,
    mutations: &[CountryVisualSpriteMutation],
) -> Result<(CountryVisualResourceContract, bool), CommandError> {
    let mut contract = imported.contract.clone();
    let mut changed = false;
    for mutation in mutations {
        let generated =
            generate_country_visual_sprite_update(staging_root, &contract, mutation)?;
        if !generated.changed {
            continue;
        }
        for state in generated.state_files {
            write_atomic(
                &staging_root.join(&state.relative_path),
                &state.bytes,
            )?;
        }
        contract = inspect_country_visual_resources(staging_root)?;
        changed = true;
    }
    if !changed {
        return Ok((contract, false));
    }
    let after_project = canonical_country_visual_project(staging_root, &contract)?;
    let targets = mutations
        .iter()
        .map(|mutation| CountryVisualSpriteIdentity {
            descriptor_file: mutation.descriptor_file.clone(),
            sprite_name: mutation.sprite_name.clone(),
        })
        .collect::<Vec<_>>();
    verify_country_visual_batch_transition(
        &imported.contract,
        before_project,
        &contract,
        &after_project,
        &targets,
    )?;
    Ok((contract, true))
}

pub(super) fn materialize_country_visual_sprite_removal(
    working_copy_root: &Path,
    imported: &ImportedCountryVisuals,
    operation_id: &str,
    removal: &CountryVisualSpriteRemoval,
) -> Result<MaterializedCountryVisualEdit, CommandError> {
    verify_imported_country_visuals(imported)?;
    let before_project = country_visual_project(imported)?;
    let versions_root = working_copy_root
        .join("versions")
        .join(COUNTRY_VISUALS_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    let generated = generate_country_visual_sprite_removal(
        transaction.staging_root(),
        &imported.contract,
        removal,
    )?;
    if !generated.changed {
        return Ok(MaterializedCountryVisualEdit {
            working_copy_path: imported.working_copy_path.clone(),
            contract: imported.contract.clone(),
            changed: false,
        });
    }
    for state in generated.state_files {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let contract = inspect_country_visual_resources(transaction.staging_root())?;
    let after_project = canonical_country_visual_project(transaction.staging_root(), &contract)?;
    let targets = [CountryVisualSpriteIdentity {
        descriptor_file: removal.descriptor_file.clone(),
        sprite_name: removal.sprite_name.clone(),
    }];
    verify_country_visual_batch_transition(
        &imported.contract,
        &before_project,
        &contract,
        &after_project,
        &targets,
    )?;
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedCountryVisualEdit {
        working_copy_path,
        contract,
        changed: true,
    })
}

fn verify_country_visual_batch_transition(
    before: &CountryVisualResourceContract,
    before_project: &CanonicalCountryVisualProject,
    after: &CountryVisualResourceContract,
    after_project: &CanonicalCountryVisualProject,
    target_identities: &[CountryVisualSpriteIdentity],
) -> Result<(), CommandError> {
    if before.animation_sets != after.animation_sets
        || before.atlases.keys().ne(after.atlases.keys())
        || before.files.keys().ne(after.files.keys())
    {
        return Err(sprite_verification_failed(
            "国家视觉批事务意外改变文件、Atlas 或动画集合边界",
        ));
    }
    let targets = target_identities.iter().fold(
        BTreeMap::<&str, BTreeSet<&str>>::new(),
        |mut result, target| {
            result
                .entry(target.descriptor_file.as_str())
                .or_default()
                .insert(target.sprite_name.as_str());
            result
        },
    );
    let before_projects = before_project
        .atlases
        .iter()
        .map(|atlas| (atlas.descriptor_file.as_str(), atlas))
        .collect::<BTreeMap<_, _>>();
    let after_projects = after_project
        .atlases
        .iter()
        .map(|atlas| (atlas.descriptor_file.as_str(), atlas))
        .collect::<BTreeMap<_, _>>();
    let mut mutable_files = BTreeSet::new();
    for (descriptor_file, sprite_names) in &targets {
        let before_atlas = before
            .atlases
            .get(*descriptor_file)
            .ok_or_else(|| sprite_verification_failed("国家视觉批事务的原 Atlas 缺失"))?;
        let after_atlas = after
            .atlases
            .get(*descriptor_file)
            .ok_or_else(|| sprite_verification_failed("国家视觉批事务的目标 Atlas 缺失"))?;
        if before_atlas.texture_file != after_atlas.texture_file {
            return Err(sprite_verification_failed(
                "国家视觉批事务意外改变目标 Atlas 的纹理引用",
            ));
        }
        mutable_files.insert((*descriptor_file).to_owned());
        mutable_files.insert(after_atlas.texture_file.clone());
        for sprite_name in sprite_names {
            if !before_atlas.sprites.contains_key(*sprite_name)
                && !after_atlas.sprites.contains_key(*sprite_name)
            {
                return Err(sprite_verification_failed(
                    "国家视觉批事务的目标 Sprite 在变更前后均不存在",
                ));
            }
        }
        for sprite_name in after_atlas.sprites.keys() {
            if !before_atlas.sprites.contains_key(sprite_name)
                && !sprite_names.contains(sprite_name.as_str())
            {
                return Err(sprite_verification_failed(
                    "国家视觉批事务意外新增非目标 Sprite",
                ));
            }
        }
    }
    for (file_name, before_file) in &before.files {
        if !mutable_files.contains(file_name) && after.files.get(file_name) != Some(before_file) {
            return Err(sprite_verification_failed(
                "国家视觉批事务意外改变非目标文件",
            ));
        }
    }
    for (descriptor_file, before_atlas) in &before_projects {
        let after_atlas = after_projects
            .get(descriptor_file)
            .ok_or_else(|| sprite_verification_failed("国家视觉批事务投影缺少 Atlas"))?;
        let allowed = targets.get(descriptor_file).cloned().unwrap_or_default();
        for before_sprite in &before_atlas.sprites {
            if allowed.contains(before_sprite.name.as_str()) {
                continue;
            }
            let after_sprite = after_atlas
                .sprites
                .iter()
                .find(|sprite| sprite.name == before_sprite.name)
                .ok_or_else(|| sprite_verification_failed("国家视觉批事务丢失既有 Sprite"))?;
            if before_sprite.width != after_sprite.width
                || before_sprite.height != after_sprite.height
                || before_sprite.reference_x != after_sprite.reference_x
                || before_sprite.reference_y != after_sprite.reference_y
                || before_sprite.pixel_sha256 != after_sprite.pixel_sha256
            {
                return Err(sprite_verification_failed(
                    "国家视觉批事务意外改变非目标 Sprite 的尺寸、锚点或像素",
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn verify_country_visual_history_transition(
    before_root: &Path,
    before: &CountryVisualResourceContract,
    after_root: &Path,
    after: &CountryVisualResourceContract,
    expected_targets: &[CountryVisualSpriteIdentity],
) -> Result<(), CommandError> {
    if before == after {
        return Err(sprite_verification_failed("国家视觉历史版本没有语义变化"));
    }
    let before_project = canonical_country_visual_project(before_root, before)?;
    let after_project = canonical_country_visual_project(after_root, after)?;
    let actual_targets = changed_country_visual_sprites(&before_project, &after_project);
    if actual_targets.is_empty() || actual_targets != expected_targets {
        return Err(sprite_verification_failed(
            "国家视觉历史版本的目标 Sprite 集合与语义描述符不一致",
        ));
    }
    verify_country_visual_batch_transition(
        before,
        &before_project,
        after,
        &after_project,
        expected_targets,
    )
}

pub(super) fn changed_country_visual_sprites(
    before: &CanonicalCountryVisualProject,
    after: &CanonicalCountryVisualProject,
) -> Vec<CountryVisualSpriteIdentity> {
    let before_atlases = before
        .atlases
        .iter()
        .map(|atlas| (atlas.descriptor_file.as_str(), atlas))
        .collect::<BTreeMap<_, _>>();
    let after_atlases = after
        .atlases
        .iter()
        .map(|atlas| (atlas.descriptor_file.as_str(), atlas))
        .collect::<BTreeMap<_, _>>();
    before_atlases
        .keys()
        .chain(after_atlases.keys())
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .flat_map(|descriptor_file| {
            let before_sprites = before_atlases
                .get(descriptor_file)
                .map(|atlas| {
                    atlas
                        .sprites
                        .iter()
                        .map(|sprite| (sprite.name.as_str(), sprite))
                        .collect::<BTreeMap<_, _>>()
                })
                .unwrap_or_default();
            let after_sprites = after_atlases
                .get(descriptor_file)
                .map(|atlas| {
                    atlas
                        .sprites
                        .iter()
                        .map(|sprite| (sprite.name.as_str(), sprite))
                        .collect::<BTreeMap<_, _>>()
                })
                .unwrap_or_default();
            before_sprites
                .keys()
                .chain(after_sprites.keys())
                .copied()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .filter_map(move |sprite_name| {
                    let previous = before_sprites.get(sprite_name);
                    let current = after_sprites.get(sprite_name);
                    (!same_country_visual_sprite_semantics(previous, current)).then(|| {
                        CountryVisualSpriteIdentity {
                            descriptor_file: descriptor_file.to_owned(),
                            sprite_name: sprite_name.to_owned(),
                        }
                    })
                })
        })
        .collect()
}

fn same_country_visual_sprite_semantics(
    before: Option<&&domain::CanonicalCountryVisualSprite>,
    after: Option<&&domain::CanonicalCountryVisualSprite>,
) -> bool {
    match (before, after) {
        (Some(before), Some(after)) => {
            before.width == after.width
                && before.height == after.height
                && before.reference_x == after.reference_x
                && before.reference_y == after.reference_y
                && before.pixel_sha256 == after.pixel_sha256
        }
        (None, None) => true,
        _ => false,
    }
}

fn sprite_verification_failed(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}

pub(super) fn encode_country_visual_alias_mutations(
    imported: &ImportedCountryVisuals,
    mutations: &[CountryVisualAliasMutation],
) -> Result<Vec<CountryVisualStateFile>, CommandError> {
    if mutations.is_empty() { return Ok(Vec::new()); }
    verify_imported_country_visuals(imported)?;
    encode_country_visual_aliases(&imported.working_copy_path, &imported.contract, mutations)
}

pub(super) fn encode_country_visual_animation_clone_mutations(
    imported: &ImportedCountryVisuals,
    mutations: &[CountryVisualAnimationCloneMutation],
) -> Result<Vec<CountryVisualStateFile>, CommandError> {
    if mutations.is_empty() { return Ok(Vec::new()); }
    verify_imported_country_visuals(imported)?;
    encode_country_visual_animation_clones(
        &imported.working_copy_path,
        &imported.contract,
        mutations,
    )
}

pub(super) fn verify_country_visual_structure_contract(
    before: &CountryVisualResourceContract,
    after: &CountryVisualResourceContract,
    alias_mutations: &[CountryVisualAliasMutation],
    clone_mutations: &[CountryVisualAnimationCloneMutation],
) -> Result<(), CommandError> {
    let mut expected_file_names = before.files.keys().cloned().collect::<BTreeSet<_>>();
    for mutation in clone_mutations {
        for extension in ["xml", "png", "bin"] {
            if !expected_file_names.insert(format!("{}.{}", mutation.target_stem, extension)) {
                return Err(alias_verification_failed(
                    "国家动画克隆目标文件与冻结库存冲突",
                ));
            }
        }
    }
    if after.files.keys().cloned().collect::<BTreeSet<_>>() != expected_file_names {
        return Err(alias_verification_failed(
            "国家结构事务意外增加或删除国家视觉文件",
        ));
    }
    let changed_descriptors = alias_mutations
        .iter()
        .map(|mutation| mutation.descriptor_file.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    for (file_name, file) in &before.files {
        let after_file = after
            .files
            .get(file_name)
            .expect("已验证国家视觉文件集合一致");
        if changed_descriptors.contains(file_name.as_str()) {
            if file == after_file {
                return Err(alias_verification_failed(format!(
                    "国家视觉别名事务没有更新目标描述文件 {file_name}"
                )));
            }
        } else if file != after_file {
            return Err(alias_verification_failed(format!(
                "国家视觉别名事务意外改变非目标文件 {file_name}"
            )));
        }
    }

    let mut expected_atlases = before.atlases.clone();
    for mutation in alias_mutations {
        let atlas = expected_atlases
            .get_mut(&mutation.descriptor_file)
            .ok_or_else(|| alias_verification_failed("国家视觉别名目标 Atlas 意外缺失"))?;
        let mut alias = atlas
            .sprites
            .get(&mutation.source_sprite)
            .ok_or_else(|| alias_verification_failed("国家视觉别名来源 Sprite 意外缺失"))?
            .clone();
        alias.name.clone_from(&mutation.target_sprite);
        if atlas.sprites.insert(alias.name.clone(), alias).is_some() {
            return Err(alias_verification_failed(
                "国家视觉别名目标 Sprite 意外重复",
            ));
        }
    }
    let mut expected_animation_sets = before.animation_sets.clone();
    for mutation in clone_mutations {
        let source_extensions = before
            .animation_sets
            .get(&mutation.source_stem)
            .ok_or_else(|| alias_verification_failed("国家动画克隆来源集合意外缺失"))?
            .clone();
        if expected_animation_sets
            .insert(mutation.target_stem.clone(), source_extensions)
            .is_some()
        {
            return Err(alias_verification_failed("国家动画克隆目标集合意外重复"));
        }
        let source_descriptor = format!("{}.xml", mutation.source_stem);
        let target_descriptor = format!("{}.xml", mutation.target_stem);
        let mut target_atlas = expected_atlases
            .get(&source_descriptor)
            .ok_or_else(|| alias_verification_failed("国家动画克隆来源 Atlas 意外缺失"))?
            .clone();
        target_atlas.descriptor_file.clone_from(&target_descriptor);
        target_atlas.texture_file = format!("{}.png", mutation.target_stem);
        if expected_atlases
            .insert(target_descriptor.clone(), target_atlas)
            .is_some()
        {
            return Err(alias_verification_failed("国家动画克隆目标 Atlas 意外重复"));
        }
        for extension in ["png", "bin"] {
            let source_name = format!("{}.{}", mutation.source_stem, extension);
            let target_name = format!("{}.{}", mutation.target_stem, extension);
            let source_file = before
                .files
                .get(&source_name)
                .ok_or_else(|| alias_verification_failed("国家动画克隆来源文件意外缺失"))?;
            let target_file = after
                .files
                .get(&target_name)
                .ok_or_else(|| alias_verification_failed("国家动画克隆目标文件意外缺失"))?;
            if source_file.byte_len != target_file.byte_len
                || source_file.sha256 != target_file.sha256
            {
                return Err(alias_verification_failed(format!(
                    "国家动画克隆改变了 {target_name} 的来源字节"
                )));
            }
        }
    }
    if after.animation_sets != expected_animation_sets {
        return Err(alias_verification_failed(
            "国家结构事务的动画集合与声明式克隆不一致",
        ));
    }
    if after.atlases != expected_atlases {
        return Err(alias_verification_failed(
            "国家结构事务的 Atlas 结果与声明式变更不一致",
        ));
    }
    Ok(())
}

fn alias_verification_failed(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}

fn export_country_visuals(
    imported: &ImportedCountryVisuals,
    target: &Path,
    transaction_root: &Path,
    operation_id: &str,
) -> Result<ManagedResourceExportReceipt, CommandError> {
    let state_files =
        read_country_visual_state_files(&imported.working_copy_path, &imported.contract)?
            .into_iter()
            .map(|state| ManagedResourceStateFile {
                relative_path: state.relative_path,
                bytes: state.bytes,
            })
            .collect();
    let protected_roots = [
        imported.working_copy_path.as_path(),
        imported.source_assets_root.as_path(),
    ];
    export_managed_directory(
        ManagedDirectoryExportRequest {
            resource_label: "国家视觉聚合",
            backup_issue_code: "COUNTRY_VISUAL_EXPORT_BACKUP_RETAINED",
            target,
            transaction_root,
            operation_id,
            protected_roots: &protected_roots,
            state_files,
        },
        |staging_root| {
            let staged_contract = inspect_country_visual_resources(staging_root)?;
            if staged_contract != imported.contract {
                return Err(CommandError::new(
                    "EXPORT_VERIFICATION_FAILED",
                    "国家视觉导出暂存内容与受控工作副本合约不一致",
                    false,
                ));
            }
            Ok(())
        },
    )
}
