use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    str,
};

use domain::{
    ApplicationBuildIdentityFileContract, CanonicalAppBuildIdentityProject, CommandError,
};
use quick_xml::{events::Event, Reader};
use sha2::{Digest, Sha256};

pub const APP_BUILD_IDENTITY_FILES: [&str; 2] = ["src/main/AndroidManifest.xml", "build.gradle"];
pub const APP_BUILD_IDENTITY_IMPORT_ID: &str = "project-app-build-identity";
pub const APP_BUILD_IDENTITY_FORMAT: &str = "app-build-identity-v1";

const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_PACKAGE_LENGTH: usize = 255;
const MAX_VERSION_NAME_LENGTH: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppBuildIdentityStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppBuildIdentityInspection {
    pub project: CanonicalAppBuildIdentityProject,
    pub files: BTreeMap<String, ApplicationBuildIdentityFileContract>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedAppBuildIdentity {
    pub files: Vec<AppBuildIdentityStateFile>,
    pub inspection: AppBuildIdentityInspection,
}

#[derive(Debug, Clone, Copy)]
struct GradleFields {
    application_id: (usize, usize),
    version_code: (usize, usize),
    version_name: (usize, usize),
    coexist_suffix: Option<(usize, usize)>,
}

#[derive(Debug, Clone)]
struct ManifestFields {
    package: (usize, usize),
    version_code: (usize, usize),
    version_name: (usize, usize),
    platform_version_code: Option<(usize, usize)>,
    platform_version_name: Option<(usize, usize)>,
}

pub fn inspect_app_build_identity(root: &Path) -> Result<AppBuildIdentityInspection, CommandError> {
    let root = canonical_directory(root, "应用构建身份根目录")?;
    let manifest = read_optional_file(
        &root.join(APP_BUILD_IDENTITY_FILES[0]),
        "AndroidManifest.xml",
    )?;
    let gradle = read_optional_file(&root.join(APP_BUILD_IDENTITY_FILES[1]), "build.gradle")?;
    inspect_parts(manifest.as_deref(), gradle.as_deref())
}

fn inspect_parts(
    manifest: Option<&[u8]>,
    gradle: Option<&[u8]>,
) -> Result<AppBuildIdentityInspection, CommandError> {
    let mut files = BTreeMap::new();
    let mut project = empty_project();

    let Some(manifest) = manifest else {
        if gradle.is_none() {
            return Ok(AppBuildIdentityInspection { project, files });
        }
        project.initialized = true;
        project.conflicts.push("manifest.missing".into());
        if let Some(bytes) = gradle {
            files.insert(
                APP_BUILD_IDENTITY_FILES[1].into(),
                file_contract(APP_BUILD_IDENTITY_FILES[1], bytes),
            );
        }
        return Ok(AppBuildIdentityInspection { project, files });
    };
    project.initialized = true;
    files.insert(
        APP_BUILD_IDENTITY_FILES[0].into(),
        file_contract(APP_BUILD_IDENTITY_FILES[0], manifest),
    );
    let Some(gradle) = gradle else {
        project.conflicts.push("gradle.missing".into());
        return Ok(AppBuildIdentityInspection { project, files });
    };
    files.insert(
        APP_BUILD_IDENTITY_FILES[1].into(),
        file_contract(APP_BUILD_IDENTITY_FILES[1], gradle),
    );

    let manifest_fields = match parse_manifest(manifest) {
        Ok(fields) => fields,
        Err(error) => {
            project.conflicts.push("manifest.invalid".into());
            return Err(error);
        }
    };
    let gradle_fields = match parse_gradle(gradle) {
        Ok(fields) => fields,
        Err(error) => {
            project.conflicts.push("gradle.invalid".into());
            return Err(error);
        }
    };
    let manifest_text =
        str::from_utf8(manifest).map_err(|_| invalid("AndroidManifest.xml 必须是 UTF-8 文本"))?;
    let gradle_text =
        str::from_utf8(gradle).map_err(|_| invalid("app/build.gradle 必须是 UTF-8 文本"))?;
    let manifest_package = extract_range(manifest_text, manifest_fields.package);
    let manifest_version_code = parse_version_code(
        extract_range(manifest_text, manifest_fields.version_code),
        "Manifest versionCode",
    )?;
    let manifest_version_name =
        extract_range(manifest_text, manifest_fields.version_name).to_owned();
    let gradle_application_id = extract_range(gradle_text, gradle_fields.application_id).to_owned();
    let gradle_version_code = parse_version_code(
        extract_range(gradle_text, gradle_fields.version_code),
        "Gradle versionCode",
    )?;
    let gradle_version_name = extract_range(gradle_text, gradle_fields.version_name).to_owned();
    let coexist_application_id = gradle_fields.coexist_suffix.map(|range| {
        format!(
            "{}{}",
            gradle_application_id,
            extract_range(gradle_text, range)
        )
    });

    project.manifest_package_name = manifest_package.to_owned();
    project.manifest_version_code = manifest_version_code;
    project.manifest_version_name = manifest_version_name.clone();
    project.gradle_application_id = gradle_application_id.clone();
    project.gradle_version_code = gradle_version_code;
    project.gradle_version_name = gradle_version_name.clone();
    project.package_name = gradle_application_id;
    project.version_code = gradle_version_code;
    project.version_name = gradle_version_name;
    project.coexist_application_id = coexist_application_id;
    project.complete = true;
    if project.manifest_package_name != project.gradle_application_id {
        project.conflicts.push("packageName".into());
    }
    if project.manifest_version_code != project.gradle_version_code {
        project.conflicts.push("versionCode".into());
    }
    if project.manifest_version_name != project.gradle_version_name {
        project.conflicts.push("versionName".into());
    }
    project.synchronized = project.conflicts.is_empty();
    Ok(AppBuildIdentityInspection { project, files })
}

pub fn read_app_build_identity_files(
    root: &Path,
    inspection: &AppBuildIdentityInspection,
) -> Result<Vec<AppBuildIdentityStateFile>, CommandError> {
    let mut files = Vec::with_capacity(inspection.files.len());
    for relative_path in inspection.files.keys() {
        let bytes = read_required_file(&root.join(relative_path), relative_path)?;
        let expected = inspection
            .files
            .get(relative_path)
            .expect("冻结文件键来自同一 map");
        verify_contract(expected, &bytes, relative_path)?;
        files.push(AppBuildIdentityStateFile {
            relative_path: relative_path.clone(),
            bytes,
        });
    }
    Ok(files)
}

pub fn generate_app_build_identity_update(
    root: &Path,
    inspection: &AppBuildIdentityInspection,
    package_name: &str,
    version_code: u32,
    version_name: &str,
) -> Result<GeneratedAppBuildIdentity, CommandError> {
    if !inspection.project.complete || inspection.files.len() != APP_BUILD_IDENTITY_FILES.len() {
        return Err(working_copy_error(
            "Manifest 与 Gradle 文件库存不完整，不能生成构建身份更新",
        ));
    }
    validate_package_name(package_name)?;
    validate_version_name(version_name)?;
    if version_code == 0 {
        return Err(invalid("versionCode 必须大于 0").field("versionCode"));
    }
    let states = read_app_build_identity_files(root, inspection)?;
    let manifest = states
        .iter()
        .find(|state| state.relative_path == APP_BUILD_IDENTITY_FILES[0])
        .expect("固定 Manifest 文件已读取");
    let gradle = states
        .iter()
        .find(|state| state.relative_path == APP_BUILD_IDENTITY_FILES[1])
        .expect("固定 Gradle 文件已读取");
    let manifest_bytes =
        rewrite_manifest(&manifest.bytes, package_name, version_code, version_name)?;
    let gradle_bytes = rewrite_gradle(&gradle.bytes, package_name, version_code, version_name)?;
    let generated_files = vec![
        AppBuildIdentityStateFile {
            relative_path: APP_BUILD_IDENTITY_FILES[0].into(),
            bytes: manifest_bytes,
        },
        AppBuildIdentityStateFile {
            relative_path: APP_BUILD_IDENTITY_FILES[1].into(),
            bytes: gradle_bytes,
        },
    ];
    let generated = inspect_parts(
        Some(&generated_files[0].bytes),
        Some(&generated_files[1].bytes),
    )?;
    if !generated.project.complete || !generated.project.synchronized {
        return Err(working_copy_error(
            "生成的 Manifest 与 Gradle 构建身份未能形成一致投影",
        ));
    }
    Ok(GeneratedAppBuildIdentity {
        files: generated_files,
        inspection: generated,
    })
}

pub fn runtime_build_contract(relative_path: &str, bytes: &[u8]) -> Result<Vec<String>, CommandError> {
    let normalized = match relative_path {
        "app/build.gradle" => rewrite_gradle(bytes, "com.conquering.contract", 1, "1")?,
        "app/src/main/AndroidManifest.xml" => rewrite_manifest(bytes, "com.conquering.contract", 1, "1")?,
        _ => bytes.to_vec(),
    };
    if relative_path.ends_with(".xml") {
        let mut reader = Reader::from_reader(normalized.as_slice());
        let mut tokens = Vec::new();
        loop {
            match reader.read_event() {
                Ok(Event::Start(event) | Event::Empty(event)) => {
                    let empty = normalized.get(reader.buffer_position().saturating_sub(2) as usize) == Some(&b'/');
                    let name = String::from_utf8_lossy(event.name().as_ref()).into_owned();
                    tokens.push(format!("<{name}>"));
                    let mut attributes = BTreeMap::new();
                    for attribute in event.attributes().with_checks(true) {
                        let attribute = attribute.map_err(|_| invalid("升级构建契约的 XML 属性无效"))?;
                        attributes.insert(String::from_utf8_lossy(attribute.key.as_ref()).into_owned(),
                            String::from_utf8_lossy(attribute.value.as_ref()).into_owned());
                    }
                    for (key, value) in attributes { tokens.push(key); tokens.push(value); }
                    if empty { tokens.push(format!("</{name}>")); }
                }
                Ok(Event::End(event)) => tokens.push(format!("</{}>", String::from_utf8_lossy(event.name().as_ref()))),
                Ok(Event::Text(event)) if !event.as_ref().iter().all(u8::is_ascii_whitespace) => {
                    tokens.push(String::from_utf8_lossy(event.as_ref()).into_owned());
                }
                Ok(Event::Decl(_) | Event::Comment(_) | Event::Text(_)) => {}
                Ok(Event::Eof) => break,
                _ => return Err(invalid("升级构建契约包含不支持或无效的 XML 内容")),
            }
        }
        return Ok(tokens);
    }
    let text = str::from_utf8(&normalized).map_err(|_| invalid("升级构建契约必须是 UTF-8 文本"))?;
    if relative_path.ends_with(".properties") {
        let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with(['#', '!']))
            .map(str::to_owned).collect::<Vec<_>>();
        lines.sort();
        return Ok(lines);
    }
    let mut tokens = Vec::new();
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index].is_ascii_whitespace() { index += 1; continue; }
        if bytes[index..].starts_with(b"//") {
            while index < bytes.len() && bytes[index] != b'\n' { index += 1; }
            continue;
        }
        if bytes[index..].starts_with(b"/*") {
            let end = bytes[index + 2..].windows(2).position(|pair| pair == b"*/")
                .ok_or_else(|| invalid("升级构建契约的注释未闭合"))?;
            index += end + 4;
            continue;
        }
        let start = index;
        let quote = bytes[index];
        index += 1;
        if matches!(quote, b'\'' | b'"') {
            while index < bytes.len() && bytes[index] != quote {
                if bytes[index] == b'\\' { index += 1; }
                index += 1;
            }
            if index >= bytes.len() { return Err(invalid("升级构建契约的字符串未闭合")); }
            index += 1;
        } else if quote.is_ascii_alphanumeric() || quote == b'_' {
            while index < bytes.len() && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_') { index += 1; }
        } else if !quote.is_ascii() {
            return Err(invalid("升级构建契约包含不支持的非 ASCII 标识符"));
        }
        tokens.push(text[start..index].to_owned());
    }
    
    for index in 0..tokens.len() {
        let identity = matches!(tokens[index].as_str(), "applicationIdSuffix" | "versionNameSuffix")
            || (relative_path == "settings.gradle" && index >= 2
                && tokens[index - 2] == "rootProject" && tokens[index - 1] == "." && tokens[index] == "name");
        if identity {
            let value = index + 1 + usize::from(tokens.get(index + 1).is_some_and(|token| token == "="));
            if tokens.get(value).is_some_and(|token| token.starts_with(['\'', '"'])) {
                tokens[value] = "<project-identity>".into();
            }
        }
    }
    Ok(tokens)
}

