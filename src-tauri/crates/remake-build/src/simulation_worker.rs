use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use domain::CommandError;
use sha2::{Digest, Sha256};

use crate::canonical_project_root;

const MAX_BUILD_INPUT_FILES: usize = 50_000;
const MAX_BUILD_INPUT_BYTES: u64 = 4 * 1024 * 1024 * 1024;

pub fn compute_simulation_worker_fingerprint(
    root: &Path,
    asset_fingerprint: &str,
) -> Result<String, CommandError> {
    if asset_fingerprint.len() != 64
        || !asset_fingerprint
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(CommandError::new(
            "SIMULATION_ASSET_FINGERPRINT_INVALID",
            "推演资源指纹必须是 64 位十六进制 SHA-256",
            false,
        ));
    }
    let root = canonical_project_root(root)?;
    let mut files = Vec::new();
    for relative in [
        "app/build.gradle",
        "app/proguard-rules.pro",
        "app/src/main/AndroidManifest.xml",
        "build.gradle",
        "gradle.properties",
        "gradle/wrapper/gradle-wrapper.jar",
        "gradle/wrapper/gradle-wrapper.properties",
        "gradlew",
        "gradlew.bat",
        "ids.txt",
        "settings.gradle",
    ] {
        let path = root.join(relative);
        if path.is_file() {
            files.push(path);
        }
    }
    for relative in [
        "app/libs",
        "app/src/main/cpp",
        "app/src/main/java",
        "app/src/main/res",
        "app/src/simulation",
    ] {
        collect_files(&root, &root.join(relative), &mut files)?;
    }
    files.sort();
    files.dedup();
    if files.len() > MAX_BUILD_INPUT_FILES {
        return Err(CommandError::new(
            "SIMULATION_BUILD_INPUT_TOO_LARGE",
            "推演 Worker 构建输入文件数量超过限制",
            false,
        ));
    }

    let mut hasher = Sha256::new();
    hasher.update(b"remake-simulation-worker/v1\n");
    hasher.update(super::card_availability::RUNTIME_SOURCE.as_bytes());
    hasher.update(asset_fingerprint.as_bytes());
    hasher.update(*b"\n");
    let mut total_bytes = 0_u64;
    for path in files {
        let metadata = fs::symlink_metadata(&path).map_err(|error| {
            CommandError::new(
                "SIMULATION_BUILD_INPUT_READ_FAILED",
                format!("无法读取推演 Worker 构建输入：{error}"),
                true,
            )
        })?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(CommandError::new(
                "SIMULATION_BUILD_INPUT_INVALID",
                format!("推演 Worker 构建输入必须是普通文件：{}", path.display()),
                false,
            ));
        }
        total_bytes = total_bytes.checked_add(metadata.len()).ok_or_else(|| {
            CommandError::new(
                "SIMULATION_BUILD_INPUT_TOO_LARGE",
                "推演 Worker 构建输入大小溢出",
                false,
            )
        })?;
        if total_bytes > MAX_BUILD_INPUT_BYTES {
            return Err(CommandError::new(
                "SIMULATION_BUILD_INPUT_TOO_LARGE",
                "推演 Worker 构建输入总大小超过 4 GiB",
                false,
            ));
        }
        let relative = path.strip_prefix(&root).map_err(|_| {
            CommandError::new(
                "UNSAFE_PATH",
                "推演 Worker 构建输入越过 WC2 工程",
                false,
            )
        })?;
        let relative = relative.to_string_lossy().replace('\\', "/");
        hasher.update(relative.as_bytes());
        hasher.update([0]);
        hasher.update(metadata.len().to_le_bytes());
        hasher.update([0]);
        hash_file_into(&path, &mut hasher)?;
        hasher.update(*b"\n");
    }
    Ok(hex_digest(&hasher.finalize()))
}

fn collect_files(
    root: &Path,
    directory: &Path,
    files: &mut Vec<PathBuf>,
) -> Result<(), CommandError> {
    if !directory.exists() {
        return Ok(());
    }
    let mut pending = vec![directory.to_path_buf()];
    while let Some(current) = pending.pop() {
        let mut entries = fs::read_dir(&current)
            .map_err(|error| {
                CommandError::new(
                    "SIMULATION_BUILD_INPUT_READ_FAILED",
                    format!("无法扫描推演 Worker 构建输入：{error}"),
                    true,
                )
            })?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| {
                CommandError::new(
                    "SIMULATION_BUILD_INPUT_READ_FAILED",
                    format!("无法读取推演 Worker 构建目录项：{error}"),
                    true,
                )
            })?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path();
            let metadata = fs::symlink_metadata(&path).map_err(|error| {
                CommandError::new(
                    "SIMULATION_BUILD_INPUT_READ_FAILED",
                    format!("无法读取推演 Worker 构建输入类型：{error}"),
                    true,
                )
            })?;
            if metadata.file_type().is_symlink() {
                return Err(CommandError::new(
                    "SIMULATION_BUILD_INPUT_INVALID",
                    format!("推演 Worker 构建输入不接受链接：{}", path.display()),
                    false,
                ));
            }
            if metadata.is_dir() {
                pending.push(path);
            } else if metadata.is_file() && should_hash(&path) {
                let relative = path.strip_prefix(root).map_err(|_| {
                    CommandError::new("UNSAFE_PATH", "构建输入越过 WC2 工程", false)
                })?;
                if relative
                    .components()
                    .all(|component| matches!(component, Component::Normal(_)))
                {
                    files.push(path);
                }
            }
        }
    }
    Ok(())
}

fn should_hash(path: &Path) -> bool {
    !path.components().any(|component| {
        matches!(component, Component::Normal(value) if value == "build" || value == ".cxx")
    })
}

fn hash_file_into(path: &Path, hasher: &mut Sha256) -> Result<(), CommandError> {
    let mut file = File::open(path).map_err(|error| {
        CommandError::new(
            "SIMULATION_BUILD_INPUT_READ_FAILED",
            format!("无法打开推演 Worker 构建输入：{error}"),
            true,
        )
    })?;
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer).map_err(|error| {
            CommandError::new(
                "SIMULATION_BUILD_INPUT_READ_FAILED",
                format!("无法计算推演 Worker 构建输入哈希：{error}"),
                true,
            )
        })?;
        if count == 0 {
            return Ok(());
        }
        hasher.update(&buffer[..count]);
    }
}

fn hex_digest(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    output
}
