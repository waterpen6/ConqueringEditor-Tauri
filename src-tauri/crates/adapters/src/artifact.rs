use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Cursor,
    path::Path,
};

use domain::{
    CanonicalAnnotation, CanonicalAnnotationAsset, CanonicalArea, CanonicalBlockedEdge, CanonicalMap,
    CanonicalMapPresentation, CommandError, MapPresentationAssetTarget,
};
use image::{ImageFormat, ImageReader};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{
    canonical_map::{
        encode_native_annotation_state, encode_native_area_state, encode_native_label_state,
        encode_native_topology_state,
        load_native_package_contract_working_copy,
        load_verified_native_package_contract_working_copy,
    },
    native_package::{
        encode_native_package_resize_manifest,
        extract_native_package_archive_any, inspect_native_package_archive_any,
        parse_native_package_contract, parse_native_package_manifest_v3, working_copy_inventory,
        write_native_package_contract_archive, NativePackageContract, NativePackageMapManifestV3,
        NativePackageWriteSummary,
    },
    native_raster::{
        encode_native_map_resize_state, encode_native_raster_state,
        validate_native_raster_edit_support,
    },
    wc2_presentation::{
        encode_wc2_presentation_asset_state, encode_wc2_presentation_state,
        inspect_wc2_presentation_asset, validate_wc2_presentation_edit_support,
    },
    wc2_project::{
        encode_wc2_area_state, encode_wc2_map_resize_state, encode_wc2_map_wrap_x_state,
        encode_wc2_raster_state, encode_wc2_topology_state,
        extract_wc2_project_archive, inspect_wc2_project_archive,
        load_verified_wc2_project_working_copy, load_wc2_project_working_copy,
        refresh_wc2_project_contract, refresh_wc2_project_contract_for_map_resize,
        wc2_raster_edit_blocker, write_wc2_project_archive, Wc2ProjectContract,
    },
    ArtifactKind,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectArtifactContract {
    Native(NativePackageContract),
    Wc2(Wc2ProjectContract),
}
impl ProjectArtifactContract {
    pub fn format_name(&self) -> String {
        match self {
            Self::Native(contract) => contract.format_name().into(),
            Self::Wc2(contract) => contract.format_name(),
        }
    }

    pub fn artifact_kind_name(&self) -> String {
        match self {
            Self::Native(contract) => format!("native-package-v{}", contract.version()),
            Self::Wc2(contract) => format!("wc2-project-v{}", contract.version()),
        }
    }

    pub fn version(&self) -> u8 {
        match self {
            Self::Native(contract) => contract.version(),
            Self::Wc2(contract) => contract.version(),
        }
    }

    pub fn supports_area_edit(&self, map_id: u32) -> bool {
        match self {
            Self::Native(contract) => contract.supports_area_edit(map_id),
            Self::Wc2(contract) => contract.supports_area_edit(map_id),
        }
    }

    pub fn supports_topology_edit(&self, map_id: u32) -> bool {
        match self {
            Self::Native(contract) => contract.supports_topology_edit(map_id),
            Self::Wc2(contract) => contract.supports_topology_edit(map_id),
        }
    }

    pub fn validate_raster_edit_support(
        &self,
        root: &Path,
        map: &CanonicalMap,
    ) -> Result<(), CommandError> {
        match self {
            Self::Native(contract) => {
                if contract
                    .v3_manifest()
                    .and_then(|manifest| {
                        manifest.maps.iter().find(|item| item.map_id == map.map_id)
                    })
                    .is_some_and(|descriptor| descriptor.uses_area_mask_visuals())
                {
                    return Err(CommandError::new(
                        "LOSSY_EDIT_BLOCKED",
                        "该 native 地图使用独立地块 PNG 运行视觉；当前栅格 writer 只支持可重打包的 zone-webp 图集",
                        false,
                    ));
                }
                if !contract.supports_raster_edit(map.map_id) {
                    return Err(CommandError::new(
                        "LOSSY_EDIT_BLOCKED",
                        "该 native 地图缺少完整可写回运行视觉、包含未映射地块，或不是 native-v3/v4，禁止栅格写回",
                        false,
                    ));
                }
                validate_native_raster_edit_support(root, contract, map)
            }
            Self::Wc2(contract) => {
                if !contract.supports_area_edit(map.map_id) {
                    return Err(CommandError::new(
                        "LOSSY_EDIT_BLOCKED",
                        "该地图缺少完整地块元数据，不能同步栅格包围盒",
                        false,
                    ));
                }
                if let Some(message) = wc2_raster_edit_blocker(map) {
                    return Err(CommandError::new("LOSSY_EDIT_BLOCKED", message, false));
                }
                Ok(())
            }
        }
    }

    pub fn supports_raster_edit(&self, root: &Path, map: &CanonicalMap) -> bool {
        self.validate_raster_edit_support(root, map).is_ok()
    }

    pub fn validate_presentation_edit_support(
        &self,
        root: &Path,
        map: &CanonicalMap,
    ) -> Result<(), CommandError> {
        match self {
            Self::Native(_) => Err(CommandError::new(
                "LOSSY_EDIT_BLOCKED",
                "native v1-v4 不包含可无损写回的 .wc2map presentation 合同",
                false,
            )),
            Self::Wc2(contract) => validate_wc2_presentation_edit_support(root, contract, map),
        }
    }

    pub fn supports_presentation_edit(&self, root: &Path, map: &CanonicalMap) -> bool {
        self.validate_presentation_edit_support(root, map).is_ok()
    }

    pub fn validate_map_resize_support(
        &self,
        root: &Path,
        map: &CanonicalMap,
    ) -> Result<(), CommandError> {
        match self {
            Self::Native(contract) => {
                if !contract.supports_raster_edit(map.map_id) {
                    return Err(CommandError::new(
                        "MAP_RESIZE_UNSUPPORTED",
                        "当前原生地图缺少完整可重建的地块图集或包含未映射地块",
                        false,
                    ));
                }
                crate::native_raster::validate_native_map_resize_support(root, contract, map)
            }
            Self::Wc2(contract) => {
                if !contract.supports_area_edit(map.map_id) {
                    return Err(CommandError::new(
                        "MAP_RESIZE_UNSUPPORTED",
                        "当前地图缺少完整地块结构，无法重新生成实际尺寸",
                        false,
                    ));
                }
                validate_wc2_presentation_edit_support(root, contract, map)
            }
        }
    }

    pub fn validate_annotation_edit_support(
        &self,
        map: &CanonicalMap,
    ) -> Result<(), CommandError> {
        match self {
            Self::Native(contract) => {
                let descriptor = contract
                    .v3_manifest()
                    .and_then(|manifest| manifest.maps.iter().find(|item| item.map_id == map.map_id))
                    .ok_or_else(|| {
                        CommandError::new(
                            "UNSUPPORTED_CAPABILITY",
                            "native v1-v2 缺少可验证的地图标注元数据",
                            false,
                        )
                    })?;
                let annotations_path = format!("maps/{}/annotations.json", map.map_id);
                if !descriptor.files.metadata.contains(&annotations_path) {
                    return Err(CommandError::new(
                        "LOSSY_EDIT_BLOCKED",
                        "native-v3/v4 清单未授权地图标注元数据文件",
                        false,
                    ));
                }
                Ok(())
            }
            Self::Wc2(_) => Err(CommandError::new(
                "LOSSY_EDIT_BLOCKED",
                ".wc2map 标注必须通过完整 presentation 编辑器修改",
                false,
            )),
        }
    }

    pub fn expected_extension(&self) -> &'static str {
        match self {
            Self::Native(_) => "zip",
            Self::Wc2(_) => "wc2map",
        }
    }

    pub fn source_label(&self) -> &'static str {
        match self {
            Self::Native(_) => "原生地图包",
            Self::Wc2(_) => "WC2 编辑工程",
        }
    }

    pub fn is_native(&self) -> bool {
        matches!(self, Self::Native(_))
    }

    pub fn native_contract(&self) -> Option<&NativePackageContract> {
        match self {
            Self::Native(contract) => Some(contract),
            Self::Wc2(_) => None,
        }
    }

    pub fn native_map(&self, map_id: u32) -> Option<&NativePackageMapManifestV3> {
        self.native_contract()?
            .maps()
            .iter()
            .find(|map| map.map_id == map_id)
    }

    pub fn compatibility_notes(&self) -> &[String] {
        match self {
            Self::Native(_) => &[],
            Self::Wc2(contract) => contract.compatibility_notes(),
        }
    }

    pub fn same_project_identity(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Native(left), Self::Native(right)) => left.same_project_identity(right),
            (Self::Wc2(left), Self::Wc2(right)) => left.same_project_identity(right),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectArtifactArchiveInspection {
    pub contract: ProjectArtifactContract,
    pub entry_count: usize,
    pub total_uncompressed_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectPresentationAssetEvidence {
    pub relative_path: String,
    pub sha256: String,
    pub reference_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectPresentationAssetState {
    pub file: ArtifactStateFile,
    pub before_sha256: String,
    pub after_sha256: String,
}

pub struct ProjectAnnotationAssetState {
    pub asset: CanonicalAnnotationAsset,
    pub annotation_assets: Vec<CanonicalAnnotationAsset>,
    pub files: Vec<ArtifactStateFile>,
}

const MAX_ANNOTATION_ASSET_BYTES: u64 = 16 * 1024 * 1024;
const MAX_ANNOTATION_ASSET_TOTAL_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ANNOTATION_ASSET_COUNT: usize = 256;

pub fn extract_project_artifact_archive(
    path: &Path,
    destination: &Path,
    kind: ArtifactKind,
) -> Result<ProjectArtifactArchiveInspection, CommandError> {
    match kind {
        ArtifactKind::NativePackage => {
            let inspection = extract_native_package_archive_any(path, destination)?;
            Ok(ProjectArtifactArchiveInspection {
                contract: ProjectArtifactContract::Native(inspection.contract),
                entry_count: inspection.entry_count,
                total_uncompressed_bytes: inspection.total_uncompressed_bytes,
            })
        }
        ArtifactKind::Wc2Project => {
            let inspection = extract_wc2_project_archive(path, destination)?;
            Ok(ProjectArtifactArchiveInspection {
                contract: ProjectArtifactContract::Wc2(inspection.contract),
                entry_count: inspection.entry_count,
                total_uncompressed_bytes: inspection.total_uncompressed_bytes,
            })
        }
        _ => Err(unsupported_artifact(
            "当前制品不是可导入的 native v1-v4 或 .wc2map v1-v8 工程",
        )),
    }
}

pub fn inspect_project_artifact_archive(
    path: &Path,
    kind: ArtifactKind,
) -> Result<ProjectArtifactArchiveInspection, CommandError> {
    match kind {
        ArtifactKind::NativePackage => {
            let inspection = inspect_native_package_archive_any(path)?;
            Ok(ProjectArtifactArchiveInspection {
                contract: ProjectArtifactContract::Native(inspection.contract),
                entry_count: inspection.entry_count,
                total_uncompressed_bytes: inspection.total_uncompressed_bytes,
            })
        }
        ArtifactKind::Wc2Project => {
            let inspection = inspect_wc2_project_archive(path)?;
            Ok(ProjectArtifactArchiveInspection {
                contract: ProjectArtifactContract::Wc2(inspection.contract),
                entry_count: inspection.entry_count,
                total_uncompressed_bytes: inspection.total_uncompressed_bytes,
            })
        }
        _ => Err(unsupported_artifact(
            "当前制品不是可复检的 native v1-v4 或 .wc2map v1-v8 工程",
        )),
    }
}

pub fn load_project_artifact_working_copy(
    root: &Path,
    contract: &ProjectArtifactContract,
) -> Result<Vec<CanonicalMap>, CommandError> {
    match contract {
        ProjectArtifactContract::Native(contract) => {
            load_native_package_contract_working_copy(root, contract)
        }
        ProjectArtifactContract::Wc2(contract) => load_wc2_project_working_copy(root, contract),
    }
}

pub fn load_verified_project_artifact_working_copy(
    root: &Path,
    contract: &ProjectArtifactContract,
) -> Result<Vec<CanonicalMap>, CommandError> {
    match contract {
        ProjectArtifactContract::Native(contract) => {
            load_verified_native_package_contract_working_copy(root, contract)
        }
        ProjectArtifactContract::Wc2(contract) => {
            load_verified_wc2_project_working_copy(root, contract)
        }
    }
}

pub fn inspect_project_artifact_working_copy(
    root: &Path,
    format: &str,
) -> Result<(ProjectArtifactContract, Vec<CanonicalMap>), CommandError> {
    let entry_names = working_copy_inventory(root)?;
    let contract = if format.starts_with("native-v") {
        let manifest = std::fs::read(root.join("manifest.json")).map_err(|error| {
            CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                format!("无法读取 native 工作副本 manifest.json：{error}"),
                false,
            )
        })?;
        ProjectArtifactContract::Native(parse_native_package_contract(&manifest, &entry_names)?)
    } else if format.starts_with("wc2map-v") {
        ProjectArtifactContract::Wc2(crate::wc2_project::inspect_wc2_project_working_copy(root)?)
    } else {
        return Err(CommandError::new(
            "UNSUPPORTED_SESSION_RESOURCE",
            format!("不支持从格式 {format} 恢复项目归档"),
            false,
        ));
    };
    if contract.format_name() != format {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "项目归档工作副本格式与会话检查点不一致",
            false,
        ));
    }
    let maps = load_verified_project_artifact_working_copy(root, &contract)?;
    Ok((contract, maps))
}

