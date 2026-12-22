use super::*;

#[derive(Debug)]
pub(super) struct VerifiedApk {
    pub(super) path: PathBuf,
    pub(super) bytes: u64,
    pub(super) sha256: String,
    pub(super) entries: BTreeSet<String>,
    pub(super) abis: BTreeSet<String>,
}

pub(super) fn verify_build_artifact_on_dedicated_stack(
    plan: &BuildPlan,
    settings: apk_settings::ApkSettingsSnapshot,
    output_directory: Option<&Path>,
) -> Result<(BuildArtifact, Option<apk_export::StagedApkExport>), CommandError> {
    let mut plan = plan.clone();
    let output_directory = output_directory.map(Path::to_owned);
    thread::Builder::new()
        .name("remake-apk-verifier".into())
        .stack_size(BUILD_VERIFICATION_STACK_BYTES)
        .spawn(move || {
            let mut profile = build_log::BuildProfile::new();
            if output_directory.is_some() {
                
                
                plan.artifact_path = checked_apk_path(&plan.artifact_path,
                    &plan.working_directory, plan.variant.display_name())?.0;
            }
            let export = output_directory.map(|directory| {
                apk_export::StagedApkExport::prepare(&plan.artifact_path, &directory)
            }).transpose()?;
            if let Some(export) = &export {
                plan.artifact_path = export.path().to_owned();
            }
            profile.mark("apk-export-copy");
            thread::scope(|scope| {
            let identity = plan.coexist.as_ref().map(|context| {
                let plan = &plan;
                thread::Builder::new().name("remake-apk-identity".into())
                    .spawn_scoped(scope, move || context.release.verify_artifact_identity(plan))
                    .map_err(|error| CommandError::new("BUILD_OUTPUT_VERIFIER_FAILED",
                        format!("无法启动 APK 身份复检线程：{error}"), true))
            }).transpose()?;
            let settings_path = &plan.artifact_path;
            let settings_plan = &plan;
            let verify_settings_source = plan.coexist.is_none();
            let settings = thread::Builder::new().name("remake-apk-settings".into())
                .stack_size(BUILD_VERIFICATION_STACK_BYTES)
                .spawn_scoped(scope, move || {
                    let mut profile = build_log::BuildProfile::new();
                    
                    
                    if verify_settings_source { settings.verify_source_unchanged()?; }
                    settings.verify(settings_path)?;
                    apk_assets::verify(settings_plan)?;
                    profile.mark("apk-settings");
                    Ok::<_, CommandError>(())
                }).map_err(|error| CommandError::new("BUILD_OUTPUT_VERIFIER_FAILED",
                    format!("无法启动 APK 设置复检线程：{error}"), true))?;
            let mut profile = build_log::BuildProfile::new();
            let artifact = verify_build_artifact(&plan, export.as_ref().map(|value| value.directory()));
            profile.mark("apk-inventory-and-hash");
            
            let identity = identity.map(|worker| worker.join().map_err(|_| {
                CommandError::new("BUILD_OUTPUT_VERIFIER_FAILED", "APK 身份复检线程异常终止", true)
            }).and_then(|result| result)).transpose();
            let artifact = artifact?;
            identity?;
            settings.join().map_err(|_| CommandError::new("BUILD_OUTPUT_VERIFIER_FAILED",
                "APK 设置复检线程异常终止", true))??;
            Ok((artifact, export))
        })})
        .map_err(|error| {
            CommandError::new(
                "BUILD_OUTPUT_VERIFIER_FAILED",
                format!("无法启动 APK 复检线程：{error}"),
                true,
            )
        })?
        .join()
        .map_err(|_| {
            CommandError::new(
                "BUILD_OUTPUT_VERIFIER_FAILED",
                "APK 复检线程异常终止",
                true,
            )
        })?
}

