use super::*;

#[path = "runtime_upgrade/customizations.rs"]
mod customizations;
#[path = "runtime_upgrade/source_patches.rs"]
mod source_patches;
#[path = "runtime_upgrade/source_catalog.rs"]
mod source_catalog;
#[path = "runtime_upgrade/source_hunks.rs"]
mod source_hunks;
#[path = "runtime_upgrade/compatibility_history.rs"]
mod compatibility_history;

const MANIFEST: &str = "conquering-runtime.json";
const VERSION_MARKER: &str = "GAME_PROJECT_VERSION";
const DIRECTORIES: &[&str] = &[
    "app/src/main/cpp", "app/src/main/java", "app/src/simulation/java", "app/libs",
];
const FILES: &[&str] = &["app/proguard-rules.pro"];
const BUILD_CONTRACT: &[&str] = &[
    "build.gradle", "settings.gradle", "app/build.gradle",
    "gradle/wrapper/gradle-wrapper.properties", "app/src/main/AndroidManifest.xml",
    "app/src/simulation/AndroidManifest.xml",
];
const OPTIONAL_RUNTIME_ASSETS: &[&str] = &[
    "app/src/main/assets/ce_closed_land_material.webp",
    "app/src/main/assets/resource-icon-f235900de5a08c7bf3c370194b6be0d87ba25d624303f4790b32aeb8df482609.png",
    "app/src/main/assets/ce_resource_card_development.png",
    "app/src/main/assets/ui_slices/button_diplomacy_icon.png",
    "app/src/main/assets/ui_slices/button_diplomacy_normal.png",
    "app/src/main/assets/ui_slices/button_diplomacy_pressed.png",
    "app/src/main/assets/ui_slices/button_event_icon.png",
    "app/src/main/assets/ui_slices/button_event_normal.png",
    "app/src/main/assets/ui_slices/button_event_pressed.png",
    "app/src/main/assets/ui_slices/button_hosting_icon.png",
    "app/src/main/assets/ui_slices/button_hosting_normal.png",
    "app/src/main/assets/ui_slices/button_hosting_pressed.png",
    "app/src/main/assets/ui_slices/button_overview_icon.png",
    "app/src/main/assets/ui_slices/button_situation_icon.png",
    "app/src/main/assets/ui_slices/button_situation_normal.png",
    "app/src/main/assets/ui_slices/button_situation_pressed.png",
    "app/src/main/assets/ui_slices/global_situation_background.png",
    "app/src/main/assets/ui_slices/hosting_command_status.png",
    "app/src/main/assets/ui_slices/hosting_confirm_button.png",
    "app/src/main/assets/ui_slices/hosting_confirm_dialog_background.png",
    "app/src/main/assets/ui_slices/hosting_running_bar.png",
    "app/src/main/assets/ui_slices/round_details_background.png",
    "app/src/main/assets/ui_slices/button_round_details.png",
    "app/src/main/assets/diplomacy_ui/icon_diplomacy_hd.png",
    "app/src/main/assets/diplomacy_ui/icon_relation_ally_hd.png",
    "app/src/main/assets/diplomacy_ui/icon_relation_peace_hd.png",
    "app/src/main/assets/diplomacy_ui/icon_relation_war_hd.png",
    "app/src/main/assets/diplomacy_ui/panel_diplomacy_blank_hd.png",
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RuntimeManifest {
    schema_version: u32,
    runtime_version: String,
    runtime_directories: Vec<String>,
    runtime_files: Vec<String>,
    add_missing_assets: Vec<String>,
}

pub(super) fn upgrade_runtime(
    current: &Path,
    template: &Path,
    operation_id: &str,
) -> Result<ProjectDataMigrationResult, CommandError> {
    let transaction_root = settle_runtime_upgrade_recovery(current)?;
    let manifest_path = template.join(MANIFEST);
    let metadata = fs::symlink_metadata(&manifest_path)
        .map_err(|_| migration_error(format!("所选工程缺少模板升级清单 {MANIFEST}。请使用带升级清单的新版模板。")))?;
    if metadata.len() > 64 * 1024 { return Err(migration_error("模板升级清单超过大小限制。")); }
    let manifest_bytes = read_migration_file(template, &template.join(MANIFEST))
        .map_err(|error| migration_error(format!("所选工程缺少有效的模板升级清单 {MANIFEST}：{}", error.message)))?;
    if manifest_bytes.len() > 64 * 1024 { return Err(migration_error("模板升级清单超过大小限制。")); }
    let manifest: RuntimeManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|error| migration_error(format!("模板升级清单无效：{error}")))?;
    if manifest.schema_version != 1 || manifest.runtime_version.trim().is_empty()
        || manifest.runtime_version.len() > 96
        || manifest.runtime_version.chars().any(char::is_control)
        || manifest.runtime_directories.iter().map(String::as_str).collect::<Vec<_>>() != DIRECTORIES
        || manifest.runtime_files.iter().map(String::as_str).collect::<Vec<_>>() != FILES
        || manifest.add_missing_assets.iter().any(|path| !OPTIONAL_RUNTIME_ASSETS.contains(&path.as_str()))
        || manifest.add_missing_assets.iter().collect::<BTreeSet<_>>().len() != manifest.add_missing_assets.len()
    {
        return Err(migration_error("模板升级清单版本或代码范围不受支持，未修改当前工程。"));
    }

    let custom_baseline = customizations::load(current)?;
    let mut contract_baselines = Vec::new();
    let mut next_build_contracts = BTreeMap::new();
    let mut upgraded_contracts = BTreeMap::new();
    for relative in BUILD_CONTRACT {
        let current_bytes = read_migration_file(current, &current.join(relative))?;
        let template_bytes = read_migration_file(template, &template.join(relative))?;
        let current_contract = customizations::contract_hash(relative, &current_bytes)?;
        let template_contract = customizations::contract_hash(relative, &template_bytes)?;
        let approved_custom_contract = custom_baseline.as_ref()
            .and_then(|(baseline, _)| baseline.build_contracts.get(*relative))
            .is_some_and(|baseline| baseline.installed == current_contract && baseline.template == template_contract);
        let upgraded = if current_contract != template_contract && !approved_custom_contract {
            prepare_llm_transport_contract(relative, &current_bytes, &template_bytes,
                custom_baseline.as_ref().and_then(|(baseline, _)| baseline.build_contracts.get(*relative)))?
        } else { None };
        if current_contract != template_contract && !approved_custom_contract && upgraded.is_none() {
            return Err(migration_error(format!(
                "当前工程与模板的 {relative} 构建契约不同，不能仅替换逻辑。当前设置与资源未改动；请先合并此构建配置后重试。"
            )));
        }
        let installed_contract = match upgraded {
            Some(bytes) => {
                let hash = customizations::contract_hash(relative, &bytes)?;
                upgraded_contracts.insert(*relative, bytes);
                hash
            },
            None => current_contract,
        };
        next_build_contracts.insert((*relative).to_owned(), customizations::BuildContract {
            template: template_contract, installed: installed_contract,
        });
        contract_baselines.push((relative, current_bytes, template_bytes));
    }

    let template_files = runtime_inventory(template, true)?;
    let current_files = runtime_inventory(current, false)?;
    let mut catalog = source_catalog::Catalog::load(template, &template_files)?;
    catalog.reconcile(current, template, &current_files)?;
    let history = customizations::History::load(template)?;
    let historical = if custom_baseline.is_none() { customizations::historical_baseline(current, &history, &current_files)? } else { None };
    let recognized = if custom_baseline.is_none() && historical.is_none() {
        source_patches::recognize_unmarked(current, template, &catalog, &history, &current_files, &template_files)?
    } else { None };
    let baseline = custom_baseline.as_ref().map(|(baseline, _)| baseline).or(historical.as_ref()).or(recognized.as_ref());
    let mut source_merge = source_patches::prepare(current, template, &catalog, baseline, &current_files, &template_files)?;
    let compatibility = compatibility_history::prepare(current, baseline, &mut source_merge.comparison, &template_files)?;
    let preserved_paths = match baseline {
        Some(baseline) => customizations::preserved_paths(baseline, &source_merge.comparison, &template_files)?,
        None => {
            let uncertain: Vec<_> = template_files.iter().filter(|(path, hash)|
                path.as_str() != VERSION_MARKER && current_files.get(*path) != Some(*hash)
            ).map(|(path, _)| path.as_str()).collect();
            if !uncertain.is_empty() {
                return Err(migration_error(format!(
                    "当前工程缺少可验证的模板升级基线，无法确认 {} 个运行文件是否包含自定义修改。原工程和所选模板均已保留，请先合并并建立升级基线：{}",
                    uncertain.len(), uncertain.join("、")
                )));
            }
            BTreeSet::new()
        },
    };
    let current_manifest = if current.join(MANIFEST).try_exists().map_err(migration_io)? {
        Some(read_migration_file(current, &current.join(MANIFEST))?)
    } else { None };
    let installed_manifest = merge_manifest_extensions(current_manifest.as_deref(), &manifest_bytes)?;
    let transaction = (current, transaction_root.as_path(), operation_id);
    let mut exchange = None;
    let mut changed_files = 0;
    for (relative, bytes) in &upgraded_contracts {
        let original = contract_baselines.iter().find(|(path, _, _)| *path == relative)
            .ok_or_else(|| migration_error("缺少构建升级来源。"))?;
        changed_files += stage_upgrade_file(&mut exchange, transaction, relative, bytes, Some(&fingerprint(&original.1)))?;
    }
    for (relative, expected) in &template_files {
        if relative == VERSION_MARKER { continue; }
        if preserved_paths.contains(relative) { continue; }
        if current_files.get(relative) == Some(expected) { continue; }
        let bytes = read_migration_file(template, &template.join(relative))?;
        if fingerprint(&bytes) != *expected { return Err(migration_error("暂存期间模板代码发生变化，请重试。")); }
        let installed = source_merge.files.get(relative).unwrap_or(&bytes);
        changed_files += stage_upgrade_file(&mut exchange, transaction, relative, installed, current_files.get(relative).map(String::as_str))?;
    }
    
    let mut added_assets = Vec::new();
    for relative in &manifest.add_missing_assets {
        let source = template.join(relative);
        let bytes = read_migration_file(template, &source)?;
        let destination = current.join(relative);
        if destination.try_exists().map_err(migration_io)? {
            
            read_migration_file(current, &destination)?;
            continue;
        }
        changed_files += stage_upgrade_file(&mut exchange, transaction, relative, &bytes, None)?;
        added_assets.push((relative, fingerprint(&bytes)));
    }
    changed_files += stage_upgrade_file(&mut exchange, transaction, MANIFEST, &installed_manifest, current_manifest.as_deref().map(fingerprint).as_deref())?;
    if let Some((receipt, previous)) = &source_merge.receipt {
        changed_files += stage_upgrade_file(&mut exchange, transaction, source_patches::receipt_path(), receipt, previous.as_deref())?;
    }
    if let Some((receipt, previous)) = &compatibility.receipt {
        changed_files += stage_upgrade_file(&mut exchange, transaction, compatibility_history::receipt_path(), receipt, previous.as_deref())?;
    }
    {
        let updated = customizations::Baseline {
            schema_version: 1, template_files: template_files.clone(), build_contracts: next_build_contracts,
        };
        let updated_bytes = serde_json::to_vec_pretty(&updated).map_err(|error| migration_error(error.to_string()))?;
        changed_files += stage_upgrade_file(&mut exchange, transaction, customizations::BASELINE, &updated_bytes,
            custom_baseline.as_ref().map(|(_, bytes)| fingerprint(bytes)).as_deref())?;
    }

    let latest_manifest = if current.join(MANIFEST).try_exists().map_err(migration_io)? {
        Some(read_migration_file(current, &current.join(MANIFEST))?)
    } else { None };
    if runtime_inventory(template, true)? != template_files || runtime_inventory(current, false)? != current_files
        || read_migration_file(template, &template.join(MANIFEST))? != manifest_bytes
        || latest_manifest != current_manifest {
        return Err(migration_error("升级暂存期间工程代码或模板清单发生变化，未应用升级，请重试。"));
    }
    for (relative, current_bytes, template_bytes) in contract_baselines {
        if read_migration_file(current, &current.join(relative))? != current_bytes
            || read_migration_file(template, &template.join(relative))? != template_bytes {
            return Err(migration_error("升级期间构建设置发生变化，未应用升级，请重试。"));
        }
    }
    for (relative, expected) in added_assets {
        if current.join(relative).try_exists().map_err(migration_io)?
            || fingerprint(&read_migration_file(template, &template.join(relative))?) != expected {
            return Err(migration_error("升级期间新增运行素材发生变化，未应用升级，请重试。"));
        }
    }
    catalog.verify(template)?;
    history.verify(template)?;
    compatibility_history::verify(&compatibility)?;
    if customizations::load(current)?.as_ref().map(|(_, bytes)| bytes) != custom_baseline.as_ref().map(|(_, bytes)| bytes) {
        return Err(migration_error("升级期间工程基线发生变化，未应用升级。"));
    }
    if changed_files == 0 {
        return Ok(ProjectDataMigrationResult {
            target_root: native_path_string(current), backup_path: String::new(), file_count: 0,
            runtime_version: Some(manifest.runtime_version), resume_session_id: None,
        });
    }
    let result = exchange.ok_or_else(|| migration_error("升级暂存事务缺失，原工程未改动。"))?.commit()?;
    Ok(ProjectDataMigrationResult {
        target_root: native_path_string(current),
        backup_path: native_path_string(&result.backup_path),
        file_count: result.applied_file_count,
        runtime_version: Some(manifest.runtime_version),
        resume_session_id: None,
    })
}