pub fn encode_project_area_type_selection(
    root: &Path,
    contract: &ProjectArtifactContract,
    map_id: u32,
    selected: &[u32],
) -> Result<Option<(ArtifactStateFile, Vec<u32>)>, CommandError> {
    let ProjectArtifactContract::Native(native) = contract else { return Ok(None); };
    let Some(map) = native.v3_manifest().and_then(|manifest| manifest.maps.iter().find(|map| map.map_id == map_id)) else { return Ok(None); };
    let Some(compatibility) = &map.compatibility else { return Ok(None); };
    let changed = selected.iter().copied().filter(|id| compatibility.source_area_type_tokens.contains_key(id)).collect::<Vec<_>>();
    if changed.is_empty() { return Ok(None); }
    let bytes = std::fs::read(root.join("manifest.json")).map_err(|error| CommandError::internal(error.to_string()))?;
    let mut manifest: serde_json::Value = serde_json::from_slice(&bytes).map_err(|error| CommandError::internal(error.to_string()))?;
    let tokens = manifest.get_mut("maps").and_then(serde_json::Value::as_array_mut)
        .and_then(|maps| maps.iter_mut().find(|map| map.get("mapId").and_then(serde_json::Value::as_u64) == Some(map_id.into())))
        .and_then(|map| map.get_mut("compatibility")).and_then(|value| value.get_mut("sourceAreaTypeTokens"))
        .and_then(serde_json::Value::as_object_mut)
        .ok_or_else(|| CommandError::internal("已验证地图的来源类型清单缺失"))?;
    for id in selected { tokens.remove(&id.to_string()); }
    let bytes = serde_json::to_vec_pretty(&manifest).map_err(|error| CommandError::internal(error.to_string()))?;
    Ok(Some((ArtifactStateFile { relative_path: "manifest.json".into(), bytes }, changed)))
}

