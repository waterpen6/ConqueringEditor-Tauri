use super::*;

mod fast_verifier;

fn tool(environment: &BTreeMap<String, PathBuf>, name: &str) -> Result<PathBuf, CommandError> {
    let java = environment
        .get("JAVA_HOME")
        .ok_or_else(|| error("未配置 JDK"))?;
    let path = java
        .join("bin")
        .join(format!("{name}{}", if cfg!(windows) { ".exe" } else { "" }));
    regular(&path)?;
    Ok(PathBuf::from(tool_path(&path)?))
}


fn failure(operation: &str, status: ExitStatus, stdout: &[u8], stderr: &[u8]) -> CommandError {
    let diagnostic = format!(
        "{}\n{}",
        String::from_utf8_lossy(stdout),
        String::from_utf8_lossy(stderr)
    )
    .to_ascii_lowercase();
    let (code, reason) = if diagnostic.contains("bad pathname")
        || diagnostic.contains("invalid file path")
        || diagnostic.contains("invalidpathexception")
    {
        (
            "SIGNING_PATH_INVALID",
            "工具不接受文件路径，请检查 JDK 与工程路径",
        )
    } else if diagnostic.contains("password was incorrect")
        || diagnostic.contains("password verification failed")
        || diagnostic.contains("keystore was tampered with")
    {
        (
            "SIGNING_STORE_PASSWORD_INVALID",
            "密钥库密码不正确，或密钥库已损坏；请核对导入信息或恢复原签名备份",
        )
    } else if diagnostic.contains("cannot recover key")
        || diagnostic.contains("unrecoverablekeyexception")
    {
        (
            "SIGNING_KEY_PASSWORD_INVALID",
            "无法解密签名私钥，请检查私钥密码",
        )
    } else if diagnostic.contains("alias") && diagnostic.contains("does not exist") {
        (
            "SIGNING_ALIAS_MISSING",
            "密钥库中没有指定别名，请检查导入的签名别名",
        )
    } else if diagnostic.contains("access is denied")
        || diagnostic.contains("permission denied")
        || diagnostic.contains("accessdeniedexception")
    {
        (
            "SIGNING_ACCESS_DENIED",
            "无法访问签名文件，请检查目录权限及文件占用",
        )
    } else if diagnostic.contains("does not exist")
        || diagnostic.contains("no such file")
        || diagnostic.contains("cannot find the")
    {
        (
            "SIGNING_FILE_MISSING",
            "工具找不到所需文件，请检查密钥文件和构建环境是否完整",
        )
    } else if diagnostic.contains("invalid keystore format")
        || diagnostic.contains("unrecognized keystore format")
    {
        (
            "SIGNING_STORE_INVALID",
            "密钥库格式无效，请检查导入文件或恢复原签名备份",
        )
    } else {
        (
            "SIGNING_TOOL_FAILED",
            "工具执行失败，请检查所选 JDK、签名文件及构建环境；不要删除原签名",
        )
    };
    CommandError::new(
        code,
        format!("{operation}失败（{status}）：{reason}"),
        false,
    )
}

fn run(mut command: Command, operation: &str) -> Result<Vec<u8>, CommandError> {
    let output = tempfile::NamedTempFile::new().map_err(io_error)?;
    let diagnostic = tempfile::NamedTempFile::new().map_err(io_error)?;
    command
        .stdin(Stdio::null())
        .stdout(output.reopen().map_err(io_error)?)
        .stderr(diagnostic.reopen().map_err(io_error)?);
    configure_hidden_process(&mut command);
    let mut child = command.spawn().map_err(|cause| {
        CommandError::new(
            "SIGNING_TOOL_START_FAILED",
            format!("无法启动{operation}工具：{cause}"),
            false,
        )
    })?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    let read_diagnostic = |path: &Path| -> Result<Vec<u8>, CommandError> {
                        let mut bytes = Vec::new();
                        fs::File::open(path)
                            .map_err(io_error)?
                            .take(MAX_RECORD)
                            .read_to_end(&mut bytes)
                            .map_err(io_error)?;
                        Ok(bytes)
                    };
                    return Err(failure(
                        operation,
                        status,
                        &read_diagnostic(output.path())?,
                        &read_diagnostic(diagnostic.path())?,
                    ));
                }
                return read_record(output.path());
            }
            Ok(None) if start.elapsed() < Duration::from_secs(60) => {
                thread::sleep(Duration::from_millis(50))
            }
            Ok(None) => {
                terminate_process_tree(&mut child);
                return Err(CommandError::new(
                    "SIGNING_TOOL_TIMEOUT",
                    format!("{operation}超过 60 秒，请检查构建环境与文件占用"),
                    true,
                ));
            }
            Err(cause) => {
                terminate_process_tree(&mut child);
                return Err(CommandError::new(
                    "SIGNING_TOOL_WAIT_FAILED",
                    format!("无法读取{operation}工具状态：{cause}"),
                    false,
                ));
            }
        }
    }
}

