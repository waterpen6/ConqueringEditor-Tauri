use std::{
    collections::BTreeSet,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use adapters::{
    encode_army_definition_mutation, encode_card_definition_mutation,
    encode_country_definition_group, inspect_army_definitions, inspect_card_definitions,
    inspect_country_definition_xml, ArmyDefinitionMutation, CardDefinitionMutation,
    CountryDefinitionGroupMutation, CountryDefinitionKind, CountryDefinitionXmlContract,
    CountryDefinitionXmlStateFile, CountryResourceInventory,
};
use domain::{
    CanonicalArmyDefinitionCatalog, CanonicalCardDefinitionCatalog, CanonicalScenarioCountry,
    CapabilityEntry, CapabilityStatus, CommandError, ManagedProjectResourceDescriptor,
    ScenarioCountryStructureChange, ValidationIssue,
};
use storage::{prepare_derived_working_copy, prepare_working_copy, write_atomic};

use crate::managed_resources::{
    export_managed_directory, ManagedDirectoryExportRequest, ManagedProjectResource,
    ManagedResourceExportReceipt, ManagedResourcePreparation, ManagedResourceProviderRegistration,
    ManagedResourceRestoreRequest, ManagedResourceSessionState, ManagedResourceSourceRoot,
    ManagedResourceStateFile,
};

pub(super) const COUNTRY_DEFINITIONS_IMPORT_ID: &str = "project-country-definitions";
pub(super) const COUNTRY_DEFINITIONS_FORMAT: &str = "country-definitions-v1";
const DEFINITION_FILES: [&str; 2] = ["armydef.xml", "carddef.xml"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CountryDefinitionContracts {
    pub(super) army: CountryDefinitionXmlContract,
    pub(super) card: CountryDefinitionXmlContract,
}

#[derive(Debug, Clone)]
pub(super) struct ImportedCountryDefinitions {
    pub(super) source_assets_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) contracts: CountryDefinitionContracts,
}

#[derive(Debug, Clone)]
pub(super) struct RelatedCountryDefinitionEdit {
    pub(super) before_working_copy_path: PathBuf,
    pub(super) after_working_copy_path: PathBuf,
    pub(super) before_contracts: CountryDefinitionContracts,
    pub(super) after_contracts: CountryDefinitionContracts,
    pub(super) before_armies: CanonicalArmyDefinitionCatalog,
    pub(super) after_armies: CanonicalArmyDefinitionCatalog,
    pub(super) before_cards: CanonicalCardDefinitionCatalog,
    pub(super) after_cards: CanonicalCardDefinitionCatalog,
}

#[derive(Debug)]
pub(super) struct MaterializedArmyDefinitionEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) contracts: CountryDefinitionContracts,
    pub(super) catalog: CanonicalArmyDefinitionCatalog,
    pub(super) changed: bool,
}

