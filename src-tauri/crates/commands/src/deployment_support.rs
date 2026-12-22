use super::*;

pub(super) fn insert_simulation_overlay(
    overlays: &mut BTreeMap<String, Vec<u8>>,
    relative_path: String,
    bytes: Vec<u8>,
) -> Result<(), CommandError> {
    let normalized = relative_path.replace('\\', "/");
    let path = Path::new(&normalized);
    if normalized.is_empty()
        || path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(CommandError::new(
            "SIMULATION_OVERLAY_PATH_INVALID",
            format!("推演覆盖文件路径不安全：{relative_path}"),
            false,
        ));
    }
    let existing_path = overlays
        .keys()
        .find(|existing| existing.eq_ignore_ascii_case(&normalized))
        .cloned();
    if let Some(existing_path) = existing_path {
        let existing = overlays
            .get(&existing_path)
            .expect("已找到的推演覆盖路径必须仍存在");
        if existing != &bytes {
            return Err(CommandError::new(
                "SIMULATION_OVERLAY_CONFLICT",
                format!("多个工作副本对推演文件 {existing_path} 提供了不同内容"),
                false,
            ));
        }
        return Ok(());
    }
    overlays.insert(normalized, bytes);
    Ok(())
}

pub(super) fn insert_simulation_removal(
    removals: &mut BTreeSet<String>,
    relative_path: String,
) -> Result<(), CommandError> {
    let normalized = relative_path.replace('\\', "/");
    let path = Path::new(&normalized);
    if normalized.is_empty()
        || path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(CommandError::new(
            "SIMULATION_OVERLAY_PATH_INVALID",
            format!("推演删除文件路径不安全：{relative_path}"),
            false,
        ));
    }
    if !removals
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(&normalized))
    {
        removals.insert(normalized);
    }
    Ok(())
}

pub(super) fn canonical_recovery_project_root(value: &str) -> Result<PathBuf, CommandError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(CommandError::new("UNSAFE_PATH", "工程路径不能为空", false).field("rootPath"));
    }
    let source = Path::new(trimmed);
    let metadata = fs::symlink_metadata(source).map_err(|error| {
        CommandError::new(
            "UNSAFE_PATH",
            format!("无法读取部署恢复工程目录：{error}"),
            false,
        )
        .field("rootPath")
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(
            CommandError::new("UNSAFE_PATH", "部署恢复工程根必须是非符号链接目录", false)
                .field("rootPath"),
        );
    }
    fs::canonicalize(source).map_err(|error| {
        CommandError::new(
            "UNSAFE_PATH",
            format!("无法规范化部署恢复工程目录：{error}"),
            false,
        )
        .field("rootPath")
    })
}

