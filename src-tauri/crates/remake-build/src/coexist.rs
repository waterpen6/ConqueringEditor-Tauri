use super::*;

#[cfg(test)]
#[path = "coexist_tests.rs"]
mod tests;

pub(super) fn prepare_toolchain_init_script(
    project_root: &Path,
    environment: &BTreeMap<String, PathBuf>,
    variant: BuildVariant,
) -> Result<PathBuf, CommandError> {
    let cache_root = ensure_project_owned_directory(
        project_root,
        &project_root.join(".conquering-editor-build"),
        "编辑器构建缓存目录",
    )?;
    let ndk_home = environment.get("ANDROID_NDK_HOME").ok_or_else(|| {
        CommandError::new(
            "BUILD_ENVIRONMENT_INCOMPLETE",
            "构建环境缺少 Android NDK 路径",
            false,
        )
    })?;
    let stable_ids_path = (variant == BuildVariant::Simulation)
        .then(|| prepare_suffixed_stable_ids(project_root, &cache_root, ".simulation"))
        .transpose()?
        .map(|(_, path)| path);
    let init_script = cache_root.join(format!("toolchain-{}.gradle", variant.request_name()));
    let content = create_toolchain_init_script(ndk_home, stable_ids_path.as_deref())?;
    write_generated_text(&cache_root, &init_script, &content)?;
    Ok(init_script)
}

pub(super) fn create_toolchain_init_script(
    ndk_home: &Path,
    stable_ids_path: Option<&Path>,
) -> Result<String, CommandError> {
    let ndk_selection = create_ndk_selection_script(ndk_home, false)?;
    let ndk_home = quote_groovy_path(ndk_home)?;
    let mut lines = vec![
        ndk_selection,
        "gradle.beforeProject({ project ->".to_owned(),
        "    project.pluginManager.withPlugin('com.android.application') {".to_owned(),
        format!("        project.android.ndkPath = {ndk_home}"),
        "    }".to_owned(),
        "    project.afterEvaluate {".to_owned(),
        "        if (project.plugins.hasPlugin('com.android.application')) {".to_owned(),
        "            project.android.ndkPath = conquestResolveNdk(project)".to_owned(),
        "        }".to_owned(),
        "    }".to_owned(),
    ];
    if let Some(stable_ids_path) = stable_ids_path {
        let stable_ids_path = quote_groovy_path(stable_ids_path)?;
        lines.extend([
            "    project.afterEvaluate {".to_owned(),
            "        if (project.plugins.hasPlugin('com.android.application')) {".to_owned(),
            "            def conquestStableParameters = project.android.aaptOptions.additionalParameters".to_owned(),
            "            for (int index = conquestStableParameters.size() - 1; index >= 0; index--) {".to_owned(),
            "                def parameter = String.valueOf(conquestStableParameters[index])".to_owned(),
            "                if (parameter == '--stable-ids') {".to_owned(),
            "                    if (index + 1 < conquestStableParameters.size()) {".to_owned(),
            "                        conquestStableParameters.remove(index + 1)".to_owned(),
            "                    }".to_owned(),
            "                    conquestStableParameters.remove(index)".to_owned(),
            "                } else if (parameter.startsWith('--stable-ids=')) {".to_owned(),
            "                    conquestStableParameters.remove(index)".to_owned(),
            "                }".to_owned(),
            "            }".to_owned(),
            "            conquestStableParameters.add('--stable-ids')".to_owned(),
            format!("            conquestStableParameters.add({stable_ids_path})"),
            "        }".to_owned(),
            "    }".to_owned(),
        ]);
    }
    lines.push("})".to_owned());
    Ok(lines.join("\r\n") + "\r\n")
}