pub(super) fn verify_build_artifact(plan: &BuildPlan, export_root: Option<&Path>) -> Result<BuildArtifact, CommandError> {
    let artifact = verify_apk(
        &plan.artifact_path,
        export_root.unwrap_or(&plan.working_directory),
        plan.variant.display_name(),
    )?;
    verify_apk_abis(&artifact, plan.target_abi, plan.variant.display_name())?;
    let slimming_report = plan
        .baseline_artifact_path
        .as_deref()
        .map(|baseline_path| {
            let baseline_label = match plan.variant {
                BuildVariant::SlimCoexist => BuildVariant::Coexist.display_name(),
                _ => BuildVariant::Debug.display_name(),
            };
            let baseline = verify_apk(
                baseline_path,
                &plan.working_directory,
                baseline_label,
            )?;
            verify_apk_abis(&baseline, plan.target_abi, "瘦身对照 APK")?;
            Ok(compare_apk_inventory(&baseline, &artifact))
        })
        .transpose()?;

    Ok(BuildArtifact {
        path: artifact.path,
        bytes: artifact.bytes,
        sha256: artifact.sha256,
        abis: artifact.abis.iter().cloned().collect(),
        slimming_report,
        mumu_acceptance: None,
    })
}

pub(super) fn verify_apk(path: &Path, project_root: &Path, label: &str) -> Result<VerifiedApk, CommandError> {
    let (canonical, bytes) = checked_apk_path(path, project_root, label)?;
    let sha256 = sha256_file(&canonical)?;
    let file = fs::File::open(&canonical).map_err(|error| {
        CommandError::new(
            "BUILD_OUTPUT_INVALID",
            format!("无法打开{label}：{error}"),
            false,
        )
    })?;
    let mut archive = zip::ZipArchive::new(BufReader::with_capacity(256 * 1024, file)).map_err(|error| {
        CommandError::new(
            "BUILD_OUTPUT_INVALID",
            format!("{label}不是有效 ZIP：{error}"),
            false,
        )
    })?;
    let (entries, abis) = verify_apk_inventory(&mut archive, label)?;
    Ok(VerifiedApk { path: canonical, bytes, sha256, entries, abis })
}

fn checked_apk_path(path: &Path, project_root: &Path, label: &str) -> Result<(PathBuf, u64), CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        CommandError::new(
            "BUILD_OUTPUT_MISSING",
            format!("Gradle 成功但未找到{label}：{error}"),
            false,
        )
    })?;
    if metadata.file_type().is_symlink()
        || !metadata.is_file()
        || metadata.len() == 0
        || metadata.len() > MAX_APK_BYTES
    {
        return Err(CommandError::new(
            "BUILD_OUTPUT_INVALID",
            format!("{label}必须是工程内非空普通文件，且不能超过 2 GiB"),
            false,
        ));
    }
    let canonical = fs::canonicalize(path).map_err(|error| {
        CommandError::new(
            "BUILD_OUTPUT_INVALID",
            format!("无法规范化{label}：{error}"),
            false,
        )
    })?;
    if !canonical.starts_with(project_root) {
        return Err(CommandError::new(
            "UNSAFE_PATH",
            format!("{label}输出越过 WC2 工程目录"),
            false,
        ));
    }
    Ok((canonical, metadata.len()))
}



pub(super) fn apk_entry_name<'a>(raw: &'a [u8], decoded: &'a str) -> &'a str {
    std::str::from_utf8(raw).unwrap_or(decoded)
}

