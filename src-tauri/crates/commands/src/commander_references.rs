use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

use adapters::{
    battle_dialogue_string_key, commander_references_from_scenario,
    inspect_scenario_for_commander_references, inspect_tutorial_commander_references,
    TUTORIAL_SCENARIO_FILE,
};
use domain::{
    CanonicalCommanderIdentityIndex, CanonicalCommanderReference, CanonicalCommanderReferenceIndex,
    CanonicalScenario, CommanderOperationBlocker, CommanderOperationGate,
    CommanderReferenceIndexUpdate, CommanderReferenceKind, CommanderStructuralOperation,
    IssueLevel, ScenarioCountryResourceSummary, ScenarioResourceDescriptor, ValidationIssue,
};

use crate::{
    commander_definitions::{ImportedCommanderDefinitions, COMMANDER_DEFINITIONS_IMPORT_ID},
    general_portraits::{ImportedGeneralPortraits, GENERAL_PORTRAITS_IMPORT_ID},
    managed_resources::ManagedResourceRegistry,
    string_tables::{ImportedStringTables, STRING_TABLES_IMPORT_ID},
    tutorial_commander_references::{
        ImportedTutorialCommanderReferences, IMPORT_ID as TUTORIAL_COMMANDER_REFERENCES_IMPORT_ID,
    },
    ImportedScenario,
};

pub(super) const COMMANDER_REFERENCE_INDEX_RESOURCE_ID: &str = "project-commander-reference-index";

const ASSETS_PREFIX: &str = "app/src/main/assets";
const MAX_COMMANDER_REFERENCES: usize = 50_000;
const MAX_COMMANDER_IDENTITIES: usize = 4_096;
const MAX_EXPECTED_DIALOGUE_KEYS: usize = 4_096;
const MAX_INDEX_ISSUES: usize = 512;

#[derive(Debug, Clone)]
struct ExpectedDialogueKey {
    identity: String,
    key: String,
    scenario_path: String,
    dialogue_index: usize,
}

#[derive(Debug, Default)]
struct IdentityAccumulator {
    definition_present: bool,
    portrait_present: bool,
    definition_country: Option<String>,
    country_reference_count: usize,
    dialogue_reference_count: usize,
    tutorial_reference_count: usize,
    string_key_reference_count: usize,
    usage_reference_count: usize,
    total_reference_count: usize,
}

pub(super) fn build(
    root: &Path,
    scenario_resources: &mut [ScenarioResourceDescriptor],
    imported_scenarios: &BTreeMap<String, ImportedScenario>,
    managed_resources: &ManagedResourceRegistry,
) -> CanonicalCommanderReferenceIndex {
    build_with_catalog(root, scenario_resources, imported_scenarios, managed_resources, None)
}

pub(super) type CatalogInspections = BTreeMap<String, Result<
    (CanonicalScenario, Result<domain::ScenarioWorldWrapEligibility, domain::CommandError>),
    domain::CommandError,
>>;

fn inspect_catalog_source(descriptor: &ScenarioResourceDescriptor) -> Result<
    (CanonicalScenario, Result<domain::ScenarioWorldWrapEligibility, domain::CommandError>),
    domain::CommandError,
> {
    let source_path = PathBuf::from(&descriptor.artifact_path);
    inspect_scenario_for_commander_references(&source_path).map(|scenario| {
        let eligibility = adapters::inspect_scenario_runtime(&source_path, &scenario)
            .map(|runtime| runtime.eligibility);
        (scenario, eligibility)
    })
}

pub(super) fn inspect_catalog_sources(descriptors: &[ScenarioResourceDescriptor]) -> CatalogInspections {
    std::thread::scope(|scope| {
        let chunk_size = descriptors.len().max(1).div_ceil(4);
        let workers = descriptors.chunks(chunk_size).map(|chunk| scope.spawn(move || {
            chunk.iter().map(|descriptor| (descriptor.artifact_path.clone(), inspect_catalog_source(descriptor)))
                .collect::<Vec<_>>()
        })).collect::<Vec<_>>();
        workers.into_iter().flat_map(|worker| worker.join().expect("剧本目录解析线程意外终止"))
            .collect()
    })
}

