use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use adapters::{
    generate_commander_definition_addition, generate_general_portrait_addition,
    inspect_commander_definitions, inspect_general_portraits, COMMANDER_DEFINITIONS_FILE,
};
use domain::{
    CanonicalCommanderDefinition, ChangeSet, CommandEnvelope, CommandError, CommandResult,
    CommanderDefinitionProjectUpdate, ExportRequest, ExportResult, GeneralPortraitProjectUpdate,
    ValidationIssue,
};
use serde::{Deserialize, Serialize};
use storage::{prepare_derived_working_copy, write_atomic};

use crate::{
    change_set_with_updates,
    commander_definitions::{ImportedCommanderDefinitions, COMMANDER_DEFINITIONS_IMPORT_ID},
    general_portraits::{ImportedGeneralPortraits, GENERAL_PORTRAITS_IMPORT_ID},
    increment_revision,
    managed_resources::{
        export_managed_directory, ManagedDirectoryExportRequest, ManagedProjectResource,
        ManagedResourceStateFile,
    },
    ChangeSetUpdates, SemanticEdit, SemanticEditTarget, SemanticHistoryOperation, WorkspaceService,
};

pub const COMMANDER_BUNDLE_IMPORT_ID: &str = "project-commander-bundle";
pub const COMMANDER_BUNDLE_FORMAT: &str = "commander-bundle-v1";

