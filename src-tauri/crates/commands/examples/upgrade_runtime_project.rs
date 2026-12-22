

use commands::ProjectDataMigrationResult;
use domain::CommandError;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{collections::{BTreeMap, BTreeSet}, fs, path::{Path, PathBuf}};

#[path = "../src/project_migration/runtime_upgrade.rs"]
mod runtime_upgrade;

fn canonical_directory(value: &str) -> Result<PathBuf, CommandError> {
    let path = fs::canonicalize(value).map_err(migration_io)?;
    if !path.is_dir() { return Err(migration_error("工程路径不是目录")); }
    Ok(path)
}

fn native_path_string(path: &Path) -> String {
    let serialized = path.to_string_lossy().into_owned();
    let folded = serialized.to_ascii_uppercase();
    if folded.starts_with(r"\\?\UNC\") { return format!(r"\\{}", &serialized[8..]); }
    if let Some(stripped) = serialized.strip_prefix(r"\\?\") { return stripped.to_owned(); }
    if folded.starts_with("//?/UNC/") { return format!("//{}", &serialized[8..]); }
    if let Some(stripped) = serialized.strip_prefix("//?/") { return stripped.to_owned(); }
    serialized
}

fn source_entry_is_link_like(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() { return true; }
    #[cfg(windows)] {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x0400 != 0 { return true; }
    }
    false
}

fn collect_migration_files(root: &Path, path: &Path, files: &mut Vec<PathBuf>) -> Result<(), CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(migration_io)?;
    if source_entry_is_link_like(&metadata) { return Err(migration_error("迁移资源不能包含链接")); }
    if !fs::canonicalize(path).map_err(migration_io)?.starts_with(root) {
        return Err(migration_error("迁移资源越过原工程目录"));
    }
    if metadata.is_dir() {
        for entry in fs::read_dir(path).map_err(migration_io)? {
            collect_migration_files(root, &entry.map_err(migration_io)?.path(), files)?;
        }
    } else if metadata.is_file() { files.push(path.to_path_buf()); }
    else { return Err(migration_error("迁移资源必须是普通文件或目录")); }
    Ok(())
}

fn read_migration_file(root: &Path, path: &Path) -> Result<Vec<u8>, CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(migration_io)?;
    if source_entry_is_link_like(&metadata) || !metadata.is_file()
        || !fs::canonicalize(path).map_err(migration_io)?.starts_with(root) {
        return Err(migration_error("迁移来源文件越界或已经被替换为链接"));
    }
    fs::read(path).map_err(migration_io)
}

fn migration_error(message: impl Into<String>) -> CommandError {
    CommandError::new("PROJECT_MIGRATION_FAILED", message, true)
}

fn migration_io(error: std::io::Error) -> CommandError {
    migration_error(format!("迁移文件读写失败：{error}"))
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 3 {
        eprintln!("Usage: upgrade_runtime_project CURRENT TEMPLATE OPERATION_ID");
        std::process::exit(2);
    }
    let result = (|| {
        let current = canonical_directory(&args[0])?;
        let template = canonical_directory(&args[1])?;
        if current.starts_with(&template) || template.starts_with(&current) {
            return Err(migration_error("当前工程与模板不能互相包含"));
        }
        runtime_upgrade::upgrade_runtime(&current, &template, &args[2])
    })();
    match result {
        Ok(value) => println!("{}", serde_json::to_string_pretty(&value).unwrap()),
        Err(error) => { eprintln!("{}: {}", error.code, error.message); std::process::exit(1); }
    }
}
