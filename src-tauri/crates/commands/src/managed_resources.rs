use std::{
    any::Any,
    collections::{BTreeMap, BTreeSet},
    fmt::Debug,
    fs,
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use adapters::{inspect_preview_audio, MAX_BATTLE_MUSIC_BYTES};
use domain::{
    CapabilityEntry, CommandError, CommandResult, DeployTargetScope, ExportResult,
    ManagedProjectResourceDescriptor, ValidationIssue,
};
use serde_json::Value;
use storage::{prepare_atomic_file_write, prepare_directory_exchange};

const MAX_MANAGED_PREVIEW_SELECTOR_BYTES: usize = 4 * 1024;
const MAX_MANAGED_IMAGE_PREVIEW_BYTES: usize = 4 * 1024 * 1024;
const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
pub(super) const MANAGED_RESOURCE_CHECKPOINT_RESTORE_SCHEMA: &str =
    "managed-resource-checkpoint-restore-v1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ManagedResourceStateFile {
    pub(super) relative_path: String,
    pub(super) bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OwnedManagedResourceStateFile {
    pub(super) target_scope: DeployTargetScope,
    pub(super) relative_path: String,
    pub(super) bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OwnedManagedResourceRemoval {
    pub(super) target_scope: DeployTargetScope,
    pub(super) relative_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ManagedDeploymentInventory {
    pub(super) target_scope: DeployTargetScope,
    pub(super) resource_ids: Vec<String>,
    pub(super) file_names: Vec<String>,
    pub(super) state_files: Vec<OwnedManagedResourceStateFile>,
    pub(super) removal_names: Vec<String>,
}

#[derive(Debug)]
pub(super) struct ManagedResourceExportReceipt {
    pub(super) artifact_path: PathBuf,
    pub(super) entry_count: u64,
    pub(super) total_bytes: u64,
    pub(super) warnings: Vec<ValidationIssue>,
}

#[derive(Debug, Clone)]
pub(super) struct ManagedResourceSessionState {
    pub(super) descriptor: ManagedProjectResourceDescriptor,
    pub(super) source_path: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
}

pub(super) struct ManagedDirectoryExportRequest<'a> {
    pub(super) resource_label: &'static str,
    pub(super) backup_issue_code: &'static str,
    pub(super) target: &'a Path,
    pub(super) transaction_root: &'a Path,
    pub(super) operation_id: &'a str,
    pub(super) protected_roots: &'a [&'a Path],
    pub(super) state_files: Vec<ManagedResourceStateFile>,
}

pub(super) trait ManagedProjectResourceClone {
    fn clone_box(&self) -> Box<dyn ManagedProjectResource>;
}

impl<T> ManagedProjectResourceClone for T
where
    T: ManagedProjectResource + Clone + 'static,
{
    fn clone_box(&self) -> Box<dyn ManagedProjectResource> {
        Box::new(self.clone())
    }
}

pub(super) trait ManagedProjectResource: Debug + ManagedProjectResourceClone + Send + Sync {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor;
    fn target_scope(&self) -> DeployTargetScope {
        DeployTargetScope::Assets
    }
    fn session_state(&self) -> ManagedResourceSessionState;
    fn source_baseline_sha256(&self) -> Option<&str> {
        None
    }
    fn is_dirty(&self) -> bool;
    fn checkpoint(&mut self);
    fn deployment_checkpoint(&mut self) {
        self.checkpoint();
    }
    fn deployment_blocker(&self) -> Option<String> {
        None
    }
    fn verify_deployment_source(&self) -> Result<(), CommandError> {
        Ok(())
    }
    fn deployment_removals(&self) -> Result<Vec<String>, CommandError> {
        Ok(Vec::new())
    }
    fn validate(&self) -> Result<ValidationIssue, CommandError>;
    fn image_preview_png(&self, _selector: &Value) -> Result<Vec<u8>, CommandError> {
        Err(CommandError::new(
            "MANAGED_RESOURCE_PREVIEW_UNSUPPORTED",
            format!(
                "受管资源 {} 没有注册图片预览 Provider",
                self.descriptor().resource_id
            ),
            false,
        )
        .field("resourceId"))
    }
    fn audio_preview_mp3(&self, _selector: &Value) -> Result<Vec<u8>, CommandError> {
        Err(CommandError::new(
            "MANAGED_RESOURCE_AUDIO_PREVIEW_UNSUPPORTED",
            format!(
                "受管资源 {} 没有注册音频预览 Provider",
                self.descriptor().resource_id
            ),
            false,
        )
        .field("resourceId"))
    }
    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError>;
    fn validated_state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        self.validate()?;
        self.state_files()
    }
    fn verify_staged(&self, root: &Path) -> Result<(), CommandError>;
    fn verify_staged_file_batch(
        &self,
        root: &Path,
        _applied_files: &[String],
        _removed_files: &[String],
    ) -> Result<(), CommandError> {
        self.verify_staged(root)
    }
    fn export(
        &self,
        target: &Path,
        transaction_root: &Path,
        operation_id: &str,
    ) -> Result<ManagedResourceExportReceipt, CommandError>;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

pub struct PreparedManagedImagePreview {
    resource_id: String,
    resource: Arc<dyn ManagedProjectResource>,
    selector: Value,
}

pub struct PreparedManagedImagePreviewExport {
    operation_id: String,
    revision: u64,
    target_path: PathBuf,
    preview: PreparedManagedImagePreview,
}

impl PreparedManagedImagePreview {
    pub fn run(self) -> Result<Vec<u8>, CommandError> {
        let bytes = self.resource.image_preview_png(&self.selector)?;
        if bytes.is_empty()
            || bytes.len() > MAX_MANAGED_IMAGE_PREVIEW_BYTES
            || !bytes.starts_with(PNG_SIGNATURE)
        {
            return Err(CommandError::internal(format!(
                "受管资源 {} 的图片预览 Provider 返回了无效 PNG",
                self.resource_id
            )));
        }
        Ok(bytes)
    }
}

impl PreparedManagedImagePreviewExport {
    pub(super) fn new(
        operation_id: String,
        revision: u64,
        target_path: String,
        preview: PreparedManagedImagePreview,
    ) -> Result<Self, CommandError> {
        let target = target_path.trim();
        if target.is_empty() || target != target_path {
            return Err(CommandError::new(
                "INVALID_EXPORT_TARGET",
                "卡面图片另存目标不能为空或包含首尾空白",
                false,
            )
            .field("targetPath"));
        }
        if Path::new(target)
            .extension()
            .and_then(|value| value.to_str())
            .is_none_or(|value| !value.eq_ignore_ascii_case("png"))
        {
            return Err(CommandError::new(
                "INVALID_EXPORT_TARGET",
                "卡面图片必须另存为 .png 文件",
                false,
            )
            .field("targetPath"));
        }
        Ok(Self {
            operation_id,
            revision,
            target_path: PathBuf::from(target),
            preview,
        })
    }

    pub fn run(self) -> Result<CommandResult<ExportResult>, CommandError> {
        let Self {
            operation_id,
            revision,
            target_path,
            preview,
        } = self;
        let resource_id = preview.resource_id.clone();
        let session = preview.resource.session_state();
        let bytes = preview.run()?;
        let transaction = prepare_atomic_file_write(&target_path, &operation_id)?;
        if transaction.target_path().starts_with(&session.source_path)
            || transaction
                .target_path()
                .starts_with(&session.working_copy_path)
            || transaction
                .target_path()
                .starts_with(&session.saved_working_copy_path)
        {
            return Err(CommandError::new(
                "UNSAFE_PATH",
                "卡面图片另存目标不能位于游戏工程或编辑器工作副本内部",
                false,
            )
            .field("targetPath"));
        }
        transaction.write_bytes(&bytes)?;
        let artifact_path = transaction.commit()?;
        Ok(CommandResult {
            operation_id,
            revision,
            value: ExportResult {
                import_id: resource_id,
                format: "managed-image-preview-png".into(),
                artifact_path: artifact_path.to_string_lossy().into_owned(),
                entry_count: 1,
                archive_bytes: bytes.len() as u64,
            },
            warnings: Vec::new(),
        })
    }
}

pub struct PreparedManagedAudioPreview {
    resource_id: String,
    resource: Box<dyn ManagedProjectResource>,
    selector: Value,
}

impl PreparedManagedAudioPreview {
    pub fn run(self) -> Result<Vec<u8>, CommandError> {
        let bytes = self.resource.audio_preview_mp3(&self.selector)?;
        if bytes.is_empty() || bytes.len() as u64 > MAX_BATTLE_MUSIC_BYTES {
            return Err(CommandError::internal(format!(
                "受管资源 {} 的音频预览 Provider 返回了空数据或超过 40 MiB",
                self.resource_id
            )));
        }
        inspect_preview_audio(&bytes, &self.resource_id).map_err(|error| {
            CommandError::internal(format!(
                "受管资源 {} 的音频预览 Provider 返回了无效音频：{}",
                self.resource_id, error.message
            ))
        })?;
        Ok(bytes)
    }
}

pub(super) struct ManagedResourcePreparation {
    pub(super) resource: Option<Box<dyn ManagedProjectResource>>,
    pub(super) capabilities: Vec<CapabilityEntry>,
    pub(super) warnings: Vec<ValidationIssue>,
}

pub(super) struct ManagedResourceRestoreRequest {
    pub(super) source_path: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) source_baseline_sha256: Option<String>,
    pub(super) checkpoint_verified: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ManagedResourceSourceRoot {
    Assets,
    Main,
    App,
}

impl ManagedResourceSourceRoot {
    fn relative_path(self) -> &'static str {
        match self {
            Self::Assets => "app/src/main/assets",
            Self::Main => "app/src/main",
            Self::App => "app",
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct ManagedResourceProviderRegistration {
    pub(super) resource_id: &'static str,
    pub(super) source_root: ManagedResourceSourceRoot,
    pub(super) prepare: fn(&Path, &Path, &str) -> Result<ManagedResourcePreparation, CommandError>,
    pub(super) restore:
        fn(ManagedResourceRestoreRequest) -> Result<Box<dyn ManagedProjectResource>, CommandError>,
}

#[derive(Default, Clone)]
pub(super) struct ManagedResourceRegistry {
    entries: BTreeMap<String, Arc<dyn ManagedProjectResource>>,
    deployed_working_copy_paths: BTreeMap<String, PathBuf>,
    restorers: BTreeMap<String, fn(ManagedResourceRestoreRequest) -> Result<Box<dyn ManagedProjectResource>, CommandError>>,
}



fn mutable_resource(resource: &mut Arc<dyn ManagedProjectResource>) -> &mut dyn ManagedProjectResource {
    if Arc::get_mut(resource).is_none() {
        *resource = Arc::from(resource.clone_box());
    }
    Arc::get_mut(resource).expect("resource has a unique owner after copy-on-write")
}

pub(super) struct PreparedManagedResourceRegistry {
    pub(super) registry: ManagedResourceRegistry,
    pub(super) capabilities: Vec<CapabilityEntry>,
    pub(super) warnings: Vec<ValidationIssue>,
}

#[derive(Debug)]
pub(super) struct ValidatedDeploymentCheckpoints {
    resource_ids: Vec<String>,
}

impl ManagedResourceRegistry {
    pub(super) fn saved_pending_snapshot(&self) -> Result<Self, CommandError> {
        let mut snapshot = Self::default();
        for id in self.pending_deployment_ids() {
            let resource = &self.entries[&id];
            let state = resource.session_state();
            if resource.is_dirty() || state.working_copy_path != state.saved_working_copy_path {
                return Err(CommandError::new("MAP_OPERATION_UNSAVED_DRAFT", "资源工作副本尚未保存，不能重载工程", true).field("resourceId"));
            }
            snapshot.entries.insert(id.clone(), Arc::clone(resource));
            snapshot.deployed_working_copy_paths.insert(id.clone(), self.deployed_working_copy_paths[&id].clone());
            if let Some(restore) = self.restorers.get(&id) {
                snapshot.restorers.insert(id.clone(), *restore);
            }
        }
        Ok(snapshot)
    }

    pub(super) fn restore_pending_snapshot(&mut self, snapshot: Self) {
        self.entries.extend(snapshot.entries);
        self.deployed_working_copy_paths.extend(snapshot.deployed_working_copy_paths);
        self.restorers.extend(snapshot.restorers);
    }

    pub(super) fn exclude_deployed_snapshot_resources(&mut self, ids: &BTreeSet<String>) {
        self.entries.retain(|id, _| !ids.contains(id));
        self.deployed_working_copy_paths.retain(|id, _| !ids.contains(id));
        self.restorers.retain(|id, _| !ids.contains(id));
    }

    pub(super) fn descriptors(&self) -> Vec<ManagedProjectResourceDescriptor> {
        self.entries
            .values()
            .map(|resource| resource.descriptor())
            .collect()
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = (&str, &dyn ManagedProjectResource)> {
        self.entries
            .iter()
            .map(|(id, resource)| (id.as_str(), resource.as_ref()))
    }

    pub(super) fn contains(&self, resource_id: &str) -> bool {
        self.entries.contains_key(resource_id)
    }

    pub(super) fn insert_restored(
        &mut self,
        provider_id: &str,
        resource: Box<dyn ManagedProjectResource>,
        deployed_working_copy_path: PathBuf,
    ) -> Result<(), CommandError> {
        self.insert_with_deployment_checkpoint(provider_id, resource, deployed_working_copy_path)
    }

    pub(super) fn get_typed<T: Any>(&self, resource_id: &str) -> Option<&T> {
        self.entries.get(resource_id)?.as_any().downcast_ref::<T>()
    }

    pub(super) fn get_typed_mut<T: Any>(&mut self, resource_id: &str) -> Option<&mut T> {
        mutable_resource(self.entries.get_mut(resource_id)?)
            .as_any_mut()
            .downcast_mut::<T>()
    }

    pub(super) fn checkpoint(&mut self, resource_id: &str) -> bool {
        let Some(resource) = self.entries.get_mut(resource_id) else {
            return false;
        };
        mutable_resource(resource).checkpoint();
        true
    }

    pub(super) fn checkpoint_all(&mut self) {
        for resource in self.entries.values_mut() {
            mutable_resource(resource).checkpoint();
        }
    }

    pub(super) fn deployed_working_copy_path(&self, resource_id: &str) -> Option<&Path> {
        self.deployed_working_copy_paths
            .get(resource_id)
            .map(PathBuf::as_path)
    }

    pub(super) fn pending_deployment_ids(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter(|(resource_id, resource)| {
                self.deployed_working_copy_paths
                    .get(*resource_id)
                    .is_none_or(|deployed| deployed != &resource.session_state().working_copy_path)
            })
            .map(|(resource_id, _)| resource_id.clone())
            .collect()
    }

    pub(super) fn validate_deployment_checkpoints(
        &self,
        resource_ids: &[String],
    ) -> Result<ValidatedDeploymentCheckpoints, CommandError> {
        let mut unique_ids = BTreeSet::new();
        for resource_id in resource_ids {
            if !unique_ids.insert(resource_id.clone()) {
                return Err(CommandError::internal(format!(
                    "部署保存点集合包含重复受管资源 {resource_id}"
                )));
            }
            if !self.entries.contains_key(resource_id) {
                return Err(CommandError::internal(format!(
                    "部署提交前受管资源 {resource_id} 的注册信息意外丢失"
                )));
            }
            if !self.deployed_working_copy_paths.contains_key(resource_id) {
                return Err(CommandError::internal(format!(
                    "部署提交前受管资源 {resource_id} 缺少部署检查点"
                )));
            }
        }
        Ok(ValidatedDeploymentCheckpoints {
            resource_ids: resource_ids.to_vec(),
        })
    }

    pub(super) fn apply_validated_deployment_checkpoints(
        &mut self,
        checkpoints: ValidatedDeploymentCheckpoints,
    ) {
        for resource_id in checkpoints.resource_ids {
            let deployed_path = {
                let resource = self.entries.get_mut(&resource_id).unwrap_or_else(|| {
                    panic!(
                        "已通过部署提交前预检的受管资源 {resource_id} 不得在提交期间从注册表消失"
                    )
                });
                mutable_resource(resource).deployment_checkpoint();
                resource.session_state().working_copy_path
            };
            self.deployed_working_copy_paths
                .insert(resource_id, deployed_path);
        }
    }

    pub(super) fn dirty_ids(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter(|(_, resource)| resource.is_dirty())
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub(super) fn deployment_blockers(&self) -> Vec<String> {
        self.entries
            .values()
            .filter_map(|resource| resource.deployment_blocker())
            .collect()
    }

    pub(super) fn deployment_inventory(&self) -> Result<ManagedDeploymentInventory, CommandError> {
        self.deployment_inventory_with_scope(DeployTargetScope::Assets)
    }

    pub(super) fn file_batch_deployment_inventory(&self) -> Result<ManagedDeploymentInventory, CommandError> {
        self.deployment_inventory_with_scope(DeployTargetScope::App)
    }

    fn deployment_inventory_with_scope(&self, minimum_scope: DeployTargetScope) -> Result<ManagedDeploymentInventory, CommandError> {
        let mut owners = BTreeMap::new();
        let mut resource_ids = Vec::new();
        let mut state_files = Vec::new();
        let mut removals = Vec::new();
        let mut target_scope = minimum_scope;
        for (owner_id, resource) in &self.entries {
            let descriptor = resource.descriptor();
            let mut resource_removals = resource.deployment_removals()?;
            let state = resource.session_state();
            let pending_deployment = self
                .deployed_working_copy_paths
                .get(owner_id)
                .is_none_or(|deployed| deployed != &state.working_copy_path);
            if !pending_deployment && !descriptor.exportable && resource_removals.is_empty() {
                continue;
            }
            let expected = descriptor
                .file_names
                .iter()
                .map(|path| normalized_relative_path(path))
                .collect::<Result<BTreeSet<_>, _>>()?;
            let states = resource.validated_state_files()?;
            let actual = states
                .iter()
                .map(|state| normalized_relative_path(&state.relative_path))
                .collect::<Result<BTreeSet<_>, _>>()?;
            if actual != expected || actual.len() != states.len() {
                return Err(CommandError::new(
                    "MANAGED_RESOURCE_INVENTORY_MISMATCH",
                    format!("受管资源 {owner_id} 的导出文件库存与打开工程时冻结的描述不一致"),
                    false,
                ));
            }
            if pending_deployment {
                resource_removals.extend(self.removals_since_deployment(owner_id, &expected)?);
                resource_removals.sort();
                resource_removals.dedup();
            }
            if !pending_deployment
                && resource_removals.is_empty()
                && source_state_files_match(&state.source_path, &states)?
            {
                continue;
            }
            resource.verify_deployment_source()?;
            let deletion_only = states.is_empty() && !resource_removals.is_empty();
            let empty_checkpoint = states.is_empty() && resource_removals.is_empty();
            if empty_checkpoint {
                
                
                resource.verify_staged(&state.source_path)?;
            } else if !deletion_only {
                ensure_publishable(owner_id, &descriptor)?;
            }
            let resource_scope = resource.target_scope();
            target_scope = match (target_scope, resource_scope) {
                (_, DeployTargetScope::App) => DeployTargetScope::App,
                (DeployTargetScope::Assets, DeployTargetScope::Main) => DeployTargetScope::Main,
                (current, _) => current,
            };
            resource_ids.push(owner_id.clone());
            for state in states {
                let target_path = deployment_relative_path(
                    resource_scope,
                    DeployTargetScope::App,
                    &state.relative_path,
                )?;
                register_owned_path(&mut owners, owner_id, &target_path)?;
                state_files.push(OwnedManagedResourceStateFile {
                    target_scope: resource_scope,
                    relative_path: state.relative_path,
                    bytes: state.bytes,
                });
            }
            for relative_path in resource_removals {
                let target_path = deployment_relative_path(
                    resource_scope,
                    DeployTargetScope::App,
                    &relative_path,
                )?;
                register_owned_path(&mut owners, owner_id, &target_path)?;
                removals.push(OwnedManagedResourceRemoval {
                    target_scope: resource_scope,
                    relative_path,
                });
            }
        }
        state_files.sort_by(|left, right| {
            let left_path = deployment_relative_path(
                left.target_scope,
                DeployTargetScope::App,
                &left.relative_path,
            )
            .expect("受管资源路径已在收集阶段验证");
            let right_path = deployment_relative_path(
                right.target_scope,
                DeployTargetScope::App,
                &right.relative_path,
            )
            .expect("受管资源路径已在收集阶段验证");
            normalized_sort_key(&left_path).cmp(&normalized_sort_key(&right_path))
        });
        let mut file_names = state_files
            .iter()
            .map(|state| {
                deployment_relative_path(state.target_scope, target_scope, &state.relative_path)
            })
            .collect::<Result<Vec<_>, _>>()?;
        file_names.sort_by_key(|path| normalized_sort_key(path));
        removals.sort_by(|left, right| {
            let left_path = deployment_relative_path(
                left.target_scope,
                DeployTargetScope::App,
                &left.relative_path,
            )
            .expect("受管资源删除路径已在收集阶段验证");
            let right_path = deployment_relative_path(
                right.target_scope,
                DeployTargetScope::App,
                &right.relative_path,
            )
            .expect("受管资源删除路径已在收集阶段验证");
            normalized_sort_key(&left_path).cmp(&normalized_sort_key(&right_path))
        });
        let mut removal_names = removals
            .iter()
            .map(|removal| {
                deployment_relative_path(removal.target_scope, target_scope, &removal.relative_path)
            })
            .collect::<Result<Vec<_>, _>>()?;
        removal_names.sort_by_key(|path| normalized_sort_key(path));
        Ok(ManagedDeploymentInventory {
            target_scope,
            resource_ids,
            file_names,
            state_files,
            removal_names,
        })
    }

    fn removals_since_deployment(
        &self,
        owner_id: &str,
        current_files: &BTreeSet<String>,
    ) -> Result<Vec<String>, CommandError> {
        let Some(restore) = self.restorers.get(owner_id) else { return Ok(Vec::new()); };
        let resource = &self.entries[owner_id];
        let state = resource.session_state();
        let deployed = self.deployed_working_copy_paths.get(owner_id)
            .ok_or_else(|| CommandError::internal("受管资源缺少部署检查点"))?;
        let previous = restore(ManagedResourceRestoreRequest {
            source_path: state.source_path.clone(),
            working_copy_path: deployed.clone(),
            saved_working_copy_path: deployed.clone(),
            source_baseline_sha256: resource.source_baseline_sha256().map(str::to_owned),
            checkpoint_verified: false,
        })?;
        let previous_descriptor = previous.descriptor();
        if previous_descriptor.resource_id != owner_id
            || previous_descriptor.format != resource.descriptor().format
            || previous.target_scope() != resource.target_scope() {
            return Err(CommandError::internal("已部署资源的身份或发布范围不一致"));
        }
        let expected = previous_descriptor.file_names.iter()
            .map(|name| normalized_relative_path(name)).collect::<Result<BTreeSet<_>, _>>()?;
        
        
        if expected.is_subset(current_files) {
            return Ok(Vec::new());
        }
        let previous_states = previous.validated_state_files()?;
        let actual = previous_states.iter()
            .map(|file| normalized_relative_path(&file.relative_path)).collect::<Result<BTreeSet<_>, _>>()?;
        if expected != actual || actual.len() != previous_states.len() {
            return Err(CommandError::new("MANAGED_RESOURCE_INVENTORY_MISMATCH",
                format!("受管资源 {owner_id} 的已部署检查点库存与独立回读不一致"), false));
        }
        let mut removals = Vec::new();
        for file in previous_states {
            if current_files.contains(&normalized_relative_path(&file.relative_path)?) { continue; }
            let source = state.source_path.join(&file.relative_path);
            match fs::symlink_metadata(&source) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(CommandError::new("DEPLOYMENT_SOURCE_INVALID",
                    format!("无法检查撤销发布目标 {}：{error}", source.display()), true)),
                Ok(_) => {}
            }
            if !source_state_files_match(&state.source_path, std::slice::from_ref(&file))? {
                return Err(CommandError::new("DEPLOYMENT_SOURCE_CHANGED",
                    format!("资源 {} 在上次部署后已被外部修改，不能用撤销操作删除", file.relative_path), false));
            }
            removals.push(file.relative_path);
        }
        Ok(removals)
    }

    pub(super) fn verify_checkpoint_only_deployment(&self, ids: &[String]) -> Result<(), CommandError> {
        for id in ids {
            let resource = self.entries.get(id).ok_or_else(|| CommandError::internal("受管资源已失效"))?;
            resource.validate()?;
            resource.verify_staged(&resource.session_state().source_path)?;
        }
        Ok(())
    }

    pub(super) fn verify_staged_deployment(
        &self,
        resource_ids: &[String],
        root: &Path,
        target_scope: DeployTargetScope,
        applied_files: &[String],
        removed_files: &[String],
    ) -> Result<(), CommandError> {
        for resource_id in resource_ids {
            let resource = self.entries.get(resource_id).ok_or_else(|| {
                CommandError::internal(format!(
                    "部署暂存复检时受管资源 {resource_id} 的注册信息意外丢失"
                ))
            })?;
            let resource_root =
                deployment_resource_root(root, resource.target_scope(), target_scope)?;
            fs::create_dir_all(&resource_root).map_err(|error| CommandError::new(
                "DEPLOYMENT_VERIFICATION_FAILED", format!("无法准备资源回读目录：{error}"), false))?;
            if target_scope == DeployTargetScope::App {
                resource.verify_staged_file_batch(&resource_root, applied_files, removed_files)?;
            } else {
                resource.verify_staged(&resource_root)?;
            }
        }
        Ok(())
    }

    pub(super) fn export(
        &self,
        resource_id: &str,
        format: &str,
        target: &Path,
        transaction_root: &Path,
        operation_id: &str,
    ) -> Result<ManagedResourceExportReceipt, CommandError> {
        let resource = self.entries.get(resource_id).ok_or_else(|| {
            CommandError::new(
                "UNKNOWN_IMPORT",
                "项目级受管资源工作副本不存在或已失效",
                false,
            )
            .field("importId")
        })?;
        let descriptor = resource.descriptor();
        if descriptor.format != format {
            return Err(CommandError::new(
                "LOSSY_EXPORT_BLOCKED",
                format!(
                    "项目级受管资源 {} 只允许按 {} 聚合语义导出",
                    descriptor.resource_id, descriptor.format
                ),
                false,
            )
            .field("format"));
        }
        ensure_publishable(resource_id, &descriptor)?;
        resource.export(target, transaction_root, operation_id)
    }

    pub(super) fn prepare_image_preview_png(
        &self,
        resource_id: &str,
        selector: &Value,
    ) -> Result<PreparedManagedImagePreview, CommandError> {
        let resource = self.entries.get(resource_id).ok_or_else(|| {
            CommandError::new(
                "UNKNOWN_IMPORT",
                "项目级受管资源工作副本不存在或已失效",
                false,
            )
            .field("resourceId")
        })?;
        validate_preview_selector(selector, "图片")?;
        Ok(PreparedManagedImagePreview {
            resource_id: resource_id.to_owned(),
            resource: Arc::clone(resource),
            selector: selector.clone(),
        })
    }

    pub(super) fn prepare_audio_preview_mp3(
        &self,
        resource_id: &str,
        selector: &Value,
    ) -> Result<PreparedManagedAudioPreview, CommandError> {
        let resource = self.entries.get(resource_id).ok_or_else(|| {
            CommandError::new(
                "UNKNOWN_IMPORT",
                "项目级受管资源工作副本不存在或已失效",
                false,
            )
            .field("resourceId")
        })?;
        validate_preview_selector(selector, "音频")?;
        Ok(PreparedManagedAudioPreview {
            resource_id: resource_id.to_owned(),
            resource: resource.clone_box(),
            selector: selector.clone(),
        })
    }

    fn insert(
        &mut self,
        provider_id: &str,
        resource: Box<dyn ManagedProjectResource>,
    ) -> Result<(), CommandError> {
        let deployed_working_copy_path = resource.session_state().working_copy_path;
        self.insert_with_deployment_checkpoint(provider_id, resource, deployed_working_copy_path)
    }

    fn insert_with_deployment_checkpoint(
        &mut self,
        provider_id: &str,
        resource: Box<dyn ManagedProjectResource>,
        deployed_working_copy_path: PathBuf,
    ) -> Result<(), CommandError> {
        storage::validate_project_session_resource_id(provider_id)?;
        let descriptor = resource.descriptor();
        if descriptor.resource_id != provider_id || descriptor.import_id != provider_id {
            return Err(CommandError::internal(format!(
                "受管资源 provider {provider_id} 返回了越权身份 {}/{}",
                descriptor.resource_id, descriptor.import_id
            )));
        }
        if descriptor.kind.trim().is_empty() || descriptor.format.trim().is_empty() {
            return Err(CommandError::internal(format!(
                "受管资源 {provider_id} 的描述不完整"
            )));
        }
        let mut names = BTreeSet::new();
        for file_name in &descriptor.file_names {
            let normalized = normalized_relative_path(file_name)?;
            if !names.insert(normalized) {
                return Err(CommandError::internal(format!(
                    "受管资源 {provider_id} 的文件库存包含重复路径 {file_name}"
                )));
            }
        }
        if self.entries.contains_key(provider_id) {
            return Err(CommandError::internal(format!(
                "受管资源 provider {provider_id} 被重复注册"
            )));
        }
        if self.deployed_working_copy_paths.contains_key(provider_id) {
            return Err(CommandError::internal(format!(
                "受管资源 provider {provider_id} 的部署检查点被重复注册"
            )));
        }
        self.deployed_working_copy_paths
            .insert(provider_id.to_owned(), deployed_working_copy_path);
        self.entries.insert(provider_id.to_owned(), Arc::from(resource));
        if let Some(provider) = crate::managed_resource_providers().iter().find(|provider| provider.resource_id == provider_id) {
            self.restorers.insert(provider_id.to_owned(), provider.restore);
        }
        Ok(())
    }
}

fn validate_preview_selector(selector: &Value, kind: &str) -> Result<(), CommandError> {
    if !selector.is_object() {
        return Err(CommandError::new(
            "INVALID_MANAGED_RESOURCE_PREVIEW",
            format!("受管{kind}预览 selector 必须是对象"),
            false,
        )
        .field("selector"));
    }
    let selector_bytes = serde_json::to_vec(selector)
        .map_err(|error| CommandError::internal(format!("无法编码{kind}预览 selector：{error}")))?;
    if selector_bytes.len() > MAX_MANAGED_PREVIEW_SELECTOR_BYTES {
        return Err(CommandError::new(
            "INVALID_MANAGED_RESOURCE_PREVIEW",
            format!("受管{kind}预览 selector 超过 4 KiB 安全上限"),
            false,
        )
        .field("selector"));
    }
    Ok(())
}

pub(super) fn source_state_files_match(
    source_root: &Path,
    states: &[ManagedResourceStateFile],
) -> Result<bool, CommandError> {
    for state in states {
        let relative_path = normalized_relative_path(&state.relative_path)?;
        let source_path =
            source_root.join(relative_path.replace('/', std::path::MAIN_SEPARATOR_STR));
        let metadata = match fs::symlink_metadata(&source_path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => {
                return Err(CommandError::new(
                    "DEPLOYMENT_SOURCE_INVALID",
                    format!("无法复检 WC2 受管资源 {}：{error}", source_path.display()),
                    true,
                ));
            }
        };
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(CommandError::new(
                "DEPLOYMENT_SOURCE_INVALID",
                format!(
                    "WC2 受管资源必须是非符号链接普通文件：{}",
                    source_path.display()
                ),
                false,
            ));
        }
        let canonical_source = fs::canonicalize(&source_path).map_err(|error| {
            CommandError::new(
                "DEPLOYMENT_SOURCE_INVALID",
                format!("无法规范化 WC2 受管资源 {}：{error}", source_path.display()),
                true,
            )
        })?;
        if !canonical_source.starts_with(source_root) {
            return Err(CommandError::new(
                "DEPLOYMENT_SOURCE_INVALID",
                format!("WC2 受管资源解析到来源根之外：{}", source_path.display()),
                false,
            ));
        }
        let bytes = fs::read(&canonical_source).map_err(|error| {
            CommandError::new(
                "DEPLOYMENT_SOURCE_INVALID",
                format!("无法读取 WC2 受管资源 {}：{error}", source_path.display()),
                true,
            )
        })?;
        if bytes != state.bytes {
            return Ok(false);
        }
    }
    Ok(true)
}

fn ensure_publishable(
    resource_id: &str,
    descriptor: &ManagedProjectResourceDescriptor,
) -> Result<(), CommandError> {
    if descriptor.exportable {
        return Ok(());
    }
    Err(CommandError::new(
        "MANAGED_RESOURCE_PUBLISH_BLOCKED",
        descriptor
            .export_blocked_reason
            .clone()
            .unwrap_or_else(|| format!("受管资源 {resource_id} 当前状态不完整，不能导出或部署")),
        false,
    )
    .field("importId"))
}

pub(super) fn prepare_registered_resources_with_control(
    providers: &[ManagedResourceProviderRegistration],
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
    before_provider: &mut dyn FnMut(&str, usize, usize) -> Result<(), CommandError>,
) -> Result<PreparedManagedResourceRegistry, CommandError> {
    let mut provider_ids = BTreeSet::new();
    let mut registry = ManagedResourceRegistry::default();
    let mut capabilities = Vec::new();
    let mut warnings = Vec::new();
    for provider in providers {
        if !provider_ids.insert(provider.resource_id) {
            return Err(CommandError::internal(format!(
                "受管资源 provider {} 被重复装配",
                provider.resource_id
            )));
        }
    }
    
    
    let concurrency = std::thread::available_parallelism().map_or(1, |count| count.get().min(2));
    for (batch_index, batch) in providers.chunks(concurrency).enumerate() {
        for (offset, provider) in batch.iter().enumerate() {
            before_provider(provider.resource_id, batch_index * concurrency + offset, providers.len())?;
        }
        let results = std::thread::scope(|scope| {
            let workers = batch.iter().map(|provider| {
                std::thread::Builder::new().name(format!("prepare-{}", provider.resource_id))
                    .spawn_scoped(scope, move || (provider.prepare)(working_copy_root, assets_root, operation_id))
            }).collect::<Vec<_>>();
            workers.into_iter().map(|worker| match worker {
                Ok(worker) => worker.join().unwrap_or_else(|_| Err(CommandError::internal("资源准备线程意外终止"))),
                Err(error) => Err(CommandError::internal(format!("无法启动资源准备线程：{error}"))),
            }).collect::<Vec<_>>()
        });
        for (provider, result) in batch.iter().zip(results) {
            let prepared = match result {
                Ok(prepared) => prepared,
                Err(error) if is_managed_resource_source_compatibility_error(&error) => {
                    warnings.push(ValidationIssue::warning(
                        "MANAGED_RESOURCE_PROVIDER_UNAVAILABLE",
                        format!(
                            "受管资源 {} 因来源格式不兼容而保持不可用：{}",
                            provider.resource_id, error.message
                        ),
                    ));
                    continue;
                }
                Err(error) => return Err(error),
            };
            capabilities.extend(prepared.capabilities);
            warnings.extend(prepared.warnings);
            if let Some(resource) = prepared.resource {
                registry.insert(provider.resource_id, resource)?;
                registry.restorers.insert(provider.resource_id.to_owned(), provider.restore);
            }
        }
    }
    Ok(PreparedManagedResourceRegistry {
        registry,
        capabilities,
        warnings,
    })
}

fn is_managed_resource_source_compatibility_error(error: &CommandError) -> bool {
    !error.retryable
        && (error.code.starts_with("INVALID_") || error.code.starts_with("INCOMPLETE_"))
}

pub(super) fn restore_registered_resource(
    providers: &[ManagedResourceProviderRegistration],
    resource_id: &str,
    request: ManagedResourceRestoreRequest,
) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    let provider = registered_provider(providers, resource_id)?;
    let resource = (provider.restore)(request)?;
    let descriptor = resource.descriptor();
    if descriptor.resource_id != resource_id || descriptor.import_id != resource_id {
        return Err(CommandError::internal(format!(
            "受管资源 restore provider {resource_id} 返回了越权身份 {}/{}",
            descriptor.resource_id, descriptor.import_id
        )));
    }
    Ok(resource)
}

pub(super) fn registered_resource_source_path(
    providers: &[ManagedResourceProviderRegistration],
    resource_id: &str,
    project_root: &Path,
) -> Result<PathBuf, CommandError> {
    let provider = registered_provider(providers, resource_id)?;
    Ok(project_root.join(provider.source_root.relative_path()))
}

fn registered_provider<'a>(
    providers: &'a [ManagedResourceProviderRegistration],
    resource_id: &str,
) -> Result<&'a ManagedResourceProviderRegistration, CommandError> {
    providers
        .iter()
        .find(|provider| provider.resource_id == resource_id)
        .ok_or_else(|| {
            CommandError::new(
                "UNSUPPORTED_SESSION_RESOURCE",
                format!("受管资源 {resource_id} 没有编译期 restore provider"),
                false,
            )
        })
}