fn stage_upgrade_file(
    exchange: &mut Option<storage::FileBatchExchange>, transaction: (&Path, &Path, &str),
    relative: impl AsRef<Path>, bytes: &[u8], previous: Option<&str>,
) -> Result<usize, CommandError> {
    if previous == Some(fingerprint(bytes).as_str()) { return Ok(0); }
    if exchange.is_none() {
        *exchange = Some(storage::prepare_file_batch_exchange(transaction.0, transaction.1, transaction.2)?);
    }
    let exchange = exchange.as_mut().expect("changed file has a transaction");
    exchange.stage_file(relative.as_ref(), bytes)?;
    exchange.expect_target_sha256(relative.as_ref(), previous)?;
    Ok(1)
}

pub(crate) fn settle_runtime_upgrade_recovery(current: &Path) -> Result<PathBuf, CommandError> {
    let current = fs::canonicalize(current).map_err(migration_io)?;
    let parent = current.parent().ok_or_else(|| migration_error("当前工程缺少父目录。"))?
        .join(".conquering-editor-runtime-upgrades");
    if parent.try_exists().map_err(migration_io)?
        && source_entry_is_link_like(&fs::symlink_metadata(&parent).map_err(migration_io)?) {
        return Err(migration_error("逻辑升级备份目录不能是链接。"));
    }
    let transaction_root = parent.join(format!("{:x}", Sha256::digest(native_path_string(&current).as_bytes())));
    let report = storage::scan_file_batch_recovery(&current, &transaction_root)?;
    for entry in report.entries.iter().filter(|entry| entry.requires_attention) {
        let hash = entry.manifest_sha256.as_deref().filter(|_| entry.recoverable)
            .ok_or_else(|| migration_error(format!("逻辑升级无法自动恢复：{}；原文件与备份保留在 {}", entry.message, native_path_string(&transaction_root))))?;
        storage::recover_file_batch_exchange(&current, &transaction_root, &entry.operation_id, hash)?;
    }
    Ok(transaction_root)
}