pub(super) fn prepare_coexist_build(
    project_root: &Path,
    environment: &mut BTreeMap<String, PathBuf>,
    target_abi: BuildTargetAbi,
) -> Result<CoexistBuildContext, CommandError> {
    if !environment.contains_key("GRADLE_USER_HOME") {
        let gradle_user_home = ensure_project_owned_directory(
            project_root,
            &project_root.join(".gradle-user-home"),
            "Gradle 用户缓存目录",
        )?;
        environment.insert("GRADLE_USER_HOME".into(), gradle_user_home);
    }

    let release = mod_release::prepare(project_root, environment)?;
    let application_id_suffix = release.suffix().to_owned();
    let version_code = release.version_code;
    let cache_key = coexist_cache_key(
        project_root,
        environment,
        &application_id_suffix,
        target_abi,
    )?;
    let cache_container = ensure_project_owned_directory(
        project_root,
        &project_root.join(".conquering-editor-build"),
        "编辑器构建缓存目录",
    )?;
    let cache_root = ensure_project_owned_directory(
        project_root,
        &cache_container.join(format!("cache-{cache_key}")),
        "并存构建缓存目录",
    )?;
    let cache_reused = existing_regular_directory(&cache_root.join("_app"))?;
    let (application_id, stable_ids_path) = prepare_suffixed_stable_ids(
        project_root,
        &cache_root,
        &application_id_suffix,
    )?;
    let artifact_root = ensure_project_owned_directory(
        project_root,
        &cache_container.join(format!("job-{}", uuid::Uuid::new_v4())),
        "本次 APK 输出目录",
    )?;
    let init_script = cache_root.join("build-dir.gradle");
    let mut init_script_content = create_coexist_init_script(
        &cache_root,
        &stable_ids_path,
        &application_id_suffix,
        environment
            .get("ANDROID_NDK_HOME")
            .ok_or_else(|| CommandError::new(
                "BUILD_ENVIRONMENT_INCOMPLETE",
                "并存构建缺少 Android NDK 路径",
                false,
            ))?,
    )?;
    init_script_content.push_str(&release.init_script(project_root)?);
    init_script_content.push_str(include_str!("incremental-package.gradle"));
    init_script_content.push_str(&apk_assets::init_script(&cache_root)?);
    write_generated_text(&cache_root, &init_script, &init_script_content)?;

    Ok(CoexistBuildContext {
        application_id,
        application_id_suffix,
        version_code,
        cache_root,
        artifact_root,
        cache_reused,
        init_script,
        release,
    })
}

pub(super) fn coexist_cache_key(
    project_root: &Path,
    environment: &BTreeMap<String, PathBuf>,
    application_id_suffix: &str,
    target_abi: BuildTargetAbi,
) -> Result<String, CommandError> {
    const FINGERPRINT_FILES: &[&str] = &[
        "settings.gradle",
        "app/build.gradle",
        "gradle/wrapper/gradle-wrapper.properties",
        "ids-coexist.txt",
    ];

    let mut hasher = Sha256::new();
    hasher.update(BUILD_CACHE_SCHEMA.as_bytes());
    
    hasher.update([0]);
    hasher.update(normalize_gradle_path(project_root)?.to_lowercase().as_bytes());
    let project_tool_path = tool_path(project_root)?;
    if project_tool_path != normalize_gradle_path(project_root)? {
        
        hasher.update(b"\0tool-paths-v1\0");
        hasher.update(project_tool_path.to_lowercase().as_bytes());
    }
    hasher.update([0]);
    hasher.update(application_id_suffix.as_bytes());
    hasher.update([0]);
    hasher.update(target_abi.request_name().as_bytes());
    for (name, path) in environment {
        hasher.update([0]);
        hasher.update(name.as_bytes());
        hasher.update(*b"=");
        hasher.update(normalize_gradle_path(path)?.to_lowercase().as_bytes());
        let alias = tool_path(path)?;
        if alias != normalize_gradle_path(path)? {
            hasher.update(b"\0tool-paths-v1\0");
            hasher.update(alias.to_lowercase().as_bytes());
        }
    }
    for relative_path in FINGERPRINT_FILES {
        let path = canonical_project_file(project_root, relative_path, "构建指纹文件")?;
        let metadata = fs::metadata(&path).map_err(|error| {
            CommandError::new(
                "INVALID_REMAKE_PROJECT",
                format!("无法读取构建指纹文件 {relative_path}：{error}"),
                false,
            )
        })?;
        if metadata.len() > 16 * 1024 * 1024 {
            return Err(CommandError::new(
                "BUILD_FINGERPRINT_FILE_TOO_LARGE",
                format!("构建指纹文件超过 16 MiB：{relative_path}"),
                false,
            ));
        }
        let bytes = fs::read(&path).map_err(|error| {
            CommandError::new(
                "INVALID_REMAKE_PROJECT",
                format!("无法读取构建指纹文件 {relative_path}：{error}"),
                false,
            )
        })?;
        hasher.update([0]);
        hasher.update(relative_path.as_bytes());
        hasher.update([0]);
        hasher.update(&bytes);
    }
    let digest = format!("{:x}", hasher.finalize());
    Ok(digest[..16].to_owned())
}