fn rewrite_manifest(
    bytes: &[u8],
    package_name: &str,
    version_code: u32,
    version_name: &str,
) -> Result<Vec<u8>, CommandError> {
    let fields = parse_manifest(bytes)?;
    let mut text = String::from_utf8(bytes.to_vec())
        .map_err(|_| invalid("AndroidManifest.xml 必须是 UTF-8 文本"))?;
    let replacements = [
        (fields.package, package_name.to_owned()),
        (fields.version_code, version_code.to_string()),
        (fields.version_name, version_name.to_owned()),
    ];
    let mut replacements = replacements.to_vec();
    if let Some(range) = fields.platform_version_code {
        replacements.push((range, version_code.to_string()));
    }
    if let Some(range) = fields.platform_version_name {
        replacements.push((range, version_name.to_owned()));
    }
    replacements.sort_by_key(|(range, _)| std::cmp::Reverse(range.0));
    for ((start, end), value) in replacements {
        text.replace_range(start..end, &value);
    }
    Ok(text.into_bytes())
}

fn rewrite_gradle(
    bytes: &[u8],
    package_name: &str,
    version_code: u32,
    version_name: &str,
) -> Result<Vec<u8>, CommandError> {
    let fields = parse_gradle(bytes)?;
    let mut text = String::from_utf8(bytes.to_vec())
        .map_err(|_| invalid("app/build.gradle 必须是 UTF-8 文本"))?;
    let replacements = [
        (fields.application_id, package_name.to_owned()),
        (fields.version_code, version_code.to_string()),
        (fields.version_name, version_name.to_owned()),
    ];
    let mut replacements = replacements.to_vec();
    replacements.sort_by_key(|(range, _)| std::cmp::Reverse(range.0));
    for ((start, end), value) in replacements {
        text.replace_range(start..end, &value);
    }
    Ok(text.into_bytes())
}

