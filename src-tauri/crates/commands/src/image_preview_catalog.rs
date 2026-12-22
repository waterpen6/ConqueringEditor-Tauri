use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

use domain::{CommandEnvelope, CommandError, EventAssetKind, EventAssetPreviewPayload,
    EventAssetSummary, EventRuntimePreviewPayload, ManagedImagePreviewPayload};

use crate::{managed_resources::ManagedResourceRegistry, project_path_support::managed_preview_resource_id,
    PreparedEventAssetPreview, PreparedEventRuntimePreview, PreparedManagedImagePreview, WorkspaceService};

struct EventPreviewSource {
    source_path: PathBuf,
    working_copy_path: PathBuf,
    assets: Vec<EventAssetSummary>,
}

pub struct ManagedImagePreviewCatalog {
    revision: Option<u64>,
    resources: ManagedResourceRegistry,
    events: BTreeMap<String, Arc<EventPreviewSource>>,
}

impl WorkspaceService {
    pub fn managed_image_preview_catalog(&self, previous: Option<&ManagedImagePreviewCatalog>) -> ManagedImagePreviewCatalog {
        let events = self.imported_event_documents.iter().map(|(id, imported)| {
            let previous = previous.and_then(|catalog| catalog.events.get(id)).filter(|source| {
                source.working_copy_path == imported.working_copy_path && source.source_path == imported.source_path
            });
            let source = previous.cloned().unwrap_or_else(|| Arc::new(EventPreviewSource {
                source_path: imported.source_path.clone(),
                working_copy_path: imported.working_copy_path.clone(),
                assets: imported.contract.assets.clone(),
            }));
            (id.clone(), source)
        }).collect();
        ManagedImagePreviewCatalog {
            revision: self.summary.as_ref().map(|summary| summary.revision),
            resources: self.managed_resources.clone(),
            events,
        }
    }
}

impl ManagedImagePreviewCatalog {
    pub fn prepare_asset_library_item(&self, request: CommandEnvelope<domain::AssetLibraryItemPayload>) -> Result<crate::PreparedAssetLibraryItem, CommandError> {
        self.validate(&request)?;
        let id = crate::asset_library::ASSET_LIBRARY_IMPORT_ID;
        if request.payload.import_id != id {
            return Err(CommandError::new("UNKNOWN_IMPORT", "素材预览只能读取项目级统一素材库", false).field("importId"));
        }
        let resource = self.resources.get_typed::<crate::asset_library::ImportedAssetLibrary>(id)
            .ok_or_else(|| CommandError::new("UNKNOWN_IMPORT", "项目级统一素材库工作副本不存在或已失效", false).field("importId"))?;
        crate::asset_library::prepare_preview_item(resource, request.payload.asset_id)
    }

    fn validate<T>(&self, request: &CommandEnvelope<T>) -> Result<(), CommandError> {
        request.validate_api_version()?;
        let revision = self.revision.ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        if request.expected_revision.is_some_and(|expected| expected > revision) {
            return Err(CommandError::new("REVISION_CONFLICT", "图片资源版本尚未就绪", true));
        }
        Ok(())
    }

    pub fn prepare(&self, request: CommandEnvelope<ManagedImagePreviewPayload>) -> Result<PreparedManagedImagePreview, CommandError> {
        self.validate(&request)?;
        let id = managed_preview_resource_id(&request.payload.resource_id, "图片")?;
        self.resources.prepare_image_preview_png(id, &request.payload.selector)
    }

    fn event_source(&self, id: &str, invalid_code: &str) -> Result<&EventPreviewSource, CommandError> {
        if id.is_empty() || id.trim() != id {
            return Err(CommandError::new(invalid_code, "事件媒体预览的工作副本 ID 不能为空或包含首尾空白", false).field("importId"));
        }
        self.events.get(id).map(Arc::as_ref).ok_or_else(|| {
            CommandError::new("UNKNOWN_IMPORT", "事件工作副本不存在或已失效", false).field("importId")
        })
    }

    pub fn prepare_event_asset(&self, request: CommandEnvelope<EventAssetPreviewPayload>) -> Result<PreparedEventAssetPreview, CommandError> {
        self.validate(&request)?;
        let path = adapters::normalize_event_asset_path(&request.payload.relative_path).map_err(|error| error.field("relativePath"))?;
        let source = self.event_source(&request.payload.import_id, "INVALID_EVENT_ASSET_PREVIEW")?;
        let asset = source.assets.iter().find(|asset| asset.relative_path == path).ok_or_else(|| {
            CommandError::new("EVENT_ASSET_PREVIEW_UNAVAILABLE", "请求的事件媒体不在当前冻结库存中", false).field("relativePath")
        })?;
        if asset.kind == EventAssetKind::PopupLayout {
            return Err(CommandError::new("EVENT_ASSET_PREVIEW_UNSUPPORTED", "事件弹窗布局只能通过专用布局设计器查看", false).field("relativePath"));
        }
        Ok(PreparedEventAssetPreview { working_copy_path: source.working_copy_path.clone(), asset: asset.clone() })
    }

    pub fn prepare_event_runtime(&self, request: CommandEnvelope<EventRuntimePreviewPayload>) -> Result<PreparedEventRuntimePreview, CommandError> {
        self.validate(&request)?;
        let source = self.event_source(&request.payload.import_id, "INVALID_EVENT_RUNTIME_PREVIEW")?;
        let root = source.source_path.parent().ok_or_else(|| {
            CommandError::new("EVENT_RUNTIME_PREVIEW_UNAVAILABLE", "无法定位事件文件对应的游戏素材目录", false).field("importId")
        })?;
        Ok(PreparedEventRuntimePreview { source_assets_root: root.to_path_buf(), kind: request.payload.kind })
    }
}