fn prepare_llm_transport_contract(relative: &str, current: &[u8], template: &[u8],
    baseline: Option<&customizations::BuildContract>) -> Result<Option<Vec<u8>>, CommandError> {
    if relative == "app/src/main/AndroidManifest.xml" {
        let labels_preserved = |bytes: &[u8]| -> Result<Vec<String>, CommandError> {
            let mut tokens = adapters::runtime_build_contract(relative, bytes)?;
            let mut index = 0;
            while index < tokens.len() {
                if tokens[index] == "<application>" || tokens[index] == "<activity>" {
                    index += 1;
                    while index + 1 < tokens.len() && !tokens[index].starts_with('<') {
                        if tokens[index] == "android:label" { tokens[index + 1] = "<retained-label>".into(); }
                        index += 2;
                    }
                } else { index += 1; }
            }
            Ok(tokens)
        };
        
        
        return Ok((labels_preserved(current)? == labels_preserved(template)?).then(|| current.to_vec()));
    }
    if relative != "app/build.gradle" { return Ok(None); }
    const DEPENDENCY: &str = "    implementation files('libs/okhttp-3.12.13.jar', 'libs/okio-1.15.0.jar')\n";
    let incoming = std::str::from_utf8(template).map_err(|_| migration_error("模板构建配置不是 UTF-8。"))?.replace("\r\n", "\n");
    let local = std::str::from_utf8(current).map_err(|_| migration_error("当前构建配置不是 UTF-8。"))?;
    const OLD_IDS: &str = "        aaptOptions.additionalParameters '--stable-ids', isCoexistBuild() ? 'ids-coexist.txt' : 'ids.txt'\n";
    const NEW_IDS: &str = "        def simulationBuild = gradle.startParameter.taskNames.any { it.toLowerCase().contains('simulation') }\n        aaptOptions.additionalParameters '--stable-ids', isCoexistBuild() ? 'ids-coexist.txt' : simulationBuild ? 'app/src/main/cpp/simulation/ids-simulation.txt' : 'ids.txt'\n";
    let normalized = local.replace("\r\n", "\n");
    if incoming.matches(NEW_IDS).count() == 1 && normalized.matches(OLD_IDS).count() == 1 {
        let previous = incoming.replacen(NEW_IDS, OLD_IDS, 1);
        let previous_hash = customizations::contract_hash(relative, previous.as_bytes())?;
        let local_hash = customizations::contract_hash(relative, current)?;
        let transport = prepare_llm_transport_contract(relative, current, previous.as_bytes(), baseline)?;
        if local_hash == previous_hash || baseline.is_some_and(|b| b.template == previous_hash && b.installed == local_hash) || transport.is_some() {
            let source = match transport { Some(bytes) => String::from_utf8(bytes).map_err(|_| migration_error("构建升级内容不是 UTF-8。"))?, None => local.to_owned() };
            let merged = source.replace("\r\n", "\n").replacen(OLD_IDS, NEW_IDS, 1);
            return Ok(Some(if local.contains("\r\n") { merged.replace('\n', "\r\n") } else { merged }.into_bytes()));
        }
        return Ok(None);
    }
    if incoming.matches(DEPENDENCY).count() != 1 || local.contains("okhttp") || local.contains("okio")
        || local.matches("dependencies {").count() != 1 { return Ok(None); }
    let previous = incoming.replacen(DEPENDENCY, "", 1);
    let previous_hash = customizations::contract_hash(relative, previous.as_bytes())?;
    let local_hash = customizations::contract_hash(relative, current)?;
    if local_hash != previous_hash && !baseline.is_some_and(|b| b.template == previous_hash && b.installed == local_hash) {
        return Ok(None);
    }
    let newline = if local.contains("\r\n") { "\r\n" } else { "\n" };
    let added = DEPENDENCY.trim_end().replace('\n', newline);
    let merged = local.replacen("dependencies {", &format!("dependencies {{{newline}{added}"), 1).into_bytes();
    if local_hash == previous_hash && customizations::contract_hash(relative, &merged)? != customizations::contract_hash(relative, template)? {
        return Err(migration_error("大模型连接依赖升级校验失败，原配置保留。"));
    }
    Ok(Some(merged))
}