fn parse_manifest(bytes: &[u8]) -> Result<ManifestFields, CommandError> {
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(false);
    let mut buffer = Vec::new();
    let mut root_start = None;
    let mut depth = 0usize;
    let mut fields = None;
    loop {
        match reader.read_event_into(&mut buffer) {
            Ok(Event::Start(event)) => {
                let name = event.name().as_ref().to_vec();
                if name.as_slice() == b"manifest" {
                    if root_start.is_some() || depth != 0 {
                        return Err(invalid("AndroidManifest.xml 必须只有一个 manifest 根节点"));
                    }
                    let start = bytes
                        .windows(b"<manifest".len())
                        .position(|window| window == b"<manifest")
                        .ok_or_else(|| invalid("AndroidManifest.xml 缺少 manifest 根节点"))?;
                    let end = find_tag_end(bytes, start)?;
                    let mut values = BTreeMap::new();
                    for attribute in event.attributes().with_checks(true) {
                        let attribute =
                            attribute.map_err(|_| invalid("AndroidManifest.xml 属性无效"))?;
                        let key = String::from_utf8_lossy(attribute.key.as_ref()).into_owned();
                        let value = str::from_utf8(attribute.value.as_ref())
                            .map_err(|_| invalid("AndroidManifest.xml 属性值不是 UTF-8"))?
                            .to_owned();
                        values.insert(key, value);
                    }
                    let package = values
                        .get("package")
                        .cloned()
                        .ok_or_else(|| invalid("Manifest 缺少 package"))?;
                    let version_code = values
                        .get("android:versionCode")
                        .or_else(|| values.get("versionCode"))
                        .cloned()
                        .ok_or_else(|| invalid("Manifest 缺少 android:versionCode"))?;
                    let version_name = values
                        .get("android:versionName")
                        .or_else(|| values.get("versionName"))
                        .cloned()
                        .ok_or_else(|| invalid("Manifest 缺少 android:versionName"))?;
                    fields = Some((start, end, package, version_code, version_name));
                    root_start = Some(start);
                }
                depth = depth.saturating_add(1);
            }
            Ok(Event::Empty(event)) => {
                if event.name().as_ref() == b"manifest" {
                    return Err(invalid("Manifest 根节点不能使用空元素语法"));
                }
            }
            Ok(Event::End(_)) => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| invalid("AndroidManifest.xml 节点层级无效"))?
            }
            Ok(Event::Eof) => break,
            Err(error) => {
                return Err(invalid(format!(
                    "AndroidManifest.xml XML 解析失败：{error}"
                )))
            }
            _ => {}
        }
        buffer.clear();
    }
    let (root_start, root_end, package, version_code, version_name) =
        fields.ok_or_else(|| invalid("AndroidManifest.xml 缺少 manifest 根节点"))?;
    let tag = &bytes[root_start..root_end];
    let package_range = attribute_value_range(tag, root_start, &[b"package"])?;
    let version_code_range =
        attribute_value_range(tag, root_start, &[b"android:versionCode", b"versionCode"])?;
    let version_name_range =
        attribute_value_range(tag, root_start, &[b"android:versionName", b"versionName"])?;
    let platform_code =
        attribute_value_range_optional(tag, root_start, &[b"platformBuildVersionCode"]);
    let platform_name =
        attribute_value_range_optional(tag, root_start, &[b"platformBuildVersionName"]);
    let _ = (package, version_code, version_name);
    Ok(ManifestFields {
        package: package_range,
        version_code: version_code_range,
        version_name: version_name_range,
        platform_version_code: platform_code,
        platform_version_name: platform_name,
    })
}

