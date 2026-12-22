use super::Input;
use std::collections::{BinaryHeap, HashMap, VecDeque};

fn hash(mut value: u32) -> u32 {
    value = (value ^ (value >> 16)).wrapping_mul(0x7feb352d);
    value = (value ^ (value >> 15)).wrapping_mul(0x846ca68b);
    value ^ (value >> 16)
}



fn subdivision_noise(x: usize, y: usize, width: usize, scale: f64, region: i16, wrap: bool) -> f64 {
    let columns = (width as f64 / scale).ceil().max(1.0) as i32;
    let fx = x as f64 * columns as f64 / width as f64;
    let fy = y as f64 / scale;
    let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
    let ease = |t: f64| t * t * (3.0 - 2.0 * t);
    let (tx, ty) = (ease(fx - ix as f64), ease(fy - iy as f64));
    let sample = |x: i32, y: i32| {
        let x = if wrap { x.rem_euclid(columns) } else { x };
        (hash((x as u32).wrapping_mul(0x9e3779b1)
            ^ (y as u32).wrapping_mul(0x85ebca77) ^ (region as u32).wrapping_mul(0x27d4eb2d)) & 65535) as f64 / 65535.0
    };
    let top = sample(ix, iy) * (1.0 - tx) + sample(ix + 1, iy) * tx;
    let bottom = sample(ix, iy + 1) * (1.0 - tx) + sample(ix + 1, iy + 1) * tx;
    top * (1.0 - ty) + bottom * ty
}

#[derive(Clone, Copy)]
struct Allocation {
    size: usize,
    count: usize,
    region: usize,
}
impl PartialEq for Allocation {
    fn eq(&self, o: &Self) -> bool {
        self.region == o.region && self.count == o.count
    }
}
impl Eq for Allocation {}
impl PartialOrd for Allocation {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Allocation {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        (self.size * (o.count + 1))
            .cmp(&(o.size * (self.count + 1)))
            .then(self.size.cmp(&o.size))
            .then(o.region.cmp(&self.region))
    }
}

fn allocate(cells: &[Vec<usize>], terrain: &[u8], kind: u8, target: usize, counts: &mut [usize]) {
    let mut heap = BinaryHeap::new();
    let mut current = 0;
    for (id, c) in cells.iter().enumerate() {
        if terrain[id] != kind {
            continue;
        }
        current += 1;
        if c.len() >= 18 {
            heap.push(Allocation {
                size: c.len(),
                count: 1,
                region: id,
            });
        }
    }
    while current < target {
        let Some(mut next) = heap.pop() else {
            break;
        };
        next.count += 1;
        counts[next.region] = next.count;
        current += 1;
        if next.count < next.size / 9 {
            heap.push(next);
        }
    }
}

fn seeds(
    cells: &[usize],
    groups: &[i16],
    region: i16,
    count: usize,
    w: usize,
    h: usize,
) -> Vec<usize> {
    let spacing = (cells.len() as f64 / count as f64).sqrt() * 0.65;
    let mut buckets: HashMap<(i32, i32), usize> = HashMap::new();
    let columns = (w as f64 / spacing).ceil() as usize + 1;
    let mut dense = (count > 256)
        .then(|| vec![usize::MAX; columns * ((h as f64 / spacing).ceil() as usize + 1)]);
    let mut candidates: Vec<(usize, bool, u32)> = Vec::new();
    let mut order = Vec::new();
    for &cell in cells {
        let (x, y) = (cell % w, cell / w);
        let core = x > 0
            && x + 1 < w
            && y > 0
            && y + 1 < h
            && [-1isize, 0, 1].iter().all(|&dy| {
                [-1isize, 0, 1]
                    .iter()
                    .all(|&dx| groups[(cell as isize + dy * w as isize + dx) as usize] == region)
            });
        let key = (
            (x as f64 / spacing).floor() as i32,
            (y as f64 / spacing).floor() as i32,
        );
        let priority = hash(cell as u32 ^ (region as u32).wrapping_mul(0x9e3779b1));
        let slot = key.1 as usize * columns + key.0 as usize;
        let existing = if let Some(dense) = &dense {
            dense[slot]
        } else {
            buckets.get(&key).copied().unwrap_or(usize::MAX)
        };
        if existing != usize::MAX {
            let v = &mut candidates[existing];
            if core > v.1 || core == v.1 && priority < v.2 {
                *v = (cell, core, priority);
            }
        } else {
            order.push(key);
            if let Some(dense) = &mut dense {
                dense[slot] = candidates.len();
            } else {
                buckets.insert(key, candidates.len());
            }
            candidates.push((cell, core, priority));
        }
    }
    if count > 256 {
        return super::seeds::select(&candidates, &order, spacing, cells, count, w);
    }
    let mut chosen = vec![false; candidates.len()];
    let mut distances = vec![f64::INFINITY; candidates.len()];
    let mut result = Vec::new();
    let mut next = candidates
        .iter()
        .enumerate()
        .max_by_key(|(_, v)| (v.1, std::cmp::Reverse(v.2)))
        .map(|(i, _)| i);
    while result.len() < count {
        let Some(selected) = next else {
            break;
        };
        chosen[selected] = true;
        let cell = candidates[selected].0;
        result.push(cell);
        let (x, y) = (cell % w, cell / w);
        let mut best = f64::NEG_INFINITY;
        next = None;
        for (i, &(c, core, priority)) in candidates.iter().enumerate() {
            if chosen[i] {
                continue;
            }
            let dx = c % w as usize;
            let dy = c / w;
            let distance = (dx as f64 - x as f64).powi(2) + (dy as f64 - y as f64).powi(2);
            distances[i] = distances[i].min(distance);
            if distances[i] < 9.0 {
                continue;
            }
            let score = distances[i]
                * (0.94 + (priority & 65535) as f64 / 65535.0 * 0.12)
                * if core { 1.0 } else { 0.1 };
            if score > best {
                best = score;
                next = Some(i);
            }
        }
    }
    if result.len() < count {
        for &cell in cells {
            if result.len() == count {
                break;
            }
            if !result.contains(&cell) {
                result.push(cell);
            }
        }
    }
    result
}

