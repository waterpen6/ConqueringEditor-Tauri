use super::*;

pub(super) struct GradleExecution {
    pub(super) status: ExitStatus,
    pub(super) log_tail: VecDeque<String>,
    pub(super) diagnostics: BuildDiagnostics,
    pub(super) log_path: String,
    pub(super) log_issue: Option<String>,
}

pub(super) fn execute_gradle_process<Cancel, Progress>(
    plan: &BuildPlan,
    arguments: &[String],
    is_canceled: &Cancel,
    on_progress: &mut Progress,
) -> Result<GradleExecution, CommandError>
where
    Cancel: Fn() -> bool,
    Progress: FnMut(BuildProgressUpdate),
{
    if is_canceled() { return Err(operation_canceled()); }
    let mut command = Command::new(tool_path(&plan.executable)?);
    command
        .args(arguments)
        .current_dir(tool_path(&plan.working_directory)?)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (name, value) in &plan.environment {
        command.env(name, tool_path(value)?);
    }
    #[cfg(windows)]
    for name in ["TEMP", "TMP"] {
        if let Some(path) = env::var_os(name) {
            command.env(name, tool_path(Path::new(&path))?);
        }
    }
    if let Some(context) = &plan.coexist {
        context.release.configure(&mut command);
    }
    configure_gradle_output(&mut command);
    configure_hidden_process(&mut command);

    let mut build_log = build_log::BuildLog::create(plan)?;
    build_log.line(if arguments.iter().any(|argument| argument == "--offline") {
        "dependencyResolution=offline"
    } else { "dependencyResolution=online-fallback" });
    if let Some(message) = &plan.gradle_bootstrap_notice { build_log.line(message); }
    if is_canceled() { return Err(operation_canceled()); }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(cause) => {
            build_log.line(&format!("无法启动 Gradle：{cause}"));
            let (log_path, log_issue) = build_log.finish();
            let mut error = CommandError::new("BUILD_SPAWN_FAILED", format!("无法启动 Gradle 构建程序：{cause}"), true);
            error.details = Some(json!({ "logPath": log_path, "logIssue": log_issue }));
            return Err(error);
        }
    };
    let (line_sender, line_receiver) = mpsc::channel();
    let stdout_reader = child
        .stdout
        .take()
        .map(|stdout| spawn_output_reader(stdout, false, line_sender.clone()));
    let stderr_reader = child
        .stderr
        .take()
        .map(|stderr| spawn_output_reader(stderr, true, line_sender));
    let mut log_tail = VecDeque::with_capacity(MAX_LOG_TAIL_LINES);
    let mut pending_message = None;
    let mut diagnostics = BuildDiagnostics::default();
    let mut next_progress_emit = Instant::now() + PROGRESS_EMIT_INTERVAL;
    let status = loop {
        drain_process_lines(&line_receiver, &mut log_tail, &mut pending_message, &mut diagnostics, &mut build_log);
        if is_canceled() {
            terminate_process_tree(&mut child);
            join_output_reader(stdout_reader);
            join_output_reader(stderr_reader);
            while drain_process_lines(&line_receiver, &mut log_tail, &mut pending_message, &mut diagnostics, &mut build_log) > 0 {}
            build_log.line("构建已取消");
            build_log.finish();
            return Err(operation_canceled());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(error) => {
                terminate_process_tree(&mut child);
                join_output_reader(stdout_reader);
                join_output_reader(stderr_reader);
                while drain_process_lines(&line_receiver, &mut log_tail, &mut pending_message, &mut diagnostics, &mut build_log) > 0 {}
                build_log.line(&format!("无法读取 Gradle 状态：{error}"));
                let (log_path, log_issue) = build_log.finish();
                let mut error = CommandError::new(
                    "BUILD_WAIT_FAILED",
                    format!("无法读取 Gradle 构建状态：{error}"),
                    true,
                );
                error.details = Some(json!({ "logPath": log_path, "logIssue": log_issue, "logTail": log_tail, "diagnostics": diagnostics.lines }));
                return Err(error);
            }
        }
        if Instant::now() >= next_progress_emit {
            if let Some(message) = pending_message.take() {
                on_progress(BuildProgressUpdate {
                    phase: "gradle",
                    completed: 2,
                    total: BUILD_TOTAL_STEPS,
                    message,
                    message_key: None,
                    message_params: BTreeMap::new(),
                });
            }
            next_progress_emit = Instant::now() + PROGRESS_EMIT_INTERVAL;
        }
        thread::sleep(PROCESS_POLL_INTERVAL);
    };

    join_output_reader(stdout_reader);
    join_output_reader(stderr_reader);
    while drain_process_lines(&line_receiver, &mut log_tail, &mut pending_message, &mut diagnostics, &mut build_log) > 0 {}
    build_log.line(&format!("Gradle exit={status}"));
    let (log_path, log_issue) = build_log.finish();
    if let Some(message) = pending_message {
        on_progress(BuildProgressUpdate {
            phase: "gradle",
            completed: 2,
            total: BUILD_TOTAL_STEPS,
            message,
            message_key: None,
            message_params: BTreeMap::new(),
        });
    }
    Ok(GradleExecution { status, log_tail, diagnostics, log_path, log_issue })
}