fn parse_gradle(bytes: &[u8]) -> Result<GradleFields, CommandError> {
    let text = str::from_utf8(bytes).map_err(|_| invalid("app/build.gradle 必须是 UTF-8 文本"))?;
    let mut application_id = None;
    let mut version_code = None;
    let mut version_name = None;
    let mut application_id_suffixes = Vec::new();
    let mut coexist_suffixes = Vec::new();
    let mut offset = 0usize;
    let mut brace_depth = 0i32;
    let mut default_config_depth = None;
    let mut build_types_depth = None;
    let mut coexist_build_type_depth = None;
    let mut coexist_build_type_seen = false;
    for line in text.split_inclusive(['\n']) {
        let content = line.strip_suffix('\n').unwrap_or(line);
        let content = content.strip_suffix('\r').unwrap_or(content);
        let trimmed = content.trim_start();
        if !trimmed.starts_with("//")
            && !trimmed.starts_with('#')
            && trimmed.starts_with("defaultConfig")
            && trimmed["defaultConfig".len()..]
                .trim_start()
                .starts_with('{')
        {
            if default_config_depth.is_some() {
                return Err(invalid("app/build.gradle 包含嵌套 defaultConfig"));
            }
            default_config_depth = Some(brace_depth + 1);
        }
        if gradle_block_starts(trimmed, "buildTypes") {
            build_types_depth = Some(brace_depth + 1);
        } else if build_types_depth.is_some_and(|depth| brace_depth == depth)
            && (gradle_block_starts(trimmed, "coexist")
                || gradle_block_starts(trimmed, "slimCoexist"))
        {
            coexist_build_type_seen = true;
            coexist_build_type_depth = Some(brace_depth + 1);
        }
        if default_config_depth.is_some() {
            if let Some(range) = gradle_assignment_range(content, offset, "applicationId", true)? {
                if application_id.replace(range).is_some() {
                    return Err(invalid(
                        "app/build.gradle defaultConfig 包含多个 applicationId",
                    ));
                }
            }
            if let Some(range) = gradle_assignment_range(content, offset, "versionCode", false)? {
                if version_code.replace(range).is_some() {
                    return Err(invalid(
                        "app/build.gradle defaultConfig 包含多个 versionCode",
                    ));
                }
            }
            if let Some(range) = gradle_assignment_range(content, offset, "versionName", true)? {
                if version_name.replace(range).is_some() {
                    return Err(invalid(
                        "app/build.gradle defaultConfig 包含多个 versionName",
                    ));
                }
            }
        }
        if let Some(range) = gradle_assignment_range(content, offset, "applicationIdSuffix", true)?
        {
            application_id_suffixes.push(range);
            if coexist_build_type_depth.is_some_and(|depth| brace_depth == depth) {
                coexist_suffixes.push(range);
            }
        }
        brace_depth += brace_delta(content)?;
        if brace_depth < 0 {
            return Err(invalid("app/build.gradle 花括号层级无效"));
        }
        if default_config_depth.is_some_and(|depth| brace_depth < depth) {
            default_config_depth = None;
        }
        if coexist_build_type_depth.is_some_and(|depth| brace_depth < depth) {
            coexist_build_type_depth = None;
        }
        if build_types_depth.is_some_and(|depth| brace_depth < depth) {
            build_types_depth = None;
        }
        offset += line.len();
    }
    if brace_depth != 0 {
        return Err(invalid("app/build.gradle 花括号未闭合"));
    }
    let coexist_suffix = select_coexist_suffix(
        text,
        &coexist_suffixes,
        &application_id_suffixes,
        coexist_build_type_seen,
    )?;
    Ok(GradleFields {
        application_id: application_id
            .ok_or_else(|| invalid("app/build.gradle 缺少 defaultConfig applicationId"))?,
        version_code: version_code
            .ok_or_else(|| invalid("app/build.gradle 缺少 defaultConfig versionCode"))?,
        version_name: version_name
            .ok_or_else(|| invalid("app/build.gradle 缺少 defaultConfig versionName"))?,
        coexist_suffix,
    })
}

