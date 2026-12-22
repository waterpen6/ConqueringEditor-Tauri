
use std::{collections::BTreeMap, fs, path::Path};

use domain::CommandError;

use crate::native_package::{MAX_AREA_COUNT, MAX_CELLS};
use super::inventory::CoreFiles;
use super::support::{invalid, limit, read_i32_le, replace_i32_le};

#[derive(Debug, Clone)]
pub(super) struct SourceGeometry {
    pub(super) area_count: u32,
    pub(super) grid_size: u8,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) wrap_x: Option<bool>,
    pub(super) unmapped_area_ids: Vec<u32>,
    pub(super) area_sizes: Vec<(u32, u32)>,
    pub(super) normalized_area: Vec<u8>,
    pub(super) area_repairs: SourceAreaRepairs,
}

#[derive(Debug, Clone, Default)]
pub(super) struct SourceAreaRepairs {
    pub(super) reconstructed_mapped_bounds: usize,
    pub(super) defaulted_unmapped_bounds: usize,
    pub(super) normalized_terrain_values: BTreeMap<i32, usize>,
}

impl SourceAreaRepairs {
    pub(super) fn is_empty(&self) -> bool {
        self.reconstructed_mapped_bounds == 0
            && self.defaulted_unmapped_bounds == 0
            && self.normalized_terrain_values.is_empty()
    }
}

