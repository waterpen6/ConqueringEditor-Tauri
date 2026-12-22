
#[path = "zones_grid.rs"]
mod grid;
#[cfg(test)]
#[path = "zones_tests.rs"]
mod tests;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Cursor, Write},
    path::Path,
};

use domain::{ArtifactFileMigration, CommandError, ValidationIssue};
use sha2::{Digest, Sha256};
use image::{
    codecs::png::PngEncoder, ExtendedColorType, ImageEncoder, ImageFormat, ImageReader, RgbaImage,
};
use quick_xml::{
    events::{BytesEnd, BytesStart, Event},
    Writer,
};

use super::geometry::SourceGeometry;
use super::inventory::{
    source_logical_path, AreaMaskIndex, PreparedSource, ZoneIndex, ZoneSourceSet, ZoneTextureFormat,
};
use super::support::{
    decode_utf8_xml, invalid, limit, reject_unsafe_xml, write_new_file, MAX_IMAGE_DIMENSION,
    MAX_IMAGE_PIXELS,
};
use crate::{
    native_atlas_packing::{pack_native_atlas_zones, NativeAtlasPackItem, NATIVE_ATLAS_SIZE},
    native_package::{NativePackageRuntimeVisualsModeV4, MAX_ARCHIVE_BYTES, MAX_ENTRY_BYTES},
};

const MAX_SOURCE_ATLAS_DIMENSION: u32 = 8192;
const MAX_SOURCE_ATLAS_PIXELS: u64 = 40_000_000;

pub(super) struct ZoneFileCopyContext<'a> {
    pub(super) prepared: &'a PreparedSource,
    pub(super) destination: &'a Path,
    pub(super) map_id: u32,
    pub(super) zones: &'a ZoneIndex,
    pub(super) area_masks: &'a AreaMaskIndex,
    pub(super) geometry: &'a SourceGeometry,
}

pub(super) fn copy_zone_files(
    context: ZoneFileCopyContext<'_>,
    converted_files: &mut Vec<ArtifactFileMigration>,
    warnings: &mut Vec<ValidationIssue>,
) -> Result<(Vec<String>, bool, Option<NativePackageRuntimeVisualsModeV4>), CommandError> {
    let destination = context.destination;
    let staging = destination.join(format!(".map{}-visuals.partial", context.map_id));
    fs::create_dir(&staging).map_err(visual_io_error)?;
    let mut migrations = Vec::new();
    let result = (|| {
        let mark = format!("areamark{}.raw", context.map_id);
        fs::copy(destination.join(&mark), staging.join(&mark)).map_err(visual_io_error)?;
        let result = copy_zone_files_inner(
            ZoneFileCopyContext { destination: &staging, ..context },
            &mut migrations,
            warnings,
        )?;
        fs::remove_file(staging.join(mark)).map_err(visual_io_error)?;
        for entry in fs::read_dir(&staging).map_err(visual_io_error)? {
            let entry = entry.map_err(visual_io_error)?;
            let target = destination.join(entry.file_name());
            if target.exists() {
                return Err(CommandError::new("NATIVE_SOURCE_IO_FAILED", "地图视觉输出目标已存在", false));
            }
            fs::rename(entry.path(), target).map_err(visual_io_error)?;
        }
        Ok(result)
    })();
    
    super::support::verify_child_path(destination, &staging)?;
    fs::remove_dir_all(&staging).map_err(visual_io_error)?;
    if result.is_ok() {
        converted_files.extend(migrations);
    }
    result
}

fn visual_io_error(error: std::io::Error) -> CommandError {
    CommandError::new("NATIVE_SOURCE_IO_FAILED", format!("无法暂存地图视觉资源：{error}"), true)
}

fn copy_zone_files_inner(
    context: ZoneFileCopyContext<'_>,
    converted_files: &mut Vec<ArtifactFileMigration>,
    warnings: &mut Vec<ValidationIssue>,
) -> Result<(Vec<String>, bool, Option<NativePackageRuntimeVisualsModeV4>), CommandError> {
    let ZoneFileCopyContext {
        prepared,
        destination,
        map_id,
        zones,
        area_masks,
        geometry,
    } = context;
    let map_zones = zones.get(&map_id);
    if let Some(map_zones) = map_zones {
        if !map_zones.is_empty()
            && map_zones.iter().all(|((_, page), sources)| {
                matches!(*page, 1 | 2)
                    && sources.xml.is_some()
                    && sources.textures.contains_key(&ZoneTextureFormat::WebP)
            })
        {
            match build_strict_zone_webp_files(prepared, destination, map_id, map_zones, geometry) {
                Ok(result) => {
                    report_stale_area_declarations(map_id, result.stale_declaration_count, warnings);
                    converted_files.extend(result.migrations);
                    if area_masks.contains_key(&map_id) {
                        warnings.push(ValidationIssue::info(
                            "NATIVE_SOURCE_AREA_MASKS_SUPERSEDED",
                            format!(
                                "地图 {map_id} 同时包含规范 zone-webp 与独立地块遮罩；已优先保留支持栅格写回的 zone-webp"
                            ),
                        ));
                    }
                    return Ok((result.files, true, None));
                }
                Err(error) if error.code == "NATIVE_SOURCE_IO_FAILED" => return Err(error),
                Err(error) => warnings.push(ValidationIssue::info(
                    "NATIVE_SOURCE_STANDARD_ATLAS_REJECTED",
                    format!("地图 {map_id} 的标准图集校验失败：{}", error.message),
                )),
            }
        }
    }

    if let Some(map_masks) = area_masks.get(&map_id) {
        let mapped_masks = map_masks
            .iter()
            .filter(|(id, _)| !geometry.unmapped_area_ids.contains(id))
            .map(|(&id, path)| (id, path.clone()))
            .collect::<BTreeMap<_, _>>();
        if mapped_masks.len() != map_masks.len() {
            warnings.push(ValidationIssue::info(
                "NATIVE_SOURCE_UNMAPPED_AREA_MASKS_IGNORED",
                format!(
                    "地图 {map_id} 有 {} 个未映射地块遮罩不参与运行图集；对应地块 ID 和属性仍保留",
                    map_masks.len() - mapped_masks.len()
                ),
            ));
        }
        let map_masks = &mapped_masks;
        match repack_existing_area_masks(prepared, map_id, map_masks, geometry) {
            Ok(repacked) => {
                return publish_repacked_visuals(
                    destination,
                    map_id,
                    repacked,
                    converted_files,
                    warnings,
                )
            }
            Err(error) if error.code == "NATIVE_SOURCE_IO_FAILED" => return Err(error),
            Err(error) => warnings.push(ValidationIssue::info(
                "NATIVE_SOURCE_AREA_MASK_REPACK_UNAVAILABLE",
                format!(
                    "地图 {map_id} 的独立遮罩不能转换为标准图集（{}）；继续保留原始遮罩",
                    error.message
                ),
            )),
        }
        match copy_existing_area_mask_files(prepared, destination, map_id, map_masks, geometry) {
            Ok(files) => {
                warnings.push(ValidationIssue::info(
                    "NATIVE_SOURCE_AREA_MASKS_PRESERVED",
                    format!("地图 {map_id} 已复检并保留 {} 个独立地块遮罩", files.len()),
                ));
                if map_zones.is_some_and(|value| !value.is_empty()) {
                    warnings.push(ValidationIssue::info(
                        "NATIVE_SOURCE_LEGACY_ATLASES_SUPERSEDED",
                        format!(
                            "地图 {map_id} 同时包含独立地块遮罩与非规范 atlas；已优先保留经过逐文件复检的独立遮罩"
                        ),
                    ));
                }
                return Ok((
                    files,
                    true,
                    Some(NativePackageRuntimeVisualsModeV4::AreaPng),
                ));
            }
            Err(error) if error.code == "NATIVE_SOURCE_IO_FAILED" => return Err(error),
            Err(error) => warnings.push(ValidationIssue::info(
                "NATIVE_SOURCE_AREA_MASKS_REJECTED",
                format!(
                    "地图 {map_id} 的独立地块遮罩未通过复检（{}）；继续尝试 atlas 规范化",
                    error.message
                ),
            )),
        }
    }

    if let Some(map_zones) = map_zones {
        match repack_legacy_zone_visuals(prepared, destination, map_id, map_zones, geometry) {
            Ok(repacked) => {
                return publish_repacked_visuals(
                    destination,
                    map_id,
                    repacked,
                    converted_files,
                    warnings,
                )
            }
            Err(error) if error.code == "NATIVE_SOURCE_IO_FAILED" => return Err(error),
            Err(error) => warnings.push(ValidationIssue::info(
                "NATIVE_SOURCE_ATLAS_REPACK_UNAVAILABLE",
                format!(
                    "地图 {map_id} 的标准图集转换不可用（{}）；继续尝试独立遮罩",
                    error.message
                ),
            )),
        }
    }

    let Some(map_zones) = map_zones else {
        return rebuild_grid_zone_files(
            prepared,
            destination,
            map_id,
            geometry,
            converted_files,
            warnings,
        );
    };
    if map_zones.is_empty() {
        return rebuild_grid_zone_files(
            prepared,
            destination,
            map_id,
            geometry,
            converted_files,
            warnings,
        );
    }

    let files = materialize_legacy_area_masks(
        prepared,
        destination,
        map_id,
        map_zones,
        geometry,
        converted_files,
        warnings,
    )?;
    Ok((
        files,
        true,
        Some(NativePackageRuntimeVisualsModeV4::AreaPng),
    ))
}

