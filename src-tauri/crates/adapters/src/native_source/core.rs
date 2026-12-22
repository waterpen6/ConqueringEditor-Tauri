
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::Path,
};

use domain::{ArtifactFileMigration, CommandError, ValidationIssue};
use quick_xml::{
    events::{BytesDecl, BytesEnd, BytesStart, Event},
    Writer,
};
use serde::Deserialize;

use crate::{canonical_map::encode_zero_native_area_tax, native_package::MAX_ENTRY_BYTES};
use super::geometry::SourceGeometry;
use super::inventory::{source_logical_path, CoreFiles, PreparedSource};
use super::support::{
    decode_utf8_xml, invalid, reject_unsafe_xml, write_new_file,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct SourceAdjacencyRepairs {
    repaired_rows: usize,
    removed_entries: usize,
}

#[derive(Debug, Clone)]
pub(super) struct NormalizedCoreCompatibility {
    pub(super) directed_adjacency: bool,
    pub(super) signed_economy: bool,
    pub(super) source_area_type_tokens: BTreeMap<u32, String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename = "areas")]
struct SourceAreaTaxXml {
    #[serde(rename = "area", default)]
    areas: Vec<SourceAreaTaxEntry>,
}

#[derive(Debug, Deserialize)]
struct SourceAreaTaxEntry {
    #[serde(rename = "@id")]
    id: u32,
    #[serde(rename = "@type", default = "default_source_area_type")]
    area_type: String,
    #[serde(rename = "@tax", default)]
    tax: i32,
    #[serde(rename = "@industry", default)]
    industry: i32,
    #[serde(rename = "@movementCost", default = "default_source_movement_cost")]
    movement_cost: String,
    #[serde(rename = "@entryCosts", default)]
    entry_costs: String,
    #[serde(rename = "@unitCapacity", default = "default_source_unit_capacity")]
    unit_capacity: String,
    #[serde(rename = "@attackBonus", default)]
    attack_bonus: Option<String>,
    #[serde(rename = "@defenseBonus", default)]
    defense_bonus: Option<String>,
}

fn default_source_movement_cost() -> String { "1".into() }
fn default_source_unit_capacity() -> String { "4".into() }

fn default_source_area_type() -> String {
    "normal".into()
}

fn normalize_source_adjacency(
    map_id: u32,
    geometry: &SourceGeometry,
    source: &[u8],
) -> Result<(Vec<u8>, bool, SourceAdjacencyRepairs), CommandError> {
    let source_rows = crate::native_adjacency::decode_adjacency_records(source, false)?;
    if source_rows.len() < geometry.area_count as usize {
        return Err(invalid(format!("地图 {map_id} 的邻接表头少于 area 声明的地块数量")));
    }

    let mut rows = Vec::with_capacity(geometry.area_count as usize);
    let mut repairs = SourceAdjacencyRepairs::default();
    for area_id in 0..geometry.area_count {
        let source_row = &source_rows[area_id as usize];
        let mut unique = BTreeSet::new();
        let mut neighbors = Vec::with_capacity(source_row.len());
        let mut removed_entries = 0usize;
        for &neighbor in source_row {
            if neighbor < 0
                || neighbor >= geometry.area_count as i32
                || neighbor == area_id as i32
                || !unique.insert(neighbor as u32)
            {
                removed_entries = removed_entries.saturating_add(1);
                continue;
            }
            neighbors.push(neighbor as u32);
        }
        if removed_entries > 0 {
            repairs.repaired_rows = repairs.repaired_rows.saturating_add(1);
            repairs.removed_entries = repairs.removed_entries.saturating_add(removed_entries);
        }
        rows.push(neighbors);
    }

    let directed = rows.iter().enumerate().any(|(area_id, neighbors)| {
        neighbors.iter().any(|neighbor| {
            !rows
                .get(*neighbor as usize)
                .is_some_and(|reverse| reverse.contains(&(area_id as u32)))
        })
    });
    let normalized = crate::native_adjacency::encode_native_adjacency(&rows)?;
    Ok((normalized, directed, repairs))
}

type NormalizedSourceAreaTax = (Vec<u8>, BTreeMap<u32, String>, usize, bool);