#[cfg(test)]
mod llm_transport_contract_tests {
    use super::*;
    const OLD: &str = "android {\n defaultConfig {\n applicationId \"com.example.custom\"\n versionCode 17\n versionName \"custom-17\"\n }\n}\ndependencies {\n implementation files('libs/user.jar')\n}\n";
    fn incoming() -> String { OLD.replace("dependencies {\n", "dependencies {\n    implementation files('libs/okhttp-3.12.13.jar', 'libs/okio-1.15.0.jar')\n") }
    #[test]
    fn upgrades_dependency_without_changing_identity_or_custom_content() {
        let source = OLD.replace('\n', "\r\n");
        let merged = prepare_llm_transport_contract("app/build.gradle", source.as_bytes(), incoming().as_bytes(), None).unwrap().unwrap();
        let text = String::from_utf8(merged.clone()).unwrap();
        assert!(text.contains("versionCode 17\r\n"));
        assert!(text.contains("implementation files('libs/user.jar')"));
        assert!(text.contains("com.example.custom"));
        assert!(prepare_llm_transport_contract("app/build.gradle", &merged, incoming().as_bytes(), None).unwrap().is_none());
    }
    #[test]
    fn rejects_unknown_contract_changes_and_dependency_collisions() {
        let changed = OLD.replace("user.jar", "other.jar");
        assert!(prepare_llm_transport_contract("app/build.gradle", changed.as_bytes(), incoming().as_bytes(), None).unwrap().is_none());
        let conflict = OLD.replace("user.jar", "okhttp-custom.jar");
        assert!(prepare_llm_transport_contract("app/build.gradle", conflict.as_bytes(), incoming().as_bytes(), None).unwrap().is_none());
    }