pub(super) fn build_with_catalog(
    root: &Path,
    scenario_resources: &mut [ScenarioResourceDescriptor],
    imported_scenarios: &BTreeMap<String, ImportedScenario>,
    managed_resources: &ManagedResourceRegistry,
    preloaded: Option<&CatalogInspections>,
) -> CanonicalCommanderReferenceIndex {
    let mut complete = true;
    let mut references = Vec::new();
    let mut issues = Vec::new();
    let mut expected_dialogue_keys = Vec::new();
    let mut definitions = BTreeSet::new();
    let mut portraits = BTreeSet::new();
    let mut definition_countries = BTreeMap::new();

    match managed_resources
        .get_typed::<ImportedCommanderDefinitions>(COMMANDER_DEFINITIONS_IMPORT_ID)
    {
        Some(resource) if resource.project.initialized => {
            for (index, commander) in resource.project.commanders.iter().enumerate() {
                definitions.insert(commander.name.clone());
                definition_countries.insert(commander.name.clone(), commander.country.clone());
                append_reference(
                    &mut references,
                    &mut issues,
                    &mut complete,
                    CanonicalCommanderReference {
                        identity: commander.name.clone(),
                        kind: CommanderReferenceKind::CommanderDefinition,
                        resource_path: asset_path("commanderdef.xml"),
                        locator: format!("commanders[{index}]"),
                    },
                );
            }
        }
        _ => {
            complete = false;
            append_issue(
                &mut issues,
                ValidationIssue::error(
                    "COMMANDER_DEFINITIONS_UNAVAILABLE",
                    "无法建立完整指挥官引用索引：commanderdef.xml 不可用",
                )
                .localized("commander-definitions.references.issue.definitions-unavailable"),
            );
        }
    }

    match managed_resources.get_typed::<ImportedGeneralPortraits>(GENERAL_PORTRAITS_IMPORT_ID) {
        Some(resource) if resource.inspection.project.initialized => {
            if !resource.inspection.project.complete {
                complete = false;
                append_issue(
                    &mut issues,
                    ValidationIssue::error(
                        "GENERAL_PORTRAIT_INVENTORY_INCOMPLETE",
                        "generalphotos.xml 或将领立绘库存不完整，引用索引不能证明全部对话身份可解析",
                    )
                    .localized("commander-definitions.references.issue.portraits-incomplete"),
                );
            }
            for (index, portrait) in resource.inspection.project.portraits.iter().enumerate() {
                portraits.insert(portrait.name.clone());
                append_reference(
                    &mut references,
                    &mut issues,
                    &mut complete,
                    CanonicalCommanderReference {
                        identity: portrait.name.clone(),
                        kind: CommanderReferenceKind::GeneralPortrait,
                        resource_path: asset_path("generalphotos.xml"),
                        locator: format!("portraits[{index}]"),
                    },
                );
            }
        }
        _ => {
            complete = false;
            append_issue(
                &mut issues,
                ValidationIssue::error(
                    "GENERAL_PORTRAITS_UNAVAILABLE",
                    "无法建立完整指挥官引用索引：generalphotos.xml 不可用",
                )
                .localized("commander-definitions.references.issue.portraits-unavailable"),
            );
        }
    }

    let mut indexed_scenario_document_count = 0usize;
    
    
    let inspections = std::thread::scope(|scope| {
        let chunk_size = scenario_resources.len().max(1).div_ceil(4);
        let workers = scenario_resources.chunks(chunk_size).map(|chunk| scope.spawn(move || {
            chunk.iter().map(|descriptor| {
                if let Some(imported) = imported_scenarios.values()
                    .find(|imported| source_identity_matches(root, descriptor, &imported.source_path)) {
                    return Cow::Owned(Ok((imported.scenario.clone(), Ok(imported.world_wrap_eligibility.clone()))));
                }
                preloaded.and_then(|catalog| catalog.get(&descriptor.artifact_path)).map(Cow::Borrowed)
                    .unwrap_or_else(|| Cow::Owned(inspect_catalog_source(descriptor)))
            }).collect::<Vec<_>>()
        })).collect::<Vec<_>>();
        workers.into_iter().flat_map(|worker| worker.join().expect("剧本目录解析线程意外终止"))
            .collect::<Vec<_>>()
    });
    for (descriptor, inspection) in scenario_resources.iter_mut().zip(&inspections) {
        match inspection.as_ref() {
            Ok((scenario, eligibility)) => {
                indexed_scenario_document_count = indexed_scenario_document_count.saturating_add(1);
                descriptor.countries = scenario_country_summaries(scenario);
                
                
                descriptor.catalog_preview = match eligibility {
                    Ok(world_wrap_eligibility) => Some(domain::ScenarioCatalogPreview {
                        scenario: scenario.into(), world_wrap_eligibility: world_wrap_eligibility.clone(),
                    }),
                    Err(error) => {
                        append_issue(&mut issues, ValidationIssue::warning(
                            "SCENARIO_CATALOG_PREVIEW_FAILED",
                            format!("无法读取剧本 {} 的目录预览：{}", descriptor.file_name, error.message),
                        ));
                        None
                    }
                };
                for reference in
                    commander_references_from_scenario(scenario, &descriptor.relative_path, false)
                {
                    append_reference(&mut references, &mut issues, &mut complete, reference);
                }
                for (dialogue_index, dialogue) in scenario.dialogues.iter().enumerate() {
                    let Some(key) = battle_dialogue_string_key(scenario, dialogue) else {
                        continue;
                    };
                    if expected_dialogue_keys.len() >= MAX_EXPECTED_DIALOGUE_KEYS {
                        complete = false;
                        append_issue(
                            &mut issues,
                            ValidationIssue::error(
                                "COMMANDER_DIALOGUE_KEY_LIMIT_EXCEEDED",
                                "战役对话本地化 key 数量超过索引安全上限",
                            )
                            .localized("commander-definitions.references.issue.dialogue-key-limit"),
                        );
                        break;
                    }
                    expected_dialogue_keys.push(ExpectedDialogueKey {
                        identity: dialogue.commander.clone(),
                        key,
                        scenario_path: descriptor.relative_path.clone(),
                        dialogue_index,
                    });
                }
            }
            Err(error) => {
                descriptor.countries.clear();
                descriptor.catalog_preview = None;
                complete = false;
                let mut issue = ValidationIssue::error(
                    "COMMANDER_SCENARIO_REFERENCE_SCAN_FAILED",
                    format!(
                        "无法检查场景 {} 的指挥官引用：{}",
                        descriptor.file_name, error.message
                    ),
                )
                .localized("commander-definitions.references.issue.scenario-scan-failed")
                .message_param("fileName", &descriptor.file_name)
                .message_param("reason", error.message.clone());
                issue.field = Some(format!("commanderReferences.{}", descriptor.file_name));
                append_issue(&mut issues, issue);
            }
        }
    }

    let tutorial_path = root
        .join("app/src/main/assets")
        .join(TUTORIAL_SCENARIO_FILE);
    let managed_tutorial = managed_resources
        .get_typed::<ImportedTutorialCommanderReferences>(TUTORIAL_COMMANDER_REFERENCES_IMPORT_ID);
    let tutorial_document_present = managed_tutorial.is_some() || tutorial_path.exists();
    let tutorial_references = managed_tutorial
        .map(|resource| Ok(resource.inspection.references.clone()))
        .unwrap_or_else(|| {
            inspect_tutorial_commander_references(
                &tutorial_path,
                &asset_path(TUTORIAL_SCENARIO_FILE),
            )
        });
    if tutorial_document_present {
        match tutorial_references {
            Ok(tutorial_references) => {
                for reference in tutorial_references {
                    append_reference(&mut references, &mut issues, &mut complete, reference);
                }
            }
            Err(error) => {
                complete = false;
                let mut issue = ValidationIssue::error(
                    "COMMANDER_TUTORIAL_REFERENCE_SCAN_FAILED",
                    format!("无法检查 tutorails.xml 的指挥官引用：{}", error.message),
                )
                .localized("commander-definitions.references.issue.tutorial-scan-failed")
                .message_param("reason", error.message);
                issue.field = Some("commanderReferences.tutorails.xml".into());
                append_issue(&mut issues, issue);
            }
        }
    } else {
        complete = false;
        let mut issue = ValidationIssue::error(
            "COMMANDER_TUTORIAL_REFERENCE_MISSING",
            "tutorails.xml 不存在，无法证明教程中的指挥官引用完整",
        )
        .localized("commander-definitions.references.issue.tutorial-missing");
        issue.field = Some("commanderReferences.tutorails.xml".into());
        append_issue(&mut issues, issue);
    }

    let string_table_document_count = match managed_resources
        .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
    {
        Some(resource) => {
            let project = &resource.inspection.project;
            if !project.complete {
                complete = false;
                append_issue(
                    &mut issues,
                    ValidationIssue::error(
                        "COMMANDER_STRING_TABLE_INVENTORY_INCOMPLETE",
                        "字符串表库存不完整，无法证明全部战役对话 key 均已覆盖",
                    )
                    .localized("commander-definitions.references.issue.strings-incomplete"),
                );
            }
            for document in &project.documents {
                let entry_indexes = document
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(index, entry)| (entry.key.as_str(), index))
                    .collect::<BTreeMap<_, _>>();
                for expected in &expected_dialogue_keys {
                    if let Some(entry_index) = entry_indexes.get(expected.key.as_str()) {
                        append_reference(
                            &mut references,
                            &mut issues,
                            &mut complete,
                            CanonicalCommanderReference {
                                identity: expected.identity.clone(),
                                kind: CommanderReferenceKind::StringTableKey,
                                resource_path: asset_path(&document.file_name),
                                locator: format!("entries[{entry_index}].key"),
                            },
                        );
                    } else {
                        let mut issue = ValidationIssue::error(
                            "COMMANDER_DIALOGUE_STRING_KEY_MISSING",
                            format!("{} 缺少战役对话 key {}", document.file_name, expected.key),
                        )
                        .localized("commander-definitions.references.issue.dialogue-key-missing")
                        .message_param("fileName", &document.file_name)
                        .message_param("key", &expected.key)
                        .message_param("scenarioPath", &expected.scenario_path)
                        .message_param("dialogueIndex", expected.dialogue_index);
                        issue.field = Some(format!(
                            "commanderReferences.{}.entries",
                            document.file_name
                        ));
                        append_issue(&mut issues, issue);
                    }
                }
            }
            project.documents.len()
        }
        None => {
            complete = false;
            append_issue(
                &mut issues,
                ValidationIssue::error(
                    "COMMANDER_STRING_TABLES_UNAVAILABLE",
                    "无法建立完整指挥官引用索引：字符串表聚合不可用",
                )
                .localized("commander-definitions.references.issue.strings-unavailable"),
            );
            0
        }
    };

    report_unresolved_references(&references, &definitions, &portraits, &mut issues);
    references.sort();

    let mut identity_accumulators = BTreeMap::<String, IdentityAccumulator>::new();
    for reference in &references {
        if identity_accumulators.len() >= MAX_COMMANDER_IDENTITIES
            && !identity_accumulators.contains_key(&reference.identity)
        {
            complete = false;
            append_issue(
                &mut issues,
                ValidationIssue::error(
                    "COMMANDER_IDENTITY_LIMIT_EXCEEDED",
                    "指挥官身份数量超过索引安全上限",
                )
                .localized("commander-definitions.references.issue.identity-limit"),
            );
            continue;
        }
        let accumulator = identity_accumulators
            .entry(reference.identity.clone())
            .or_default();
        accumulator.total_reference_count = accumulator.total_reference_count.saturating_add(1);
        match reference.kind {
            CommanderReferenceKind::CommanderDefinition => {
                accumulator.definition_present = true;
                accumulator.definition_country =
                    definition_countries.get(&reference.identity).cloned();
            }
            CommanderReferenceKind::GeneralPortrait => accumulator.portrait_present = true,
            CommanderReferenceKind::ScenarioCountry => {
                accumulator.country_reference_count =
                    accumulator.country_reference_count.saturating_add(1);
                accumulator.usage_reference_count =
                    accumulator.usage_reference_count.saturating_add(1);
            }
            CommanderReferenceKind::ScenarioArmyPortrait => {
                accumulator.usage_reference_count = accumulator.usage_reference_count.saturating_add(1);
            }
            CommanderReferenceKind::ScenarioDialogue => {
                accumulator.dialogue_reference_count =
                    accumulator.dialogue_reference_count.saturating_add(1);
                accumulator.usage_reference_count =
                    accumulator.usage_reference_count.saturating_add(1);
            }
            CommanderReferenceKind::TutorialCountry => {
                accumulator.country_reference_count =
                    accumulator.country_reference_count.saturating_add(1);
                accumulator.tutorial_reference_count =
                    accumulator.tutorial_reference_count.saturating_add(1);
                accumulator.usage_reference_count =
                    accumulator.usage_reference_count.saturating_add(1);
            }
            CommanderReferenceKind::TutorialDialogue => {
                accumulator.dialogue_reference_count =
                    accumulator.dialogue_reference_count.saturating_add(1);
                accumulator.tutorial_reference_count =
                    accumulator.tutorial_reference_count.saturating_add(1);
                accumulator.usage_reference_count =
                    accumulator.usage_reference_count.saturating_add(1);
            }
            CommanderReferenceKind::StringTableKey => {
                accumulator.string_key_reference_count =
                    accumulator.string_key_reference_count.saturating_add(1);
                accumulator.usage_reference_count =
                    accumulator.usage_reference_count.saturating_add(1);
            }
        }
    }

    let consistent = !issues.iter().any(|issue| issue.level == IssueLevel::Error);
    let identities = identity_accumulators
        .into_iter()
        .map(|(name, accumulator)| CanonicalCommanderIdentityIndex {
            operation_gates: operation_gates(
                accumulator.definition_present,
                accumulator.portrait_present,
                accumulator.usage_reference_count,
                complete,
                consistent,
            ),
            name,
            definition_present: accumulator.definition_present,
            portrait_present: accumulator.portrait_present,
            definition_country: accumulator.definition_country,
            country_reference_count: accumulator.country_reference_count,
            dialogue_reference_count: accumulator.dialogue_reference_count,
            tutorial_reference_count: accumulator.tutorial_reference_count,
            string_key_reference_count: accumulator.string_key_reference_count,
            usage_reference_count: accumulator.usage_reference_count,
            total_reference_count: accumulator.total_reference_count,
        })
        .collect();

    CanonicalCommanderReferenceIndex {
        complete,
        consistent,
        scenario_document_count: scenario_resources.len(),
        indexed_scenario_document_count,
        tutorial_document_present,
        string_table_document_count,
        identities,
        references,
        issues,
    }
}