pub fn encode_project_area_state(
    root: &Path,
    contract: &ProjectArtifactContract,
    map: &CanonicalMap,
    area: &CanonicalArea,
) -> Result<Vec<ArtifactStateFile>, CommandError> {
    match contract {
        ProjectArtifactContract::Native(_) => {
            let encoded = encode_native_area_state(map, area)?.preserve_source_tax(root)?;
            Ok(vec![
                ArtifactStateFile {
                    relative_path: encoded.areas_relative_path,
                    bytes: encoded.areas_json,
                },
                ArtifactStateFile {
                    relative_path: encoded.tax_relative_path,
                    bytes: encoded.tax_xml,
                },
                ArtifactStateFile {
                    relative_path: encoded.area_binary_relative_path,
                    bytes: encoded.area_binary,
                },
            ])
        }
        ProjectArtifactContract::Wc2(_) => {
            let encoded = encode_wc2_area_state(root, map.map_id, area)?;
            Ok(vec![ArtifactStateFile {
                relative_path: encoded.relative_path,
                bytes: encoded.bytes,
            }])
        }
    }
}

pub fn encode_project_area_map_state(
    root: &Path,
    contract: &ProjectArtifactContract,
    map: &CanonicalMap,
) -> Result<Vec<ArtifactStateFile>, CommandError> {
    match contract {
        ProjectArtifactContract::Native(_) => {
            let encoded = crate::canonical_map::encode_native_area_map_state(map)?.preserve_source_tax(root)?;
            Ok(vec![
                ArtifactStateFile {
                    relative_path: encoded.areas_relative_path,
                    bytes: encoded.areas_json,
                },
                ArtifactStateFile {
                    relative_path: encoded.tax_relative_path,
                    bytes: encoded.tax_xml,
                },
                ArtifactStateFile {
                    relative_path: encoded.area_binary_relative_path,
                    bytes: encoded.area_binary,
                },
            ])
        }
        ProjectArtifactContract::Wc2(_) => Err(CommandError::new(
            "LOSSY_EDIT_BLOCKED",
            "当前全图经济批处理只支持具备原生运行文件身份的 native 地图包",
            false,
        )
        .field("mapId")),
    }
}