pub(super) fn deployment_recovery_roots(root: &Path) -> Result<(PathBuf, PathBuf), CommandError> {
    let target_root = root.join("app");
    let metadata = fs::symlink_metadata(&target_root).map_err(|error| {
        CommandError::new(
            "INVALID_REMAKE_PROJECT",
            format!("部署恢复目标缺少 app 目录：{error}"),
            false,
        )
        .field("rootPath")
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(CommandError::new(
            "INVALID_REMAKE_PROJECT",
            "部署恢复目标 app 必须是非符号链接目录",
            false,
        )
        .field("rootPath"));
    }
    Ok((target_root, root.join(".conquering-editor-transactions")))
}

pub(super) fn deployment_scope_target(root: &Path, scope: DeployTargetScope) -> PathBuf {
    match scope {
        DeployTargetScope::Assets => root.join("app/src/main/assets"),
        DeployTargetScope::Main => root.join("app/src/main"),
        DeployTargetScope::App => root.join("app"),
    }
}

pub(super) fn deployment_transaction_root(root: &Path, scope: DeployTargetScope) -> PathBuf {
    match scope {
        DeployTargetScope::App => root.join(".conquering-editor-transactions"),
        DeployTargetScope::Main => root.join(".conquering-editor-directory-transactions/main"),
        DeployTargetScope::Assets => root.join(".conquering-editor-directory-transactions/assets"),
    }
}

#[derive(Debug)]
pub(super) struct RecoveredDeploymentTransaction {
    pub(super) operation_id: String,
    pub(super) restored_file_count: usize,
    pub(super) manifest_path: String,
}

pub(super) fn recover_deployment_transaction(
    root: &Path,
    payload: &RecoverDeploymentPayload,
) -> Result<RecoveredDeploymentTransaction, CommandError> {
    resolve_deployment_transaction(root, payload, false)
}

fn resolve_deployment_transaction(
    root: &Path,
    payload: &RecoverDeploymentPayload,
    resume: bool,
) -> Result<RecoveredDeploymentTransaction, CommandError> {
    let target_root = deployment_scope_target(root, payload.target_scope);
    let transaction_root = deployment_transaction_root(root, payload.target_scope);
    match (payload.transaction_kind, payload.target_scope) {
        (DeploymentRecoveryKind::FileBatch, DeployTargetScope::App) => {
            let recover = if resume { storage::resume_file_batch_exchange } else { recover_file_batch_exchange };
            let recovered = recover(
                &target_root,
                &transaction_root,
                &payload.transaction_operation_id,
                &payload.manifest_sha256,
            )?;
            Ok(RecoveredDeploymentTransaction {
                operation_id: recovered.operation_id,
                restored_file_count: recovered.restored_file_count,
                manifest_path: recovered.manifest_path.to_string_lossy().into_owned(),
            })
        }
        (
            DeploymentRecoveryKind::Directory,
            DeployTargetScope::Assets | DeployTargetScope::Main,
        ) => {
            let recover = if resume { storage::resume_directory_exchange } else { recover_directory_exchange };
            let recovered = recover(
                &target_root,
                &transaction_root,
                &payload.transaction_operation_id,
                &payload.manifest_sha256,
            )?;
            Ok(RecoveredDeploymentTransaction {
                operation_id: recovered.operation_id,
                restored_file_count: recovered.restored_file_count,
                manifest_path: recovered.manifest_path.to_string_lossy().into_owned(),
            })
        }
        _ => Err(CommandError::new(
            "INVALID_DEPLOYMENT_RECOVERY_CONFIRMATION",
            "部署恢复事务类型与目标作用域不匹配",
            false,
        )
        .field("transactionKind")),
    }
}

pub(super) fn build_deployment_recovery_overview(
    root: &Path,
) -> Result<DeploymentRecoveryOverview, CommandError> {
    let (target_root, transaction_root) = deployment_recovery_roots(root)?;
    let file_batch_report = scan_file_batch_recovery(&target_root, &transaction_root)?;
    let mut entries = file_batch_report
        .entries
        .into_iter()
        .map(|entry| DeploymentRecoveryItem {
            requires_attention: entry.requires_attention,
            operation_id: entry.operation_id,
            transaction_path: entry.transaction_path.to_string_lossy().into_owned(),
            target_root: entry.target_root.to_string_lossy().into_owned(),
            transaction_kind: DeploymentRecoveryKind::FileBatch,
            target_scope: DeployTargetScope::App,
            state: entry.state,
            file_count: entry.file_count,
            manifest_sha256: entry.manifest_sha256,
            recoverable: entry.recoverable,
            message: entry.message,
        })
        .collect::<Vec<_>>();
    for scope in [DeployTargetScope::Main, DeployTargetScope::Assets] {
        let scope_target = deployment_scope_target(root, scope);
        let scope_transactions = deployment_transaction_root(root, scope);
        let report = scan_directory_exchange_recovery(&scope_target, &scope_transactions)?;
        entries.extend(
            report
                .entries
                .into_iter()
                .map(|entry| DeploymentRecoveryItem {
                    requires_attention: entry.requires_attention,
                    operation_id: entry.operation_id,
                    transaction_path: entry.transaction_path.to_string_lossy().into_owned(),
                    target_root: entry.target_root.to_string_lossy().into_owned(),
                    transaction_kind: DeploymentRecoveryKind::Directory,
                    target_scope: scope,
                    state: entry.state,
                    file_count: entry.file_count,
                    manifest_sha256: entry.manifest_sha256,
                    recoverable: entry.recoverable,
                    message: entry.message,
                }),
        );
    }
    entries.sort_by(|left, right| {
        recovery_scope_order(left.target_scope)
            .cmp(&recovery_scope_order(right.target_scope))
            .then_with(|| left.operation_id.cmp(&right.operation_id))
    });
    let requires_attention = entries.iter().any(|entry| entry.requires_attention);
    Ok(DeploymentRecoveryOverview {
        root_path: root.to_string_lossy().into_owned(),
        entries,
        requires_attention,
    })
}

pub(super) fn recovery_scope_order(scope: DeployTargetScope) -> u8 {
    match scope {
        DeployTargetScope::App => 0,
        DeployTargetScope::Main => 1,
        DeployTargetScope::Assets => 2,
    }
}

pub(super) fn settle_deployment_recovery(root: &Path) -> Result<DeploymentRecoveryOverview, CommandError> {
    settle_deployment_recovery_with_mode(root, false)
}

pub(super) fn settle_initial_deployment_recovery(root: &Path, working: &Path) -> Result<DeploymentRecoveryOverview, CommandError> {
    let has_checkpoint = storage::latest_project_session_checkpoint(working, root)?.is_some()
        || root.join(".conquering-editor-workspace/current.json").exists();
    
    
    settle_deployment_recovery_with_mode(root, !has_checkpoint)
}

fn settle_deployment_recovery_with_mode(root: &Path, resume: bool) -> Result<DeploymentRecoveryOverview, CommandError> {
    let mut overview = build_deployment_recovery_overview(root)?;
    let mut attempted = BTreeSet::new();
    let mut failures = BTreeMap::new();
    for _ in 0..overview.entries.len() {
        let candidate = overview.entries.iter().find(|entry| {
            entry.requires_attention && entry.recoverable
                && !attempted.contains(&entry.transaction_path)
        }).cloned();
        let Some(entry) = candidate else { break; };
        attempted.insert(entry.transaction_path.clone());
        let payload = RecoverDeploymentPayload {
            root_path: root.to_string_lossy().into_owned(),
            transaction_operation_id: entry.operation_id,
            transaction_kind: entry.transaction_kind,
            target_scope: entry.target_scope,
            manifest_sha256: entry.manifest_sha256.unwrap_or_default(),
            confirm_recovery: true,
        };
        if let Err(error) = resolve_deployment_transaction(root, &payload, resume && entry.state != "recovering") {
            failures.insert(entry.transaction_path, format!("{}：{}", error.code, error.message));
        }
        
        overview = build_deployment_recovery_overview(root)?;
    }
    for entry in &mut overview.entries {
        if let Some(reason) = failures.get(&entry.transaction_path) {
            entry.message = reason.clone();
        }
    }
    Ok(overview)
}

pub(super) fn deployment_recovery_error(overview: &DeploymentRecoveryOverview) -> CommandError {
    let diagnostics = overview.entries.iter().filter(|entry| entry.requires_attention)
        .map(|entry| format!("{} [{}]：{}", entry.transaction_path, entry.state, entry.message))
        .collect::<Vec<_>>();
    CommandError::new("DEPLOYMENT_RECOVERY_REQUIRED",
        format!("后台自动恢复未能安全完成；原文件、草稿和事务备份已保留。{}", diagnostics.join("；")), false)
        .details(serde_json::json!({ "diagnostics": diagnostics, "deploymentRecovery": overview }))
}

pub(super) fn validate_manifest_sha256(value: &str) -> Result<(), CommandError> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
    {
        return Err(CommandError::new(
            "INVALID_DEPLOYMENT_RECOVERY_CONFIRMATION",
            "部署恢复清单 SHA-256 必须是 64 位小写十六进制字符串",
            false,
        )
        .field("manifestSha256"));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub(super) struct ProjectArtifactCapabilityReport {
    pub(super) capabilities: Vec<CapabilityEntry>,
    pub(super) capabilities_by_map: BTreeMap<u32, Vec<CapabilityEntry>>,
}

pub(super) fn project_artifact_capability_report(
    root: &Path,
    contract: &ProjectArtifactContract,
    maps: &BTreeMap<u32, CanonicalMap>,
) -> ProjectArtifactCapabilityReport {
    project_artifact_capability_report_reusing_supported(root, contract, maps, None)
}

pub(super) fn project_artifact_capability_report_reusing_supported(
    root: &Path, contract: &ProjectArtifactContract, maps: &BTreeMap<u32, CanonicalMap>,
    verified: Option<&BTreeMap<u32, Vec<CapabilityEntry>>>,
) -> ProjectArtifactCapabilityReport {
    let source_format = contract.format_name();
    let source_version = contract.version();
    let is_native = contract.is_native();
    let has_unknown_wrap_x = is_native && maps.values().any(|map| map.wrap_x.is_none());
    let has_grid4 = maps.values().any(|map| map.grid_size == 4);
    let has_incomplete_runtime = contract
        .native_contract()
        .is_some_and(|native| native.maps().iter().any(|map| !map.runtime_visuals_complete()));
    let has_negative_industry = maps.values().any(|map| {
        map.areas
            .values()
            .any(|area| area.industry < 0)
    });
    let mut incomplete_editor_maps = Vec::new();
    let mut incomplete_topology_maps = Vec::new();
    let mut raster_blockers = Vec::new();
    let mut presentation_blockers = Vec::new();
    let mut resize_blockers = Vec::new();
    let mut annotation_blockers = Vec::new();
    let mut capabilities_by_map = BTreeMap::new();
    for map in maps.values() {
        let supported = |name: &str| verified.and_then(|entries| entries.get(&map.map_id))
            .is_some_and(|entries| entries.iter().any(|entry| entry.capability == name
                && entry.status == CapabilityStatus::Supported));
        let native_descriptor = contract.native_map(map.map_id);
        let unmapped_area_count = native_descriptor
            .map(|descriptor| descriptor.unmapped_area_ids().len())
            .unwrap_or_default();
        let directed_adjacency = native_descriptor
            .is_some_and(|descriptor| descriptor.directed_adjacency());
        let signed_economy = native_descriptor
            .is_some_and(|descriptor| descriptor.signed_economy());
        let area_mask_visuals = native_descriptor
            .is_some_and(|descriptor| descriptor.uses_area_mask_visuals());
        let source_compatibility_detail = [
            (unmapped_area_count > 0)
                .then(|| format!("{unmapped_area_count} 个未映射地块")),
            directed_adjacency.then(|| "单向邻接".to_owned()),
            signed_economy.then(|| "有符号收入".to_owned()),
            area_mask_visuals.then(|| "独立地块遮罩运行视觉".to_owned()),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("、");
        let runtime_visuals_complete = native_descriptor
            .is_none_or(|descriptor| descriptor.runtime_visuals_complete());
        let negative_industry_present = map
            .areas
            .values()
            .any(|area| area.industry < 0);
        let area_edit_supported = contract.supports_area_edit(map.map_id);
        if !area_edit_supported {
            incomplete_editor_maps.push(map.map_id);
        }
        let topology_edit_supported = contract.supports_topology_edit(map.map_id);
        if !topology_edit_supported {
            incomplete_topology_maps.push(map.map_id);
        }
        let raster_blocker = if supported("raster-cell-edit") { None } else { contract
            .validate_raster_edit_support(root, map)
            .err()
            .map(|error| error.message) };
        if let Some(message) = &raster_blocker {
            raster_blockers.push((map.map_id, message.clone()));
        }
        let presentation_blocker = if supported("map-presentation-edit") { None } else { contract
            .validate_presentation_edit_support(root, map)
            .err()
            .map(|error| error.message) };
        if let Some(message) = &presentation_blocker {
            presentation_blockers.push((map.map_id, message.clone()));
        }
        let resize_blocker = if supported("map-resize-edit") { None } else { contract
            .validate_map_resize_support(root, map)
            .err()
            .map(|error| error.message) };
        if let Some(message) = &resize_blocker {
            resize_blockers.push((map.map_id, message.clone()));
        }
        let annotation_blocker = contract
            .validate_annotation_edit_support(map)
            .err()
            .map(|error| error.message);
        if let Some(message) = &annotation_blocker {
            annotation_blockers.push((map.map_id, message.clone()));
        }
        let capabilities = vec![
            CapabilityEntry {
                capability: "source-map-compatibility".into(),
                status: if unmapped_area_count > 0
                    || directed_adjacency
                    || signed_economy
                    || area_mask_visuals
                {
                    CapabilityStatus::Preserved
                } else {
                    CapabilityStatus::Supported
                },
                message: if unmapped_area_count > 0
                    || directed_adjacency
                    || signed_economy
                    || area_mask_visuals
                {
                    format!(
                        "地图 {} 保留{}；这些来源事实不会被自动裁剪或对称化",
                        map.map_id, source_compatibility_detail
                    )
                } else {
                    format!("地图 {} 的地块覆盖与双向邻接均为规范结构", map.map_id)
                },
            },
            CapabilityEntry {
                capability: "area-property-edit".into(),
                status: if area_edit_supported {
                    CapabilityStatus::Supported
                } else {
                    CapabilityStatus::Blocked
                },
                message: if area_edit_supported {
                    format!(
                        "地图 {} 具备完整编辑元数据，可执行字段级地块编辑",
                        map.map_id
                    )
                } else {
                    format!(
                        "地图 {} 依赖兼容默认或缺少完整编辑元数据；展示值仅用于预览，禁止写回",
                        map.map_id
                    )
                },
            },
            CapabilityEntry {
                capability: "topology-block-edit".into(),
                status: if topology_edit_supported {
                    CapabilityStatus::Supported
                } else {
                    CapabilityStatus::Blocked
                },
                message: if topology_edit_supported {
                    format!(
                        "地图 {} 的物理邻接与阻断边均为完整事实，可执行通行阻断与恢复",
                        map.map_id
                    )
                } else {
                    format!(
                        "地图 {} 的拓扑依赖兼容规范化或缺少完整编辑元数据；禁止写回阻断边",
                        map.map_id
                    )
                },
            },
            CapabilityEntry {
                capability: "topology-physical-edit".into(),
                status: if topology_edit_supported {
                    CapabilityStatus::Supported
                } else {
                    CapabilityStatus::Blocked
                },
                message: if topology_edit_supported {
                    format!(
                        "地图 {} 的物理邻接与阻断边均为完整事实，可新增或删除双向物理邻接",
                        map.map_id
                    )
                } else {
                    format!(
                        "地图 {} 的拓扑依赖兼容规范化或缺少完整编辑元数据；禁止新增或删除物理邻接",
                        map.map_id
                    )
                },
            },
            CapabilityEntry {
                capability: "raster-cell-edit".into(),
                status: if raster_blocker.is_none() {
                    CapabilityStatus::Supported
                } else {
                    CapabilityStatus::Blocked
                },
                message: match raster_blocker.as_deref() {
                    None if is_native => format!(
                        "地图 {} 已通过 native-v3 分区图集预检，可原子同步 areamark.raw、area.bin、编辑元数据与图集；wrapX 未知时只允许循环与不循环解释结果一致的笔划，物理邻接保持独立",
                        map.map_id
                    ),
                    None => format!(
                        "地图 {} 可无损同步 area-ids.bin 与地块包围盒；物理邻接保持独立",
                        map.map_id
                    ),
                    Some(message) if is_native => format!(
                        "地图 {} 未通过 native 栅格写回前置检查；禁止写回。原因：{}",
                        map.map_id, message
                    ),
                    Some(message) => format!(
                        "地图 {} 未通过栅格写回前置检查；禁止写回。原因：{}",
                        map.map_id, message
                    ),
                },
            },
            CapabilityEntry {
                capability: "map-presentation-edit".into(),
                status: if presentation_blocker.is_none() {
                    CapabilityStatus::Supported
                } else {
                    CapabilityStatus::Blocked
                },
                message: match presentation_blocker.as_deref() {
                    None => format!(
                        "地图 {} 为可精确投影的 .wc2map v6 presentation；可保留未知扩展字段并执行结构化写回",
                        map.map_id
                    ),
                    Some(message) => format!(
                        "地图 {} 未通过 presentation 写回前置检查；禁止写回。原因：{}",
                        map.map_id, message
                    ),
                },
            },
            CapabilityEntry {
                capability: "map-resize-edit".into(),
                status: if resize_blocker.is_none() {
                    CapabilityStatus::Supported
                } else {
                    CapabilityStatus::Blocked
                },
                message: match resize_blocker.as_deref() {
                    None => format!(
                        "地图 {} 可同步重采样网格并缩放全部结构坐标",
                        map.map_id
                    ),
                    Some(message) => format!(
                        "地图 {} 不支持实际尺寸重生成：{}",
                        map.map_id, message
                    ),
                },
            },
            CapabilityEntry {
                capability: "map-annotation-edit".into(),
                status: if annotation_blocker.is_none() {
                    CapabilityStatus::Supported
                } else {
                    CapabilityStatus::Blocked
                },
                message: match annotation_blocker.as_deref() {
                    None => format!(
                        "地图 {} 可无损写回 native-v3 标注位置，并复用资源中已有的标注素材",
                        map.map_id
                    ),
                    Some(message) => format!(
                        "地图 {} 不支持基础标注写回。原因：{}",
                        map.map_id, message
                    ),
                },
            },
            CapabilityEntry {
                capability: "map-wrap-x".into(),
                status: if is_native && map.wrap_x.is_none() {
                    CapabilityStatus::Blocked
                } else {
                    CapabilityStatus::Supported
                },
                message: if let Some(wrap_x) = map.wrap_x {
                    format!("地图 {} 的编辑元数据明确声明 wrapX={wrap_x}", map.map_id)
                } else if is_native {
                    format!(
                        "地图 {} 的 native v1-v4 来源未声明 wrapX；依赖水平循环的转换必须阻断",
                        map.map_id
                    )
                } else {
                    format!(
                        "地图 {} 缺失 wrapX 时按 WC2 v1-v8 明确兼容规则解释为 true",
                        map.map_id
                    )
                },
            },
            CapabilityEntry {
                capability: "remake-deploy".into(),
                status: if is_native
                    && map.grid_size == 8
                    && runtime_visuals_complete
                    && !negative_industry_present
                {
                    CapabilityStatus::Supported
                } else {
                    CapabilityStatus::Blocked
                },
                message: if !is_native {
                    format!(
                        "地图 {} 来自 .wc2map，不包含已验证的 WC2 原生运行文件；必须先显式导出 native 包",
                        map.map_id
                    )
                } else if map.grid_size == 4 {
                    format!("地图 {} 使用 4 网格，当前 WC2 部署必须阻断", map.map_id)
                } else if !runtime_visuals_complete {
                    format!(
                        "地图 {} 缺少可验证的运行地块视觉；当前仅允许编辑器调色板预览",
                        map.map_id
                    )
                } else if negative_industry_present {
                    format!(
                        "地图 {} 包含负工业值，目标工程未声明对应运行能力",
                        map.map_id
                    )
                } else {
                    if area_mask_visuals {
                        format!(
                            "地图 {} 使用 8 网格与完整独立地块遮罩；部署计划将继续核验目标运行端能力",
                            map.map_id
                        )
                    } else {
                        format!("地图 {} 使用 8 网格，可进入部署计划阶段；负税收仍需核验目标 signed-tax-v1 能力", map.map_id)
                    }
                },
            },
        ];
        capabilities_by_map.insert(map.map_id, capabilities);
    }
    let incomplete_raster_maps = raster_blockers
        .iter()
        .map(|(map_id, _)| *map_id)
        .collect::<Vec<_>>();
    let incomplete_presentation_maps = presentation_blockers
        .iter()
        .map(|(map_id, _)| *map_id)
        .collect::<Vec<_>>();
    let incomplete_resize_maps = resize_blockers
        .iter()
        .map(|(map_id, _)| *map_id)
        .collect::<Vec<_>>();
    let incomplete_annotation_maps = annotation_blockers
        .iter()
        .map(|(map_id, _)| *map_id)
        .collect::<Vec<_>>();
    let current_source_version =
        (is_native && matches!(source_version, 3 | 4)) || (!is_native && source_version == 8);
    let capabilities = vec![
        CapabilityEntry {
            capability: format!("{source_format}-import"),
            status: CapabilityStatus::Supported,
            message: if is_native {
                "清单、授权库存、原生二进制、XML 与运行时资源交叉校验已通过".into()
            } else {
                "ZIP 路径、SHA-256 文件库存、project.json、地块网格与图片文件头校验已通过".into()
            },
        },
        CapabilityEntry {
            capability: "area-property-edit".into(),
            status: if incomplete_editor_maps.is_empty() {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Blocked
            },
            message: if incomplete_editor_maps.is_empty() {
                "全部地图都具备完整编辑元数据，可执行字段级地块编辑".into()
            } else {
                format!(
                    "地图 {} 依赖兼容默认或缺少完整编辑元数据；展示值仅用于预览，禁止写回",
                    join_map_ids(&incomplete_editor_maps)
                )
            },
        },
        CapabilityEntry {
            capability: "topology-block-edit".into(),
            status: if incomplete_topology_maps.is_empty() {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Blocked
            },
            message: if incomplete_topology_maps.is_empty() {
                "全部地图的物理邻接与阻断边均为完整事实，可执行通行阻断与恢复".into()
            } else {
                format!(
                    "地图 {} 的拓扑依赖兼容规范化或缺少完整编辑元数据；禁止写回阻断边",
                    join_map_ids(&incomplete_topology_maps)
                )
            },
        },
        CapabilityEntry {
            capability: "topology-physical-edit".into(),
            status: if incomplete_topology_maps.is_empty() {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Blocked
            },
            message: if incomplete_topology_maps.is_empty() {
                "全部地图的物理邻接与阻断边均为完整事实，可新增或删除双向物理邻接".into()
            } else {
                format!(
                    "地图 {} 的拓扑依赖兼容规范化或缺少完整编辑元数据；禁止新增或删除物理邻接",
                    join_map_ids(&incomplete_topology_maps)
                )
            },
        },
        CapabilityEntry {
            capability: "raster-cell-edit".into(),
            status: if incomplete_raster_maps.is_empty() {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Blocked
            },
            message: if incomplete_raster_maps.is_empty() {
                if is_native {
                    "全部 native-v3 地图都通过分区图集预检，可原子同步 areamark.raw、area.bin、编辑元数据与图集；wrapX 未知时只允许循环与不循环解释结果一致的笔划，物理邻接保持独立".into()
                } else {
                    "全部地图都可无损同步 area-ids.bin 与地块包围盒；物理邻接保持独立".into()
                }
            } else if is_native {
                format!(
                    "地图 {} 未通过 native 栅格写回前置检查；禁止写回。首个原因：{}",
                    join_map_ids(&incomplete_raster_maps),
                    raster_blockers[0].1
                )
            } else {
                format!(
                    "地图 {} 未通过栅格写回前置检查；禁止写回。首个原因：{}",
                    join_map_ids(&incomplete_raster_maps),
                    raster_blockers[0].1
                )
            },
        },
        CapabilityEntry {
            capability: "map-presentation-edit".into(),
            status: if incomplete_presentation_maps.is_empty() {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Blocked
            },
            message: if incomplete_presentation_maps.is_empty() {
                "全部地图均为可精确投影的 .wc2map v6 presentation；可保留未知扩展字段并执行结构化写回".into()
            } else {
                format!(
                    "地图 {} 未通过 presentation 写回前置检查；禁止写回。首个原因：{}",
                    join_map_ids(&incomplete_presentation_maps),
                    presentation_blockers[0].1
                )
            },
        },
        CapabilityEntry {
            capability: "map-resize-edit".into(),
            status: if incomplete_resize_maps.is_empty() {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Blocked
            },
            message: if incomplete_resize_maps.is_empty() {
                "全部地图都可同步重采样网格并缩放结构坐标".into()
            } else {
                format!(
                    "地图 {} 不支持实际尺寸重生成。首个原因：{}",
                    join_map_ids(&incomplete_resize_maps),
                    resize_blockers[0].1
                )
            },
        },
        CapabilityEntry {
            capability: "map-annotation-edit".into(),
            status: if incomplete_annotation_maps.is_empty() {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Blocked
            },
            message: if incomplete_annotation_maps.is_empty() {
                "全部地图均可无损写回 native-v3 标注位置，并复用已有标注素材".into()
            } else {
                format!(
                    "地图 {} 不支持基础标注写回。首个原因：{}",
                    join_map_ids(&incomplete_annotation_maps),
                    annotation_blockers[0].1
                )
            },
        },
        CapabilityEntry {
            capability: if is_native {
                "native-v3-upgrade".into()
            } else {
                "wc2map-current-version".into()
            },
            status: if current_source_version {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Blocked
            },
            message: if current_source_version {
                format!("当前工作副本可按 {source_format} 语义导出")
            } else {
                "旧版本缺少可证明的新版本完整字段，只允许按原版本保留式回写".into()
            },
        },
        CapabilityEntry {
            capability: "map-wrap-x".into(),
            status: if has_unknown_wrap_x {
                CapabilityStatus::Blocked
            } else {
                CapabilityStatus::Supported
            },
            message: if has_unknown_wrap_x {
                "部分 native 地图未声明 wrapX；依赖这些地图水平循环的转换必须阻断".into()
            } else if is_native {
                "所有 native 地图的编辑元数据均明确声明 wrapX".into()
            } else {
                ".wc2map 缺失 wrapX 时按 WC2 v1-v8 明确兼容规则解释为 true".into()
            },
        },
        CapabilityEntry {
            capability: "remake-deploy".into(),
            status: if !is_native || has_grid4 || has_incomplete_runtime || has_negative_industry {
                CapabilityStatus::Blocked
            } else {
                CapabilityStatus::Supported
            },
            message: if !is_native {
                ".wc2map 是编辑工程，不包含已验证的 WC2 原生运行文件；必须先显式导出 native 包"
                    .into()
            } else if has_grid4 {
                "地图包包含 4 网格地图，当前 WC2 部署必须阻断".into()
            } else if has_incomplete_runtime {
                "地图包包含尚未完成运行图集转换的地图，只允许编辑器预览".into()
            } else if has_negative_industry {
                "地图包包含负工业值，目标工程未声明对应运行能力".into()
            } else {
                "地图包只包含 8 网格地图，可进入部署计划阶段；负税收仍需核验目标 signed-tax-v1 能力".into()
            },
        },
    ];
    ProjectArtifactCapabilityReport {
        capabilities,
        capabilities_by_map,
    }
}

pub(super) fn project_scenario_lifecycle_capabilities(
    identity: Option<&ScenarioRuntimeIdentityReport>,
    battle_entry_atlases: Option<&domain::CanonicalBattleEntryAtlasProject>,
) -> Vec<CapabilityEntry> {
    let lifecycle_ready = identity.is_some_and(|report| report.can_create_scenario());
    let conquest_message = if lifecycle_ready {
        "关卡列表与编号已通过新建校验，可创建征服场景"
    } else {
        "场景运行身份尚未通过生命周期门禁，不能创建征服场景"
    };
    let battle_message = match (lifecycle_ready, battle_entry_atlases) {
        (true, Some(project)) if project.complete => {
            "场景身份已通过门禁；可直接创建战役，亦可选择候选资源原子写入专属入口素材"
        }
        (true, _) => {
            "场景身份已通过门禁；可复用原游戏入口素材并以动态标题持续创建战役"
        }
        (false, _) => {
            "场景运行身份尚未通过生命周期门禁，不能创建战役"
        }
    };
    vec![
        CapabilityEntry {
            capability: "scenario-create-conquest".into(),
            status: if lifecycle_ready {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Blocked
            },
            message: conquest_message.into(),
        },
        CapabilityEntry {
            capability: "scenario-create-battle".into(),
            status: if lifecycle_ready {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Blocked
            },
            message: battle_message.into(),
        },
    ]
}

pub(super) fn scenario_capabilities(
    _mode: domain::CanonicalScenarioMode,
    world_wrap: &ScenarioWorldWrapEligibility,
    area_enable: Option<&ScenarioAreaEnableState>,
) -> Vec<CapabilityEntry> {
    vec![
        CapabilityEntry {
            capability: "scenario-object-edit".into(),
            status: CapabilityStatus::Supported,
            message: "建筑、设施与最多四个驻军可通过结构化 XML 事务无损写回".into(),
        },
        CapabilityEntry {
            capability: "scenario-area-country-edit".into(),
            status: CapabilityStatus::Supported,
            message: "场景地块国家归属可通过独立语义命令写回，并保持对象与未知 XML 扩展".into(),
        },
        CapabilityEntry {
            capability: "scenario-area-enable-edit".into(),
            status: if area_enable.is_some() {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Blocked
            },
            message: if area_enable.is_some() {
                "地块启用表已与地图地块表完成数量和 SHA-256 校验，可通过独立 BIN 事务写回"
                    .into()
            } else {
                "缺少可验证且与地图地块数量一致的 areasenable 运行证据".into()
            },
        },
        CapabilityEntry {
            capability: "scenario-area-brush-edit".into(),
            status: if area_enable.is_some() {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Blocked
            },
            message: if area_enable.is_some() {
                "连续填色可在一个语义事务中批量新增或更新地块归属，并同步开放受控启用表"
                    .into()
            } else {
                "连续填色需要可验证且与地图地块数量一致的 areasenable 运行证据".into()
            },
        },
        CapabilityEntry {
            capability: "scenario-dialogue-edit".into(),
            status: CapabilityStatus::Supported,
            message: "征服与战役对话可通过严格结构化 XML 事务无损写回".into(),
        },
        CapabilityEntry {
            capability: "scenario-diplomacy-edit".into(),
            status: CapabilityStatus::Supported,
            message: "征服与战役外交规则可通过严格结构化 XML 事务无损写回".into(),
        },
        CapabilityEntry {
            capability: "scenario-maintenance-edit".into(),
            status: CapabilityStatus::Supported,
            message: "征服与战役的资金和工业维护费规则可通过兼容旧别名的语义事务无损写回"
                .into(),
        },
        CapabilityEntry {
            capability: "scenario-tax-edit".into(),
            status: CapabilityStatus::Supported,
            message:
                "场景税收模式可通过 taxMode 与稀疏 tax 列表事务写回，地图共享 areatax 保持独立"
                    .into(),
        },
        CapabilityEntry {
            capability: "scenario-tax-override-edit".into(),
            status: if world_wrap.area_count.is_some() {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Blocked
            },
            message: if world_wrap.area_count.is_some() {
                "场景税收覆盖 ID 已由锁定的地图地块数量证据约束".into()
            } else {
                "缺少锁定的地图地块数量证据；仍可恢复共享模式，但不能新增或修改场景覆盖"
                    .into()
            },
        },
        CapabilityEntry {
            capability: "scenario-world-wrap-edit".into(),
            status: CapabilityStatus::Supported,
            message: "地图循环根属性可通过语义命令无损写回；关闭操作不依赖运行资格".into(),
        },
        CapabilityEntry {
            capability: "scenario-world-wrap-enable".into(),
            status: if world_wrap.eligible {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Blocked
            },
            message: if world_wrap.eligible {
                "剧本绑定的地图已通过地块数据检查".into()
            } else {
                world_wrap_blocked_message(world_wrap).into()
            },
        },
        CapabilityEntry {
            capability: "scenario-extension-preservation".into(),
            status: CapabilityStatus::Preserved,
            message: "未知根属性、列表、地块属性、驻军属性和非目标节点保持不变".into(),
        },
        CapabilityEntry {
            capability: "scenario-country-edit".into(),
            status: CapabilityStatus::Supported,
            message: "现有国家的 15 项 XML 属性可通过独立语义命令无损写回".into(),
        },
        CapabilityEntry {
            capability: "scenario-country-alliance-edit".into(),
            status: CapabilityStatus::Supported,
            message: "阵营创建、成员分配和移除可通过单次批量国家归属事务写回".into(),
        },
        CapabilityEntry {
            capability: "scenario-country-structure-plan".into(),
            status: CapabilityStatus::Supported,
            message: "新增、改 ID 与删除可生成跨场景、事件、定义组和视觉资源的只读差异计划".into(),
        },
        CapabilityEntry {
            capability: "scenario-country-structure-edit".into(),
            status: CapabilityStatus::Supported,
            message: "国家新增、删除与 ID 变更可在差异计划无阻断项时通过多工作副本原子事务应用"
                .into(),
        },
    ]
}

pub(super) fn world_wrap_blocked_message(eligibility: &ScenarioWorldWrapEligibility) -> &'static str {
    use domain::ScenarioWorldWrapEligibilityReason as Reason;
    match eligibility.reason {
        Reason::Eligible => "地图循环资格已满足",
        Reason::MapIdUnsupported => "旧版报告限制了地图编号，请重新读取地图",
        Reason::MissingAreasEnableReference => "场景 XML 缺少 areasenable 引用",
        Reason::UnsafeAreasEnableReference => "areasenable 必须是安全的平面 .bin 文件名",
        Reason::AreasEnableNameTooLong => "areasenable 文件名超过 WC2 31 字节运行上限",
        Reason::AreasEnableFileMissing => "areasenable 引用的地块启用表缺失",
        Reason::MapAreaFileMissing => "对应的 area{mapId}.bin 地图地块表缺失",
        Reason::AreaCountMismatch => "地块启用表与地图地块表的数量不一致",
        Reason::DisabledAreas => "旧版地图循环资格报告，请重新载入场景以更新运行证据",
    }
}

pub(super) fn event_capabilities() -> Vec<CapabilityEntry> {
    vec![
        CapabilityEntry {
            capability: "scenario-event-structure-edit".into(),
            status: CapabilityStatus::Supported,
            message: "事件、触发器、通知、条件、动作、决议选项和媒体引用可结构化编辑".into(),
        },
        CapabilityEntry {
            capability: "scenario-event-trigger-edit".into(),
            status: CapabilityStatus::Supported,
            message: "开局、指定回合、多回合、周期、随机、条件和生命周期七种互斥触发模式可语义编辑；十种生命周期信号按阶段约束过滤字段".into(),
        },
        CapabilityEntry {
            capability: "scenario-event-condition-graph".into(),
            status: CapabilityStatus::Supported,
            message: "28 种运行时条件支持 AND、OR、NOT 嵌套组；空组、悬空引用、重复 ID 与父级循环会被阻断".into(),
        },
        CapabilityEntry {
            capability: "scenario-event-action-runtime".into(),
            status: CapabilityStatus::Supported,
            message: "29 种动作覆盖资源、国家、地区、部队、外交、临时规则、持久变量和事件控制，并在执行前按顺序投影校验".into(),
        },
        CapabilityEntry {
            capability: "scenario-event-branch-and-failure".into(),
            status: CapabilityStatus::Supported,
            message: "决议稳定选项 ID、互斥/独立/权重分支以及等待/跳过/取消/备用失败策略已接入 Remake".into(),
        },
        CapabilityEntry {
            capability: "scenario-event-runtime-persistence-v13".into(),
            status: CapabilityStatus::Preserved,
            message: "Remake 继续读取 v13 事件存档；新存档统一写为 v14".into(),
        },
        CapabilityEntry {
            capability: "scenario-event-runtime-persistence-v14".into(),
            status: CapabilityStatus::Supported,
            message: "事件状态、延迟队列、稳定选项 ID、待决议触发国家、变量、临时效果和运行时扩展按 Remake 事件存档 v14 保存与恢复，并兼容读取 v1 至 v13".into(),
        },
        CapabilityEntry {
            capability: "scenario-event-extension-preservation".into(),
            status: CapabilityStatus::Preserved,
            message: "未知属性与场景扩展节点原样保留；带未知事件子节点的事件进入扩展锁定".into(),
        },
        CapabilityEntry {
            capability: "scenario-event-media-copy".into(),
            status: CapabilityStatus::Supported,
            message: "事件图片、媒体和弹窗资源进入 SHA-256 库存，可通过语义命令原子新增或替换"
                .into(),
        },
        CapabilityEntry {
            capability: "scenario-event-media-preview".into(),
            status: CapabilityStatus::Supported,
            message: "事件图片、APNG 与音频可从冻结库存返回原始字节供编辑器单项预览；不授予任意路径读取"
                .into(),
        },
        CapabilityEntry {
            capability: "scenario-event-popup-layout-edit".into(),
            status: CapabilityStatus::Supported,
            message: "事件弹窗布局按 960×640 严格 v3 协议编辑；旧版 v1/v2 保存时显式迁移".into(),
        },
    ]
}

pub(super) fn join_map_ids(map_ids: &[u32]) -> String {
    map_ids
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn validate_import_id(value: &str) -> Result<(), CommandError> {
    if value.is_empty()
        || value.len() > 72
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(CommandError::new(
            "INVALID_COMMAND",
            "导入工作副本 ID 必须为 1 到 72 位 ASCII 字母、数字、连字符或下划线",
            false,
        )
        .field("importId"));
    }
    Ok(())
}

pub(super) fn validate_scenario_id(value: &str) -> Result<(), CommandError> {
    if value.is_empty() || value.len() > 160 || value.chars().any(char::is_control) {
        return Err(CommandError::new(
            "INVALID_COMMAND",
            "场景 ID 必须为 1 到 160 个不含控制字符的字符",
            false,
        )
        .field("scenarioId"));
    }
    Ok(())
}

pub(super) fn validate_scenario_alliance_assignment(value: &str) -> Result<(), CommandError> {
    let valid = domain::is_custom_alliance_code(value) || domain::is_numeric_alliance_code(value) || value == "n"
        || (value.len() == 1 && value.as_bytes()[0].is_ascii_lowercase() && value != "d");
    if valid {
        return Ok(());
    }
    Err(CommandError::new(
        "INVALID_SCENARIO_ALLIANCE_ASSIGNMENT",
        "目标阵营必须是有效字母、非负 32 位整数或 xrrggbb 颜色代码，或使用 n 表示中立",
        false,
    )
    .field("alliance"))
}

pub(super) fn increment_revision(current: u64) -> Result<u64, CommandError> {
    current
        .checked_add(1)
        .ok_or_else(|| CommandError::new("INVALID_COMMAND", "revision 已达到上限", false))
}

pub(super) fn issue_at(mut issue: ValidationIssue, field: String) -> ValidationIssue {
    issue.field = Some(field);
    issue
}

pub(super) fn issue_under(mut issue: ValidationIssue, prefix: &str) -> ValidationIssue {
    issue.field = Some(match issue.field.take() {
        Some(field) => format!("{prefix}.{field}"),
        None => prefix.to_owned(),
    });
    issue
}
