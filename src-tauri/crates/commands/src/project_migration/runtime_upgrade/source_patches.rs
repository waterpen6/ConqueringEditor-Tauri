use super::*;
use super::source_catalog::{Catalog, PATCH_FILE};

const RECEIPT: &str = ".conquering-editor/runtime-source-merge-v1.json";


const LEGACY_ADDITIONS: &[&str] = &[PATCH_FILE, "app/src/main/cpp/code/LlmCommander.cpp", "app/src/main/cpp/code/LlmCommander.h",
        "app/src/main/cpp/code/LlmTactics.cpp", "app/src/main/cpp/code/LlmTactics.h",
        "app/src/main/cpp/code/LlmIntelligence.cpp", "app/src/main/cpp/code/LlmIntelligence.h",
        "app/src/main/java/com/easytech/wc2/LlmWireState.java",
        "app/src/main/java/com/easytech/wc2/LlmActionBatch.java",
        "app/src/main/cpp/code/ai/AIRangedSafety.cpp", "app/src/main/cpp/code/ai/AIRangedSafety.h",
        "app/src/main/cpp/code/ai/AIPlanningCache.cpp", "app/src/main/cpp/code/ai/AIPlanningCache.h",
        "app/src/main/cpp/code/ai/AICombatOdds.cpp", "app/src/main/cpp/code/ai/AICombatOdds.h",
        "app/src/main/cpp/code/ai/AICardPlanning.cpp", "app/src/main/cpp/code/ai/AICardPlanning.h",
        "app/src/main/cpp/code/ai/AICampaign.h", "app/src/main/cpp/code/ai/AICampaign.cpp",
        "app/src/main/cpp/code/ai/AICampaignGoals.cpp", "app/src/main/cpp/code/ai/AICampaignSave.cpp",
        "app/src/main/cpp/code/ai/AIGroundDoctrine.cpp",
        "app/src/main/cpp/code/ai/AIGarrisonAllocation.h", "app/src/main/cpp/simulation/ids-simulation.txt",
        "app/src/main/cpp/code/LlmObservation.cpp", "app/src/main/java/com/easytech/wc2/LlmCommander.java",
        "app/src/main/java/com/easytech/wc2/LlmConnection.java", "app/src/main/java/com/easytech/wc2/LlmSettingsDialog.java",
        "app/src/main/java/com/easytech/wc2/LlmJournalRenderer.java", "app/src/main/java/com/easytech/wc2/PaperButtonDrawable.java",
        "app/src/main/java/com/easytech/wc2/LlmResponsesSession.java", "app/src/main/java/com/easytech/wc2/LlmResponseEvents.java",
        "app/libs/okhttp-3.12.13.jar", "app/libs/okio-1.15.0.jar", "app/libs/okhttp-LICENSE.txt", "app/libs/okio-LICENSE.txt"];

#[derive(Default)]
pub(super) struct Prepared {
    pub files: BTreeMap<String, Vec<u8>>,
    pub comparison: BTreeMap<String, String>,
    pub receipt: Option<(Vec<u8>, Option<String>)>,
}

pub(super) fn recognize_unmarked(
    current: &Path, template: &Path, catalog: &Catalog, history: &customizations::History,
    local: &BTreeMap<String, String>, incoming: &BTreeMap<String, String>,
) -> Result<Option<customizations::Baseline>, CommandError> {
    let mut files = BTreeMap::new();
    let (historical, additions) = history.unmarked_bases(local, incoming);
    for (path, target) in incoming {
        if path == VERSION_MARKER { continue; }
        match local.get(path) {
            Some(hash) if hash == target || history.knows(path, hash) => {
                files.insert(path.clone(), hash.clone());
            },
            None if path == PATCH_FILE || additions.contains(path) || history.absent_from_releases(path)
                || (!history.has_releases() && LEGACY_ADDITIONS.contains(&path.as_str())) => {},
            _ if historical.get(path) == Some(target) || history.unchanged_in_releases(path, target) => {
                
                
                files.insert(path.clone(), target.clone());
            },
            Some(hash) => {
                let bytes = read_migration_file(current, &current.join(path))?;
                if fingerprint(&bytes) != *hash { return Err(migration_error("识别旧工程时源码发生变化。")); }
                if path == PATCH_FILE && catalog.preserves(&bytes) {
                    files.insert(path.clone(), hash.clone());
                    continue;
                }
                let Some(text) = std::str::from_utf8(&bytes).ok() else { return Ok(None); };
                if catalog.current_source(path, text) {
                    files.insert(path.clone(), target.clone());
                    continue;
                }
                let canonical = read_migration_file(template, &template.join(path))?;
                if fingerprint(&canonical) != *target { return Err(migration_error("识别旧工程时模板源码发生变化。")); }
                if let Ok(canonical) = std::str::from_utf8(&canonical) {
                    if text.replace("\r\n", "\n") == canonical.replace("\r\n", "\n") {
                        files.insert(path.clone(), target.clone());
                        continue;
                    }
                    if remake_build::merge_known_runtime_source(path, text, canonical).is_some() {
                        files.insert(path.clone(), hash.clone());
                        continue;
                    }
                }
                let base = catalog.clean_base(path, text).or_else(|| {
                    let base = historical.get(path)?;
                    let patch = catalog.files.get(path)?.iter().find(|patch| &patch.base_sha256 == base)?;
                    patch.merge(text).map(|_| base.as_str())
                });
                let Some(base) = base else {
                    return Ok(None);
                };
                files.insert(path.clone(), base.to_owned());
            },
            None => return Ok(None),
        }
    }
    Ok(Some(customizations::Baseline { schema_version: 1, template_files: files, build_contracts: BTreeMap::new() }))
}

