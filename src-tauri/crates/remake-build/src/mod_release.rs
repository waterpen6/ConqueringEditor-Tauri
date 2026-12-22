
use super::*;
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use std::{io::Write, sync::Arc};
use uuid::Uuid;

mod signing;
#[cfg(test)]
mod tests;
use signing::*;

const DIRECTORY: &str = ".conquering-mod";
const STATE: &str = "release.json";
const MAX_RECORD: u64 = 1024 * 1024;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Release {
    schema_version: u32,
    mod_id: String,
    base_package: String,
    suffix: String,
    version_name: String,
    next_version_code: u32,
    last_version_code: Option<u32>,
    last_content: Option<String>,
    reviewed_content: Option<String>,
    signer: Option<Signer>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Signer {
    id: String,
    password: String,
    certificate_sha256: String,
    keystore_sha256: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseView {
    pub etag: String,
    pub record_error: Option<String>,
    pub mod_id: Option<String>,
    pub application_id: Option<String>,
    pub version_name: String,
    pub next_version_code: u32,
    pub last_version_code: Option<u32>,
    pub certificate_sha256: Option<String>,
    pub signing_status: String,
    pub content_fingerprint: String,
    pub compatibility_review_required: bool,
    pub directory: String,
    pub backup_path: Option<String>,
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ReleaseAction {
    Inspect,
    Initialize,
    Fork,
    Update {
        version_name: String,
        next_version_code: u32,
        reviewed_content: Option<String>,
    },
    Backup {
        path: String,
        password: String,
    },
    Restore {
        path: String,
        password: String,
    },
    Adopt {
        package_name: String,
        version_name: String,
        next_version_code: u32,
        keystore_path: String,
        alias: String,
        store_password: String,
        key_password: String,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReleaseRequest {
    pub root_path: String,
    pub expected_etag: String,
    pub environment_root: Option<String>,
    pub change: ReleaseAction,
}

fn error(message: impl Into<String>) -> CommandError {
    CommandError::new("MOD_RELEASE_INVALID", message, false)
}

fn io_error(e: impl std::fmt::Display) -> CommandError {
    error(format!("发布档案读写失败：{e}"))
}

fn regular(path: &Path) -> Result<(), CommandError> {
    let meta = fs::symlink_metadata(path).map_err(io_error)?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(error("发布文件必须是非链接普通文件"));
    }
    Ok(())
}

fn read_record(path: &Path) -> Result<Vec<u8>, CommandError> {
    regular(path)?;
    let mut data = Vec::new();
    fs::File::open(path)
        .map_err(io_error)?
        .take(MAX_RECORD + 1)
        .read_to_end(&mut data)
        .map_err(io_error)?;
    if data.len() as u64 > MAX_RECORD {
        return Err(error("发布记录超过 1 MiB"));
    }
    Ok(data)
}

fn folder(root: &Path) -> Result<PathBuf, CommandError> {
    let path = root.join(DIRECTORY);
    if path.try_exists().map_err(io_error)? {
        let meta = fs::symlink_metadata(&path).map_err(io_error)?;
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(error("发布档案目录不是普通目录"));
        }
    }
    let directory = ensure_project_owned_directory(root, &path, "MOD 发布档案")?;
    let ignore = directory.join(".gitignore");
    if !ignore.try_exists().map_err(io_error)? {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&ignore)
            .map_err(io_error)?;
        file.write_all(b"*\n")
            .and_then(|_| file.sync_all())
            .map_err(io_error)?;
    }
    Ok(directory)
}

fn lock(root: &Path) -> Result<Arc<fs::File>, CommandError> {
    let path = folder(root)?.join("release.lock");
    if path.try_exists().map_err(io_error)? {
        regular(&path)?;
    }
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(io_error)?;
    file.try_lock_exclusive().map_err(|cause| {
        if cause.kind() == std::io::ErrorKind::WouldBlock
            || cfg!(windows) && matches!(cause.raw_os_error(), Some(32 | 33)) {
            CommandError::new("MOD_RELEASE_BUSY", "发布档案正在写入，等待当前操作完成", true)
        } else { io_error(cause) }
    })?;
    Ok(Arc::new(file))
}

fn load(root: &Path) -> Result<(Option<Release>, String), CommandError> {
    let path = folder(root)?.join(STATE);
    if !path.try_exists().map_err(io_error)? {
        return Ok((None, String::new()));
    }
    let data = read_record(&path)?;
    let state: Release = serde_json::from_slice(&data)
        .map_err(|_| error("发布档案损坏或版本不受支持，请恢复备份，不能自动重建身份"))?;
    validate(&state)?;
    Ok((Some(state), format!("{:x}", Sha256::digest(&data))))
}

fn validate(state: &Release) -> Result<(), CommandError> {
    if state.schema_version != 1
        || Uuid::parse_str(&state.mod_id).is_err()
        || !valid_java_package(&state.base_package)
        || !state.base_package.contains('.')
        || (!state.suffix.is_empty()
            && (!state.suffix.starts_with('.') || !valid_java_package(&state.suffix[1..])))
        || format!("{}{}", state.base_package, state.suffix).len() > 255
        || state.next_version_code == 0
        || u64::from(state.next_version_code) > MAX_ANDROID_VERSION_CODE + 1
        || state
            .last_version_code
            .is_some_and(|v| v >= state.next_version_code)
        || state.version_name.trim().is_empty()
        || state.version_name.len() > 128
        || state
            .version_name
            .chars()
            .any(|c| c.is_control() || matches!(c, '\'' | '"' | '\\' | '<' | '>' | '&'))
    {
        return Err(error("MOD 身份、版本或包名不合法"));
    }
    if let Some(signer) = &state.signer {
        if Uuid::parse_str(&signer.id).is_err()
            || signer.password.len() < 6
            || signer.password.len() > 256
            || !is_digest(&signer.certificate_sha256)
            || !is_digest(&signer.keystore_sha256)
        {
            return Err(error("签名记录不合法"));
        }
    }
    Ok(())
}

fn is_digest(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn save(root: &Path, state: &Release) -> Result<(), CommandError> {
    validate(state)?;
    let path = folder(root)?.join(STATE);
    if path.try_exists().map_err(io_error)? {
        regular(&path)?;
    }
    storage::write_atomic(&path, &serde_json::to_vec_pretty(state).map_err(io_error)?)
}

fn base_package(root: &Path) -> Result<String, CommandError> {
    let path = canonical_project_file(root, "ids-coexist.txt", "并存资源身份")?;
    if fs::metadata(&path).map_err(io_error)?.len() > MAX_STABLE_IDS_BYTES {
        return Err(error("稳定资源 ID 文件超过大小上限"));
    }
    let text = fs::read_to_string(path).map_err(io_error)?;
    text.lines()
        .find_map(|line| parse_stable_id_line(line.trim()).map(|v| v.0))
        .and_then(|name| name.strip_suffix(".coexist"))
        .map(str::to_owned)
        .ok_or_else(|| error("稳定资源 ID 未声明 .coexist 基础包名"))
}

fn fresh(root: &Path) -> Result<Release, CommandError> {
    let id = Uuid::new_v4();
    Ok(Release {
        schema_version: 1,
        mod_id: id.to_string(),
        base_package: base_package(root)?,
        suffix: format!(".mod{}", id.simple()),
        version_name: "1.0.0".into(),
        next_version_code: 1,
        last_version_code: None,
        last_content: None,
        reviewed_content: None,
        signer: None,
    })
}


fn new_identity(root: &Path) -> Result<Release, CommandError> {
    if folder(root)?.join("keys").try_exists().map_err(io_error)? {
        return Err(error("此工程仍有历史密钥，发布身份可能丢失，请先恢复备份"));
    }
    fresh(root)
}


fn content_fingerprint(root: &Path) -> Result<String, CommandError> {
    let mut pending = vec![
        root.join("app/src/main/assets"),
        root.join("app/src/main/cpp"),
        root.join("app/src/main/java"),
        root.join("app/libs"),
    ];
    let mut files = Vec::new();
    let mut seen = 0usize;
    while let Some(path) = pending.pop() {
        if !path.try_exists().map_err(io_error)? {
            continue;
        }
        let meta = fs::symlink_metadata(&path).map_err(io_error)?;
        if meta.file_type().is_symlink() {
            return Err(error("兼容性检查不接受游戏资源符号链接"));
        }
        if meta.is_dir() {
            for entry in fs::read_dir(path).map_err(io_error)? {
                seen += 1;
                if seen > 250_000 {
                    return Err(error("游戏资源库存超过检查上限"));
                }
                pending.push(entry.map_err(io_error)?.path());
            }
        } else {
            let extension = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if matches!(
                extension.as_str(),
                "xml"
                    | "json"
                    | "bin"
                    | "dat"
                    | "txt"
                    | "lua"
                    | "cfg"
                    | "ini"
                    | "csv"
                    | "properties"
                    | "so"
                    | "a"
                    | "cpp"
                    | "c"
                    | "h"
                    | "hpp"
                    | "java"
                    | "kt"
                    | "jar"
                    | "aar"
            ) {
                files.push((normalize_gradle_path(path.strip_prefix(root).map_err(io_error)?)?, path));
            }
        }
    }
    let entries = std::thread::scope(|scope| {
        let workers = std::thread::available_parallelism().map(usize::from).unwrap_or(1).min(8).min(files.len()).max(1);
        let jobs = (0..workers).map(|worker| {
            let files = &files;
            scope.spawn(move || files.iter().skip(worker).step_by(workers)
                .map(|(name, path)| sha256_file(path).map(|hash| (name.clone(), hash)))
                .collect::<Result<Vec<_>, CommandError>>())
        }).collect::<Vec<_>>();
        let mut entries = BTreeMap::new();
        for job in jobs {
            entries.extend(job.join().map_err(|_| error("构建输入校验线程异常退出"))??);
        }
        Ok::<_, CommandError>(entries)
    })?;
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&entries).map_err(io_error)?)
    ))
}

