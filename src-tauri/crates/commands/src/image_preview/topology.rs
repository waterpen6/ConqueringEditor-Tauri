use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Read, Write};

const NONE: usize = usize::MAX;

fn neighbors(cell: usize, w: usize, h: usize, wrap: bool) -> [usize; 4] {
    let (x, y) = (cell % w, cell / w);
    [
        if x > 0 { cell - 1 } else if wrap && w > 1 { cell + w - 1 } else { NONE },
        if x + 1 < w { cell + 1 } else if wrap && w > 1 { cell + 1 - w } else { NONE },
        if y > 0 { cell - w } else { NONE },
        if y + 1 < h { cell + w } else { NONE },
    ]
}

fn hash(x: usize, y: usize, seed: u32, salt: u32) -> u32 {
    let mut v = (x as u32).wrapping_add(1).wrapping_mul(0x9e3779b1)
        ^ (y as u32).wrapping_add(1).wrapping_mul(0x85ebca77) ^ seed ^ salt;
    v = (v ^ (v >> 16)).wrapping_mul(0x7feb352d);
    v = (v ^ (v >> 15)).wrapping_mul(0x846ca68b);
    v ^ (v >> 16)
}

fn edge_cost(x: usize, y: usize, vertical: bool, scale: usize, seed: u32) -> i32 {
    let salt = if vertical { 0x6d2b79f5 } else { 0x1b873593 };
    (3 + hash(x / scale, y / scale, seed, salt) % 3 + (hash(x, y, seed, salt ^ 0x27d4eb2d) & 1)) as i32
}

fn js_uint(value: f64) -> u32 { value.trunc().rem_euclid(4294967296.0) as u32 }

fn seeds(cells: &[usize], count: usize, width: usize, organic: bool, seed: f64) -> Vec<usize> {
    if count >= cells.len() { return cells.to_vec(); }
    let size = ((cells.len() as f64 / count as f64).sqrt() * if organic { 0.82 } else { 1.0 }).max(1.0);
    let columns = (width as f64 / size).ceil() as usize;
    let mut state = js_uint(if seed.trunc() == 0.0 { 1.0 } else { seed });
    let mut random = || { state = state.wrapping_mul(1664525).wrapping_add(1013904223); state as f64 / 4294967296.0 };
    let mut buckets: HashMap<usize, (usize, f64, f64, f64)> = HashMap::new();
    for &cell in cells {
        let (x, y) = ((cell % width) as f64, (cell / width) as f64);
        let (column, row) = ((x / size).floor() as usize, (y / size).floor() as usize);
        let key = row * columns + column;
        if let Some(v) = buckets.get_mut(&key) {
            let distance = (x - v.2).powi(2) + (y - v.3).powi(2);
            if distance < v.1 { v.0 = cell; v.1 = distance; }
        } else {
            let jx = if organic { (random() - 0.5) * 0.5 } else if row % 2 == 1 { 0.25 } else { 0.0 };
            let jy = if organic { (random() - 0.5) * 0.5 } else { 0.0 };
            let (cx, cy) = ((column as f64 + 0.5 + jx) * size, (row as f64 + 0.5 + jy) * size);
            buckets.insert(key, (cell, (x - cx).powi(2) + (y - cy).powi(2), cx, cy));
        }
    }
    let mut ordered: Vec<_> = buckets.into_iter().collect();
    ordered.sort_unstable_by_key(|v| v.0);
    let candidates: Vec<_> = ordered.into_iter().map(|v| v.1.0).collect();
    if candidates.len() >= count {
        return (0..count).map(|i| candidates[((i as f64 + 0.5) * candidates.len() as f64 / count as f64).floor() as usize]).collect();
    }
    let mut result = candidates;
    let mut used: HashSet<_> = result.iter().copied().collect();
    let remaining = count - result.len();
    let step = cells.len() as f64 / remaining as f64;
    for i in 0..remaining {
        let jitter = if organic { (random() - 0.5) * 0.4 } else { 0.0 };
        let mut cursor = (((i as f64 + 0.5 + jitter) * step).floor() as usize).min(cells.len() - 1);
        while used.contains(&cells[cursor]) { cursor = (cursor + 1) % cells.len(); }
        used.insert(cells[cursor]); result.push(cells[cursor]);
    }
    result
}