    #[test]
    fn simulation_ids_upgrade_preserves_identity_and_composes_with_legacy_transport() {
        let old_ids = "        aaptOptions.additionalParameters '--stable-ids', isCoexistBuild() ? 'ids-coexist.txt' : 'ids.txt'\n";
        let new_ids = "        def simulationBuild = gradle.startParameter.taskNames.any { it.toLowerCase().contains('simulation') }\n        aaptOptions.additionalParameters '--stable-ids', isCoexistBuild() ? 'ids-coexist.txt' : simulationBuild ? 'app/src/main/cpp/simulation/ids-simulation.txt' : 'ids.txt'\n";
        let source = OLD.replace("android {\n", &format!("android {{\n    aaptOptions {{\n{old_ids}    }}\n"));
        let incoming = source.replace(old_ids,new_ids).replace("dependencies {\n", "dependencies {\n    implementation files('libs/okhttp-3.12.13.jar', 'libs/okio-1.15.0.jar')\n");
        for local in [source.clone(),source.replace("dependencies {\n", "dependencies {\n    implementation files('libs/okhttp-3.12.13.jar', 'libs/okio-1.15.0.jar')\n")] {
            let merged = prepare_llm_transport_contract("app/build.gradle",local.as_bytes(),incoming.as_bytes(),None).unwrap().unwrap();
            assert_eq!(String::from_utf8(merged).unwrap(),incoming);
        }
        assert!(prepare_llm_transport_contract("app/build.gradle",source.replace("user.jar","changed.jar").as_bytes(),incoming.as_bytes(),None).unwrap().is_none());
    }
}