const COMMANDER_BUNDLE_MANIFEST: &str = "commander-bundle.json";
const COMMANDER_BUNDLE_SCHEMA_VERSION: u32 = 1;
const COMMANDER_BUNDLE_MANIFEST_MAX_BYTES: u64 = 64 * 1024;
const MAX_RUNTIME_COMMANDER_NAME_BYTES: usize = 19;
const MAX_BUNDLE_ENTRIES: usize = 1_024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CommanderBundleManifest {
    schema_version: u32,
    format: String,
    portrait_count: usize,
    commander_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CommanderBundleInspectPayload {
    pub source_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CommanderBundleImportEntry {
    pub original_name: String,
    pub target_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait_source_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definition: Option<CanonicalCommanderDefinition>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CommanderBundleInspection {
    pub source_path: String,
    pub entries: Vec<CommanderBundleImportEntry>,
    pub duplicate_rename_count: usize,
    pub skipped_definition_names: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CommanderBundleImportResult {
    pub change_set: ChangeSet,
    pub imported_entry_count: usize,
    pub imported_names: Vec<String>,
    pub duplicate_rename_count: usize,
    pub skipped_definition_names: Vec<String>,
}

impl WorkspaceService {
    pub fn export_commander_bundle(
        &self,
        request: CommandEnvelope<ExportRequest>,
    ) -> Result<CommandResult<ExportResult>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let summary = self.project_summary()?;
        let payload = request.payload;
        if payload.import_id != COMMANDER_BUNDLE_IMPORT_ID
            || payload.format != COMMANDER_BUNDLE_FORMAT
        {
            return Err(CommandError::new(
                "INVALID_COMMANDER_BUNDLE_EXPORT",
                "将领素材整包只允许按 commander-bundle-v1 协议导出",
                false,
            )
            .field("format"));
        }
        let target_value = payload.target_path.trim();
        if target_value.is_empty() {
            return Err(CommandError::new(
                "INVALID_EXPORT_TARGET",
                "将领素材整包导出目录不能为空",
                false,
            )
            .field("targetPath"));
        }

        let portraits = self
            .managed_resources
            .get_typed::<ImportedGeneralPortraits>(GENERAL_PORTRAITS_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "COMMANDER_BUNDLE_UNAVAILABLE",
                    "当前工程没有可导出的将领立绘工作副本",
                    false,
                )
            })?;
        let definitions = self
            .managed_resources
            .get_typed::<ImportedCommanderDefinitions>(COMMANDER_DEFINITIONS_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "COMMANDER_BUNDLE_UNAVAILABLE",
                    "当前工程没有可导出的将领设置工作副本",
                    false,
                )
            })?;
        let portrait_inspection = crate::verify_imported_general_portraits(portraits)?;
        let definition_project = crate::verify_imported_commander_definitions(definitions)?;
        if !portrait_inspection.project.complete || !definition_project.initialized {
            return Err(CommandError::new(
                "COMMANDER_BUNDLE_INCOMPLETE",
                "将领立绘库存或 commanderdef.xml 不完整，拒绝有损整包导出",
                false,
            ));
        }

        let manifest = CommanderBundleManifest {
            schema_version: COMMANDER_BUNDLE_SCHEMA_VERSION,
            format: COMMANDER_BUNDLE_FORMAT.into(),
            portrait_count: portrait_inspection.project.portraits.len(),
            commander_count: definition_project.commanders.len(),
        };
        let mut state_files = vec![ManagedResourceStateFile {
            relative_path: COMMANDER_BUNDLE_MANIFEST.into(),
            bytes: serde_json::to_vec_pretty(&manifest).map_err(|error| {
                CommandError::internal(format!("无法编码将领素材整包清单：{error}"))
            })?,
        }];
        state_files.extend(prefix_state_files("portraits", portraits.state_files()?));
        state_files.extend(prefix_state_files("settings", definitions.state_files()?));

        let target_path = Path::new(target_value);
        let target_parent = target_path.parent().ok_or_else(|| {
            CommandError::new(
                "INVALID_EXPORT_TARGET",
                "将领素材整包导出目录必须具有可写父目录",
                false,
            )
            .field("targetPath")
        })?;
        
        let transaction_root =
            target_parent.join(".conquering-editor-commander-export-transactions");
        let protected_roots = [
            portraits.working_copy_path.as_path(),
            portraits.source_assets_root.as_path(),
            definitions.working_copy_path.as_path(),
            definitions.source_assets_root.as_path(),
        ];
        let exported = export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "将领素材整包",
                backup_issue_code: "COMMANDER_BUNDLE_EXPORT_BACKUP_RETAINED",
                target: Path::new(target_value),
                transaction_root: &transaction_root,
                operation_id: &request.operation_id,
                protected_roots: &protected_roots,
                state_files,
            },
            |root| {
                let staged_manifest = read_bundle_manifest(root)?;
                if staged_manifest != manifest {
                    return Err(bundle_error("导出暂存清单与冻结将领库存不一致"));
                }
                let staged_portraits = inspect_general_portraits(&root.join("portraits"))?;
                if staged_portraits != portrait_inspection {
                    return Err(bundle_error("导出暂存立绘与受控工作副本不一致"));
                }
                let staged_definitions = inspect_commander_definitions(&root.join("settings"))?;
                if staged_definitions != definition_project {
                    return Err(bundle_error("导出暂存将领设置与受控工作副本不一致"));
                }
                Ok(())
            },
        )?;

        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: summary.revision,
            value: ExportResult {
                import_id: COMMANDER_BUNDLE_IMPORT_ID.into(),
                format: COMMANDER_BUNDLE_FORMAT.into(),
                artifact_path: exported.artifact_path.to_string_lossy().into_owned(),
                entry_count: exported.entry_count,
                archive_bytes: exported.total_bytes,
            },
            warnings: exported.warnings,
        })
    }

    pub fn inspect_commander_bundle(
        &self,
        request: CommandEnvelope<CommanderBundleInspectPayload>,
    ) -> Result<CommandResult<CommanderBundleInspection>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let summary = self.project_summary()?;
        let inspection = self.plan_commander_bundle_import(&request.payload.source_path)?;
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: summary.revision,
            value: inspection,
            warnings: Vec::new(),
        })
    }

    pub fn import_commander_bundle(
        &mut self,
        request: CommandEnvelope<CommanderBundleInspectPayload>,
    ) -> Result<CommandResult<CommanderBundleImportResult>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let inspection = self.plan_commander_bundle_import(&request.payload.source_path)?;
        if inspection.entries.is_empty() {
            return Err(bundle_error("将领素材包没有可安全合并的立绘或设置"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .cloned()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let portrait_before_resource = self
            .managed_resources
            .get_typed::<ImportedGeneralPortraits>(GENERAL_PORTRAITS_IMPORT_ID)
            .cloned()
            .ok_or_else(|| bundle_error("当前工程没有可合并的将领立绘工作副本"))?;
        let definition_before_resource = self
            .managed_resources
            .get_typed::<ImportedCommanderDefinitions>(COMMANDER_DEFINITIONS_IMPORT_ID)
            .cloned()
            .ok_or_else(|| bundle_error("当前工程没有可合并的将领设置工作副本"))?;

        let portrait_additions = inspection
            .entries
            .iter()
            .filter_map(|entry| {
                entry
                    .portrait_source_path
                    .as_ref()
                    .map(|path| (entry.target_name.clone(), PathBuf::from(path)))
            })
            .collect::<Vec<_>>();
        let definition_additions = inspection
            .entries
            .iter()
            .filter_map(|entry| entry.definition.clone())
            .collect::<Vec<_>>();
        let portrait_operation_id = format!("{}-p", request.operation_id);
        let portrait_after_resource = materialize_portrait_bundle(
            &working_copy_root,
            &portrait_before_resource,
            &portrait_operation_id,
            &portrait_additions,
        )?;
        let definition_after_resource = materialize_definition_bundle(
            &working_copy_root,
            &definition_before_resource,
            &request.operation_id,
            &definition_additions,
        )?;

        let mut affected_entities = Vec::new();
        let mut warnings = Vec::new();
        if portrait_after_resource.working_copy_path != portrait_before_resource.working_copy_path {
            let current = self.project_summary()?;
            let next_revision = increment_revision(current.revision)?;
            let edit = SemanticEdit {
                edit_id: portrait_operation_id.clone(),
                import_id: GENERAL_PORTRAITS_IMPORT_ID.into(),
                target: SemanticEditTarget::GeneralPortraits {
                    before: Box::new(portrait_before_resource.inspection.clone()),
                    after: Box::new(portrait_after_resource.inspection.clone()),
                },
                before_working_copy_path: portrait_before_resource.working_copy_path.clone(),
                after_working_copy_path: portrait_after_resource.working_copy_path.clone(),
            };
            let imported = self
                .managed_resources
                .get_typed_mut::<ImportedGeneralPortraits>(GENERAL_PORTRAITS_IMPORT_ID)
                .ok_or_else(|| CommandError::internal("提交整包立绘时受管资源意外丢失"))?;
            imported.working_copy_path = portrait_after_resource.working_copy_path.clone();
            imported.inspection = portrait_after_resource.inspection.clone();
            let edit = self.record_semantic_edit(edit);
            affected_entities.extend(edit.affected_entities());
            self.deploy_plans.clear();
            let next = self.next_summary(current, next_revision);
            self.summary = Some(next.clone());
            let persisted = self.finish_persisted_result(
                CommandResult {
                    operation_id: portrait_operation_id,
                    revision: next.revision,
                    value: change_set_with_updates(
                        &next,
                        edit.affected_entities(),
                        Vec::new(),
                        ChangeSetUpdates {
                            general_portrait_updates: edit.general_portrait_update(true),
                            ..ChangeSetUpdates::default()
                        },
                    ),
                    warnings: vec![ValidationIssue::info(
                        "COMMANDER_BUNDLE_PORTRAITS_IMPORTED",
                        format!("已从整包导入 {} 张将领立绘", portrait_additions.len()),
                    )],
                },
                SemanticHistoryOperation::record(&edit),
            );
            warnings.extend(persisted.warnings);
        }

        if definition_after_resource.working_copy_path
            != definition_before_resource.working_copy_path
        {
            let current = self.project_summary()?;
            let next_revision = increment_revision(current.revision)?;
            let edit = SemanticEdit {
                edit_id: request.operation_id.clone(),
                import_id: COMMANDER_DEFINITIONS_IMPORT_ID.into(),
                target: SemanticEditTarget::CommanderDefinitions {
                    before: Box::new(definition_before_resource.project.clone()),
                    after: Box::new(definition_after_resource.project.clone()),
                },
                before_working_copy_path: definition_before_resource.working_copy_path.clone(),
                after_working_copy_path: definition_after_resource.working_copy_path.clone(),
            };
            let imported = self
                .managed_resources
                .get_typed_mut::<ImportedCommanderDefinitions>(COMMANDER_DEFINITIONS_IMPORT_ID)
                .ok_or_else(|| CommandError::internal("提交整包设置时受管资源意外丢失"))?;
            imported.working_copy_path = definition_after_resource.working_copy_path.clone();
            imported.project = definition_after_resource.project.clone();
            let edit = self.record_semantic_edit(edit);
            affected_entities.extend(edit.affected_entities());
            self.deploy_plans.clear();
            let next = self.next_summary(current, next_revision);
            self.summary = Some(next.clone());
            let persisted = self.finish_persisted_result(
                CommandResult {
                    operation_id: request.operation_id.clone(),
                    revision: next.revision,
                    value: change_set_with_updates(
                        &next,
                        edit.affected_entities(),
                        Vec::new(),
                        ChangeSetUpdates {
                            commander_definition_updates: edit.commander_definition_update(true),
                            ..ChangeSetUpdates::default()
                        },
                    ),
                    warnings: vec![ValidationIssue::info(
                        "COMMANDER_BUNDLE_DEFINITIONS_IMPORTED",
                        format!("已从整包导入 {} 份将领设置", definition_additions.len()),
                    )],
                },
                SemanticHistoryOperation::record(&edit),
            );
            warnings.extend(persisted.warnings);
        }

        affected_entities.sort();
        affected_entities.dedup();
        let final_summary = self.project_summary()?;
        let mut change_set = change_set_with_updates(
            &final_summary,
            affected_entities,
            Vec::new(),
            ChangeSetUpdates {
                general_portrait_updates: vec![GeneralPortraitProjectUpdate {
                    import_id: GENERAL_PORTRAITS_IMPORT_ID.into(),
                    project: portrait_after_resource.inspection.project.clone(),
                }],
                commander_definition_updates: vec![CommanderDefinitionProjectUpdate {
                    import_id: COMMANDER_DEFINITIONS_IMPORT_ID.into(),
                    project: definition_after_resource.project.clone(),
                }],
                ..ChangeSetUpdates::default()
            },
        );
        change_set.managed_resources = self.managed_resources.descriptors();
        self.append_commander_reference_index_update(&mut change_set);
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: final_summary.revision,
            value: CommanderBundleImportResult {
                change_set,
                imported_entry_count: inspection.entries.len(),
                imported_names: inspection
                    .entries
                    .iter()
                    .filter(|entry| entry.definition.is_some())
                    .map(|entry| entry.target_name.clone())
                    .collect(),
                duplicate_rename_count: inspection.duplicate_rename_count,
                skipped_definition_names: inspection.skipped_definition_names,
            },
            warnings,
        })
    }

    fn plan_commander_bundle_import(
        &self,
        source_path: &str,
    ) -> Result<CommanderBundleInspection, CommandError> {
        let source_root = canonical_bundle_root(Path::new(source_path.trim()))?;
        let manifest = read_bundle_manifest(&source_root)?;
        if manifest.schema_version != COMMANDER_BUNDLE_SCHEMA_VERSION
            || manifest.format != COMMANDER_BUNDLE_FORMAT
        {
            return Err(bundle_error(
                "所选目录不是受支持的 commander-bundle-v1 将领素材包",
            ));
        }
        let portraits_root = source_root.join("portraits");
        let settings_root = source_root.join("settings");
        let source_portraits = inspect_general_portraits(&portraits_root)?;
        let source_definitions = inspect_commander_definitions(&settings_root)?;
        if !source_portraits.project.complete || !source_definitions.initialized {
            return Err(bundle_error(
                "将领素材包的立绘库存或 commanderdef.xml 不完整",
            ));
        }
        if manifest.portrait_count != source_portraits.project.portraits.len()
            || manifest.commander_count != source_definitions.commanders.len()
        {
            return Err(bundle_error("将领素材包清单数量与实际立绘或设置不一致"));
        }

        let target_portraits = self
            .managed_resources
            .get_typed::<ImportedGeneralPortraits>(GENERAL_PORTRAITS_IMPORT_ID)
            .ok_or_else(|| bundle_error("当前工程没有可合并的将领立绘工作副本"))?;
        let target_definitions = self
            .managed_resources
            .get_typed::<ImportedCommanderDefinitions>(COMMANDER_DEFINITIONS_IMPORT_ID)
            .ok_or_else(|| bundle_error("当前工程没有可合并的将领设置工作副本"))?;
        let target_portraits = crate::verify_imported_general_portraits(target_portraits)?;
        let target_definitions = crate::verify_imported_commander_definitions(target_definitions)?;
        if !target_portraits.project.complete || !target_definitions.initialized {
            return Err(bundle_error(
                "当前工程的将领立绘或设置库存不完整，不能安全合并",
            ));
        }

        plan_bundle_import(
            &source_root,
            &portraits_root,
            source_portraits,
            source_definitions.commanders,
            &target_portraits
                .project
                .portraits
                .iter()
                .map(|item| item.name.clone())
                .collect::<Vec<_>>(),
            &target_definitions.commanders,
        )
    }
}