fn grow(cells: &[usize], seeds: &[usize], width: usize, height: usize, wrap: bool, organic: bool,
        seed: f64, offset: i32, membership: &[u8], groups: &mut [i32], distance: &mut [i32]) {
    if !organic {
        let mut queue = Vec::with_capacity(cells.len());
        for (i, &cell) in seeds.iter().enumerate() { groups[cell] = offset + i as i32; queue.push(cell); }
        let mut head = 0;
        while head < queue.len() {
            let cell = queue[head]; head += 1;
            for n in neighbors(cell, width, height, wrap) {
                if n != NONE && membership[n] == 1 && groups[n] < 0 {
                    groups[n] = groups[cell]; queue.push(n);
                }
            }
        }
        return;
    }
    for &cell in cells { distance[cell] = -1; }
    let mut buckets: [Vec<usize>; 7] = std::array::from_fn(|_| Vec::new());
    for (i, &cell) in seeds.iter().enumerate().rev() {
        distance[cell] = 0; groups[cell] = offset + i as i32; buckets[0].push(cell);
    }
    let scale = (((cells.len() as f64 / seeds.len() as f64).sqrt() * 0.14 + 0.5).floor() as usize).clamp(2, 16);
    let seed = js_uint(seed);
    let costs = (cells.len() >= 250_000).then(|| {
        let mut horizontal = vec![0u8; groups.len()];
        let mut vertical = vec![0u8; groups.len()];
        for by in (0..height).step_by(scale) {
            for bx in (0..width).step_by(scale) {
                let hc = 3 + hash(bx / scale, by / scale, seed, 0x1b873593) % 3;
                let vc = 3 + hash(bx / scale, by / scale, seed, 0x6d2b79f5) % 3;
                for y in by..(by + scale).min(height) {
                    for x in bx..(bx + scale).min(width) {
                        let cell = y * width + x;
                        if membership[cell] == 1 {
                            horizontal[cell] = (hc + (hash(x, y, seed, 0x1b873593 ^ 0x27d4eb2d) & 1)) as u8;
                            vertical[cell] = (vc + (hash(x, y, seed, 0x6d2b79f5 ^ 0x27d4eb2d) & 1)) as u8;
                        }
                    }
                }
            }
        }
        (horizontal, vertical)
    });
    let mut pending = seeds.len();
    let mut current = 0i32;
    while pending > 0 {
        let Some(cell) = buckets[current as usize % 7].pop() else { current += 1; continue; };
        pending -= 1;
        if distance[cell] != current { continue; }
        let owner = groups[cell];
        let (x, y) = (cell % width, cell / width);
        for (direction, n) in neighbors(cell, width, height, wrap).into_iter().enumerate() {
            if n == NONE || membership[n] != 1 { continue; }
            let old = distance[n];
            if old >= 0 && old <= current + 3 { continue; }
            let ex = if direction == 0 { if x > 0 { x - 1 } else { width - 1 } }
                else if direction == 1 && x + 1 == width { width - 1 } else { x };
            let ey = if direction == 2 { y - 1 } else { y };
            let cost = if let Some((horizontal, vertical)) = &costs {
                if direction >= 2 { vertical[ey * width + ex] as i32 } else { horizontal[ey * width + ex] as i32 }
            } else { edge_cost(ex, ey, direction >= 2, scale, seed) };
            let next = current + cost;
            if old >= 0 && old <= next { continue; }
            distance[n] = next; groups[n] = owner;
            buckets[next as usize % 7].push(n); pending += 1;
        }
    }
}