pub fn encode_project_topology_state(
    root: &Path,
    contract: &ProjectArtifactContract,
    source_map: &CanonicalMap,
    adjacency: &BTreeMap<u32, Vec<u32>>,
    blocked_edges: &[CanonicalBlockedEdge],
    one_way_edges: &[domain::CanonicalDirectedEdge],
) -> Result<Vec<ArtifactStateFile>, CommandError> {
    match contract {
        ProjectArtifactContract::Native(_) => {
            let mut target_map = source_map.clone();
            target_map.adjacency = adjacency.clone();
            target_map.blocked_edges = blocked_edges.to_vec();
            target_map.one_way_edges = one_way_edges.to_vec();
            let encoded = encode_native_topology_state(&target_map, blocked_edges)?;
            Ok(vec![
                ArtifactStateFile {
                    relative_path: encoded.adjacency_relative_path,
                    bytes: encoded.adjacency_json,
                },
                ArtifactStateFile {
                    relative_path: encoded.adjacency_binary_relative_path,
                    bytes: encoded.adjacency_binary,
                },
            ])
        }
        ProjectArtifactContract::Wc2(_) => {
            let encoded = encode_wc2_topology_state(root, source_map, adjacency, blocked_edges, one_way_edges)?;
            Ok(vec![ArtifactStateFile {
                relative_path: encoded.relative_path,
                bytes: encoded.bytes,
            }])
        }
    }
}

pub fn encode_project_map_wrap_x_state(
    root: &Path,
    contract: &ProjectArtifactContract,
    source_map: &CanonicalMap,
    wrap_x: bool,
) -> Result<Vec<ArtifactStateFile>, CommandError> {
    match contract {
        ProjectArtifactContract::Native(_) => Err(CommandError::new(
            "MAP_WRAP_X_UNSUPPORTED",
            "native v1-v4 不声明地图 wrapX，禁止把未知值写成 false 或 true",
            false,
        )
        .field("wrapX")),
        ProjectArtifactContract::Wc2(_) => {
            let encoded = encode_wc2_map_wrap_x_state(root, source_map, wrap_x)?;
            Ok(vec![ArtifactStateFile {
                relative_path: encoded.relative_path,
                bytes: encoded.bytes,
            }])
        }
    }
}

pub fn encode_project_raster_state(
    root: &Path,
    contract: &ProjectArtifactContract,
    before_map: &CanonicalMap,
    map: &CanonicalMap,
    affected_area_ids: &[u32],
) -> Result<Vec<ArtifactStateFile>, CommandError> {
    match contract {
        ProjectArtifactContract::Native(contract) => {
            let encoded =
                encode_native_raster_state(root, contract, before_map, map, affected_area_ids)?;
            let mut files = vec![
                ArtifactStateFile {
                    relative_path: encoded.area.areas_relative_path,
                    bytes: encoded.area.areas_json,
                },
                ArtifactStateFile {
                    relative_path: encoded.area.tax_relative_path,
                    bytes: encoded.area.tax_xml,
                },
                ArtifactStateFile {
                    relative_path: encoded.area.area_binary_relative_path,
                    bytes: encoded.area.area_binary,
                },
                ArtifactStateFile {
                    relative_path: encoded.mark_relative_path,
                    bytes: encoded.mark_bytes,
                },
            ];
            files.extend(
                encoded
                    .atlas_files
                    .into_iter()
                    .map(|file| ArtifactStateFile {
                        relative_path: file.relative_path,
                        bytes: file.bytes,
                    }),
            );
            Ok(files)
        }
        ProjectArtifactContract::Wc2(contract) => {
            let encoded = encode_wc2_raster_state(root, contract, map, affected_area_ids)?;
            Ok(vec![
                ArtifactStateFile {
                    relative_path: encoded.project_relative_path,
                    bytes: encoded.project_json,
                },
                ArtifactStateFile {
                    relative_path: encoded.area_ids_relative_path,
                    bytes: encoded.area_ids_binary,
                },
            ])
        }
    }
}