fn keytool(environment: &BTreeMap<String, PathBuf>) -> Result<Command, CommandError> {
    let mut command = Command::new(tool(environment, "keytool")?);
    command.args(["-J-Duser.language=en", "-J-Duser.country=US"]);
    Ok(command)
}

fn destination(root: &Path) -> Result<(String, PathBuf), CommandError> {
    let directory = folder(root)?;
    let keys = ensure_project_owned_directory(root, &directory.join("keys"), "MOD 签名目录")?;
    let id = Uuid::new_v4().to_string();
    let path = keys.join(&id);
    fs::create_dir(&path).map_err(io_error)?;
    Ok((id, path.join("signer.p12")))
}

pub(super) fn signing_file(root: &Path, signer: &Signer) -> Result<PathBuf, CommandError> {
    canonical_project_file(
        root,
        &format!("{DIRECTORY}/keys/{}/signer.p12", signer.id),
        "原始发布签名（缺失时必须恢复备份）",
    )
}

fn certificate(
    path: &Path,
    password: &str,
    environment: &BTreeMap<String, PathBuf>,
) -> Result<String, CommandError> {
    let mut command = keytool(environment)?;
    command
        .args(["-exportcert", "-alias", "mod", "-keystore"])
        
        .arg(tool_path(path)?)
        .args(["-storepass:env", "MOD_KEY_PASSWORD"])
        .env("MOD_KEY_PASSWORD", password);
    let data = run(command, "读取签名证书")?;
    if data.is_empty() {
        return Err(error("签名证书为空"));
    }
    Ok(format!("{:x}", Sha256::digest(data)))
}

pub(super) fn verify_signing_key(root: &Path, signer: &Signer) -> Result<PathBuf, CommandError> {
    let path = signing_file(root, signer)?;
    if sha256_file(&path)? != signer.keystore_sha256 {
        return Err(error("签名文件与发布档案不符，不能自动替换，请恢复备份"));
    }
    Ok(path)
}

pub(super) fn verify_signer(
    root: &Path,
    signer: &Signer,
    environment: &BTreeMap<String, PathBuf>,
) -> Result<(), CommandError> {
    let path = verify_signing_key(root, signer)?;
    if certificate(&path, &signer.password, environment)? != signer.certificate_sha256 {
        return Err(error(
            "签名文件或证书与发布档案不符，不能自动替换，请恢复备份",
        ));
    }
    Ok(())
}

fn record(
    id: String,
    path: &Path,
    password: String,
    environment: &BTreeMap<String, PathBuf>,
) -> Result<Signer, CommandError> {
    let certificate_sha256 = certificate(path, &password, environment)?;
    Ok(Signer {
        id,
        password,
        certificate_sha256,
        keystore_sha256: sha256_file(path)?,
    })
}

fn random_password() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

pub(super) fn generate_signer(
    root: &Path,
    environment: &BTreeMap<String, PathBuf>,
) -> Result<Signer, CommandError> {
    let (id, path) = destination(root)?;
    let password = random_password();
    let mut command = keytool(environment)?;
    command
        .args([
            "-genkeypair",
            "-noprompt",
            "-alias",
            "mod",
            "-keyalg",
            "RSA",
            "-keysize",
            "3072",
            "-validity",
            "36500",
            "-dname",
            "CN=Conquering Mod",
            "-storetype",
            "PKCS12",
            "-keystore",
        ])
        .arg(tool_path(&path)?)
        .args([
            "-storepass:env",
            "MOD_KEY_PASSWORD",
            "-keypass:env",
            "MOD_KEY_PASSWORD",
        ])
        .env("MOD_KEY_PASSWORD", &password);
    run(command, "生成 MOD 签名密钥")?;
    record(id, &path, password, environment)
}