pub(super) fn prepare_suffixed_stable_ids(
    project_root: &Path,
    cache_root: &Path,
    application_id_suffix: &str,
) -> Result<(String, PathBuf), CommandError> {
    let source_path = canonical_project_file(
        project_root,
        "ids-coexist.txt",
        "并存构建稳定资源 ID 文件",
    )?;
    let metadata = fs::metadata(&source_path).map_err(|error| {
        CommandError::new(
            "COEXIST_STABLE_IDS_INVALID",
            format!("无法读取 ids-coexist.txt：{error}"),
            false,
        )
    })?;
    if metadata.len() == 0 || metadata.len() > MAX_STABLE_IDS_BYTES {
        return Err(CommandError::new(
            "COEXIST_STABLE_IDS_INVALID",
            "ids-coexist.txt 必须非空且不能超过 4 MiB",
            false,
        ));
    }
    let source = fs::read_to_string(&source_path).map_err(|error| {
        CommandError::new(
            "COEXIST_STABLE_IDS_INVALID",
            format!("ids-coexist.txt 必须是 UTF-8 文本：{error}"),
            false,
        )
    })?;
    let mut source_package = None::<String>;
    let mut resources = Vec::new();
    for (index, raw_line) in source.lines().enumerate() {
        let line = raw_line.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        if resources.len() == MAX_STABLE_IDS_ENTRIES {
            return Err(CommandError::new(
                "COEXIST_STABLE_IDS_LIMIT_EXCEEDED",
                format!("ids-coexist.txt 条目超过 {MAX_STABLE_IDS_ENTRIES} 个安全上限"),
                false,
            ));
        }
        let parsed = parse_stable_id_line(line).ok_or_else(|| {
            CommandError::new(
                "COEXIST_STABLE_IDS_INVALID",
                format!("ids-coexist.txt 第 {} 行格式无效", index + 1),
                false,
            )
        })?;
        match &source_package {
            Some(package) if package != parsed.0 => {
                return Err(CommandError::new(
                    "COEXIST_STABLE_IDS_INVALID",
                    "ids-coexist.txt 必须且只能声明一个共存包名",
                    false,
                ));
            }
            None => source_package = Some(parsed.0.to_owned()),
            _ => {}
        }
        resources.push((parsed.1.to_owned(), parsed.2.to_owned()));
    }
    if resources.is_empty() {
        return Err(CommandError::new(
            "COEXIST_STABLE_IDS_INVALID",
            "ids-coexist.txt 未包含任何稳定资源 ID",
            false,
        ));
    }
    let source_package = source_package.ok_or_else(|| {
        CommandError::new(
            "COEXIST_STABLE_IDS_INVALID",
            "ids-coexist.txt 未声明资源包名",
            false,
        )
    })?;
    let base_package = source_package.strip_suffix(".coexist").ok_or_else(|| {
        CommandError::new(
            "COEXIST_STABLE_IDS_INVALID",
            "ids-coexist.txt 的包名必须以 .coexist 结尾",
            false,
        )
    })?;
    let application_id = format!("{base_package}{application_id_suffix}");
    let rewritten = resources
        .iter()
        .map(|(resource, value)| format!("{application_id}:{resource} = {value}"))
        .collect::<Vec<_>>()
        .join("\r\n")
        + "\r\n";
    let target_path = cache_root.join(format!(
        "ids-{}.txt",
        application_id_suffix.trim_start_matches('.')
    ));
    write_generated_text(cache_root, &target_path, &rewritten)?;
    Ok((application_id, target_path))
}

pub(super) fn parse_stable_id_line(line: &str) -> Option<(&str, &str, &str)> {
    let (package, remainder) = line.split_once(':')?;
    let (resource, value) = remainder.split_once('=')?;
    let resource = resource.trim();
    let value = value.trim();
    let (resource_type, resource_name) = resource.split_once('/')?;
    if remainder.matches('=').count() != 1
        || resource.matches('/').count() != 1
        || !valid_java_package(package)
        || !valid_resource_type(resource_type)
        || resource_name.is_empty()
        || !resource_name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.'))
    {
        return None;
    }
    let hex = value.strip_prefix("0x")?;
    if hex.len() != 8 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some((package, resource, value))
}

pub(super) fn valid_java_package(value: &str) -> bool {
    value.split('.').all(|segment| {
        let mut bytes = segment.bytes();
        bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic())
            && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    })
}

pub(super) fn valid_resource_type(value: &str) -> bool {
    let mut bytes = value.bytes();
    bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic())
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