fn grow(
    image: &Input,
    cells: &[usize],
    region: i16,
    seeds: &[usize],
    first: usize,
    wrap: bool,
    ids: &mut [i16],
    distance: &mut [i32],
    owners: &mut [i16],
    buckets: &mut [VecDeque<usize>],
) {
    const BUCKETS: usize = 64;
    let mut queued = 0;
    for &c in cells {
        ids[c] = -1;
        distance[c] = i32::MAX;
        owners[c] = -1;
    }
    let (w, h) = (image.width, image.height);
    let noise_scale = ((cells.len() as f64 / seeds.len() as f64).sqrt() * 0.3).clamp(2.0, 48.0);
    let seed_coordinates: Vec<_> = seeds
        .iter()
        .map(|&c| ((c % w) as f64, (c / w) as f64))
        .collect();
    for (i, &c) in seeds.iter().enumerate() {
        distance[c] = 0;
        owners[c] = (first + i) as i16;
        buckets[0].push_back(c);
        queued += 1;
    }
    for (i, &cell) in seeds.iter().enumerate() {
        let (x, y) = (cell % w, cell / w);
        if x == 0 || x + 1 == w || y == 0 || y + 1 == h {
            continue;
        }
        let core: Vec<_> = [-1isize, 0, 1]
            .iter()
            .flat_map(|&dy| {
                [-1isize, 0, 1]
                    .iter()
                    .map(move |&dx| (cell as isize + dy * w as isize + dx) as usize)
            })
            .collect();
        if core
            .iter()
            .any(|&c| image.ids[c] != region || owners[c] >= 0 && owners[c] != (first + i) as i16)
        {
            continue;
        }
        for c in core {
            if owners[c] >= 0 {
                continue;
            }
            distance[c] = 0;
            owners[c] = (first + i) as i16;
            buckets[0].push_back(c);
            queued += 1;
        }
    }
    let mut current = 0i32;
    while queued > 0 {
        let Some(cell) = buckets[current as usize % BUCKETS].pop_front() else {
            current += 1;
            continue;
        };
        queued -= 1;
        if ids[cell] >= 0 || distance[cell] != current {
            continue;
        }
        let owner = owners[cell];
        ids[cell] = owner;
        let (sx, sy) = seed_coordinates[owner as usize - first];
        let (x, y) = (cell % w, cell / w);
        let radius = |x: usize, y: usize| {
            let dx = (x as f64 - sx).abs();
            let dx = if wrap { dx.min(w as f64 - dx) } else { dx };
            (dx * dx + (y as f64 - sy).powi(2)).sqrt()
        };
        let from = radius(x, y);
        let left = if x > 0 { x - 1 } else { w - 1 };
        let right = if x + 1 < w { x + 1 } else { 0 };
        for (n, nx, ny) in [
            (
                if x > 0 || wrap {
                    y * w + left
                } else {
                    usize::MAX
                },
                left,
                y,
            ),
            (
                if x + 1 < w || wrap {
                    y * w + right
                } else {
                    usize::MAX
                },
                right,
                y,
            ),
            (
                if y > 0 { cell - w } else { usize::MAX },
                x,
                y.saturating_sub(1),
            ),
            (if y + 1 < h { cell + w } else { usize::MAX }, x, y + 1),
        ] {
            if n == usize::MAX || image.ids[n] != region || ids[n] >= 0 {
                continue;
            }
            let cost = 24
                + (20.0 * subdivision_noise(nx, ny, w, noise_scale, region, wrap)).round() as i32
                + (16.0 * (radius(nx, ny) - from) + 0.5).floor() as i32;
            let d = current + cost;
            if d > distance[n] || d == distance[n] && owners[n] >= 0 && owner >= owners[n] {
                continue;
            }
            distance[n] = d;
            owners[n] = owner;
            buckets[d as usize % BUCKETS].push_back(n);
            queued += 1;
        }
    }
    
    
    
    let mut component = Vec::new();
    for &start in cells {
        if ids[start] >= 0 { continue; }
        let (x, y) = (start % w, start / w);
        let seed = seeds.iter().enumerate().min_by_key(|&(i, &cell)| {
            let dx = x.abs_diff(cell % w);
            let dx = if wrap { dx.min(w - dx) } else { dx };
            (dx * dx + y.abs_diff(cell / w).pow(2), i)
        }).map(|(i, _)| i).expect("source region has a subdivision seed");
        let owner = (first + seed) as i16;
        component.clear(); component.push(start); ids[start] = owner;
        let mut head = 0;
        while head < component.len() {
            let cell = component[head]; head += 1; let x = cell % w;
            for n in [
                if x > 0 { cell - 1 } else if wrap { cell + w - 1 } else { usize::MAX },
                if x + 1 < w { cell + 1 } else if wrap { cell + 1 - w } else { usize::MAX },
                if cell >= w { cell - w } else { usize::MAX },
                if cell + w < ids.len() { cell + w } else { usize::MAX },
            ] {
                if n != usize::MAX && image.ids[n] == region && ids[n] < 0 {
                    ids[n] = owner; component.push(n);
                }
            }
        }
    }
}