#[derive(Debug)]
pub(super) struct MaterializedCardDefinitionEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) contracts: CountryDefinitionContracts,
    pub(super) catalog: CanonicalCardDefinitionCatalog,
    pub(super) changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum CountryDefinitionGroupDecision {
    None,
    Create {
        target_key: String,
    },
    Clone {
        source_key: String,
        target_key: String,
    },
    Reuse {
        key: String,
    },
    Preserve {
        key: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CountryDefinitionDecision {
    pub(super) kind: CountryDefinitionKind,
    pub(super) file_name: &'static str,
    pub(super) decision: CountryDefinitionGroupDecision,
}

pub(super) fn prepare_project_country_definitions(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<Option<ImportedCountryDefinitions>, CommandError> {
    let presence = DEFINITION_FILES
        .iter()
        .map(|file_name| definition_file_presence(assets_root, file_name))
        .collect::<Result<Vec<_>, _>>()?;
    if presence.iter().all(|present| !present) {
        return Ok(None);
    }
    if presence.iter().any(|present| !present) {
        return Err(CommandError::new(
            "INCOMPLETE_COUNTRY_DEFINITIONS",
            "WC2 工程必须同时提供 armydef.xml 与 carddef.xml，不能只管理其中一份",
            false,
        ));
    }

    let source_assets_root = fs::canonicalize(assets_root).map_err(|error| {
        CommandError::new(
            "COUNTRY_DEFINITION_WORKING_COPY_FAILED",
            format!("无法规范化国家定义资产目录：{error}"),
            true,
        )
    })?;
    let source_contracts = inspect_country_definition_contracts(&source_assets_root)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(COUNTRY_DEFINITIONS_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    for file_name in DEFINITION_FILES {
        let bytes = read_source_definition(&source_assets_root, file_name)?;
        write_atomic(&transaction.staging_root().join(file_name), &bytes)?;
    }
    let copied_contracts = inspect_country_definition_contracts(transaction.staging_root())?;
    if copied_contracts != source_contracts {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家定义进入受控工作副本时文件身份发生变化",
            false,
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(Some(ImportedCountryDefinitions {
        source_assets_root,
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        contracts: source_contracts,
    }))
}

pub(super) fn restore_project_country_definitions(
    source_assets_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
) -> Result<ImportedCountryDefinitions, CommandError> {
    let contracts = inspect_country_definition_contracts(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect_country_definition_contracts(&saved_working_copy_path)?;
    }
    Ok(ImportedCountryDefinitions {
        source_assets_root,
        working_copy_path,
        saved_working_copy_path,
        contracts,
    })
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: COUNTRY_DEFINITIONS_IMPORT_ID,
        source_root: ManagedResourceSourceRoot::Assets,
        prepare: prepare_registered_country_definitions,
        restore: restore_registered_country_definitions,
    }
}

fn restore_registered_country_definitions(
    request: ManagedResourceRestoreRequest,
) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    restore_project_country_definitions(
        request.source_path,
        request.working_copy_path,
        request.saved_working_copy_path,
    )
    .map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>)
}

fn prepare_registered_country_definitions(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ManagedResourcePreparation, CommandError> {
    let resource =
        prepare_project_country_definitions(working_copy_root, assets_root, operation_id)?;
    let available = resource.is_some();
    Ok(ManagedResourcePreparation {
        resource: resource.map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>),
        capabilities: vec![CapabilityEntry {
            capability: "country-definition-working-copy".into(),
            status: if available {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Blocked
            },
            message: if available {
                "armydef.xml 与 carddef.xml 已作为项目级聚合进入受控工作副本".into()
            } else {
                "缺少完整国家定义表，不能创建或克隆国家定义组".into()
            },
        }],
        warnings: (!available)
            .then(|| {
                ValidationIssue::warning(
                    "COUNTRY_DEFINITION_WORKING_COPY_UNAVAILABLE",
                    "工程未同时提供 armydef.xml 与 carddef.xml；国家定义组创建和克隆保持阻断",
                )
            })
            .into_iter()
            .collect(),
    })
}

pub(super) fn managed_resource_descriptor(
    imported: &ImportedCountryDefinitions,
) -> ManagedProjectResourceDescriptor {
    ManagedProjectResourceDescriptor {
        resource_id: COUNTRY_DEFINITIONS_IMPORT_ID.into(),
        import_id: COUNTRY_DEFINITIONS_IMPORT_ID.into(),
        kind: "country-definitions".into(),
        format: COUNTRY_DEFINITIONS_FORMAT.into(),
        file_names: vec![
            imported.contracts.army.file_name.clone(),
            imported.contracts.card.file_name.clone(),
        ],
        exportable: true,
        export_blocked_reason: None,
        export_blocked_reason_key: None,
    }
}

pub(super) fn inspect_country_definition_contracts(
    root: &Path,
) -> Result<CountryDefinitionContracts, CommandError> {
    Ok(CountryDefinitionContracts {
        army: inspect_country_definition_xml(root, CountryDefinitionKind::Army)?,
        card: inspect_country_definition_xml(root, CountryDefinitionKind::Card)?,
    })
}

pub(super) fn inspect_army_definition_catalog(
    imported: &ImportedCountryDefinitions,
) -> Result<CanonicalArmyDefinitionCatalog, CommandError> {
    verify_imported_country_definitions(imported)?;
    inspect_army_definitions(&imported.working_copy_path)
}

pub(super) fn army_definition_resolves_for_runtime(
    catalog: &CanonicalArmyDefinitionCatalog,
    country_key: &str,
    army_type: &str,
) -> bool {
    let country_key = country_key.trim();
    let base_key = country_key.trim_end_matches(|character: char| character.is_ascii_digit());
    let runtime_id = runtime_army_type_id(army_type);
    catalog.groups.iter().filter(|group| {
        let key = group.country_id.trim();
        key.eq_ignore_ascii_case(country_key)
            || (!base_key.is_empty() && key.eq_ignore_ascii_case(base_key))
            || key.eq_ignore_ascii_case("others")
    })
        .flat_map(|group| &group.definitions)
        .any(|definition| definition.army_type == army_type
            || runtime_id.is_some_and(|id| runtime_army_type_id(&definition.army_type) == Some(id)))
        || (!army_type.is_empty() && army_type.bytes().all(|byte| byte.is_ascii_digit())
            && army_definition_resolves_for_runtime(catalog, country_key, "infantry"))
}

fn runtime_army_type_id(value: &str) -> Option<u32> {
    let built_in = match value {
        "infantry" | "步兵" => 0,
        "panzer" | "装甲车" => 1,
        "artillery" | "火炮" => 2,
        "rocket" | "rocketlauncher" | "火箭炮" => 3,
        "tank" | "坦克" => 4,
        "heavy tank" | "heavytank" | "重型坦克" => 5,
        "destroyer" | "驱逐舰" => 6,
        "cruiser" | "巡洋舰" => 7,
        "battleship" | "战列舰" => 8,
        "aircraft carrier" | "aircraftcarrier" | "航空母舰" => 9,
        "carrier" | "运输船" => 10,
        "airstrike" | "空袭" => 11,
        "bomber" | "轰炸机" => 12,
        "airborne" | "空降兵" => 13,
        "nuclearbomb" | "核弹" => 14,
        "eliteinfantry" | "精英步兵" => 15,
        _ => {
            let lower = value.to_ascii_lowercase();
            let suffix = lower.strip_prefix("customarmy")?;
            let index = suffix.parse::<u32>().ok().filter(|index| *index > 0)?;
            return 16u32.checked_add(index - 1);
        }
    };
    Some(built_in)
}

pub(super) fn inspect_card_definition_catalog(
    imported: &ImportedCountryDefinitions,
) -> Result<CanonicalCardDefinitionCatalog, CommandError> {
    verify_imported_country_definitions(imported)?;
    inspect_card_definitions(&imported.working_copy_path)
}

pub(super) fn materialize_army_definition_edit(
    working_copy_root: &Path,
    imported: &ImportedCountryDefinitions,
    operation_id: &str,
    mutation: &ArmyDefinitionMutation,
) -> Result<MaterializedArmyDefinitionEdit, CommandError> {
    verify_imported_country_definitions(imported)?;
    let before_catalog = inspect_army_definitions(&imported.working_copy_path)?;
    let state = encode_army_definition_mutation(&imported.working_copy_path, mutation)?;
    if state.catalog == before_catalog {
        return Ok(MaterializedArmyDefinitionEdit {
            working_copy_path: imported.working_copy_path.clone(),
            contracts: imported.contracts.clone(),
            catalog: before_catalog,
            changed: false,
        });
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(COUNTRY_DEFINITIONS_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    write_atomic(
        &transaction.staging_root().join(&state.relative_path),
        &state.bytes,
    )?;
    let contracts = inspect_country_definition_contracts(transaction.staging_root())?;
    if contracts.card != imported.contracts.card {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "兵种编辑事务意外改变了 carddef.xml",
            false,
        ));
    }
    let catalog = inspect_army_definitions(transaction.staging_root())?;
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedArmyDefinitionEdit {
        working_copy_path,
        contracts,
        catalog,
        changed: true,
    })
}

pub(super) fn materialize_card_definition_edit(
    working_copy_root: &Path,
    imported: &ImportedCountryDefinitions,
    operation_id: &str,
    mutation: &CardDefinitionMutation,
) -> Result<MaterializedCardDefinitionEdit, CommandError> {
    verify_imported_country_definitions(imported)?;
    let before_catalog = inspect_card_definitions(&imported.working_copy_path)?;
    let state = encode_card_definition_mutation(&imported.working_copy_path, mutation)?;
    if state.catalog == before_catalog {
        return Ok(MaterializedCardDefinitionEdit {
            working_copy_path: imported.working_copy_path.clone(),
            contracts: imported.contracts.clone(),
            catalog: before_catalog,
            changed: false,
        });
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(COUNTRY_DEFINITIONS_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    write_atomic(
        &transaction.staging_root().join(&state.relative_path),
        &state.bytes,
    )?;
    let contracts = inspect_country_definition_contracts(transaction.staging_root())?;
    if contracts.army != imported.contracts.army {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "卡片编辑事务意外改变了 armydef.xml",
            false,
        ));
    }
    let catalog = inspect_card_definitions(transaction.staging_root())?;
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedCardDefinitionEdit {
        working_copy_path,
        contracts,
        catalog,
        changed: true,
    })
}