pub(super) fn create_coexist_init_script(
    cache_root: &Path,
    stable_ids_path: &Path,
    application_id_suffix: &str,
    ndk_home: &Path,
) -> Result<String, CommandError> {
    let ndk_selection = create_ndk_selection_script(ndk_home, true)?;
    let cache_root = quote_groovy_path(cache_root)?;
    let stable_ids_path = quote_groovy_path(stable_ids_path)?;
    let ndk_home = quote_groovy_path(ndk_home)?;
    let suffix = quote_groovy_value(application_id_suffix)?;
    let lines = [
        ndk_selection,
        "gradle.beforeProject({ project ->".to_owned(),
        format!("    def conquestBuildRoot = new File({cache_root})"),
        "    def conquestProjectPath = project.path == ':' ? '_root' : project.path.replace(':', '_')".to_owned(),
        "    conquestProjectPath = conquestProjectPath.replaceAll('[^A-Za-z0-9_.-]', '_')".to_owned(),
        "    project.buildDir = new File(conquestBuildRoot, conquestProjectPath)".to_owned(),
        "    project.afterEvaluate {".to_owned(),
        "        if (project.plugins.hasPlugin('com.android.application')) {".to_owned(),
        "            project.android.ndkPath = conquestResolveNdk(project)".to_owned(),
        "            def conquestCoexistBuildTypes = ['debug', 'slimDebug', 'coexist', 'slimCoexist'].collect { name -> project.android.buildTypes.findByName(name) }.findAll { it != null }".to_owned(),
        "            if (conquestCoexistBuildTypes.isEmpty()) {".to_owned(),
        "                throw new GradleException('项目缺少 coexist 构建变体')".to_owned(),
        "            }".to_owned(),
        format!("            conquestCoexistBuildTypes.each {{ buildType -> buildType.applicationIdSuffix = {suffix} }}"),
        "            def conquestAaptParameters = project.android.aaptOptions.additionalParameters".to_owned(),
        "            for (int index = conquestAaptParameters.size() - 1; index >= 0; index--) {".to_owned(),
        "                def parameter = String.valueOf(conquestAaptParameters[index])".to_owned(),
        "                if (parameter == '--stable-ids') {".to_owned(),
        "                    if (index + 1 < conquestAaptParameters.size()) {".to_owned(),
        "                        conquestAaptParameters.remove(index + 1)".to_owned(),
        "                    }".to_owned(),
        "                    conquestAaptParameters.remove(index)".to_owned(),
        "                } else if (parameter.startsWith('--stable-ids=')) {".to_owned(),
        "                    conquestAaptParameters.remove(index)".to_owned(),
        "                }".to_owned(),
        "            }".to_owned(),
        "            conquestAaptParameters.add('--stable-ids')".to_owned(),
        format!("            conquestAaptParameters.add({stable_ids_path})"),
        "        }".to_owned(),
        "    }".to_owned(),
        "    project.pluginManager.withPlugin('com.android.application') {".to_owned(),
        format!("        project.android.ndkPath = {ndk_home}"),
        "        def conquestVersionCode = project.findProperty('conqueringVersionCode')?.toString()".to_owned(),
        "        if (conquestVersionCode == null || !(conquestVersionCode ==~ /[0-9]{1,10}/) || conquestVersionCode.toLong() < 1L || conquestVersionCode.toLong() > 2100000000L) {".to_owned(),
        "            throw new GradleException('Missing or invalid reserved MOD version code')".to_owned(),
        "        }".to_owned(),
        
        
        "        def conquestAssetTasks = ['debug', 'slimDebug', 'coexist', 'slimCoexist'].collectMany { name -> ['merge' + name.capitalize() + 'Assets', 'compress' + name.capitalize() + 'Assets'] }".to_owned(),
        "        project.tasks.matching { task -> conquestAssetTasks.contains(task.name) }.configureEach { task ->".to_owned(),
        "            task.outputs.doNotCacheIf('Large map assets retain local incremental outputs') { true }".to_owned(),
        "        }".to_owned(),
        "        project.android.applicationVariants.all { variant ->".to_owned(),
        "            if (variant.buildType.name in ['debug', 'slimDebug', 'coexist', 'slimCoexist']) {".to_owned(),
        "                variant.packageApplicationProvider.configure { packageTask ->".to_owned(),
        "                    packageTask.outputDirectory.set(new File(conquestBuildRoot, conquestProjectPath + '/outputs/apk/' + variant.dirName))".to_owned(),
        "                }".to_owned(),
        "                variant.outputs.all { output ->".to_owned(),
        "                    output.versionCodeOverride = conquestVersionCode.toInteger()".to_owned(),
        "                }".to_owned(),
        "            }".to_owned(),
        "        }".to_owned(),
        "    }".to_owned(),
        "})".to_owned(),
    ];
    Ok(lines.join("\r\n") + "\r\n")
}