fn gradle_block_starts(trimmed: &str, name: &str) -> bool {
    if trimmed.starts_with("//")
        || trimmed.starts_with('#')
        || !trimmed.starts_with(name)
    {
        return false;
    }
    let rest = &trimmed[name.len()..];
    if rest
        .as_bytes()
        .first()
        .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
    {
        return false;
    }
    rest.trim_start().starts_with('{')
}

fn select_coexist_suffix(
    text: &str,
    coexist_suffixes: &[(usize, usize)],
    all_suffixes: &[(usize, usize)],
    coexist_build_type_seen: bool,
) -> Result<Option<(usize, usize)>, CommandError> {
    let candidates = if coexist_build_type_seen {
        coexist_suffixes
    } else {
        all_suffixes
    };
    let Some(first) = candidates.first().copied() else {
        return Ok(None);
    };
    let first_value = extract_range(text, first);
    let has_conflict = candidates
        .iter()
        .skip(1)
        .any(|range| extract_range(text, *range) != first_value);
    if has_conflict && coexist_build_type_seen {
        return Err(invalid(
            "app/build.gradle 的 coexist 与 slimCoexist applicationIdSuffix 不一致",
        ));
    }
    if has_conflict {
        return Ok(None);
    }
    Ok(Some(first))
}

fn gradle_assignment_range(
    line: &str,
    line_offset: usize,
    key: &str,
    quoted: bool,
) -> Result<Option<(usize, usize)>, CommandError> {
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with('#') {
        return Ok(None);
    }
    let leading = line.len() - trimmed.len();
    if !trimmed.starts_with(key)
        || trimmed
            .as_bytes()
            .get(key.len())
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
    {
        return Ok(None);
    }
    let mut rest = &trimmed[key.len()..];
    let mut cursor = leading + key.len();
    while rest.starts_with(char::is_whitespace) {
        let count = rest.chars().next().unwrap().len_utf8();
        rest = &rest[count..];
        cursor += count;
    }
    if rest.starts_with('=') {
        rest = &rest[1..];
        cursor += 1;
        while rest.starts_with(char::is_whitespace) {
            let count = rest.chars().next().unwrap().len_utf8();
            rest = &rest[count..];
            cursor += count;
        }
    }
    if quoted {
        if !rest.starts_with('"') {
            return Err(invalid(format!("Gradle {key} 必须使用双引号字面量")));
        }
        let end = rest[1..]
            .find('"')
            .ok_or_else(|| invalid(format!("Gradle {key} 字符串未闭合")))?
            + 1;
        validate_gradle_assignment_tail(&rest[end + 1..], key)?;
        return Ok(Some((line_offset + cursor + 1, line_offset + cursor + end)));
    }
    let digits = rest
        .bytes()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    if digits == 0 {
        return Err(invalid(format!("Gradle {key} 必须是正整数")));
    }
    validate_gradle_assignment_tail(&rest[digits..], key)?;
    Ok(Some((line_offset + cursor, line_offset + cursor + digits)))
}