fn view(root: &Path, backup_path: Option<String>) -> Result<ReleaseView, CommandError> {
    let (state, etag, record_error) = match load(root) {
        Ok((state, etag)) => (state, etag, None),
        Err(cause) => {
            let data = read_record(&folder(root)?.join(STATE))?;
            (
                None,
                format!("{:x}", Sha256::digest(data)),
                Some(cause.message),
            )
        }
    };
    let content = content_fingerprint(root)?;
    let signer = state.as_ref().and_then(|s| s.signer.as_ref());
    let signing_status = match signer {
        None => "pending",
        Some(s) => {
            if signing_file(root, s)
                .and_then(|p| sha256_file(&p))
                .is_ok_and(|hash| hash == s.keystore_sha256)
            {
                "ready"
            } else {
                "missingOrChanged"
            }
        }
    };
    Ok(ReleaseView {
        etag,
        record_error,
        mod_id: state.as_ref().map(|s| s.mod_id.clone()),
        application_id: state
            .as_ref()
            .map(|s| format!("{}{}", s.base_package, s.suffix)),
        version_name: state
            .as_ref()
            .map_or("1.0.0".into(), |s| s.version_name.clone()),
        next_version_code: state.as_ref().map_or(1, |s| s.next_version_code),
        last_version_code: state.as_ref().and_then(|s| s.last_version_code),
        certificate_sha256: signer.map(|s| s.certificate_sha256.clone()),
        signing_status: signing_status.into(),

        compatibility_review_required: false,
        content_fingerprint: content,
        directory: folder(root)?.to_string_lossy().into_owned(),
        backup_path,
    })
}