pub(super) fn inspect_geometry(
    root: &Path,
    map_id: u32,
    core: &CoreFiles,
) -> Result<SourceGeometry, CommandError> {
    let area_name = core
        .area
        .as_deref()
        .ok_or_else(|| invalid(format!("地图 {map_id} 缺少 area 文件")))?;
    let mark_name = core
        .mark
        .as_deref()
        .ok_or_else(|| invalid(format!("地图 {map_id} 缺少 areamark 文件")))?;
    let mut area = fs::read(root.join(area_name))
        .map_err(|error| invalid(format!("无法读取 {area_name}：{error}")))?;
    let mark = fs::read(root.join(mark_name))
        .map_err(|error| invalid(format!("无法读取 {mark_name}：{error}")))?;
    if area.len() < 4 || mark.len() < 8 {
        return Err(invalid(format!(
            "地图 {map_id} 的 area 或 areamark 文件头被截断"
        )));
    }
    let area_count = read_i32_le(&area, 0)
        .filter(|value| (1..=MAX_AREA_COUNT as i32).contains(value))
        .ok_or_else(|| invalid(format!("地图 {map_id} 的 area 地块数量无效")))?
        as u32;
    let expected_area_bytes = 4usize
        .checked_add(area_count as usize * 44)
        .ok_or_else(|| limit("area 文件长度计算溢出"))?;
    if area.len() != expected_area_bytes {
        return Err(invalid(format!(
            "地图 {map_id} 的 area 文件长度不符合 44 字节记录合同"
        )));
    }
    let mut source_area_sizes = Vec::with_capacity(area_count as usize);
    for area_id in 0..area_count as usize {
        let offset = 4 + area_id * 44;
        let width = read_i32_le(&area, offset + 8).ok_or_else(|| invalid("area 数据被截断"))?;
        let height = read_i32_le(&area, offset + 12).ok_or_else(|| invalid("area 数据被截断"))?;
        source_area_sizes.push((width, height));
    }
    let mark_width = read_i32_le(&mark, 0)
        .filter(|value| *value > 0)
        .and_then(|value| u32::try_from(value).ok())
        .ok_or_else(|| invalid(format!("地图 {map_id} 的 areamark 宽度无效")))?;
    let mark_height = read_i32_le(&mark, 4)
        .filter(|value| *value > 0)
        .and_then(|value| u32::try_from(value).ok())
        .ok_or_else(|| invalid(format!("地图 {map_id} 的 areamark 高度无效")))?;
    let cell_count = u64::from(mark_width)
        .checked_mul(u64::from(mark_height))
        .ok_or_else(|| limit("areamark 网格数量计算溢出"))?;
    if cell_count > MAX_CELLS {
        return Err(limit(format!("地图 {map_id} 的栅格数据超出当前文件格式可表示的大小")));
    }
    let expected_mark_bytes = 8usize
        .checked_add(
            usize::try_from(cell_count)
                .map_err(|_| limit("areamark 网格数量超出平台范围"))?
                .checked_mul(2)
                .ok_or_else(|| limit("areamark 文件长度计算溢出"))?,
        )
        .ok_or_else(|| limit("areamark 文件长度计算溢出"))?;
    if mark.len() != expected_mark_bytes {
        return Err(invalid(format!("地图 {map_id} 的 areamark 文件长度无效")));
    }

    let mut min_x = vec![mark_width; area_count as usize];
    let mut min_y = vec![mark_height; area_count as usize];
    let mut max_x = vec![0u32; area_count as usize];
    let mut max_y = vec![0u32; area_count as usize];
    let mut used = vec![false; area_count as usize];
    for (index, bytes) in mark[8..].chunks_exact(2).enumerate() {
        let area_id = i16::from_le_bytes([bytes[0], bytes[1]]);
        if area_id < -1 || area_id >= area_count as i16 {
            return Err(invalid(format!(
                "地图 {map_id} 的 areamark 单元 {index} 引用了越界地块 {area_id}"
            )));
        }
        if area_id < 0 {
            continue;
        }
        let area_index = area_id as usize;
        let x = index as u32 % mark_width;
        let y = index as u32 / mark_width;
        used[area_index] = true;
        min_x[area_index] = min_x[area_index].min(x);
        min_y[area_index] = min_y[area_index].min(y);
        max_x[area_index] = max_x[area_index].max(x + 1);
        max_y[area_index] = max_y[area_index].max(y + 1);
    }
    let unmapped_area_ids = used
        .iter()
        .enumerate()
        .filter_map(|(area_id, mapped)| (!*mapped).then_some(area_id as u32))
        .collect::<Vec<_>>();

    
    
    
    let mark_width_usize =
        usize::try_from(mark_width).map_err(|_| limit("areamark 宽度超出平台范围"))?;
    let mut seam_columns = (0..area_count)
        .map(|_| None)
        .collect::<Vec<Option<Vec<bool>>>>();
    for area_id in 0..area_count as usize {
        if min_x[area_id] == 0 && max_x[area_id] == mark_width {
            seam_columns[area_id] = Some(vec![false; mark_width_usize]);
        }
    }
    if seam_columns.iter().any(Option::is_some) {
        for (index, bytes) in mark[8..].chunks_exact(2).enumerate() {
            let area_id = i16::from_le_bytes([bytes[0], bytes[1]]);
            if area_id < 0 {
                continue;
            }
            if let Some(columns) = seam_columns[area_id as usize].as_mut() {
                columns[index % mark_width_usize] = true;
            }
        }
    }

    let mapped_area_count = used.iter().filter(|mapped| **mapped).count();
    if mapped_area_count == 0 {
        return Err(invalid(format!(
            "地图 {map_id} 的 areamark 没有任何有效地块"
        )));
    }
    let scored_area_count = used
        .iter()
        .enumerate()
        .filter(|(area_id, mapped)| {
            **mapped && source_area_sizes[*area_id].0 > 0 && source_area_sizes[*area_id].1 > 0
        })
        .count();
    if scored_area_count == 0 {
        return Err(invalid(format!(
            "地图 {map_id} 没有可用于推导 4/8 网格的有效地块边界"
        )));
    }
    let mut scores = Vec::new();
    for grid_size in [4u8, 8u8] {
        let mut total_error = 0f64;
        for area_id in 0..area_count as usize {
            let (width, height) = source_area_sizes[area_id];
            if !used[area_id] || width <= 0 || height <= 0 {
                continue;
            }
            let offset = 4 + area_id * 44;
            let x = read_i32_le(&area, offset).ok_or_else(|| invalid("area 数据被截断"))?;
            let y = read_i32_le(&area, offset + 4).ok_or_else(|| invalid("area 数据被截断"))?;
            let grid = i64::from(grid_size);
            let linear_horizontal_error = (i64::from(x) - i64::from(min_x[area_id]) * grid).abs()
                + (i64::from(x) + i64::from(width) - i64::from(max_x[area_id]) * grid).abs();
            let horizontal_error = seam_columns[area_id]
                .as_deref()
                .and_then(|columns| compact_circular_horizontal_error(columns, x, width, grid_size))
                .map_or(linear_horizontal_error, |circular_error| {
                    linear_horizontal_error.min(circular_error)
                });
            let vertical_error = (i64::from(y) - i64::from(min_y[area_id]) * grid).abs()
                + (i64::from(y) + i64::from(height) - i64::from(max_y[area_id]) * grid).abs();
            total_error += (horizontal_error + vertical_error) as f64;
        }
        scores.push((grid_size, total_error / (scored_area_count as f64 * 4.0)));
    }
    scores.sort_by(|left, right| left.1.total_cmp(&right.1));
    let (grid_size, mean_error) = scores[0];
    let second_error = scores[1].1;
    if mean_error > (f64::from(grid_size) * 1.5).max(2.0)
        || (mean_error > 0.25
            && second_error <= mean_error * 1.5 + (f64::from(grid_size) * 0.25).max(1.0))
    {
        return Err(invalid(format!(
            "地图 {map_id} 无法在 4/8 网格之间得到唯一、可验证的二进制几何"
        )));
    }
    let width = mark_width
        .checked_mul(u32::from(grid_size))
        .ok_or_else(|| limit("地图宽度计算溢出"))?;
    let height = mark_height
        .checked_mul(u32::from(grid_size))
        .ok_or_else(|| limit("地图高度计算溢出"))?;
    let mut area_sizes = Vec::with_capacity(area_count as usize);
    let mut area_repairs = SourceAreaRepairs::default();
    for area_id in 0..area_count as usize {
        let offset = 4 + area_id * 44;
        let (mut area_width, mut area_height) = source_area_sizes[area_id];
        if area_width <= 0 || area_height <= 0 {
            if used[area_id] {
                let (x, inferred_width) = inferred_horizontal_bounds(
                    seam_columns[area_id].as_deref(),
                    min_x[area_id],
                    max_x[area_id],
                    grid_size,
                )?;
                let y = checked_grid_coordinate(min_y[area_id], grid_size, "地块 y")?;
                let inferred_height = checked_grid_span(
                    max_y[area_id].saturating_sub(min_y[area_id]),
                    grid_size,
                    "地块高度",
                )?;
                replace_i32_le(&mut area, offset, x)?;
                replace_i32_le(&mut area, offset + 4, y)?;
                replace_i32_le(&mut area, offset + 8, inferred_width)?;
                replace_i32_le(&mut area, offset + 12, inferred_height)?;
                area_width = inferred_width;
                area_height = inferred_height;
                area_repairs.reconstructed_mapped_bounds += 1;
            } else {
                let fallback = i32::from(grid_size);
                if area_width <= 0 {
                    replace_i32_le(&mut area, offset + 8, fallback)?;
                    area_width = fallback;
                }
                if area_height <= 0 {
                    replace_i32_le(&mut area, offset + 12, fallback)?;
                    area_height = fallback;
                }
                area_repairs.defaulted_unmapped_bounds += 1;
            }
        }
        let terrain = read_i32_le(&area, offset + 40).ok_or_else(|| invalid("area 数据被截断"))?;
        if !matches!(terrain, 0 | 1) {
            replace_i32_le(&mut area, offset + 40, 0)?;
            *area_repairs
                .normalized_terrain_values
                .entry(terrain)
                .or_default() += 1;
        }
        area_sizes.push((
            u32::try_from(area_width)
                .map_err(|_| invalid(format!("地图 {map_id} 地块 {area_id} 宽度无效")))?,
            u32::try_from(area_height)
                .map_err(|_| invalid(format!("地图 {map_id} 地块 {area_id} 高度无效")))?,
        ));
    }
    let wrap_x = infer_native_horizontal_wrap(
        &area,
        area_count,
        width,
        grid_size,
        &used,
        &seam_columns,
    );
    Ok(SourceGeometry {
        area_count,
        grid_size,
        width,
        height,
        wrap_x,
        unmapped_area_ids,
        area_sizes,
        normalized_area: area,
        area_repairs,
    })
}