fn convert(
    source: &Path,
    alias: &str,
    store_password: &str,
    key_password: &str,
    target: &Path,
    password: &str,
    environment: &BTreeMap<String, PathBuf>,
) -> Result<(), CommandError> {
    regular(source)?;
    if fs::metadata(source).map_err(io_error)?.len() > MAX_RECORD {
        return Err(error("密钥文件超过 1 MiB"));
    }
    if alias.is_empty()
        || alias.len() > 256
        || alias.chars().any(char::is_control)
        || [store_password, key_password, password]
            .iter()
            .any(|p| p.len() > 256 || p.chars().any(char::is_control))
    {
        return Err(error("别名或密码格式不合法"));
    }
    let mut inspect = keytool(environment)?;
    inspect
        .args(["-list", "-v", "-alias", alias, "-keystore"])
        .arg(tool_path(source)?)
        .args(["-storepass:env", "MOD_SOURCE_PASSWORD"])
        .env("MOD_SOURCE_PASSWORD", store_password);
    if !String::from_utf8_lossy(&run(inspect, "检查导入签名私钥")?).contains("PrivateKeyEntry")
    {
        return Err(error("所选别名不包含签名私钥"));
    }
    let mut command = keytool(environment)?;
    command
        .args(["-importkeystore", "-noprompt", "-srckeystore"])
        .arg(tool_path(source)?)
        .args([
            "-srcalias",
            alias,
            "-srcstorepass:env",
            "MOD_SOURCE_PASSWORD",
            "-srckeypass:env",
            "MOD_SOURCE_KEY_PASSWORD",
            "-destkeystore",
        ])
        .arg(tool_path(target)?)
        .args([
            "-deststoretype",
            "PKCS12",
            "-destalias",
            "mod",
            "-deststorepass:env",
            "MOD_KEY_PASSWORD",
            "-destkeypass:env",
            "MOD_KEY_PASSWORD",
        ])
        .env("MOD_SOURCE_PASSWORD", store_password)
        .env("MOD_SOURCE_KEY_PASSWORD", key_password)
        .env("MOD_KEY_PASSWORD", password);
    run(command, "转换签名密钥库")?;
    Ok(())
}

pub(super) fn import_signer(
    root: &Path,
    source: &Path,
    alias: &str,
    store_password: &str,
    key_password: &str,
    environment: &BTreeMap<String, PathBuf>,
) -> Result<Signer, CommandError> {
    let (id, target) = destination(root)?;
    let password = random_password();
    convert(
        source,
        alias,
        store_password,
        key_password,
        &target,
        &password,
        environment,
    )?;
    record(id, &target, password, environment)
}

pub(super) fn backup(
    root: &Path,
    state: &Release,
    target: &Path,
    password: &str,
    environment: &BTreeMap<String, PathBuf>,
) -> Result<(), CommandError> {
    if password.len() < 12
        || password.len() > 256
        || !password.is_ascii()
        || password.chars().any(char::is_control)
    {
        return Err(error("备份密码须为 12 至 256 个可打印 ASCII 字符"));
    }
    if !target.is_absolute() {
        return Err(error("备份目标必须是绝对路径"));
    }
    let parent = fs::canonicalize(target.parent().ok_or_else(|| error("备份目录无效"))?)
        .map_err(io_error)?;
    if parent.starts_with(root) {
        return Err(error("请将签名备份保存到工程目录之外"));
    }
    let target = parent.join(target.file_name().ok_or_else(|| error("备份文件名无效"))?);
    if target.try_exists().map_err(io_error)? {
        return Err(error("备份文件已存在，请选择新文件名"));
    }
    let signer = state
        .signer
        .as_ref()
        .ok_or_else(|| error("请先构建一次并生成签名，再导出备份"))?;
    verify_signer(root, signer, environment)?;
    let temporary = tempfile::tempdir().map_err(io_error)?;
    let key = temporary.path().join("signer.p12");
    convert(
        &signing_file(root, signer)?,
        "mod",
        &signer.password,
        &signer.password,
        &key,
        password,
        environment,
    )?;
    if certificate(&key, password, environment)? != signer.certificate_sha256 {
        return Err(error("备份证书校验失败"));
    }
    let mut manifest = state.clone();
    
    let exported = manifest.signer.as_mut().ok_or_else(|| error("缺少签名"))?;
    exported.password = "encrypted-in-pkcs12".into();
    exported.keystore_sha256 = sha256_file(&key)?;
    let mut staging = tempfile::NamedTempFile::new_in(&parent).map_err(io_error)?;
    {
        let mut zip = zip::ZipWriter::new(staging.as_file_mut());
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        zip.start_file("release.json", options).map_err(io_error)?;
        zip.write_all(&serde_json::to_vec_pretty(&manifest).map_err(io_error)?)
            .map_err(io_error)?;
        zip.start_file("signer.p12", options).map_err(io_error)?;
        zip.write_all(&read_record(&key)?).map_err(io_error)?;
        zip.finish().map_err(io_error)?;
    }
    staging.as_file().sync_all().map_err(io_error)?;
    staging
        .persist_noclobber(&target)
        .map_err(|_| error("备份目标已存在或不可写，请选择新文件名"))?;
    Ok(())
}