pub(super) fn normalize_source_area_tax(
    map_id: u32,
    area_count: u32,
    bytes: &[u8],
) -> Result<NormalizedSourceAreaTax, CommandError> {
    if bytes.is_empty() || bytes.len() as u64 > MAX_ENTRY_BYTES {
        return Err(invalid(format!("地图 {map_id} 的收入文件为空或过大")));
    }
    let label = format!("areatax{map_id}.xml");
    let source = decode_utf8_xml(bytes, &label)?;
    reject_unsafe_xml(source, "地块经济 XML")?;
    let parsed: SourceAreaTaxXml = quick_xml::de::from_str(source)
        .map_err(|error| invalid(format!("areatax{map_id}.xml 无法解析：{error}")))?;
    let mut entries = BTreeMap::new();
    let mut source_area_type_tokens = BTreeMap::new();
    let mut signed_economy = false;
    for area in parsed.areas {
        let parse_bonus = |source: &Option<String>| -> Result<Option<i16>, CommandError> {
            source.as_ref().map(|value| value.parse::<i16>().ok().filter(|value| (-99..=99).contains(value))
                .ok_or_else(|| CommandError::new("INVALID_AREA_COMBAT_BONUS", format!("地图 {map_id} 地块 {} 的攻防增益须为 -99 到 99", area.id), false))).transpose()
        };
        let attack_bonus = parse_bonus(&area.attack_bonus)?;
        let defense_bonus = parse_bonus(&area.defense_bonus)?;
        let unit_capacity = area.unit_capacity.parse::<u8>().ok().filter(|value| (1..=4).contains(value))
            .ok_or_else(|| CommandError::new("INVALID_AREA_UNIT_CAPACITY", format!("地图 {map_id} 地块 {} 的叠兵上限须为 1 到 4", area.id), false))?;
        let movement_cost = area.movement_cost.parse::<u16>().ok().filter(|cost| (1..=99).contains(cost))
            .ok_or_else(|| CommandError::new("INVALID_AREA_MOVEMENT_COST", format!("地图 {map_id} 地块 {} 的行动力消耗须为 1 到 99", area.id), false))?;
        if area.id >= area_count
            || !(-9_999..=9_999).contains(&area.tax)
            || !(-9_999..=9_999).contains(&area.industry)
        {
            return Err(invalid(format!(
                "地图 {map_id} 地块 {} 的收入 ID 或数值超出范围",
                area.id
            )));
        }
        let (area_type, changed) = normalize_source_area_type(&area.area_type);
        signed_economy |= area.tax < 0 || area.industry < 0;
        if changed {
            source_area_type_tokens.insert(area.id, area.area_type.clone());
        }
        if entries
            .insert(area.id, (area_type, area.tax, area.industry, movement_cost, unit_capacity,
                domain::encode_entry_costs(&domain::parse_entry_costs(&area.entry_costs, area_count, area.id)?), attack_bonus, defense_bonus))
            .is_some()
        {
            return Err(invalid(format!(
                "地图 {map_id} 的收入文件重复声明地块 {}",
                area.id
            )));
        }
    }
    let mut defaulted_area_count = 0usize;
    for area_id in 0..area_count {
        if let std::collections::btree_map::Entry::Vacant(entry) = entries.entry(area_id) {
            entry.insert(("normal", 0, 0, 1, 4, String::new(), None, None));
            defaulted_area_count += 1;
        }
    }

    let mut writer = Writer::new_with_indent(Vec::new(), b' ', 4);
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))
        .map_err(|error| invalid(format!("无法写入收入 XML 声明：{error}")))?;
    writer
        .write_event(Event::Text(quick_xml::events::BytesText::new("\n")))
        .map_err(|error| invalid(format!("无法写入收入 XML：{error}")))?;
    writer
        .write_event(Event::Start(BytesStart::new("areas")))
        .map_err(|error| invalid(format!("无法写入收入 XML 根节点：{error}")))?;
    for (area_id, (area_type, tax, industry, movement_cost, unit_capacity, entry_costs, attack_bonus, defense_bonus)) in entries {
        let mut element = BytesStart::new("area");
        let area_id = area_id.to_string();
        let tax = tax.to_string();
        let industry = industry.to_string();
        let movement_cost = movement_cost.to_string();
        let unit_capacity = unit_capacity.to_string();
        element.push_attribute(("id", area_id.as_str()));
        element.push_attribute(("type", area_type));
        element.push_attribute(("tax", tax.as_str()));
        element.push_attribute(("industry", industry.as_str()));
        element.push_attribute(("movementCost", movement_cost.as_str()));
        if !entry_costs.is_empty() { element.push_attribute(("entryCosts", entry_costs.as_str())); }
        element.push_attribute(("unitCapacity", unit_capacity.as_str()));
        let attack_bonus = attack_bonus.map(|value| value.to_string());
        let defense_bonus = defense_bonus.map(|value| value.to_string());
        if let Some(value) = &attack_bonus { element.push_attribute(("attackBonus", value.as_str())); }
        if let Some(value) = &defense_bonus { element.push_attribute(("defenseBonus", value.as_str())); }
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| invalid(format!("无法写入收入 XML 地块：{error}")))?;
    }
    writer
        .write_event(Event::End(BytesEnd::new("areas")))
        .map_err(|error| invalid(format!("无法结束收入 XML：{error}")))?;
    writer
        .get_mut()
        .write_all(b"\n")
        .map_err(|error| invalid(format!("无法结束收入 XML：{error}")))?;
    Ok((
        crate::native_area_tax_extensions::preserve(bytes, &writer.into_inner())?,
        source_area_type_tokens,
        defaulted_area_count,
        signed_economy,
    ))
}

