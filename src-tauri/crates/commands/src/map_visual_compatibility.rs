use super::*;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapVisualCompatibilityRequest {
    pub import_id: String,
    pub map_id: u32,
    pub working_copy_path: String,
    pub token: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MapVisualCompatibilityResult {
    pub artifact: ImportPreview,
    pub change_set: ChangeSet,
}

pub struct PreparedMapVisualCompatibility {
    token: String,
    import_id: String,
    map_id: u32,
    session: Option<String>,
    original: ImportedPackage,
    root: PathBuf,
    versions: PathBuf,
    blobs: Mutex<BTreeMap<String, u64>>,
    candidate: Mutex<Option<VerifiedMapVisualCompatibility>>,
}

#[derive(Clone)]
struct VerifiedMapVisualCompatibility {
    path: PathBuf,
    contract: ProjectArtifactContract,
    receipt: String,
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("MAP_VISUAL_COMPATIBILITY_FAILED", message, false)
}
fn io(error: impl std::fmt::Display) -> CommandError { invalid(error.to_string()) }
fn stale() -> CommandError {
    CommandError::new("MAP_VISUAL_COMPATIBILITY_STALE", "地图已更新，旧版填充转换将基于最新内容重排", true)
}
fn digest(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }

pub(crate) fn only_automatic_visual_changes(workspace: &Path, import_id: &str, package: &ImportedPackage) -> Result<bool, CommandError> {
    if !package.contract.is_native() || package.working_copy_path != package.saved_working_copy_path { return Ok(false); }
    let normalized = |path: &Path| PathBuf::from(crate::project_path_support::native_path_string(path));
    let deployed = normalized(&fs::canonicalize(&package.deployed_working_copy_path).map_err(io)?);
    let mut cursor = normalized(&fs::canonicalize(&package.working_copy_path).map_err(io)?);
    let versions = normalized(&fs::canonicalize(workspace.join("versions").join(import_id)).map_err(io)?);
    let mut seen = BTreeSet::new();
    let mut maps = BTreeSet::new();
    while cursor != deployed {
        if cursor.parent() != Some(versions.as_path()) || !seen.insert(cursor.clone()) { return Ok(false); }
        let Some(token) = cursor.file_name().and_then(|name| name.to_str()) else { return Ok(false); };
        let path = workspace.join("map-visual-compatibility-v3/receipts").join(format!("{token}.json"));
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(io(error)),
        };
        let receipt: serde_json::Value = serde_json::from_slice(&bytes).map_err(io)?;
        if receipt["state"] != "adopted" || receipt["importId"] != import_id
            || !receipt["version"].as_u64().is_some_and(|v| (3..=adapters::MAP_VISUAL_COMPATIBILITY_VERSION).contains(&v)) { return Ok(false); }
        let Some(map) = receipt["mapId"].as_u64().and_then(|map| u32::try_from(map).ok()) else { return Ok(false); };
        if !package.maps.contains_key(&map) { return Ok(false); }
        maps.insert(map);
        let Some(source) = receipt["source"].as_str() else { return Ok(false); };
        
        
        
        let source = Path::new(source);
        if !source.is_absolute() || source.components().any(|part| matches!(part,
            std::path::Component::ParentDir | std::path::Component::CurDir)) { return Ok(false); }
        cursor = normalized(source);
    }
    let (contract, originals) = inspect_project_artifact_working_copy(&deployed, &package.contract.format_name())?;
    let originals: BTreeMap<_, _> = originals.into_iter().map(|map| (map.map_id, map)).collect();
    Ok(originals == package.maps
        && package.contract.same_project_identity_after_visual_compatibility(&contract, &maps)
        && adapters::same_authored_files_after_visual_compatibility(&package.working_copy_path, &deployed, &maps)?)
}

impl PreparedMapVisualCompatibility {
    pub(crate) fn protected_paths(&self) -> [PathBuf; 2] {
        [self.original.working_copy_path.clone(), self.versions.clone()]
    }

    pub fn input(&self) -> Result<Option<Vec<u8>>, CommandError> {
        if !adapters::map_visual_compatibility_needed(&self.original.working_copy_path, &self.original.contract, self.map_id)? {
            return Ok(None);
        }
        fs::create_dir_all(self.root.join("inputs")).map_err(io)?;
        let path = self.root.join("inputs").join(format!("{}.zip", self.token));
        adapters::write_map_visual_compatibility_input(&self.original.working_copy_path, &self.original.contract, self.map_id, &path)?;
        let result = fs::read(&path).map_err(io);
        fs::remove_file(&path).map_err(io)?;
        result.map(Some)
    }

