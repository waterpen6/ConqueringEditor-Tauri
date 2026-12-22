use std::{collections::BTreeMap, fs, path::{Path, PathBuf}};
use serde::Deserialize;
use sha2::{Digest, Sha256};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    project: PathBuf,
    staging: PathBuf,
    transactions: PathBuf,
    operation: String,
    map_id: u32,
    originals: BTreeMap<String, String>,
    files: BTreeMap<String, Option<String>>,
}

fn sha(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }
fn inventory(root: &Path) -> BTreeMap<String, String> {
    fs::read_dir(root).unwrap().filter_map(|entry| {
        let entry = entry.unwrap();
        let kind = entry.file_type().unwrap();
        if kind.is_dir() { return None; }
        assert!(kind.is_file(), "Linked assets are not accepted");
        Some((entry.file_name().into_string().unwrap(), sha(&fs::read(entry.path()).unwrap())))
    }).collect()
}



fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    assert_eq!(args.len(), 3, "Expected plan and receipt paths");
    let plan: Plan = serde_json::from_slice(&fs::read(&args[1]).unwrap()).unwrap();
    let assets = plan.project.join("app/src/main/assets");
    assert_eq!(inventory(&assets), plan.originals, "Project changed since conversion");
    let lock_root = plan.project.join(".conquering-map-exchange");
    let _lock = storage::acquire_working_copy_root_lock(&lock_root, "map-exchange").unwrap();
    let mut transaction = storage::prepare_file_batch_exchange(&plan.project, &plan.transactions, &plan.operation).unwrap();
    let prefix = format!("m{}_zone", plan.map_id);
    for (name, expected) in &plan.files {
        assert!(!name.contains(['/', '\\', ':']));
        let zone = name.strip_prefix(&prefix).and_then(|s| s.rsplit_once('.'));
        assert!(name == &format!("mapeditor{}.zip", plan.map_id) || zone.is_some_and(|(stem, extension)|
            !stem.is_empty() && stem.bytes().all(|b| b.is_ascii_digit() || b == b'_') && matches!(extension, "xml" | "png" | "webp")));
        let relative = Path::new("app/src/main/assets").join(name);
        if let Some(expected) = expected {
            let bytes = fs::read(plan.staging.join(name)).unwrap();
            assert_eq!(&sha(&bytes), expected, "Staged conversion changed");
            transaction.stage_file(&relative, &bytes).unwrap();
        } else {
            assert!(name.starts_with(&prefix));
            transaction.stage_removal(&relative).unwrap();
        }
        transaction.expect_target_sha256(&relative, plan.originals.get(name).map(String::as_str)).unwrap();
    }
    assert_eq!(inventory(&assets), plan.originals, "Project changed during staging");
    let result = transaction.commit().unwrap();
    let mut expected = plan.originals;
    for (name, hash) in plan.files { if let Some(hash) = hash { expected.insert(name, hash); } else { expected.remove(&name); } }
    assert_eq!(inventory(&assets), expected, "Committed resources differ from verified conversion");
    let receipt = serde_json::json!({"project":plan.project,"mapId":plan.map_id,
        "backupPath":result.backup_path,"fileCount":result.applied_file_count,
        "unchangedFilesVerified":true,"sourceFingerprintChecked":true,"transactionCommitted":true});
    fs::write(&args[2], serde_json::to_vec_pretty(&receipt).unwrap()).unwrap();
    println!("{receipt}");
}