pub(super) fn prepare(
    current: &Path, template: &Path, catalog: &Catalog, baseline: Option<&customizations::Baseline>,
    local: &BTreeMap<String, String>, incoming: &BTreeMap<String, String>,
) -> Result<Prepared, CommandError> {
    let mut prepared = Prepared { comparison: local.clone(), ..Default::default() };
    let mut receipts = Vec::new();
    if let (Some(local_hash), Some(target_hash)) = (local.get(PATCH_FILE), incoming.get(PATCH_FILE)) {
        if local_hash != target_hash {
            let bytes = read_migration_file(current, &current.join(PATCH_FILE))?;
            if fingerprint(&bytes) != *local_hash { return Err(migration_error("合并历史清单时原工程已变化。")); }
            if !catalog.preserves(&bytes) {
                return Err(migration_error("工程历史源码适配记录未完成合并，原件和升级基线均已保留。"));
            }
            if let Some(base) = baseline.and_then(|value| value.template_files.get(PATCH_FILE)) {
                prepared.comparison.insert(PATCH_FILE.to_owned(), base.clone());
            } else { prepared.comparison.remove(PATCH_FILE); }
            let installed = catalog.installed_bytes().ok_or_else(|| migration_error("合并后的历史源码清单缺失。"))?;
            if installed != bytes {
                receipts.push(serde_json::json!({"path":PATCH_FILE, "sourceSha256":local_hash,
                    "templateSha256":target_hash, "installedSha256":fingerprint(installed), "historicalRulesPreserved":true}));
            }
            prepared.files.insert(PATCH_FILE.to_owned(), installed.to_vec());
        }
    }
    for (path, patches) in &catalog.files {
        
        if path == MANIFEST { continue; }
        let base = baseline.and_then(|b| b.template_files.get(path));
        let Some(current_hash) = local.get(path) else { continue; };
        if Some(current_hash) == base || incoming.get(path) == Some(current_hash)
            || (base.is_some() && incoming.get(path) == base) { continue; }
        let original = read_migration_file(current, &current.join(path))?;
        if fingerprint(&original) != *current_hash { return Err(migration_error("准备源码合并时原工程已变化。")); }
        let original = std::str::from_utf8(&original)
            .map_err(|_| migration_error("待合并源码不是 UTF-8，原件已保留。"))?;
        
        
        let source_base = catalog.clean_base(path, original)
            .or_else(|| base.map(String::as_str));
        let merged = if catalog.current_source(path, original) { original.as_bytes().to_vec() } else {
            let Some(source_base) = source_base else { continue; };
            let Some(patch) = patches.iter().find(|patch| patch.base_sha256 == source_base) else { continue; };
            if let Some(merged) = patch.merge(original) { merged } else {
                let canonical = read_migration_file(template, &template.join(path))?;
                if incoming.get(path) != Some(&fingerprint(&canonical)) {
                    return Err(migration_error("合并历史源码时模板发生变化。"));
                }
                std::str::from_utf8(&canonical).ok().and_then(|text|
                    remake_build::merge_known_runtime_source(path, original, text)).ok_or_else(|| migration_error(format!(
                    "模板升级与 {path} 的自定义实现重叠或存在歧义，无法确定合并。原源码、草稿和模板适配依据均已保留。"
                )))?
            }
        };
        if let Some(base) = base { prepared.comparison.insert(path.clone(), base.clone()); }
        else { prepared.comparison.remove(path); }
        if merged != original.as_bytes() {
            receipts.push(serde_json::json!({"path": path, "sourceSha256": current_hash,
                "baseSha256": source_base, "templateSha256": incoming.get(path), "installedSha256": fingerprint(&merged)}));
        }
        prepared.files.insert(path.clone(), merged);
    }
    
    
    
    for (path, target) in incoming {
        if path == VERSION_MARKER || prepared.files.contains_key(path) { continue; }
        let Some(hash) = local.get(path) else { continue; };
        if hash == target || baseline.and_then(|b| b.template_files.get(path)) == Some(hash) { continue; }
        let original = read_migration_file(current, &current.join(path))?;
        let canonical = read_migration_file(template, &template.join(path))?;
        if fingerprint(&original) != *hash || fingerprint(&canonical) != *target {
            return Err(migration_error("识别历史兼容源码时工程或模板发生变化。"));
        }
        let (Ok(text), Ok(canonical)) = (std::str::from_utf8(&original), std::str::from_utf8(&canonical)) else { continue; };
        let Some(merged) = remake_build::merge_known_runtime_source(path, text, canonical) else { continue; };
        prepared.comparison.insert(path.clone(), target.clone());
        if merged != original {
            receipts.push(serde_json::json!({"path":path,"sourceSha256":hash,"templateSha256":target,
                "installedSha256":fingerprint(&merged),"registeredCompatibilitySource":true}));
        }
        prepared.files.insert(path.clone(), merged);
    }
    if !receipts.is_empty() {
        let previous = if current.join(RECEIPT).try_exists().map_err(migration_io)? {
            Some(fingerprint(&read_migration_file(current, &current.join(RECEIPT))?))
        } else { None };
        let receipt = serde_json::to_vec_pretty(&serde_json::json!({"schemaVersion": 1,
            "migration": "llm-commander-v1", "files": receipts})).map_err(|e| migration_error(e.to_string()))?;
        prepared.receipt = Some((receipt, previous));
    }
    Ok(prepared)
}

pub(super) fn receipt_path() -> &'static Path { Path::new(RECEIPT) }