pub(super) fn restore(
    root: &Path,
    source: &Path,
    password: &str,
    environment: &BTreeMap<String, PathBuf>,
) -> Result<Release, CommandError> {
    regular(source)?;
    if fs::metadata(source).map_err(io_error)?.len() > MAX_RECORD * 3 {
        return Err(error("备份超过大小上限"));
    }
    let mut zip =
        zip::ZipArchive::new(fs::File::open(source).map_err(io_error)?).map_err(io_error)?;
    if zip.len() != 2 {
        return Err(error("发布备份必须只包含身份与签名两个条目"));
    }
    let mut read = |name: &str| -> Result<Vec<u8>, CommandError> {
        let mut bytes = Vec::new();
        zip.by_name(name)
            .map_err(io_error)?
            .take(MAX_RECORD + 1)
            .read_to_end(&mut bytes)
            .map_err(io_error)?;
        if bytes.len() as u64 > MAX_RECORD {
            return Err(error("备份条目超过大小上限"));
        }
        Ok(bytes)
    };
    let mut state: Release = serde_json::from_slice(&read("release.json")?).map_err(io_error)?;
    validate(&state)?;
    let original = state.signer.as_ref().ok_or_else(|| error("备份没有签名"))?;
    let key = read("signer.p12")?;
    if format!("{:x}", Sha256::digest(&key)) != original.keystore_sha256 {
        return Err(error("备份密钥校验失败"));
    }
    let temporary = tempfile::tempdir().map_err(io_error)?;
    let path = temporary.path().join("signer.p12");
    storage::write_atomic(&path, &key)?;
    let imported = import_signer(root, &path, "mod", password, password, environment)?;
    if imported.certificate_sha256 != original.certificate_sha256 {
        return Err(error("恢复的证书与备份身份不一致"));
    }
    state.signer = Some(imported);
    Ok(state)
}

pub(super) fn verify_apk_identity(
    plan: &BuildPlan,
    state: &Release,
    version: u32,
) -> Result<(), CommandError> {
    let sdk = plan
        .environment
        .get("ANDROID_SDK_ROOT")
        .or_else(|| plan.environment.get("ANDROID_HOME"))
        .ok_or_else(|| error("缺少 Android SDK"))?;
    let tools = sdk.join("build-tools/30.0.2");
    let mut command = Command::new(tool(&plan.environment, "java")?);
    let sdk_jar = tools.join("lib/apksigner.jar");
    if !fast_verifier::configure(&mut command, plan, &sdk_jar)? {
        command.arg("-jar").arg(tool_path(&sdk_jar)?)
            .args(["verify", "--print-certs"]);
    }
    command.arg(tool_path(&plan.artifact_path)?);
    let output = String::from_utf8(run(command, "校验 APK 签名")?).map_err(io_error)?;
    let digests: Vec<_> = output
        .lines()
        .filter_map(|line| line.strip_prefix("Signer #1 certificate SHA-256 digest: "))
        .map(|value| value.trim().to_ascii_lowercase())
        .collect();
    let signer = state.signer.as_ref().ok_or_else(|| error("签名缺失"))?;
    if digests != vec![signer.certificate_sha256.clone()]
        || output.contains("Signer #2 certificate")
    {
        return Err(CommandError::new(
            "APK_SIGNING_IDENTITY_MISMATCH",
            "APK 实际证书与 MOD 发布签名不一致，构建产物已拒绝导出；请检查 Gradle 是否仍使用 debug 签名，不要重建或删除 MOD 密钥",
            false,
        )
        .details(json!({
            "expectedCertificateSha256": signer.certificate_sha256,
            "actualCertificateSha256": digests,
        })));
    }
    let mut command = Command::new(tool_path(&tools.join(if cfg!(windows) { "aapt.exe" } else { "aapt" }))?);
    command
        .args(["dump", "badging"])
        .arg(tool_path(&plan.artifact_path)?);
    let output = String::from_utf8(run(command, "读取 APK 包名与版本")?).map_err(io_error)?;
    let package = format!(
        "package: name='{}{}' versionCode='{version}'",
        state.base_package, state.suffix
    );
    if !output
        .lines()
        .any(|line| line.starts_with(&format!("{package} ")))
    {
        return Err(error("APK 实际包名或版本代码与发布档案不一致"));
    }
    Ok(())
}
