use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
struct SettingFile {
    bytes: u64,
    sha256: String,
}

pub(super) struct ApkSettingsSnapshot {
    root: PathBuf,
    files: BTreeMap<String, SettingFile>,
}

fn setting_error(message: impl Into<String>) -> CommandError {
    CommandError::new("BUILD_SETTINGS_MISMATCH", message, true)
}

fn fingerprint(mut reader: impl Read) -> Result<SettingFile, CommandError> {
    let mut hasher = Sha256::new();
    let mut bytes = 0_u64;
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = reader.read(&mut buffer)
            .map_err(|error| setting_error(format!("无法核对构建设置内容：{error}")))?;
        if count == 0 { break; }
        bytes += count as u64;
        hasher.update(&buffer[..count]);
    }
    Ok(SettingFile { bytes, sha256: format!("{:x}", hasher.finalize()) })
}

impl ApkSettingsSnapshot {
    pub(super) fn capture(root: &Path, is_canceled: &impl Fn() -> bool) -> Result<Self, CommandError> {
        let mut files = BTreeMap::new();
        let mut pending = vec![root.to_path_buf()];
        let mut visited = 0_usize;
        while let Some(directory) = pending.pop() {
            for entry in fs::read_dir(&directory)
                .map_err(|error| setting_error(format!("无法读取待构建设置目录：{error}")))? {
                if is_canceled() { return Err(operation_canceled()); }
                visited += 1;
                if visited > MAX_APK_ENTRIES {
                    return Err(setting_error("待构建设置库存超过 APK 条目上限"));
                }
                let entry = entry.map_err(|error| setting_error(error.to_string()))?;
                let file_name = entry.file_name();
                let file_name = file_name.to_string_lossy();
                if file_name.starts_with('.') || file_name.ends_with('~') || file_name == "CVS" {
                    continue;
                }
                let path = entry.path();
                let kind = entry.file_type().map_err(|error| setting_error(error.to_string()))?;
                if kind.is_symlink() {
                    return Err(setting_error(format!("待构建设置不接受链接：{}", path.display())));
                }
                if kind.is_dir() { pending.push(path); continue; }
                let extension = path.extension().and_then(|value| value.to_str()).unwrap_or_default();
                if !kind.is_file() || !matches!(extension.to_ascii_lowercase().as_str(), "xml" | "json" | "bin") {
                    continue;
                }
                let relative = path.strip_prefix(root).map_err(|error| setting_error(error.to_string()))?;
                let name = format!("assets/{}", relative.to_string_lossy().replace('\\', "/"));
                let file = fs::File::open(&path).map_err(|error| setting_error(error.to_string()))?;
                files.insert(name, fingerprint(file)?);
            }
        }
        Ok(Self { root: root.to_path_buf(), files })
    }

    pub(super) fn verify_source_unchanged(&self) -> Result<(), CommandError> {
        let current = Self::capture(&self.root, &|| false)?;
        if current.files != self.files {
            return Err(CommandError::new("BUILD_INPUT_CHANGED", "构建期间剧本或设置已变化", true));
        }
        Ok(())
    }

    pub(super) fn verify(&self, apk: &Path) -> Result<(), CommandError> {
        let file = fs::File::open(apk).map_err(|error| setting_error(error.to_string()))?;
        let mut archive = zip::ZipArchive::new(BufReader::with_capacity(256 * 1024, file))
            .map_err(|error| setting_error(error.to_string()))?;
        let mut remaining = self.files.keys().cloned().collect::<BTreeSet<_>>();
        for index in 0..archive.len() {
            let entry = archive.by_index(index).map_err(|error| setting_error(error.to_string()))?;
            let name = apk_verification::apk_entry_name(entry.name_raw(), entry.name()).to_owned();
            let Some(expected) = self.files.get(&name) else { continue; };
            if !remaining.remove(&name) || entry.size() != expected.bytes || fingerprint(entry)? != *expected {
                return Err(setting_error(format!(
                    "APK 中的 {name} 与本次保存的内容不一致。请检查构建缓存或变体资源覆盖后重新构建；此 APK 未标记为成功。"
                )));
            }
        }
        if let Some(name) = remaining.first() {
            return Err(setting_error(format!("APK 缺少已保存的设置文件 {name}；此 APK 未标记为成功。")));
        }
        Ok(())
    }
}
