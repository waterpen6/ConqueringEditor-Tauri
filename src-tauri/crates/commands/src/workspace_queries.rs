use super::*;

impl WorkspaceService {
    pub fn query_map_area_anchor(
        &self,
        request: CommandEnvelope<domain::MapAreaAnchorPayload>,
    ) -> Result<domain::CanonicalPoint, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let imported = self.imported_packages.get(&request.payload.import_id)
            .ok_or_else(|| CommandError::new("UNKNOWN_IMPORT", "定位地块的地图工作副本不存在", false))?;
        let map = imported.maps.get(&request.payload.map_id)
            .ok_or_else(|| CommandError::new("UNKNOWN_MAP", "定位地块的地图不存在", false))?;
        let area = map.areas.get(&request.payload.area_id)
            .ok_or_else(|| CommandError::new("UNKNOWN_AREA", "目标地块不存在", false))?;
        Ok(area.anchors.army)
    }

    pub fn prepare_viewport_query(
        &self,
        query: ViewportQuery,
    ) -> Result<PreparedViewportQuery, CommandError> {
        let summary = self.project_summary()?;
        let imported = self
            .imported_packages
            .get(&query.import_id)
            .ok_or_else(|| {
                CommandError::new("UNKNOWN_IMPORT", "视口工作副本不存在或已失效", false)
                    .field("importId")
            })?;
        let map = imported.maps.get(&query.map_id).ok_or_else(|| {
            CommandError::new(
                "UNKNOWN_MAP",
                format!("导入工作副本不包含地图 {}", query.map_id),
                false,
            )
            .field("mapId")
        })?;
        let index = imported
            .viewport_indexes
            .get(&query.map_id)
            .ok_or_else(|| CommandError::internal("目标地图的视口空间索引意外丢失"))?;
        Ok(PreparedViewportQuery {
            patch: viewport::prepare_viewport_patch(map, index, &query, summary.revision)?,
        })
    }

    pub fn query_viewport(&self, query: ViewportQuery) -> Result<Vec<u8>, CommandError> {
        self.prepare_viewport_query(query)?.run()
    }

    pub fn prepare_map_object_layout_query(&self, query: ViewportQuery) -> Result<PreparedViewportQuery, CommandError> {
        let summary = self.project_summary()?;
        let imported = self.imported_packages.get(&query.import_id)
            .ok_or_else(|| CommandError::new("UNKNOWN_IMPORT", "微调地图工作副本不存在或已失效", false))?;
        let map = imported.maps.get(&query.map_id)
            .ok_or_else(|| CommandError::new("UNKNOWN_MAP", "微调地图不存在", false))?;
        let index = imported.viewport_indexes.get(&query.map_id)
            .ok_or_else(|| CommandError::internal("微调地图空间索引丢失"))?;
        Ok(PreparedViewportQuery { patch: viewport::prepare_map_object_layout(map, index, &query, summary.revision)? })
    }

    pub fn prepare_map_visual_manifest(
        &self,
        request: CommandEnvelope<MapVisualManifestPayload>,
    ) -> Result<PreparedMapVisualManifest, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let imported = self
            .imported_packages
            .get(&request.payload.import_id)
            .ok_or_else(|| {
                CommandError::new("UNKNOWN_IMPORT", "地图视觉工作副本不存在或已失效", false)
                    .field("importId")
            })?;
        let map = imported.maps.get(&request.payload.map_id).ok_or_else(|| {
            CommandError::new(
                "UNKNOWN_MAP",
                format!("导入工作副本不包含地图 {}", request.payload.map_id),
                false,
            )
            .field("mapId")
        })?;
        Ok(PreparedMapVisualManifest {
            working_copy_path: imported.working_copy_path.clone(),
            source: PreparedMapVisualSource::from_contract(&imported.contract, map)?,
        })
    }

    pub fn prepare_map_visual_asset(
        &self,
        request: CommandEnvelope<MapVisualAssetPayload>,
    ) -> Result<PreparedMapVisualAsset, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let imported = self
            .imported_packages
            .get(&request.payload.import_id)
            .ok_or_else(|| {
                CommandError::new("UNKNOWN_IMPORT", "地图视觉工作副本不存在或已失效", false)
                    .field("importId")
            })?;
        let map = imported.maps.get(&request.payload.map_id).ok_or_else(|| {
            CommandError::new(
                "UNKNOWN_MAP",
                format!("导入工作副本不包含地图 {}", request.payload.map_id),
                false,
            )
            .field("mapId")
        })?;
        Ok(PreparedMapVisualAsset {
            working_copy_path: imported.working_copy_path.clone(),
            source: PreparedMapVisualSource::from_contract(&imported.contract, map)?,
            asset_key: request.payload.asset_key,
        })
    }

    pub fn prepare_map_annotation_asset(
        &self,
        request: CommandEnvelope<MapAnnotationAssetPayload>,
    ) -> Result<PreparedMapAnnotationAsset, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let imported = self
            .imported_packages
            .get(&request.payload.import_id)
            .ok_or_else(|| {
                CommandError::new("UNKNOWN_IMPORT", "地图图标工作副本不存在或已失效", false)
                    .field("importId")
            })?;
        let map = imported.maps.get(&request.payload.map_id).ok_or_else(|| {
            CommandError::new(
                "UNKNOWN_MAP",
                format!("导入工作副本不包含地图 {}", request.payload.map_id),
                false,
            )
            .field("mapId")
        })?;
        let asset = map
            .annotation_assets
            .iter()
            .find(|asset| asset.id == request.payload.asset_id)
            .ok_or_else(|| {
                CommandError::new("UNKNOWN_MAP_ANNOTATION_ASSET", "地图图标素材不存在", false)
                    .field("assetId")
            })?;
        Ok(PreparedMapAnnotationAsset {
            working_copy_path: imported.working_copy_path.clone(),
            relative_path: asset.file.clone(),
        })
    }

    pub fn prepare_map_visual_area_mask(
        &mut self,
        request: CommandEnvelope<MapVisualAreaMaskPayload>,
    ) -> Result<PreparedMapVisualAreaMask, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let import_id = request.payload.import_id;
        let map_id = request.payload.map_id;
        let region = request.payload.region;
        let (working_copy_path, verified_working_copy_sha256, map) = {
            let imported = self.imported_packages.get(&import_id).ok_or_else(|| {
                CommandError::new("UNKNOWN_IMPORT", "地图视觉工作副本不存在或已失效", false)
                    .field("importId")
            })?;
            let map = imported.maps.get(&map_id).ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_MAP",
                    format!("导入工作副本不包含地图 {map_id}"),
                    false,
                )
                .field("mapId")
            })?;
            let working_copy_path = imported.working_copy_path.clone();
            let verified_working_copy_sha256 = imported
                .verified_working_copy_identity
                .as_ref()
                .filter(|identity| identity.path == working_copy_path)
                .map(|identity| identity.sha256.clone());
            (
                working_copy_path,
                verified_working_copy_sha256,
                NativeMapVisualGeometry::from(map),
            )
        };
        let cache_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .join(MAP_AREA_MASK_CACHE_DIRECTORY);
        let expected_prefetch_key = MapAreaMaskPrefetchKey {
            import_id,
            working_copy_path: working_copy_path.clone(),
            verified_working_copy_sha256: verified_working_copy_sha256.clone(),
            map_id: map.metadata.map_id,
            map_width: map.metadata.width,
            map_height: map.metadata.height,
        };
        let prefetched = take_map_area_mask_prefetch(
            &mut self.map_area_mask_prefetch,
            &expected_prefetch_key,
        );
        Ok(PreparedMapVisualAreaMask {
            cache_root,
            working_copy_path,
            verified_working_copy_sha256,
            map,
            region: Some(region),
            cache_only: false,
            prefetched,
        })
    }

    pub fn prepare_country_visual_atlas_texture(
        &self,
        request: CommandEnvelope<CountryVisualAtlasTexturePayload>,
    ) -> Result<PreparedCountryVisualAtlasTexture, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        if !matches!(
            request.payload.descriptor_file.as_str(),
            "army_hd.xml" | "flag_hd.xml"
        ) {
            return Err(CommandError::new(
                "UNKNOWN_COUNTRY_VISUAL_ATLAS",
                "地图对象渲染只能读取 army_hd.xml 或 flag_hd.xml 对应纹理",
                false,
            )
            .field("descriptorFile"));
        }
        let imported = self
            .managed_resources
            .get_typed::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级国家视觉工作副本不存在或已失效",
                    false,
                )
            })?;
        if !imported
            .contract
            .atlases
            .contains_key(&request.payload.descriptor_file)
        {
            return Err(CommandError::new(
                "UNKNOWN_COUNTRY_VISUAL_ATLAS",
                format!(
                    "{} 不在当前冻结国家视觉库存中",
                    request.payload.descriptor_file
                ),
                false,
            )
            .field("descriptorFile"));
        }
        Ok(PreparedCountryVisualAtlasTexture {
            working_copy_path: imported.working_copy_path.clone(),
            contract: imported.contract.clone(),
            descriptor_file: request.payload.descriptor_file,
        })
    }

    pub fn prepare_managed_image_preview(
        &self,
        request: CommandEnvelope<ManagedImagePreviewPayload>,
    ) -> Result<PreparedManagedImagePreview, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let resource_id = managed_preview_resource_id(&request.payload.resource_id, "图片")?;
        self.managed_resources
            .prepare_image_preview_png(resource_id, &request.payload.selector)
    }

    pub fn query_managed_image_preview(
        &self,
        request: CommandEnvelope<ManagedImagePreviewPayload>,
    ) -> Result<Vec<u8>, CommandError> {
        self.prepare_managed_image_preview(request)?.run()
    }

    pub fn prepare_managed_image_preview_export(
        &self,
        request: CommandEnvelope<ExportManagedImagePreviewPayload>,
    ) -> Result<PreparedManagedImagePreviewExport, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let revision = self.project_summary()?.revision;
        let resource_id = managed_preview_resource_id(&request.payload.resource_id, "图片")?;
        let preview = self
            .managed_resources
            .prepare_image_preview_png(resource_id, &request.payload.selector)?;
        PreparedManagedImagePreviewExport::new(
            request.operation_id,
            revision,
            request.payload.target_path,
            preview,
        )
    }

    pub fn prepare_managed_audio_preview(
        &self,
        request: CommandEnvelope<ManagedAudioPreviewPayload>,
    ) -> Result<PreparedManagedAudioPreview, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let resource_id = managed_preview_resource_id(&request.payload.resource_id, "音频")?;
        self.managed_resources
            .prepare_audio_preview_mp3(resource_id, &request.payload.selector)
    }

    pub fn query_managed_audio_preview(
        &self,
        request: CommandEnvelope<ManagedAudioPreviewPayload>,
    ) -> Result<Vec<u8>, CommandError> {
        self.prepare_managed_audio_preview(request)?.run()
    }

    pub fn prepare_asset_library_item(
        &self,
        request: CommandEnvelope<AssetLibraryItemPayload>,
    ) -> Result<PreparedAssetLibraryItem, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        if request.payload.import_id != ASSET_LIBRARY_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "素材预览只能读取项目级统一素材库",
                false,
            )
            .field("importId"));
        }
        let imported = self
            .managed_resources
            .get_typed::<ImportedAssetLibrary>(ASSET_LIBRARY_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级统一素材库工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        prepare_asset_library_item(imported, request.payload.asset_id)
    }

    pub fn query_asset_library_item(
        &self,
        request: CommandEnvelope<AssetLibraryItemPayload>,
    ) -> Result<AssetLibraryItemContent, CommandError> {
        self.prepare_asset_library_item(request)?.run()
    }

    pub fn prepare_asset_library_item_export(
        &self,
        request: CommandEnvelope<ExportAssetLibraryItemPayload>,
    ) -> Result<PreparedAssetLibraryItemExport, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let revision = self.project_summary()?.revision;
        if request.payload.import_id != ASSET_LIBRARY_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "素材另存只能读取项目级统一素材库",
                false,
            )
            .field("importId"));
        }
        let imported = self
            .managed_resources
            .get_typed::<ImportedAssetLibrary>(ASSET_LIBRARY_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级统一素材库工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        prepare_asset_library_item_export(
            request.operation_id,
            revision,
            imported,
            request.payload.asset_id,
            request.payload.target_path,
        )
    }

    pub fn prepare_event_asset_preview(
        &self,
        request: CommandEnvelope<EventAssetPreviewPayload>,
    ) -> Result<PreparedEventAssetPreview, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let import_id = request.payload.import_id.trim();
        if import_id.is_empty() || import_id != request.payload.import_id {
            return Err(CommandError::new(
                "INVALID_EVENT_ASSET_PREVIEW",
                "事件媒体预览的工作副本 ID 不能为空或包含首尾空白",
                false,
            )
            .field("importId"));
        }
        let relative_path = normalize_event_asset_path(&request.payload.relative_path)
            .map_err(|error| error.field("relativePath"))?;
        let imported = self
            .imported_event_documents
            .get(import_id)
            .ok_or_else(|| {
                CommandError::new("UNKNOWN_IMPORT", "事件工作副本不存在或已失效", false)
                    .field("importId")
            })?;
        let asset = imported
            .contract
            .assets
            .iter()
            .find(|asset| asset.relative_path == relative_path)
            .ok_or_else(|| {
                CommandError::new(
                    "EVENT_ASSET_PREVIEW_UNAVAILABLE",
                    "请求的事件媒体不在当前冻结库存中",
                    false,
                )
                .field("relativePath")
            })?;
        if asset.kind == EventAssetKind::PopupLayout {
            return Err(CommandError::new(
                "EVENT_ASSET_PREVIEW_UNSUPPORTED",
                "事件弹窗布局只能通过专用布局设计器查看",
                false,
            )
            .field("relativePath"));
        }
        Ok(PreparedEventAssetPreview {
            working_copy_path: imported.working_copy_path.clone(),
            asset: asset.clone(),
        })
    }

    pub fn query_event_asset_preview(
        &self,
        request: CommandEnvelope<EventAssetPreviewPayload>,
    ) -> Result<Vec<u8>, CommandError> {
        self.prepare_event_asset_preview(request)?.run()
    }

    pub fn prepare_event_runtime_preview(
        &self,
        request: CommandEnvelope<EventRuntimePreviewPayload>,
    ) -> Result<PreparedEventRuntimePreview, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let import_id = request.payload.import_id.trim();
        if import_id.is_empty() || import_id != request.payload.import_id {
            return Err(CommandError::new(
                "INVALID_EVENT_RUNTIME_PREVIEW",
                "事件运行时预览的工作副本 ID 不能为空或包含首尾空白",
                false,
            )
            .field("importId"));
        }
        let imported = self
            .imported_event_documents
            .get(import_id)
            .ok_or_else(|| {
                CommandError::new("UNKNOWN_IMPORT", "事件工作副本不存在或已失效", false)
                    .field("importId")
            })?;
        let source_assets_root = imported.source_path.parent().ok_or_else(|| {
            CommandError::new(
                "EVENT_RUNTIME_PREVIEW_UNAVAILABLE",
                "无法定位事件文件对应的游戏素材目录",
                false,
            )
            .field("importId")
        })?;
        Ok(PreparedEventRuntimePreview {
            source_assets_root: source_assets_root.to_path_buf(),
            kind: request.payload.kind,
        })
    }

    pub fn query_event_runtime_preview(
        &self,
        request: CommandEnvelope<EventRuntimePreviewPayload>,
    ) -> Result<Vec<u8>, CommandError> {
        self.prepare_event_runtime_preview(request)?.run()
    }

    pub fn export_artifact(
        &self,
        request: CommandEnvelope<ExportRequest>,
    ) -> Result<CommandResult<ExportResult>, CommandError> {
        self.export_artifact_with_control(request, &|| false, &|| true, &mut |_| {})
    }

    pub fn export_artifact_with_control(
        &self,
        request: CommandEnvelope<ExportRequest>,
        is_canceled: &dyn Fn() -> bool,
        begin_commit: &dyn Fn() -> bool,
        on_progress: &mut dyn FnMut(WorkspaceOperationProgressUpdate),
    ) -> Result<CommandResult<ExportResult>, CommandError> {
        let mut control = TransactionalOperationControl {
            total: EXPORT_TOTAL_STEPS,
            is_canceled,
            begin_commit,
            on_progress,
        };
        control.checkpoint(
            "validating",
            0,
            "正在校验导出来源、目标与 revision",
            "deployment.export.progress.validating",
        )?;
        let result = self.export_artifact_inner(request, &mut control)?;
        control.report(
            "finalizing",
            4,
            "正在整理导出结果与诊断信息",
            "deployment.export.progress.finalizing",
            false,
        );
        control.report_with_params(
            "completed",
            EXPORT_TOTAL_STEPS,
            "导出操作已完成",
            "deployment.export.progress.completed",
            BTreeMap::from([
                ("entryCount".into(), result.value.entry_count.to_string()),
                ("archiveBytes".into(), result.value.archive_bytes.to_string()),
            ]),
            false,
        );
        Ok(result)
    }

    pub(super) fn export_artifact_inner(
        &self,
        request: CommandEnvelope<ExportRequest>,
        control: &mut TransactionalOperationControl<'_>,
    ) -> Result<CommandResult<ExportResult>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let summary = self.project_summary()?;
        let import_id = request.payload.import_id.trim();
        if import_id.is_empty() {
            return Err(CommandError::new(
                "INVALID_EXPORT_SOURCE",
                "导出工作副本 ID 不能为空",
                false,
            )
            .field("importId"));
        }
        if self.managed_resources.contains(import_id) {
            let target_value = request.payload.target_path.trim();
            if target_value.is_empty() {
                return Err(CommandError::new(
                    "INVALID_EXPORT_TARGET",
                    "受管资源导出目标不能为空",
                    false,
                )
                .field("targetPath"));
            }
            let transaction_root = self
                .working_copy_root
                .as_ref()
                .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
                .join("export-transactions");
            control.checkpoint(
                "reading",
                1,
                "正在读取受管资源与冻结库存",
                "deployment.export.progress.reading",
            )?;
            control.checkpoint(
                "preparing",
                2,
                "正在准备受管资源聚合导出事务",
                "deployment.export.progress.preparing",
            )?;
            control.enter_commit(
                "committing",
                3,
                "受管资源导出 Provider 正在执行原子提交",
                "deployment.export.progress.committing",
            )?;
            let exported = self.managed_resources.export(
                import_id,
                &request.payload.format,
                Path::new(target_value),
                &transaction_root,
                &request.operation_id,
            )?;
            return Ok(CommandResult {
                operation_id: request.operation_id,
                revision: summary.revision,
                value: ExportResult {
                    import_id: import_id.to_owned(),
                    format: request.payload.format,
                    artifact_path: exported.artifact_path.to_string_lossy().into_owned(),
                    entry_count: exported.entry_count,
                    archive_bytes: exported.total_bytes,
                },
                warnings: exported.warnings,
            });
        }
        if let Some(imported) = self.imported_scenarios.get(import_id) {
            if request.payload.format != "scenario-xml" {
                return Err(CommandError::new(
                    "LOSSY_EXPORT_BLOCKED",
                    "场景工作副本只允许按 scenario-xml 原语义导出",
                    false,
                )
                .field("format"));
            }
            let target_value = request.payload.target_path.trim();
            let target = Path::new(target_value);
            if target_value.is_empty()
                || target.file_name().and_then(|name| name.to_str())
                    != Some(imported.contract.file_name.as_str())
            {
                return Err(CommandError::new(
                    "INVALID_EXPORT_TARGET",
                    format!(
                        "场景导出必须保留文件身份 {}，可选择不同目录",
                        imported.contract.file_name
                    ),
                    false,
                )
                .field("targetPath"));
            }
            control.checkpoint(
                "reading",
                1,
                "正在读取并复检场景工作副本",
                "deployment.export.progress.reading",
            )?;
            let inspection = load_verified_scenario_xml_inspection(
                &imported.working_copy_path,
                &imported.contract,
            )?;
            if inspection.scenario != imported.scenario
                || inspection.world_wrap_eligibility != imported.world_wrap_eligibility
            {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "场景 XML 或运行证据的磁盘规范状态与内存状态不一致",
                    false,
                ));
            }
            let transaction = prepare_atomic_file_write(target, &request.operation_id)?;
            if transaction
                .target_path()
                .starts_with(&imported.working_copy_path)
            {
                return Err(CommandError::new(
                    "UNSAFE_PATH",
                    "导出目标不能位于受控工作副本内部",
                    false,
                )
                .field("targetPath"));
            }
            let bytes = fs::read(
                imported
                    .working_copy_path
                    .join(&imported.contract.file_name),
            )
            .map_err(|error| {
                CommandError::new(
                    "READ_FAILED",
                    format!("无法读取场景工作副本：{error}"),
                    true,
                )
            })?;
            transaction.write_bytes(&bytes)?;
            control.checkpoint(
                "verifying",
                2,
                "场景导出暂存文件已完成复检",
                "deployment.export.progress.verifying",
            )?;
            control.enter_commit(
                "committing",
                3,
                "正在原子提交场景 XML",
                "deployment.export.progress.committing",
            )?;
            let artifact_path = transaction.commit()?;
            return Ok(CommandResult {
                operation_id: request.operation_id,
                revision: summary.revision,
                value: ExportResult {
                    import_id: import_id.to_owned(),
                    format: "scenario-xml".into(),
                    artifact_path: artifact_path.to_string_lossy().into_owned(),
                    entry_count: 1,
                    archive_bytes: bytes.len() as u64,
                },
                warnings: Vec::new(),
            });
        }
        if let Some(imported) = self.imported_event_documents.get(import_id) {
            if request.payload.format != "scenario-events-xml" {
                return Err(CommandError::new(
                    "LOSSY_EXPORT_BLOCKED",
                    "事件工作副本只允许按 scenario-events-xml 原语义导出",
                    false,
                )
                .field("format"));
            }
            let target_value = request.payload.target_path.trim();
            let target = Path::new(target_value);
            if target_value.is_empty()
                || target.file_name().and_then(|name| name.to_str())
                    != Some(imported.contract.file_name.as_str())
            {
                return Err(CommandError::new(
                    "INVALID_EXPORT_TARGET",
                    format!(
                        "事件导出必须保留权威文件名 {}，可选择不同目录",
                        imported.contract.file_name
                    ),
                    false,
                )
                .field("targetPath"));
            }
            control.checkpoint(
                "reading",
                1,
                "正在读取并复检事件工作副本与媒体库存",
                "deployment.export.progress.reading",
            )?;
            let inspection = load_verified_scenario_events_xml_inspection(
                &imported.working_copy_path,
                &imported.contract,
            )?;
            if inspection.document != imported.document
                || inspection.popup_layout != imported.popup_layout
            {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "事件 XML 或弹窗布局的磁盘规范状态与内存状态不一致",
                    false,
                ));
            }
            let semantic_issues = validate_scenario_event_bundle(
                &inspection.document,
                &imported.contract,
                inspection.popup_layout.as_ref(),
            );
            let blocking = semantic_issues
                .iter()
                .filter(|issue| matches!(issue.level, domain::IssueLevel::Error))
                .collect::<Vec<_>>();
            if !blocking.is_empty() {
                return Err(CommandError::new(
                    "EVENT_EXPORT_VALIDATION_FAILED",
                    format!(
                        "事件工作副本仍有 {} 项阻断错误：{}",
                        blocking.len(),
                        blocking
                            .iter()
                            .take(3)
                            .map(|issue| issue.message.as_str())
                            .collect::<Vec<_>>()
                            .join("；")
                    ),
                    false,
                ));
            }
            let transaction_root = self
                .working_copy_root
                .as_ref()
                .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
                .join("export-transactions");
            let exported = export_scenario_event_bundle(
                imported,
                target,
                &transaction_root,
                &request.operation_id,
                control,
            )?;
            let mut warnings = semantic_issues;
            if let Some(backup_path) = exported.retained_backup {
                warnings.push(ValidationIssue::warning(
                    "EVENT_EXPORT_BACKUP_RETAINED",
                    format!(
                        "导出已完成，但目标目录在交换期间出现并发内容；可恢复备份保留于 {}",
                        backup_path.display()
                    ),
                ));
            }
            return Ok(CommandResult {
                operation_id: request.operation_id,
                revision: summary.revision,
                value: ExportResult {
                    import_id: import_id.to_owned(),
                    format: "scenario-events-xml".into(),
                    artifact_path: exported.artifact_path.to_string_lossy().into_owned(),
                    entry_count: exported.entry_count,
                    archive_bytes: exported.total_bytes,
                },
                warnings,
            });
        }
        let imported = self.imported_packages.get(import_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_IMPORT", "导出工作副本不存在或已失效", false)
                .field("importId")
        })?;
        let source_format = imported.contract.format_name();
        if request.payload.format != source_format {
            return Err(CommandError::new(
                "LOSSY_EXPORT_BLOCKED",
                format!(
                    "当前工作副本来自 {source_format}，请求导出为 {}；跨版本转换缺少可证明的完整字段，已阻断",
                    request.payload.format
                ),
                false,
            )
            .field("format"));
        }
        let target_value = request.payload.target_path.trim();
        if target_value.is_empty() {
            return Err(
                CommandError::new("UNSAFE_PATH", "导出目标不能为空", false).field("targetPath")
            );
        }
        let target = Path::new(target_value);
        let expected_extension = imported.contract.expected_extension();
        if target
            .extension()
            .and_then(|extension| extension.to_str())
            .is_none_or(|extension| !extension.eq_ignore_ascii_case(expected_extension))
        {
            return Err(CommandError::new(
                "INVALID_EXPORT_TARGET",
                format!(
                    "{} 导出目标必须使用 .{expected_extension} 扩展名",
                    imported.contract.source_label()
                ),
                false,
            )
            .field("targetPath"));
        }
        control.checkpoint(
            "reading",
            1,
            "正在读取并复检地图工程工作副本",
            "deployment.export.progress.reading",
        )?;
        load_verified_project_artifact_working_copy(
            &imported.working_copy_path,
            &imported.contract,
        )?;
        let transaction = prepare_atomic_file_write(target, &request.operation_id)?;
        if transaction
            .target_path()
            .starts_with(&imported.working_copy_path)
        {
            return Err(CommandError::new(
                "UNSAFE_PATH",
                "导出目标不能位于受控工作副本内部",
                false,
            )
            .field("targetPath"));
        }
        control.checkpoint(
            "staging",
            2,
            "正在生成可复检的导出归档",
            "deployment.export.progress.staging",
        )?;
        let written = write_project_artifact_archive(
            &imported.working_copy_path,
            &imported.contract,
            transaction.staging_path(),
        )?;
        let output_kind = if imported.contract.is_native() {
            ArtifactKind::NativePackage
        } else {
            ArtifactKind::Wc2Project
        };
        let inspected = inspect_project_artifact_archive(transaction.staging_path(), output_kind)?;
        if inspected.contract != imported.contract
            || inspected.entry_count != written.entry_count
            || inspected.total_uncompressed_bytes != written.total_uncompressed_bytes
        {
            return Err(CommandError::new(
                "EXPORT_VERIFICATION_FAILED",
                "导出归档复检结果与工作副本不一致",
                false,
            ));
        }
        control.checkpoint(
            "verifying",
            2,
            "导出归档已通过协议与库存复检",
            "deployment.export.progress.verifying",
        )?;
        control.enter_commit(
            "committing",
            3,
            "正在原子提交导出归档",
            "deployment.export.progress.committing",
        )?;
        let artifact_path = transaction.commit()?;
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: summary.revision,
            value: ExportResult {
                import_id: import_id.to_owned(),
                format: source_format,
                artifact_path: artifact_path.to_string_lossy().into_owned(),
                entry_count: written.entry_count as u64,
                archive_bytes: written.archive_bytes,
            },
            warnings: Vec::new(),
        })
    }

}