pub fn manage(root: &Path, request: ReleaseRequest) -> Result<ReleaseView, CommandError> {
    let root = canonical_project_root(root)?;
    if canonical_project_root(Path::new(&request.root_path))? != root {
        return Err(error("当前工程已经切换，请重新打开发布设置"));
    }
    let _lock = lock(&root)?;
    if matches!(request.change, ReleaseAction::Inspect) {
        return view(&root, None);
    }
    let (state, etag) = match load(&root) {
        Ok(value) => value,
        Err(cause) => {
            if !matches!(request.change, ReleaseAction::Restore { .. }) {
                return Err(cause);
            }
            let data = read_record(&folder(&root)?.join(STATE))?;
            (None, format!("{:x}", Sha256::digest(data)))
        }
    };
    if etag != request.expected_etag {
        return Err(error("发布档案已变化，请刷新后重试"));
    }
    let environment =
        || discover_build_environment(&root, request.environment_root.as_deref().map(Path::new));
    match request.change {
        ReleaseAction::Inspect => unreachable!(),
        ReleaseAction::Initialize => {
            if state.is_some() {
                return Err(error("此工程已有永久身份，请继续开发或显式创建独立分支"));
            }
            save(&root, &new_identity(&root)?)?;
        }
        ReleaseAction::Fork => {
            let previous = state.ok_or_else(|| error("请先初始化发布身份"))?;
            if previous.signer.is_some()
                && !folder(&root)?
                    .join(format!("backup-{}.json", previous.mod_id))
                    .is_file()
            {
                return Err(error("创建独立分支前必须先导出发布签名备份"));
            }

            storage::write_atomic(
                &folder(&root)?.join(format!(
                    "previous-{}-{}.json",
                    previous.mod_id,
                    Uuid::new_v4()
                )),
                &serde_json::to_vec_pretty(&previous).map_err(io_error)?,
            )?;
            save(&root, &fresh(&root)?)?;
        }
        ReleaseAction::Update {
            version_name,
            next_version_code,
            reviewed_content: _,
        } => {
            let mut current = match state {
                Some(state) => state,
                None => new_identity(&root)?,
            };
            if next_version_code < current.next_version_code {
                return Err(error("版本代码不能回退"));
            }
            if u64::from(next_version_code) > MAX_ANDROID_VERSION_CODE {
                return Err(error("版本代码超过 Android 上限"));
            }
            current.version_name = version_name.trim().into();
            current.next_version_code = next_version_code;
            current.reviewed_content = None;
            save(&root, &current)?;
        }
        ReleaseAction::Backup { path, password } => {
            let current = state.ok_or_else(|| error("尚无发布身份"))?;
            backup(
                &root,
                &current,
                Path::new(&path),
                &password,
                &environment()?,
            )?;
            storage::write_atomic(
                &folder(&root)?.join(format!("backup-{}.json", current.mod_id)),
                &serde_json::to_vec(&json!({"path": path})).map_err(io_error)?,
            )?;
            return view(&root, Some(path));
        }
        ReleaseAction::Restore { path, password } => {
            let mut restored = restore(&root, Path::new(&path), &password, &environment()?)?;
            if restored.base_package != base_package(&root)? {
                return Err(error("备份的基础包名与当前工程不一致"));
            }
            if let Some(current) = state {
                if current.mod_id != restored.mod_id || current.suffix != restored.suffix {
                    return Err(error("不能用另一 MOD 的备份覆盖当前身份"));
                }
                if current.signer.as_ref().map(|s| &s.certificate_sha256)
                    != restored.signer.as_ref().map(|s| &s.certificate_sha256)
                {
                    return Err(error("备份证书与现有发布身份不一致"));
                }
                restored.next_version_code =
                    restored.next_version_code.max(current.next_version_code);
                if current.last_version_code >= restored.last_version_code {
                    restored.last_version_code = current.last_version_code;
                    restored.last_content = current.last_content;
                }
            }
            restored.reviewed_content = None;
            let old_record = folder(&root)?.join(STATE);
            if old_record.try_exists().map_err(io_error)? {
                storage::write_atomic(
                    &folder(&root)?.join(format!("before-restore-{}.json", Uuid::new_v4())),
                    &read_record(&old_record)?,
                )?;
            }
            save(&root, &restored)?;
        }
        ReleaseAction::Adopt {
            package_name,
            version_name,
            next_version_code,
            keystore_path,
            alias,
            store_password,
            key_password,
        } => {
            if state.is_some() {
                return Err(error("接续旧 MOD 仅适用于未初始化工程"));
            }
            let mut adopted = fresh(&root)?;
            adopted.suffix = package_name
                .strip_prefix(&adopted.base_package)
                .ok_or_else(|| error("旧 APK 包名必须以当前工程基础包名开头"))?
                .into();
            adopted.version_name = version_name;
            adopted.next_version_code = next_version_code;
            if u64::from(next_version_code) > MAX_ANDROID_VERSION_CODE {
                return Err(error("版本代码超过 Android 上限"));
            }
            validate(&adopted)?;
            adopted.signer = Some(import_signer(
                &root,
                Path::new(&keystore_path),
                &alias,
                &store_password,
                &key_password,
                &environment()?,
            )?);
            save(&root, &adopted)?;
        }
    }
    view(&root, None)
}