fn scenario_country_summaries(scenario: &CanonicalScenario) -> Vec<ScenarioCountryResourceSummary> {
    let mut stats = BTreeMap::<&str, (usize, usize)>::new();
    for area in scenario.areas.values() {
        let entry = stats.entry(area.country_id.as_str()).or_default();
        entry.0 = entry.0.saturating_add(1);
        entry.1 = entry.1.saturating_add(area.armies.len());
    }
    scenario
        .countries
        .iter()
        .map(|country| {
            let (area_count, army_count) =
                stats.get(country.id.as_str()).copied().unwrap_or_default();
            ScenarioCountryResourceSummary {
                country: country.clone(),
                area_count,
                army_count,
            }
        })
        .collect()
}

pub(super) fn update(index: CanonicalCommanderReferenceIndex) -> CommanderReferenceIndexUpdate {
    CommanderReferenceIndexUpdate {
        resource_id: COMMANDER_REFERENCE_INDEX_RESOURCE_ID.into(),
        index,
    }
}

fn report_unresolved_references(
    references: &[CanonicalCommanderReference],
    definitions: &BTreeSet<String>,
    portraits: &BTreeSet<String>,
    issues: &mut Vec<ValidationIssue>,
) {
    let mut unresolved_definitions = BTreeSet::new();
    let mut unresolved_portraits = BTreeSet::new();
    for reference in references {
        match reference.kind {
            CommanderReferenceKind::ScenarioCountry | CommanderReferenceKind::TutorialCountry
                if !definitions.contains(&reference.identity) =>
            {
                unresolved_definitions.insert(reference.identity.clone());
            }
            CommanderReferenceKind::ScenarioDialogue | CommanderReferenceKind::TutorialDialogue
                if !portraits.contains(&reference.identity) =>
            {
                unresolved_portraits.insert(reference.identity.clone());
            }
            _ => {}
        }
    }
    for identity in unresolved_definitions {
        append_issue(
            issues,
            ValidationIssue::error(
                "COMMANDER_COUNTRY_REFERENCE_UNRESOLVED",
                format!("国家 commander 引用 {identity} 在 commanderdef.xml 中不存在"),
            )
            .localized("commander-definitions.references.issue.country-unresolved")
            .message_param("identity", identity),
        );
    }
    for identity in unresolved_portraits {
        append_issue(
            issues,
            ValidationIssue::error(
                "COMMANDER_DIALOGUE_REFERENCE_UNRESOLVED",
                format!("对话 commander 引用 {identity} 在 generalphotos.xml 中不存在"),
            )
            .localized("commander-definitions.references.issue.dialogue-unresolved")
            .message_param("identity", identity),
        );
    }
}

