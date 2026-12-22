use std::{collections::{BTreeMap, BTreeSet}, fs, path::{Path, PathBuf}};
use adapters::{inspect_asset_library, migrate_asset_library_contents};
use domain::{AssetLibraryMutation, CanonicalAssetLibraryProject, CommandError, ExportResult};
use serde::{Deserialize, Serialize};
use storage::{acquire_working_copy_root_lock, prepare_derived_working_copy_with_changes, write_atomic, WorkingCopyRootLock};
use crate::{asset_library::{self, ImportedAssetLibrary, PreparedAssetLibraryItem, PreparedAssetLibraryItemExport},
    managed_resources::ManagedProjectResource, WorkspaceService, ASSET_LIBRARY_IMPORT_ID};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalAssetLibrarySnapshot {
    pub revision: u64,
    pub project: CanonicalAssetLibraryProject,
    pub can_undo: bool,
    pub can_redo: bool,
    pub migration_issues: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LibraryIndex {
    version: u32,
    revision: u64,
    active: Option<String>,
    undo: Vec<Option<String>>,
    redo: Vec<Option<String>>,
    migrated_sources: BTreeMap<String, String>,
    consumed_legacy_content: BTreeSet<String>,
    #[serde(default)]
    repaired_checkpoints: BTreeMap<String, String>,
    #[serde(flatten)]
    extensions: BTreeMap<String, serde_json::Value>,
}

impl Default for LibraryIndex {
    fn default() -> Self {
        Self { version: 1, revision: 0, active: None, undo: Vec::new(), redo: Vec::new(),
            migrated_sources: BTreeMap::new(), consumed_legacy_content: BTreeSet::new(), repaired_checkpoints: BTreeMap::new(), extensions: BTreeMap::new() }
    }
}

pub struct LegacyAssetLibrarySnapshot {
    origin: String,
    resource: ImportedAssetLibrary,
}

pub struct GlobalAssetLibraryThumbnail {
    path: PathBuf,
    inspection: adapters::AssetLibraryInspection,
    asset_id: String,
}

impl GlobalAssetLibraryThumbnail {
    pub fn run(self) -> Result<Vec<u8>, CommandError> {
        adapters::render_asset_library_image_preview(&self.path, &self.inspection, &self.asset_id)
    }
}

pub struct GlobalAssetLibrary {
    root: PathBuf,
    lock: Option<WorkingCopyRootLock>,
    loaded: Option<(LibraryIndex, ImportedAssetLibrary)>,
    repair_attempted: bool,
    repair_issues: Vec<String>,
    source_leases: BTreeSet<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct GlobalAssetLibraryRetentionSnapshot {
    pub root: PathBuf,
    pub index_bytes: Vec<u8>,
    pub retained: BTreeSet<String>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalAssetLibraryRepairReport {
    migrated_projects: usize,
    skipped_projects: usize,
    issues: Vec<String>,
}
impl GlobalAssetLibraryRepairReport {
    pub fn has_issues(&self) -> bool { !self.issues.is_empty() }
}

impl GlobalAssetLibrary {
    pub fn new(root: PathBuf) -> Self { Self { root, lock: None, loaded: None, repair_attempted: false, repair_issues: Vec::new(), source_leases: BTreeSet::new() } }

    pub fn prepare_retention(&self) -> Result<Option<GlobalAssetLibraryRetentionSnapshot>, CommandError> {
        let Some((index, _)) = &self.loaded else { return Ok(None); };
        
        
        let path = self.root.join("current.json");
        let metadata = fs::symlink_metadata(&path).map_err(io_error)?;
        if !metadata.is_file() || library_link(&metadata) || metadata.len() > 16 * 1024 * 1024 {
            return Err(failure("素材库清理索引不是受限普通文件"));
        }
        let index_bytes = fs::read(path).map_err(io_error)?;
        let persisted: LibraryIndex = serde_json::from_slice(&index_bytes).map_err(|error| failure(error.to_string()))?;
        if &persisted != index { return Err(failure("素材库清理索引与当前状态不一致，原件已保留")); }
        let mut retained = self.source_leases.clone();
        retained.extend(index.undo.iter().chain(&index.redo).chain(std::iter::once(&index.active)).flatten().cloned());
        Ok(Some(GlobalAssetLibraryRetentionSnapshot { root: self.root.clone(), index_bytes, retained }))
    }

    pub fn accept_retention(&self, snapshot: &GlobalAssetLibraryRetentionSnapshot,
        plan: storage::IndexedSnapshotRetentionPlan) -> Result<Option<storage::RetiredWorkingCopyData>, CommandError> {
        if self.prepare_retention()?.as_ref() != Some(snapshot) { return Ok(None); }
        plan.retire().map(Some)
    }

    pub fn resolve_item_source(&mut self, asset_id: String) -> Result<PathBuf, CommandError> {
        let path = self.prepare_item(asset_id)?.resolve_source_path()?;
        
        
        if let Some(id) = &self.loaded.as_ref().unwrap().0.active {
            self.source_leases.insert(id.clone());
        }
        Ok(path)
    }

    pub fn repair_legacy_checkpoints(&mut self, working_copy_root: &Path) -> Result<GlobalAssetLibraryRepairReport, CommandError> {
        self.load()?;
        let mut report = GlobalAssetLibraryRepairReport::default();
        if self.repair_attempted { return Ok(report); }
        let checkpoints = match storage::scan_relocatable_project_session_checkpoints(working_copy_root) {
            Ok(checkpoints) => checkpoints,
            Err(error) => {
                report.issues.push(format!("旧工程保存记录暂不可读：{}；共享库已有内容已保留", error.message));
                storage::ProjectSessionCheckpointReport::default()
            }
        };
        if checkpoints.entries.iter().any(|entry| entry.checkpoint.is_none()) {
            
            report.issues.extend(checkpoints.entries.iter().filter(|entry| entry.checkpoint.is_none())
                .map(|entry| format!("{}：{}；已保留原件，未自动回退旧素材", entry.path.display(), entry.message)));
        } else {
            let mut latest = BTreeMap::<String, &storage::ProjectSessionCheckpoint>::new();
            for checkpoint in checkpoints.valid_checkpoints() {
                let origin = normalize_origin(&checkpoint.project_root);
                if latest.get(&origin).is_none_or(|previous| (checkpoint.updated_at_unix_ms, &checkpoint.session_id)
                    > (previous.updated_at_unix_ms, &previous.session_id)) {
                    latest.insert(origin, checkpoint);
                }
            }
            for (origin, checkpoint) in latest {
                let Some(resource) = checkpoint.resources.iter().find(|resource| resource.resource_id == ASSET_LIBRARY_IMPORT_ID
                    && resource.format == "asset-library-v1") else { continue; };
                let token = format!("{}:{}", checkpoint.session_id, resource.current_version);
                if self.loaded.as_ref().unwrap().0.repaired_checkpoints.get(&origin) == Some(&token) {
                    report.skipped_projects += 1;
                    continue;
                }
                let migrate = (|| -> Result<(), CommandError> {
                    let path = storage::resolve_working_copy_locator(working_copy_root, &resource.current_version)?;
                    let inspection = inspect_asset_library(&path)?;
                    let legacy = LegacyAssetLibrarySnapshot { origin: origin.clone(), resource: ImportedAssetLibrary {
                        source_assets_root: PathBuf::from(&checkpoint.project_root), working_copy_path: path.clone(),
                        saved_working_copy_path: path, source_baseline_sha256: None, inspection,
                    } };
                    let operation_id = format!("upgrade-{}-{}", std::process::id(), self.loaded.as_ref().unwrap().0.revision + 1);
                    self.adopt(&operation_id, Some(legacy))?;
                    let (mut index, current) = self.loaded.as_ref().unwrap().clone();
                    index.repaired_checkpoints.insert(origin.clone(), token);
                    self.commit(index, current)?;
                    Ok(())
                })();
                match migrate {
                    Ok(()) => report.migrated_projects += 1,
                    Err(error) => report.issues.push(format!("{}：{}；旧素材原件已保留", checkpoint.project_root, error.message)),
                }
            }
        }
        if let Err(error) = write_atomic(&self.root.join("last-upgrade-repair.json"),
            &serde_json::to_vec_pretty(&report).map_err(|error| failure(error.to_string()))?) {
            report.issues.push(format!("修复记录未能写入：{}；共享库已有内容已保留", error.message));
        }
        self.repair_issues = report.issues.clone();
        self.repair_attempted = true;
        Ok(report)
    }

    fn load(&mut self) -> Result<(), CommandError> {
        if self.loaded.is_some() { return Ok(()); }
        if self.lock.is_none() {
            self.lock = Some(acquire_working_copy_root_lock(&self.root, "global-asset-library")?);
        }
        self.root = fs::canonicalize(&self.root).map_err(io_error)?;
        let path = self.root.join("current.json");
        let mut initialize = false;
        let index = match fs::symlink_metadata(&path) {
            Ok(metadata) => {
                if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > 16 * 1024 * 1024 {
                    return Err(failure("全局素材库索引不是大小受限的普通文件"));
                }
                serde_json::from_slice::<LibraryIndex>(&fs::read(&path).map_err(io_error)?)
                    .map_err(|error| failure(format!("全局素材库索引损坏，原件已保留：{error}")))?
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let snapshots = self.root.join("snapshots");
                if snapshots.exists() && fs::read_dir(&snapshots).map_err(io_error)?.next().is_some() {
                    return Err(failure("全局素材库索引缺失，已有快照已保留；不会以空库覆盖"));
                }
                initialize = true;
                LibraryIndex::default()
            },
            Err(error) => return Err(io_error(error)),
        };
        if index.version != 1 || index.undo.len() + index.redo.len() > 64 || index.revision > 9_007_199_254_740_991 {
            return Err(failure("全局素材库索引版本或历史状态无效，原件已保留"));
        }
        for id in index.undo.iter().chain(&index.redo).chain(std::iter::once(&index.active)).flatten() {
            validate_snapshot_id(id)?;
        }
        let resource = self.read_snapshot(index.active.as_deref())?;
        if initialize {
            write_atomic(&path, &serde_json::to_vec_pretty(&index).map_err(|error| failure(error.to_string()))?)?;
        }
        self.loaded = Some((index, resource));
        Ok(())
    }

    fn read_snapshot(&self, id: Option<&str>) -> Result<ImportedAssetLibrary, CommandError> {
        let path = if let Some(id) = id {
            validate_snapshot_id(id)?;
            let path = self.root.join("snapshots").join(id);
            let metadata = fs::symlink_metadata(&path).map_err(io_error)?;
            if !metadata.is_dir() || metadata.file_type().is_symlink() { return Err(failure("素材快照目录无效")); }
            path
        } else {
            let empty = self.root.join("empty");
            fs::create_dir_all(&empty).map_err(io_error)?;
            empty
        };
        let inspection = inspect_asset_library(&path)?;
        if id.is_none() && inspection.project.initialized { return Err(failure("全局素材库空版本目录包含未登记内容，原件已保留")); }
        Ok(ImportedAssetLibrary { source_assets_root: self.root.clone(), working_copy_path: path.clone(),
            saved_working_copy_path: path, source_baseline_sha256: None, inspection })
    }

    pub fn snapshot(&mut self) -> Result<GlobalAssetLibrarySnapshot, CommandError> {
        self.load()?;
        let (index, resource) = self.loaded.as_ref().unwrap();
        Ok(GlobalAssetLibrarySnapshot { revision: index.revision, project: resource.inspection.project.clone(),
            can_undo: !index.undo.is_empty(), can_redo: !index.redo.is_empty(), migration_issues: self.repair_issues.clone() })
    }

    fn commit(&mut self, mut index: LibraryIndex, resource: ImportedAssetLibrary) -> Result<GlobalAssetLibrarySnapshot, CommandError> {
        index.revision = index.revision.checked_add(1).filter(|value| *value <= 9_007_199_254_740_991)
            .ok_or_else(|| failure("全局素材库版本超出范围"))?;
        let bytes = serde_json::to_vec_pretty(&index).map_err(|error| failure(error.to_string()))?;
        if bytes.len() > 16 * 1024 * 1024 { return Err(failure("素材库迁移记录超过安全上限，旧版本已保留")); }
        write_atomic(&self.root.join("current.json"), &bytes)?;
        self.loaded = Some((index, resource));
        self.snapshot()
    }

    pub fn mutate(&mut self, operation_id: &str, mutation: &AssetLibraryMutation) -> Result<GlobalAssetLibrarySnapshot, CommandError> {
        self.load()?;
        validate_snapshot_id(operation_id)?;
        let (mut index, resource) = self.loaded.as_ref().unwrap().clone();
        asset_library::verify_imported(&resource)?;
        let transaction = prepare_derived_working_copy_with_changes(
            &resource.working_copy_path, &self.root.join("snapshots"), operation_id,
            &asset_library::writable_paths(&resource, Some(mutation)))?;
        let inspection = adapters::mutate_asset_library(transaction.staging_root(), mutation)?;
        if inspection == resource.inspection { return self.snapshot(); }
        let path = transaction.commit()?;
        index.undo.push(index.active.clone());
        if index.undo.len() > 64 { index.undo.remove(0); }
        index.redo.clear();
        index.active = Some(operation_id.into());
        self.commit(index, ImportedAssetLibrary { working_copy_path: path.clone(), saved_working_copy_path: path, inspection, ..resource })
    }

    pub fn history(&mut self, redo: bool) -> Result<GlobalAssetLibrarySnapshot, CommandError> {
        self.load()?;
        let mut index = self.loaded.as_ref().unwrap().0.clone();
        let target = if redo { index.redo.pop() } else { index.undo.pop() };
        let Some(target) = target else { return self.snapshot(); };
        let resource = self.read_snapshot(target.as_deref())?;
        if redo { index.undo.push(index.active); } else { index.redo.push(index.active); }
        index.active = target;
        self.commit(index, resource)
    }

    pub fn adopt(&mut self, operation_id: &str, legacy: Option<LegacyAssetLibrarySnapshot>) -> Result<GlobalAssetLibrarySnapshot, CommandError> {
        self.load()?;
        let Some(legacy) = legacy else { return self.snapshot(); };
        let (mut index, resource) = self.loaded.as_ref().unwrap().clone();
        if !legacy.resource.inspection.project.initialized || index.migrated_sources.get(&legacy.origin) == Some(&legacy.resource.inspection.fingerprint) {
            return self.snapshot();
        }
        validate_snapshot_id(operation_id)?;
        asset_library::verify_imported(&resource)?;
        let transaction = prepare_derived_working_copy_with_changes(
            &resource.working_copy_path, &self.root.join("snapshots"), operation_id,
            &asset_library::writable_paths(&resource, None))?;
        let inspection = migrate_asset_library_contents(transaction.staging_root(), &legacy.resource.working_copy_path,
            &legacy.resource.inspection, &legacy.origin, &mut index.consumed_legacy_content)?;
        index.migrated_sources.insert(legacy.origin, legacy.resource.inspection.fingerprint);
        if inspection == resource.inspection { return self.commit(index, resource); }
        let path = transaction.commit()?;
        index.active = Some(operation_id.into());
        index.undo.push(self.loaded.as_ref().unwrap().0.active.clone());
        if index.undo.len() > 64 { index.undo.remove(0); }
        index.redo.clear();
        self.commit(index, ImportedAssetLibrary { working_copy_path: path.clone(), saved_working_copy_path: path, inspection, ..resource })
    }

    pub fn prepare_item(&mut self, asset_id: String) -> Result<PreparedAssetLibraryItem, CommandError> {
        self.load()?;
        asset_library::prepare_preview_item(&self.loaded.as_ref().unwrap().1, asset_id)
    }

    pub fn thumbnail(&mut self, asset_id: &str) -> Result<GlobalAssetLibraryThumbnail, CommandError> {
        self.load()?;
        let resource = &self.loaded.as_ref().unwrap().1;
        asset_library::prepare_preview_item(resource, asset_id.to_owned())?;
        Ok(GlobalAssetLibraryThumbnail { path: resource.working_copy_path.clone(), inspection: resource.inspection.clone(), asset_id: asset_id.to_owned() })
    }

    pub fn prepare_export_item(&mut self, operation_id: String, asset_id: String, target: String) -> Result<PreparedAssetLibraryItemExport, CommandError> {
        self.load()?;
        let (index, resource) = self.loaded.as_ref().unwrap();
        asset_library::prepare_item_export(operation_id, index.revision, resource, asset_id, target)
    }

    pub fn export(&mut self, operation_id: &str, target: &Path) -> Result<ExportResult, CommandError> {
        self.load()?;
        let resource = &self.loaded.as_ref().unwrap().1;
        let receipt = resource.export(target, &self.root.join("exports"), operation_id)?;
        Ok(ExportResult { import_id: "global-asset-library".into(), format: "asset-library-v1".into(),
            artifact_path: receipt.artifact_path.to_string_lossy().into_owned(), entry_count: receipt.entry_count,
            archive_bytes: receipt.total_bytes })
    }
}

impl WorkspaceService {
    pub fn legacy_asset_library(&self, root_path: &str) -> Result<Option<LegacyAssetLibrarySnapshot>, CommandError> {
        let Some(summary) = self.summary.as_ref().filter(|summary| summary.root_path == root_path) else { return Ok(None); };
        Ok(self.managed_resources.get_typed::<ImportedAssetLibrary>(ASSET_LIBRARY_IMPORT_ID).map(|resource| LegacyAssetLibrarySnapshot {
            origin: normalize_origin(&summary.root_path),
            resource: resource.clone(),
        }))
    }
}

fn validate_snapshot_id(id: &str) -> Result<(), CommandError> {
    if id.is_empty() || id.len() > 160 || !id.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')) {
        return Err(failure("全局素材库快照标识无效"));
    }
    Ok(())
}

fn library_link(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    { metadata.file_type().is_symlink() }
}

fn normalize_origin(path: &str) -> String {
    path.replace('\\', "/").trim_end_matches('/').trim_start_matches("//?/").to_lowercase()
}
fn io_error(error: std::io::Error) -> CommandError { failure(format!("全局素材库读写失败，原版本已保留：{error}")) }
fn failure(message: impl Into<String>) -> CommandError { CommandError::new("GLOBAL_ASSET_LIBRARY_FAILED", message, false) }
