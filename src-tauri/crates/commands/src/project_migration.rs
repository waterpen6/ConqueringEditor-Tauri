use super::*;
use serde::{Deserialize, Serialize};

mod runtime_upgrade;
pub use runtime_upgrade::initialize_runtime_template_baseline;
pub(super) use runtime_upgrade::settle_runtime_upgrade_recovery;

#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ProjectMigrationMode {
    #[default]
    Migrate,
    Upgrade,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MigrateProjectDataRequest {
    pub target_root: String,
    #[serde(default)]
    pub mode: ProjectMigrationMode,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDataMigrationResult {
    pub target_root: String,
    pub backup_path: String,
    pub file_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runtime_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resume_session_id: Option<String>,
}

impl WorkspaceService {
    pub fn migrate_project_data(
        &mut self,
        request: CommandEnvelope<MigrateProjectDataRequest>,
    ) -> Result<CommandResult<ProjectDataMigrationResult>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let current = self.project_summary()?;
        if current.dirty || (request.payload.mode == ProjectMigrationMode::Migrate
            && !current.pending_deployment_import_ids.is_empty()) {
            return Err(migration_error("请先保存并同步全部编辑资源，再迁移游戏工程。"));
        }
        let source = canonical_directory(&current.root_path)?;
        let target = canonical_directory(&inspect_project_root(&request.payload.target_root)?)?;
        if source.starts_with(&target) || target.starts_with(&source) {
            return Err(migration_error("原工程与新工程必须是不同且互不包含的目录。"));
        }
        if request.payload.mode == ProjectMigrationMode::Upgrade {
            let mut value = runtime_upgrade::upgrade_runtime(&source, &target, &request.operation_id)?;
            value.resume_session_id = self.session_id.clone();
            return Ok(CommandResult {
                operation_id: request.operation_id,
                revision: current.revision,
                value,
                warnings: Vec::new(),
            });
        }
        let transaction_parent = target.parent().ok_or_else(|| migration_error("新工程缺少父目录。"))?
            .join(".conquering-editor-project-migrations");
        if transaction_parent.try_exists().map_err(migration_io)?
            && source_entry_is_link_like(&fs::symlink_metadata(&transaction_parent).map_err(migration_io)?) {
            return Err(migration_error("迁移备份目录不能是链接。"));
        }
        let transaction_root = transaction_parent
            .join(format!("{:x}", Sha256::digest(native_path_string(&target).as_bytes())));
        let recovery = storage::scan_file_batch_recovery(&target, &transaction_root)?;
        if recovery.requires_attention() {
            return Err(migration_error(format!("新工程存在未完成的迁移事务，请先恢复备份：{}", native_path_string(&transaction_root))));
        }
        let mut files = Vec::new();
        let assets = source.join("app/src/main/assets");
        let mut roots = vec![assets.clone(), source.join("app/src/main/res")];
        let identity = source.join(".conquering-mod");
        if identity.try_exists().map_err(migration_io)? {
            roots.push(identity.clone());
        }
        let baselines = roots.iter().map(|path| {
            directory_tree_sha256(path, "迁移来源", "PROJECT_MIGRATION_FAILED")
        }).collect::<Result<Vec<_>, _>>()?;
        collect_migration_files(&source, &assets, &mut files)?;
        if roots.contains(&identity) { collect_migration_files(&source, &identity, &mut files)?; }
        for icon in adapters::APP_ICON_FILES {
            let path = source.join("app/src/main").join(icon);
            if path.try_exists().map_err(migration_io)? {
                collect_migration_files(&source, &path, &mut files)?;
            }
        }
        let mut exchange = storage::prepare_file_batch_exchange(&target, &transaction_root, &request.operation_id)?;
        let names = adapters::generate_app_name_migration(
            &source.join("app/src/main"), &target.join("app/src/main")
        )?;
        let file_count = files.len() + names.len();
        for path in &files {
            let relative = path.strip_prefix(&source).map_err(|_| migration_error("资源路径越过原工程。"))?;
            let bytes = read_migration_file(&source, path)?;
            exchange.stage_file(relative, &bytes)?;
            
            if read_migration_file(&source, path)? != bytes {
                return Err(migration_error("迁移期间原资源发生变化，请重试。"));
            }
        }
        for file in names {
            exchange.stage_file(&Path::new("app/src/main").join(file.relative_path), &file.bytes)?;
        }
        for (path, before) in roots.iter().zip(baselines) {
            if directory_tree_sha256(path, "迁移来源", "PROJECT_MIGRATION_FAILED")? != before {
                return Err(migration_error("迁移期间原资源目录发生变化，请重试。"));
            }
        }
        let result = exchange.commit()?;
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: current.revision,
            value: ProjectDataMigrationResult {
                target_root: native_path_string(&target),
                backup_path: native_path_string(&result.backup_path),
                file_count,
                runtime_version: None,
                resume_session_id: None,
            },
            warnings: Vec::new(),
        })
    }
}

fn collect_migration_files(root: &Path, path: &Path, files: &mut Vec<PathBuf>) -> Result<(), CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(migration_io)?;
    if source_entry_is_link_like(&metadata) {
        return Err(migration_error(format!("迁移资源不能包含链接：{}", native_path_string(path))));
    }
    let canonical = fs::canonicalize(path).map_err(migration_io)?;
    if !canonical.starts_with(root) {
        return Err(migration_error("迁移资源越过原工程目录。"));
    }
    if metadata.is_dir() {
        for entry in fs::read_dir(path).map_err(migration_io)? {
            collect_migration_files(root, &entry.map_err(migration_io)?.path(), files)?;
        }
    } else if metadata.is_file() {
        files.push(path.to_path_buf());
    } else {
        return Err(migration_error("迁移资源必须是普通文件或目录。"));
    }
    Ok(())
}