pub fn encode_project_map_resize_state(
    root: &Path,
    contract: &ProjectArtifactContract,
    before_map: &CanonicalMap,
    after_map: &CanonicalMap,
) -> Result<Vec<ArtifactStateFile>, CommandError> {
    match contract {
        ProjectArtifactContract::Native(native_contract) => {
            let affected_area_ids = after_map.areas.keys().copied().collect::<Vec<_>>();
            let encoded = encode_native_map_resize_state(
                root,
                native_contract,
                before_map,
                after_map,
                &affected_area_ids,
            )?;
            let labels = encode_native_label_state(after_map, &after_map.labels)?;
            let annotation = encode_native_annotation_state(after_map, &after_map.annotations)?;
            let mut annotation_files = vec![ArtifactStateFile {
                relative_path: annotation.relative_path, bytes: annotation.bytes,
            }];
            if native_contract.entry_names().contains(&format!("mapannotations{}.xml", after_map.map_id)) {
                annotation_files.extend(encode_annotation_runtime_state(
                    contract, after_map, &after_map.annotations, &after_map.annotation_assets, None,
                )?);
            }
            let manifest_json = encode_native_package_resize_manifest(
                native_contract,
                after_map.map_id,
                after_map.width,
                after_map.height,
                &encoded.atlas_files.iter().map(|file| file.relative_path.clone()).collect::<Vec<_>>(),
            )?;
            let manifest = parse_native_package_manifest_v3(&manifest_json)?;
            let map_list = crate::native_source::encode_native_map_list_for_manifests(
                &manifest.maps,
            )?;
            let mut files = vec![
                ArtifactStateFile {
                    relative_path: encoded.area.areas_relative_path,
                    bytes: encoded.area.areas_json,
                },
                ArtifactStateFile {
                    relative_path: encoded.area.tax_relative_path,
                    bytes: encoded.area.tax_xml,
                },
                ArtifactStateFile {
                    relative_path: encoded.area.area_binary_relative_path,
                    bytes: encoded.area.area_binary,
                },
                ArtifactStateFile {
                    relative_path: encoded.mark_relative_path,
                    bytes: encoded.mark_bytes,
                },
                ArtifactStateFile {
                    relative_path: labels.relative_path,
                    bytes: labels.bytes,
                },
                ArtifactStateFile {
                    relative_path: "manifest.json".into(),
                    bytes: manifest_json,
                },
                ArtifactStateFile {
                    relative_path: "maplist.xml".into(),
                    bytes: map_list,
                },
            ];
            files.extend(encoded.atlas_files.into_iter().map(|file| ArtifactStateFile {
                relative_path: file.relative_path,
                bytes: file.bytes,
            }));
            files.extend(annotation_files);
            Ok(files)
        }
        ProjectArtifactContract::Wc2(contract) => {
            let encoded = encode_wc2_map_resize_state(root, contract, before_map, after_map)?;
            Ok(vec![
                ArtifactStateFile {
                    relative_path: encoded.project_relative_path,
                    bytes: encoded.project_json,
                },
                ArtifactStateFile {
                    relative_path: encoded.area_ids_relative_path,
                    bytes: encoded.area_ids_binary,
                },
            ])
        }
    }
}

pub fn encode_project_presentation_state(
    root: &Path,
    contract: &ProjectArtifactContract,
    source_map: &CanonicalMap,
    presentation: &CanonicalMapPresentation,
) -> Result<Vec<ArtifactStateFile>, CommandError> {
    match contract {
        ProjectArtifactContract::Native(_) => Err(CommandError::new(
            "LOSSY_EDIT_BLOCKED",
            "native v1-v4 不包含可无损写回的 .wc2map presentation 合同",
            false,
        )),
        ProjectArtifactContract::Wc2(contract) => {
            let encoded = encode_wc2_presentation_state(root, contract, source_map, presentation)?;
            Ok(vec![ArtifactStateFile {
                relative_path: encoded.relative_path,
                bytes: encoded.bytes,
            }])
        }
    }
}

pub fn encode_project_annotation_state(
    contract: &ProjectArtifactContract,
    source_map: &CanonicalMap,
    annotations: &[CanonicalAnnotation],
) -> Result<Vec<ArtifactStateFile>, CommandError> {
    contract.validate_annotation_edit_support(source_map)?;
    match contract {
        ProjectArtifactContract::Native(_) => {
            let encoded = encode_native_annotation_state(source_map, annotations)?;
            let mut files = vec![ArtifactStateFile {
                relative_path: encoded.relative_path,
                bytes: encoded.bytes,
            }];
            files.extend(encode_annotation_runtime_state(
                contract,
                source_map,
                annotations,
                &source_map.annotation_assets,
                None,
            )?);
            Ok(files)
        }
        ProjectArtifactContract::Wc2(_) => unreachable!("capability validation blocks wc2map"),
    }
}