fn operation_gates(
    definition_present: bool,
    portrait_present: bool,
    usage_reference_count: usize,
    complete: bool,
    consistent: bool,
) -> Vec<CommanderOperationGate> {
    [
        CommanderStructuralOperation::Rename,
        CommanderStructuralOperation::Remove,
        CommanderStructuralOperation::CountryMigration,
    ]
    .into_iter()
    .map(|operation| {
        let mut blockers = Vec::new();
        if !complete {
            blockers.push(blocker(
                "COMMANDER_REFERENCE_INDEX_INCOMPLETE",
                "全局引用索引尚不完整",
                "commander-definitions.references.blocker.index-incomplete",
            ));
        }
        if !consistent {
            blockers.push(blocker(
                "COMMANDER_REFERENCE_INDEX_INCONSISTENT",
                "全局引用索引包含未解析引用或缺失本地化 key",
                "commander-definitions.references.blocker.index-inconsistent",
            ));
        }
        if operation == CommanderStructuralOperation::Remove && usage_reference_count > 0 {
            let mut in_use = blocker(
                "COMMANDER_IDENTITY_IN_USE",
                "当前身份仍被项目资源引用",
                "commander-definitions.references.blocker.identity-in-use",
            );
            in_use
                .message_params
                .insert("count".into(), usage_reference_count.to_string());
            blockers.push(in_use);
        }
        if operation == CommanderStructuralOperation::CountryMigration && !definition_present {
            blockers.push(blocker(
                "COMMANDER_DEFINITION_REQUIRED",
                "国家归属迁移要求现有 commanderdef.xml 身份",
                "commander-definitions.references.blocker.definition-required",
            ));
        }
        if operation == CommanderStructuralOperation::Rename {
            if !definition_present {
                blockers.push(blocker(
                    "COMMANDER_DEFINITION_REQUIRED",
                    "身份重命名要求现有 commanderdef.xml 身份",
                    "commander-definitions.references.blocker.definition-required",
                ));
            }
            if !portrait_present {
                blockers.push(blocker(
                    "COMMANDER_PORTRAIT_REQUIRED",
                    "身份重命名要求现有 generalphotos.xml 身份",
                    "commander-definitions.references.blocker.portrait-required",
                ));
            }
        } else {
            blockers.push(blocker(
                "COMMANDER_RUNTIME_SAVE_SEMANTICS_UNVERIFIED",
                "WC2 存档中的指挥官身份与国家归属迁移语义尚未验证",
                "commander-definitions.references.blocker.runtime-unverified",
            ));
            blockers.push(blocker(
                "COMMANDER_STRUCTURAL_WRITER_NOT_IMPLEMENTED",
                "跨资源的删除或国家迁移 writer 尚未实现",
                "commander-definitions.references.blocker.writer-missing",
            ));
        }
        CommanderOperationGate {
            operation,
            supported: blockers.is_empty(),
            blockers,
        }
    })
    .collect()
}