pub(super) fn verify_imported_country_definitions(
    imported: &ImportedCountryDefinitions,
) -> Result<CountryDefinitionContracts, CommandError> {
    let actual = inspect_country_definition_contracts(&imported.working_copy_path)?;
    if actual != imported.contracts {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家定义工作副本的磁盘合约与注册状态不一致",
            false,
        ));
    }
    Ok(actual)
}

pub(super) fn country_definition_decisions(
    inventory: &CountryResourceInventory,
    change: &ScenarioCountryStructureChange,
    source: Option<&CanonicalScenarioCountry>,
    destination: Option<&CanonicalScenarioCountry>,
) -> [CountryDefinitionDecision; 2] {
    [
        definition_decision(
            CountryDefinitionKind::Army,
            "armydef.xml",
            &inventory.army_definition_groups,
            change,
            source,
            destination,
        ),
        definition_decision(
            CountryDefinitionKind::Card,
            "carddef.xml",
            &inventory.card_definition_groups,
            change,
            source,
            destination,
        ),
    ]
}

pub(super) fn encode_country_definition_decisions(
    imported: &ImportedCountryDefinitions,
    decisions: &[CountryDefinitionDecision],
) -> Result<Vec<CountryDefinitionXmlStateFile>, CommandError> {
    verify_imported_country_definitions(imported)?;
    decisions
        .iter()
        .filter_map(|decision| {
            let mutation = match &decision.decision {
                CountryDefinitionGroupDecision::Create { target_key } => {
                    CountryDefinitionGroupMutation::CreateEmpty {
                        target_key: target_key.clone(),
                    }
                }
                CountryDefinitionGroupDecision::Clone {
                    source_key,
                    target_key,
                } => CountryDefinitionGroupMutation::Clone {
                    source_key: source_key.clone(),
                    target_key: target_key.clone(),
                },
                CountryDefinitionGroupDecision::None
                | CountryDefinitionGroupDecision::Reuse { .. }
                | CountryDefinitionGroupDecision::Preserve { .. } => return None,
            };
            let contract = match decision.kind {
                CountryDefinitionKind::Army => &imported.contracts.army,
                CountryDefinitionKind::Card => &imported.contracts.card,
            };
            Some(encode_country_definition_group(
                &imported.working_copy_path,
                contract,
                &mutation,
            ))
        })
        .collect()
}