pub(super) fn rebuild_grid_zone_files(
    prepared: &PreparedSource,
    destination: &Path,
    map_id: u32,
    geometry: &SourceGeometry,
    converted_files: &mut Vec<ArtifactFileMigration>,
    warnings: &mut Vec<ValidationIssue>,
) -> Result<(Vec<String>, bool, Option<NativePackageRuntimeVisualsModeV4>), CommandError> {
    let repacked = grid::rebuild_grid_visuals(prepared, destination, map_id, geometry)?;
    let result =
        publish_repacked_visuals(destination, map_id, repacked, converted_files, warnings)?;
    warnings.push(ValidationIssue::warning(
        "NATIVE_SOURCE_AREA_VISUALS_REBUILT_FROM_GRID",
        format!("地图 {map_id} 缺少可用地块图集，已按 areamark 与 area 边界重建基础遮罩；保留地块 ID、邻接和经济数据，原始抗锯齿及装饰效果无法恢复"),
    ));
    Ok(result)
}

fn publish_repacked_visuals(
    destination: &Path,
    map_id: u32,
    repacked: RepackedLegacyZoneVisuals,
    converted_files: &mut Vec<ArtifactFileMigration>,
    warnings: &mut Vec<ValidationIssue>,
) -> Result<(Vec<String>, bool, Option<NativePackageRuntimeVisualsModeV4>), CommandError> {
    let mut files = Vec::with_capacity(repacked.files.len());
    for (name, bytes) in repacked.files {
        write_new_file(&destination.join(&name), &bytes)?;
        files.push(name);
    }
    converted_files.extend(repacked.migrations);
    report_stale_area_declarations(map_id, repacked.stale_declaration_count, warnings);
    warnings.push(ValidationIssue::info(
        "NATIVE_SOURCE_LEGACY_ATLAS_REPACKED",
        format!(
            "地图 {map_id} 已转换为 {} 个标准 zone XML/WebP 文件，无需独立 PNG 加载能力",
            files.len()
        ),
    ));
    if repacked.rebuilt_area_count > 0 {
        warnings.push(ValidationIssue::warning(
            "NATIVE_SOURCE_PARTIAL_AREA_VISUALS_REBUILT",
            format!("地图 {map_id} 仅有 {} 个缺失图集的地块按已验证逻辑网格补齐，其余地块保留来源视觉；补齐部分无法恢复原始抗锯齿和装饰", repacked.rebuilt_area_count),
        ));
    }
    if repacked.stale_descriptor_count > 0 {
        warnings.push(ValidationIssue::info(
            "NATIVE_SOURCE_STALE_ATLAS_DESCRIPTORS_IGNORED",
            format!(
                "地图 {map_id} 忽略了 {} 个引用不存在纹理的陈旧图集 XML",
                repacked.stale_descriptor_count
            ),
        ));
    }
    if repacked.duplicate_fallback_count > 0 {
        warnings.push(ValidationIssue::info(
            "NATIVE_SOURCE_FALLBACK_ATLAS_DUPLICATES_IGNORED",
            format!(
                "地图 {map_id} 按运行端图集优先级及 zone/page 顺序保留首次声明，忽略了 {} 个重复地块声明",
                repacked.duplicate_fallback_count
            ),
        ));
    }
    if repacked.tight_packing_zone_count > 0 {
        warnings.push(ValidationIssue::info(
            "NATIVE_SOURCE_TIGHT_ATLAS_PACKING_USED",
            format!(
                "地图 {map_id} 有 {} 个 zone 沿用来源的零边距排布以满足双页运行限制",
                repacked.tight_packing_zone_count
            ),
        ));
    }
    if repacked.redistributed {
        warnings.push(ValidationIssue::info(
            "NATIVE_SOURCE_ATLAS_ZONES_REDISTRIBUTED",
            format!("地图 {map_id} 已利用运行端可枚举的空闲 zone 页面重排地块；地块 ID 及绘制位置保持不变"),
        ));
    }
    if repacked.scaled_sprite_count > 0 {
        warnings.push(ValidationIssue::warning(
            "NATIVE_SOURCE_OVERSIZED_AREA_VISUALS_SCALED",
            format!("地图 {map_id} 有 {} 个超大地块使用缩放图集；逻辑边界、ID 和经济数据不变，视觉细节可能降低，目标运行端必须支持 Image scale。来源原图未修改", repacked.scaled_sprite_count),
        ));
    }
    Ok((files, true, None))
}

fn report_stale_area_declarations(map_id: u32, count: usize, warnings: &mut Vec<ValidationIssue>) {
    if count > 0 {
        warnings.push(ValidationIssue::info(
            "NATIVE_SOURCE_STALE_AREA_DECLARATIONS_IGNORED",
            format!("地图 {map_id} 按运行端规则跳过 {count} 条超出当前地块编号范围的历史图集声明；有效地块像素与来源原件保留"),
        ));
    }
}

struct StrictZoneFiles {
    files: Vec<String>,
    migrations: Vec<ArtifactFileMigration>,
    stale_declaration_count: usize,
}

fn build_strict_zone_webp_files(
    prepared: &PreparedSource,
    destination: &Path,
    map_id: u32,
    map_zones: &BTreeMap<(u32, u16), ZoneSourceSet>,
    geometry: &SourceGeometry,
) -> Result<StrictZoneFiles, CommandError> {
    let temporary = destination.join(".strict-atlases.partial");
    fs::create_dir(&temporary).map_err(visual_io_error)?;
    let result = (|| {
        let mut staged = Vec::new();
        let mut covered = BTreeSet::new();
        let mut migrations = Vec::new();
        let mut stale_declaration_count = 0;
        let pages = map_zones.iter().map(|(key, sources)| (*key, sources)).collect::<Vec<_>>();
        let largest_input = pages.iter().try_fold(0u64, |largest, (_, sources)| {
            let bytes = sources.xml.iter().chain(sources.textures.get(&ZoneTextureFormat::WebP))
                .try_fold(0u64, |total, name| fs::metadata(prepared.root.join(name))
                    .map(|metadata| total + metadata.len()).map_err(visual_io_error))?;
            Ok::<_, CommandError>(largest.max(bytes))
        })?;
        crate::resource_parallel::for_each(&pages, largest_input + 16 * 1024 * 1024, |((zone, page), sources)| {
            if *zone == 0 || *zone > geometry.width.div_ceil(1_000) * geometry.height.div_ceil(1_000) {
                return Err(invalid("规范图集 zone 超出运行端枚举范围"));
            }
            let xml = sources.xml.as_deref().ok_or_else(|| {
                invalid(format!(
                    "地图 {map_id} 图集 zone {zone} page {page} 缺少 XML"
                ))
            })?;
            let webp = sources
                .textures
                .get(&ZoneTextureFormat::WebP)
                .map(String::as_str)
                .ok_or_else(|| {
                    invalid(format!(
                        "地图 {map_id} 图集 zone {zone} page {page} 缺少 WebP"
                    ))
                })?;
            let xml_bytes = fs::read(prepared.root.join(xml))
                .map_err(|error| invalid(format!("无法读取地块图集 {xml}：{error}")))?;
            let xml_text = decode_utf8_xml(&xml_bytes, &format!("地块图集 {xml}"))?;
            reject_unsafe_xml(xml_text, xml)?;
            let parsed = parse_legacy_atlas_xml(xml_text, geometry.area_count)?;
            let stale_count = parsed.stale_declarations.len();
            if parsed.placements.is_empty() {
                return Ok((Vec::new(), Vec::new(), stale_count, None));
            }
            let mut page_areas = Vec::with_capacity(parsed.placements.len());
            for placement in &parsed.placements {
                if placement
                    .x
                    .checked_add(placement.width)
                    .is_none_or(|right| right > NATIVE_ATLAS_SIZE)
                    || placement
                        .y
                        .checked_add(placement.height)
                        .is_none_or(|bottom| bottom > NATIVE_ATLAS_SIZE)
                {
                    return Err(invalid("规范图集地块越界或重复"));
                }
                page_areas.push(placement.area_id);
            }
            if !xml_text.contains(&format!("name=\"{webp}\""))
                && !xml_text.contains(&format!("name='{webp}'"))
            {
                return Err(invalid(format!("地块图集 {xml} 未引用配对纹理 {webp}")));
            }
            let webp_bytes = fs::read(prepared.root.join(webp))
                .map_err(|error| invalid(format!("无法读取地块图集纹理 {webp}：{error}")))?;
            let features = webp::BitstreamFeatures::new(&webp_bytes)
                .ok_or_else(|| invalid(format!("地块图集纹理 {webp} 无法读取")))?;
            if features.width() != 1024 || features.height() != 1024 {
                return Err(invalid(format!("地块图集纹理 {webp} 必须是 1024x1024")));
            }
            if features.has_animation() {
                image::load_from_memory_with_format(&webp_bytes, ImageFormat::WebP)
                    .map_err(|error| invalid(format!("地块图集纹理 {webp} 无法解码：{error}")))?;
            } else {
                webp::Decoder::new(&webp_bytes).decode()
                    .ok_or_else(|| invalid(format!("地块图集纹理 {webp} 无法解码")))?;
            }
            let migration = if stale_count > 0 {
                let mut normalized = Vec::with_capacity(xml_bytes.len());
                let mut offset = 0;
                for span in &parsed.stale_declarations {
                    normalized.extend_from_slice(&xml_text.as_bytes()[offset..span.start]);
                    offset = span.end;
                }
                normalized.extend_from_slice(&xml_text.as_bytes()[offset..]);
                write_new_file(&temporary.join(xml), &normalized)?;
                Some(ArtifactFileMigration {
                    source_path: source_logical_path(prepared, xml),
                    target_path: xml.to_owned(),
                    operation: "exclude-stale-area-atlas-declarations".into(),
                })
            } else {
                write_new_file(&temporary.join(xml), &xml_bytes)?;
                None
            };
            write_new_file(&temporary.join(webp), &webp_bytes)?;
            Ok((page_areas, vec![xml.to_owned(), webp.to_owned()], stale_count, migration))
        }, |_, (area_ids, files, stale_count, migration)| {
            for id in area_ids {
                if !covered.insert(id) { return Err(invalid("规范图集地块越界或重复")); }
            }
            staged.extend(files);
            stale_declaration_count += stale_count;
            migrations.extend(migration);
            Ok(())
        })?;
        if (0..geometry.area_count)
            .any(|id| !geometry.unmapped_area_ids.contains(&id) && !covered.contains(&id))
        {
            return Err(invalid("规范图集没有覆盖全部已映射地块"));
        }
        for name in &staged {
            fs::rename(temporary.join(name), destination.join(name)).map_err(visual_io_error)?;
        }
        Ok(StrictZoneFiles { files: staged, migrations, stale_declaration_count })
    })();
    super::support::verify_child_path(destination, &temporary)?;
    fs::remove_dir_all(&temporary).map_err(visual_io_error)?;
    result
}

