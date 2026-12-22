use super::*;

const MANAGED_NDK_DIRECTORY: &str = "conquering.editor.ndk.dir";

pub(super) fn canonical_project_root(root: &Path) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(root).map_err(|error| {
        CommandError::new(
            "INVALID_REMAKE_PROJECT",
            format!("无法读取 WC2 工程目录：{error}"),
            false,
        )
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(CommandError::new(
            "INVALID_REMAKE_PROJECT",
            "WC2 工程根必须是非符号链接目录",
            false,
        ));
    }
    fs::canonicalize(root).map_err(|error| {
        CommandError::new(
            "INVALID_REMAKE_PROJECT",
            format!("无法规范化 WC2 工程目录：{error}"),
            false,
        )
    })
}

pub(super) fn canonical_project_file(
    root: &Path,
    relative_path: &str,
    label: &str,
) -> Result<PathBuf, CommandError> {
    let path = root.join(relative_path);
    let metadata = fs::symlink_metadata(&path).map_err(|error| {
        CommandError::new(
            "INVALID_REMAKE_PROJECT",
            format!("WC2 工程缺少 {label}（{relative_path}）：{error}"),
            false,
        )
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(CommandError::new(
            "INVALID_REMAKE_PROJECT",
            format!("{label} 必须是工程内的普通文件：{relative_path}"),
            false,
        ));
    }
    let canonical = fs::canonicalize(&path).map_err(|error| {
        CommandError::new(
            "INVALID_REMAKE_PROJECT",
            format!("无法规范化 {label}：{error}"),
            false,
        )
    })?;
    if !canonical.starts_with(root) {
        return Err(CommandError::new(
            "UNSAFE_PATH",
            format!("{label} 越过 WC2 工程目录"),
            false,
        ));
    }
    Ok(canonical)
}

#[derive(Debug, Clone)]
pub(super) struct SelectedBuildEnvironment {
    pub(super) root: PathBuf,
    pub(super) java_home: PathBuf,
    pub(super) android_sdk: PathBuf,
    pub(super) android_ndk: PathBuf,
    pub(super) gradle_user_home: Option<PathBuf>,
}

pub(super) fn discover_build_environment(
    root: &Path,
    environment_root: Option<&Path>,
) -> Result<BTreeMap<String, PathBuf>, CommandError> {
    if let Some(environment_root) = environment_root {
        match inspect_selected_build_environment(environment_root) {
            Ok(selected) => return Ok(selected_environment_paths(selected)),
            Err(_) => return resolve_project_environment(root, Some(environment_root)),
        }
    }
    match discover_legacy_build_environment(root) {
        Ok(environment) => Ok(environment),
        Err(original) => resolve_project_environment(root, None).map_err(|mut error| {
            error.message = format!("{}；{}", original.message, error.message);
            error
        }),
    }
}

fn resolve_project_environment(root: &Path, requested: Option<&Path>) -> Result<BTreeMap<String, PathBuf>, CommandError> {
    let inspected = resolve_build_environment(requested, Some(root))?;
    Ok(selected_environment_paths(inspect_selected_build_environment(Path::new(&inspected.root_path))?))
}

fn selected_environment_paths(selected: SelectedBuildEnvironment) -> BTreeMap<String, PathBuf> {
    let mut environment = BTreeMap::from([
        ("JAVA_HOME".into(), selected.java_home),
        ("ANDROID_HOME".into(), selected.android_sdk.clone()),
        ("ANDROID_SDK_ROOT".into(), selected.android_sdk),
        ("ANDROID_NDK_HOME".into(), selected.android_ndk.clone()),
        ("ANDROID_NDK_ROOT".into(), selected.android_ndk),
    ]);
    if let Some(gradle_user_home) = selected.gradle_user_home {
        environment.insert("GRADLE_USER_HOME".into(), gradle_user_home);
    }
    environment
}

fn discover_legacy_build_environment(root: &Path) -> Result<BTreeMap<String, PathBuf>, CommandError> {
    let properties = read_local_properties(root)?;
    let sdk = discover_android_sdk(root, &properties)?;
    let ndk = discover_android_ndk(root, &sdk, &properties)?;
    let mut environment = BTreeMap::from([
        ("ANDROID_HOME".into(), sdk.clone()),
        ("ANDROID_NDK_HOME".into(), ndk.clone()),
        ("ANDROID_NDK_ROOT".into(), ndk),
        ("ANDROID_SDK_ROOT".into(), sdk),
    ]);
    if let Some(java_home) = discover_java_home(root)? {
        environment.insert("JAVA_HOME".into(), java_home);
    }
    if let Some(gradle_user_home) = discover_gradle_user_home(root)? {
        environment.insert("GRADLE_USER_HOME".into(), gradle_user_home);
    }
    Ok(environment)
}

pub(super) fn inspect_selected_build_environment(
    root: &Path,
) -> Result<SelectedBuildEnvironment, CommandError> {
    const MAX_ENVIRONMENT_DIRECTORIES: usize = 6_000;
    const MAX_ENVIRONMENT_DEPTH: usize = 5;
    const SKIPPED_DIRECTORIES: &[&str] = &[
        ".git",
        ".gradle",
        "build",
        "caches",
        "node_modules",
        "tmp",
    ];

    let root = canonical_toolchain_directory(
        root.to_path_buf(),
        "INVALID_BUILD_ENVIRONMENT",
        "构建环境根目录",
    )?;
    let mut java_home = None;
    let mut android_sdk = None;
    let mut android_ndk = None;
    let mut queue = VecDeque::from([(root.clone(), 0usize)]);
    let mut scanned = 0usize;

    while let Some((directory, depth)) = queue.pop_front() {
        scanned = scanned.saturating_add(1);
        if scanned > MAX_ENVIRONMENT_DIRECTORIES {
            return Err(CommandError::new(
                "BUILD_ENVIRONMENT_SCAN_LIMIT",
                "构建环境目录数量超过 6000 个安全上限；请选择更精确的环境根目录",
                false,
            ));
        }
        if java_home.is_none() {
            java_home = validate_java_home(directory.clone()).ok();
        }
        if android_sdk.is_none() {
            android_sdk = validate_android_sdk(directory.clone()).ok();
        }
        if android_ndk.is_none() {
            android_ndk = validate_android_ndk(directory.clone()).ok();
        }
        if java_home.is_some() && android_sdk.is_some() && android_ndk.is_some() {
            break;
        }
        if depth >= MAX_ENVIRONMENT_DEPTH {
            continue;
        }
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        let mut children = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let file_type = entry.file_type().ok()?;
                if file_type.is_symlink() || !file_type.is_dir() {
                    return None;
                }
                let name = entry.file_name();
                let normalized = name.to_string_lossy().to_ascii_lowercase();
                (!SKIPPED_DIRECTORIES.contains(&normalized.as_str())).then(|| entry.path())
            })
            .collect::<Vec<_>>();
        children.sort();
        queue.extend(children.into_iter().map(|path| (path, depth + 1)));
    }

    let java_home = java_home.ok_or_else(|| {
        CommandError::new(
            "MISSING_JAVA_HOME",
            "所选环境根目录内未找到包含 bin/java 的有效 JDK",
            false,
        )
    })?;
    let android_sdk = android_sdk.ok_or_else(|| {
        CommandError::new(
            "MISSING_ANDROID_SDK",
            "所选环境根目录内未找到包含 Android 平台、Build Tools、CMake 与 platform-tools 的完整 SDK",
            false,
        )
    })?;
    let android_ndk = validate_android_ndk(
        android_sdk.join("ndk/android-ndk-r16b"),
    )
    .ok()
    .or(android_ndk)
    .ok_or_else(|| {
        CommandError::new(
            "MISSING_ANDROID_NDK",
            "所选环境根目录内未找到包含 source.properties 与 CMake toolchain 的 Android NDK",
            false,
        )
    })?;
    let mut cache_roots = vec![root.clone()];
    
    if let Some(toolchain_root) = android_sdk.ancestors()
        .find(|candidate| java_home.starts_with(candidate) && candidate.starts_with(&root))
        .filter(|candidate| *candidate != root)
    {
        cache_roots.push(toolchain_root.to_path_buf());
    }
    let gradle_user_home = cache_roots.into_iter().flat_map(|directory| [
        directory.join("gradle-user-home-clean"),
        directory.join(".gradle-user-home"),
        directory.join(".gradle-user"),
        directory.join("gradle-user-home"),
        directory.join(".gradle"),
    ])
    .find_map(|candidate| {
        canonical_toolchain_directory(
            candidate,
            "INVALID_GRADLE_USER_HOME",
            "Gradle 用户目录",
        )
        .ok()
    });
    Ok(SelectedBuildEnvironment {
        root,
        java_home,
        android_sdk,
        android_ndk,
        gradle_user_home,
    })
}