use crate::native_area_tax_extensions::normalize_source_area_type;

pub(super) struct CoreFileCopyContext<'a> {
    pub(super) source_root: &'a Path,
    pub(super) destination: &'a Path,
    pub(super) map_id: u32,
    pub(super) core: &'a CoreFiles,
    pub(super) geometry: &'a SourceGeometry,
    pub(super) prepared: &'a PreparedSource,
}

pub(super) fn copy_core_files(
    context: CoreFileCopyContext<'_>,
    generated_files: &mut Vec<String>,
    converted_files: &mut Vec<ArtifactFileMigration>,
    warnings: &mut Vec<ValidationIssue>,
) -> Result<NormalizedCoreCompatibility, CommandError> {
    let CoreFileCopyContext {
        source_root,
        destination,
        map_id,
        core,
        geometry,
        prepared,
    } = context;
    let area_source = core
        .area
        .as_deref()
        .ok_or_else(|| invalid("缺少 area 文件"))?;
    let area_target = format!("area{map_id}.bin");
    let source_area = fs::read(source_root.join(area_source))
        .map_err(|error| invalid(format!("无法读取原生核心文件 {area_source}：{error}")))?;
    write_new_file(&destination.join(&area_target), &geometry.normalized_area)?;
    if area_source != area_target || source_area != geometry.normalized_area {
        converted_files.push(ArtifactFileMigration {
            source_path: source_logical_path(prepared, area_source),
            target_path: area_target,
            operation: if geometry.area_repairs.is_empty() {
                "canonical-name"
            } else {
                "repair-incompatible-area-records"
            }
            .into(),
        });
    }
    if geometry.area_repairs.reconstructed_mapped_bounds > 0
        || geometry.area_repairs.defaulted_unmapped_bounds > 0
    {
        warnings.push(ValidationIssue::warning(
            "NATIVE_SOURCE_AREA_BOUNDS_REPAIRED",
            format!(
                "地图 {map_id} 已根据 areamark 修补 {} 个已映射地块边界，并为 {} 个未映射占位地块补齐最小合法边界",
                geometry.area_repairs.reconstructed_mapped_bounds,
                geometry.area_repairs.defaulted_unmapped_bounds
            ),
        ));
    }
    if !geometry.area_repairs.normalized_terrain_values.is_empty() {
        let values = geometry
            .area_repairs
            .normalized_terrain_values
            .iter()
            .map(|(value, count)| format!("{value}×{count}"))
            .collect::<Vec<_>>()
            .join("、");
        warnings.push(ValidationIssue::warning(
            "NATIVE_SOURCE_TERRAIN_REPAIRED",
            format!(
                "地图 {map_id} 已把非标准地形值（{values}）规范为陆地；WC2 原生运行时仅把值 1 解释为海洋"
            ),
        ));
    }

    let mark_source = core
        .mark
        .as_deref()
        .ok_or_else(|| invalid("缺少 areamark 文件"))?;
    let mark_target = format!("areamark{map_id}.raw");
    let mark_bytes = fs::read(source_root.join(mark_source))
        .map_err(|error| invalid(format!("无法读取原生核心文件 {mark_source}：{error}")))?;
    write_new_file(&destination.join(&mark_target), &mark_bytes)?;
    if mark_source != mark_target {
        converted_files.push(ArtifactFileMigration {
            source_path: source_logical_path(prepared, mark_source),
            target_path: mark_target,
            operation: "canonical-name".into(),
        });
    }

    let adjacency_source = core.adjacency_source()?;
    let adjacency_bytes = fs::read(source_root.join(adjacency_source))
        .map_err(|error| invalid(format!("无法读取原生核心文件 {adjacency_source}：{error}")))?;
    let (normalized_adjacency, directed_adjacency, adjacency_repairs) =
        normalize_source_adjacency(map_id, geometry, &adjacency_bytes)?;
    let adjacency_target = format!("adjion{map_id}.bin");
    write_new_file(&destination.join(&adjacency_target), &normalized_adjacency)?;
    if adjacency_source != adjacency_target || normalized_adjacency != adjacency_bytes {
        converted_files.push(ArtifactFileMigration {
            source_path: source_logical_path(prepared, adjacency_source),
            target_path: adjacency_target,
            operation: "normalize-legacy-adjacency".into(),
        });
    }
    if directed_adjacency {
        warnings.push(ValidationIssue::warning(
            "NATIVE_SOURCE_DIRECTED_ADJACENCY_PRESERVED",
            format!("地图 {map_id} 包含单向邻接，已原样保留运行语义；编辑器将禁用双向拓扑写回"),
        ));
    }
    if adjacency_repairs.repaired_rows > 0 {
        warnings.push(ValidationIssue::warning(
            "NATIVE_SOURCE_ADJACENCY_REPAIRED",
            format!(
                "地图 {map_id} 已从 {} 个邻接行移除 {} 个越界、自环或重复项，其余有效邻接保持原顺序",
                adjacency_repairs.repaired_rows,
                adjacency_repairs.removed_entries
            ),
        ));
    }

    let target_name = format!("areatax{map_id}.xml");
    let tax_source = core
        .tax
        .as_deref()
        .map(|source_name| {
            fs::read(source_root.join(source_name))
                .map(|bytes| (source_name, bytes))
                .map_err(|error| format!("无法读取 {source_name}：{error}"))
        })
        .transpose();
    let (source_name, reason) = match tax_source {
        Ok(Some((source_name, bytes))) => {
            match normalize_source_area_tax(map_id, geometry.area_count, &bytes) {
                Ok((normalized, source_area_type_tokens, defaulted_area_count, signed_economy)) => {
                    write_new_file(&destination.join(&target_name), &normalized)?;
                    if source_name != target_name || normalized != bytes {
                        converted_files.push(ArtifactFileMigration {
                            source_path: source_logical_path(prepared, source_name),
                            target_path: target_name.clone(),
                            operation: "normalize-area-economy".into(),
                        });
                    }
                    if !source_area_type_tokens.is_empty() {
                        warnings.push(ValidationIssue::warning(
                        "NATIVE_SOURCE_AREA_TYPE_NORMALIZED",
                        format!(
                            "地图 {map_id} 有 {} 个非标准地块类型已规范为编辑器支持的类型；原始令牌已保存在 native-v4 兼容清单中",
                            source_area_type_tokens.len()
                        ),
                    ));
                    }
                    if defaulted_area_count > 0 {
                        warnings.push(ValidationIssue::warning(
                        "NATIVE_SOURCE_TAX_ROWS_DEFAULTED",
                        format!(
                            "地图 {map_id} 的收入文件缺少 {defaulted_area_count} 个地块条目；只对缺失条目补为 normal/0/0，其余来源收入保持不变"
                        ),
                    ));
                    }
                    if !geometry.unmapped_area_ids.is_empty() {
                        warnings.push(ValidationIssue::warning(
                        "NATIVE_SOURCE_UNMAPPED_AREAS_PRESERVED",
                        format!(
                            "地图 {map_id} 有 {} 个地块未出现在 areamark 中，已保留其 ID 和属性但不会在画布上命中",
                            geometry.unmapped_area_ids.len()
                        ),
                    ));
                    }
                    return Ok(NormalizedCoreCompatibility {
                        directed_adjacency,
                        signed_economy,
                        source_area_type_tokens,
                    });
                }
                Err(error) if matches!(error.code.as_str(), "INVALID_AREA_MOVEMENT_COST" | "INVALID_AREA_UNIT_CAPACITY" | "INVALID_AREA_COMBAT_BONUS" | "INVALID_AREA_TAX_EXTENSION") => return Err(error),
                Err(error) => (Some(source_name), error.message),
            }
        }
        Ok(None) => (None, "来源中没有收入文件".into()),
        Err(message) => (core.tax.as_deref(), message),
    };
    let bytes = encode_zero_native_area_tax(map_id, geometry.area_count)?;
    write_new_file(&destination.join(&target_name), &bytes)?;
    if let Some(source_name) = source_name {
        converted_files.push(ArtifactFileMigration {
            source_path: source_logical_path(prepared, source_name),
            target_path: target_name.clone(),
            operation: "zero-area-economy-fallback".into(),
        });
    } else {
        generated_files.push(target_name.clone());
    }
    warnings.push(ValidationIssue::warning(
        "NATIVE_SOURCE_TAX_DEFAULTED",
        format!(
            "地图 {map_id} 的收入文件不可用（{reason}）；已将全部 {} 个地块的税收和工业收入设为 0",
            geometry.area_count
        ),
    ));
    if !geometry.unmapped_area_ids.is_empty() {
        warnings.push(ValidationIssue::warning(
            "NATIVE_SOURCE_UNMAPPED_AREAS_PRESERVED",
            format!(
                "地图 {map_id} 有 {} 个地块未出现在 areamark 中，已保留其 ID 和属性但不会在画布上命中",
                geometry.unmapped_area_ids.len()
            ),
        ));
    }
    Ok(NormalizedCoreCompatibility {
        directed_adjacency,
        signed_economy: false,
        source_area_type_tokens: BTreeMap::new(),
    })
}
