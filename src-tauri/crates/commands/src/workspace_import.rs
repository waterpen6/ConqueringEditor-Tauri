use super::*;
use sha2::{Digest, Sha256};

const MAP_EDITOR_HANDOFF_FORMATS: [&str; 2] = ["native-package-v3", "native-package-v4"];
const MAX_MAP_EDITOR_HANDOFF_ARTIFACT_BYTES: u64 = 2 * 1024 * 1024 * 1024;

fn report_native_source_progress(
    control: &mut TransactionalOperationControl<'_>,
    progress: NativeSourceProgress,
) -> Result<(), CommandError> {
    let (message, message_key) = match progress.phase {
        NativeSourceProgressPhase::Inspecting => (
            "正在检查地图资源根和文件清单",
            "deployment.import.progress.native.inspecting",
        ),
        NativeSourceProgressPhase::ExtractingFile => (
            "正在提取地图资源文件",
            "deployment.import.progress.native.extracting-file",
        ),
        NativeSourceProgressPhase::NormalizingMapCore => (
            "正在修补并校验地图核心数据",
            "deployment.import.progress.native.normalizing-core",
        ),
        NativeSourceProgressPhase::ConvertingBackgrounds => (
            "正在转换地图底图资源",
            "deployment.import.progress.native.converting-backgrounds",
        ),
        NativeSourceProgressPhase::ConvertingAreaVisuals => (
            "正在转换地图地块图集",
            "deployment.import.progress.native.converting-area-visuals",
        ),
        NativeSourceProgressPhase::Verifying => (
            "正在复检提取后的地图工作副本",
            "deployment.import.progress.native.verifying-output",
        ),
    };
    control.checkpoint_with_params(
        "reading",
        1,
        message,
        message_key,
        BTreeMap::from([
            ("item".into(), progress.item.clone()),
            ("mapId".into(), progress.item),
            ("current".into(), progress.current.to_string()),
            ("total".into(), progress.total.to_string()),
        ]),
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapEditorHandoffImportIdentity {
    request_prefix: String,
    artifact_bytes: u64,
    sha256: String,
    format: String,
}

impl MapEditorHandoffImportIdentity {
    pub fn new(
        request_id: &str,
        artifact_bytes: u64,
        sha256: &str,
        format: &str,
    ) -> Result<Self, CommandError> {
        if !(16..=128).contains(&request_id.len())
            || !request_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        {
            return Err(CommandError::new(
                "INVALID_HANDOFF_REQUEST_ID",
                "地图交付 request ID 不符合协议约束",
                false,
            ));
        }
        if artifact_bytes == 0 || artifact_bytes > MAX_MAP_EDITOR_HANDOFF_ARTIFACT_BYTES {
            return Err(CommandError::new(
                "INVALID_HANDOFF_ARTIFACT_SIZE",
                "地图交付制品大小超出允许范围",
                false,
            ));
        }
        if sha256.len() != 64
            || !sha256
                .bytes()
                .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
        {
            return Err(CommandError::new(
                "INVALID_HANDOFF_SHA256",
                "地图交付 SHA-256 必须是 64 位小写十六进制字符串",
                false,
            ));
        }
        if !MAP_EDITOR_HANDOFF_FORMATS.contains(&format) {
            return Err(CommandError::new(
                "UNSUPPORTED_HANDOFF_FORMAT",
                "地图交付格式必须是 native-package-v3 或 native-package-v4",
                false,
            ));
        }
        let request_digest = Sha256::digest(request_id.as_bytes());
        let request_digest = format!("{request_digest:x}");
        Ok(Self {
            request_prefix: format!("map-handoff-{}", &request_digest[..32]),
            artifact_bytes,
            sha256: sha256.into(),
            format: format.into(),
        })
    }

    fn source_format(&self) -> &'static str {
        match self.format.as_str() {
            "native-package-v4" => "native-v4",
            _ => "native-v3",
        }
    }

    fn import_id(&self, project_root: &Path) -> Result<String, CommandError> {
        let project_root = project_root.to_str().ok_or_else(|| {
            CommandError::new(
                "INVALID_HANDOFF_PROJECT_IDENTITY",
                "当前工程规范路径不是有效 UTF-8，不能建立地图交付身份",
                false,
            )
        })?;
        #[cfg(windows)]
        let project_root = project_root.to_ascii_uppercase();
        #[cfg(not(windows))]
        let project_root = project_root.to_owned();
        let project_digest = Sha256::digest(project_root.as_bytes());
        let project_digest = format!("{project_digest:x}");
        Ok(format!("{}-{}", self.request_prefix, &project_digest[..32]))
    }
}

fn snapshot_map_editor_handoff_artifact(
    source: &Path,
    snapshot_root: &Path,
    identity: &MapEditorHandoffImportIdentity,
) -> Result<tempfile::NamedTempFile, CommandError> {
    let root_metadata = fs::symlink_metadata(snapshot_root).map_err(|error| {
        CommandError::new(
            "HANDOFF_SNAPSHOT_FAILED",
            format!("无法读取地图交付快照目录：{error}"),
            true,
        )
    })?;
    if source_entry_is_link_like(&root_metadata) || !root_metadata.is_dir() {
        return Err(CommandError::new(
            "HANDOFF_SNAPSHOT_FAILED",
            "地图交付快照目录必须是非链接普通目录",
            false,
        ));
    }
    let mut source_file = fs::File::open(source).map_err(|error| {
        CommandError::new(
            "HANDOFF_SNAPSHOT_FAILED",
            format!("无法打开地图交付制品：{error}"),
            true,
        )
    })?;
    let source_metadata = source_file.metadata().map_err(|error| {
        CommandError::new(
            "HANDOFF_SNAPSHOT_FAILED",
            format!("无法读取地图交付制品元数据：{error}"),
            true,
        )
    })?;
    if !source_metadata.is_file() || source_metadata.len() != identity.artifact_bytes {
        return Err(CommandError::new(
            "HANDOFF_ARTIFACT_CHANGED",
            "地图交付制品大小与已确认请求不一致",
            false,
        ));
    }
    let mut snapshot = tempfile::Builder::new()
        .prefix(".map-editor-handoff-")
        .suffix(".zip")
        .tempfile_in(snapshot_root)
        .map_err(|error| {
            CommandError::new(
                "HANDOFF_SNAPSHOT_FAILED",
                format!("无法创建地图交付受控快照：{error}"),
                true,
            )
        })?;
    let mut hasher = Sha256::new();
    let mut copied = 0u64;
    let mut buffer = [0u8; 128 * 1024];
    loop {
        let read = source_file.read(&mut buffer).map_err(|error| {
            CommandError::new(
                "HANDOFF_SNAPSHOT_FAILED",
                format!("无法读取地图交付制品：{error}"),
                true,
            )
        })?;
        if read == 0 {
            break;
        }
        copied = copied
            .checked_add(read as u64)
            .filter(|bytes| *bytes <= MAX_MAP_EDITOR_HANDOFF_ARTIFACT_BYTES)
            .ok_or_else(|| {
                CommandError::new(
                    "HANDOFF_ARTIFACT_CHANGED",
                    "地图交付制品在快照期间超过大小上限",
                    false,
                )
            })?;
        hasher.update(&buffer[..read]);
        snapshot
            .as_file_mut()
            .write_all(&buffer[..read])
            .map_err(|error| {
                CommandError::new(
                    "HANDOFF_SNAPSHOT_FAILED",
                    format!("无法写入地图交付受控快照：{error}"),
                    true,
                )
            })?;
    }
    snapshot.as_file_mut().flush().map_err(|error| {
        CommandError::new(
            "HANDOFF_SNAPSHOT_FAILED",
            format!("无法刷出地图交付受控快照：{error}"),
            true,
        )
    })?;
    snapshot.as_file().sync_all().map_err(|error| {
        CommandError::new(
            "HANDOFF_SNAPSHOT_FAILED",
            format!("无法同步地图交付受控快照：{error}"),
            true,
        )
    })?;
    let digest = format!("{:x}", hasher.finalize());
    if copied != identity.artifact_bytes || digest != identity.sha256 {
        return Err(CommandError::new(
            "HANDOFF_ARTIFACT_CHANGED",
            "地图交付制品内容与已确认 SHA-256 不一致",
            false,
        ));
    }
    Ok(snapshot)
}

fn project_artifact_import_result(
    operation_id: String,
    import_id: String,
    imported: &ImportedPackage,
    revision: u64,
    mut additional_warnings: Vec<ValidationIssue>,
) -> CommandResult<ImportPreview> {
    let source_format = imported.contract.format_name();
    let source_version = imported.contract.version();
    let is_native = imported.contract.is_native();
    let mut grid_sizes = imported
        .maps
        .values()
        .map(|map| map.grid_size)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    grid_sizes.sort_unstable();
    let incomplete_editor_maps = imported
        .maps
        .keys()
        .copied()
        .filter(|map_id| !imported.contract.supports_area_edit(*map_id))
        .collect::<Vec<_>>();
    let mut capability_report = project_artifact_capability_report(
        &imported.working_copy_path,
        &imported.contract,
        &imported.maps,
    );
    if imported.migration_report.is_some() {
        capability_report.capabilities.push(CapabilityEntry {
            capability: "native-source-migration".into(),
            status: CapabilityStatus::Migrated,
            message: format!(
                "原版/MOD 运行资源已通过显式差异报告转换为 {source_format} 受控工作副本"
            ),
        });
    }
    let mut warnings = Vec::new();
    if is_native {
        warnings.push(ValidationIssue::warning(
            "WRAP_X_UNKNOWN",
            format!(
                "native-v{source_version} 不包含 wrapX，已在规范模型中保留为未知而不是默认为 false"
            ),
        ));
    }
    if !incomplete_editor_maps.is_empty() {
        warnings.push(ValidationIssue::warning(
            "LEGACY_EDITOR_METADATA_MISSING",
            "部分地图依赖兼容默认或缺少完整编辑来源；当前回退值只用于显示，相关编辑与跨版本升级已阻断",
        ));
    }
    if imported
        .contract
        .native_contract()
        .is_some_and(|contract| contract.is_legacy())
    {
        warnings.push(ValidationIssue::info(
            "LEGACY_PACKAGE_PRESERVED",
            format!("native-v{source_version} 的全部授权文件已原样保留，可按原版本重新导出"),
        ));
    }
    if !is_native {
        if !imported.contract.compatibility_notes().is_empty() {
            warnings.push(ValidationIssue::warning(
                "WC2_COMPATIBILITY_MIGRATION",
                imported.contract.compatibility_notes().join("；"),
            ));
        }
        warnings.push(ValidationIssue::info(
            "WC2_ARCHIVE_PRESERVED",
            format!(
                "{source_format} 的全部安全条目和未知扩展已按 SHA-256 契约保留；兼容预览不会覆盖原始 JSON"
            ),
        ));
    }
    if grid_sizes.contains(&4) {
        warnings.push(ValidationIssue::warning(
            "GRID4_DEPLOYMENT_BLOCKED",
            "4 网格地图允许导入和编辑，但不能部署到当前 WC2",
        ));
    }
    if let Some(report) = &imported.migration_report {
        warnings.push(ValidationIssue::info(
            "NATIVE_SOURCE_MIGRATED",
            format!(
                "已从 {} 个受管源文件生成 {source_format}：转换 {} 项、生成 {} 项、忽略 {} 个未参与迁移的文件；来源指纹 {}",
                report.selected_files.len(),
                report.converted_files.len(),
                report.generated_files.len(),
                report.ignored_file_count,
                report.source_fingerprint
            ),
        ));
    }
    warnings.append(&mut additional_warnings);
    let maps = imported
        .maps
        .values()
        .map(|map| ImportedMapSummary {
            movement_rules: map.movement_rules(),
            map_id: map.map_id,
            name: map.name.clone(),
            width: map.width,
            height: map.height,
            grid_size: map.grid_size,
            area_count: map.area_count(),
            adjacency: map.adjacency.clone(),
            blocked_edges: map.blocked_edges.clone(),
            one_way_edges: map.one_way_edges.clone(),
            wrap_x: map.wrap_x,
            presentation: map.presentation.clone(),
            annotations: map.annotations.clone(),
            annotation_assets: map.annotation_assets.clone(),
            capabilities: capability_report.capabilities_by_map[&map.map_id].clone(),
        })
        .collect::<Vec<_>>();
    CommandResult {
        operation_id,
        revision,
        value: ImportPreview {
            import_id,
            artifact_path: imported.source_path.to_string_lossy().into_owned(),
            artifact_kind: imported.contract.artifact_kind_name(),
            working_copy_path: imported.working_copy_path.to_string_lossy().into_owned(),
            map_ids: imported.maps.keys().copied().collect(),
            grid_sizes,
            map_count: imported.maps.len(),
            maps,
            scenario: None,
            scenario_world_wrap_eligibility: None,
            scenario_area_enable_state: None,
            scenario_events: None,
            event_assets: Vec::new(),
            event_popup_layout: None,
            migration_report: imported.migration_report.clone(),
            capabilities: capability_report.capabilities,
        },
        warnings,
    }
}

impl WorkspaceService {
    pub fn query_project_summary(
        &self,
        request: CommandEnvelope<serde_json::Value>,
    ) -> Result<CommandResult<ProjectSummary>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let summary = self.project_summary()?;
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: summary.revision,
            value: summary,
            warnings: Vec::new(),
        })
    }

    pub fn query_managed_resource_catalog(
        &self,
        request: CommandEnvelope<String>,
    ) -> Result<CommandResult<Vec<domain::ManagedProjectResourceDescriptor>>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let summary = self.project_summary()?;
        if request.payload != summary.root_path {
            return Err(CommandError::new("PROJECT_SESSION_CHANGED", "读取资源目录时工程已切换", false));
        }
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: summary.revision,
            value: self.managed_resources.descriptors(),
            warnings: Vec::new(),
        })
    }

    pub fn import_artifact(
        &mut self,
        request: CommandEnvelope<ImportArtifactPayload>,
    ) -> Result<CommandResult<ImportPreview>, CommandError> {
        self.import_artifact_with_control(request, &|| false, &|| true, &mut |_| {})
    }

    pub fn import_artifact_with_control(
        &mut self,
        request: CommandEnvelope<ImportArtifactPayload>,
        is_canceled: &dyn Fn() -> bool,
        begin_commit: &dyn Fn() -> bool,
        on_progress: &mut dyn FnMut(WorkspaceOperationProgressUpdate),
    ) -> Result<CommandResult<ImportPreview>, CommandError> {
        self.import_artifact_with_identity_and_control(
            request,
            None,
            is_canceled,
            begin_commit,
            on_progress,
        )
    }

    pub fn import_map_editor_handoff_with_control(
        &mut self,
        request: CommandEnvelope<ImportArtifactPayload>,
        identity: &MapEditorHandoffImportIdentity,
        is_canceled: &dyn Fn() -> bool,
        begin_commit: &dyn Fn() -> bool,
        on_progress: &mut dyn FnMut(WorkspaceOperationProgressUpdate),
    ) -> Result<CommandResult<ImportPreview>, CommandError> {
        self.import_artifact_with_identity_and_control(
            request,
            Some(identity),
            is_canceled,
            begin_commit,
            on_progress,
        )
    }

    fn import_artifact_with_identity_and_control(
        &mut self,
        request: CommandEnvelope<ImportArtifactPayload>,
        identity: Option<&MapEditorHandoffImportIdentity>,
        is_canceled: &dyn Fn() -> bool,
        begin_commit: &dyn Fn() -> bool,
        on_progress: &mut dyn FnMut(WorkspaceOperationProgressUpdate),
    ) -> Result<CommandResult<ImportPreview>, CommandError> {
        let mut control = TransactionalOperationControl {
            total: IMPORT_TOTAL_STEPS,
            is_canceled,
            begin_commit,
            on_progress,
        };
        control.checkpoint(
            "resolving",
            0,
            "正在解析导入来源与格式 Provider",
            "deployment.import.progress.resolving",
        )?;
        let result = self.import_artifact_inner(request, identity, &mut control)?;
        control.report(
            "finalizing",
            4,
            "正在登记工作副本并持久化工程会话",
            "deployment.import.progress.finalizing",
            false,
        );
        let result = self.finish_persisted_result(result, SemanticHistoryOperation::Import);
        control.report_with_params(
            "completed",
            IMPORT_TOTAL_STEPS,
            "导入与工程状态持久化已完成",
            "deployment.import.progress.completed",
            BTreeMap::from([
                ("artifactKind".into(), result.value.artifact_kind.to_string()),
                ("mapCount".into(), result.value.map_count.to_string()),
            ]),
            false,
        );
        Ok(result)
    }

    pub(super) fn import_artifact_inner(
        &mut self,
        request: CommandEnvelope<ImportArtifactPayload>,
        identity: Option<&MapEditorHandoffImportIdentity>,
        control: &mut TransactionalOperationControl<'_>,
    ) -> Result<CommandResult<ImportPreview>, CommandError> {
        request.validate_api_version()?;
        self.check_import_revision(request.expected_revision)?;
        let source_kind = self
            .artifact_import_providers
            .source_kind_for_hint(request.payload.format_hint.as_deref())?;
        let path = match source_kind {
            ArtifactImportSourceKind::File => canonical_file(&request.payload.artifact_path)?,
            ArtifactImportSourceKind::Directory => {
                canonical_artifact_directory(&request.payload.artifact_path)?
            }
            ArtifactImportSourceKind::FileOrDirectory => {
                canonical_native_source(&request.payload.artifact_path)?
            }
        };
        if identity.is_some() && source_kind != ArtifactImportSourceKind::File {
            return Err(CommandError::new(
                "UNSUPPORTED_HANDOFF_FORMAT",
                "地图交付只能导入 native-package-v3/v4 文件",
                false,
            ));
        }
        let handoff_snapshot = identity
            .map(|identity| {
                let snapshot_root = self
                    .working_copy_root
                    .as_ref()
                    .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
                snapshot_map_editor_handoff_artifact(&path, snapshot_root, identity)
            })
            .transpose()?;
        let import_path = handoff_snapshot
            .as_ref()
            .map(|snapshot| snapshot.path())
            .unwrap_or(path.as_path());
        let detected_kind = if source_kind == ArtifactImportSourceKind::File {
            Some(detect_artifact(import_path))
        } else {
            None
        };
        let provider = self
            .artifact_import_providers
            .resolve(request.payload.format_hint.as_deref(), detected_kind)?;
        let strict_native_source_package = provider.route == ArtifactImportRoute::NativeSource
            && path.is_file()
            && detect_artifact(&path) == ArtifactKind::NativePackage
            && probe_native_package_archive(&path)?;
        let effective_route = if strict_native_source_package {
            ArtifactImportRoute::NativePackage
        } else {
            provider.route
        };
        let effective_detected_kind = if strict_native_source_package {
            Some(ArtifactKind::NativePackage)
        } else {
            provider.detected_kind
        };
        if identity.is_some() && provider.route != ArtifactImportRoute::NativePackage {
            return Err(CommandError::new(
                "UNSUPPORTED_HANDOFF_FORMAT",
                "地图交付只能进入 native-package-v3/v4 导入 Provider",
                false,
            ));
        }
        let import_id = if let Some(identity) = identity {
            let project_root = self
                .root
                .as_deref()
                .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
            identity.import_id(project_root)?
        } else {
            request.operation_id.clone()
        };
        if self.imported_scenarios.contains_key(&import_id)
            || self.scenario_tombstones.contains_key(&import_id)
            || self.imported_event_documents.contains_key(&import_id)
            || self
                .imported_battle_entry_candidates
                .contains_key(&import_id)
            || self.managed_resources.contains(&import_id)
        {
            return Err(CommandError::new(
                if identity.is_some() {
                    "HANDOFF_IMPORT_ID_COLLISION"
                } else {
                    "DUPLICATE_OPERATION"
                },
                "导入资源 ID 已被其它受控资源占用",
                false,
            ));
        }
        if identity.is_none() && self.imported_packages.contains_key(&import_id) {
            return Err(CommandError::new(
                "DUPLICATE_OPERATION",
                "该操作 ID 已创建过工作副本",
                false,
            ));
        }
        match effective_route {
            ArtifactImportRoute::ScenarioXml => {
                return self.import_scenario_artifact(request, path, control);
            }
            ArtifactImportRoute::ScenarioEventsXml => {
                return self.import_scenario_events_artifact(request, path, control);
            }
            ArtifactImportRoute::BattleEntryCandidates => {
                return self.import_battle_entry_candidates_artifact(request, path, control);
            }
            ArtifactImportRoute::NativePackage
            | ArtifactImportRoute::Wc2Project
            | ArtifactImportRoute::NativeSource => {}
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .join("imports");
        if let Some(identity) = identity {
            self.ensure_map_editor_handoff_project_intent(
                identity,
                &import_id,
                &working_copy_root,
            )?;
            if let Some(result) = self.resume_map_editor_handoff_import(
                &request.operation_id,
                &path,
                import_path,
                identity,
                &import_id,
                &working_copy_root,
                control,
            )? {
                return Ok(result);
            }
        }
        let transaction = prepare_working_copy(&working_copy_root, &import_id)?;
        control.checkpoint(
            "reading",
            1,
            "正在读取并隔离导入制品",
            "deployment.import.progress.reading",
        )?;
        let (contract, migration_report, import_warnings) =
            if effective_route == ArtifactImportRoute::NativeSource {
                let imported = {
                    let mut publish_native_progress =
                        |progress| report_native_source_progress(control, progress);
                    extract_native_source_with_progress(
                        &path,
                        transaction.staging_root(),
                        &mut publish_native_progress,
                    )?
                };
                (
                    ProjectArtifactContract::Native(imported.contract),
                    Some(imported.report),
                    imported.warnings,
                )
            } else {
                let archive = extract_project_artifact_archive(
                    import_path,
                    transaction.staging_root(),
                    effective_detected_kind
                        .ok_or_else(|| CommandError::internal("导入 Provider 缺少制品探测类型"))?,
                )?;
                (archive.contract, None, Vec::new())
            };
        control.checkpoint(
            "verifying",
            2,
            "正在复检协议、规范模型与视口索引",
            "deployment.import.progress.verifying",
        )?;
        let source_format = contract.format_name();
        if identity.is_some_and(|identity| source_format != identity.source_format()) {
            return Err(CommandError::new(
                "UNSUPPORTED_HANDOFF_FORMAT",
                "地图交付制品版本与交付请求声明不一致",
                false,
            ));
        }
        if provider.route != ArtifactImportRoute::NativeSource
            && provider.requested_hint != "auto"
            && provider.requested_hint != source_format
        {
            return Err(CommandError::new(
                "FORMAT_HINT_MISMATCH",
                format!(
                    "格式提示与实际工程不一致：提示 {}，实际 {}",
                    provider.requested_hint, source_format
                ),
                false,
            )
            .field("formatHint"));
        }
        let canonical_maps =
            load_project_artifact_working_copy(transaction.staging_root(), &contract)?;
        let canonical_maps = canonical_maps
            .into_iter()
            .map(|map| (map.map_id, map))
            .collect::<BTreeMap<_, _>>();
        let revision = self
            .summary
            .as_ref()
            .map(|summary| summary.revision)
            .unwrap_or(0);
        let viewport_indexes = canonical_maps
            .iter()
            .map(|(&map_id, map)| Ok((map_id, ViewportIndex::build(map, revision)?)))
            .collect::<Result<BTreeMap<_, _>, CommandError>>()?;
        control.enter_commit(
            "committing",
            3,
            "正在原子提交地图工作副本",
            "deployment.import.progress.committing",
        )?;
        let working_copy_path = transaction.commit()?;
        let verified_working_copy_identity = Some(VerifiedWorkingCopyIdentity {
            sha256: directory_tree_sha256(&working_copy_path, "已验证的地图工作副本", "WORKING_COPY_VERIFICATION_FAILED")?,
            path: working_copy_path.clone(),
        });
        self.imported_packages.insert(
            import_id.clone(),
            ImportedPackage {
                source_path: path.clone(),
                source_artifact_sha256: identity.map(|identity| identity.sha256.clone()),
                working_copy_path: working_copy_path.clone(),
                verified_working_copy_identity,
                saved_working_copy_path: working_copy_path.clone(),
                deployed_working_copy_path: working_copy_path.clone(),
                native_source_cache_verified: migration_report.is_some(),
                contract: contract.clone(),
                maps: canonical_maps,
                viewport_indexes,
                migration_report: migration_report.clone(),
            },
        );
        let map_area_mask_prefetch = self
            .working_copy_root
            .as_ref()
            .zip(self.summary.as_ref())
            .and_then(|(root, summary)| {
                spawn_map_area_mask_prefetch(
                    root.join(MAP_AREA_MASK_CACHE_DIRECTORY),
                    &self.imported_packages,
                    summary.active_map_id,
                )
            });
        self.map_area_mask_prefetch = map_area_mask_prefetch;
        let imported = self
            .imported_packages
            .get(&import_id)
            .ok_or_else(|| CommandError::internal("已提交地图工作副本未登记"))?;
        Ok(project_artifact_import_result(
            request.operation_id,
            import_id,
            imported,
            revision,
            import_warnings,
        ))
    }

    fn ensure_map_editor_handoff_project_intent(
        &self,
        identity: &MapEditorHandoffImportIdentity,
        import_id: &str,
        working_copy_root: &Path,
    ) -> Result<(), CommandError> {
        for intent in scan_working_copy_intents(working_copy_root, &identity.request_prefix)? {
            if intent.operation_id != import_id {
                return Err(CommandError::new(
                    "HANDOFF_PROJECT_MISMATCH",
                    "该地图交付已在另一个工程建立工作副本意图；请重新打开原工程处理请求或恢复项",
                    false,
                ));
            }
            if intent.state == WorkingCopyIntentState::Partial {
                return Err(CommandError::new(
                    "HANDOFF_RECOVERY_REQUIRED",
                    "该地图交付存在未完成工作副本；请先在恢复中心确认或隔离该项",
                    false,
                ));
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn resume_map_editor_handoff_import(
        &mut self,
        operation_id: &str,
        source_path: &Path,
        snapshot_path: &Path,
        identity: &MapEditorHandoffImportIdentity,
        import_id: &str,
        working_copy_root: &Path,
        control: &mut TransactionalOperationControl<'_>,
    ) -> Result<Option<CommandResult<ImportPreview>>, CommandError> {
        let revision = self
            .summary
            .as_ref()
            .map(|summary| summary.revision)
            .unwrap_or(0);
        if let Some(imported) = self.imported_packages.get(import_id) {
            control.checkpoint(
                "reading",
                1,
                "正在读取已提交的地图交付工作副本",
                "deployment.import.progress.reading",
            )?;
            if imported.source_path != source_path
                || imported.source_artifact_sha256.as_deref() != Some(identity.sha256.as_str())
                || imported.contract.artifact_kind_name() != identity.format
            {
                return Err(CommandError::new(
                    "HANDOFF_IMPORT_ID_COLLISION",
                    "同一地图交付 request ID 已绑定到不同制品或工作副本",
                    false,
                ));
            }
            control.checkpoint(
                "verifying",
                2,
                "正在复检已登记地图交付的持久身份",
                "deployment.import.progress.verifying",
            )?;
            control.enter_commit(
                "committing",
                3,
                "正在复用已提交的地图交付工作副本",
                "deployment.import.progress.committing",
            )?;
            return Ok(Some(project_artifact_import_result(
                operation_id.into(),
                import_id.into(),
                imported,
                revision,
                vec![ValidationIssue::info(
                    "HANDOFF_IMPORT_REUSED",
                    "该地图交付此前已完成导入，已复用原工作副本并重试持久回执",
                )],
            )));
        }

        let Some(committed_path) = resolve_committed_working_copy(working_copy_root, import_id)?
        else {
            return Ok(None);
        };
        if self.semantic_history_resources.contains_key(import_id) {
            return Err(CommandError::new(
                "HANDOFF_IMPORT_ID_COLLISION",
                "地图交付资源只存在于语义历史而未恢复到当前会话",
                false,
            ));
        }
        control.checkpoint(
            "reading",
            1,
            "正在读取崩溃前已原子提交的地图交付工作副本",
            "deployment.import.progress.reading",
        )?;
        let source_inspection =
            inspect_project_artifact_archive(snapshot_path, ArtifactKind::NativePackage)?;
        if source_inspection.contract.artifact_kind_name() != identity.format {
            return Err(CommandError::new(
                "UNSUPPORTED_HANDOFF_FORMAT",
                "地图交付制品版本与交付请求声明不一致",
                false,
            ));
        }
        let (contract, maps) =
            inspect_project_artifact_working_copy(&committed_path, identity.source_format())?;
        if contract != source_inspection.contract {
            return Err(CommandError::new(
                "HANDOFF_IMPORT_ID_COLLISION",
                "已提交工作副本与当前地图交付制品合同不一致",
                false,
            ));
        }
        let maps = maps
            .into_iter()
            .map(|map| (map.map_id, map))
            .collect::<BTreeMap<_, _>>();
        let viewport_indexes = maps
            .iter()
            .map(|(&map_id, map)| Ok((map_id, ViewportIndex::build(map, revision)?)))
            .collect::<Result<BTreeMap<_, _>, CommandError>>()?;
        control.checkpoint(
            "verifying",
            2,
            "正在复检已提交地图交付的协议、库存与视口索引",
            "deployment.import.progress.verifying",
        )?;
        let imported = ImportedPackage {
            source_path: source_path.to_path_buf(),
            source_artifact_sha256: Some(identity.sha256.clone()),
            working_copy_path: committed_path.clone(),
            verified_working_copy_identity: None,
            saved_working_copy_path: committed_path.clone(),
            deployed_working_copy_path: committed_path,
            native_source_cache_verified: false,
            contract,
            maps,
            viewport_indexes,
            migration_report: None,
        };
        control.enter_commit(
            "committing",
            3,
            "正在接管已提交的地图交付工作副本",
            "deployment.import.progress.committing",
        )?;
        self.imported_packages.insert(import_id.into(), imported);
        let imported = self
            .imported_packages
            .get(import_id)
            .ok_or_else(|| CommandError::internal("已接管地图工作副本未登记"))?;
        Ok(Some(project_artifact_import_result(
            operation_id.into(),
            import_id.into(),
            imported,
            revision,
            vec![ValidationIssue::info(
                "HANDOFF_IMPORT_RECOVERED",
                "已接管崩溃前原子提交的地图交付工作副本，未创建重复地图",
            )],
        )))
    }

    pub(super) fn import_scenario_artifact(
        &mut self,
        request: CommandEnvelope<ImportArtifactPayload>,
        path: PathBuf,
        control: &mut TransactionalOperationControl<'_>,
    ) -> Result<CommandResult<ImportPreview>, CommandError> {
        control.checkpoint(
            "reading",
            1,
            "正在读取场景 XML 与运行证据",
            "deployment.import.progress.reading",
        )?;
        let source_inspection = inspect_scenario_xml(&path)?;
        let source_root = path.parent().ok_or_else(|| {
            CommandError::new("INVALID_SCENARIO_XML", "场景 XML 缺少父目录", false)
        })?;
        let source_baseline_sha256 = source_inspection
            .scenario
            .areas_enable
            .as_deref()
            .map(|name| {
                scenario_owned_source_fingerprint(
                    source_root,
                    &source_inspection.contract.file_name,
                    name,
                )
            })
            .transpose()?;
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .join("imports");
        let transaction = prepare_working_copy(&working_copy_root, &request.operation_id)?;
        let bytes = fs::read(&path).map_err(|error| {
            CommandError::new("READ_FAILED", format!("无法读取场景 XML：{error}"), true)
        })?;
        write_atomic(
            &transaction
                .staging_root()
                .join(&source_inspection.contract.file_name),
            &bytes,
        )?;
        for state in read_scenario_runtime_state_files(
            source_root,
            &source_inspection.contract.runtime_evidence,
        )? {
            write_atomic(
                &transaction.staging_root().join(&state.relative_path),
                &state.bytes,
            )?;
        }
        control.checkpoint(
            "verifying",
            2,
            "正在复检场景 XML 与运行语义",
            "deployment.import.progress.verifying",
        )?;
        let inspection = inspect_scenario_xml(
            &transaction
                .staging_root()
                .join(&source_inspection.contract.file_name),
        )?;
        if inspection != source_inspection {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "场景 XML 进入受控工作副本后身份发生变化",
                false,
            ));
        }
        let revision = self
            .summary
            .as_ref()
            .map(|summary| summary.revision)
            .unwrap_or(0);
        let scenario = inspection.scenario.clone();
        let scenario_mode = scenario.mode;
        let eligibility = inspection.world_wrap_eligibility.clone();
        let area_enable_state = inspection.area_enable_state.clone();
        let mut warnings = vec![ValidationIssue::info(
            "SCENARIO_XML_CONTROLLED_COPY",
            "场景 XML 与可用运行证据已进入 SHA-256 锁定的受控工作副本；源文件保持只读",
        )];
        if scenario.world_wrap && !eligibility.eligible {
            warnings.push(ValidationIssue::warning(
                "SCENARIO_WORLD_WRAP_INELIGIBLE",
                format!(
                    "场景已请求地图循环，但 WC2 会拒绝启用：{}",
                    world_wrap_blocked_message(&eligibility)
                ),
            ));
        }
        control.enter_commit(
            "committing",
            3,
            "正在原子提交场景工作副本",
            "deployment.import.progress.committing",
        )?;
        let working_copy_path = transaction.commit()?;
        let import_id = request.operation_id.clone();
        self.imported_scenarios.insert(
            import_id.clone(),
            ImportedScenario {
                source_path: path.clone(),
                working_copy_path: working_copy_path.clone(),
                saved_working_copy_path: working_copy_path.clone(),
                deployed_working_copy_path: working_copy_path.clone(),
                source_baseline_sha256,
                contract: inspection.contract,
                scenario: scenario.clone(),
                world_wrap_eligibility: eligibility.clone(),
                area_enable_state: area_enable_state.clone(),
            },
        );
        self.capture_scenario_import_snapshot(&import_id);
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision,
            value: ImportPreview {
                import_id,
                artifact_path: path.to_string_lossy().into_owned(),
                artifact_kind: "remake-scenario-xml".into(),
                working_copy_path: working_copy_path.to_string_lossy().into_owned(),
                map_ids: vec![scenario.map_id],
                grid_sizes: Vec::new(),
                map_count: 0,
                maps: Vec::new(),
                scenario: Some(scenario),
                scenario_world_wrap_eligibility: Some(eligibility.clone()),
                scenario_area_enable_state: area_enable_state.clone(),
                scenario_events: None,
                event_assets: Vec::new(),
                event_popup_layout: None,
                migration_report: None,
                capabilities: scenario_capabilities(
                    scenario_mode,
                    &eligibility,
                    area_enable_state.as_ref(),
                ),
            },
            warnings,
        })
    }

    pub(super) fn import_scenario_events_artifact(
        &mut self,
        request: CommandEnvelope<ImportArtifactPayload>,
        path: PathBuf,
        control: &mut TransactionalOperationControl<'_>,
    ) -> Result<CommandResult<ImportPreview>, CommandError> {
        control.checkpoint(
            "reading",
            1,
            "正在读取事件 XML 与媒体资产",
            "deployment.import.progress.reading",
        )?;
        let source_inspection = inspect_scenario_events_xml(&path)?;
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .join("imports");
        let transaction = prepare_working_copy(&working_copy_root, &request.operation_id)?;
        let bytes = fs::read(&path).map_err(|error| {
            CommandError::new("READ_FAILED", format!("无法读取事件 XML：{error}"), true)
        })?;
        write_atomic(
            &transaction
                .staging_root()
                .join(&source_inspection.contract.file_name),
            &bytes,
        )?;
        let source_root = path
            .parent()
            .ok_or_else(|| CommandError::new("UNSAFE_PATH", "事件 XML 缺少资产根目录", false))?;
        for asset in &source_inspection.contract.assets {
            let bytes = read_verified_scenario_event_asset(source_root, asset)?;
            let target = event_asset_path(transaction.staging_root(), &asset.relative_path)?;
            write_atomic(&target, &bytes)?;
        }
        control.checkpoint(
            "verifying",
            2,
            "正在复检事件语义、媒体合同与弹窗布局",
            "deployment.import.progress.verifying",
        )?;
        let inspection = inspect_scenario_events_xml(
            &transaction
                .staging_root()
                .join(&source_inspection.contract.file_name),
        )?;
        if inspection != source_inspection {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "事件 XML 进入受控工作副本后身份发生变化",
                false,
            ));
        }
        let revision = self
            .summary
            .as_ref()
            .map(|summary| summary.revision)
            .unwrap_or(0);
        let document = inspection.document.clone();
        let popup_layout = inspection.popup_layout.clone();
        let source_baseline_sha256 = Some(scenario_events_source_fingerprint(
            &source_inspection.contract,
        ));
        let semantic_issues =
            validate_scenario_event_bundle(&document, &inspection.contract, popup_layout.as_ref());
        let event_assets = inspection.contract.assets.clone();
        control.enter_commit(
            "committing",
            3,
            "正在原子提交事件工作副本",
            "deployment.import.progress.committing",
        )?;
        let working_copy_path = transaction.commit()?;
        let import_id = request.operation_id.clone();
        self.imported_event_documents.insert(
            import_id.clone(),
            ImportedEventDocument {
                source_path: path.clone(),
                working_copy_path: working_copy_path.clone(),
                saved_working_copy_path: working_copy_path.clone(),
                deployed_working_copy_path: working_copy_path.clone(),
                source_baseline_sha256,
                contract: inspection.contract,
                document: document.clone(),
                popup_layout: popup_layout.clone(),
            },
        );
        self.capture_imported_event_reset_baselines(&import_id);
        let mut warnings = vec![ValidationIssue::info(
            "SCENARIO_EVENTS_CONTROLLED_COPY",
            "scenario_events.xml 已进入 SHA-256 锁定的受控工作副本；源文件保持只读",
        )];
        warnings.extend(semantic_issues);
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision,
            value: ImportPreview {
                import_id,
                artifact_path: path.to_string_lossy().into_owned(),
                artifact_kind: "remake-scenario-events-xml".into(),
                working_copy_path: working_copy_path.to_string_lossy().into_owned(),
                map_ids: Vec::new(),
                grid_sizes: Vec::new(),
                map_count: 0,
                maps: Vec::new(),
                scenario: None,
                scenario_world_wrap_eligibility: None,
                scenario_area_enable_state: None,
                scenario_events: Some(document),
                event_assets,
                event_popup_layout: popup_layout,
                migration_report: None,
                capabilities: event_capabilities(),
            },
            warnings,
        })
    }

    pub(super) fn import_battle_entry_candidates_artifact(
        &mut self,
        request: CommandEnvelope<ImportArtifactPayload>,
        path: PathBuf,
        control: &mut TransactionalOperationControl<'_>,
    ) -> Result<CommandResult<ImportPreview>, CommandError> {
        let imports_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .join("imports");
        control.checkpoint(
            "reading",
            1,
            "正在读取战役入口候选清单与图片",
            "deployment.import.progress.reading",
        )?;
        let prepared = prepare_candidate_bundle(&path, &imports_root, &request.operation_id)?;
        control.checkpoint(
            "verifying",
            2,
            "战役入口候选已通过格式与哈希复检",
            "deployment.import.progress.verifying",
        )?;
        control.enter_commit(
            "committing",
            3,
            "正在原子提交战役入口候选工作副本",
            "deployment.import.progress.committing",
        )?;
        let imported = prepared.commit()?;
        let revision = self
            .summary
            .as_ref()
            .map(|summary| summary.revision)
            .unwrap_or(0);
        let import_id = request.operation_id.clone();
        let working_copy_path = imported.working_copy_path.clone();
        let source_root = imported.source_root.clone();
        self.imported_battle_entry_candidates
            .insert(import_id.clone(), imported);
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision,
            value: ImportPreview {
                import_id,
                artifact_path: source_root.to_string_lossy().into_owned(),
                artifact_kind: BATTLE_ENTRY_CANDIDATES_FORMAT.into(),
                working_copy_path: working_copy_path.to_string_lossy().into_owned(),
                map_ids: Vec::new(),
                grid_sizes: Vec::new(),
                map_count: 0,
                maps: Vec::new(),
                scenario: None,
                scenario_world_wrap_eligibility: None,
                scenario_area_enable_state: None,
                scenario_events: None,
                event_assets: Vec::new(),
                event_popup_layout: None,
                migration_report: None,
                capabilities: vec![CapabilityEntry {
                    capability: "battle-entry-candidate-set-v1".into(),
                    status: CapabilityStatus::Supported,
                    message: "一个按钮与六种语言标题已进入 SHA-256 锁定的临时候选工作副本".into(),
                }],
            },
            warnings: vec![ValidationIssue::info(
                "BATTLE_ENTRY_CANDIDATES_CONTROLLED_COPY",
                "战役入口候选已隔离导入；候选本身不会部署，只有完整场景生命周期事务可以采用",
            )],
        })
    }

    pub fn execute_command(
        &mut self,
        request: CommandEnvelope<EditorCommand>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        let revision_before = self.project_summary()?.revision;
        let read_only_plan = matches!(&request.payload, EditorCommand::PlanScenarioCountryStructure { .. });
        let refresh_commander_references =
            command_affects_commander_reference_index(&request.payload);
        let operation_kind = match &request.payload {
            EditorCommand::SaveCheckpoint
            | EditorCommand::SaveImportCheckpoint { .. }
            | EditorCommand::SaveCampaignCardCompositionCheckpoint { .. } => {
                SemanticHistoryOperation::Save
            }
            EditorCommand::PlanScenarioCountryStructure { .. } => {
                SemanticHistoryOperation::StateTransition
            }
            _ => SemanticHistoryOperation::PendingRecord,
        };
        let mut result = self.execute_command_inner(request)?;
        result.value.managed_resources = self.managed_resources.descriptors();
        if read_only_plan { return Ok(result); }
        if refresh_commander_references {
            self.append_commander_reference_index_update(&mut result.value);
        }
        let operation = match operation_kind {
            SemanticHistoryOperation::PendingRecord if result.revision == revision_before => {
                SemanticHistoryOperation::StateTransition
            }
            SemanticHistoryOperation::PendingRecord => self
                .history
                .peek_undo()
                .and_then(|slot| slot.resident.as_deref())
                .filter(|edit| edit.edit_id == result.operation_id)
                .map(SemanticHistoryOperation::record)
                .ok_or_else(|| CommandError::internal("语义命令提交后缺少对应 History 条目"))?,
            operation => operation,
        };
        Ok(self.finish_persisted_result(result, operation))
    }

    pub(super) fn execute_command_inner(
        &mut self,
        request: CommandEnvelope<EditorCommand>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let current = self.project_summary()?;
        match request.payload {
            EditorCommand::SaveCheckpoint => {
                for imported in self.imported_packages.values_mut() {
                    imported.saved_working_copy_path = imported.working_copy_path.clone();
                }
                for imported in self.imported_scenarios.values_mut() {
                    imported.saved_working_copy_path = imported.working_copy_path.clone();
                }
                for imported in self.scenario_tombstones.values_mut() {
                    imported.saved_working_copy_path = imported.working_copy_path.clone();
                }
                for imported in self.imported_event_documents.values_mut() {
                    imported.saved_working_copy_path = imported.working_copy_path.clone();
                }
                self.managed_resources.checkpoint_all();
                self.deploy_plans.clear();
                let mut next = current;
                next.dirty = false;
                next.dirty_import_ids.clear();
                next.pending_deployment_import_ids = self.pending_deployment_import_ids();
                self.summary = Some(next.clone());
                Ok(CommandResult {
                    operation_id: request.operation_id,
                    revision: next.revision,
                    value: change_set(&next, Vec::new(), Vec::new()),
                    warnings: Vec::new(),
                })
            }
            EditorCommand::SaveImportCheckpoint { import_id } => {
                self.save_import_checkpoint(request.operation_id, current, import_id)
            }
            EditorCommand::SaveCampaignCardCompositionCheckpoint { import_id } => self
                .save_campaign_card_composition_checkpoint(
                    request.operation_id,
                    current,
                    import_id,
                ),
            EditorCommand::UpdateArea {
                import_id,
                map_id,
                area_id,
                patch,
            } => self.update_area(
                request.operation_id,
                current,
                import_id,
                map_id,
                area_id,
                patch,
            ),
            EditorCommand::SetAreaLink { import_id, map_id, from_area_id, to_area_id, mode } =>
                self.set_area_link(request.operation_id, current, import_id, map_id, from_area_id, to_area_id, mode),
            EditorCommand::SetAreaPassage { import_id, map_id, from_area_id, to_area_id, mode } =>
                self.set_area_passage(request.operation_id, current, import_id, map_id, from_area_id, to_area_id, mode),
            EditorCommand::SetAreaEdgeBlocked {
                import_id,
                map_id,
                left_area_id,
                right_area_id,
                blocked,
            } => self.set_area_edge_blocked(
                request.operation_id,
                current,
                import_id,
                map_id,
                left_area_id,
                right_area_id,
                blocked,
            ),
            EditorCommand::SetAreaPhysicalEdge {
                import_id,
                map_id,
                left_area_id,
                right_area_id,
                connected,
            } => self.set_area_physical_edge(
                request.operation_id,
                current,
                import_id,
                map_id,
                left_area_id,
                right_area_id,
                connected,
            ),
            EditorCommand::ReassignAreaCells {
                import_id,
                map_id,
                target_area_id,
                runs,
            } => self.reassign_area_cells(
                request.operation_id,
                current,
                import_id,
                map_id,
                target_area_id,
                runs,
            ),
            EditorCommand::ResizeMap {
                import_id,
                map_id,
                width,
                height,
            } => self.resize_map(
                request.operation_id,
                current,
                import_id,
                map_id,
                width,
                height,
            ),
            EditorCommand::SetMapWrapX {
                import_id,
                map_id,
                wrap_x,
            } => self.set_map_wrap_x(request.operation_id, current, import_id, map_id, wrap_x),
            EditorCommand::ReplaceMapPresentation {
                import_id,
                map_id,
                presentation,
            } => self.replace_map_presentation(
                request.operation_id,
                current,
                import_id,
                map_id,
                *presentation,
            ),
            EditorCommand::ReplaceMapAnnotations {
                import_id,
                map_id,
                annotations,
            } => self.replace_map_annotations(
                request.operation_id,
                current,
                import_id,
                map_id,
                annotations,
            ),
            EditorCommand::PutMapAnnotationAsset {
                import_id,
                map_id,
                source_path,
            } => self.put_map_annotation_asset(
                request.operation_id,
                current,
                import_id,
                map_id,
                source_path,
            ),
            EditorCommand::ReplaceMapPresentationAsset {
                import_id,
                map_id,
                target,
                source_path,
            } => self.replace_map_presentation_asset(
                request.operation_id,
                current,
                import_id,
                map_id,
                target,
                source_path,
            ),
            EditorCommand::CreateScenario {
                mode,
                map_id,
                title,
                series,
                thumbnail_source_path,
            } => self.create_scenario(
                request.operation_id,
                current,
                crate::scenario_lifecycle::ScenarioCreationSpec {
                    mode,
                    map_id,
                    title,
                    series,
                    entry_asset_import_id: None,
                    thumbnail_source_path: thumbnail_source_path.map(PathBuf::from),
                },
            ),
            EditorCommand::CreateBattleScenario {
                map_id,
                title,
                series,
                entry_asset_import_id,
            } => self.create_battle_scenario(
                request.operation_id,
                current,
                map_id,
                title,
                series,
                entry_asset_import_id,
            ),
            EditorCommand::DeleteScenario {
                import_id,
                scenario_id,
                confirm,
            } => self.delete_scenario(
                request.operation_id,
                current,
                import_id,
                scenario_id,
                confirm,
            ),
            EditorCommand::ResetScenarioToImportedSnapshot {
                import_id,
                scenario_id,
                confirm,
            } => self.reset_scenario_to_imported_snapshot(
                request.operation_id,
                current,
                import_id,
                scenario_id,
                confirm,
            ),
            EditorCommand::SwitchScenarioMap { import_id, scenario_id, map_id, confirm } =>
                self.switch_scenario_map(request.operation_id, current, import_id, scenario_id, map_id, confirm),
            EditorCommand::ReplaceScenarioAreaObjects {
                import_id,
                scenario_id,
                area_id,
                state,
            } => self.replace_scenario_area_objects(
                request.operation_id,
                current,
                import_id,
                scenario_id,
                area_id,
                state,
            ),
            EditorCommand::ApplyScenarioAreaBatch {
                import_id,
                scenario_id,
                operation,
            } => self.apply_scenario_area_batch(
                request.operation_id,
                current,
                import_id,
                scenario_id,
                operation,
            ),
            EditorCommand::SetScenarioAreaCountry {
                import_id,
                scenario_id,
                area_id,
                country_id,
            } => self.set_scenario_area_country(
                request.operation_id,
                current,
                import_id,
                scenario_id,
                area_id,
                country_id,
            ),
            EditorCommand::SetScenarioAreaEnabled {
                import_id,
                scenario_id,
                area_id,
                enabled,
            } => self.set_scenario_area_enabled(
                request.operation_id,
                current,
                import_id,
                scenario_id,
                area_id,
                enabled,
            ),
            EditorCommand::PaintScenarioAreas {
                import_id,
                scenario_id,
                area_ids,
                country_id,
            } => self.paint_scenario_areas(
                request.operation_id,
                current,
                import_id,
                scenario_id,
                area_ids,
                country_id,
            ),
            EditorCommand::ReplaceScenarioDialogues {
                import_id,
                scenario_id,
                dialogues,
            } => self.replace_scenario_dialogues(
                request.operation_id,
                current,
                import_id,
                scenario_id,
                dialogues,
            ),
            EditorCommand::ReplaceScenarioDialoguesAndLocalizations {
                import_id,
                scenario_id,
                dialogues,
                localization_updates,
            } => self.replace_scenario_dialogues_and_localizations(
                request.operation_id,
                current,
                import_id,
                scenario_id,
                dialogues,
                localization_updates,
            ),
            EditorCommand::ReplaceScenarioDiplomacy {
                import_id,
                scenario_id,
                diplomacy,
            } => self.replace_scenario_diplomacy(
                request.operation_id,
                current,
                import_id,
                scenario_id,
                diplomacy,
            ),
            EditorCommand::SetScenarioMaintenance {
                import_id,
                scenario_id,
                maintenance,
                inherit_money,
                inherit_industry,
            } => self.set_scenario_maintenance(
                request.operation_id,
                current,
                crate::workspace_scenario_editing::ScenarioMaintenanceMutationRequest {
                    import_id,
                    scenario_id,
                    maintenance: *maintenance,
                    inherit_money,
                    inherit_industry,
                },
            ),
            EditorCommand::SetScenarioTaxRules {
                import_id,
                scenario_id,
                tax_rules,
            } => self.set_scenario_tax_rules(
                request.operation_id,
                current,
                import_id,
                scenario_id,
                *tax_rules,
            ),
            EditorCommand::ApplyScenarioTaxBatch {
                import_id,
                scenario_id,
                map_import_id,
                map_id,
                selector,
                operation,
            } => self.apply_scenario_tax_batch(
                request.operation_id,
                current,
                import_id,
                scenario_id,
                map_import_id,
                map_id,
                selector,
                operation,
            ),
            EditorCommand::ApplyMapEconomyBatch {
                import_id,
                map_id,
                scenario_import_id,
                scenario_id,
                selector,
                operation,
            } => self.apply_map_economy_batch(
                request.operation_id,
                current,
                import_id,
                map_id,
                scenario_import_id,
                scenario_id,
                selector,
                operation,
            ),
            EditorCommand::SetScenarioWorldWrap {
                import_id,
                scenario_id,
                enabled,
                inherit,
            } => self.set_scenario_world_wrap(
                request.operation_id,
                current,
                import_id,
                scenario_id,
                enabled,
                inherit,
            ),
            EditorCommand::PlanScenarioCountryStructure {
                import_id,
                scenario_id,
                change,
            } => self.plan_scenario_country_structure(
                request.operation_id,
                current,
                import_id,
                scenario_id,
                *change,
                None,
            ),
            EditorCommand::ApplyScenarioCountryStructure {
                import_id,
                scenario_id,
                change,
            } => self.apply_scenario_country_structure(
                request.operation_id,
                current,
                import_id,
                scenario_id,
                *change,
            ),
            EditorCommand::PutScenarioCountry {
                import_id,
                scenario_id,
                original_id,
                country,
            } => self.put_scenario_country(
                request.operation_id,
                current,
                import_id,
                scenario_id,
                original_id,
                *country,
            ),
            EditorCommand::SetScenarioCountriesAlliance {
                import_id,
                scenario_id,
                country_ids,
                alliance,
            } => self.set_scenario_countries_alliance(
                request.operation_id,
                current,
                import_id,
                scenario_id,
                country_ids,
                alliance,
            ),
            EditorCommand::RemoveScenarioCountry {
                import_id,
                scenario_id,
                country_id,
                clear_owned_areas,
            } => self.remove_scenario_country(
                request.operation_id,
                current,
                import_id,
                scenario_id,
                country_id,
                clear_owned_areas,
            ),
            EditorCommand::SetArmyCombatRules { import_id, rules } => self.mutate_army_definitions(
                request.operation_id, current, import_id, ArmyDefinitionMutation::SetCombatRules { rules },
            ),
            EditorCommand::PutArmyDefinition {
                import_id,
                original,
                placement,
            } => self.mutate_army_definitions(
                request.operation_id,
                current,
                import_id,
                ArmyDefinitionMutation::Put {
                    original,
                    placement: *placement,
                },
            ),
            EditorCommand::CloneArmyDefinition {
                import_id,
                source,
                target,
            } => self.mutate_army_definitions(
                request.operation_id,
                current,
                import_id,
                ArmyDefinitionMutation::Clone { source, target },
            ),
            EditorCommand::RemoveArmyCountry { import_id, country_id } => self.mutate_army_definitions(
                request.operation_id, current, import_id, ArmyDefinitionMutation::RemoveCountry { country_id },
            ),
            EditorCommand::RemoveArmyDefinition {
                import_id,
                identity,
            } => self.mutate_army_definitions(
                request.operation_id,
                current,
                import_id,
                ArmyDefinitionMutation::Remove { identity },
            ),
            EditorCommand::SetArmyDefinitionCountries {
                import_id,
                source,
                country_ids,
            } => self.mutate_army_definitions(
                request.operation_id,
                current,
                import_id,
                ArmyDefinitionMutation::SetCountries {
                    source,
                    country_ids,
                },
            ),
            EditorCommand::PutCardDefinition {
                import_id,
                original,
                placement,
            } => self.mutate_card_definitions(
                request.operation_id,
                current,
                import_id,
                CardDefinitionMutation::Put {
                    original,
                    placement,
                },
            ),
            EditorCommand::CloneCardDefinition {
                import_id,
                source,
                target,
            } => self.mutate_card_definitions(
                request.operation_id,
                current,
                import_id,
                CardDefinitionMutation::Clone { source, target },
            ),
            EditorCommand::RemoveCardDefinition {
                import_id,
                identity,
            } => self.mutate_card_definitions(
                request.operation_id,
                current,
                import_id,
                CardDefinitionMutation::Remove { identity },
            ),
            EditorCommand::SetCardDefinitionCountries {
                import_id,
                source,
                country_ids,
            } => self.mutate_card_definitions(
                request.operation_id,
                current,
                import_id,
                CardDefinitionMutation::SetCountries {
                    source,
                    country_ids,
                },
            ),
            EditorCommand::ReorderCardDefinitions {
                import_id,
                country_id,
                ordered_identities,
            } => self.mutate_card_definitions(
                request.operation_id,
                current,
                import_id,
                CardDefinitionMutation::Reorder {
                    country_id,
                    ordered_identities,
                },
            ),
            EditorCommand::PutCardVisual {
                import_id,
                card_identity,
                source_path,
                complete_card,
            } => self.put_card_visual(
                request.operation_id,
                current,
                import_id,
                card_identity,
                PathBuf::from(source_path),
                complete_card,
            ),
            EditorCommand::ReplaceCardUiLayout { import_id, layout } => self.mutate_card_ui(
                request.operation_id,
                current,
                import_id,
                CardUiMutation::ReplaceLayout(layout),
            ),
            EditorCommand::PutCardUiAsset {
                import_id,
                slot,
                source_path,
            } => self.mutate_card_ui(
                request.operation_id,
                current,
                import_id,
                CardUiMutation::PutAsset {
                    slot,
                    source_path: PathBuf::from(source_path),
                },
            ),
            EditorCommand::RemoveCardUiAsset { import_id, slot } => self.mutate_card_ui(
                request.operation_id,
                current,
                import_id,
                CardUiMutation::RemoveAsset { slot },
            ),
            EditorCommand::PutCardUiTitleAssets {
                import_id,
                card_id,
                background_source_path,
                text_source_path,
            } => self.mutate_card_ui(
                request.operation_id,
                current,
                import_id,
                CardUiMutation::PutTitleAssets {
                    card_id,
                    background_source_path: PathBuf::from(background_source_path),
                    text_source_path: PathBuf::from(text_source_path),
                },
            ),
            EditorCommand::GenerateCardUiTitleAssets {
                import_id,
                card_identity,
                source,
                title_text,
                style,
                renderer_identity,
                text_png_bytes,
            } => self.generate_card_ui_title_assets(
                request.operation_id,
                current,
                import_id,
                card_identity,
                source,
                title_text,
                style,
                renderer_identity,
                text_png_bytes,
            ),
            EditorCommand::RemoveCardUiTitleAssets { import_id, card_id } => self.mutate_card_ui(
                request.operation_id,
                current,
                import_id,
                CardUiMutation::RemoveTitleAssets { card_id },
            ),
            EditorCommand::ReplaceMainHudLayout { import_id, layout } => self.mutate_main_hud(
                request.operation_id,
                current,
                import_id,
                MainHudMutation::ReplaceLayout(layout),
            ),
            EditorCommand::PutMainHudAsset {
                import_id,
                element,
                source_path,
                country_target,
            } => self.mutate_main_hud(
                request.operation_id,
                current,
                import_id,
                MainHudMutation::PutAsset {
                    element,
                    source_path: PathBuf::from(source_path),
                    country_target,
                },
            ),
            EditorCommand::RemoveMainHudAsset { import_id, element, country_target } => self.mutate_main_hud(
                request.operation_id,
                current,
                import_id,
                MainHudMutation::RemoveAsset { element, country_target },
            ),
            EditorCommand::ReplaceMainMenuBackgrounds {
                import_id,
                source_path,
            } => self.mutate_main_menu_backgrounds(
                request.operation_id,
                current,
                import_id,
                Some(PathBuf::from(source_path)),
            ),
            EditorCommand::RestoreMainMenuBackgrounds { import_id } => {
                self.mutate_main_menu_backgrounds(request.operation_id, current, import_id, None)
            }
            EditorCommand::ReplaceMainMenuTitleAtlases {
                import_id,
                source_path,
            } => self.mutate_main_menu_title_atlases(
                request.operation_id,
                current,
                import_id,
                MainMenuTitleAtlasMutation::ReplaceImage(PathBuf::from(source_path)),
            ),
            EditorCommand::RestoreMainMenuTitleAtlases { import_id } => self
                .mutate_main_menu_title_atlases(
                    request.operation_id,
                    current,
                    import_id,
                    MainMenuTitleAtlasMutation::RestoreImage,
                ),
            EditorCommand::SetMainMenuLayout { import_id, layout } => self
                .mutate_main_menu_title_atlases(
                    request.operation_id,
                    current,
                    import_id,
                    MainMenuTitleAtlasMutation::SetLayout(layout),
                ),
            EditorCommand::PutMainMenuElementVisual {
                import_id,
                element,
                source_path,
            } => self.mutate_main_menu_element_visual(
                request.operation_id,
                current,
                import_id,
                element,
                Some(PathBuf::from(source_path)),
            ),
            EditorCommand::RestoreMainMenuElementVisual { import_id, element } => self
                .mutate_main_menu_element_visual(
                    request.operation_id,
                    current,
                    import_id,
                    element,
                    None,
                ),
            EditorCommand::ReplaceGeneralPortrait {
                import_id,
                name,
                source_path,
            } => self.mutate_general_portraits(
                request.operation_id,
                current,
                import_id,
                GeneralPortraitMutation::Replace {
                    name,
                    source_path: PathBuf::from(source_path),
                },
            ),
            EditorCommand::AddGeneralPortrait {
                import_id,
                name,
                source_path,
            } => self.mutate_general_portraits(
                request.operation_id,
                current,
                import_id,
                GeneralPortraitMutation::Add {
                    name,
                    source_path: PathBuf::from(source_path),
                },
            ),
            EditorCommand::PutCountryVisualSprite {
                import_id,
                descriptor_file,
                sprite_name,
                template_sprite_name,
                source_path,
                source_kind,
                width,
                height,
                reference_x,
                reference_y,
                reference_alignment,
            } => {
                let invalid = |message: &str, field: &str| {
                    CommandError::new("INVALID_COMMAND", message, false).field(field)
                };
                let (source_path, source_transform) = match source_kind {
                    Some(domain::CountryVisualSpriteSourceKind::CurrentSprite) => {
                        if source_path.is_some() {
                            return Err(invalid("调整当前兵模尺寸时不能同时指定图片", "sourcePath"));
                        }
                        if width.is_none() || height.is_none() {
                            return Err(invalid("调整兵模尺寸必须同时提供宽度和高度", "width"));
                        }
                        (PathBuf::new(), adapters::CountryVisualSourceTransform::ResizeExisting)
                    }
                    Some(domain::CountryVisualSpriteSourceKind::File) | None => {
                        let path = source_path
                            .filter(|path| !path.trim().is_empty())
                            .ok_or_else(|| invalid("请选择要导入的图片", "sourcePath"))?;
                        (PathBuf::from(path), match reference_alignment {
                            Some(domain::CountryVisualReferenceAlignment::VisibleCenterX) => {
                                adapters::CountryVisualSourceTransform::StretchCenteredReference
                            }
                            None => adapters::CountryVisualSourceTransform::Stretch,
                        })
                    }
                };
                self.mutate_country_visual_sprite(
                    request.operation_id,
                    current,
                    import_id,
                    CountryVisualSpriteMutation {
                        descriptor_file,
                        sprite_name,
                        template_sprite_name,
                        source_path,
                        width,
                        height,
                        reference_x,
                        reference_y,
                        source_transform,
                    },
                )
            }
            EditorCommand::RemoveCountryVisualSprite {
                import_id,
                descriptor_file,
                sprite_name,
            } => self.remove_country_visual_sprite(
                request.operation_id,
                current,
                import_id,
                CountryVisualSpriteRemoval {
                    descriptor_file,
                    sprite_name,
                },
            ),
            EditorCommand::PutCountryFlagVisual {
                import_id,
                country_id,
                source_path,
            } => self.mutate_country_flag_visual(
                request.operation_id,
                current,
                import_id,
                country_id,
                PathBuf::from(source_path),
            ),
            EditorCommand::ReplaceCommanderDefinition {
                import_id,
                definition,
            } => self.mutate_commander_definition(
                request.operation_id,
                current,
                import_id,
                CommanderDefinitionMutation::Replace(*definition),
            ),
            EditorCommand::AddCommanderDefinition {
                import_id,
                definition,
            } => self.mutate_commander_definition(
                request.operation_id,
                current,
                import_id,
                CommanderDefinitionMutation::Add(*definition),
            ),
            EditorCommand::RenameCommanderIdentity {
                import_id,
                current_name,
                new_name,
            } => self.rename_commander_identity(
                request.operation_id,
                current,
                import_id,
                current_name,
                new_name,
            ),
            EditorCommand::ReplaceCampaignCardCompleteImage {
                import_id,
                series,
                source_path,
            } => self.mutate_campaign_card_atlases(
                request.operation_id,
                current,
                import_id,
                series,
                PathBuf::from(source_path),
            ),
            EditorCommand::PutConquestButtonVisual {
                import_id,
                index,
                source_path,
            } => self.mutate_conquest_button_visual(
                request.operation_id,
                current,
                import_id,
                index,
                PathBuf::from(source_path),
            ),
            EditorCommand::PutConquestBackground {
                import_id,
                index,
                source_path,
            } => self.mutate_conquest_background(
                request.operation_id,
                current,
                import_id,
                index,
                PathBuf::from(source_path),
            ),
            EditorCommand::SetCampaignCardComposition {
                import_id,
                series,
                title,
                time_text,
                text_mode,
                renderer_identity,
                title_png_bytes,
                time_png_bytes,
                clean_base_path,
            } => self.set_campaign_card_composition(
                request.operation_id,
                current,
                import_id,
                series,
                title,
                time_text,
                text_mode,
                renderer_identity,
                title_png_bytes,
                time_png_bytes,
                clean_base_path.map(PathBuf::from),
            ),
            EditorCommand::ReplaceBattleEntryButton {
                import_id,
                identity,
                source_path,
            } => self.mutate_battle_entry_atlases(
                request.operation_id,
                current,
                import_id,
                identity,
                BattleEntryAtlasMutation::Button {
                    source_path: PathBuf::from(source_path),
                },
            ),
            EditorCommand::ReplaceBattleEntryTitle {
                import_id,
                identity,
                locale,
                source_path,
            } => self.mutate_battle_entry_atlases(
                request.operation_id,
                current,
                import_id,
                identity,
                BattleEntryAtlasMutation::Title {
                    locale,
                    source_path: PathBuf::from(source_path),
                },
            ),
            EditorCommand::GenerateBattleEntryTitle {
                import_id,
                identity,
                locale,
                source,
                title_text,
                expected_sprite,
                template_sprite,
                renderer_identity,
                png_bytes,
            } => self.mutate_battle_entry_atlases(
                request.operation_id,
                current,
                import_id,
                identity,
                BattleEntryAtlasMutation::GeneratedTitle {
                    locale,
                    source,
                    title_text,
                    expected_sprite,
                    template_sprite,
                    renderer_identity,
                    png_bytes,
                },
            ),
            EditorCommand::RemoveOrphanBattleEntrySprites {
                import_id,
                identity,
            } => self.mutate_battle_entry_atlases(
                request.operation_id,
                current,
                import_id,
                identity,
                BattleEntryAtlasMutation::RemoveOrphan,
            ),
            EditorCommand::ReplaceBattlePresentation { import_id, battle } => {
                self.mutate_battle_presentation(request.operation_id, current, import_id, *battle)
            }
            EditorCommand::ReplaceBattleGlobalRules { import_id, rules } => {
                self.mutate_battle_global_rules(request.operation_id, current, import_id, rules)
            }
            EditorCommand::ReplaceConquestGlobalRules { import_id, rules } => {
                self.mutate_conquest_global_rules(request.operation_id, current, import_id, rules)
            }
            EditorCommand::ReplaceConquestDisplayOrder {
                import_id,
                display_index,
                display_order,
            } => self.mutate_conquest_display_order(
                request.operation_id,
                current,
                import_id,
                display_index,
                display_order,
            ),
            EditorCommand::ReplaceConquestCountrySelectStyle {
                import_id,
                display_index,
                style,
            } => self.mutate_conquest_country_select_style(
                request.operation_id,
                current,
                import_id,
                display_index,
                style,
            ),
            EditorCommand::ReplaceBattlePanelCover {
                import_id,
                identity,
                source_path,
            } => self.mutate_battle_panel_cover(
                request.operation_id,
                current,
                import_id,
                identity,
                PathBuf::from(source_path),
            ),
            EditorCommand::PutSoundEffect { import_id, file_name, source_path } => self.put_sound_effect(
                request.operation_id, current, import_id, file_name, PathBuf::from(source_path),
            ),
            EditorCommand::PutBattleMusic {
                import_id,
                slot,
                source_path,
            } => self.mutate_battle_music(
                request.operation_id,
                current,
                import_id,
                slot,
                PathBuf::from(source_path),
            ),
            EditorCommand::RemoveBattleMusic { import_id, slot } => {
                self.remove_battle_music(request.operation_id, current, import_id, slot)
            }
            EditorCommand::RestoreBattleMusic { import_id } => {
                self.restore_battle_music(request.operation_id, current, import_id)
            }
            EditorCommand::PutScopedBattleMusic {
                import_id,
                scope_kind,
                scope_id,
                source_path,
            } => self.mutate_scoped_battle_music(
                request.operation_id,
                current,
                import_id,
                scope_kind,
                scope_id,
                Some(PathBuf::from(source_path)),
            ),
            EditorCommand::RemoveScopedBattleMusic {
                import_id,
                scope_kind,
                scope_id,
            } => self.mutate_scoped_battle_music(
                request.operation_id,
                current,
                import_id,
                scope_kind,
                scope_id,
                None,
            ),
            EditorCommand::ReplaceMapDisplay {
                import_id,
                global_scale_percent,
                scenario_overrides,
                fog_overrides,
            } => self.mutate_map_display(
                request.operation_id,
                current,
                import_id,
                global_scale_percent,
                scenario_overrides,
                fog_overrides,
            ),
            EditorCommand::CreateCountry { country_id, source_path, project, scenario } => {
                self.create_country(request.operation_id, current, country_id,
                    PathBuf::from(source_path), *project, scenario)
            }
            EditorCommand::ReplaceCountryProfiles { import_id, project, materialize_scenarios } => {
                if materialize_scenarios {
                    self.mutate_country_profiles_with_scenarios(request.operation_id, current, import_id, *project)
                } else {
                    self.mutate_country_profiles(request.operation_id, current, import_id, *project)
                }
            }
            EditorCommand::ReplaceGameplayRules { project, icon } => self.mutate_gameplay_rules(request.operation_id, current, *project, icon),
            EditorCommand::ReplaceMapObjectScale {
                import_id,
                army_scale_percent,
                building_scale_percent,
                construction_scale_percent,
                flag_scale_percent,
                flags_only_with_armies,
                placements,
            } => {
                let construction_scale_percent =
                    construction_scale_percent.unwrap_or(building_scale_percent);
                self.mutate_map_object_scale(
                    request.operation_id,
                    current,
                    import_id,
                    crate::workspace_app_resources::MapObjectScaleValues {
                        army: army_scale_percent,
                        building: building_scale_percent,
                        construction: construction_scale_percent,
                        flag: flag_scale_percent,
                        flags_only_with_armies,
                        placements,
                    },
                )
            }
            EditorCommand::MutateAssetLibrary {
                import_id,
                mutation,
            } => self.mutate_asset_library(request.operation_id, current, import_id, mutation),
            EditorCommand::ReplaceAppIcons {
                import_id,
                source_path,
            } => self.mutate_app_icons(
                request.operation_id,
                current,
                import_id,
                PathBuf::from(source_path),
            ),
            EditorCommand::ReplaceAppNames { import_id, value } => {
                self.mutate_app_names(request.operation_id, current, import_id, value)
            }
            EditorCommand::ReplaceAppBuildIdentity {
                import_id,
                package_name,
                version_code,
                version_name,
            } => self.mutate_app_build_identity(
                request.operation_id,
                current,
                import_id,
                package_name,
                version_code,
                version_name,
            ),
            EditorCommand::ReplaceMedalRules { import_id, rules } => {
                self.mutate_medal_rules(request.operation_id, current, import_id, Some(*rules))
            }
            EditorCommand::ResetMedalRules { import_id } => {
                self.mutate_medal_rules(request.operation_id, current, import_id, None)
            }
            EditorCommand::PatchStringTableValues { import_id, updates } => {
                self.mutate_string_tables(request.operation_id, current, import_id, updates)
            }
            EditorCommand::CreateEventDocument { states } => {
                self.create_event_document(request.operation_id, current, states)
            }
            EditorCommand::ReplaceEventScenario {
                import_id,
                scenario_index,
                state,
            } => self.replace_event_scenario(
                request.operation_id,
                current,
                import_id,
                scenario_index,
                state,
                None,
            ),
            EditorCommand::AppendEventScenarios { import_id, states } => {
                self.append_event_scenarios(request.operation_id, current, import_id, states)
            }
            EditorCommand::SetEventTrigger {
                import_id,
                scenario_index,
                event_index,
                rules,
            } => self.set_event_trigger(
                request.operation_id,
                current,
                import_id,
                scenario_index,
                event_index,
                *rules,
            ),
            EditorCommand::PutEventAsset {
                import_id,
                source_path,
                target_path,
                replace,
            } => self.put_event_asset(
                request.operation_id,
                current,
                import_id,
                source_path,
                target_path,
                replace,
            ),
            EditorCommand::RemoveEventAsset {
                import_id,
                target_path,
            } => self.remove_event_asset(request.operation_id, current, import_id, target_path),
            EditorCommand::ReplaceEventPopupLayout { import_id, layout } => {
                self.replace_event_popup_layout(request.operation_id, current, import_id, *layout)
            }
        }
    }

    pub(super) fn save_import_checkpoint(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        let mut found = false;
        if let Some(imported) = self.imported_packages.get_mut(&import_id) {
            imported.saved_working_copy_path = imported.working_copy_path.clone();
            found = true;
        }
        if let Some(imported) = self.imported_scenarios.get_mut(&import_id) {
            imported.saved_working_copy_path = imported.working_copy_path.clone();
            found = true;
        }
        if let Some(imported) = self.scenario_tombstones.get_mut(&import_id) {
            imported.saved_working_copy_path = imported.working_copy_path.clone();
            found = true;
        }
        if let Some(imported) = self.imported_event_documents.get_mut(&import_id) {
            imported.saved_working_copy_path = imported.working_copy_path.clone();
            found = true;
        }
        if self.managed_resources.checkpoint(&import_id) {
            found = true;
        }
        if !found {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "保存目标工作副本不存在或已失效",
                false,
            )
            .field("importId"));
        }
        let mut next = current;
        self.deploy_plans.clear();
        next.dirty_import_ids = self.dirty_import_ids();
        next.dirty = !next.dirty_import_ids.is_empty();
        next.pending_deployment_import_ids = self.pending_deployment_import_ids();
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set(&next, Vec::new(), Vec::new()),
            warnings: Vec::new(),
        })
    }
}
