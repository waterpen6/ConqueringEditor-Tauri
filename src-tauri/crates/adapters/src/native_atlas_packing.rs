use domain::CommandError;
use std::collections::BTreeMap;

pub(crate) const NATIVE_ATLAS_SIZE: u32 = 1024;
pub(crate) const NATIVE_ATLAS_PADDING: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NativeAtlasPackItem {
    pub key: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NativeAtlasPackedItem {
    pub key: u32,
    pub page: u8,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

pub(crate) type NativeAtlasZonePages = BTreeMap<(u32, u8), Vec<NativeAtlasPackedItem>>;



pub(crate) fn pack_native_atlas_zones(
    zones: &BTreeMap<u32, Vec<NativeAtlasPackItem>>,
    maximum_zone: u32,
) -> Result<(NativeAtlasZonePages, usize, bool), CommandError> {
    let mut pages = BTreeMap::<_, Vec<_>>::new();
    let mut tight_count = 0;
    let mut local_complete = true;
    for (&zone, items) in zones {
        if zone == 0 || zone > maximum_zone {
            local_complete = false;
            break;
        }
        let packed = pack_native_atlas_pages(items, 2, 1).or_else(|_| {
            tight_count += 1;
            pack_native_atlas_pages(items, 2, 0)
        });
        match packed {
            Ok(packed) => {
                for placement in packed {
                    pages.entry((zone, placement.page)).or_default().push(placement);
                }
            }
            Err(_) => { local_complete = false; break; }
        }
    }
    if local_complete { return Ok((pages, tight_count, false)); }
    let all_items = zones.values().flatten().copied().collect::<Vec<_>>();
    let maximum_pages = maximum_zone.saturating_mul(2).min(u32::from(u8::MAX)) as u8;
    tight_count = 0;
    let packed = pack_native_atlas_pages(&all_items, maximum_pages, 1).or_else(|_| {
        tight_count = 1;
        pack_native_atlas_pages(&all_items, maximum_pages, 0)
    });
    pages.clear();
    if let Ok(packed) = packed {
        for mut placement in packed {
            let zone = (u32::from(placement.page) - 1) / 2 + 1;
            placement.page = (placement.page - 1) % 2 + 1;
            pages.entry((zone, placement.page)).or_default().push(placement);
        }
    } else {
        
        let mut ordered = all_items;
        ordered.sort_by_key(|item| (std::cmp::Reverse(u64::from(item.width) * u64::from(item.height)), item.key));
        let mut page_offset = 0u32;
        tight_count = 0;
        for batch in ordered.chunks(128) {
            let remaining = maximum_zone.saturating_mul(2).saturating_sub(page_offset);
            let maximum = remaining.min(u32::from(u8::MAX)) as u8;
            let packed = pack_native_atlas_pages(batch, maximum, 1).or_else(|_| {
                tight_count += 1;
                pack_native_atlas_pages(batch, maximum, 0)
            })?;
            let used = packed.iter().map(|item| u32::from(item.page)).max().unwrap_or(0);
            for mut placement in packed {
                let absolute = page_offset + u32::from(placement.page) - 1;
                let zone = absolute / 2 + 1;
                placement.page = (absolute % 2 + 1) as u8;
                pages.entry((zone, placement.page)).or_default().push(placement);
            }
            page_offset += used;
        }
    }
    Ok((pages, tight_count, true))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FreeRect {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

pub(crate) fn pack_native_atlas_pages(
    items: &[NativeAtlasPackItem],
    maximum_pages: u8,
    padding: u32,
) -> Result<Vec<NativeAtlasPackedItem>, CommandError> {
    if items.is_empty() || maximum_pages == 0 || padding > 16 {
        return Err(invalid("图集重排必须包含地块且页面上限不能为零"));
    }
    let mut last_error = None;
    for strategy in 0..4 {
        let mut ordered = items.to_vec();
        ordered.sort_by(|left, right| match strategy {
            0 => right
                .width
                .max(right.height)
                .cmp(&left.width.max(left.height))
                .then_with(|| area(right).cmp(&area(left)))
                .then_with(|| left.key.cmp(&right.key)),
            1 => area(right)
                .cmp(&area(left))
                .then_with(|| right.height.cmp(&left.height))
                .then_with(|| left.key.cmp(&right.key)),
            2 => right
                .height
                .cmp(&left.height)
                .then_with(|| right.width.cmp(&left.width))
                .then_with(|| left.key.cmp(&right.key)),
            _ => right
                .width
                .cmp(&left.width)
                .then_with(|| right.height.cmp(&left.height))
                .then_with(|| left.key.cmp(&right.key)),
        });
        match pack_ordered(ordered, maximum_pages, padding) {
            Ok(placements) => return Ok(placements),
            Err(error) => last_error = Some(error),
        }
    }
    Err(last_error.unwrap_or_else(|| invalid("图集重排没有可用排序策略")))
}

fn area(item: &NativeAtlasPackItem) -> u64 {
    u64::from(item.width) * u64::from(item.height)
}

fn pack_ordered(
    ordered: Vec<NativeAtlasPackItem>,
    maximum_pages: u8,
    padding: u32,
) -> Result<Vec<NativeAtlasPackedItem>, CommandError> {
    let mut pages: Vec<Vec<FreeRect>> = Vec::new();
    let mut placements = Vec::with_capacity(ordered.len());
    for item in ordered {
        let padded_width = item
            .width
            .checked_add(padding * 2)
            .ok_or_else(|| limit("图集宽度计算溢出"))?;
        let padded_height = item
            .height
            .checked_add(padding * 2)
            .ok_or_else(|| limit("图集高度计算溢出"))?;
        if padded_width > NATIVE_ATLAS_SIZE || padded_height > NATIVE_ATLAS_SIZE {
            return Err(invalid(format!(
                "地块 {} 的 {}x{} 像素无法放入 1024 图集",
                item.key, item.width, item.height
            )));
        }
        let mut target = best_target(&pages, padded_width, padded_height);
        if target.is_none() && pages.len() < usize::from(maximum_pages) {
            pages.push(vec![FreeRect {
                x: 0,
                y: 0,
                width: NATIVE_ATLAS_SIZE,
                height: NATIVE_ATLAS_SIZE,
            }]);
            target = best_target(&pages, padded_width, padded_height);
        }
        let (page_index, _, rect) = target.ok_or_else(|| {
            invalid(format!(
                "地块 {} 无法在 {maximum_pages} 张 1024 图集内无损排布",
                item.key
            ))
        })?;
        let used = FreeRect {
            x: rect.x,
            y: rect.y,
            width: padded_width,
            height: padded_height,
        };
        placements.push(NativeAtlasPackedItem {
            key: item.key,
            page: u8::try_from(page_index + 1).map_err(|_| limit("图集页号超出 u8"))?,
            x: used.x + padding,
            y: used.y + padding,
            width: item.width,
            height: item.height,
        });
        let next_free = prune_rectangles(split_free_rectangles(&pages[page_index], used));
        pages[page_index] = next_free;
    }
    placements.sort_by_key(|placement| placement.key);
    Ok(placements)
}

fn best_target(
    pages: &[Vec<FreeRect>],
    width: u32,
    height: u32,
) -> Option<(usize, usize, FreeRect)> {
    pages
        .iter()
        .enumerate()
        .flat_map(|(page_index, free)| {
            free.iter()
                .enumerate()
                .map(move |(rect_index, rect)| (page_index, rect_index, *rect))
        })
        .filter(|(_, _, rect)| width <= rect.width && height <= rect.height)
        .min_by_key(|(page_index, _, rect)| {
            let short_side = (rect.width - width).min(rect.height - height);
            let remaining = u64::from(rect.width) * u64::from(rect.height)
                - u64::from(width) * u64::from(height);
            (u64::from(short_side), remaining, *page_index, rect.y, rect.x)
        })
}

fn split_free_rectangles(free: &[FreeRect], used: FreeRect) -> Vec<FreeRect> {
    let mut next = Vec::new();
    for rect in free {
        if !rectangles_intersect(*rect, used) {
            next.push(*rect);
            continue;
        }
        if used.x > rect.x {
            next.push(FreeRect {
                x: rect.x,
                y: rect.y,
                width: used.x - rect.x,
                height: rect.height,
            });
        }
        if used.x + used.width < rect.x + rect.width {
            next.push(FreeRect {
                x: used.x + used.width,
                y: rect.y,
                width: rect.x + rect.width - used.x - used.width,
                height: rect.height,
            });
        }
        if used.y > rect.y {
            next.push(FreeRect {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: used.y - rect.y,
            });
        }
        if used.y + used.height < rect.y + rect.height {
            next.push(FreeRect {
                x: rect.x,
                y: used.y + used.height,
                width: rect.width,
                height: rect.y + rect.height - used.y - used.height,
            });
        }
    }
    next.into_iter()
        .filter(|rect| rect.width > 0 && rect.height > 0)
        .collect()
}

fn prune_rectangles(rectangles: Vec<FreeRect>) -> Vec<FreeRect> {
    rectangles
        .iter()
        .enumerate()
        .filter(|(index, candidate)| {
            !rectangles.iter().enumerate().any(|(other_index, other)| {
                index != &other_index && rectangle_contains(*other, **candidate)
            })
        })
        .map(|(_, rect)| *rect)
        .collect()
}

fn rectangles_intersect(left: FreeRect, right: FreeRect) -> bool {
    left.x < right.x + right.width
        && left.x + left.width > right.x
        && left.y < right.y + right.height
        && left.y + left.height > right.y
}

fn rectangle_contains(outer: FreeRect, inner: FreeRect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.x + inner.width <= outer.x + outer.width
        && inner.y + inner.height <= outer.y + outer.height
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_NATIVE_ATLAS_CAPACITY", message, false)
}

fn limit(message: impl Into<String>) -> CommandError {
    CommandError::new("NATIVE_ATLAS_LIMIT_EXCEEDED", message, false)
}
