use std::{collections::BTreeMap, fs, io::Read, path::{Path, PathBuf}};

use adapters::{inspect_preview_audio, MAX_BATTLE_MUSIC_BYTES};
use domain::{CapabilityEntry, CapabilityStatus, ChangeSet, CommandError, CommandResult,
    ManagedProjectResourceDescriptor, ProjectSummary, ValidationIssue};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use storage::{prepare_derived_working_copy, prepare_working_copy, write_atomic};

use crate::managed_resources::{export_managed_directory, ManagedDirectoryExportRequest,
    ManagedProjectResource, ManagedResourceExportReceipt, ManagedResourcePreparation,
    ManagedResourceProviderRegistration, ManagedResourceRestoreRequest, ManagedResourceSessionState,
    ManagedResourceSourceRoot, ManagedResourceStateFile};
use crate::{change_set_with_updates, increment_revision, ChangeSetUpdates, EditDirection,
    SemanticEdit, SemanticEditTarget, WorkspaceService};

mod transcode;

pub(super) const IMPORT_ID: &str = "project-sound-effects";
pub(super) const EXTRA_IMPORT_ID: &str = "project-extra-sound-effects";
pub(super) type SoundEffectInventory = BTreeMap<String, String>;

#[derive(Debug, Clone)]
pub(super) struct ImportedSoundEffects {
    import_id: &'static str,
    source_path: PathBuf,
    pub(super) working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
    pub(super) files: SoundEffectInventory,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PreviewSelector { file_name: String }

fn error(message: impl Into<String>) -> CommandError {
    CommandError::new("SOUND_EFFECT_RESOURCE_INVALID", message, false)
}

fn file_metadata(path: &Path) -> Result<fs::Metadata, CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(|cause| error(format!("无法读取音效 {}：{cause}", path.display())))?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(error("音效必须是普通文件，不能是符号链接"));
    }
    Ok(metadata)
}

fn read_file(path: &Path) -> Result<Vec<u8>, CommandError> {
    file_metadata(path)?;
    fs::read(path).map_err(|cause| error(format!("无法读取音效 {}：{cause}", path.display())))
}

fn file_hash(path: &Path) -> Result<String, CommandError> {
    file_metadata(path)?;
    let mut file = fs::File::open(path).map_err(|cause| error(cause.to_string()))?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer).map_err(|cause| error(cause.to_string()))?;
        if count == 0 { break; }
        hash.update(&buffer[..count]);
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn require_preview_size(path: &Path) -> Result<(), CommandError> {
    if file_metadata(path)?.len() > MAX_BATTLE_MUSIC_BYTES {
        return Err(error("该音效超过 40 MiB 试听与导入上限；原文件已保留"));
    }
    Ok(())
}



pub(super) fn inspect(root: &Path) -> Result<SoundEffectInventory, CommandError> {
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(root).map_err(|cause| error(format!("无法检索音效目录：{cause}")))? {
        let entry = entry.map_err(|cause| error(format!("无法检索音效：{cause}")))?;
        if !entry.path().extension().is_some_and(|extension| extension.eq_ignore_ascii_case("wav")) { continue; }
        let name = entry.file_name().into_string().map_err(|_| error("音效文件名不是有效 Unicode"))?;
        files.insert(name, file_hash(&entry.path())?);
    }
    Ok(files)
}

pub(super) fn inspect_extra(root: &Path) -> Result<SoundEffectInventory, CommandError> {
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(root).map_err(|cause| error(cause.to_string()))? {
        let entry = entry.map_err(|cause| error(cause.to_string()))?;
        let path = entry.path();
        let extension = path.extension().and_then(|value| value.to_str()).unwrap_or("");
        if !extension.eq_ignore_ascii_case("mp3") && !extension.eq_ignore_ascii_case("flac") { continue; }
        let name = entry.file_name().into_string().map_err(|_| error("音频文件名不是有效 Unicode"))?;
        
        if ["battle1.mp3", "battle2.mp3", "battle3.mp3", "battle4.mp3"].iter()
            .any(|reserved| name.eq_ignore_ascii_case(reserved)) { continue; }
        files.insert(name, file_hash(&path)?);
    }
    Ok(files)
}

fn inspect_for(root: &Path, import_id: &str) -> Result<SoundEffectInventory, CommandError> {
    match import_id {
        IMPORT_ID => inspect(root),
        EXTRA_IMPORT_ID => inspect_extra(root),
        _ => Err(error("未知的游戏音效资源")),
    }
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: IMPORT_ID, source_root: ManagedResourceSourceRoot::Assets,
        prepare, restore,
    }
}