fn copy_existing_area_mask_files(
    prepared: &PreparedSource,
    destination: &Path,
    map_id: u32,
    sources: &BTreeMap<u32, String>,
    geometry: &SourceGeometry,
) -> Result<Vec<String>, CommandError> {
    let expected_area_ids = (0..geometry.area_count)
        .filter(|area_id| !geometry.unmapped_area_ids.contains(area_id))
        .collect::<BTreeSet<_>>();
    let actual_area_ids = sources.keys().copied().collect::<BTreeSet<_>>();
    if actual_area_ids != expected_area_ids {
        return Err(invalid(format!(
            "地图 {map_id} 的独立地块遮罩与已映射地块集合不一致"
        )));
    }
    let temporary_directory = destination.join(format!(".map{map_id}-existing-masks.partial"));
    fs::create_dir(&temporary_directory)
        .map_err(|error| invalid(format!("无法创建独立地块遮罩暂存目录：{error}")))?;
    let copy_result = (|| {
        for (&area_id, source_name) in sources {
            let bytes = fs::read(prepared.root.join(source_name))
                .map_err(|error| invalid(format!("无法读取独立地块遮罩 {source_name}：{error}")))?;
            let expected_size = geometry
                .area_sizes
                .get(area_id as usize)
                .copied()
                .ok_or_else(|| invalid("独立地块遮罩尺寸索引越界"))?;
            let pixels = validate_existing_area_mask_bytes(&bytes, source_name, expected_size)?;
            let dimensions = ImageReader::with_format(Cursor::new(&bytes), ImageFormat::Png)
                .into_dimensions().map_err(|error| invalid(format!("无法复读独立遮罩尺寸：{error}")))?;
            let bytes = if dimensions != expected_size {
                let mut output = Cursor::new(Vec::new());
                image::DynamicImage::ImageRgba8(pixels).write_to(&mut output, ImageFormat::Png)
                    .map_err(|error| invalid(format!("无法编码旧式遮罩可见区域：{error}")))?;
                output.into_inner()
            } else { bytes };
            let file_name = format!("{area_id:04}.png");
            write_new_file(&temporary_directory.join(file_name), &bytes)?;
        }
        Ok::<(), CommandError>(())
    })();
    if let Err(error) = copy_result {
        fs::remove_dir_all(&temporary_directory).map_err(|cleanup_error| {
            invalid(format!(
                "独立地块遮罩复检失败（{}），且无法清理暂存目录：{cleanup_error}",
                error.message
            ))
        })?;
        return Err(error);
    }
    let target_directory = destination.join(format!("map{map_id}"));
    if target_directory.exists() {
        fs::remove_dir_all(&temporary_directory)
            .map_err(|error| invalid(format!("无法清理独立地块遮罩暂存目录：{error}")))?;
        return Err(invalid(format!("地图 {map_id} 的独立地块遮罩目录已存在")));
    }
    if let Err(error) = fs::rename(&temporary_directory, &target_directory) {
        fs::remove_dir_all(&temporary_directory).map_err(|cleanup_error| {
            invalid(format!(
                "无法发布地图 {map_id} 的独立地块遮罩（{error}），且无法清理暂存目录：{cleanup_error}"
            ))
        })?;
        return Err(invalid(format!(
            "无法发布地图 {map_id} 的独立地块遮罩：{error}"
        )));
    }
    Ok(expected_area_ids
        .into_iter()
        .map(|area_id| format!("map{map_id}/{area_id:04}.png"))
        .collect())
}