fn verify_apk_inventory(
    archive: &mut zip::ZipArchive<BufReader<fs::File>>,
    label: &str,
) -> Result<(BTreeSet<String>, BTreeSet<String>), CommandError> {
    if archive.len() > MAX_APK_ENTRIES {
        return Err(CommandError::new(
            "BUILD_OUTPUT_ENTRY_LIMIT_EXCEEDED",
            format!("{label}包含的 ZIP 条目超过上限 {MAX_APK_ENTRIES}"),
            false,
        ));
    }
    for required_entry in ["AndroidManifest.xml", "classes.dex"] {
        let entry = archive.by_name(required_entry).map_err(|_| {
            CommandError::new(
                "BUILD_OUTPUT_INVALID",
                format!("{label}缺少 {required_entry}"),
                false,
            )
        })?;
        if entry.size() == 0 {
            return Err(CommandError::new(
                "BUILD_OUTPUT_INVALID",
                format!("{label}中的 {required_entry} 为空"),
                false,
            ));
        }
    }

    let mut entries = BTreeSet::new();
    let mut abis = BTreeSet::new();
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|error| {
            CommandError::new(
                "BUILD_OUTPUT_INVALID",
                format!("无法读取{label}的 ZIP 条目 #{index}：{error}"),
                false,
            )
        })?;
        if !entry.is_dir() {
            let name = apk_entry_name(entry.name_raw(), entry.name()).replace('\\', "/");
            if let Some(relative) = name.strip_prefix("lib/") {
                if entry.size() == 0 {
                    return Err(CommandError::new(
                        "BUILD_OUTPUT_INVALID",
                        format!("{label}中的原生库 {name} 为空"),
                        false,
                    ));
                }
                if let Some((abi, library)) = relative.split_once('/') {
                    if !abi.is_empty() && library.ends_with(".so") {
                        abis.insert(abi.to_owned());
                    }
                }
            }
            if !entries.insert(name.clone()) {
                return Err(CommandError::new("BUILD_OUTPUT_INVALID",
                    format!("{label}包含重复的 APK 条目：{name}"), false));
            }
        }
    }

    if entries.contains("assets/battlelist.xml") {
        let mut entry = archive.by_name("assets/battlelist.xml").map_err(|error| {
            invalid_battle_list(format!("无法读取 APK 战役列表：{error}"))
        })?;
        if entry.size() > 4 * 1024 * 1024 {
            return Err(invalid_battle_list("APK 战役列表超过 4 MiB 安全上限"));
        }
        let mut bytes = Vec::new();
        entry.by_ref().take(4 * 1024 * 1024 + 1).read_to_end(&mut bytes)
            .map_err(|error| invalid_battle_list(format!("无法解压 APK 战役列表：{error}")))?;
        if bytes.len() > 4 * 1024 * 1024 {
            return Err(invalid_battle_list("APK 战役列表超过 4 MiB 安全上限"));
        }
        verify_native_battle_strings(&bytes)?;
    }

    Ok((entries, abis))
}

pub(super) fn prepare_verification_source(
    plan: &BuildPlan,
    exporting: bool,
    is_canceled: &impl Fn() -> bool,
) -> Result<(BuildPlan, Vec<fs::File>), CommandError> {
    #[cfg(windows)]
    if let Some(context) = plan.coexist.as_ref().filter(|_| exporting) {
        let mut source = plan.clone();
        if is_canceled() { return Err(operation_canceled()); }
        let mut guards = Vec::new();
        let path = context.cache_root.join(plan.variant.cached_artifact_relative_path());
        let (path, guard) = lease_apk(&path, &context.cache_root, plan.variant.display_name())?;
        source.artifact_path = path;
        guards.push(guard);
        if plan.baseline_artifact_path.is_some() {
            let variant = if plan.variant == BuildVariant::SlimCoexist { BuildVariant::Coexist } else { BuildVariant::Debug };
            let path = context.cache_root.join(variant.cached_artifact_relative_path());
            let (path, guard) = lease_apk(&path, &context.cache_root, variant.display_name())?;
            source.baseline_artifact_path = Some(path);
            guards.push(guard);
        }
        return Ok((source, guards));
    }
    #[cfg(not(windows))]
    let _ = exporting;
    snapshot_incremental_artifacts(plan, is_canceled)?;
    Ok((plan.clone(), Vec::new()))
}