fn materialize_portrait_bundle(
    working_copy_root: &Path,
    imported: &ImportedGeneralPortraits,
    operation_id: &str,
    additions: &[(String, PathBuf)],
) -> Result<ImportedGeneralPortraits, CommandError> {
    if additions.is_empty() {
        return Ok(imported.clone());
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(GENERAL_PORTRAITS_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    let mut inspection = crate::verify_imported_general_portraits(imported)?;
    for (name, source_path) in additions {
        let generated = generate_general_portrait_addition(
            transaction.staging_root(),
            &inspection,
            name,
            source_path,
            &[imported.source_assets_root.as_path()],
        )?;
        for state in generated.state_files {
            write_atomic(
                &transaction.staging_root().join(state.relative_path),
                &state.bytes,
            )?;
        }
        inspection = inspect_general_portraits(transaction.staging_root())?;
    }
    let working_copy_path = transaction.commit()?;
    let mut result = imported.clone();
    result.working_copy_path = working_copy_path;
    result.inspection = inspection;
    Ok(result)
}

fn materialize_definition_bundle(
    working_copy_root: &Path,
    imported: &ImportedCommanderDefinitions,
    operation_id: &str,
    additions: &[CanonicalCommanderDefinition],
) -> Result<ImportedCommanderDefinitions, CommandError> {
    if additions.is_empty() {
        return Ok(imported.clone());
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(COMMANDER_DEFINITIONS_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    let mut project = crate::verify_imported_commander_definitions(imported)?;
    for definition in additions {
        let generated = generate_commander_definition_addition(
            transaction.staging_root(),
            &project,
            definition,
        )?;
        write_atomic(
            &transaction.staging_root().join(COMMANDER_DEFINITIONS_FILE),
            &generated.bytes,
        )?;
        project = generated.project;
    }
    let verified = inspect_commander_definitions(transaction.staging_root())?;
    if verified != project {
        return Err(bundle_error("将领整包设置生成结果与最终复检不一致"));
    }
    let working_copy_path = transaction.commit()?;
    let mut result = imported.clone();
    result.working_copy_path = working_copy_path;
    result.project = project;
    Ok(result)
}

fn prefix_state_files(
    prefix: &str,
    states: Vec<ManagedResourceStateFile>,
) -> Vec<ManagedResourceStateFile> {
    states
        .into_iter()
        .map(|state| ManagedResourceStateFile {
            relative_path: format!("{prefix}/{}", state.relative_path),
            bytes: state.bytes,
        })
        .collect()
}

fn plan_bundle_import(
    source_root: &Path,
    portraits_root: &Path,
    source_portraits: adapters::GeneralPortraitInspection,
    source_definitions: Vec<CanonicalCommanderDefinition>,
    target_portrait_names: &[String],
    target_definitions: &[CanonicalCommanderDefinition],
) -> Result<CommanderBundleInspection, CommandError> {
    if source_portraits.project.portraits.len() > MAX_BUNDLE_ENTRIES
        || source_definitions.len() > MAX_BUNDLE_ENTRIES
    {
        return Err(bundle_error("将领素材包条目数量超过 1024 个安全上限"));
    }
    let canonical_portraits_root = fs::canonicalize(portraits_root)
        .map_err(|error| bundle_error(format!("无法规范化将领素材包立绘目录：{error}")))?;
    let definitions_by_name = source_definitions
        .iter()
        .map(|definition| (definition.name.clone(), definition))
        .collect::<BTreeMap<_, _>>();
    let target_portrait_lookup = target_portrait_names
        .iter()
        .map(|name| (fold_name(name), name.clone()))
        .collect::<BTreeMap<_, _>>();
    let target_definition_names = target_definitions
        .iter()
        .map(|definition| fold_name(&definition.name))
        .collect::<BTreeSet<_>>();
    let mut used_names = target_portrait_lookup
        .keys()
        .chain(target_definition_names.iter())
        .cloned()
        .collect::<BTreeSet<_>>();
    let mut consumed_definitions = BTreeSet::new();
    let mut skipped_definition_names = Vec::new();
    let mut entries = Vec::new();
    let mut duplicate_rename_count = 0usize;

    for portrait in source_portraits.project.portraits {
        let resolved_file_name = portrait.resolved_file_name.as_deref().ok_or_else(|| {
            bundle_error(format!("将领 {} 的立绘文件没有解析完成", portrait.name))
        })?;
        let source_path = fs::canonicalize(canonical_portraits_root.join(resolved_file_name))
            .map_err(|error| {
                bundle_error(format!(
                    "无法解析将领 {} 的立绘文件：{error}",
                    portrait.name
                ))
            })?;
        if !source_path.starts_with(&canonical_portraits_root) {
            return Err(bundle_error("将领立绘路径越出素材包 portraits 目录"));
        }
        let target_name = unique_runtime_name(&portrait.name, &mut used_names)?;
        if target_name != portrait.name {
            duplicate_rename_count += 1;
        }
        let definition = definitions_by_name
            .get(&portrait.name)
            .and_then(|definition| {
                consumed_definitions.insert(portrait.name.clone());
                safe_import_definition(definition, &target_name)
            });
        if definitions_by_name.contains_key(&portrait.name) && definition.is_none() {
            skipped_definition_names.push(portrait.name.clone());
        }
        entries.push(CommanderBundleImportEntry {
            original_name: portrait.name,
            target_name,
            portrait_source_path: Some(source_path.to_string_lossy().into_owned()),
            definition,
        });
    }

    for definition in source_definitions {
        if consumed_definitions.contains(&definition.name) {
            continue;
        }
        let original_name = definition.name.clone();
        let target_name = unique_runtime_name(&definition.name, &mut used_names)?;
        let Some(definition) = safe_import_definition(&definition, &target_name) else {
            skipped_definition_names.push(definition.name);
            continue;
        };
        if target_name != original_name {
            duplicate_rename_count += 1;
        }
        entries.push(CommanderBundleImportEntry {
            original_name,
            target_name,
            portrait_source_path: None,
            definition: Some(definition),
        });
    }

    skipped_definition_names.sort_by_key(|name| fold_name(name));
    skipped_definition_names.dedup_by(|left, right| fold_name(left) == fold_name(right));
    Ok(CommanderBundleInspection {
        source_path: source_root.to_string_lossy().into_owned(),
        entries,
        duplicate_rename_count,
        skipped_definition_names,
    })
}

fn safe_import_definition(
    definition: &CanonicalCommanderDefinition,
    target_name: &str,
) -> Option<CanonicalCommanderDefinition> {
    if definition.extensions_present || !definition.source_attributes.is_empty() {
        return None;
    }
    let mut result = definition.clone();
    result.name = target_name.into();
    result.extensions_present = false;
    result.source_attributes.clear();
    Some(result)
}

fn unique_runtime_name(
    source_name: &str,
    used_names: &mut BTreeSet<String>,
) -> Result<String, CommandError> {
    let base = normalized_runtime_name(source_name);
    for number in 1..=MAX_BUNDLE_ENTRIES + 1 {
        let suffix = (number > 1).then(|| format!("~{number}"));
        let maximum_base_bytes = MAX_RUNTIME_COMMANDER_NAME_BYTES
            .checked_sub(suffix.as_ref().map_or(0, String::len))
            .ok_or_else(|| bundle_error("将领重命名后缀超过运行时名称上限"))?;
        let mut candidate = truncate_utf8(&base, maximum_base_bytes);
        if candidate.is_empty() {
            candidate = truncate_utf8("Commander", maximum_base_bytes);
        }
        if let Some(suffix) = suffix {
            candidate.push_str(&suffix);
        }
        if used_names.insert(fold_name(&candidate)) {
            return Ok(candidate);
        }
    }
    Err(bundle_error("无法在 1024 次尝试内生成不重复的将领名称"))
}

fn normalized_runtime_name(value: &str) -> String {
    let mut output = String::new();
    let mut previous_space = false;
    for character in value.trim().chars() {
        let character =
            if character.is_control() || matches!(character, '<' | '>' | '&' | '"' | '\'') {
                '_'
            } else if character.is_whitespace() {
                ' '
            } else {
                character
            };
        if character == ' ' {
            if previous_space {
                continue;
            }
            previous_space = true;
        } else {
            previous_space = false;
        }
        output.push(character);
    }
    output.trim().to_owned()
}

fn truncate_utf8(value: &str, maximum_bytes: usize) -> String {
    let mut result = String::new();
    for character in value.chars() {
        if result.len() + character.len_utf8() > maximum_bytes {
            break;
        }
        result.push(character);
    }
    result.trim_end().to_owned()
}

fn fold_name(value: &str) -> String {
    value.to_lowercase()
}

fn canonical_bundle_root(path: &Path) -> Result<PathBuf, CommandError> {
    if path.as_os_str().is_empty() {
        return Err(bundle_error("请选择将领素材包目录"));
    }
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| bundle_error(format!("无法读取将领素材包目录：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(bundle_error("将领素材包根必须是非符号链接目录"));
    }
    fs::canonicalize(path)
        .map_err(|error| bundle_error(format!("无法规范化将领素材包目录：{error}")))
}

fn read_bundle_manifest(root: &Path) -> Result<CommanderBundleManifest, CommandError> {
    let path = root.join(COMMANDER_BUNDLE_MANIFEST);
    let metadata = fs::symlink_metadata(&path).map_err(|error| {
        bundle_error(format!(
            "将领素材包缺少 {COMMANDER_BUNDLE_MANIFEST}：{error}"
        ))
    })?;
    if metadata.file_type().is_symlink()
        || !metadata.is_file()
        || metadata.len() == 0
        || metadata.len() > COMMANDER_BUNDLE_MANIFEST_MAX_BYTES
    {
        return Err(bundle_error("将领素材包清单必须是 1..65536 字节的普通文件"));
    }
    let bytes = fs::read(&path)
        .map_err(|error| bundle_error(format!("无法读取将领素材包清单：{error}")))?;
    serde_json::from_slice(&bytes)
        .map_err(|error| bundle_error(format!("将领素材包清单格式无效：{error}")))
}

fn bundle_error(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_COMMANDER_BUNDLE", message, false)
}