fn validate_gradle_assignment_tail(value: &str, key: &str) -> Result<(), CommandError> {
    let trailing = value.trim();
    if trailing.is_empty() || trailing == ";" || trailing.starts_with("//") {
        return Ok(());
    }
    Err(invalid(format!("Gradle {key} 不允许动态表达式")))
}

fn brace_delta(line: &str) -> Result<i32, CommandError> {
    let mut delta = 0i32;
    let mut quoted = false;
    let mut escaped = false;
    let bytes = line.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if !quoted && byte == b'/' && bytes.get(index + 1) == Some(&b'/') {
            break;
        }
        if quoted {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                quoted = false;
            }
        } else if byte == b'"' {
            quoted = true;
        } else if byte == b'{' {
            delta += 1;
        } else if byte == b'}' {
            delta -= 1;
        }
        index += 1;
    }
    if quoted {
        return Err(invalid("app/build.gradle 包含未闭合的双引号字符串"));
    }
    Ok(delta)
}

fn attribute_value_range(
    tag: &[u8],
    offset: usize,
    names: &[&[u8]],
) -> Result<(usize, usize), CommandError> {
    attribute_value_range_optional(tag, offset, names).ok_or_else(|| invalid("Manifest 属性值缺失"))
}

fn attribute_value_range_optional(
    tag: &[u8],
    offset: usize,
    names: &[&[u8]],
) -> Option<(usize, usize)> {
    for name in names {
        let mut index = 0usize;
        while let Some(found) = tag[index..]
            .windows(name.len())
            .position(|window| window == *name)
        {
            let start = index + found;
            let before_ok = start == 0
                || !tag[start - 1].is_ascii_alphanumeric()
                    && tag[start - 1] != b':'
                    && tag[start - 1] != b'_';
            let after = start + name.len();
            let after_ok =
                after < tag.len() && (tag[after].is_ascii_whitespace() || tag[after] == b'=');
            if before_ok && after_ok {
                let mut cursor = after;
                while cursor < tag.len() && tag[cursor].is_ascii_whitespace() {
                    cursor += 1;
                }
                if cursor >= tag.len() || tag[cursor] != b'=' {
                    return None;
                }
                cursor += 1;
                while cursor < tag.len() && tag[cursor].is_ascii_whitespace() {
                    cursor += 1;
                }
                if cursor >= tag.len() || tag[cursor] != b'"' {
                    return None;
                }
                let value_start = cursor + 1;
                let value_end =
                    tag[value_start..].iter().position(|byte| *byte == b'"')? + value_start;
                return Some((offset + value_start, offset + value_end));
            }
            index = start + name.len();
        }
    }
    None
}