pub(super) fn verify_definition_decisions(
    before: &CountryDefinitionContracts,
    after: &CountryDefinitionContracts,
    decisions: &[CountryDefinitionDecision],
) -> Result<(), CommandError> {
    for decision in decisions {
        let (before_contract, after_contract) = match decision.kind {
            CountryDefinitionKind::Army => (&before.army, &after.army),
            CountryDefinitionKind::Card => (&before.card, &after.card),
        };
        let mut expected_groups = before_contract.groups.clone();
        match &decision.decision {
            CountryDefinitionGroupDecision::Create { target_key }
            | CountryDefinitionGroupDecision::Clone { target_key, .. } => {
                expected_groups.insert(target_key.clone());
            }
            CountryDefinitionGroupDecision::None
            | CountryDefinitionGroupDecision::Reuse { .. }
            | CountryDefinitionGroupDecision::Preserve { .. } => {}
        }
        if after_contract.groups != expected_groups {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                format!(
                    "{} 的国家定义组集合与国家结构计划不一致",
                    decision.file_name
                ),
                false,
            ));
        }
    }
    Ok(())
}

pub(super) fn country_definition_state_files(
    imported: &ImportedCountryDefinitions,
) -> Result<Vec<CountryDefinitionXmlStateFile>, CommandError> {
    verify_imported_country_definitions(imported)?;
    DEFINITION_FILES
        .iter()
        .map(|file_name| {
            Ok(CountryDefinitionXmlStateFile {
                relative_path: (*file_name).to_owned(),
                bytes: read_source_definition(&imported.working_copy_path, file_name)?,
            })
        })
        .collect()
}

