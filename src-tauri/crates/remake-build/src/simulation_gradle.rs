use super::*;
use std::path::Component;


pub(super) fn use_cached_gradle(plan: &mut BuildPlan) -> Result<(), CommandError> {
    let properties_path = canonical_project_file(
        &plan.working_directory,
        "gradle/wrapper/gradle-wrapper.properties",
        "Gradle Wrapper 配置",
    )?;
    let properties = java_properties::read(BufReader::new(
        fs::File::open(&properties_path).map_err(cache_io_error)?,
    ))
    .map_err(|error| invalid_configuration(format!("Gradle Wrapper 配置无法解析：{error}")))?;
    let distribution_url = properties.get("distributionUrl").ok_or_else(|| {
        invalid_configuration("Gradle Wrapper 配置缺少 distributionUrl")
    })?;
    let (archive, installation) = distribution_names(distribution_url)?;
    let user_home = plan.environment.get("GRADLE_USER_HOME").cloned()
        .or_else(|| env::var_os("GRADLE_USER_HOME").map(PathBuf::from))
        .or_else(|| {
            env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
                .map(|home| PathBuf::from(home).join(".gradle"))
        })
        .ok_or_else(|| invalid_configuration("无法确定所选环境的 Gradle 用户缓存目录"))?;
    let user_home = canonical_toolchain_directory(
        user_home,
        "SIMULATION_GRADLE_CACHE_MISSING",
        "Gradle 用户缓存目录；请先准备编辑器所选构建环境",
    )?;
    let distribution_root = cache_location(
        &properties, "distributionBase", "distributionPath", &user_home,
        &plan.working_directory,
    )?.join(archive.trim_end_matches(".zip"));
    let zip_root = cache_location(
        &properties, "zipStoreBase", "zipStorePath", &user_home,
        &plan.working_directory,
    )?.join(archive.trim_end_matches(".zip"));
    let missing = || CommandError::new(
        "SIMULATION_GRADLE_DISTRIBUTION_MISSING",
        format!(
            "本地缺少已完整安装的 {installation}。工程发行地址：{distribution_url}；检查目录：{}",
            distribution_root.display(),
        ),
        false,
    );
    let entries = match fs::read_dir(&distribution_root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(missing()),
        Err(error) => return Err(cache_io_error(error)),
    };
    let mut candidates = BTreeSet::new();
    for entry in entries {
        let entry = entry.map_err(cache_io_error)?;
        if !entry.file_type().map_err(cache_io_error)?.is_dir() {
            continue;
        }
        let marker = zip_root.join(entry.file_name()).join(format!("{archive}.ok"));
        if !regular_file(&marker)? {
            continue;
        }
        let executable = entry.path().join(&installation).join("bin/gradle.bat");
        let version = installation.trim_start_matches("gradle-");
        let launcher = entry.path().join(&installation)
            .join(format!("lib/gradle-launcher-{version}.jar"));
        if regular_file(&executable)? && regular_file(&launcher)? {
            let canonical = fs::canonicalize(&executable).map_err(cache_io_error)?;
            let cache = fs::canonicalize(&distribution_root).map_err(cache_io_error)?;
            let canonical_launcher = fs::canonicalize(&launcher).map_err(cache_io_error)?;
            if !canonical.starts_with(&cache) || !canonical_launcher.starts_with(&cache) {
                return Err(invalid_configuration("Gradle 可执行文件越过所选缓存目录"));
            }
            if let Some(expected) = properties.get("distributionSha256Sum") {
                let zip = zip_root.join(entry.file_name()).join(&archive);
                if !regular_file(&zip)? || !sha256_file(&zip)?.eq_ignore_ascii_case(expected.trim()) {
                    return Err(invalid_configuration("本地 Gradle 发行 ZIP 缺失或 SHA-256 与工程配置不一致；请补齐对应的完整环境包"));
                }
            }
            candidates.insert(canonical);
        }
    }
    if candidates.len() > 1 {
        return Err(CommandError::new(
            "SIMULATION_GRADLE_CACHE_AMBIGUOUS",
            format!("{} 中存在多个 {installation} 安装，请为所选环境保留唯一明确的发行包来源", distribution_root.display()),
            false,
        ));
    }
    plan.executable = candidates.into_iter().next().ok_or_else(missing)?;
    plan.environment.insert("GRADLE_USER_HOME".into(), user_home);
    Ok(())
}

fn distribution_names(value: &str) -> Result<(String, String), CommandError> {
    let url = url::Url::parse(value)
        .map_err(|error| invalid_configuration(format!("Gradle distributionUrl 无效：{error}")))?;
    let archive = url.path_segments().and_then(|mut segments| segments.next_back())
        .ok_or_else(|| invalid_configuration("Gradle distributionUrl 缺少发行包文件名"))?;
    let name = archive.strip_suffix(".zip")
        .ok_or_else(|| invalid_configuration("Gradle 本地复用需要 ZIP 发行包"))?;
    let installation = name.strip_suffix("-bin").or_else(|| name.strip_suffix("-all"))
        .filter(|name| name.starts_with("gradle-") && name.len() > "gradle-".len())
        .filter(|name| name.bytes().all(|byte| byte.is_ascii_alphanumeric() || b".-".contains(&byte)))
        .ok_or_else(|| invalid_configuration("无法从 Gradle 发行包文件名确定版本；需要 gradle-<版本>-bin.zip 或 -all.zip"))?;
    Ok((archive.to_owned(), installation.to_owned()))
}

fn cache_location(
    properties: &HashMap<String, String>,
    base_key: &str,
    path_key: &str,
    user_home: &Path,
    project_root: &Path,
) -> Result<PathBuf, CommandError> {
    let base = match properties.get(base_key).map(String::as_str).unwrap_or("GRADLE_USER_HOME") {
        "GRADLE_USER_HOME" => user_home,
        "PROJECT" => project_root,
        _ => return Err(invalid_configuration(format!("Gradle {base_key} 不受支持"))),
    };
    let relative = Path::new(properties.get(path_key).map(String::as_str).unwrap_or("wrapper/dists"));
    if !relative.components().all(|component| matches!(component, Component::Normal(_))) {
        return Err(invalid_configuration(format!("Gradle {path_key} 必须是缓存内的相对路径")));
    }
    Ok(base.join(relative))
}

fn regular_file(path: &Path) -> Result<bool, CommandError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(metadata.is_file() && !metadata.file_type().is_symlink()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(cache_io_error(error)),
    }
}

fn cache_io_error(error: io::Error) -> CommandError {
    CommandError::new("SIMULATION_GRADLE_CACHE_READ_FAILED", format!("无法读取本地 Gradle 缓存：{error}"), false)
}

fn invalid_configuration(message: impl Into<String>) -> CommandError {
    CommandError::new("SIMULATION_GRADLE_CONFIGURATION_INVALID", message, false)
}