pub(super) fn quote_groovy_path(path: &Path) -> Result<String, CommandError> {
    quote_groovy_value(&tool_path(path)?)
}

fn create_ndk_selection_script(ndk_home: &Path, allow_download: bool) -> Result<String, CommandError> {
    Ok(include_str!("ndk-selection.gradle")
        .replace("__CONQUERING_ALLOW_NDK_DOWNLOAD__", if allow_download { "true" } else { "false" })
        .replace("__CONQUERING_SELECTED_NDK__", &quote_groovy_path(ndk_home)?))
}

pub(super) fn quote_groovy_value(value: &str) -> Result<String, CommandError> {
    if value.contains('\r') || value.contains('\n') {
        return Err(CommandError::new(
            "UNSAFE_BUILD_ARGUMENT",
            "Gradle 生成参数包含换行符",
            false,
        ));
    }
    Ok(format!("'{}'", value.replace('\\', "/").replace('\'', "\\'")))
}

pub(super) fn normalize_gradle_path(path: &Path) -> Result<String, CommandError> {
    let raw = path.to_string_lossy();
    let portable = if let Some(value) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{value}")
    } else if let Some(value) = raw.strip_prefix(r"\\?\") {
        value.to_owned()
    } else {
        raw.into_owned()
    };
    let value = portable.replace('\\', "/");
    if value.contains('\r') || value.contains('\n') {
        return Err(CommandError::new(
            "UNSAFE_BUILD_ARGUMENT",
            "构建路径包含换行符",
            false,
        ));
    }
    Ok(value)
}

pub(super) fn ensure_project_owned_directory(
    project_root: &Path,
    path: &Path,
    label: &str,
) -> Result<PathBuf, CommandError> {
    fs::create_dir_all(path).map_err(|error| {
        CommandError::new(
            "BUILD_CACHE_PREPARE_FAILED",
            format!("无法创建{label}：{error}"),
            true,
        )
    })?;
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        CommandError::new(
            "BUILD_CACHE_PREPARE_FAILED",
            format!("无法读取{label}：{error}"),
            false,
        )
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(CommandError::new(
            "UNSAFE_BUILD_CACHE",
            format!("{label}必须是非符号链接目录"),
            false,
        ));
    }
    let canonical = fs::canonicalize(path).map_err(|error| {
        CommandError::new(
            "BUILD_CACHE_PREPARE_FAILED",
            format!("无法规范化{label}：{error}"),
            false,
        )
    })?;
    if !canonical.starts_with(project_root) || canonical == project_root {
        return Err(CommandError::new(
            "UNSAFE_BUILD_CACHE",
            format!("{label}越过 WC2 工程目录"),
            false,
        ));
    }
    Ok(canonical)
}

pub(super) fn existing_regular_directory(path: &Path) -> Result<bool, CommandError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => Err(
            CommandError::new(
                "UNSAFE_BUILD_CACHE",
                "并存构建缓存的 app 输出位置不是普通目录",
                false,
            ),
        ),
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(CommandError::new(
            "BUILD_CACHE_PREPARE_FAILED",
            format!("无法检查并存构建缓存：{error}"),
            true,
        )),
    }
}

pub(super) fn write_generated_text(root: &Path, path: &Path, content: &str) -> Result<(), CommandError> {
    if path.parent() != Some(root) {
        return Err(CommandError::new(
            "UNSAFE_BUILD_CACHE",
            "生成的构建文件必须直接位于当前缓存目录",
            false,
        ));
    }
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            return Err(CommandError::new(
                "UNSAFE_BUILD_CACHE",
                "生成的构建文件目标不是普通文件",
                false,
            ));
        }
        Ok(metadata) if metadata.len() <= 8 * 1024 * 1024 => {
            if fs::read(path).is_ok_and(|current| current == content.as_bytes()) {
                return Ok(());
            }
        }
        Ok(_) => {
            return Err(CommandError::new(
                "UNSAFE_BUILD_CACHE",
                "生成的构建文件超过 8 MiB 安全上限",
                false,
            ));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(CommandError::new(
                "BUILD_CACHE_PREPARE_FAILED",
                format!("无法检查生成的构建文件：{error}"),
                true,
            ));
        }
    }
    fs::write(path, content.as_bytes()).map_err(|error| {
        CommandError::new(
            "BUILD_CACHE_PREPARE_FAILED",
            format!("无法写入生成的构建文件：{error}"),
            true,
        )
    })
}