fn blocker(code: &str, message: &str, message_key: &str) -> CommanderOperationBlocker {
    CommanderOperationBlocker {
        code: code.into(),
        message: message.into(),
        message_key: Some(message_key.into()),
        message_params: BTreeMap::new(),
    }
}

fn append_reference(
    references: &mut Vec<CanonicalCommanderReference>,
    issues: &mut Vec<ValidationIssue>,
    complete: &mut bool,
    reference: CanonicalCommanderReference,
) {
    if references.len() < MAX_COMMANDER_REFERENCES {
        references.push(reference);
        return;
    }
    *complete = false;
    if !issues
        .iter()
        .any(|issue| issue.code == "COMMANDER_REFERENCE_LIMIT_EXCEEDED")
    {
        append_issue(
            issues,
            ValidationIssue::error(
                "COMMANDER_REFERENCE_LIMIT_EXCEEDED",
                "指挥官引用数量超过索引安全上限，剩余引用未进入投影",
            )
            .localized("commander-definitions.references.issue.reference-limit"),
        );
    }
}

fn append_issue(issues: &mut Vec<ValidationIssue>, issue: ValidationIssue) {
    if issues.len() < MAX_INDEX_ISSUES {
        issues.push(issue);
        return;
    }
    if issues
        .last()
        .is_some_and(|last| last.code == "COMMANDER_REFERENCE_ISSUES_TRUNCATED")
    {
        return;
    }
    issues.pop();
    issues.push(
        ValidationIssue::error(
            "COMMANDER_REFERENCE_ISSUES_TRUNCATED",
            "指挥官引用诊断超过安全上限，详细问题已截断",
        )
        .localized("commander-definitions.references.issue.issues-truncated"),
    );
}

fn asset_path(file_name: &str) -> String {
    format!("{ASSETS_PREFIX}/{file_name}")
}

fn source_identity_matches(root: &Path, descriptor: &ScenarioResourceDescriptor, source: &Path) -> bool {
    let relative = asset_path(&descriptor.file_name);
    let logical_source = root.join("app").join("src").join("main").join("assets").join(&descriptor.file_name);
    Path::new(&descriptor.file_name).components().count() == 1
        && descriptor.resource_id == relative && descriptor.relative_path == relative
        && same_path(source, &logical_source)
}

fn same_path(left: &Path, right: &Path) -> bool {
    #[cfg(windows)]
    {
        left.to_string_lossy()
            .eq_ignore_ascii_case(&right.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        left == right
    }
}