fn validate_existing_area_mask_bytes(
    bytes: &[u8],
    name: &str,
    expected_size: (u32, u32),
) -> Result<RgbaImage, CommandError> {
    if bytes.len() as u64 > MAX_ENTRY_BYTES {
        return Err(limit(format!("独立地块遮罩 {name} 超过 64 MiB")));
    }
    if image::guess_format(bytes).ok() != Some(ImageFormat::Png) {
        return Err(invalid(format!("独立地块遮罩 {name} 不是 PNG")));
    }
    let dimensions = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png)
        .into_dimensions()
        .map_err(|error| invalid(format!("无法读取独立地块遮罩 {name} 尺寸：{error}")))?;
    let legacy_padding = expected_size.0.checked_add(4).zip(expected_size.1.checked_add(4));
    if expected_size.0 == 0 || expected_size.1 == 0
        || (dimensions != expected_size && Some(dimensions) != legacy_padding) {
        return Err(invalid(format!(
            "独立地块遮罩 {name} 的尺寸与 area.bin 不一致"
        )));
    }
    if dimensions.0 == 0
        || dimensions.1 == 0
        || dimensions.0 > MAX_IMAGE_DIMENSION
        || dimensions.1 > MAX_IMAGE_DIMENSION
        || u64::from(dimensions.0) * u64::from(dimensions.1) > MAX_IMAGE_PIXELS
    {
        return Err(limit(format!("独立地块遮罩 {name} 尺寸超过安全上限")));
    }
    let decoded = image::load_from_memory_with_format(bytes, ImageFormat::Png)
        .map_err(|error| invalid(format!("独立地块遮罩 {name} 无法完整解码：{error}")))?.to_rgba8();
    
    
    Ok(if dimensions == expected_size { decoded } else {
        image::imageops::crop_imm(&decoded, 0, 0, expected_size.0, expected_size.1).to_image()
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LegacyAtlasPlacement {
    area_id: u32,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    ref_x: i32,
    ref_y: i32,
    render_scale_units: u64,
}

#[derive(Debug)]
struct ParsedLegacyAtlas {
    texture_name: String,
    placements: Vec<LegacyAtlasPlacement>,
    stale_declarations: Vec<std::ops::Range<usize>>,
}

#[derive(Debug)]
struct LegacyAtlasSource {
    priority: u8,
    zone: u32,
    page: u16,
    xml_name: String,
    texture_name: String,
    texture_format: ZoneTextureFormat,
    placements: Vec<LegacyAtlasPlacement>,
}

fn collect_legacy_atlas_sources(
    prepared: &PreparedSource,
    map_id: u32,
    map_zones: &BTreeMap<(u32, u16), ZoneSourceSet>,
    area_count: u32,
) -> Result<(Vec<LegacyAtlasSource>, usize, usize, usize), CommandError> {
    let mut textures = BTreeMap::new();
    for sources in map_zones.values() {
        for (&format, name) in &sources.textures {
            if textures
                .insert(name.to_ascii_lowercase(), (name.clone(), format))
                .is_some()
            {
                return Err(invalid(format!(
                    "地图 {map_id} 包含大小写冲突的图集纹理 {name}"
                )));
            }
        }
    }
    let mut atlas_sources = Vec::new();
    let mut stale_descriptor_count = 0usize;
    let mut stale_declaration_count = 0usize;
    for (&(zone, page), sources) in map_zones {
        let Some(xml_name) = sources.xml.as_deref() else {
            continue;
        };
        let xml_bytes = fs::read(prepared.root.join(xml_name))
            .map_err(|error| invalid(format!("无法读取旧式地块图集 {xml_name}：{error}")))?;
        let xml = decode_utf8_xml(&xml_bytes, &format!("旧式地块图集 {xml_name}"))?;
        let parsed = parse_legacy_atlas_xml(xml, area_count)?;
        stale_declaration_count += parsed.stale_declarations.len();
        if parsed.placements.is_empty() {
            continue;
        }
        let Some((texture_name, texture_format)) = select_legacy_atlas_texture(
            &parsed.texture_name,
            &textures,
        )
        else {
            stale_descriptor_count = stale_descriptor_count.saturating_add(1);
            continue;
        };
        atlas_sources.push(LegacyAtlasSource {
            priority: u8::from(page == 0),
            zone,
            page,
            xml_name: xml_name.to_owned(),
            texture_name,
            texture_format,
            placements: parsed.placements,
        });
    }
    atlas_sources.sort_by(|left, right| {
        left.priority
            .cmp(&right.priority)
            .then(left.zone.cmp(&right.zone))
            .then(left.page.cmp(&right.page))
            .then(left.xml_name.cmp(&right.xml_name))
    });
    if atlas_sources.is_empty() {
        return Err(invalid(format!(
            "地图 {map_id} 没有纹理真实存在的旧式地块图集"
        )));
    }
    
    
    
    
    
    let mut declared = BTreeSet::new();
    let mut duplicate_count = 0usize;
    for atlas in &mut atlas_sources {
        atlas.placements.retain(|placement| {
            let keep = declared.insert(placement.area_id);
            duplicate_count += usize::from(!keep);
            keep
        });
    }
    Ok((atlas_sources, stale_descriptor_count, duplicate_count, stale_declaration_count))
}

fn select_legacy_atlas_texture(
    declared: &str,
    textures: &BTreeMap<String, (String, ZoneTextureFormat)>,
) -> Option<(String, ZoneTextureFormat)> {
    let lower = declared.to_ascii_lowercase();
    let exact = textures.get(&lower);
    if exact.is_some_and(|(_, format)| matches!(format, ZoneTextureFormat::WebP | ZoneTextureFormat::Png)) {
        return exact.cloned();
    }
    
    
    let stem = [".pvr.ccz", ".pvr", ".pkm", ".webp", ".png"]
        .iter()
        .find_map(|suffix| lower.strip_suffix(*suffix))?;
    for extension in ["webp", "png"] {
        if let Some(candidate) = textures.get(&format!("{stem}.{extension}")) {
            return Some(candidate.clone());
        }
    }
    exact.cloned()
}

#[derive(Debug)]
struct LegacyAtlasSprite {
    placement: LegacyAtlasPlacement,
    pixels: RgbaImage,
    source_xml: String,
    source_texture: String,
}

#[derive(Debug)]
struct RepackedLegacyZoneVisuals {
    files: Vec<(String, Vec<u8>)>,
    migrations: Vec<ArtifactFileMigration>,
    stale_descriptor_count: usize,
    duplicate_fallback_count: usize,
    tight_packing_zone_count: usize,
    redistributed: bool,
    scaled_sprite_count: usize,
    rebuilt_area_count: usize,
    stale_declaration_count: usize,
}

fn repack_legacy_zone_visuals(
    prepared: &PreparedSource,
    destination: &Path,
    map_id: u32,
    map_zones: &BTreeMap<(u32, u16), ZoneSourceSet>,
    geometry: &SourceGeometry,
) -> Result<RepackedLegacyZoneVisuals, CommandError> {
    let (atlas_sources, stale_descriptor_count, mut duplicate_fallback_count, stale_declaration_count) =
        collect_legacy_atlas_sources(prepared, map_id, map_zones, geometry.area_count)?;
    let expected_area_ids = (0..geometry.area_count)
        .filter(|area_id| !geometry.unmapped_area_ids.contains(area_id))
        .collect::<BTreeSet<_>>();
    let maximum_zone = geometry.width.div_ceil(1_000) * geometry.height.div_ceil(1_000);
    let mut preflight_owners = BTreeMap::new();
    for atlas in &atlas_sources {
        for placement in &atlas.placements {
            if !expected_area_ids.contains(&placement.area_id) {
                continue;
            }
            if let Some(existing_priority) = preflight_owners.get(&placement.area_id) {
                if *existing_priority < atlas.priority {
                    continue;
                }
                return Err(invalid(format!(
                    "地图 {map_id} 的有效旧式图集重复声明地块 {}",
                    placement.area_id
                )));
            }
            preflight_owners.insert(placement.area_id, atlas.priority);
        }
    }
    let mut owners = BTreeMap::new();
    let mut zones: BTreeMap<u32, Vec<LegacyAtlasSprite>> = BTreeMap::new();
    let mut retained_bytes = 0u64;
    for atlas in &atlas_sources {
        if !atlas.placements.iter().any(|placement| {
            expected_area_ids.contains(&placement.area_id)
                && preflight_owners.get(&placement.area_id) == Some(&atlas.priority)
        }) {
            duplicate_fallback_count += atlas.placements.iter()
                .filter(|placement| expected_area_ids.contains(&placement.area_id)).count();
            continue;
        }
        let texture_bytes = fs::read(prepared.root.join(&atlas.texture_name)).map_err(|error| {
            invalid(format!(
                "无法读取旧式图集纹理 {}：{error}",
                atlas.texture_name
            ))
        })?;
        let texture =
            decode_legacy_atlas_texture(&texture_bytes, atlas.texture_format, &atlas.texture_name)?;
        for placement in &atlas.placements {
            if !expected_area_ids.contains(&placement.area_id) {
                continue;
            }
            if let Some(existing_priority) = owners.get(&placement.area_id) {
                if *existing_priority < atlas.priority {
                    duplicate_fallback_count = duplicate_fallback_count.saturating_add(1);
                    continue;
                }
                return Err(invalid(format!(
                    "地图 {map_id} 的有效旧式图集重复声明地块 {}",
                    placement.area_id
                )));
            }
            let right = placement
                .x
                .checked_add(placement.width)
                .ok_or_else(|| limit("旧式图集地块右边界计算溢出"))?;
            let bottom = placement
                .y
                .checked_add(placement.height)
                .ok_or_else(|| limit("旧式图集地块下边界计算溢出"))?;
            if right > texture.width() || bottom > texture.height() {
                return Err(invalid(format!(
                    "地图 {map_id} 地块 {} 的旧式图集区域越界",
                    placement.area_id
                )));
            }
            let pixels = image::imageops::crop_imm(
                &texture,
                placement.x,
                placement.y,
                placement.width,
                placement.height,
            )
            .to_image();
            let (pixels, trim_left, trim_top) = trim_transparent_atlas_sprite(pixels);
            retained_bytes += pixels.as_raw().len() as u64;
            if retained_bytes > MAX_ARCHIVE_BYTES {
                return Err(limit("图集重排解码像素总体积超过 2 GiB"));
            }
            let mut normalized_placement = placement.clone();
            normalized_placement.width = pixels.width();
            normalized_placement.height = pixels.height();
            
            
            normalized_placement.ref_x = normalized_placement
                .ref_x
                .checked_sub(
                    i32::try_from(trim_left).map_err(|_| limit("图集透明裁边横向偏移超出 i32"))?,
                )
                .ok_or_else(|| limit("图集透明裁边横向引用点溢出"))?;
            normalized_placement.ref_y = normalized_placement
                .ref_y
                .checked_sub(
                    i32::try_from(trim_top).map_err(|_| limit("图集透明裁边纵向偏移超出 i32"))?,
                )
                .ok_or_else(|| limit("图集透明裁边纵向引用点溢出"))?;
            owners.insert(placement.area_id, atlas.priority);
            zones
                .entry(atlas.zone)
                .or_default()
                .push(LegacyAtlasSprite {
                    placement: normalized_placement,
                    pixels,
                    source_xml: atlas.xml_name.clone(),
                    source_texture: atlas.texture_name.clone(),
                });
        }
    }
    let actual_area_ids = owners.keys().copied().collect::<BTreeSet<_>>();
    let missing = expected_area_ids.difference(&actual_area_ids).copied().collect::<BTreeSet<_>>();
    if !missing.is_empty() {
        let rebuilt = grid::rebuild_grid_sprites(destination, map_id, geometry, &missing)?;
        for sprite in &rebuilt {
            retained_bytes += sprite.pixels.as_raw().len() as u64;
            if retained_bytes > MAX_ARCHIVE_BYTES {
                return Err(limit("图集补齐解码像素总体积超过 2 GiB"));
            }
        }
        zones.entry(1).or_default().extend(rebuilt);
    }

    let mut repacked = encode_sprite_zones(
        prepared,
        map_id,
        maximum_zone,
        zones,
        stale_descriptor_count,
        duplicate_fallback_count,
    )?;
    repacked.rebuilt_area_count = missing.len();
    repacked.stale_declaration_count = stale_declaration_count;
    Ok(repacked)
}

fn repack_existing_area_masks(
    prepared: &PreparedSource,
    map_id: u32,
    sources: &BTreeMap<u32, String>,
    geometry: &SourceGeometry,
) -> Result<RepackedLegacyZoneVisuals, CommandError> {
    let expected = (0..geometry.area_count)
        .filter(|id| !geometry.unmapped_area_ids.contains(id))
        .collect::<BTreeSet<_>>();
    if sources.keys().copied().collect::<BTreeSet<_>>() != expected {
        return Err(invalid("独立遮罩未精确覆盖已映射地块"));
    }
    let mut sprites = Vec::new();
    let mut deferred_masks = BTreeMap::new();
    let mut scaled_sprite_count = 0;
    for (&area_id, source_name) in sources {
        let bytes = fs::read(prepared.root.join(source_name))
            .map_err(|error| invalid(format!("无法读取独立遮罩 {source_name}：{error}")))?;
        let size = geometry
            .area_sizes
            .get(area_id as usize)
            .copied()
            .ok_or_else(|| invalid("独立遮罩地块尺寸索引越界"))?;
        let image = validate_existing_area_mask_bytes(&bytes, source_name, size)?;
        let (pixels, left, top) = trim_transparent_atlas_sprite(image);
        let mut sprite = LegacyAtlasSprite {
            placement: LegacyAtlasPlacement {
                area_id,
                x: 0,
                y: 0,
                width: pixels.width(),
                height: pixels.height(),
                ref_x: -i32::try_from(left).map_err(|_| limit("遮罩横向偏移溢出"))?,
                ref_y: -i32::try_from(top).map_err(|_| limit("遮罩纵向偏移溢出"))?,
                render_scale_units: domain::MAP_VISUAL_SCALE_UNITS,
            },
            pixels,
            source_xml: source_name.clone(),
            source_texture: source_name.clone(),
        };
        if normalize_oversized_sprite(&mut sprite)? {
            scaled_sprite_count += 1;
        }
        deferred_masks.insert(area_id, DeferredAreaMask {
            size,
            sha256: format!("{:x}", Sha256::digest(&bytes)),
        });
        sprite.pixels = RgbaImage::new(0, 0);
        sprites.push(sprite);
    }
    let mut result = encode_sprite_zones_with_masks(
        prepared,
        map_id,
        geometry.width.div_ceil(1_000) * geometry.height.div_ceil(1_000),
        BTreeMap::from([(1, sprites)]),
        0,
        0,
        Some(&deferred_masks),
    )?;
    result.scaled_sprite_count += scaled_sprite_count;
    Ok(result)
}

struct DeferredAreaMask {
    size: (u32, u32),
    sha256: String,
}

fn encode_sprite_zones(
    prepared: &PreparedSource,
    map_id: u32,
    maximum_zone: u32,
    zones: BTreeMap<u32, Vec<LegacyAtlasSprite>>,
    stale_descriptor_count: usize,
    duplicate_fallback_count: usize,
) -> Result<RepackedLegacyZoneVisuals, CommandError> {
    encode_sprite_zones_with_masks(prepared, map_id, maximum_zone, zones,
        stale_descriptor_count, duplicate_fallback_count, None)
}

fn encode_sprite_zones_with_masks(
    prepared: &PreparedSource,
    map_id: u32,
    maximum_zone: u32,
    mut zones: BTreeMap<u32, Vec<LegacyAtlasSprite>>,
    stale_descriptor_count: usize,
    duplicate_fallback_count: usize,
    deferred_masks: Option<&BTreeMap<u32, DeferredAreaMask>>,
) -> Result<RepackedLegacyZoneVisuals, CommandError> {
    let mut scaled_sprite_count = 0;
    for sprite in zones.values_mut().flatten() {
        if normalize_oversized_sprite(sprite)? {
            scaled_sprite_count += 1;
        }
    }
    let (pages, tight_packing_zone_count, redistributed) = pack_sprite_zones(&zones, maximum_zone)?;
    let sprites = zones
        .into_values()
        .flatten()
        .map(|sprite| (sprite.placement.area_id, sprite))
        .collect::<BTreeMap<_, _>>();
    let mut files = Vec::new();
    let mut migrations = Vec::new();
    let mut staged_bytes = 0u64;
    let pages = pages.into_iter().collect::<Vec<_>>();
    let page_peak_bytes = deferred_masks
        .into_iter().flat_map(|masks| masks.values())
        .map(|mask| u64::from(mask.size.0) * u64::from(mask.size.1) * 12 + 96 * 1024 * 1024)
        .max().unwrap_or(96 * 1024 * 1024);
    crate::resource_parallel::for_each(&pages, page_peak_bytes, |((zone, page), page_placements)| {
        let mut page_migrations = Vec::with_capacity(2);
        let mut texture = RgbaImage::new(NATIVE_ATLAS_SIZE, NATIVE_ATLAS_SIZE);
        for packed_placement in page_placements {
            let sprite = sprites
                .get(&packed_placement.key)
                .ok_or_else(|| invalid("旧式图集重排结果引用未知地块"))?;
            let decoded;
            let pixels = if let Some(mask) = deferred_masks.and_then(|masks| masks.get(&packed_placement.key)) {
                let bytes = fs::read(prepared.root.join(&sprite.source_texture))
                    .map_err(|error| invalid(format!("无法重新读取独立遮罩 {}：{error}", sprite.source_texture)))?;
                if format!("{:x}", Sha256::digest(&bytes)) != mask.sha256 {
                    return Err(invalid("独立遮罩在分页编码期间发生变化"));
                }
                let image = validate_existing_area_mask_bytes(&bytes, &sprite.source_texture, mask.size)?;
                let (pixels, left, top) = trim_transparent_atlas_sprite(image);
                let mut restored = LegacyAtlasSprite {
                    placement: LegacyAtlasPlacement {
                        width: pixels.width(), height: pixels.height(),
                        ref_x: -(left as i32), ref_y: -(top as i32),
                        render_scale_units: domain::MAP_VISUAL_SCALE_UNITS,
                        ..sprite.placement.clone()
                    },
                    pixels,
                    source_xml: sprite.source_xml.clone(),
                    source_texture: sprite.source_texture.clone(),
                };
                normalize_oversized_sprite(&mut restored)?;
                if restored.placement != sprite.placement {
                    return Err(invalid("独立遮罩回读后的几何与打包规划不一致"));
                }
                decoded = restored.pixels;
                &decoded
            } else {
                &sprite.pixels
            };
            image::imageops::overlay(
                &mut texture,
                pixels,
                i64::from(packed_placement.x),
                i64::from(packed_placement.y),
            );
        }
        let stem = format!("m{map_id}_zone{zone}_{page}");
        let xml_name = format!("{stem}.xml");
        let webp_name = format!("{stem}.webp");
        let xml = encode_repacked_zone_xml(&webp_name, &page_placements, &sprites)?;
        let webp = encode_runtime_atlas_webp(&texture)?;
        let first = page_placements
            .first()
            .and_then(|placement| sprites.get(&placement.key))
            .ok_or_else(|| invalid("旧式图集重排生成了空页面"))?;
        let mark_name = format!("areamark{map_id}.raw");
        let rebuilt = page_placements.iter().any(|placement| {
            sprites.get(&placement.key).is_some_and(|sprite| sprite.source_xml == mark_name)
        });
        let operation = if rebuilt {
            "rebuild-area-visuals-from-verified-grid"
        } else {
            "repack-legacy-atlas-to-zone-webp"
        };
        page_migrations.push(ArtifactFileMigration {
            source_path: source_logical_path(prepared, if rebuilt { &mark_name } else { &first.source_xml }),
            target_path: xml_name.clone(),
            operation: operation.into(),
        });
        page_migrations.push(ArtifactFileMigration {
            source_path: source_logical_path(prepared, if rebuilt { &mark_name } else { &first.source_texture }),
            target_path: webp_name.clone(),
            operation: operation.into(),
        });
        Ok((vec![(xml_name, xml), (webp_name, webp)], page_migrations))
    }, |_, (page_files, page_migrations)| {
        for (name, bytes) in page_files {
            staged_bytes = staged_bytes.checked_add(bytes.len() as u64)
                .ok_or_else(|| limit("重排图集输出体积计算溢出"))?;
            if staged_bytes > MAX_ARCHIVE_BYTES {
                return Err(limit("重排图集输出总体积超过 2 GiB"));
            }
            files.push((name, bytes));
        }
        migrations.extend(page_migrations);
        Ok(())
    })?;
    files.sort_by(|left, right| left.0.cmp(&right.0));
    migrations.sort_by(|left, right| left.target_path.cmp(&right.target_path));
    Ok(RepackedLegacyZoneVisuals {
        files,
        migrations,
        stale_descriptor_count,
        duplicate_fallback_count,
        tight_packing_zone_count,
        redistributed,
        scaled_sprite_count,
        rebuilt_area_count: 0,
        stale_declaration_count: 0,
    })
}

type PackedZonePages = BTreeMap<(u32, u8), Vec<crate::native_atlas_packing::NativeAtlasPackedItem>>;

fn normalize_oversized_sprite(sprite: &mut LegacyAtlasSprite) -> Result<bool, CommandError> {
    let extent = sprite.pixels.width().max(sprite.pixels.height());
    if extent <= NATIVE_ATLAS_SIZE {
        return Ok(false);
    }
    let factor = extent.div_ceil(NATIVE_ATLAS_SIZE - 2);
    let scale = sprite
        .placement
        .render_scale_units
        .checked_mul(u64::from(factor))
        .filter(|scale| *scale <= 64 * domain::MAP_VISUAL_SCALE_UNITS)
        .ok_or_else(|| limit("地块视觉缩放超过运行端 64 倍上限"))?;
    
    let left = (-i64::from(sprite.placement.ref_x)).rem_euclid(i64::from(factor)) as u32;
    let top = (-i64::from(sprite.placement.ref_y)).rem_euclid(i64::from(factor)) as u32;
    let width = (sprite.pixels.width() + left).div_ceil(factor);
    let height = (sprite.pixels.height() + top).div_ceil(factor);
    let mut padded = RgbaImage::new(width * factor, height * factor);
    image::imageops::overlay(&mut padded, &sprite.pixels, i64::from(left), i64::from(top));
    sprite.pixels = image::imageops::resize(
        &padded,
        width,
        height,
        image::imageops::FilterType::Triangle,
    );
    sprite.placement.ref_x =
        ((i64::from(sprite.placement.ref_x) + i64::from(left)) / i64::from(factor)) as i32;
    sprite.placement.ref_y =
        ((i64::from(sprite.placement.ref_y) + i64::from(top)) / i64::from(factor)) as i32;
    sprite.placement.width = width;
    sprite.placement.height = height;
    sprite.placement.render_scale_units = scale;
    Ok(true)
}

fn pack_sprite_zones(
    zones: &BTreeMap<u32, Vec<LegacyAtlasSprite>>,
    maximum_zone: u32,
) -> Result<(PackedZonePages, usize, bool), CommandError> {
    let items = |sprites: &[LegacyAtlasSprite]| {
        sprites
            .iter()
            .map(|sprite| NativeAtlasPackItem {
                key: sprite.placement.area_id,
                width: sprite.placement.width,
                height: sprite.placement.height,
            })
            .collect::<Vec<_>>()
    };
    let items = zones.iter().map(|(&zone, sprites)| (zone, items(sprites))).collect();
    pack_native_atlas_zones(&items, maximum_zone)
}

fn trim_transparent_atlas_sprite(image: RgbaImage) -> (RgbaImage, u32, u32) {
    let mut min_x = image.width();
    let mut min_y = image.height();
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut visible = false;
    for (x, y, pixel) in image.enumerate_pixels() {
        if pixel.0[3] == 0 {
            continue;
        }
        visible = true;
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x + 1);
        max_y = max_y.max(y + 1);
    }
    if !visible {
        return (RgbaImage::new(1, 1), 0, 0);
    }
    if min_x == 0 && min_y == 0 && max_x == image.width() && max_y == image.height() {
        return (image, 0, 0);
    }
    (
        image::imageops::crop_imm(&image, min_x, min_y, max_x - min_x, max_y - min_y).to_image(),
        min_x,
        min_y,
    )
}

fn encode_repacked_zone_xml(
    texture_name: &str,
    placements: &[crate::native_atlas_packing::NativeAtlasPackedItem],
    sprites: &BTreeMap<u32, LegacyAtlasSprite>,
) -> Result<Vec<u8>, CommandError> {
    let mut writer = Writer::new_with_indent(Vec::new(), b' ', 4);
    let mut texture = BytesStart::new("Texture");
    texture.push_attribute(("name", texture_name));
    writer
        .write_event(Event::Empty(texture))
        .map_err(|error| invalid(format!("无法写入重排图集 Texture：{error}")))?;
    writer
        .write_event(Event::Start(BytesStart::new("Images")))
        .map_err(|error| invalid(format!("无法写入重排图集 Images：{error}")))?;
    for placement in placements {
        let sprite = sprites
            .get(&placement.key)
            .ok_or_else(|| invalid("重排图集 XML 引用未知地块"))?;
        let name = format!("{:04}.png", placement.key);
        let x = placement.x.to_string();
        let y = placement.y.to_string();
        let width = placement.width.to_string();
        let height = placement.height.to_string();
        let ref_x = sprite.placement.ref_x.to_string();
        let ref_y = sprite.placement.ref_y.to_string();
        let mut image = BytesStart::new("Image");
        image.push_attribute(("name", name.as_str()));
        image.push_attribute(("x", x.as_str()));
        image.push_attribute(("y", y.as_str()));
        image.push_attribute(("w", width.as_str()));
        image.push_attribute(("h", height.as_str()));
        image.push_attribute(("refx", ref_x.as_str()));
        image.push_attribute(("refy", ref_y.as_str()));
        let scale = format!("{}.{:08}",
            sprite.placement.render_scale_units / domain::MAP_VISUAL_SCALE_UNITS,
            sprite.placement.render_scale_units % domain::MAP_VISUAL_SCALE_UNITS);
        if sprite.placement.render_scale_units > domain::MAP_VISUAL_SCALE_UNITS {
            image.push_attribute(("scale", scale.as_str()));
        }
        writer
            .write_event(Event::Empty(image))
            .map_err(|error| invalid(format!("无法写入重排图集 Image：{error}")))?;
    }
    writer
        .write_event(Event::End(BytesEnd::new("Images")))
        .map_err(|error| invalid(format!("无法结束重排图集 Images：{error}")))?;
    writer
        .get_mut()
        .write_all(b"\n")
        .map_err(|error| invalid(format!("无法结束重排图集 XML：{error}")))?;
    Ok(writer.into_inner())
}

fn encode_runtime_atlas_webp(image: &RgbaImage) -> Result<Vec<u8>, CommandError> {
    crate::native_raster::encode_runtime_webp(image)
}

fn materialize_legacy_area_masks(
    prepared: &PreparedSource,
    destination: &Path,
    map_id: u32,
    map_zones: &BTreeMap<(u32, u16), ZoneSourceSet>,
    geometry: &SourceGeometry,
    converted_files: &mut Vec<ArtifactFileMigration>,
    warnings: &mut Vec<ValidationIssue>,
) -> Result<Vec<String>, CommandError> {
    let (atlas_sources, stale_descriptor_count, mut duplicate_fallback_count, stale_declaration_count) =
        collect_legacy_atlas_sources(prepared, map_id, map_zones, geometry.area_count)?;

    let temporary_directory = destination.join(format!(".map{map_id}-area-masks.partial"));
    fs::create_dir(&temporary_directory)
        .map_err(|error| invalid(format!("无法创建地块遮罩暂存目录：{error}")))?;
    let expected_area_ids = (0..geometry.area_count)
        .filter(|area_id| !geometry.unmapped_area_ids.contains(area_id))
        .collect::<BTreeSet<_>>();
    let mut owners = BTreeMap::new();
    let mut pending_migrations = Vec::new();
    let mut normalized_canvas_count = 0usize;
    let mut mask_output_bytes = 0u64;
    let conversion = (|| {
        for atlas in &atlas_sources {
            let texture_bytes =
                fs::read(prepared.root.join(&atlas.texture_name)).map_err(|error| {
                    invalid(format!(
                        "无法读取旧式图集纹理 {}：{error}",
                        atlas.texture_name
                    ))
                })?;
            let texture = decode_legacy_atlas_texture(
                &texture_bytes,
                atlas.texture_format,
                &atlas.texture_name,
            )?;
            for placement in &atlas.placements {
                if !expected_area_ids.contains(&placement.area_id) {
                    continue;
                }
                if let Some(existing_priority) = owners.get(&placement.area_id) {
                    if *existing_priority < atlas.priority {
                        duplicate_fallback_count = duplicate_fallback_count.saturating_add(1);
                        continue;
                    }
                    return Err(invalid(format!(
                        "地图 {map_id} 的有效旧式图集重复声明地块 {}",
                        placement.area_id
                    )));
                }
                let area_size = geometry
                    .area_sizes
                    .get(placement.area_id as usize)
                    .copied()
                    .ok_or_else(|| invalid("旧式图集地块尺寸索引越界"))?;
                let (mask, normalized) =
                    rebuild_legacy_area_mask(&texture, placement, area_size, map_id)?;
                if normalized {
                    normalized_canvas_count = normalized_canvas_count.saturating_add(1);
                }
                let file_name = format!("{:04}.png", placement.area_id);
                let relative_path = format!("map{map_id}/{file_name}");
                let encoded = encode_area_mask_png(&mask)?;
                mask_output_bytes = mask_output_bytes
                    .checked_add(encoded.len() as u64)
                    .ok_or_else(|| limit("独立地块遮罩总体积计算溢出"))?;
                if mask_output_bytes > MAX_ARCHIVE_BYTES {
                    return Err(limit("独立地块遮罩总体积超过 2 GiB"));
                }
                write_new_file(&temporary_directory.join(&file_name), &encoded)?;
                owners.insert(placement.area_id, atlas.priority);
                pending_migrations.push(ArtifactFileMigration {
                    source_path: source_logical_path(prepared, &atlas.texture_name),
                    target_path: relative_path,
                    operation: "extract-atlas-area-mask-png".into(),
                });
            }
        }
        let actual_area_ids = owners.keys().copied().collect::<BTreeSet<_>>();
        if actual_area_ids != expected_area_ids {
            let missing = expected_area_ids
                .difference(&actual_area_ids)
                .take(16)
                .copied()
                .collect::<Vec<_>>();
            return Err(invalid(format!(
                "地图 {map_id} 的旧式图集未覆盖全部已映射地块；缺失样例：{missing:?}"
            )));
        }
        Ok::<(), CommandError>(())
    })();
    if let Err(error) = conversion {
        fs::remove_dir_all(&temporary_directory).map_err(|cleanup_error| {
            invalid(format!(
                "旧式图集转换失败（{}），且无法清理地块遮罩暂存目录：{cleanup_error}",
                error.message
            ))
        })?;
        return Err(error);
    }

    let target_directory = destination.join(format!("map{map_id}"));
    if target_directory.exists() {
        fs::remove_dir_all(&temporary_directory)
            .map_err(|error| invalid(format!("无法清理冲突的地块遮罩暂存目录：{error}")))?;
        return Err(invalid(format!("地图 {map_id} 的地块遮罩目标目录已存在")));
    }
    if let Err(error) = fs::rename(&temporary_directory, &target_directory) {
        fs::remove_dir_all(&temporary_directory).map_err(|cleanup_error| {
            invalid(format!(
                "无法发布地图 {map_id} 的地块遮罩目录（{error}），且无法清理暂存目录：{cleanup_error}"
            ))
        })?;
        return Err(invalid(format!(
            "无法发布地图 {map_id} 的地块遮罩目录：{error}"
        )));
    }
    pending_migrations.sort_by(|left, right| left.target_path.cmp(&right.target_path));
    let files = pending_migrations
        .iter()
        .map(|migration| migration.target_path.clone())
        .collect::<Vec<_>>();
    converted_files.extend(pending_migrations);
    report_stale_area_declarations(map_id, stale_declaration_count, warnings);
    warnings.push(ValidationIssue::info(
        "NATIVE_SOURCE_LEGACY_ATLAS_CONVERTED",
        format!(
            "地图 {map_id} 已把旧式 PNG/WebP 图集无损规范化为 {} 个独立地块遮罩",
            files.len()
        ),
    ));
    if stale_descriptor_count > 0 {
        warnings.push(ValidationIssue::info(
            "NATIVE_SOURCE_STALE_ATLAS_DESCRIPTORS_IGNORED",
            format!("地图 {map_id} 忽略了 {stale_descriptor_count} 个引用不存在纹理的陈旧图集 XML"),
        ));
    }
    if duplicate_fallback_count > 0 {
        warnings.push(ValidationIssue::info(
            "NATIVE_SOURCE_FALLBACK_ATLAS_DUPLICATES_IGNORED",
            format!(
                "地图 {map_id} 按运行端图集优先级及 zone/page 顺序保留首次声明，忽略了 {duplicate_fallback_count} 个重复地块声明"
            ),
        ));
    }
    if normalized_canvas_count > 0 {
        warnings.push(ValidationIssue::info(
            "NATIVE_SOURCE_AREA_MASK_CANVAS_NORMALIZED",
            format!(
                "地图 {map_id} 有 {normalized_canvas_count} 个图集条目使用透明裁边或引用偏移，已按 area.bin 边界重建透明画布"
            ),
        ));
    }
    Ok(files)
}

fn parse_legacy_atlas_xml(
    source: &str,
    area_count: u32,
) -> Result<ParsedLegacyAtlas, CommandError> {
    reject_unsafe_xml(source, "旧式地块图集 XML")?;
    let mut reader = quick_xml::Reader::from_str(source);
    reader.config_mut().trim_text(true);
    let mut texture_name = None;
    let mut images_open = false;
    let mut texture_atlas_open = false;
    let mut placements = Vec::new();
    let mut stale_declarations = Vec::new();
    loop {
        let start = reader.buffer_position() as usize;
        match reader.read_event() {
            Ok(Event::Decl(_)) => {}
            Ok(Event::Comment(_) | Event::PI(_)) => {}
            Ok(Event::Empty(event)) if event.name().as_ref() == b"Texture" => {
                if texture_name.is_some() || images_open || texture_atlas_open {
                    return Err(invalid("旧式图集 Texture 节点位置或数量无效"));
                }
                let attributes = legacy_atlas_attributes(&event)?;
                if attributes.len() != 1 {
                    return Err(invalid("旧式图集 Texture 只能声明 name"));
                }
                texture_name = attributes.get("name").cloned();
            }
            Ok(Event::Start(event)) if event.name().as_ref() == b"Images" => {
                if texture_name.is_none()
                    || images_open
                    || texture_atlas_open
                    || !legacy_atlas_attributes(&event)?.is_empty()
                {
                    return Err(invalid("旧式图集 Images 节点无效"));
                }
                images_open = true;
            }
            Ok(Event::End(event)) if event.name().as_ref() == b"Images" => {
                if !images_open {
                    return Err(invalid("旧式图集 Images 节点未正确配对"));
                }
                images_open = false;
            }
            Ok(Event::Start(event)) if event.name().as_ref() == b"TextureAtlas" => {
                if texture_name.is_some() || images_open || texture_atlas_open {
                    return Err(invalid("旧式图集 TextureAtlas 节点无效"));
                }
                let attributes = legacy_atlas_attributes(&event)?;
                if attributes.len() != 1 {
                    return Err(invalid("旧式图集 TextureAtlas 只能声明 name"));
                }
                texture_name = attributes.get("name").cloned();
                texture_atlas_open = true;
            }
            Ok(Event::End(event)) if event.name().as_ref() == b"TextureAtlas" => {
                if !texture_atlas_open {
                    return Err(invalid("旧式图集 TextureAtlas 节点未正确配对"));
                }
                texture_atlas_open = false;
            }
            Ok(Event::Empty(event)) if event.name().as_ref() == b"Image" => {
                if !images_open && !texture_atlas_open {
                    return Err(invalid("旧式图集 Image 不在受支持的容器内"));
                }
                let placement = parse_legacy_atlas_placement(&event)?;
                
                
                if placement.area_id < area_count {
                    placements.push(placement);
                } else {
                    stale_declarations.push(start..reader.buffer_position() as usize);
                }
            }
            Ok(Event::Text(event)) if event.as_ref().iter().all(u8::is_ascii_whitespace) => {}
            Ok(Event::Eof) => break,
            Ok(event) => {
                return Err(invalid(format!(
                    "旧式地块图集包含不支持的 XML 事件：{event:?}"
                )))
            }
            Err(error) => return Err(invalid(format!("旧式地块图集 XML 无法解析：{error}"))),
        }
    }
    if images_open || texture_atlas_open {
        return Err(invalid("旧式地块图集容器未闭合"));
    }
    let texture_name = texture_name
        .filter(|value| Path::new(value).file_name().and_then(|name| name.to_str()) == Some(value))
        .ok_or_else(|| invalid("旧式地块图集缺少安全纹理文件名"))?;
    if placements.is_empty() && stale_declarations.is_empty() {
        return Err(invalid("旧式地块图集不包含 Image 条目"));
    }
    placements.sort_by_key(|placement| placement.area_id);
    let mut seen = BTreeSet::new();
    if placements
        .iter()
        .any(|placement| !seen.insert(placement.area_id))
    {
        return Err(invalid("旧式地块图集内部重复声明地块"));
    }
    Ok(ParsedLegacyAtlas {
        texture_name,
        placements,
        stale_declarations,
    })
}

fn legacy_atlas_attributes(
    event: &quick_xml::events::BytesStart<'_>,
) -> Result<BTreeMap<String, String>, CommandError> {
    let mut attributes = BTreeMap::new();
    for attribute in event.attributes() {
        let attribute =
            attribute.map_err(|error| invalid(format!("旧式图集 XML 属性无效：{error}")))?;
        let key = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| invalid("旧式图集 XML 属性名不是 UTF-8"))?
            .to_owned();
        let raw_value = std::str::from_utf8(attribute.value.as_ref())
            .map_err(|_| invalid("旧式图集 XML 属性值不是 UTF-8"))?;
        let value = quick_xml::escape::unescape(raw_value)
            .map_err(|error| invalid(format!("旧式图集 XML 属性值无效：{error}")))?
            .into_owned();
        if attributes.insert(key.clone(), value).is_some() {
            return Err(invalid(format!("旧式图集 XML 重复声明属性 {key}")));
        }
    }
    Ok(attributes)
}