fn find_tag_end(bytes: &[u8], start: usize) -> Result<usize, CommandError> {
    let mut quote = false;
    for (index, byte) in bytes.iter().enumerate().skip(start) {
        if *byte == b'"' {
            quote = !quote;
        }
        if *byte == b'>' && !quote {
            return Ok(index + 1);
        }
    }
    Err(invalid("Manifest 根节点起始标签未闭合"))
}

fn extract_range(text: &str, range: (usize, usize)) -> &str {
    &text[range.0..range.1]
}

fn parse_version_code(value: &str, label: &str) -> Result<u32, CommandError> {
    value
        .parse::<u32>()
        .map_err(|_| invalid(format!("{label} 必须是无符号整数")))
}

fn validate_package_name(value: &str) -> Result<(), CommandError> {
    let parts = value.split('.').collect::<Vec<_>>();
    if value.is_empty()
        || value.len() > MAX_PACKAGE_LENGTH
        || parts.len() < 2
        || parts.iter().any(|part| {
            part.is_empty()
                || !part.as_bytes()[0].is_ascii_alphabetic()
                || !part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        })
    {
        return Err(invalid("packageName 必须是合法 Android 包名").field("packageName"));
    }
    Ok(())
}

fn validate_version_name(value: &str) -> Result<(), CommandError> {
    if value.is_empty()
        || value.len() > MAX_VERSION_NAME_LENGTH
        || value
            .chars()
            .any(|char| char.is_control() || matches!(char, '&' | '<' | '>' | '"' | '\'' | '\\'))
    {
        return Err(
            invalid("versionName 必须是非空且不含 XML/Gradle 转义字符的短文本")
                .field("versionName"),
        );
    }
    Ok(())
}