pub fn terrain_regions(image: &mut Input, wrap: bool) -> Result<(), String> {
    let (w, h) = (image.width, image.height);
    let mut ids = vec![-1i16; image.ids.len()];
    let mut fills = Vec::new();
    let mut terrain = Vec::new();
    let mut queue = Vec::new();
    for first in 0..ids.len() {
        if image.ids[first] < 0 || ids[first] >= 0 {
            continue;
        }
        if fills.len() >= 32768 {
            return Err("Terrain regions exceed native area capacity".into());
        }
        let original = image.ids[first] as usize;
        let kind = image.terrain[original];
        let id = fills.len() as i16;
        fills.push(image.area_fills[original]);
        terrain.push(kind);
        queue.clear();
        queue.push(first);
        ids[first] = id;
        let mut head = 0;
        while head < queue.len() {
            let cell = queue[head];
            head += 1;
            let (x, y) = (cell % w, cell / w);
            for n in [
                if x > 0 {
                    cell - 1
                } else if wrap {
                    cell + w - 1
                } else {
                    usize::MAX
                },
                if x + 1 < w {
                    cell + 1
                } else if wrap {
                    cell + 1 - w
                } else {
                    usize::MAX
                },
                if y > 0 { cell - w } else { usize::MAX },
                if y + 1 < h { cell + w } else { usize::MAX },
            ] {
                if n == usize::MAX
                    || ids[n] >= 0
                    || image.ids[n] < 0
                    || image.terrain[image.ids[n] as usize] != kind
                {
                    continue;
                }
                ids[n] = id;
                queue.push(n);
            }
        }
    }
    for (cell, &id) in ids.iter().enumerate() {
        if (id < 0) != (image.ids[cell] < 0)
            || id >= 0 && terrain[id as usize] != image.terrain[image.ids[cell] as usize]
        {
            return Err("Terrain grouping changed source terrain".into());
        }
    }
    image.ids = ids;
    image.area_fills = fills;
    image.terrain = terrain;
    image.region_by_area = (0..image.area_fills.len()).collect();
    Ok(())
}