#[derive(Clone)]
pub(super) struct ReleaseBuild {
    _lock: Arc<fs::File>,
    state: Release,
    pub(super) version_code: u32,
}

impl std::fmt::Debug for ReleaseBuild {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReleaseBuild")
            .field("mod_id", &self.state.mod_id)
            .field("version_code", &self.version_code)
            .finish_non_exhaustive()
    }
}

pub(super) fn prepare(
    root: &Path,
    environment: &BTreeMap<String, PathBuf>,
) -> Result<ReleaseBuild, CommandError> {
    let lock = lock(root)?;
    let (state, _) = load(root)?;
    let mut state = match state {
        Some(state) => state,
        None => {
            let state = new_identity(root)?;

            save(root, &state)?;
            state
        }
    };
    if state.base_package != base_package(root)? {
        return Err(error(
            "基础包名已变化，不能继续更新此 MOD；请恢复基础包名或创建独立分支",
        ));
    }
    if u64::from(state.next_version_code) > MAX_ANDROID_VERSION_CODE {
        return Err(error("Android 版本代码已用尽"));
    }
    if let Some(signer) = &state.signer {


        verify_signing_key(root, signer)?;
    } else {
        state.signer = Some(generate_signer(root, environment)?);
        save(root, &state)?;
    }
    let version_code = state.next_version_code;
    state.next_version_code = version_code + 1;

    save(root, &state)?;
    Ok(ReleaseBuild {
        _lock: lock,
        state,
        version_code,
    })
}