#[cfg(windows)]
fn lease_apk(path: &Path, root: &Path, label: &str) -> Result<(PathBuf, fs::File), CommandError> {
    use std::os::windows::fs::OpenOptionsExt;
    let (path, bytes) = checked_apk_path(path, root, label)?;
    
    
    let file = fs::OpenOptions::new().read(true).share_mode(1).open(&path)
        .map_err(|error| CommandError::new("BUILD_OUTPUT_LOCK_FAILED",
            format!("无法锁定本次 APK 输出：{error}"), true))?;
    if file.metadata().map_err(|error| CommandError::internal(error.to_string()))?.len() != bytes {
        return Err(CommandError::new("BUILD_INPUT_CHANGED", "APK 输出在锁定时变化", true));
    }
    Ok((path, file))
}

pub(super) fn snapshot_incremental_artifacts(plan: &BuildPlan, is_canceled: &impl Fn() -> bool) -> Result<(), CommandError> {
    let Some(context) = &plan.coexist else { return Ok(()); };
    let mut outputs = vec![(plan.variant, &plan.artifact_path)];
    if let Some(baseline) = &plan.baseline_artifact_path {
        let variant = if plan.variant == BuildVariant::SlimCoexist { BuildVariant::Coexist } else { BuildVariant::Debug };
        outputs.push((variant, baseline));
    }
    for (variant, target) in outputs {
        if is_canceled() { return Err(operation_canceled()); }
        let source = context.cache_root.join(variant.cached_artifact_relative_path());
        let (source, bytes) = checked_apk_path(&source, &context.cache_root, variant.display_name())?;
        let parent = target.parent().ok_or_else(|| CommandError::internal("APK 暂存目录缺失"))?;
        let parent = ensure_project_owned_directory(&context.artifact_root, parent, "本次 APK 暂存目录")?;
        let failed = |error| CommandError::new("BUILD_OUTPUT_SNAPSHOT_FAILED", format!("无法保存本次 APK 独立副本：{error}"), true);
        let mut staged = tempfile::NamedTempFile::new_in(parent).map_err(failed)?;
        let mut source = BufReader::with_capacity(1024 * 1024, fs::File::open(source).map_err(failed)?);
        
        let copied = io::copy(&mut source, staged.as_file_mut()).map_err(failed)?;
        if copied != bytes {
            return Err(CommandError::new("BUILD_INPUT_CHANGED", "APK 输出在暂存时发生变化，正在重新构建", true));
        }
        staged.as_file().sync_all().map_err(failed)?;
        staged.persist(target).map_err(|error| failed(error.error))?;
    }
    if is_canceled() { return Err(operation_canceled()); }
    Ok(())
}

#[cfg(all(test, windows))]
mod source_lease_tests {
    use super::*;

    #[test]
    fn apk_lease_allows_readers_and_blocks_writers_and_replacement_until_drop() {
        let directory = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(directory.path()).unwrap();
        let path = root.join("package.apk");
        fs::write(&path, b"verified APK bytes").unwrap();
        let (_, lease) = lease_apk(&path, &root, "test APK").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"verified APK bytes");
        assert!(fs::write(&path, b"mutated").is_err());
        assert!(fs::remove_file(&path).is_err());
        let replacement = root.join("replacement.apk");
        fs::write(&replacement, b"replacement").unwrap();
        assert!(fs::rename(&replacement, &path).is_err());
        drop(lease);
        fs::write(&path, b"next build").unwrap();
        assert_eq!(fs::read(path).unwrap(), b"next build");
    }
}

pub(super) fn verify_apk_abis(
    artifact: &VerifiedApk,
    target_abi: BuildTargetAbi,
    label: &str,
) -> Result<(), CommandError> {
    let expected = target_abi
        .expected_abis()
        .iter()
        .map(|abi| (*abi).to_owned())
        .collect::<BTreeSet<_>>();
    if artifact.abis != expected {
        return Err(CommandError::new(
            "BUILD_OUTPUT_ABI_MISMATCH",
            format!(
                "{label} ABI 库存与请求不一致：期望 {}，实际 {}",
                expected.iter().cloned().collect::<Vec<_>>().join(", "),
                artifact.abis.iter().cloned().collect::<Vec<_>>().join(", ")
            ),
            false,
        ));
    }
    for abi in &expected {
        for library in ["libeasytech.so", "libmodlibeasytech.so"] {
            let path = format!("lib/{abi}/{library}");
            if !artifact.entries.contains(&path) {
                return Err(CommandError::new(
                    "BUILD_OUTPUT_ABI_MISMATCH",
                    format!("{label}缺少目标 ABI 原生库 {path}"),
                    false,
                ));
            }
        }
    }
    Ok(())
}