fn infer_native_horizontal_wrap(
    area: &[u8],
    area_count: u32,
    map_width: u32,
    grid_size: u8,
    used: &[bool],
    seam_columns: &[Option<Vec<bool>>],
) -> Option<bool> {
    (0..area_count as usize)
        .any(|area_id| {
            if !used.get(area_id).copied().unwrap_or(false) {
                return false;
            }
            let offset = 4 + area_id * 44;
            let Some(x) = read_i32_le(area, offset) else {
                return false;
            };
            let Some(area_width) = read_i32_le(area, offset + 8) else {
                return false;
            };
            let Ok(x_unsigned) = u32::try_from(x) else {
                return false;
            };
            let Ok(width_unsigned) = u32::try_from(area_width) else {
                return false;
            };
            let Some(right) = x_unsigned.checked_add(width_unsigned) else {
                return false;
            };
            x_unsigned < map_width
                && width_unsigned <= map_width
                && right > map_width
                && seam_columns
                    .get(area_id)
                    .and_then(Option::as_deref)
                    .and_then(|columns| {
                        compact_circular_horizontal_error(columns, x, area_width, grid_size)
                    }) == Some(0)
        })
        .then_some(true)
}

fn checked_grid_coordinate(value: u32, grid_size: u8, label: &str) -> Result<i32, CommandError> {
    value
        .checked_mul(u32::from(grid_size))
        .and_then(|value| i32::try_from(value).ok())
        .ok_or_else(|| limit(format!("{label}推导结果溢出")))
}