pub(super) fn read_local_properties(root: &Path) -> Result<HashMap<String, String>, CommandError> {
    let path = root.join("local.properties");
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(HashMap::new()),
        Err(error) => return Err(CommandError::new(
            "INVALID_BUILD_CONFIGURATION",
            format!("无法读取 local.properties：{error}"),
            false,
        )),
    };
    if metadata.file_type().is_symlink() || !metadata.is_file() || metadata.len() > 64 * 1024 {
        return Err(CommandError::new(
            "INVALID_BUILD_CONFIGURATION",
            "local.properties 必须是工程内不超过 64 KiB 的普通文件",
            false,
        ));
    }
    let file = fs::File::open(path).map_err(|error| {
        CommandError::new(
            "INVALID_BUILD_CONFIGURATION",
            format!("无法打开 local.properties：{error}"),
            false,
        )
    })?;
    java_properties::read(BufReader::new(file)).map_err(|error| {
        CommandError::new(
            "INVALID_BUILD_CONFIGURATION",
            format!("local.properties 无法解析：{error}"),
            false,
        )
    })
}

pub(super) fn prepare_local_toolchain_properties(
    root: &Path,
    environment: &BTreeMap<String, PathBuf>,
) -> Result<(), CommandError> {
    let failure = |message: String| CommandError::new("INVALID_BUILD_CONFIGURATION", message, true);
    let properties = read_local_properties(root)?;
    let path = root.join("local.properties");
    let original = match fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(failure(error.to_string())),
    };
    if java_properties::read(original.as_deref().unwrap_or_default())
        .map_err(|error| failure(error.to_string()))? != properties {
        return Err(failure("local.properties 在读取期间发生变化，已保留原文件".into()));
    }
    
    
    let remove_legacy_ndk = properties.contains_key("ndk.dir");
    
    
    let remove_legacy_cmake = properties.get("cmake.dir").is_some_and(|value| {
        let executable = if cfg!(windows) { "bin/cmake.exe" } else { "bin/cmake" };
        !resolve_configured_path(root, value).join(executable).is_file()
    });
    let mut overrides = HashMap::new();
    if !remove_legacy_cmake {
        if let Some(value) = properties.get("cmake.dir") {
            let alias = tool_path(&resolve_configured_path(root, value))?;
            if &alias != value { overrides.insert("cmake.dir".to_owned(), alias); }
        }
    }
    for (property, variable) in [("sdk.dir", "ANDROID_SDK_ROOT"), (MANAGED_NDK_DIRECTORY, "ANDROID_NDK_HOME")] {
        if let Some(directory) = environment.get(variable) {
            let value = if property == "sdk.dir" { tool_path(directory)? } else { normalize_gradle_path(directory)? };
            if properties.get(property) != Some(&value) { overrides.insert(property.to_owned(), value); }
        }
    }
    if overrides.is_empty() && !remove_legacy_ndk && !remove_legacy_cmake { return Ok(()); }
    let mut expected = properties;
    expected.remove("ndk.dir");
    if remove_legacy_cmake { expected.remove("cmake.dir"); }
    expected.extend(overrides.clone());
    let mut updated = if remove_legacy_ndk || remove_legacy_cmake {
        
        
        Vec::new()
    } else {
        original.clone().unwrap_or_default()
    };
    updated.extend_from_slice(b"\n\n# Conquering Editor: current local toolchain\n");
    java_properties::write(&mut updated, if remove_legacy_ndk || remove_legacy_cmake { &expected } else { &overrides })
        .map_err(|error| failure(error.to_string()))?;
    if updated.len() > 64 * 1024 { return Err(failure("local.properties 更新后超过 64 KiB".into())); }
    let actual = java_properties::read(updated.as_slice()).map_err(|error| failure(error.to_string()))?;
    if actual != expected { return Err(failure("工具链路径更新影响了原配置，已保留原文件".into())); }
    if let Some(original) = &original {
        let cache = ensure_project_owned_directory(root, &root.join(".conquering-editor-build"), "构建缓存")?;
        let backups = ensure_project_owned_directory(root, &cache.join("local-properties-backups"), "本地工具链配置备份")?;
        let backup = backups.join(format!("{:x}.properties", Sha256::digest(original)));
        match fs::symlink_metadata(&backup) {
            Ok(metadata) if !metadata.file_type().is_symlink() && metadata.is_file()
                && fs::read(&backup).is_ok_and(|bytes| bytes == *original) => {},
            Ok(_) => return Err(failure("本地工具链原配置备份不匹配，已保留原文件".into())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => storage::write_atomic(&backup, original)?,
            Err(error) => return Err(failure(error.to_string())),
        }
    }
    read_local_properties(root)?;
    let unchanged = match fs::read(&path) {
        Ok(bytes) => original.as_ref() == Some(&bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => original.is_none(),
        Err(error) => return Err(failure(error.to_string())),
    };
    if !unchanged { return Err(failure("local.properties 在准备期间被外部修改，已保留双方内容".into())); }
    storage::write_atomic(&path, &updated)?;
    if read_local_properties(root)? != expected { return Err(failure("本地工具链配置回读不一致，原配置备份已保留".into())); }
    Ok(())
}

pub(super) fn discover_android_sdk(
    root: &Path,
    properties: &HashMap<String, String>,
) -> Result<PathBuf, CommandError> {
    if let Some(value) = env::var_os("ANDROID_SDK_ROOT").or_else(|| env::var_os("ANDROID_HOME")) {
        return validate_android_sdk(PathBuf::from(value));
    }
    if let Some(value) = properties.get("sdk.dir") {
        return validate_android_sdk(resolve_configured_path(root, value));
    }

    let mut candidates = Vec::new();
    if let Some(parent) = root.parent() {
        candidates.push(parent.join("env_base/android-sdk"));
    }
    if let Some(local_app_data) = env::var_os("LOCALAPPDATA") {
        candidates.push(PathBuf::from(local_app_data).join("Android/Sdk"));
    }
    for candidate in candidates {
        if let Ok(sdk) = validate_android_sdk(candidate) {
            return Ok(sdk);
        }
    }
    Err(CommandError::new(
        "MISSING_ANDROID_SDK",
        "未找到包含平台、Build Tools、CMake 和 platform-tools 的 SDK；请配置 ANDROID_SDK_ROOT、ANDROID_HOME 或本地环境包",
        false,
    ))
}

pub(super) fn validate_android_sdk(path: PathBuf) -> Result<PathBuf, CommandError> {
    let canonical = canonical_toolchain_directory(path, "MISSING_ANDROID_SDK", "Android SDK")?;
    let executable = |name: &str| if cfg!(windows) { format!("{name}.exe") } else { name.to_owned() };
    for (group, marker) in [
        ("platforms", "android.jar".to_owned()),
        ("build-tools", executable("aapt")),
        ("cmake", format!("bin/{}", executable("cmake"))),
    ] {
        let available = fs::read_dir(canonical.join(group)).ok().is_some_and(|entries| {
            entries.filter_map(Result::ok).any(|entry| {
                entry.file_type().is_ok_and(|kind| kind.is_dir() && !kind.is_symlink())
                    && entry.path().join(&marker).is_file()
            })
        });
        if !available {
            return Err(CommandError::new(
                "MISSING_ANDROID_SDK_COMPONENT",
                format!("Android SDK 缺少可用组件 {group}/{marker}"),
                false,
            ));
        }
    }
    if !canonical.join("platform-tools").join(executable("adb")).is_file() {
        return Err(CommandError::new("MISSING_ANDROID_SDK_COMPONENT", "Android SDK 缺少 platform-tools/adb", false));
    }
    Ok(canonical)
}

pub(super) fn discover_android_ndk(
    root: &Path,
    sdk: &Path,
    properties: &HashMap<String, String>,
) -> Result<PathBuf, CommandError> {
    if let Some(value) = env::var_os("ANDROID_NDK_HOME").or_else(|| env::var_os("ANDROID_NDK_ROOT"))
    {
        return validate_android_ndk(PathBuf::from(value));
    }
    if let Some(value) = properties.get("ndk.dir") {
        return validate_android_ndk(resolve_configured_path(root, value));
    }
    if let Some(value) = properties.get(MANAGED_NDK_DIRECTORY) {
        let candidate = resolve_configured_path(root, value);
        if candidate.exists() { return validate_android_ndk(candidate); }
    }
    validate_android_ndk(sdk.join("ndk/android-ndk-r16b")).map_err(|_| {
        CommandError::new(
            "MISSING_ANDROID_NDK",
            "未找到 WC2 兼容的 Android NDK r16b；请配置 ANDROID_NDK_HOME、ANDROID_NDK_ROOT 或 local.properties",
            false,
        )
    })
}

pub(super) fn validate_android_ndk(path: PathBuf) -> Result<PathBuf, CommandError> {
    let canonical = canonical_toolchain_directory(path, "MISSING_ANDROID_NDK", "Android NDK")?;
    if !canonical.join("source.properties").is_file()
        || !canonical
            .join("build/cmake/android.toolchain.cmake")
            .is_file()
    {
        return Err(CommandError::new(
            "MISSING_ANDROID_NDK_COMPONENT",
            "Android NDK 缺少 source.properties 或 CMake toolchain",
            false,
        ));
    }
    Ok(canonical)
}

pub(super) fn discover_java_home(root: &Path) -> Result<Option<PathBuf>, CommandError> {
    if let Some(value) = env::var_os("JAVA_HOME") {
        return validate_java_home(PathBuf::from(value)).map(Some);
    }
    let Some(parent) = root.parent() else {
        return Ok(None);
    };
    match validate_java_home(parent.join("env_base/jdk")) {
        Ok(path) => Ok(Some(path)),
        Err(_) => Ok(None),
    }
}

pub(super) fn validate_java_home(path: PathBuf) -> Result<PathBuf, CommandError> {
    let canonical = canonical_toolchain_directory(path, "MISSING_JAVA_HOME", "JDK")?;
    let javac = if cfg!(windows) { "bin/javac.exe" } else { "bin/javac" };
    if !canonical.join(java_executable()).is_file() || !canonical.join(javac).is_file() {
        return Err(CommandError::new(
            "MISSING_JAVA_HOME",
            "JDK 缺少 java 或 javac 可执行文件，不能使用仅含 JRE 的目录",
            false,
        ));
    }
    Ok(canonical)
}

pub(super) fn discover_gradle_user_home(root: &Path) -> Result<Option<PathBuf>, CommandError> {
    if let Some(value) = env::var_os("GRADLE_USER_HOME") {
        return canonical_toolchain_directory(
            PathBuf::from(value),
            "INVALID_GRADLE_USER_HOME",
            "Gradle 用户目录",
        )
        .map(Some);
    }
    for candidate in [root.join(".gradle-user-home"), root.join(".gradle-user")] {
        if candidate.is_dir() {
            return canonical_toolchain_directory(
                candidate,
                "INVALID_GRADLE_USER_HOME",
                "Gradle 用户目录",
            )
            .map(Some);
        }
    }
    Ok(None)
}

pub(super) fn canonical_toolchain_directory(
    path: PathBuf,
    code: &str,
    label: &str,
) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| CommandError::new(code, format!("无法读取 {label}：{error}"), false))?;
    let canonical = fs::canonicalize(&path)
        .map_err(|error| CommandError::new(code, format!("无法规范化 {label}：{error}"), false))?;
    let mut is_link = metadata.file_type().is_symlink();
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        is_link |= metadata.file_attributes() & 0x400 != 0;
    }
    let managed_alias = is_link
        && normalize_gradle_path(&path)? == tool_path(&canonical)?;
    if !canonical.is_dir() || (is_link && !managed_alias) {
        return Err(CommandError::new(
            code,
            format!("{label} 必须是非符号链接目录"),
            false,
        ));
    }
    Ok(canonical)
}

pub(super) fn resolve_configured_path(root: &Path, value: &str) -> PathBuf {
    let path = PathBuf::from(value);
    if path.is_absolute() {
        path
    } else {
        root.join(path)
    }
}

#[cfg(windows)]
pub(super) fn java_executable() -> &'static str {
    "bin/java.exe"
}

#[cfg(not(windows))]
pub(super) fn java_executable() -> &'static str {
    "bin/java"
}