    pub fn put(&self, bytes: &[u8]) -> Result<String, CommandError> {
        if bytes.len() > 512 * 1024 * 1024 { return Err(invalid("单个地图兼容资源超出大小限制")); }
        let hash = digest(bytes);
        let mut inventory = self.blobs.lock().map_err(io)?;
        if !inventory.contains_key(&hash) {
            
            
            if inventory.len() >= 150_032 || inventory.values().sum::<u64>() + bytes.len() as u64 > 24 * 1024 * 1024 * 1024 {
                return Err(invalid("地图兼容转换资源超出大小限制"));
            }
            let path = self.root.join("blobs").join(&hash);
            if path.exists() {
                if digest(&fs::read(&path).map_err(io)?) != hash { return Err(invalid("地图兼容原件备份损坏")); }
            } else {
                write_atomic(&path, bytes)?;
            }
            inventory.insert(hash.clone(), bytes.len() as u64);
        }
        Ok(hash)
    }

    pub fn read(&self, hash: &str) -> Result<Vec<u8>, CommandError> {
        let inventory = self.blobs.lock().map_err(io)?;
        let length = inventory.get(hash).ok_or_else(|| invalid("地图兼容资源不属于当前事务"))?;
        let bytes = fs::read(self.root.join("blobs").join(hash)).map_err(io)?;
        if bytes.len() as u64 != *length || digest(&bytes) != hash { return Err(invalid("地图兼容备份回读校验失败")); }
        Ok(bytes)
    }

    pub fn verify(&self, receipt: String) -> Result<(), CommandError> {
        let mut candidate = self.candidate.lock().map_err(io)?;
        if candidate.is_some() { return Err(invalid("转换结果已校验")); }
        let receipt_data: serde_json::Value = serde_json::from_slice(&self.read(&receipt)?).map_err(io)?;
        if receipt_data["version"].as_u64() != Some(adapters::MAP_VISUAL_COMPATIBILITY_VERSION) || receipt_data["result"] != "verified" {
            return Err(invalid("地图兼容转换回执无效"));
        }
        let converted = receipt_data["converted"].as_str().ok_or_else(|| invalid("转换回执缺少结果"))?;
        let backup = receipt_data["backup"].as_str().ok_or_else(|| invalid("转换回执缺少原件"))?;
        let original: serde_json::Value = serde_json::from_slice(&self.read(backup)?).map_err(io)?;
        let saved: serde_json::Value = serde_json::from_slice(&self.read(converted)?).map_err(io)?;
        if saved["version"].as_u64() != Some(1) || saved["projectId"] != original["projectId"]
            || saved["mapUid"] != original["mapUid"] || receipt_data["mapUid"] != saved["mapUid"] {
            return Err(invalid("地图兼容转换回执与原件身份不一致"));
        }
        let mut entries = BTreeMap::new();
        for (name, hash) in saved["entries"].as_object().ok_or_else(|| invalid("转换结果缺少资源清单"))? {
            let hash = hash.as_str().ok_or_else(|| invalid("转换资源摘要无效"))?;
            self.read(hash)?;
            entries.insert(name.clone(), self.root.join("blobs").join(hash));
        }
        
        
        for hash in original["entries"].as_object().ok_or_else(|| invalid("原件缺少资源清单"))?.values() {
            self.read(hash.as_str().ok_or_else(|| invalid("原件资源摘要无效"))?)?;
        }
        let plan = adapters::prepare_map_visual_compatibility_files(&self.original.working_copy_path,
            &self.original.contract, self.map_id, saved["descriptor"].clone(), &entries)?;
        let writable = plan.writes.keys().chain(&plan.removals).cloned().collect();
        let transaction = storage::prepare_derived_working_copy_with_changes(&self.original.working_copy_path,
            &self.versions, &self.token, &writable)?;
        for (name, source) in plan.writes {
            let destination = transaction.staging_root().join(&name);
            match source {
                adapters::MapVisualUpgradeFile::Bytes(bytes) => write_atomic(&destination, &bytes)?,
                adapters::MapVisualUpgradeFile::Source(path) => {
                    fs::create_dir_all(destination.parent().ok_or_else(|| invalid("无效的转换资源路径"))?).map_err(io)?;
                    if destination.exists() { fs::remove_file(&destination).map_err(io)?; }
                    
                    
                    fs::hard_link(path, &destination).map_err(io)?;
                }
            }
        }
        for name in plan.removals { fs::remove_file(transaction.staging_root().join(name)).map_err(io)?; }
        let (contract, maps) = inspect_project_artifact_working_copy(transaction.staging_root(), &self.original.contract.format_name())?;
        let maps = maps.into_iter().map(|map| (map.map_id, map)).collect::<BTreeMap<_, _>>();
        if maps != self.original.maps || !contract.same_project_identity_after_visual_compatibility(&self.original.contract, &BTreeSet::from([self.map_id])) {
            return Err(invalid("填充升级意外改变了地图几何、编号、属性或通行关系，原件已保留"));
        }
        let path = transaction.commit()?;
        write_atomic(&self.root.join("receipts").join(format!("{}.json", self.token)),
            &serde_json::to_vec(&serde_json::json!({"version":adapters::MAP_VISUAL_COMPATIBILITY_VERSION,"state":"verified","importId":self.import_id,
                "mapId":self.map_id,"source":self.original.working_copy_path,"target":path,"receipt":receipt})).map_err(io)?)?;
        *candidate = Some(VerifiedMapVisualCompatibility { path, contract, receipt });
        Ok(())
    }
}

