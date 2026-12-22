
use std::{fs, path::{Path, PathBuf}};
use serde::Deserialize;
use sha2::{Digest, Sha256};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Plan {
    project: PathBuf,
    staging: PathBuf,
    files: Vec<Entry>,
    objects: Vec<Object>,
    source_image_sha256: String,
    #[serde(default = "original_operation")]
    operation_id: String,
}
#[derive(Deserialize)]
struct Entry { path: String, before: Option<String>, after: String }
#[derive(Deserialize)]
struct Object { before: String, after: String }

fn hash(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }
fn original_operation() -> String { "reference-layout-20261016-v1".into() }

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file = std::env::args().nth(1).ok_or("Usage: apply_project_layout PLAN.json")?;
    let plan: Plan = serde_json::from_slice(&fs::read(file)?)?;
    let root = fs::canonicalize(&plan.project)?;
    let staging = fs::canonicalize(&plan.staging)?;
    let transaction_root = root.parent().ok_or("Missing project parent")?
        .join(".conquering-editor-layout-upgrades");
    let recovery = storage::scan_file_batch_recovery(&root, &transaction_root).map_err(|e| e.message)?;
    for entry in recovery.entries.iter().filter(|entry| entry.requires_attention) {
        let digest = entry.manifest_sha256.as_deref().filter(|_| entry.recoverable)
            .ok_or("Layout recovery needs manual inspection; retain originals and transaction")?;
        storage::recover_file_batch_exchange(&root, &transaction_root, &entry.operation_id, digest)
            .map_err(|e| e.message)?;
    }
    let expected: &[&str] = match plan.operation_id.as_str() {
        "reference-layout-20261016-v1" => &["app/src/main/assets/army_hd.xml", "app/src/main/assets/mapobjectscale.xml",
            ".conquering-editor-workspace/current.json", ".conquering-editor-workspace/previous.json"],
        "reference-columns-20261016-v2" => &["app/src/main/assets/mapobjectscale.xml", ".conquering-editor-workspace/current.json"],
        _ => return Err("Unknown layout operation".into()),
    };
    if plan.files.len() != expected.len() || expected.iter().any(|path|
        plan.files.iter().filter(|entry| entry.path == *path).count() != 1) {
        return Err("Unexpected layout mutation scope".into());
    }
    let objects = root.join(".conquering-editor-workspace/objects");
    for item in &plan.objects {
        for digest in [&item.before, &item.after] {
            if digest.len() != 64 || !digest.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Err("Invalid frozen object identity".into());
            }
            let actual = storage::directory_tree_sha256(&objects.join(digest), "布局检查点", "LAYOUT_INVALID")
                .map_err(|e| e.message)?;
            if actual != *digest { return Err("Frozen checkpoint failed independent verification".into()); }
        }
    }
    let desired = adapters::inspect_map_object_scale(&staging.join("app/src/main/assets"))
        .map_err(|e| e.message)?;
    if desired.placements.is_empty() { return Err("Layout does not contain explicit placements".into()); }
    let image = root.join("app/src/main/assets/army_hd.webp");
    if hash(&fs::read(&image)?) != plan.source_image_sha256 { return Err("Source pixels changed".into()); }
    for entry in &plan.files {
        if hash(&fs::read(staging.join(&entry.path))?) != entry.after { return Err("Staged bytes changed".into()); }
    }
    if plan.files.iter().all(|entry| fs::read(root.join(&entry.path)).is_ok_and(|b| hash(&b) == entry.after)) {
        println!("Layout already applied; no new backup or write.");
        return Ok(());
    }
    let mut exchange = storage::prepare_file_batch_exchange(&root, &transaction_root, &plan.operation_id)
        .map_err(|e| e.message)?;
    for entry in &plan.files {
        let bytes = fs::read(staging.join(&entry.path))?;
        exchange.stage_file(Path::new(&entry.path), &bytes).map_err(|e| e.message)?;
        exchange.expect_target_sha256(Path::new(&entry.path), entry.before.as_deref()).map_err(|e| e.message)?;
    }
    let checkpoint: serde_json::Value = serde_json::from_slice(&fs::read(
        exchange.staging_root().join(".conquering-editor-workspace/current.json"))?)?;
    for digest in checkpoint["versions"].as_object().ok_or("Missing versions")?.values() {
        if !objects.join(digest.as_str().ok_or("Invalid version")?).is_dir() { return Err("Missing frozen object".into()); }
    }
    if adapters::inspect_map_object_scale(&exchange.staging_root().join("app/src/main/assets"))
        .map_err(|e| e.message)? != desired { return Err("Staged layout changed on readback".into()); }
    let committed = exchange.commit().map_err(|e| e.message)?;
    for entry in &plan.files {
        if hash(&fs::read(root.join(&entry.path))?) != entry.after { return Err("Installed bytes differ; retain transaction".into()); }
    }
    println!("{}", serde_json::json!({"state":"committed", "project":plan.project,
        "files": committed.applied_file_count, "backup": committed.backup_path,
        "placements": desired.placements.len(), "pixelSha256":plan.source_image_sha256}));
    Ok(())
}