fn merge_manifest_extensions(current: Option<&[u8]>, template: &[u8]) -> Result<Vec<u8>, CommandError> {
    let mut installed: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(template)
        .map_err(|error| migration_error(format!("模板升级清单无效：{error}")))?;
    let template_fields = installed.clone();
    if let Some(current) = current {
        let previous: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(current)
            .map_err(|error| migration_error(format!("当前工程升级清单无效，保留原件：{error}")))?;
        if previous.get("schemaVersion").and_then(serde_json::Value::as_u64) != Some(1) {
            return Err(migration_error("当前工程升级清单版本不受支持，保留原件。"));
        }
        for (key, value) in previous {
            if !["schemaVersion", "runtimeVersion", "runtimeDirectories", "runtimeFiles", "addMissingAssets"].contains(&key.as_str()) {
                installed.insert(key, value);
            }
        }
    }
    
    
    if installed == template_fields { return Ok(template.to_vec()); }
    let mut bytes = serde_json::to_vec_pretty(&installed).map_err(|error| migration_error(error.to_string()))?;
    bytes.push(b'\n');
    if bytes.len() > 64 * 1024 { return Err(migration_error("合并后的升级清单超过大小限制，原件已保留。")); }
    Ok(bytes)
}

#[cfg(test)]
#[path = "runtime_upgrade/tests.rs"]
mod tests;