fn checked_grid_span(value: u32, grid_size: u8, label: &str) -> Result<i32, CommandError> {
    if value == 0 {
        return Err(invalid(format!("{label}不能从空占用范围推导")));
    }
    checked_grid_coordinate(value, grid_size, label)
}

fn inferred_horizontal_bounds(
    occupied_columns: Option<&[bool]>,
    min_x: u32,
    max_x: u32,
    grid_size: u8,
) -> Result<(i32, i32), CommandError> {
    let (start, span) = occupied_columns
        .and_then(compact_circular_horizontal_interval)
        .map(|(start, span)| (start as u32, span as u32))
        .unwrap_or((min_x, max_x.saturating_sub(min_x)));
    Ok((
        checked_grid_coordinate(start, grid_size, "地块 x")?,
        checked_grid_span(span, grid_size, "地块宽度")?,
    ))
}

fn compact_circular_horizontal_interval(occupied_columns: &[bool]) -> Option<(usize, usize)> {
    let column_count = occupied_columns.len();
    if column_count == 0 || !occupied_columns[0] || !occupied_columns[column_count - 1] {
        return None;
    }
    let mut cursor = 0usize;
    let mut longest_gap = 0usize;
    let mut interval_start = 0usize;
    while cursor < column_count {
        if occupied_columns[cursor] {
            cursor += 1;
            continue;
        }
        let gap_start = cursor;
        while cursor < column_count && !occupied_columns[cursor] {
            cursor += 1;
        }
        let gap_length = cursor - gap_start;
        if gap_length > longest_gap {
            longest_gap = gap_length;
            interval_start = cursor;
        }
    }
    Some((interval_start, column_count - longest_gap))
}

fn compact_circular_horizontal_error(
    occupied_columns: &[bool],
    x: i32,
    width: i32,
    grid_size: u8,
) -> Option<i64> {
    let column_count = occupied_columns.len();
    if column_count == 0 || !occupied_columns[0] || !occupied_columns[column_count - 1] {
        return None;
    }

    let grid = i64::from(grid_size);
    let mut longest_gap = 0usize;
    let mut best_error = None;
    let mut cursor = 0usize;
    while cursor < column_count {
        if occupied_columns[cursor] {
            cursor += 1;
            continue;
        }
        let gap_start = cursor;
        while cursor < column_count && !occupied_columns[cursor] {
            cursor += 1;
        }
        let gap_length = cursor - gap_start;
        if gap_length < longest_gap {
            continue;
        }
        let interval_start = cursor;
        let interval_end = interval_start + (column_count - gap_length);
        let error = (i64::from(x) - interval_start as i64 * grid).abs()
            + (i64::from(x) + i64::from(width) - interval_end as i64 * grid).abs();
        if gap_length > longest_gap {
            longest_gap = gap_length;
            best_error = Some(error);
        } else {
            best_error = Some(best_error.map_or(error, |current: i64| current.min(error)));
        }
    }

    best_error.or_else(|| {
        let interval_end = column_count as i64 * grid;
        Some(i64::from(x).abs() + (i64::from(x) + i64::from(width) - interval_end).abs())
    })
}