fn invalid_battle_list(message: impl Into<String>) -> CommandError {
    CommandError::new("BUILD_OUTPUT_BATTLE_LIST_INVALID", message, false)
}

fn verify_native_battle_strings(bytes: &[u8]) -> Result<(), CommandError> {
    use quick_xml::{events::Event, Reader};
    let mut reader = Reader::from_reader(bytes);
    let mut depth = 0usize;
    loop {
        let event = reader.read_event().map_err(|error| {
            invalid_battle_list(format!("APK battlelist.xml 解析失败：{error}"))
        })?;
        match &event {
            Event::Start(start) | Event::Empty(start)
                if depth == 1 && start.name().as_ref() == b"battle" => {
                let mut name = None;
                for attribute in start.attributes() {
                    let attribute = attribute.map_err(|error| {
                        invalid_battle_list(format!("APK 战役属性无效：{error}"))
                    })?;
                    let value = attribute.decode_and_unescape_value(reader.decoder())
                        .map_err(|error| invalid_battle_list(format!("APK 战役属性解码失败：{error}")))?;
                    match attribute.key.as_ref() {
                        b"name" => name = Some(value.into_owned()),
                        _ => {}
                    }
                }
                if name.as_deref().is_none_or(str::is_empty) {
                    return Err(invalid_battle_list(format!(
                        "APK battlelist.xml 中的战役 {} 缺少运行身份 name。可选字段允许留空，但请先在战役页面保存条目身份后再打包。",
                        name.as_deref().unwrap_or("<未命名>")
                    )));
                }
            }
            Event::Eof => break,
            _ => {}
        }
        match event {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod battle_string_tests {
    use super::*;

    #[test]
    fn permits_legacy_missing_age_for_runtime_default() {
        verify_native_battle_strings(br#"<battlelist><battle name="axis 1" centerx="0" centery="0" victory="1000" greatvictory="999" title="3"/></battlelist>"#).unwrap();
    }

    #[test]
    fn accepts_empty_age_and_explicit_age() {
        verify_native_battle_strings(br#"<battlelist><battle name="axis 1" age=""/><battle name="axis 2" age="1940"></battle></battlelist>"#).unwrap();
    }

    #[test]
    fn rejects_missing_name_duplicate_age_and_malformed_xml() {
        for bytes in [
            br#"<battlelist><battle age=""/></battlelist>"#.as_slice(),
            br#"<battlelist><battle name="axis 1" age="" age="1939"/></battlelist>"#.as_slice(),
            br#"<battlelist><battle name="axis 1" age=""></battlelist>"#.as_slice(),
        ] {
            assert!(verify_native_battle_strings(bytes).is_err());
        }
    }
}

pub(super) fn compare_apk_inventory(baseline: &VerifiedApk, slim: &VerifiedApk) -> BuildSlimmingReport {
    let removed_entry_count = baseline.entries.difference(&slim.entries).count() as u64;
    let added_entry_count = slim.entries.difference(&baseline.entries).count() as u64;
    let removed_entries = baseline
        .entries
        .difference(&slim.entries)
        .take(MAX_REPORTED_APK_ENTRY_DIFF)
        .cloned()
        .collect::<Vec<_>>();
    let added_entries = slim
        .entries
        .difference(&baseline.entries)
        .take(MAX_REPORTED_APK_ENTRY_DIFF)
        .cloned()
        .collect::<Vec<_>>();
    let saved_bytes = baseline.bytes as i64 - slim.bytes as i64;
    let saved_basis_points = if baseline.bytes == 0 {
        0
    } else {
        ((saved_bytes as i128 * 10_000) / baseline.bytes as i128)
            .clamp(i32::MIN as i128, i32::MAX as i128) as i32
    };

    BuildSlimmingReport {
        baseline_path: baseline.path.to_string_lossy().into_owned(),
        baseline_bytes: baseline.bytes,
        slim_bytes: slim.bytes,
        saved_bytes,
        saved_basis_points,
        baseline_sha256: baseline.sha256.clone(),
        slim_sha256: slim.sha256.clone(),
        baseline_entry_count: baseline.entries.len() as u64,
        slim_entry_count: slim.entries.len() as u64,
        removed_entry_count,
        added_entry_count,
        removed_entries_truncated: removed_entry_count > removed_entries.len() as u64,
        added_entries_truncated: added_entry_count > added_entries.len() as u64,
        removed_entries,
        added_entries,
    }
}

pub(super) fn sha256_file(path: &Path) -> Result<String, CommandError> {
    let mut file = fs::File::open(path).map_err(|error| {
        CommandError::new(
            "BUILD_OUTPUT_INVALID",
            format!("无法读取 debug APK 摘要：{error}"),
            false,
        )
    })?;
    let mut hasher = Sha256::new();
    
    
    let buffer_size = file.metadata().map_err(|error| {
        CommandError::new("BUILD_OUTPUT_INVALID", format!("无法读取摘要文件大小：{error}"), false)
    })?.len().clamp(1, 1024 * 1024) as usize;
    let mut buffer = vec![0_u8; buffer_size];
    loop {
        let read = file.read(&mut buffer).map_err(|error| {
            CommandError::new(
                "BUILD_OUTPUT_INVALID",
                format!("无法计算 debug APK 摘要：{error}"),
                false,
            )
        })?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

#[cfg(test)]
mod digest_tests {
    use super::*;

    #[test]
    fn hashes_empty_small_and_large_files_on_an_ordinary_worker_stack() {
        let root = tempfile::tempdir().unwrap();
        for size in [0, 37, 2 * 1024 * 1024 + 17] {
            let content = vec![0x71_u8; size];
            let expected = format!("{:x}", Sha256::digest(&content));
            let path = root.path().join(format!("input-{size}"));
            fs::write(&path, content).unwrap();
            let actual = thread::Builder::new().stack_size(512 * 1024)
                .spawn(move || sha256_file(&path)).unwrap().join().unwrap().unwrap();
            assert_eq!(actual, expected);
        }
    }
}

#[cfg(test)]
mod export_source_tests {
    use super::*;

    #[test]
    fn export_rejects_an_external_source_before_creating_staging() {
        let directory = tempfile::tempdir().unwrap();
        let project = directory.path().join("project");
        let assets = project.join("assets");
        let output = directory.path().join("output");
        fs::create_dir_all(&assets).unwrap();
        fs::create_dir(&output).unwrap();
        let source = directory.path().join("external.apk");
        fs::write(&source, b"external content").unwrap();
        let plan = BuildPlan {
            working_directory: fs::canonicalize(&project).unwrap(),
            executable: PathBuf::new(), arguments: Vec::new(), artifact_path: source.clone(),
            baseline_artifact_path: None, variant: BuildVariant::Simulation,
            target_abi: BuildTargetAbi::X86, environment: BTreeMap::new(), coexist: None,
            gradle_bootstrap_notice: None,
        };
        let settings = apk_settings::ApkSettingsSnapshot::capture(&assets, &|| false).unwrap();
        let error = match verify_build_artifact_on_dedicated_stack(&plan, settings, Some(&output)) {
            Ok(_) => panic!("accepted an APK source outside the project"),
            Err(error) => error,
        };
        assert_eq!(error.code, "UNSAFE_PATH");
        assert_eq!(fs::read_dir(output).unwrap().count(), 0);
        assert_eq!(fs::read(source).unwrap(), b"external content");
    }
}