pub fn encode_project_annotation_asset_state(
    root: &Path,
    contract: &ProjectArtifactContract,
    source_map: &CanonicalMap,
    source_path: &Path,
) -> Result<ProjectAnnotationAssetState, CommandError> {
    contract.validate_annotation_edit_support(source_map)?;
    if source_map.annotation_assets.len() >= MAX_ANNOTATION_ASSET_COUNT {
        return Err(CommandError::new(
            "MAP_ANNOTATION_ASSET_LIMIT",
            format!("每张地图最多保存 {MAX_ANNOTATION_ASSET_COUNT} 个图标素材"),
            false,
        ));
    }
    let metadata = fs::symlink_metadata(source_path).map_err(|error| {
        CommandError::new(
            "INVALID_MAP_ANNOTATION_ASSET",
            format!("无法读取待导入图标素材：{error}"),
            false,
        )
        .field("sourcePath")
    })?;
    if metadata.file_type().is_symlink()
        || !metadata.is_file()
        || metadata.len() == 0
        || metadata.len() > MAX_ANNOTATION_ASSET_BYTES
    {
        return Err(CommandError::new(
            "INVALID_MAP_ANNOTATION_ASSET",
            "图标素材必须是 1 字节到 16 MB 的普通图片文件",
            false,
        )
        .field("sourcePath"));
    }
    let bytes = fs::read(source_path).map_err(|error| {
        CommandError::new(
            "INVALID_MAP_ANNOTATION_ASSET",
            format!("无法读取待导入图标素材：{error}"),
            false,
        )
        .field("sourcePath")
    })?;
    let existing_asset_bytes = source_map.annotation_assets.iter().try_fold(
        0u64,
        |total, asset| {
            let size = fs::symlink_metadata(root.join(&asset.file))
                .map_err(|error| {
                    CommandError::new(
                        "WORKING_COPY_VERIFICATION_FAILED",
                        format!("无法核对既有地图图标素材 {}：{error}", asset.file),
                        false,
                    )
                })?
                .len();
            total
                .checked_add(size)
                .ok_or_else(|| CommandError::internal("地图图标素材总体积计算溢出"))
        },
    )?;
    if existing_asset_bytes.saturating_add(bytes.len() as u64)
        > MAX_ANNOTATION_ASSET_TOTAL_BYTES
    {
        return Err(CommandError::new(
            "MAP_ANNOTATION_ASSET_LIMIT",
            "单张地图的图标素材总量不能超过 64 MB",
            false,
        )
        .field("sourcePath"));
    }
    let format = image::guess_format(&bytes).map_err(|error| {
        CommandError::new(
            "INVALID_MAP_ANNOTATION_ASSET",
            format!("无法识别图标图片格式：{error}"),
            false,
        )
        .field("sourcePath")
    })?;
    let (extension, mime_type) = match format {
        ImageFormat::Png => ("png", "image/png"),
        ImageFormat::Jpeg => ("jpg", "image/jpeg"),
        ImageFormat::WebP => ("webp", "image/webp"),
        _ => {
            return Err(CommandError::new(
                "INVALID_MAP_ANNOTATION_ASSET",
                "图标素材仅支持 PNG、JPEG 或 WebP",
                false,
            )
            .field("sourcePath"));
        }
    };
    let (width, height) = ImageReader::with_format(Cursor::new(&bytes), format)
        .into_dimensions()
        .map_err(|error| {
            CommandError::new(
                "INVALID_MAP_ANNOTATION_ASSET",
                format!("无法读取图标图片尺寸：{error}"),
                false,
            )
            .field("sourcePath")
        })?;
    if !(1..=4096).contains(&width) || !(1..=4096).contains(&height) {
        return Err(CommandError::new(
            "INVALID_MAP_ANNOTATION_ASSET",
            "图标图片宽高必须位于 1 到 4096 像素之间",
            false,
        )
        .field("sourcePath"));
    }
    image::load_from_memory_with_format(&bytes, format).map_err(|error| {
        CommandError::new(
            "INVALID_MAP_ANNOTATION_ASSET",
            format!("图标图片无法完整解码：{error}"),
            false,
        )
        .field("sourcePath")
    })?;

    let digest = format!("{:x}", Sha256::digest(&bytes));
    let base_id = format!("m{}-{}", source_map.map_id, &digest[..24]);
    let mut asset_id = base_id.clone();
    let mut suffix = 1u32;
    while let Some(existing) = source_map
            .annotation_assets
            .iter()
            .find(|asset| asset.id == asset_id)
    {
        let existing_bytes = fs::read(root.join(&existing.file)).unwrap_or_default();
        if existing_bytes == bytes {
            let files = encode_annotation_runtime_state(
                contract,
                source_map,
                &source_map.annotations,
                &source_map.annotation_assets,
                None,
            )?;
            return Ok(ProjectAnnotationAssetState {
                asset: existing.clone(),
                annotation_assets: source_map.annotation_assets.clone(),
                files,
            });
        }
        asset_id = format!("{base_id}-{suffix}");
        suffix = suffix.checked_add(1).ok_or_else(|| {
            CommandError::internal("地图图标素材 ID 序号溢出")
        })?;
    }
    let relative_path = format!(
        "maps/{}/assets/annotation-{asset_id}.{extension}",
        source_map.map_id
    );
    let name = source_path
        .file_stem()
        .and_then(|value| value.to_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("地图图标")
        .chars()
        .take(200)
        .collect::<String>();
    let asset = CanonicalAnnotationAsset {
        id: asset_id,
        name,
        mime_type: mime_type.into(),
        width,
        height,
        file: relative_path.clone(),
    };
    let mut annotation_assets = source_map.annotation_assets.clone();
    annotation_assets.push(asset.clone());
    annotation_assets.sort_by(|left, right| left.id.cmp(&right.id));

    let mut metadata_bytes = serde_json::to_vec_pretty(&annotation_assets)
        .map_err(|error| CommandError::internal(format!("无法编码地图图标素材清单：{error}")))?;
    metadata_bytes.push(b'\n');
    let mut files = vec![
        ArtifactStateFile {
            relative_path,
            bytes,
        },
        ArtifactStateFile {
            relative_path: format!("maps/{}/annotation-assets.json", source_map.map_id),
            bytes: metadata_bytes,
        },
    ];
    files.extend(encode_annotation_runtime_state(
        contract,
        source_map,
        &source_map.annotations,
        &annotation_assets,
        Some(&asset.file),
    )?);
    Ok(ProjectAnnotationAssetState {
        asset,
        annotation_assets,
        files,
    })
}

fn encode_annotation_runtime_state(
    contract: &ProjectArtifactContract,
    source_map: &CanonicalMap,
    annotations: &[CanonicalAnnotation],
    assets: &[CanonicalAnnotationAsset],
    added_asset_path: Option<&str>,
) -> Result<Vec<ArtifactStateFile>, CommandError> {
    let ProjectArtifactContract::Native(native) = contract else {
        return Err(CommandError::new(
            "LOSSY_EDIT_BLOCKED",
            ".wc2map 标注不使用 native 游戏运行时清单",
            false,
        ));
    };
    let runtime = NativeMapAnnotationRuntime {
        version: 1,
        assets: assets
            .iter()
            .map(|asset| Ok(NativeMapAnnotationRuntimeAsset {
                id: &asset.id,
                file: annotation_runtime_asset_name(source_map.map_id, asset)?,
                width: asset.width,
                height: asset.height,
            }))
            .collect::<Result<Vec<_>, CommandError>>()?,
        annotations: annotations
            .iter()
            .map(|annotation| NativeMapAnnotationRuntimeEntry {
                id: &annotation.id,
                asset_id: &annotation.asset_id,
                x: annotation.position.x,
                y: annotation.position.y,
                size: annotation.size,
                rotation: annotation.rotation,
                scale_x: annotation.scale_x,
                scale_y: annotation.scale_y,
                opacity: annotation.opacity,
                visible: annotation.visible,
            })
            .collect(),
    };
    let mut runtime_bytes = quick_xml::se::to_string(&runtime)
        .map_err(|error| CommandError::internal(format!("无法编码地图图标运行时清单：{error}")))?
        .into_bytes();
    runtime_bytes.push(b'\n');
    let runtime_path = format!("mapannotations{}.xml", source_map.map_id);
    let mut files = vec![ArtifactStateFile {
        relative_path: runtime_path.clone(),
        bytes: runtime_bytes,
    }];

    let manifest = native.v3_manifest().ok_or_else(|| {
        CommandError::new(
            "UNSUPPORTED_CAPABILITY",
            "native v1-v2 不支持新增地图图标素材",
            false,
        )
    })?;
    let mut updated_manifest = manifest.clone();
    let target_map = updated_manifest
        .maps
        .iter_mut()
        .find(|map| map.map_id == source_map.map_id)
        .ok_or_else(|| CommandError::internal("native-v3 清单缺少当前地图"))?;
    let mut manifest_changed = false;
    if !target_map.files.runtime.contains(&runtime_path) {
        target_map.files.runtime.push(runtime_path);
        target_map.files.runtime.sort();
        manifest_changed = true;
    }
    if let Some(asset_path) = added_asset_path {
        if !target_map.files.editor_assets.iter().any(|path| path == asset_path) {
            target_map.files.editor_assets.push(asset_path.into());
            target_map.files.editor_assets.sort();
            manifest_changed = true;
        }
    }
    if manifest_changed {
        let mut manifest_bytes = serde_json::to_vec_pretty(&updated_manifest)
            .map_err(|error| CommandError::internal(format!("无法编码 native-v3 清单：{error}")))?;
        manifest_bytes.push(b'\n');
        files.push(ArtifactStateFile {
            relative_path: "manifest.json".into(),
            bytes: manifest_bytes,
        });
    }
    Ok(files)
}

fn annotation_runtime_asset_name(
    map_id: u32,
    asset: &CanonicalAnnotationAsset,
) -> Result<String, CommandError> {
    let prefix = format!("maps/{map_id}/assets/annotation-");
    let suffix = asset.file.strip_prefix(&prefix).ok_or_else(|| {
        CommandError::new(
            "INVALID_NATIVE_PACKAGE_MANIFEST",
            format!("地图图标素材路径不属于地图 {map_id}：{}", asset.file),
            false,
        )
    })?;
    Ok(format!("mapicon-m{map_id}-{suffix}"))
}

#[derive(Serialize)]
#[serde(rename = "mapAnnotations")]
struct NativeMapAnnotationRuntime<'a> {
    #[serde(rename = "@version")]
    version: u8,
    #[serde(rename = "asset")]
    assets: Vec<NativeMapAnnotationRuntimeAsset<'a>>,
    #[serde(rename = "annotation")]
    annotations: Vec<NativeMapAnnotationRuntimeEntry<'a>>,
}

