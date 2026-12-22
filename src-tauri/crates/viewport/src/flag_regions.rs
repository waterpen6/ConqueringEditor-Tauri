use domain::{CanonicalArea, CanonicalMap, CanonicalRect};
use std::{collections::BTreeMap, sync::Mutex};

#[derive(Debug, Default)]
pub(crate) struct Cache(Mutex<BTreeMap<u32, (CanonicalRect, Vec<CanonicalRect>)>>);

impl Clone for Cache {
    fn clone(&self) -> Self {
        
        Self::default()
    }
}

impl Cache {
    pub(crate) fn get(&self, map: &CanonicalMap, area: &CanonicalArea) -> Vec<CanonicalRect> {
        if let Some((bounds, regions)) = self.0.lock().expect("显示区域缓存锁已损坏").get(&area.id) {
            if bounds == &area.bounds { return regions.clone(); }
        }
        let regions = for_area(map, area);
        self.0.lock().expect("显示区域缓存锁已损坏").insert(area.id, (area.bounds, regions.clone()));
        regions
    }

    pub(crate) fn clear(&mut self) {
        self.0.get_mut().expect("显示区域缓存锁已损坏").clear();
    }
}

const MAX_REGIONS: usize = 32;

fn contains(a: &CanonicalRect, b: &CanonicalRect) -> bool {
    a.x <= b.x && a.y <= b.y && a.x + a.width >= b.x + b.width
        && a.y + a.height >= b.y + b.height
}

fn retain(regions: &mut Vec<CanonicalRect>, rect: CanonicalRect) {
    if rect.width <= 0.0 || rect.height <= 0.0 || regions.iter().any(|old| contains(old, &rect)) {
        return;
    }
    regions.retain(|old| !contains(&rect, old));
    if regions.len() < MAX_REGIONS {
        regions.push(rect);
    } else if let Some((index, old)) = regions.iter().enumerate()
        .min_by(|(_, a), (_, b)| (a.width * a.height).total_cmp(&(b.width * b.height)))
    {
        if rect.width * rect.height > old.width * old.height { regions[index] = rect; }
    }
}


pub(crate) fn for_area(map: &CanonicalMap, area: &CanonicalArea) -> Vec<CanonicalRect> {
    let grid = f64::from(map.grid_size);
    let columns = (map.width / u32::from(map.grid_size)) as usize;
    let rows = (map.height / u32::from(map.grid_size)) as usize;
    let left = (area.bounds.x / grid).floor().max(0.0) as usize;
    let top = (area.bounds.y / grid).floor().max(0.0) as usize;
    let right = ((area.bounds.x + area.bounds.width) / grid).ceil().max(0.0).min(columns as f64) as usize;
    let bottom = ((area.bounds.y + area.bounds.height) / grid).ceil().max(0.0).min(rows as f64) as usize;
    if left >= right || top >= bottom { return Vec::new(); }
    let width = right - left;
    let margin = grid.max(8.0);
    let mut heights = vec![0usize; width];
    let mut stack = Vec::<(usize, usize)>::with_capacity(width);
    let mut regions = Vec::new();
    let mut narrow_fallback = None;
    for y in top..bottom {
        for (x, height) in heights.iter_mut().enumerate() {
            *height = if map.area_ids[y * columns + left + x] == area.id as i16 { *height + 1 } else { 0 };
            if *height > 0 && narrow_fallback.is_none() {
                narrow_fallback = Some(CanonicalRect {
                    x: (left + x) as f64 * grid + grid / 4.0, y: y as f64 * grid + grid / 4.0,
                    width: grid / 2.0, height: grid / 2.0,
                });
            }
        }
        stack.clear();
        for x in 0..=width {
            let height = if x < width { heights[x] } else { 0 };
            let mut start = x;
            while stack.last().is_some_and(|&(_, old_height)| old_height > height) {
                let (old_start, old_height) = stack.pop().expect("nonempty histogram stack");
                start = old_start;
                retain(&mut regions, CanonicalRect {
                    x: (left + start) as f64 * grid + margin,
                    y: (y + 1 - old_height) as f64 * grid + margin,
                    width: (x - start) as f64 * grid - margin * 2.0,
                    height: old_height as f64 * grid - margin * 2.0,
                });
            }
            if height > 0 && stack.last().is_none_or(|&(_, old_height)| old_height < height) {
                stack.push((start, height));
            }
        }
    }
    if regions.is_empty() {
        if let Some(rect) = narrow_fallback { regions.push(rect); }
    }
    regions
}