fn parse_legacy_atlas_placement(
    event: &quick_xml::events::BytesStart<'_>,
) -> Result<LegacyAtlasPlacement, CommandError> {
    let mut attributes = legacy_atlas_attributes(event)?;
    if let Some(legacy_ref_y) = attributes.remove("refh") {
        let legacy_ref_y = legacy_ref_y
            .parse::<i32>()
            .map_err(|_| invalid("旧式图集 Image refh 无效"))?;
        if let Some(ref_y) = attributes.get("refy") {
            let ref_y = ref_y
                .parse::<i32>()
                .map_err(|_| invalid("旧式图集 Image refy 无效"))?;
            if ref_y != legacy_ref_y {
                return Err(invalid("旧式图集 Image refh 与 refy 引用偏移冲突"));
            }
        } else {
            attributes.insert("refy".into(), legacy_ref_y.to_string());
        }
    }
    let actual = attributes
        .keys()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    let required = BTreeSet::from(["name", "x", "y", "w", "h"]);
    let with_reference = BTreeSet::from(["name", "x", "y", "w", "h", "refx", "refy"]);
    let actual_without_scale = actual
        .iter()
        .copied()
        .filter(|name| *name != "scale")
        .collect::<BTreeSet<_>>();
    if actual_without_scale != required && actual_without_scale != with_reference {
        return Err(invalid(
            "旧式图集 Image 包含未知属性，或只声明了一个引用偏移",
        ));
    }
    let name = attributes
        .get("name")
        .ok_or_else(|| invalid("旧式图集 Image 缺少 name"))?;
    let area_id = name
        .strip_suffix(".png")
        .filter(|value| !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()))
        .and_then(|value| value.parse::<u32>().ok())
        .ok_or_else(|| invalid("旧式图集 Image 地块名称无效"))?;
    let unsigned = |name: &str, minimum: u32| {
        attributes
            .get(name)
            .and_then(|value| value.parse::<u32>().ok())
            .filter(|value| *value >= minimum)
            .ok_or_else(|| invalid(format!("旧式图集 Image {name} 无效")))
    };
    let signed = |name: &str| {
        attributes
            .get(name)
            .map(String::as_str)
            .unwrap_or("0")
            .parse::<i32>()
            .map_err(|_| invalid(format!("旧式图集 Image {name} 无效")))
    };
    Ok(LegacyAtlasPlacement {
        area_id,
        x: unsigned("x", 0)?,
        y: unsigned("y", 0)?,
        width: unsigned("w", 1)?,
        height: unsigned("h", 1)?,
        ref_x: signed("refx")?,
        ref_y: signed("refy")?,
        render_scale_units: attributes
            .get("scale")
            .map(|value| crate::native_raster::parse_render_scale(value))
            .transpose()?
            .unwrap_or(domain::MAP_VISUAL_SCALE_UNITS),
    })
}