#[derive(Serialize)]
struct NativeMapAnnotationRuntimeAsset<'a> {
    #[serde(rename = "@id")]
    id: &'a str,
    #[serde(rename = "@file")]
    file: String,
    #[serde(rename = "@width")]
    width: u32,
    #[serde(rename = "@height")]
    height: u32,
}

#[derive(Serialize)]
struct NativeMapAnnotationRuntimeEntry<'a> {
    #[serde(rename = "@id")]
    id: &'a str,
    #[serde(rename = "@assetId")]
    asset_id: &'a str,
    #[serde(rename = "@x")]
    x: f64,
    #[serde(rename = "@y")]
    y: f64,
    #[serde(rename = "@size")]
    size: f64,
    #[serde(rename = "@rotation")]
    rotation: f64,
    #[serde(rename = "@scaleX")]
    scale_x: f64,
    #[serde(rename = "@scaleY")]
    scale_y: f64,
    #[serde(rename = "@opacity")]
    opacity: f64,
    #[serde(rename = "@visible")]
    visible: bool,
}

pub fn inspect_project_presentation_asset(
    root: &Path,
    contract: &ProjectArtifactContract,
    source_map: &CanonicalMap,
    target: &MapPresentationAssetTarget,
) -> Result<ProjectPresentationAssetEvidence, CommandError> {
    match contract {
        ProjectArtifactContract::Native(_) => Err(CommandError::new(
            "LOSSY_EDIT_BLOCKED",
            "native v1-v4 不包含可无损替换的 .wc2map presentation 资产合同",
            false,
        )),
        ProjectArtifactContract::Wc2(contract) => {
            let evidence = inspect_wc2_presentation_asset(root, contract, source_map, target)?;
            Ok(ProjectPresentationAssetEvidence {
                relative_path: evidence.relative_path,
                sha256: evidence.sha256,
                reference_count: evidence.reference_count,
            })
        }
    }
}