fn empty_project() -> CanonicalAppBuildIdentityProject {
    CanonicalAppBuildIdentityProject {
        initialized: false,
        complete: false,
        synchronized: false,
        package_name: String::new(),
        version_code: 0,
        version_name: String::new(),
        manifest_package_name: String::new(),
        manifest_version_code: 0,
        manifest_version_name: String::new(),
        gradle_application_id: String::new(),
        gradle_version_code: 0,
        gradle_version_name: String::new(),
        coexist_application_id: None,
        conflicts: Vec::new(),
    }
}

fn read_optional_file(path: &Path, label: &str) -> Result<Option<Vec<u8>>, CommandError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.is_file() {
                return Err(invalid(format!("{label} 必须是非符号链接普通文件")));
            }
            if metadata.len() == 0 || metadata.len() > MAX_FILE_BYTES {
                return Err(invalid(format!("{label} 必须非空且不超过 4 MiB")));
            }
            let bytes = fs::read(path).map_err(|error| {
                CommandError::new("READ_FAILED", format!("无法读取 {label}：{error}"), true)
            })?;
            if bytes.len() as u64 != metadata.len() {
                return Err(CommandError::new(
                    "READ_CHANGED",
                    format!("{label} 在读取期间发生变化"),
                    true,
                ));
            }
            Ok(Some(bytes))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(CommandError::new(
            "READ_FAILED",
            format!("无法检查 {label}：{error}"),
            true,
        )),
    }
}

fn read_required_file(path: &Path, label: &str) -> Result<Vec<u8>, CommandError> {
    read_optional_file(path, label)?
        .ok_or_else(|| working_copy_error(format!("受控工作副本缺少 {label}")))
}

fn canonical_directory(path: &Path, label: &str) -> Result<PathBuf, CommandError> {
    let metadata =
        fs::symlink_metadata(path).map_err(|error| invalid(format!("无法读取{label}：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(invalid(format!("{label}必须是非符号链接目录")));
    }
    fs::canonicalize(path).map_err(|error| {
        CommandError::new("READ_FAILED", format!("无法规范化{label}：{error}"), true)
    })
}

fn file_contract(path: &str, bytes: &[u8]) -> ApplicationBuildIdentityFileContract {
    ApplicationBuildIdentityFileContract {
        path: path.into(),
        byte_length: bytes.len() as u64,
        sha256: sha256_hex(bytes),
    }
}

fn verify_contract(
    contract: &ApplicationBuildIdentityFileContract,
    bytes: &[u8],
    label: &str,
) -> Result<(), CommandError> {
    if contract.byte_length != bytes.len() as u64 || contract.sha256 != sha256_hex(bytes) {
        return Err(working_copy_error(format!(
            "{label} 长度或 SHA-256 与冻结状态不一致"
        )));
    }
    Ok(())
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_APP_BUILD_IDENTITY", message, false)
}
fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}