pub(super) fn export_country_definitions(
    imported: &ImportedCountryDefinitions,
    target: &Path,
    transaction_root: &Path,
    operation_id: &str,
) -> Result<ManagedResourceExportReceipt, CommandError> {
    let state_files = country_definition_state_files(imported)?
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
            resource_label: "国家定义聚合",
            backup_issue_code: "COUNTRY_DEFINITION_EXPORT_BACKUP_RETAINED",
            target,
            transaction_root,
            operation_id,
            protected_roots: &protected_roots,
            state_files,
        },
        |staging_root| {
            let staged_contracts = inspect_country_definition_contracts(staging_root)?;
            if staged_contracts != imported.contracts {
                return Err(CommandError::new(
                    "EXPORT_VERIFICATION_FAILED",
                    "国家定义导出暂存内容与受控工作副本合约不一致",
                    false,
                ));
            }
            Ok(())
        },
    )
}

impl ManagedProjectResource for ImportedCountryDefinitions {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        managed_resource_descriptor(self)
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
        verify_imported_country_definitions(self)?;
        Ok(ValidationIssue::info(
            "COUNTRY_DEFINITION_WORKING_COPY_VALID",
            "项目级 armydef.xml 与 carddef.xml 已通过 SHA-256、XML 安全边界和组集合复检",
        ))
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        country_definition_state_files(self).map(|files| {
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
        let staged = inspect_country_definition_contracts(root)?;
        if staged != self.contracts {
            return Err(CommandError::new(
                "DEPLOYMENT_VERIFICATION_FAILED",
                "部署暂存目录中的国家定义与受控工作副本合约不一致",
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
        export_country_definitions(self, target, transaction_root, operation_id)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

fn definition_decision(
    kind: CountryDefinitionKind,
    file_name: &'static str,
    groups: &BTreeSet<String>,
    change: &ScenarioCountryStructureChange,
    source: Option<&CanonicalScenarioCountry>,
    destination: Option<&CanonicalScenarioCountry>,
) -> CountryDefinitionDecision {
    let source_keys = source.map(resource_keys).unwrap_or_default();
    let destination_keys = destination.map(resource_keys).unwrap_or_default();
    let source_group = source_keys.iter().find(|key| groups.contains(*key));
    let destination_group = destination_keys.iter().find(|key| groups.contains(*key));
    let decision = match change {
        ScenarioCountryStructureChange::Add { .. } => destination_group.map_or_else(
            || CountryDefinitionGroupDecision::Create {
                target_key: destination_keys.first().cloned().unwrap_or_default(),
            },
            |key| CountryDefinitionGroupDecision::Reuse { key: key.clone() },
        ),
        ScenarioCountryStructureChange::Rename { .. } => match source_group {
            None => CountryDefinitionGroupDecision::None,
            Some(source_group) if destination_keys.iter().any(|key| key == source_group) => {
                CountryDefinitionGroupDecision::Preserve {
                    key: source_group.clone(),
                }
            }
            Some(source_group) => destination_group.map_or_else(
                || CountryDefinitionGroupDecision::Clone {
                    source_key: source_group.clone(),
                    target_key: destination_keys.first().cloned().unwrap_or_default(),
                },
                |key| CountryDefinitionGroupDecision::Reuse { key: key.clone() },
            ),
        },
        ScenarioCountryStructureChange::Remove { .. }
        | ScenarioCountryStructureChange::RemoveAndReassign { .. } => source_group.map_or(
            CountryDefinitionGroupDecision::None,
            |key| CountryDefinitionGroupDecision::Preserve { key: key.clone() },
        ),
    };
    CountryDefinitionDecision {
        kind,
        file_name,
        decision,
    }
}

fn resource_keys(country: &CanonicalScenarioCountry) -> Vec<String> {
    let mut values = Vec::new();
    for value in [&country.name, &country.id] {
        let value = value.trim();
        if !value.is_empty() && !values.iter().any(|existing| existing == value) {
            values.push(value.to_owned());
        }
    }
    values
}

fn definition_file_presence(root: &Path, file_name: &str) -> Result<bool, CommandError> {
    match fs::symlink_metadata(root.join(file_name)) {
        Ok(metadata) if !metadata.file_type().is_symlink() && metadata.is_file() => Ok(true),
        Ok(_) => Err(CommandError::new(
            "INVALID_COUNTRY_DEFINITION",
            format!("{file_name} 必须是非符号链接普通文件"),
            false,
        )),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(CommandError::new(
            "COUNTRY_DEFINITION_WORKING_COPY_FAILED",
            format!("无法读取 {file_name}：{error}"),
            true,
        )),
    }
}

fn read_source_definition(root: &Path, file_name: &str) -> Result<Vec<u8>, CommandError> {
    let canonical_root = fs::canonicalize(root).map_err(|error| {
        CommandError::new(
            "COUNTRY_DEFINITION_WORKING_COPY_FAILED",
            format!("无法规范化国家定义目录：{error}"),
            true,
        )
    })?;
    let path = canonical_root.join(file_name);
    let metadata = fs::symlink_metadata(&path).map_err(|error| {
        CommandError::new(
            "COUNTRY_DEFINITION_WORKING_COPY_FAILED",
            format!("无法读取 {file_name}：{error}"),
            true,
        )
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(CommandError::new(
            "INVALID_COUNTRY_DEFINITION",
            format!("{file_name} 必须是非符号链接普通文件"),
            false,
        ));
    }
    let canonical = fs::canonicalize(&path).map_err(|error| {
        CommandError::new(
            "COUNTRY_DEFINITION_WORKING_COPY_FAILED",
            format!("无法规范化 {file_name}：{error}"),
            true,
        )
    })?;
    if canonical.parent() != Some(canonical_root.as_path()) {
        return Err(CommandError::new(
            "UNSAFE_PATH",
            format!("{file_name} 越出国家定义工作副本"),
            false,
        ));
    }
    fs::read(canonical).map_err(|error| {
        CommandError::new(
            "COUNTRY_DEFINITION_WORKING_COPY_FAILED",
            format!("无法读取 {file_name}：{error}"),
            true,
        )
    })
}
