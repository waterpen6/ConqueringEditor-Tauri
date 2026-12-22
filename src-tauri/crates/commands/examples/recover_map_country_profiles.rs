

use std::{collections::{BTreeMap, BTreeSet}, fs, path::{Path, PathBuf}};
use adapters::{COUNTRY_PROFILES_FILE, inspect_country_profiles, inspect_scenario_profile_countries,
    is_scenario_xml_file_name, is_legacy_map_scenario_file_name, preserve_scenario_country_profiles};
use domain::CommandError;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    run().map_err(|error| format!("{}: {}", error.code, error.message).into())
}

fn run() -> Result<(), CommandError> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 { return Err(failure("参数：工程根目录 已提交地图导入事务目录")); }
    let root = fs::canonicalize(&args[0]).map_err(io_error)?;
    let transaction = fs::canonicalize(&args[1]).map_err(io_error)?;
    let expected_parent = fs::canonicalize(root.join(".conquering-editor-directory-transactions/assets")).map_err(io_error)?;
    if transaction.parent() != Some(expected_parent.as_path())
        || !transaction.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.starts_with("manage_project_map-")) {
        return Err(failure("恢复来源不是此工程的地图导入事务"));
    }
    let manifest: serde_json::Value = serde_json::from_slice(&fs::read(transaction.join("manifest.json")).map_err(io_error)?)
        .map_err(|error| failure(error.to_string()))?;
    let assets = fs::canonicalize(root.join("app/src/main/assets")).map_err(io_error)?;
    let target = manifest["targetRoot"].as_str().ok_or_else(|| failure("事务缺少目标目录"))?;
    if manifest["version"] != 1 || manifest["state"] != "committed"
        || fs::canonicalize(target).map_err(io_error)? != assets {
        return Err(failure("事务版本、状态或目标目录不一致"));
    }
    let backup = transaction.join("backup");
    let previous = storage::directory_tree_sha256(&backup, "国家恢复来源", "COUNTRY_RECOVERY_BLOCKED")?;
    if manifest["previous"]["sha256"].as_str() != Some(previous.as_str()) {
        return Err(failure("地图导入前的备份完整性校验失败"));
    }
    let current = inspect_country_profiles(&assets)?;
    if current.initialized { return Err(failure("当前国家档案已存在，保留现有编辑并停止恢复")); }
    let before = storage::directory_tree_sha256(&assets, "国家恢复目标", "COUNTRY_RECOVERY_BLOCKED")?;
    let mut scenarios = BTreeMap::new();
    for entry in fs::read_dir(&backup).map_err(io_error)? {
        let entry = entry.map_err(io_error)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_scenario_xml_file_name(&name) || is_legacy_map_scenario_file_name(&name) {
            if assets.join(&name).exists() { return Err(failure("原剧本仍在工程中，不适用本次缺失档案恢复")); }
            scenarios.insert(name, inspect_scenario_profile_countries(&entry.path())?);
        }
    }
    let removed = scenarios.keys().cloned().collect::<BTreeSet<_>>();
    let original = inspect_country_profiles(&backup)?;
    let generated = preserve_scenario_country_profiles(&original, &scenarios, &removed)?;
    if generated.project.profiles.is_empty() { return Err(failure("备份中没有可恢复的国家")); }
    let receipt = serde_json::to_vec_pretty(&serde_json::json!({
        "version": 1, "kind": "map-country-preservation-v1", "sourceTransaction": transaction,
        "sourceSha256": previous, "targetBeforeSha256": before,
        "countryIds": generated.project.profiles.iter().map(|profile| &profile.country.id).collect::<Vec<_>>(),
        "scenarioFiles": removed,
    })).map_err(|error| failure(error.to_string()))?;
    let mut exchange = storage::prepare_file_batch_exchange(
        &root.join("app"), &root.join(".conquering-editor-transactions"),
        "recover-map-country-profiles-v1",
    )?;
    let relative = PathBuf::from("src/main/assets").join(COUNTRY_PROFILES_FILE);
    exchange.expect_target_sha256(&relative, None)?;
    exchange.stage_file(&relative, &generated.bytes)?;
    let staged_assets = exchange.staging_root().join("src/main/assets");
    if inspect_country_profiles(&staged_assets)? != generated.project {
        return Err(failure("恢复国家档案的独立回读结果不一致"));
    }
    let receipt_path = Path::new("src/main/assets/conquering-editor/map-country-preservation-v1.json");
    exchange.expect_target_sha256(receipt_path, None)?;
    exchange.stage_file(receipt_path, &receipt)?;
    if storage::directory_tree_sha256(&assets, "国家恢复目标", "COUNTRY_RECOVERY_BLOCKED")? != before
        || storage::directory_tree_sha256(&backup, "国家恢复来源", "COUNTRY_RECOVERY_BLOCKED")? != previous {
        return Err(failure("来源或目标在恢复期间变化"));
    }
    let committed = exchange.commit()?;
    if inspect_country_profiles(&assets)? != generated.project {
        return Err(failure("提交后的国家档案不一致，保留事务供恢复"));
    }
    println!("Restored {} countries; original scenarios retained at {}; receipt transaction {}",
        generated.project.profiles.len(), backup.display(), committed.backup_path.display());
    Ok(())
}

fn failure(message: impl Into<String>) -> CommandError {
    CommandError::new("COUNTRY_RECOVERY_BLOCKED", message, false)
}
fn io_error(error: std::io::Error) -> CommandError { failure(error.to_string()) }