pub(super) fn export_managed_directory(
    request: ManagedDirectoryExportRequest<'_>,
    verify_staged: impl FnOnce(&Path) -> Result<(), CommandError>,
) -> Result<ManagedResourceExportReceipt, CommandError> {
    let target = fs::canonicalize(request.target).map_err(|error| {
        CommandError::new(
            "INVALID_EXPORT_TARGET",
            format!(
                "{}导出目标必须是已存在的空目录：{error}",
                request.resource_label
            ),
            false,
        )
        .field("targetPath")
    })?;
    if !target.is_dir() {
        return Err(CommandError::new(
            "INVALID_EXPORT_TARGET",
            format!("{}导出目标必须是已存在的空目录", request.resource_label),
            false,
        )
        .field("targetPath"));
    }
    for protected_root in request.protected_roots {
        let protected_root = fs::canonicalize(protected_root).map_err(|error| {
            CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                format!("无法规范化{}受保护目录：{error}", request.resource_label),
                false,
            )
        })?;
        if target.starts_with(&protected_root) || protected_root.starts_with(&target) {
            return Err(CommandError::new(
                "UNSAFE_PATH",
                format!(
                    "{}导出目标不能位于受控工作副本或 WC2 资产目录内；写入 WC2 必须使用部署流程",
                    request.resource_label
                ),
                false,
            )
            .field("targetPath"));
        }
    }
    if directory_has_entries(&target, request.resource_label)? {
        return Err(CommandError::new(
            "EXPORT_TARGET_NOT_EMPTY",
            format!(
                "{}必须作为完整聚合导出，请选择空目录",
                request.resource_label
            ),
            false,
        )
        .field("targetPath"));
    }

    let exchange =
        prepare_directory_exchange(&target, request.transaction_root, request.operation_id)?;
    if directory_has_entries(exchange.staging_root(), request.resource_label)? {
        return Err(CommandError::new(
            "EXPORT_TARGET_NOT_EMPTY",
            format!(
                "{}导出目录在事务准备期间发生变化，请重新选择空目录",
                request.resource_label
            ),
            true,
        )
        .field("targetPath"));
    }
    let entry_count = request.state_files.len() as u64;
    let mut total_bytes = 0u64;
    for state in request.state_files {
        total_bytes = total_bytes
            .checked_add(state.bytes.len() as u64)
            .ok_or_else(|| CommandError::internal("受管资源导出字节数溢出"))?;
        exchange.stage_file(Path::new(&state.relative_path), &state.bytes)?;
    }
    verify_staged(exchange.staging_root())?;
    let result = exchange.commit()?;
    Ok(ManagedResourceExportReceipt {
        artifact_path: target,
        entry_count,
        total_bytes,
        warnings: vec![ValidationIssue::info(
            request.backup_issue_code,
            format!(
                "{}已导出，原空目录备份保留于 {}",
                request.resource_label,
                result.backup_path.display()
            ),
        )],
    })
}