pub(super) fn extra_provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: EXTRA_IMPORT_ID, source_root: ManagedResourceSourceRoot::Assets,
        prepare: |root, assets, operation| prepare_for(root, assets, operation, EXTRA_IMPORT_ID),
        restore: |request| restore_for(request, EXTRA_IMPORT_ID),
    }
}

fn prepare(root: &Path, assets: &Path, operation: &str) -> Result<ManagedResourcePreparation, CommandError> {
    prepare_for(root, assets, operation, IMPORT_ID)
}

fn prepare_for(root: &Path, assets: &Path, operation: &str, import_id: &'static str) -> Result<ManagedResourcePreparation, CommandError> {
    let source_path = fs::canonicalize(assets).map_err(|cause| error(cause.to_string()))?;
    let files = inspect_for(&source_path, import_id)?;
    let transaction = prepare_working_copy(&root.join("project-resources").join(import_id), operation)?;
    for (name, hash) in &files {
        let target = transaction.staging_root().join(name);
        file_metadata(&source_path.join(name))?;
        fs::copy(source_path.join(name), &target).map_err(|cause| error(cause.to_string()))?;
        if file_hash(&target)? != *hash { return Err(error("音效来源在复制期间发生变化")); }
    }
    if inspect_for(transaction.staging_root(), import_id)? != files { return Err(error("音效工作副本独立回读不一致")); }
    let working_copy_path = transaction.commit()?;
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(ImportedSoundEffects {
            import_id,
            source_path, saved_working_copy_path: working_copy_path.clone(), working_copy_path, files,
        })),
        capabilities: vec![CapabilityEntry { capability: "sound-effects-v1".into(), status: CapabilityStatus::Supported,
            message: "支持检索、试听和自动转换游戏声音格式，保留原始文件与撤销历史".into() }],
        warnings: Vec::new(),
    })
}

fn restore(request: ManagedResourceRestoreRequest) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    restore_for(request, IMPORT_ID)
}

fn restore_for(request: ManagedResourceRestoreRequest, import_id: &'static str) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    let files = inspect_for(&request.working_copy_path, import_id)?;
    if request.saved_working_copy_path != request.working_copy_path { inspect_for(&request.saved_working_copy_path, import_id)?; }
    Ok(Box::new(ImportedSoundEffects { import_id, source_path: request.source_path,
        working_copy_path: request.working_copy_path, saved_working_copy_path: request.saved_working_copy_path, files }))
}

impl ImportedSoundEffects {
    fn verify(&self) -> Result<(), CommandError> {
        if inspect_for(&self.working_copy_path, self.import_id)? != self.files { return Err(error("音效工作副本与已接纳的文件身份不一致")); }
        Ok(())
    }

    fn read(&self, name: &str) -> Result<Vec<u8>, CommandError> {
        let expected = self.files.get(name).ok_or_else(|| error("音效不在当前工程库存中"))?;
        let bytes = read_file(&self.working_copy_path.join(name))?;
        if format!("{:x}", Sha256::digest(&bytes)) != *expected { return Err(error("音效文件内容已发生变化")); }
        Ok(bytes)
    }
}

impl ManagedProjectResource for ImportedSoundEffects {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        ManagedProjectResourceDescriptor { resource_id: self.import_id.into(), import_id: self.import_id.into(),
            kind: "sound-effects".into(), format: "sound-effects-v1".into(),
            file_names: self.files.keys().cloned().collect(), exportable: true,
            export_blocked_reason: None, export_blocked_reason_key: None }
    }
    fn session_state(&self) -> ManagedResourceSessionState {
        ManagedResourceSessionState { descriptor: self.descriptor(), source_path: self.source_path.clone(),
            working_copy_path: self.working_copy_path.clone(), saved_working_copy_path: self.saved_working_copy_path.clone() }
    }
    fn is_dirty(&self) -> bool { self.working_copy_path != self.saved_working_copy_path }
    fn checkpoint(&mut self) { self.saved_working_copy_path = self.working_copy_path.clone(); }
    fn validate(&self) -> Result<ValidationIssue, CommandError> {
        self.verify()?;
        Ok(ValidationIssue::info("SOUND_EFFECTS_VALID", "游戏音效文件库存与内容身份已独立复检"))
    }
    fn audio_preview_mp3(&self, selector: &serde_json::Value) -> Result<Vec<u8>, CommandError> {
        let selector: PreviewSelector = serde_json::from_value(selector.clone()).map_err(|cause| error(cause.to_string()))?;
        if !self.files.contains_key(&selector.file_name) { return Err(error("音效不在当前工程库存中")); }
        require_preview_size(&self.working_copy_path.join(&selector.file_name))?;
        let bytes = self.read(&selector.file_name)?;
        inspect_preview_audio(&bytes, &selector.file_name)?;
        Ok(bytes)
    }
    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        self.files.keys().map(|name| Ok(ManagedResourceStateFile { relative_path: name.clone(), bytes: self.read(name)? })).collect()
    }
    fn verify_staged(&self, root: &Path) -> Result<(), CommandError> {
        
        
        for (name, expected) in &self.files {
            if file_hash(&root.join(name))? != *expected {
                return Err(error(format!("音效 {name} 部署回读不一致")));
            }
        }
        Ok(())
    }
    fn export(&self, target: &Path, transaction_root: &Path, operation_id: &str) -> Result<ManagedResourceExportReceipt, CommandError> {
        export_managed_directory(ManagedDirectoryExportRequest { resource_label: "游戏音效",
            backup_issue_code: "SOUND_EFFECTS_EXPORT_BACKUP_RETAINED", target, transaction_root, operation_id,
            protected_roots: &[&self.source_path, &self.working_copy_path], state_files: self.state_files()? },
            |root| self.verify_staged(root))
    }
    fn as_any(&self) -> &dyn std::any::Any { self }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
}