fn decode_legacy_atlas_texture(
    bytes: &[u8],
    format: ZoneTextureFormat,
    name: &str,
) -> Result<RgbaImage, CommandError> {
    let image_format = match format {
        ZoneTextureFormat::Pkm => {
            return Err(CommandError::new(
                "UNSUPPORTED_NATIVE_SOURCE_TEXTURE",
                format!("旧式图集纹理 {name} 使用无独立 alpha 证据的 PKM；不能安全重建地块遮罩"),
                false,
            ))
        }
        ZoneTextureFormat::Png => ImageFormat::Png,
        ZoneTextureFormat::Pvr | ZoneTextureFormat::PvrCcz => {
            return Err(CommandError::new(
                "UNSUPPORTED_NATIVE_SOURCE_TEXTURE",
                format!("旧式图集纹理 {name} 使用 PVR/PVR.CCZ；当前没有可验证的 PVRTC 解码器"),
                false,
            ))
        }
        ZoneTextureFormat::WebP => ImageFormat::WebP,
    };
    if image::guess_format(bytes).ok() != Some(image_format) {
        return Err(invalid(format!("旧式图集纹理 {name} 的扩展名与内容不一致")));
    }
    let dimensions = ImageReader::with_format(Cursor::new(bytes), image_format)
        .into_dimensions()
        .map_err(|error| invalid(format!("无法读取旧式图集纹理 {name} 尺寸：{error}")))?;
    let pixels = u64::from(dimensions.0) * u64::from(dimensions.1);
    if dimensions.0 == 0
        || dimensions.1 == 0
        || dimensions.0 > MAX_SOURCE_ATLAS_DIMENSION
        || dimensions.1 > MAX_SOURCE_ATLAS_DIMENSION
        || pixels > MAX_SOURCE_ATLAS_PIXELS
    {
        return Err(limit(format!(
            "旧式图集纹理 {name} 的尺寸或像素数量超过安全上限"
        )));
    }
    image::load_from_memory_with_format(bytes, image_format)
        .map_err(|error| invalid(format!("旧式图集纹理 {name} 无法解码：{error}")))
        .map(|image| image.to_rgba8())
}