pub fn encode_project_presentation_asset_state(
    root: &Path,
    contract: &ProjectArtifactContract,
    source_map: &CanonicalMap,
    target: &MapPresentationAssetTarget,
    source_path: &Path,
) -> Result<Option<ProjectPresentationAssetState>, CommandError> {
    match contract {
        ProjectArtifactContract::Native(_) => Err(CommandError::new(
            "LOSSY_EDIT_BLOCKED",
            "native v1-v4 不包含可无损替换的 .wc2map presentation 资产合同",
            false,
        )),
        ProjectArtifactContract::Wc2(contract) => {
            let Some(state) = encode_wc2_presentation_asset_state(
                root,
                contract,
                source_map,
                target,
                source_path,
            )? else {
                return Ok(None);
            };
            Ok(Some(ProjectPresentationAssetState {
                file: ArtifactStateFile {
                    relative_path: state.relative_path,
                    bytes: state.bytes,
                },
                before_sha256: state.before_sha256,
                after_sha256: state.after_sha256,
            }))
        }
    }
}

pub fn project_artifact_changed_files(
    before: &ProjectArtifactContract,
    after: &ProjectArtifactContract,
) -> Option<BTreeSet<String>> {
    match (before, after) {
        (ProjectArtifactContract::Wc2(before), ProjectArtifactContract::Wc2(after)) => {
            before.changed_files(after)
        }
        _ => None,
    }
}

pub fn refresh_project_artifact_contract(
    root: &Path,
    previous: &ProjectArtifactContract,
    allowed_changed_files: &BTreeSet<String>,
) -> Result<ProjectArtifactContract, CommandError> {
    if let ProjectArtifactContract::Wc2(contract) = previous {
        return refresh_wc2_project_contract(root, contract, allowed_changed_files)
            .map(ProjectArtifactContract::Wc2);
    }
    refresh_project_artifact_contract_and_maps(root, previous, allowed_changed_files)
        .map(|(contract, _)| contract)
}

pub fn refresh_project_artifact_contract_and_maps(
    root: &Path,
    previous: &ProjectArtifactContract,
    allowed_changed_files: &BTreeSet<String>,
) -> Result<(ProjectArtifactContract, Vec<CanonicalMap>), CommandError> {
    match previous {
        ProjectArtifactContract::Native(contract) => {
            let inventory = working_copy_inventory(root)?;
            let manifest_bytes = std::fs::read(root.join("manifest.json")).map_err(|error| {
                CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    format!("无法读取派生工作副本 manifest.json：{error}"),
                    true,
                )
            })?;
            let candidate = parse_native_package_contract(&manifest_bytes, &inventory)?;
            if !contract.same_project_identity(&candidate) {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "native-v3 派生工作副本改变了地图核心身份或非标注资源清单",
                    false,
                ));
            }
            let inventory_changes = contract
                .entry_names()
                .symmetric_difference(candidate.entry_names())
                .cloned()
                .collect::<BTreeSet<_>>();
            if !inventory_changes.is_subset(allowed_changed_files)
                || (contract != &candidate && !allowed_changed_files.contains("manifest.json"))
            {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "native-v3 标注事务修改了未授权的工作副本文件清单",
                    false,
                ));
            }
            let maps = load_verified_native_package_contract_working_copy(root, &candidate)?;
            Ok((ProjectArtifactContract::Native(candidate), maps))
        }
        ProjectArtifactContract::Wc2(contract) => {
            let candidate = refresh_wc2_project_contract(root, contract, allowed_changed_files)?;
            let maps = load_wc2_project_working_copy(root, &candidate)?;
            Ok((ProjectArtifactContract::Wc2(candidate), maps))
        }
    }
}

pub fn refresh_project_artifact_contract_for_map_resize(
    root: &Path,
    previous: &ProjectArtifactContract,
    allowed_changed_files: &BTreeSet<String>,
    map_id: u32,
) -> Result<ProjectArtifactContract, CommandError> {
    match previous {
        ProjectArtifactContract::Native(contract) => {
            let inventory = working_copy_inventory(root)?;
            let manifest_bytes = std::fs::read(root.join("manifest.json")).map_err(|error| {
                CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    format!("无法读取派生工作副本 manifest.json：{error}"),
                    true,
                )
            })?;
            let candidate = parse_native_package_contract(&manifest_bytes, &inventory)?;
            if !contract.same_project_identity_allowing_map_resize(&candidate, map_id) {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "原生地图尺寸事务改变了地图稳定身份或资源清单",
                    false,
                ));
            }
            if !allowed_changed_files.contains("manifest.json")
                || contract.entry_names().symmetric_difference(candidate.entry_names())
                    .any(|path| !allowed_changed_files.contains(path)
                        || !crate::native_package::is_map_resize_texture(path, map_id))
            {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "原生地图尺寸事务修改了未授权的工作副本文件清单",
                    false,
                ));
            }
            load_verified_native_package_contract_working_copy(root, &candidate)?;
            Ok(ProjectArtifactContract::Native(candidate))
        }
        ProjectArtifactContract::Wc2(contract) => Ok(ProjectArtifactContract::Wc2(
            refresh_wc2_project_contract_for_map_resize(
                root,
                contract,
                allowed_changed_files,
                map_id,
            )?,
        )),
    }
}

pub fn write_project_artifact_archive(
    source_root: &Path,
    contract: &ProjectArtifactContract,
    target: &Path,
) -> Result<NativePackageWriteSummary, CommandError> {
    match contract {
        ProjectArtifactContract::Native(contract) => {
            write_native_package_contract_archive(source_root, contract, target)
        }
        ProjectArtifactContract::Wc2(contract) => {
            write_wc2_project_archive(source_root, contract, target)
        }
    }
}

fn unsupported_artifact(message: impl Into<String>) -> CommandError {
    CommandError::new("UNSUPPORTED_CAPABILITY", message, false)
}