fn merge_small(cells: &[usize], groups: &mut [i32], offset: i32, count: usize, width: usize, height: usize, wrap: bool) -> usize {
    if count <= 1 { return count; }
    let minimum = ((cells.len() as f64 / count as f64 * 0.08).ceil() as usize).clamp(16, 128);
    let mut sizes = vec![0; count];
    let mut cores = vec![false; count];
    let mut parents: Vec<_> = (0..count).collect();
    let mut contacts: Vec<BTreeMap<usize, usize>> = (0..count).map(|_| BTreeMap::new()).collect();
    for &cell in cells {
        let group = (groups[cell] - offset) as usize;
        sizes[group] += 1;
        let mut matching = 0;
        for n in neighbors(cell, width, height, wrap) {
            if n == NONE { continue; }
            let other = groups[n] - offset;
            if other == group as i32 { matching += 1; }
            else if other >= 0 && (other as usize) < count { *contacts[group].entry(other as usize).or_default() += 1; }
        }
        if matching == 4 { cores[group] = true; }
    }
    let stable = |id: usize, sizes: &[usize], cores: &[bool]| sizes[id] >= minimum && cores[id];
    let mut pending: Vec<_> = (0..count).filter(|&id| !stable(id, &sizes, &cores)).collect();
    pending.sort_unstable_by_key(|&id| (sizes[id], id));
    for id in pending {
        if parents[id] != id || stable(id, &sizes, &cores) { continue; }
        let target = contacts[id].keys().copied().max_by_key(|&n|
            (stable(n, &sizes, &cores), contacts[id][&n], sizes[n], std::cmp::Reverse(n)));
        let Some(target) = target else { continue; };
        parents[id] = target;
        sizes[target] += sizes[id]; cores[target] |= cores[id];
        contacts[target].remove(&id);
        let old = std::mem::take(&mut contacts[id]);
        for (neighbor, length) in old {
            if neighbor == target { continue; }
            contacts[neighbor].remove(&id);
            let joined = contacts[target].get(&neighbor).copied().unwrap_or(0) + length;
            contacts[target].insert(neighbor, joined); contacts[neighbor].insert(target, joined);
        }
    }
    let mut remap = vec![-1; count];
    let mut total = 0;
    for id in 0..count {
        let mut root = id;
        while parents[root] != root { root = parents[root]; }
        parents[id] = root;
        if remap[root] < 0 { remap[root] = offset + total as i32; total += 1; }
    }
    for &cell in cells { groups[cell] = remap[parents[(groups[cell] - offset) as usize]]; }
    total
}