pub(super) fn is_offline_dependency_cache_miss(log_tail: &VecDeque<String>) -> bool {
    log_tail.iter().any(|line| {
        let normalized = line.to_ascii_lowercase();
        (normalized.contains("no cached version of")
            || normalized.contains("no cached resource"))
            && normalized.contains("available for offline mode")
    })
}

pub(super) fn is_missing_sdk_component(lines: &VecDeque<String>) -> bool {
    lines.iter().any(|line| {
        let normalized = line.to_ascii_lowercase();
        normalized.contains("failed to find platform sdk")
            || normalized.contains("failed to find build tools revision")
            || normalized.contains("failed to find target with hash string")
            || normalized.contains("cmake") && normalized.contains("was not found in sdk")
    })
}

#[derive(Debug, Default)]
pub(super) struct BuildCacheCleanup {
    pub(super) removed: Vec<String>,
    pub(super) warnings: Vec<String>,
}

pub(super) fn prune_obsolete_build_outputs(project_root: &Path, active_cache_root: &Path, active_artifact_root: &Path) -> BuildCacheCleanup {
    let mut report = BuildCacheCleanup::default();
    let container = project_root.join(".conquering-editor-build");
    let container = match fs::canonicalize(&container) {
        Ok(path) if path.starts_with(project_root) && path != project_root => path,
        Ok(_) => {
            report.warnings.push("构建缓存容器越过工程目录".into());
            return report;
        }
        Err(error) => {
            report
                .warnings
                .push(format!("无法规范化构建缓存容器：{error}"));
            return report;
        }
    };
    let active_name = match active_cache_root.file_name().and_then(|value| value.to_str()) {
        Some(name) => name.to_owned(),
        None => {
            report.warnings.push("当前构建缓存名称无效".into());
            return report;
        }
    };
    let entries = match fs::read_dir(&container) {
        Ok(entries) => entries,
        Err(error) => {
            report
                .warnings
                .push(format!("无法枚举构建缓存：{error}"));
            return report;
        }
    };
    let mut jobs = Vec::new();
    let mut inactive_caches = Vec::new();
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                report
                    .warnings
                    .push(format!("无法读取构建缓存条目：{error}"));
                continue;
            }
        };
        let name = match entry.file_name().to_str() {
            Some(name) => name.to_owned(),
            None => {
                report.warnings.push("跳过非 UTF-8 构建缓存名称".into());
                continue;
            }
        };
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(error) => {
                report
                    .warnings
                    .push(format!("无法检查构建缓存 {name}：{error}"));
                continue;
            }
        };
        if file_type.is_symlink() {
            report
                .warnings
                .push(format!("跳过符号链接构建缓存 {name}"));
            continue;
        }
        if !file_type.is_dir() || name == active_name || entry.path() == active_artifact_root {
            continue;
        }
        if valid_cache_directory_name(&name) {
            let modified = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .ok()
                .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |value| value.as_millis());
            inactive_caches.push((modified, entry.path(), name));
        } else if valid_job_directory_name(&name) {
            jobs.push((entry.path(), name));
        }
    }
    inactive_caches.sort_by_key(|right| std::cmp::Reverse(right.0));
    let targets = jobs.into_iter().chain(
        inactive_caches
            .into_iter()
            .skip(MAX_RETAINED_COEXIST_CACHES - 1)
            .map(|(_, path, name)| (path, name)),
    );
    for (path, name) in targets {
        match remove_owned_build_cache_directory(&container, &path) {
            Ok(()) => report.removed.push(name),
            Err(error) => report.warnings.push(format!("{name}：{error}")),
        }
    }
    report
}

pub(super) fn valid_cache_directory_name(name: &str) -> bool {
    name.strip_prefix("cache-").is_some_and(|suffix| {
        suffix.len() == 16 && suffix.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

pub(super) fn valid_job_directory_name(name: &str) -> bool {
    name.strip_prefix("job-").is_some_and(|suffix| {
        !suffix.is_empty()
            && suffix.len() <= 128
            && suffix
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    })
}

pub(super) fn remove_owned_build_cache_directory(container: &Path, target: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(target).map_err(|error| error.to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("目标不是普通缓存目录".into());
    }
    let canonical = fs::canonicalize(target).map_err(|error| error.to_string())?;
    if canonical == container || canonical.parent() != Some(container) {
        return Err("目标越过构建缓存容器".into());
    }
    fs::remove_dir_all(&canonical).map_err(|error| error.to_string())
}