pub fn subdivide(
    image: &mut Input,
    target: usize,
    ratio: f64,
    wrap: bool,
) -> Result<Vec<usize>, String> {
    let profile = std::env::var_os("WC2_PREVIEW_TIMING").is_some();
    let mut seed_time = std::time::Duration::ZERO;
    let mut grow_time = std::time::Duration::ZERO;
    let mut cells = vec![Vec::new(); image.area_fills.len()];
    for (c, &id) in image.ids.iter().enumerate() {
        if id >= 0 {
            cells[id as usize].push(c);
        }
    }
    let mut minimum = [0usize; 2];
    let mut capacity = [0usize; 2];
    for (i, c) in cells.iter().enumerate() {
        let t = image.terrain[i] as usize;
        minimum[t] += 1;
        capacity[t] += (c.len() / 9).max(1);
    }
    let target = target.max(cells.len()).min(capacity[0] + capacity[1]);
    if target > 32768 {
        return Err("Source regions exceed native area capacity".into());
    }
    let land = ((target as f64 * ratio / 100.0 + 0.5).floor() as usize).clamp(
        minimum[1].max(target.saturating_sub(capacity[0])),
        capacity[1].min(target - minimum[0]),
    );
    let mut counts = vec![1; cells.len()];
    allocate(&cells, &image.terrain, 1, land, &mut counts);
    allocate(&cells, &image.terrain, 0, target - land, &mut counts);
    let mut ids = vec![-1i16; image.ids.len()];
    let mut distance = vec![i32::MAX; ids.len()];
    let mut owners = vec![-1i16; ids.len()];
    let mut sources = Vec::new();
    let mut fills = Vec::new();
    let mut terrain = Vec::new();
    let mut buckets: Vec<VecDeque<usize>> = (0..64).map(|_| VecDeque::new()).collect();
    for (region, c) in cells.iter().enumerate() {
        let first = sources.len();
        let count = counts[region];
        for _ in 0..count {
            sources.push(region);
            fills.push(image.area_fills[region]);
            terrain.push(image.terrain[region]);
        }
        if count == 1 {
            for &cell in c {
                ids[cell] = first as i16;
            }
            continue;
        }
        let started = std::time::Instant::now();
        let selected = seeds(
            c,
            &image.ids,
            region as i16,
            count,
            image.width,
            image.height,
        );
        seed_time += started.elapsed();
        let started = std::time::Instant::now();
        grow(
            image,
            c,
            region as i16,
            &selected,
            first,
            wrap,
            &mut ids,
            &mut distance,
            &mut owners,
            &mut buckets,
        );
        grow_time += started.elapsed();
    }
    if profile {
        eprintln!(
            "partition seeds {} grow {}",
            seed_time.as_millis(),
            grow_time.as_millis()
        );
    }
    
    for (cell, &id) in ids.iter().enumerate() {
        if image.ids[cell] < 0 {
            if id >= 0 {
                return Err("Generated area crosses source transparency".into());
            }
        } else if id < 0 || sources[id as usize] != image.ids[cell] as usize {
            return Err("Generated area crosses a source region".into());
        }
    }
    image.ids = ids;
    image.area_fills = fills;
    image.terrain = terrain;
    image.region_by_area = sources.clone();
    Ok(sources)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subdivision_retains_disconnected_faces_of_a_source_region() {
        let mut ids = vec![-1; 60];
        for y in 1..4 { for x in 1..4 { ids[y * 10 + x] = 0; } }
        ids[48] = 0;
        let cells: Vec<_> = ids.iter().enumerate().filter_map(|(i,&id)| (id == 0).then_some(i)).collect();
        let image = Input { width: 10, height: 6, scale: 8.0, scale_y: 8.0, rgba: vec![255;240],
            ids: ids.clone(), pixel_fills: vec![], fills: vec![[255.0;3]], area_fills: vec![0],
            terrain: vec![1], region_by_area: vec![0] };
        let mut result = vec![-1;60]; let mut distance = vec![i32::MAX;60]; let mut owners = vec![-1;60];
        let mut buckets = (0..64).map(|_| VecDeque::new()).collect::<Vec<_>>();
        grow(&image,&cells,0,&[11,33],0,false,&mut result,&mut distance,&mut owners,&mut buckets);
        assert_eq!(result[48],1);
        for (at,&original) in ids.iter().enumerate() {
            assert_eq!(result[at]>=0,original>=0,"source coverage changed at {at}");
            assert!(result[at]<=1);
        }
    }
}