fn directory_has_entries(path: &Path, resource_label: &str) -> Result<bool, CommandError> {
    fs::read_dir(path)
        .map_err(|error| {
            CommandError::new(
                "INVALID_EXPORT_TARGET",
                format!("无法读取{resource_label}导出目录：{error}"),
                false,
            )
            .field("targetPath")
        })?
        .next()
        .transpose()
        .map(|entry| entry.is_some())
        .map_err(|error| {
            CommandError::new(
                "INVALID_EXPORT_TARGET",
                format!("无法检查{resource_label}导出目录：{error}"),
                false,
            )
            .field("targetPath")
        })
}

pub(super) fn deployment_relative_path(
    resource_scope: DeployTargetScope,
    target_scope: DeployTargetScope,
    value: &str,
) -> Result<String, CommandError> {
    let relative_path = canonical_relative_path(value)?;
    match (resource_scope, target_scope) {
        (DeployTargetScope::Assets, DeployTargetScope::Assets)
        | (DeployTargetScope::Main, DeployTargetScope::Main)
        | (DeployTargetScope::App, DeployTargetScope::App) => Ok(relative_path),
        (DeployTargetScope::Assets, DeployTargetScope::Main) => {
            Ok(format!("assets/{relative_path}"))
        }
        (DeployTargetScope::Assets, DeployTargetScope::App) => {
            Ok(format!("src/main/assets/{relative_path}"))
        }
        (DeployTargetScope::Main, DeployTargetScope::App) => {
            Ok(format!("src/main/{relative_path}"))
        }
        (DeployTargetScope::Main, DeployTargetScope::Assets)
        | (DeployTargetScope::App, DeployTargetScope::Assets)
        | (DeployTargetScope::App, DeployTargetScope::Main) => Err(CommandError::new(
            "DEPLOYMENT_SCOPE_MISMATCH",
            "受管资源不能写入比自身更窄的目录交换事务",
            true,
        )),
    }
}