fn runtime_inventory(root: &Path, required: bool) -> Result<BTreeMap<String, String>, CommandError> {
    let mut files = Vec::new();
    
    for relative in DIRECTORIES.iter().chain(FILES).chain(std::iter::once(&VERSION_MARKER)) {
        let path = root.join(relative);
        if (required && *relative != VERSION_MARKER) || path.try_exists().map_err(migration_io)? {
            let metadata = fs::symlink_metadata(&path).map_err(migration_io)?;
            if (DIRECTORIES.contains(relative) && !metadata.is_dir())
                || (!DIRECTORIES.contains(relative) && !metadata.is_file()) {
                return Err(migration_error(format!("运行代码路径 {relative} 的文件类型不正确。")));
            }
            collect_migration_files(root, &path, &mut files)?;
        }
    }
    files.into_iter().map(|path| {
        let relative = path.strip_prefix(root).map_err(|_| migration_error("运行代码路径越界。"))?
            .to_string_lossy().replace('\\', "/");
        Ok((relative, fingerprint(&read_migration_file(root, &path)?)))
    }).collect()
}

fn fingerprint(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }

pub fn initialize_runtime_template_baseline(root: &Path) -> Result<(), CommandError> {
    let root = canonical_directory(root.to_str()
        .ok_or_else(|| migration_error("模板工程路径不是有效的 Unicode 路径。"))?)?;
    let baseline_path = root.join(customizations::BASELINE);
    if baseline_path.try_exists().map_err(migration_io)? {
        return Err(migration_error("所选模板不得携带本地升级基线。"));
    }
    let template_files = runtime_inventory(&root, true)?;
    let mut build_contracts = BTreeMap::new();
    for relative in BUILD_CONTRACT {
        let hash = customizations::contract_hash(relative, &read_migration_file(&root, &root.join(relative))?)?;
        build_contracts.insert((*relative).to_owned(), customizations::BuildContract { template: hash.clone(), installed: hash });
    }
    let baseline = customizations::Baseline { schema_version: 1, template_files, build_contracts };
    let bytes = serde_json::to_vec_pretty(&baseline).map_err(|e| migration_error(e.to_string()))?;
    fs::create_dir_all(baseline_path.parent().ok_or_else(|| migration_error("升级基线路径无效"))?).map_err(migration_io)?;
    let mut file = fs::OpenOptions::new().create_new(true).write(true).open(&baseline_path).map_err(migration_io)?;
    std::io::Write::write_all(&mut file, &bytes).map_err(migration_io)?;
    file.sync_all().map_err(migration_io)?;
    drop(file);
    if read_migration_file(&root, &baseline_path)? != bytes { return Err(migration_error("升级基线回读失败")); }
    customizations::load(&root)?;
    Ok(())
}