impl WorkspaceService {
    pub(super) fn put_sound_effect(&mut self, operation_id: String, current: ProjectSummary,
        import_id: String, file_name: String, source_path: PathBuf) -> Result<CommandResult<ChangeSet>, CommandError> {
        if import_id != IMPORT_ID && import_id != EXTRA_IMPORT_ID { return Err(error("音效修改目标不是项目音效资源")); }
        let imported = self.managed_resources.get_typed::<ImportedSoundEffects>(&import_id)
            .ok_or_else(|| error("工程音效工作副本不存在"))?;
        imported.verify()?;
        if !imported.files.contains_key(&file_name) { return Err(error("只能替换当前工程已有的音效")); }
        require_preview_size(&source_path)?;
        let source = read_file(&source_path)?;
        let bytes = transcode::prepare(&source, &file_name)?;
        let hash = format!("{:x}", Sha256::digest(&bytes));
        if imported.files.get(&file_name) == Some(&hash) {
            return Ok(CommandResult { operation_id, revision: current.revision,
                value: change_set_with_updates(&current, Vec::new(), Vec::new(), ChangeSetUpdates::default()), warnings: Vec::new() });
        }
        let root = self.working_copy_root.as_ref().ok_or_else(|| error("工作副本根目录未配置"))?;
        let transaction = prepare_derived_working_copy(&imported.working_copy_path,
            &root.join("versions").join(&import_id), &operation_id)?;
        write_atomic(&transaction.staging_root().join(&file_name), &bytes)?;
        let mut expected = imported.files.clone();
        expected.insert(file_name, hash);
        let after = inspect_for(transaction.staging_root(), &import_id)?;
        if after != expected { return Err(error("音效替换独立回读与预期不一致")); }
        let next_revision = increment_revision(current.revision)?;
        let next_path = transaction.commit()?;
        let edit = SemanticEdit { edit_id: operation_id.clone(), import_id: import_id.clone(),
            before_working_copy_path: imported.working_copy_path.clone(), after_working_copy_path: next_path.clone(),
            target: SemanticEditTarget::SoundEffects { before: imported.files.clone(), after: after.clone() } };
        let imported = self.managed_resources.get_typed_mut::<ImportedSoundEffects>(&import_id)
            .ok_or_else(|| error("音效提交时工作副本丢失"))?;
        imported.working_copy_path = next_path;
        imported.files = after;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult { operation_id, revision: next.revision,
            value: change_set_with_updates(&next, edit.affected_entities(), Vec::new(), ChangeSetUpdates::default()),
            warnings: Vec::new() })
    }

    pub(super) fn restore_sound_effect_edit(&mut self, edit: &SemanticEdit, direction: EditDirection,
        before: &SoundEffectInventory, after: &SoundEffectInventory) -> Result<(), CommandError> {
        let (current_path, current, target_path, target) = match direction {
            EditDirection::Undo => (&edit.after_working_copy_path, after, &edit.before_working_copy_path, before),
            EditDirection::Redo => (&edit.before_working_copy_path, before, &edit.after_working_copy_path, after),
        };
        let imported = self.managed_resources.get_typed::<ImportedSoundEffects>(&edit.import_id).ok_or_else(|| error("音效历史资源已失效"))?;
        imported.verify()?;
        if &imported.working_copy_path != current_path || &imported.files != current || &inspect_for(target_path, &edit.import_id)? != target {
            return Err(error("音效历史与当前文件身份不一致"));
        }
        let imported = self.managed_resources.get_typed_mut::<ImportedSoundEffects>(&edit.import_id).ok_or_else(|| error("音效历史资源已失效"))?;
        imported.working_copy_path = target_path.clone();
        imported.files = target.clone();
        Ok(())
    }
}
