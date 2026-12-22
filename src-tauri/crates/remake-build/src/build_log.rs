use super::*;
use std::io::Write;

const MAX_BYTES: u64 = 16 * 1024 * 1024;
const RETAINED_LOGS: usize = 8;

pub(super) struct BuildProfile {
    enabled: bool,
    previous: Instant,
}

impl BuildProfile {
    pub(super) fn new() -> Self {
        Self { enabled: env::var_os("CONQUERING_BUILD_PROFILE").is_some(), previous: Instant::now() }
    }

    pub(super) fn mark(&mut self, stage: &str) {
        let now = Instant::now();
        if self.enabled { eprintln!("BUILD_PROFILE {stage} {} ms", now.duration_since(self.previous).as_millis()); }
        self.previous = now;
    }
}

pub(super) struct BuildLog {
    pub path: PathBuf,
    file: fs::File,
    written: u64,
    pub issue: Option<String>,
}

impl BuildLog {
    pub fn create(plan: &BuildPlan) -> Result<Self, CommandError> {
        let root = fs::canonicalize(&plan.working_directory).map_err(log_error)?;
        let mut directory = root.clone();
        for name in [".conquering-editor-build", "logs"] {
            directory.push(name);
            if !directory.exists() { fs::create_dir(&directory).map_err(log_error)?; }
            let metadata = fs::symlink_metadata(&directory).map_err(log_error)?;
            if metadata.file_type().is_symlink() || !metadata.is_dir()
                || fs::canonicalize(&directory).map_err(log_error)? != directory {
                return Err(CommandError::new("BUILD_LOG_FAILED", "构建日志目录不是工程内的独立目录", false));
            }
        }
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
        let path = directory.join(format!("build-{stamp}-{}.running.log", uuid::Uuid::new_v4()));
        let file = fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(log_error)?;
        fs2::FileExt::try_lock_exclusive(&file).map_err(log_error)?;
        let mut log = Self { path, file, written: 0, issue: None };
        log.line(&format!("project={}\nvariant={} abi={}\nexecutable={}",
            root.display(), plan.variant.request_name(), plan.target_abi.request_name(), plan.executable.display()));
        if let Some(path) = plan.environment.get("GRADLE_USER_HOME") {
            log.line(&format!("GRADLE_USER_HOME={}", native_path_string(path)));
        }
        Ok(log)
    }

    pub fn line(&mut self, line: &str) {
        if self.issue.is_some() { return; }
        if self.written + line.len() as u64 + 1 > MAX_BYTES {
            let message = "日志达到 16 MiB 上限，后续输出仅保留错误摘要及末尾记录";
            let _ = writeln!(self.file, "{message}");
            self.issue = Some(message.into());
            return;
        }
        match writeln!(self.file, "{line}") {
            Ok(()) => self.written += line.len() as u64 + 1,
            Err(error) => self.issue = Some(format!("构建日志写入失败：{error}")),
        }
    }

    pub fn finish(mut self) -> (String, Option<String>) {
        if let Err(error) = self.file.flush() { self.issue = Some(format!("构建日志写入失败：{error}")); }
        drop(self.file);
        let completed = self.path.with_file_name(self.path.file_name().unwrap().to_string_lossy().replace(".running.log", ".log"));
        match fs::rename(&self.path, &completed) {
            Ok(()) => self.path = completed,
            Err(error) => self.issue = Some(format!("构建日志归档失败：{error}")),
        }
        if let Some(directory) = self.path.parent() {
            if let Err(error) = prune_logs(directory, &self.path) {
                eprintln!("[build-log] cleanup failed: {error}");
            }
        }
        (native_path_string(&self.path), self.issue)
    }
}

fn prune_logs(directory: &Path, active: &Path) -> io::Result<()> {
    let mut logs = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(stem) = name.strip_prefix("build-").and_then(|value| value.strip_suffix(".running.log").or_else(|| value.strip_suffix(".log"))) else { continue };
        let Some((stamp, id)) = stem.split_once('-') else { continue };
        if stamp.parse::<u128>().is_err() || uuid::Uuid::parse_str(id).is_err() { continue; }
        let metadata = fs::symlink_metadata(entry.path())?;
        if metadata.is_file() && !metadata.file_type().is_symlink() && entry.path() != active {
            let file = fs::OpenOptions::new().read(true).write(true).open(entry.path())?;
            if fs2::FileExt::try_lock_exclusive(&file).is_err() { continue; }
            logs.push((metadata.modified()?, entry.path()));
        }
    }
    logs.sort_by_key(|(stamp, _)| std::cmp::Reverse(*stamp));
    for (_, path) in logs.into_iter().skip(RETAINED_LOGS - 1) {
        let file = fs::OpenOptions::new().read(true).write(true).open(&path)?;
        if fs2::FileExt::try_lock_exclusive(&file).is_ok() { fs::remove_file(path)?; }
    }
    Ok(())
}

fn log_error(error: io::Error) -> CommandError {
    CommandError::new("BUILD_LOG_FAILED", format!("无法创建构建日志：{error}"), true)
}