fn rebuild_legacy_area_mask(
    texture: &RgbaImage,
    placement: &LegacyAtlasPlacement,
    area_size: (u32, u32),
    map_id: u32,
) -> Result<(RgbaImage, bool), CommandError> {
    if placement.render_scale_units != domain::MAP_VISUAL_SCALE_UNITS {
        return Err(invalid("带 scale 的图集不能无损恢复为原始独立遮罩"));
    }
    let right = placement
        .x
        .checked_add(placement.width)
        .ok_or_else(|| limit("旧式图集地块右边界计算溢出"))?;
    let bottom = placement
        .y
        .checked_add(placement.height)
        .ok_or_else(|| limit("旧式图集地块下边界计算溢出"))?;
    if right > texture.width() || bottom > texture.height() {
        return Err(invalid(format!(
            "地图 {map_id} 地块 {} 的图集区域越过纹理边界",
            placement.area_id
        )));
    }
    let output_pixels = u64::from(area_size.0) * u64::from(area_size.1);
    if area_size.0 == 0
        || area_size.1 == 0
        || area_size.0 > MAX_IMAGE_DIMENSION
        || area_size.1 > MAX_IMAGE_DIMENSION
        || output_pixels > MAX_IMAGE_PIXELS
    {
        return Err(limit(format!(
            "地图 {map_id} 地块 {} 的独立遮罩尺寸超过安全上限",
            placement.area_id
        )));
    }
    let mut output = RgbaImage::new(area_size.0, area_size.1);
    for source_y in 0..placement.height {
        for source_x in 0..placement.width {
            let pixel = *texture.get_pixel(placement.x + source_x, placement.y + source_y);
            let target_x = i64::from(source_x) - i64::from(placement.ref_x);
            let target_y = i64::from(source_y) - i64::from(placement.ref_y);
            if target_x >= 0
                && target_y >= 0
                && target_x < i64::from(area_size.0)
                && target_y < i64::from(area_size.1)
            {
                output.put_pixel(target_x as u32, target_y as u32, pixel);
            } else if pixel.0[3] != 0 {
                return Err(CommandError::new(
                    "LOSSY_NATIVE_SOURCE_CONVERSION_BLOCKED",
                    format!(
                        "地图 {map_id} 地块 {} 的图集裁边包含非透明像素，不能无损转换为独立遮罩",
                        placement.area_id
                    ),
                    false,
                ));
            }
        }
    }
    Ok((
        output,
        placement.width != area_size.0
            || placement.height != area_size.1
            || placement.ref_x != 0
            || placement.ref_y != 0,
    ))
}

fn encode_area_mask_png(image: &RgbaImage) -> Result<Vec<u8>, CommandError> {
    let mut bytes = Vec::new();
    PngEncoder::new(&mut bytes)
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            ExtendedColorType::Rgba8,
        )
        .map_err(|error| invalid(format!("无法编码独立地块遮罩 PNG：{error}")))?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_ENTRY_BYTES {
        return Err(limit("生成的独立地块遮罩为空或超过 64 MiB"));
    }
    Ok(bytes)
}