impl WorkspaceService {
    pub fn prepare_map_visual_compatibility(&mut self, request: MapVisualCompatibilityRequest) -> Result<Arc<PreparedMapVisualCompatibility>, CommandError> {
        self.map_visual_compatibility_jobs.retain(|_, job| job.session == self.session_id);
        if request.token.len() != 36 || !request.token.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
            return Err(invalid("地图兼容事务标识无效"));
        }
        if self.map_visual_compatibility_jobs.len() >= 2 || self.map_visual_compatibility_jobs.contains_key(&request.token) {
            return Err(invalid("已有地图兼容转换等待完成"));
        }
        let imported = self.imported_packages.get(&request.import_id).ok_or_else(stale)?;
        if PathBuf::from(crate::project_path_support::native_path_string(&imported.working_copy_path))
            != PathBuf::from(crate::project_path_support::native_path_string(Path::new(&request.working_copy_path)))
            || !imported.maps.contains_key(&request.map_id) {
            return Err(stale());
        }
        let root = self.working_copy_root.as_ref().ok_or_else(|| invalid("工作区未打开"))?;
        let job = Arc::new(PreparedMapVisualCompatibility { token: request.token.clone(), import_id: request.import_id.clone(),
            map_id: request.map_id, session: self.session_id.clone(), original: imported.clone(),
            root: root.join("map-visual-compatibility-v3"), versions: root.join("versions").join(request.import_id),
            blobs: Mutex::new(BTreeMap::new()), candidate: Mutex::new(None) });
        self.map_visual_compatibility_jobs.insert(request.token, job.clone());
        Ok(job)
    }

    pub fn map_visual_compatibility_job(&self, token: &str) -> Result<Arc<PreparedMapVisualCompatibility>, CommandError> {
        let job = self.map_visual_compatibility_jobs.get(token).ok_or_else(stale)?;
        if job.session != self.session_id { return Err(stale()); }
        Ok(job.clone())
    }

    pub fn finish_map_visual_compatibility(&mut self, token: &str) -> Result<(), CommandError> {
        if let Some(job) = self.map_visual_compatibility_jobs.remove(token) {
            let hashes = job.blobs.lock().map_err(io)?.keys().cloned().collect::<Vec<_>>();
            if !hashes.is_empty() {
                write_atomic(&job.root.join("receipts").join(format!("{}.json", job.token)),
                    &serde_json::to_vec(&serde_json::json!({"version":adapters::MAP_VISUAL_COMPATIBILITY_VERSION,"state":"preserved","importId":job.import_id,
                        "mapId":job.map_id,"source":job.original.working_copy_path,"blobHashes":hashes})).map_err(io)?)?;
            }
        }
        Ok(())
    }

    pub fn adopt_map_visual_compatibility(&mut self, token: &str) -> Result<CommandResult<MapVisualCompatibilityResult>, CommandError> {
        let job = self.map_visual_compatibility_job(token)?;
        let verified = job.candidate.lock().map_err(io)?.clone().ok_or_else(|| invalid("转换结果尚未独立校验"))?;
        let current = self.project_summary()?;
        let imported = self.imported_packages.get_mut(&job.import_id).ok_or_else(stale)?;
        if imported.working_copy_path != job.original.working_copy_path { return Err(stale()); }
        
        
        let revision = current.revision;
        if imported.saved_working_copy_path == imported.working_copy_path { imported.saved_working_copy_path = verified.path.clone(); }
        imported.working_copy_path = verified.path;
        imported.verified_working_copy_identity = None;
        imported.contract = verified.contract;
        let artifact = crate::session_restore::package_preview(&job.import_id, imported);
        self.deploy_plans.clear();
        let next = self.next_summary(current, revision);
        self.summary = Some(next.clone());
        let result = CommandResult { operation_id: job.token.clone(), revision,
            value: MapVisualCompatibilityResult { artifact, change_set: change_set(&next, vec![format!("map:{}:presentation-asset", job.map_id)], Vec::new()) }, warnings: Vec::new() };
        let mut result = self.finish_persisted_result(result, SemanticHistoryOperation::StateTransition);
        if let Err(error) = write_atomic(&job.root.join("receipts").join(format!("{}.json", job.token)),
            &serde_json::to_vec(&serde_json::json!({"version":adapters::MAP_VISUAL_COMPATIBILITY_VERSION,"state":"adopted","importId":job.import_id,
                "mapId":job.map_id,"source":job.original.working_copy_path,"receipt":verified.receipt,"revision":revision,
                "blobHashes":job.blobs.lock().map_err(io)?.keys().collect::<Vec<_>>()})).map_err(io)?) {
            result.warnings.push(ValidationIssue::warning("MAP_COMPATIBILITY_RECEIPT_PENDING", error.message));
        }
        self.map_visual_compatibility_jobs.remove(&job.token);
        Ok(result)
    }
}