fn deployment_resource_root(
    staging_root: &Path,
    resource_scope: DeployTargetScope,
    target_scope: DeployTargetScope,
) -> Result<PathBuf, CommandError> {
    match (resource_scope, target_scope) {
        (DeployTargetScope::Assets, DeployTargetScope::Assets)
        | (DeployTargetScope::Main, DeployTargetScope::Main)
        | (DeployTargetScope::App, DeployTargetScope::App) => Ok(staging_root.to_path_buf()),
        (DeployTargetScope::Assets, DeployTargetScope::Main) => Ok(staging_root.join("assets")),
        (DeployTargetScope::Assets, DeployTargetScope::App) => {
            Ok(staging_root.join("src/main/assets"))
        }
        (DeployTargetScope::Main, DeployTargetScope::App) => Ok(staging_root.join("src/main")),
        (DeployTargetScope::Main, DeployTargetScope::Assets)
        | (DeployTargetScope::App, DeployTargetScope::Assets)
        | (DeployTargetScope::App, DeployTargetScope::Main) => Err(CommandError::new(
            "DEPLOYMENT_SCOPE_MISMATCH",
            "受管资源不能在比自身更窄的目录中复检",
            true,
        )),
    }
}

fn register_owned_path(
    owners: &mut BTreeMap<String, (String, String)>,
    owner_id: &str,
    relative_path: &str,
) -> Result<(), CommandError> {
    let normalized = normalized_relative_path(relative_path)?;
    if let Some((existing_owner, existing_path)) = owners.get(&normalized) {
        return Err(CommandError::new(
            "MANAGED_RESOURCE_PATH_CONFLICT",
            format!(
                "受管资源 {existing_owner} 的 {existing_path} 与 {owner_id} 的 {relative_path} 写入同一路径"
            ),
            false,
        ));
    }
    owners.insert(normalized, (owner_id.to_owned(), relative_path.to_owned()));
    Ok(())
}

fn normalized_relative_path(value: &str) -> Result<String, CommandError> {
    canonical_relative_path(value).map(|path| path.to_lowercase())
}

fn canonical_relative_path(value: &str) -> Result<String, CommandError> {
    let trimmed = value.trim();
    let path = Path::new(trimmed);
    if trimmed.is_empty() || path.is_absolute() {
        return Err(invalid_managed_path(value));
    }
    let mut components = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(value) => {
                let value = value
                    .to_str()
                    .ok_or_else(|| invalid_managed_path(trimmed))?;
                if value.is_empty() {
                    return Err(invalid_managed_path(trimmed));
                }
                components.push(value);
            }
            Component::CurDir
            | Component::ParentDir
            | Component::RootDir
            | Component::Prefix(_) => return Err(invalid_managed_path(trimmed)),
        }
    }
    if components.is_empty() {
        return Err(invalid_managed_path(trimmed));
    }
    Ok(components.join("/"))
}

fn normalized_sort_key(value: &str) -> String {
    value.replace('\\', "/").to_lowercase()
}

fn invalid_managed_path(value: &str) -> CommandError {
    CommandError::new(
        "UNSAFE_PATH",
        format!("受管资源路径不是安全相对路径：{value}"),
        false,
    )
}
