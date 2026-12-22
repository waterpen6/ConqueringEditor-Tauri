use super::*;

const RECEIPT: &str = ".conquering-editor/runtime-compatibility-reconciliation-v1.json";

struct Predecessor {
    operation: String,
    transaction: PathBuf,
    previous: (u64, String),
    next: (u64, String),
}

#[derive(Default)]
pub(super) struct Reconciliation {
    evidence: BTreeMap<PathBuf, (PathBuf, String)>,
    pub receipt: Option<(Vec<u8>, Option<String>)>,
}

pub(super) fn prepare(
    current: &Path,
    baseline: Option<&customizations::Baseline>,
    comparison: &mut BTreeMap<String, String>,
    incoming: &BTreeMap<String, String>,
) -> Result<Reconciliation, CommandError> {
    let mut result = Reconciliation::default();
    let Some(baseline) = baseline else { return Ok(result); };
    let candidates: BTreeSet<_> = incoming.iter().filter_map(|(path, target)| {
        let base = baseline.template_files.get(path)?;
        let local = comparison.get(path)?;
        (path != VERSION_MARKER && local != base && local != target && base != target).then_some(path.clone())
    }).collect();
    if candidates.is_empty() { return Ok(result); }
    let root = fs::canonicalize(current).map_err(migration_io)?;
    let parent = root.parent().ok_or_else(|| migration_error("工程没有父目录"))?;
    let transactions = parent.join(".conquering-editor-build-fixes")
        .join(format!("{:x}", Sha256::digest(root.to_string_lossy().as_bytes())));
    let history = storage::scan_file_batch_recovery(&root, &transactions)?;
    if history.requires_attention() { return Err(migration_error("兼容修复事务尚未完成恢复，原工程和模板已保留。")); }
    let mut predecessors = BTreeMap::<String, Vec<Predecessor>>::new();
    for entry in history.entries.iter().filter(|entry| entry.state == "committed" && entry.operation_id.starts_with("feedback-v1-")) {
        let manifest = entry.transaction_path.join("manifest.json");
        let before = fingerprint(&read_migration_file(&entry.transaction_path, &manifest)?);
        if entry.manifest_sha256.as_deref() != Some(before.as_str()) { return Err(migration_error("兼容修复回执已变化。")); }
        let changes = storage::read_committed_file_batch_changes(&root, &transactions, &entry.operation_id)?;
        if fingerprint(&read_migration_file(&entry.transaction_path, &manifest)?) != before { return Err(migration_error("读取期间兼容修复回执已变化。")); }
        result.evidence.insert(manifest, (entry.transaction_path.clone(), before));
        for change in changes.into_iter().filter(|change| candidates.contains(&change.path)) {
            if let (Some(previous), Some(next)) = (change.previous, change.next) {
                predecessors.entry(change.path).or_default().push(Predecessor {
                    operation: entry.operation_id.clone(), transaction: entry.transaction_path.clone(), previous, next,
                });
            }
        }
    }
    let mut receipts = Vec::new();
    for path in candidates {
        let Some(edges) = predecessors.get(&path) else { continue; };
        let bytes = read_migration_file(&root, &root.join(&path))?;
        let local = fingerprint(&bytes);
        if comparison.get(&path) != Some(&local) { return Err(migration_error("准备升级时当前源码已变化。")); }
        let base = &baseline.template_files[&path];
        let mut pending = vec![(local.clone(), bytes, Vec::<String>::new())];
        let mut visited = BTreeSet::new();
        while let Some((hash, after, operations)) = pending.pop() {
            if !visited.insert(hash.clone()) { continue; }
            if &hash == base {
                comparison.insert(path.clone(), base.clone());
                receipts.push(serde_json::json!({"path":path, "sourceSha256":local,
                    "baseSha256":base, "templateSha256":incoming[&path], "operations":operations}));
                break;
            }
            let Ok(after_text) = std::str::from_utf8(&after) else { continue; };
            for edge in edges.iter().filter(|edge| edge.next.1 == hash && edge.next.0 == after.len() as u64) {
                let backup = edge.transaction.join("backup").join(&path);
                
                if !backup.try_exists().map_err(migration_io)? { continue; }
                let before = read_migration_file(&edge.transaction, &backup)?;
                if before.len() as u64 != edge.previous.0 || fingerprint(&before) != edge.previous.1 {
                    return Err(migration_error(format!("兼容修复原件校验失败：{path}，未应用升级。")));
                }
                let Ok(before_text) = std::str::from_utf8(&before) else { continue; };
                if !remake_build::is_known_runtime_compatibility_change(&path, before_text, after_text) { continue; }
                result.evidence.insert(backup, (edge.transaction.clone(), edge.previous.1.clone()));
                let mut chain = operations.clone(); chain.push(edge.operation.clone());
                pending.push((edge.previous.1.clone(), before, chain));
            }
        }
    }
    if !receipts.is_empty() {
        let previous = if root.join(RECEIPT).try_exists().map_err(migration_io)? {
            Some(fingerprint(&read_migration_file(&root, &root.join(RECEIPT))?))
        } else { None };
        let bytes = serde_json::to_vec_pretty(&serde_json::json!({"schemaVersion":1, "files":receipts}))
            .map_err(|error| migration_error(error.to_string()))?;
        result.receipt = Some((bytes, previous));
    }
    Ok(result)
}

pub(super) fn verify(prepared: &Reconciliation) -> Result<(), CommandError> {
    for (path, (root, expected)) in &prepared.evidence {
        if source_entry_is_link_like(&fs::symlink_metadata(root).map_err(migration_io)?)
            || fs::canonicalize(root).map_err(migration_io)? != *root {
            return Err(migration_error("兼容修复证据目录已变化。"));
        }
        if fingerprint(&read_migration_file(root, path)?) != *expected {
            return Err(migration_error("升级期间兼容修复证据已变化，未应用升级。"));
        }
    }
    Ok(())
}

pub(super) fn receipt_path() -> &'static Path { Path::new(RECEIPT) }