pub fn run(input: &mut impl Read) -> Result<(), String> {
    let started = std::time::Instant::now();
    let profile = std::env::var_os("WC2_PREVIEW_TIMING").is_some();
    let width = super::read_u32(input)? as usize;
    let height = super::read_u32(input)? as usize;
    let wrap = super::read_u32(input)?;
    let pattern = super::read_u32(input)?;
    let target = super::read_u32(input)? as usize;
    let maximum = super::read_u32(input)? as usize;
    let seed = super::read_f64(input)?;
    let size = width.checked_mul(height).ok_or("Invalid topology dimensions")?;
    if width == 0 || height == 0 || size > 16_777_216 || wrap > 1 || pattern > 1
        || target == 0 || target > 32767 || maximum == 0 || maximum > 32767 || seed.abs() > 9007199254740991.0 {
        return Err("Topology request exceeds calculation contract".into());
    }
    let mut terrain = vec![0u8; size];
    input.read_exact(&mut terrain).map_err(|e| e.to_string())?;
    if terrain.iter().any(|&kind| kind > 2) { return Err("Invalid topology terrain".into()); }
    let mut extra = [0];
    if input.read(&mut extra).map_err(|e| e.to_string())? != 0 { return Err("Unexpected topology input".into()); }
    let mut visited = vec![false; size];
    let mut cells = Vec::with_capacity(size);
    let mut components = Vec::new();
    for start in 0..size {
        if terrain[start] == 0 || visited[start] { continue; }
        let first = cells.len();
        visited[start] = true; cells.push(start);
        let mut head = first;
        while head < cells.len() {
            let cell = cells[head]; head += 1;
            for n in neighbors(cell, width, height, wrap == 1) {
                if n != NONE && !visited[n] && terrain[n] == terrain[start] { visited[n] = true; cells.push(n); }
            }
        }
        components.push(first..cells.len());
    }
    let capacities: Vec<_> = components.iter().map(|r| (r.len() / 16).max(1)).collect();
    let maximum = maximum.min(capacities.iter().sum());
    if components.is_empty() || components.len() > maximum { return Err("Terrain components exceed area capacity".into()); }
    let target = target.clamp(components.len(), maximum);
    let mut allocation = vec![1usize; components.len()];
    for _ in components.len()..target {
        let selected = (0..components.len()).filter(|&i| allocation[i] < capacities[i]).min_by(|&a, &b|
            (allocation[a] as f64 / capacities[a] as f64).total_cmp(&(allocation[b] as f64 / capacities[b] as f64)).then(a.cmp(&b)));
        if let Some(i) = selected { allocation[i] += 1; } else { break; }
    }
    let mut groups = vec![-1i32; size];
    if profile { eprintln!("topology components/allocation {}", started.elapsed().as_millis()); }
    let mut allocated = 0;
    let offsets: Vec<_> = allocation.iter().map(|&count| { let start = allocated; allocated += count; start }).collect();
    let mut counts = vec![1usize; components.len()];
    let jobs: Vec<_> = (0..components.len()).filter(|&i| allocation[i] > 1).collect();
    for (i, range) in components.iter().enumerate() {
        if allocation[i] == 1 { for &cell in &cells[range.clone()] { groups[cell] = offsets[i] as i32; } }
    }
    let mut times = [std::time::Duration::ZERO; 3];
    let lanes = std::thread::available_parallelism().map_or(1, |n| n.get()).min(4)
        .min((192 * 1024 * 1024 / (size * 11)).max(1)).min(jobs.len());
    let cursor = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| -> Result<(), String> {
        let (sender, receiver) = std::sync::mpsc::sync_channel(2);
        for _ in 0..lanes {
            let sender = sender.clone();
            let (jobs, cursor, cells, components, allocation) = (&jobs, &cursor, &cells, &components, &allocation);
            scope.spawn(move || {
                let mut groups = vec![-1; size];
                let mut distance = vec![-1; size];
                let mut membership = vec![0u8; size];
                while let Some(&i) = jobs.get(cursor.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let cells = &cells[components[i].clone()];
                    let seed = seed + i as f64 * 104729.0;
                    let mut times = [std::time::Duration::ZERO; 3];
                    let stage = std::time::Instant::now();
                    let seeds = seeds(cells, allocation[i], width, pattern == 1, seed);
                    times[0] = stage.elapsed();
                    for &cell in cells { membership[cell] = 1; }
                    let stage = std::time::Instant::now();
                    grow(cells, &seeds, width, height, wrap == 1, pattern == 1, seed, 0, &membership, &mut groups, &mut distance);
                    times[1] = stage.elapsed();
                    for &cell in cells { membership[cell] = 0; }
                    if cells.iter().any(|&cell| groups[cell] < 0) {
                        let _ = sender.send(Err("Topology left unassigned terrain cells".to_string())); return;
                    }
                    let stage = std::time::Instant::now();
                    let count = merge_small(cells, &mut groups, 0, allocation[i], width, height, wrap == 1);
                    times[2] = stage.elapsed();
                    let result: Vec<i32> = cells.iter().map(|&cell| { let group = groups[cell]; groups[cell] = -1; group }).collect();
                    if sender.send(Ok((i, count, result, times))).is_err() { return; }
                }
            });
        }
        drop(sender);
        let mut completed = 0;
        for response in receiver {
            let (i, count, result, timing) = response?;
            counts[i] = count;
            for (&cell, group) in cells[components[i].clone()].iter().zip(result) { groups[cell] = offsets[i] as i32 + group; }
            for j in 0..3 { times[j] += timing[j]; }
            completed += 1;
        }
        if completed != jobs.len() { return Err("Topology workers did not finish all components".into()); }
        Ok(())
    })?;
    let mut remap = vec![-1; allocated];
    let mut count = 0;
    for (i, &size) in counts.iter().enumerate() {
        for group in 0..size { remap[offsets[i] + group] = (count + group) as i32; }
        count += size;
    }
    for group in &mut groups { if *group >= 0 { *group = remap[*group as usize]; } }
    if profile { eprintln!("topology seeds {} grow {} cleanup {} total {}", times[0].as_millis(), times[1].as_millis(), times[2].as_millis(), started.elapsed().as_millis()); }
    let mut kinds = vec![0u8; count];
    for (cell, &group) in groups.iter().enumerate() {
        if terrain[cell] == 0 { if group != -1 { return Err("Topology crossed terrain mask".into()); } }
        else {
            if group < 0 || group as usize >= count { return Err("Invalid topology group".into()); }
            let kind = &mut kinds[group as usize];
            if *kind != 0 && *kind != terrain[cell] { return Err("Topology crossed visual terrain".into()); }
            *kind = terrain[cell];
        }
    }
    let mut output = Vec::with_capacity(8 + size * 4);
    output.extend_from_slice(&0x31545057u32.to_le_bytes()); output.extend_from_slice(&(count as u32).to_le_bytes());
    for group in groups { output.extend_from_slice(&group.to_le_bytes()); }
    std::io::stdout().lock().write_all(&output).map_err(|e| e.to_string())
}