fn migration_error(message: impl Into<String>) -> CommandError {
    CommandError::new("PROJECT_MIGRATION_FAILED", message, true)
}

fn read_migration_file(root: &Path, path: &Path) -> Result<Vec<u8>, CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(migration_io)?;
    if source_entry_is_link_like(&metadata) || !metadata.is_file()
        || !fs::canonicalize(path).map_err(migration_io)?.starts_with(root) {
        return Err(migration_error("迁移来源文件越界或已经被替换为链接。"));
    }
    fs::read(path).map_err(migration_io)
}

fn migration_io(error: std::io::Error) -> CommandError {
    migration_error(format!("迁移文件读写失败：{error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, path: &str, bytes: &[u8]) {
        let target = root.join(path);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(target, bytes).unwrap();
    }

    fn project(root: &Path, name: &str) {
        for path in ["gradlew.bat", "settings.gradle", "app/build.gradle"] {
            write(root, path, b"new runtime build logic");
        }
        write(root, "app/src/main/assets/map.ini", b"new map");
        write(root, "app/src/main/res/values/strings.xml",
            format!("<resources><string name=\"app_name\">{name}</string><string name=\"runtime\">new</string></resources>").as_bytes());
    }

    fn fixture() -> (tempfile::TempDir, WorkspaceService, PathBuf, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let target = temp.path().join("target");
        project(&source, "My mod");
        project(&target, "New runtime");
        let mut service = WorkspaceService::new(temp.path().join("working"));
        service.root = Some(source.clone());
        service.summary = Some(ProjectSummary {
            revision: 1, name: "My mod".into(), root_path: native_path_string(&source),
            game_project_version: None,
            mode: domain::ProjectMode::Conquest, active_scenario: String::new(), active_map_id: 1,
            map_count: 1, area_count: 1, country_count: 0, army_count: 0,
            dirty: false, dirty_import_ids: vec![], pending_deployment_import_ids: vec![],
            can_undo: false, can_redo: false,
        });
        (temp, service, source, target)
    }

    fn request(target: &Path) -> CommandEnvelope<MigrateProjectDataRequest> {
        CommandEnvelope { api_version: domain::API_VERSION, operation_id: "test-migrate".into(),
            expected_revision: Some(1), payload: MigrateProjectDataRequest { target_root: native_path_string(target), mode: ProjectMigrationMode::Migrate } }
    }

    #[test]
    fn migration_preserves_resources_identity_new_logic_and_backup() {
        let (_temp, mut service, source, target) = fixture();
        for (path, bytes) in [
            ("app/src/main/assets/map.ini", "old map"),
            ("app/src/main/assets/battle_test.xml", "edited scenario"),
            ("app/src/main/assets/custom/image.png", "custom image"),
            ("app/src/main/assets/army.xml", "country armies"),
            (".conquering-mod/identity.json", "original installation identity"),
            ("app/src/main/res/mipmap-mdpi/icon.png", "custom icon"),
            ("app/build.gradle", "old runtime logic"),
        ] { write(&source, path, bytes.as_bytes()); }
        write(&target, "app/src/main/assets/ce_closed_land_material.webp", b"new runtime material");
        let result = service.migrate_project_data(request(&target)).unwrap().value;
        assert_eq!(fs::read(target.join("app/build.gradle")).unwrap(), b"new runtime build logic");
        assert_eq!(fs::read(target.join("app/src/main/assets/map.ini")).unwrap(), b"old map");
        assert_eq!(fs::read(source.join("app/src/main/assets/map.ini")).unwrap(), b"old map");
        assert_eq!(fs::read(target.join("app/src/main/assets/custom/image.png")).unwrap(), b"custom image");
        assert_eq!(fs::read(target.join("app/src/main/assets/ce_closed_land_material.webp")).unwrap(), b"new runtime material");
        assert_eq!(fs::read(target.join(".conquering-mod/identity.json")).unwrap(), b"original installation identity");
        assert_eq!(fs::read(Path::new(&result.backup_path).join("app/src/main/assets/map.ini")).unwrap(), b"new map");
        let names = fs::read_to_string(target.join("app/src/main/res/values/strings.xml")).unwrap();
        assert!(names.contains(">My mod</string>"));
        assert!(names.contains("name=\"runtime\">new</string>"));
        assert!(result.file_count >= 7);
        assert_eq!(service.project_summary().unwrap().root_path, native_path_string(&source));
    }

    #[test]
    fn migration_rejects_unsaved_or_undeployed_changes_before_writing() {
        let (_temp, mut service, _source, target) = fixture();
        service.summary.as_mut().unwrap().dirty = true;
        assert!(service.migrate_project_data(request(&target)).is_err());
        service.summary.as_mut().unwrap().dirty = false;
        service.summary.as_mut().unwrap().pending_deployment_import_ids.push("draft".into());
        assert!(service.migrate_project_data(request(&target)).is_err());
        assert_eq!(fs::read(target.join("app/src/main/assets/map.ini")).unwrap(), b"new map");
    }

    #[test]
    fn migration_rejects_same_and_nested_projects() {
        let (_temp, mut service, source, _target) = fixture();
        assert!(service.migrate_project_data(request(&source)).is_err());
        let nested = source.join("nested");
        project(&nested, "Nested");
        assert!(service.migrate_project_data(request(&nested)).is_err());
    }
}