impl ReleaseBuild {
    pub(super) fn suffix(&self) -> &str {
        &self.state.suffix
    }

    pub(super) fn init_script(&self, root: &Path) -> Result<String, CommandError> {
        let signer = self
            .state
            .signer
            .as_ref()
            .ok_or_else(|| error("签名未初始化"))?;
        let file = quote_groovy_path(&signing_file(root, signer)?)?;
        let version = quote_groovy_value(&self.state.version_name)?;
        Ok(format!(
            r#"
gradle.beforeProject {{ project ->
    project.pluginManager.withPlugin('com.android.application') {{


        project.androidComponents.finalizeDSl {{ android ->
            def password = System.getenv('CONQUERING_MOD_PASSWORD')
            if (password == null || password.isEmpty()) {{
                throw new GradleException('MOD_SIGNING_PASSWORD_MISSING: editor signing environment is missing')
            }}
            def releaseSigning = android.signingConfigs.maybeCreate('conqueringMod')
            releaseSigning.storeFile = new File({file})
            releaseSigning.storeType = 'PKCS12'
            releaseSigning.keyAlias = 'mod'
            releaseSigning.storePassword = password
            releaseSigning.keyPassword = password
            ['debug', 'slimDebug', 'coexist', 'slimCoexist'].each {{ name ->
                def buildType = android.buildTypes.findByName(name)
                if (buildType != null) {{ buildType.signingConfig = releaseSigning; buildType.versionNameSuffix = '' }}
            }}
        }}
        project.android.applicationVariants.all {{ variant ->
            if (variant.buildType.name in ['debug', 'slimDebug', 'coexist', 'slimCoexist']) {{
                if (variant.signingConfig?.name != 'conqueringMod') {{
                    throw new GradleException('MOD_SIGNING_CONFIG_MISMATCH: variant did not select the MOD signing identity')
                }}
                variant.outputs.all {{ output -> output.versionNameOverride = {version} }}
            }}
        }}
    }}
}}
"#
        ))
    }

    pub(super) fn configure(&self, command: &mut Command) {
        if let Some(signer) = &self.state.signer {
            command.env("CONQUERING_MOD_PASSWORD", &signer.password);
        }
    }

    pub(super) fn verify_artifact_identity(&self, plan: &BuildPlan) -> Result<(), CommandError> {
        verify_apk_identity(plan, &self.state, self.version_code)
    }

    pub(super) fn finish(&self, plan: &BuildPlan, content: &str) -> Result<(), CommandError> {
        if load(&plan.working_directory)?.0.as_ref() != Some(&self.state) {
            return Err(error("构建期间发布档案被外部修改，不能记录此版本"));
        }
        verify_build_content(&plan.working_directory, content)?;
        let mut state = self.state.clone();
        state.last_content = Some(content.to_owned());
        state.reviewed_content = None;
        state.last_version_code = Some(self.version_code);
        save(&plan.working_directory, &state)
    }
}

pub(super) fn verify_build_content(root: &Path, expected: &str) -> Result<(), CommandError> {
    if capture_build_content(root)? != expected {
        return Err(CommandError::new("BUILD_INPUT_CHANGED", "构建输入已更新，正在后台接续最新资源", true));
    }
    Ok(())
}

pub(super) fn capture_build_content(root: &Path) -> Result<String, CommandError> {
    ensure_resource_commit_finished(root)?;
    let content = content_fingerprint(root);
    ensure_resource_commit_finished(root)?;
    content
}

pub(super) fn ensure_resource_commit_finished(root: &Path) -> Result<(), CommandError> {
    let exchange = root.join(".conquering-map-exchange");
    if storage::working_copy_root_is_locked(&exchange)? {
        return Err(CommandError::new("BUILD_INPUT_CHANGED", "地图资源正在提交，等待事务完成后继续构建", true));
    }
    Ok(())
}
