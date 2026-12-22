use super::{source_strokes, Input};
use std::collections::HashMap;

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}
fn water(c: [f64; 3]) -> f64 {
    c[2] - c[0] - (c[1] - c[2]).max(0.0) * 2.0
}
fn sea_fills(
    fills: &[[f64; 3]],
    pixels: &[i16],
    w: usize,
    h: usize,
    mode: u32,
) -> Result<Vec<bool>, String> {
    
    
    let mut representatives = Vec::<usize>::new();
    let aliases: Vec<_> = fills.iter().enumerate().map(|(id, &color)| {
        if let Some(&other) = representatives.iter().find(|&&other| distance(color, fills[other]) < 18.0 * 18.0) {
            other
        } else { representatives.push(id); id }
    }).collect();
    let mut counts = vec![0usize; fills.len()];
    for &id in pixels {
        if id >= 0 {
            counts[aliases[id as usize]] += 1;
        }
    }
    let populated: Vec<_> = (0..fills.len()).filter(|&id| counts[id] > 0).collect();
    let mut sea = vec![false; fills.len()];
    if populated.is_empty() {
        return Ok(sea);
    }
    if populated.len() == 1 {
        sea[populated[0]] = water(fills[populated[0]]) > 12.0;
        return Ok(aliases.iter().map(|&id| sea[id]).collect());
    }
    let total = pixels.iter().filter(|&&id| id >= 0).count() as f64;
    let first = *populated
        .iter()
        .max_by_key(|&&id| (counts[id], std::cmp::Reverse(id)))
        .unwrap();
    let mut second = first;
    let mut separation = 0.0;
    for &id in &populated {
        let score = distance(fills[id], fills[first]) * (counts[id] as f64 / total).sqrt();
        if score > separation {
            second = id;
            separation = score;
        }
    }
    let mut centers = [fills[first], fills[second]];
    let mut groups = vec![0usize; fills.len()];
    for _ in 0..16 {
        let mut sums = [[0.0; 4]; 2];
        let mut changed = false;
        for &id in &populated {
            let group =
                usize::from(distance(fills[id], centers[0]) > distance(fills[id], centers[1]));
            changed |= groups[id] != group;
            groups[id] = group;
            for c in 0..3 {
                sums[group][c] += fills[id][c] * counts[id] as f64;
            }
            sums[group][3] += counts[id] as f64;
        }
        for group in 0..2 {
            if sums[group][3] == 0.0 {
                return Err("imageTerrainContrast".into());
            }
            for c in 0..3 {
                centers[group][c] = sums[group][c] / sums[group][3];
            }
        }
        if !changed {
            break;
        }
    }
    if distance(centers[0], centers[1]) < 576.0 {
        return Err("imageTerrainContrast".into());
    }
    let brightness = |c: [f64; 3]| c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
    let delta = brightness(centers[0]) - brightness(centers[1]);
    let light = usize::from(delta <= 0.0);
    let group = if mode == 2 {
        light
    } else if mode == 1 || delta.abs() >= 20.0 {
        1 - light
    } else {
        let a = water(centers[0]);
        let b = water(centers[1]);
        if a.max(b) > 12.0 && (a - b).abs() > 10.0 {
            usize::from(a <= b)
        } else {
            let mut border = [0; 2];
            let mut add = |cell: usize| {
                let id = pixels[cell];
                if id >= 0 {
                    border[groups[id as usize]] += 1;
                }
            };
            for x in 0..w {
                add(x);
                if h > 1 {
                    add((h - 1) * w + x);
                }
            }
            for y in 1..h.saturating_sub(1) {
                add(y * w);
                if w > 1 {
                    add((y + 1) * w - 1);
                }
            }
            usize::from(border[0] < border[1])
        }
    };
    for id in populated {
        sea[id] = groups[id] == group;
    }
    Ok(aliases.iter().map(|&id| sea[id]).collect())
}

pub struct Recognition {
    pub source_count: usize,
    pub changed: usize,
    pub exterior: bool,
}

pub fn recognize(
    image: &mut Input,
    threshold: u8,
    tolerance: f64,
    minimum: usize,
    mode: u32,
    follow_source: bool,
) -> Result<Recognition, String> {
    let (w, h) = (image.width, image.height);
    let n = w * h;
    let mut nearest = vec![-1i16; n];
    let mut strength = vec![0f32; n];
    let mut confident = vec![false; n];
    let mut cache = HashMap::new();
    for cell in 0..n {
        let c = &image.rgba[cell * 4..cell * 4 + 4];
        if c[3] <= threshold {
            continue;
        }
        let key = ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | c[2] as u32;
        let calculate = || {
            let rgb = [c[0] as f64, c[1] as f64, c[2] as f64];
            let (mut best, mut shade) = (f64::INFINITY, f64::INFINITY);
            let mut classified = 0;
            for (i, &f) in image.fills.iter().enumerate() {
                let cost = distance(rgb, f);
                best = best.min(cost);
                let magnitude = f[0] * f[0] + f[1] * f[1] + f[2] * f[2];
                let factor = if magnitude == 0.0 {
                    1.0
                } else {
                    ((rgb[0] * f[0] + rgb[1] * f[1] + rgb[2] * f[2]) / magnitude).clamp(0.2, 1.05)
                };
                let normalized = (rgb[0] - f[0] * factor).powi(2)
                    + (rgb[1] - f[1] * factor).powi(2)
                    + (rgb[2] - f[2] * factor).powi(2)
                    + ((1.0 - factor) * f[0].max(f[1]).max(f[2]) * 0.08).powi(2);
                if normalized < shade {
                    shade = normalized;
                    classified = i;
                }
            }
            
            
            let fill = image.fills[classified];
            let ink = ((fill[0] - rgb[0] + fill[1] - rgb[1] + fill[2] - rgb[2]) / 3.0)
                .max(0.0) as f32;
            
            
            
            let shaded_water = water(fill) > 12.0 && water(rgb) > 8.0 && shade <= 36.0;
            (classified as i16, best <= 36.0 || shaded_water, ink)
        };
        let (fill, core, ink) = if let Some(&value) = cache.get(&key) {
            value
        } else {
            let value = calculate();
            if cache.len() < 65536 {
                cache.insert(key, value);
            }
            value
        };
        nearest[cell] = fill;
        confident[cell] = core;
        strength[cell] = ink;
    }
    if mode != 2 { super::source_water::bridge(image, &mut nearest, &mut confident, &mut strength); }
    let sea = sea_fills(&image.fills, &nearest, w, h, mode)?;
    if tolerance > 18.0 {
        let mut representatives = Vec::<usize>::new();
        let groups: Vec<_> = image.fills.iter().enumerate().map(|(id, &color)| {
            if let Some(&other) = representatives.iter().find(|&&other| sea[id] == sea[other]
                && distance(color, image.fills[other]) < tolerance * tolerance) {
                other
            } else { representatives.push(id); id }
        }).collect();
        for fill in &mut nearest { if *fill >= 0 { *fill = groups[*fill as usize] as i16; } }
    }
    
    
    let limit = if tolerance <= 18.0 { tolerance / 6.0 }
        else { 3.0 + (tolerance - 18.0) * 252.0 / 237.0 };
    let mut ink = vec![0u8; n];
    for y in 0..h {
        for x in 0..w {
            let cell = y * w + x;
            if nearest[cell] < 0 {
                continue;
            }
            let (mut sum, mut weight) = (0.0, 0.0);
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    let nx = (x as isize + dx).clamp(0, w as isize - 1) as usize;
                    let ny = (y as isize + dy).clamp(0, h as isize - 1) as usize;
                    let next = ny * w + nx;
                    if nearest[next] < 0 {
                        continue;
                    }
                    let k = if dx == 0 { 2.0 } else { 1.0 } * if dy == 0 { 2.0 } else { 1.0 };
                    sum += strength[next] as f64 * k;
                    weight += k;
                }
            }
            ink[cell] = u8::from(
                limit < 255.0 && (sum / weight) as f32 as f64 >= limit
                    && strength[cell] as f64 > limit / 3.0,
            );
        }
    }
    let barriers = source_strokes::barriers(&ink, &nearest, w, h);
    let mut separates = vec![false; n];
    for cell in 0..n {
        if nearest[cell] < 0 {
            continue;
        }
        let c = &image.rgba[cell * 4..cell * 4 + 3];
        separates[cell] = barriers[cell] == 1
            && !(sea[nearest[cell] as usize] && confident[cell] && strength[cell] == 0.0)
            && (!sea[nearest[cell] as usize]
                || c.iter().max().unwrap() - c.iter().min().unwrap() <= 16);
    }
    let mut labels = vec![-1i32; n];
    let mut visited = vec![false; n];
    let mut queue = Vec::new();
    let mut sizes = Vec::new();
    let mut fills = Vec::new();
    let neighbors = |cell: usize| {
        let x = cell % w;
        [
            if x > 0 { cell - 1 } else { n },
            if x + 1 < w { cell + 1 } else { n },
            if cell >= w { cell - w } else { n },
            if cell + w < n { cell + w } else { n },
        ]
    };
    for start in 0..n {
        if visited[start] || separates[start] || nearest[start] < 0 {
            continue;
        }
        let fill = nearest[start];
        queue.clear();
        queue.push(start);
        visited[start] = true;
        let mut head = 0;
        let mut core = false;
        while head < queue.len() {
            let c = queue[head];
            head += 1;
            core |= confident[c];
            for next in neighbors(c) {
                if next == n || visited[next] || separates[next] || nearest[next] != fill {
                    continue;
                }
                visited[next] = true;
                queue.push(next);
            }
        }
        if !core && sea[fill as usize] {
            continue;
        }
        let region = sizes.len() as i32;
        for &c in &queue {
            labels[c] = region;
        }
        sizes.push(queue.len());
        fills.push(fill as usize);
    }
    queue.clear();
    for cell in 0..n {
        if labels[cell] >= 0
            && neighbors(cell)
                .iter()
                .any(|&next| next < n && labels[next] < 0 && nearest[next] >= 0)
        {
            queue.push(cell);
        }
    }
    let mut head = 0;
    while head < queue.len() {
        let cell = queue[head];
        head += 1;
        let region = labels[cell];
        for next in neighbors(cell) {
            if next == n || labels[next] >= 0 || nearest[next] < 0 {
                continue;
            }
            labels[next] = region;
            sizes[region as usize] += 1;
            queue.push(next);
        }
    }
    for start in 0..n {
        if labels[start] >= 0 || nearest[start] < 0 {
            continue;
        }
        let region = sizes.len() as i32;
        queue.clear();
        queue.push(start);
        labels[start] = region;
        let mut head = 0;
        while head < queue.len() {
            let cell = queue[head];
            head += 1;
            for next in neighbors(cell) {
                if next == n || labels[next] >= 0 || nearest[next] < 0 {
                    continue;
                }
                labels[next] = region;
                queue.push(next);
            }
        }
        sizes.push(queue.len());
        fills.push(nearest[start] as usize);
    }
    if sizes.is_empty() {
        return Err("imageStrictRegions".into());
    }
    let mut terrain: Vec<_> = fills.iter().map(|&fill| u8::from(!sea[fill])).collect();
    let total: usize = sizes.iter().sum();
    let paper: usize = sizes
        .iter()
        .enumerate()
        .filter(|&(id, _)| {
            let c = image.fills[fills[id]];
            c[0].min(c[1]).min(c[2]) >= 200.0
                && c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]) <= 16.0
        })
        .map(|(_, s)| s)
        .sum();
    let exterior = mode != 2
        && sizes.len() > 1
        && !labels.iter().any(|&id| id < 0)
        && paper as f64 >= total as f64 * 0.98;
    if exterior {
        let mut edge = vec![false; sizes.len()];
        for x in 0..w {
            edge[labels[x] as usize] = true;
            edge[labels[(h - 1) * w + x] as usize] = true;
        }
        for y in 0..h {
            edge[labels[y * w] as usize] = true;
            edge[labels[(y + 1) * w - 1] as usize] = true;
        }
        let largest = (0..sizes.len())
            .filter(|&id| edge[id])
            .max_by_key(|&id| (sizes[id], std::cmp::Reverse(id)))
            .unwrap();
        if (sizes[largest] as f64) < total as f64 * 0.1 {
            return Err("imageTerrainContrast".into());
        }
        terrain.fill(1);
        terrain[largest] = 0;
    }
    let original_count = sizes.len();
    let parent = merge(&labels, &sizes, &terrain, w, h, minimum);
    let mut mapping = vec![-1i32; sizes.len()];
    let mut ids = vec![-1i16; n];
    let mut area_fills = Vec::new();
    let mut area_terrain = Vec::new();
    let mut fill_terrain_ids = HashMap::new();
    let mut changed = 0;
    for cell in 0..n {
        let label = labels[cell];
        if label < 0 {
            if nearest[cell] >= 0 {
                return Err("Unassigned source pixel".into());
            }
            continue;
        }
        let owner = parent[label as usize];
        if sizes[label as usize] >= minimum && owner != label as usize {
            return Err("Protected source region was modified".into());
        }
        if owner != label as usize {
            changed += 1;
        }
        if mapping[owner] < 0 {
            
            
            
            let key = (fills[owner], terrain[owner]);
            if !follow_source {
                if let Some(&id) = fill_terrain_ids.get(&key) {
                    mapping[owner] = id;
                    ids[cell] = id as i16;
                    continue;
                }
            }
            if area_fills.len() >= 32768 {
                return Err("imageShapeCapacity".into());
            }
            mapping[owner] = area_fills.len() as i32;
            if !follow_source { fill_terrain_ids.insert(key, mapping[owner]); }
            area_fills.push(fills[owner]);
            area_terrain.push(terrain[owner]);
        }
        ids[cell] = mapping[owner] as i16;
    }
    image.ids = ids;
    image.pixel_fills = nearest;
    image.area_fills = area_fills;
    image.terrain = area_terrain;
    image.region_by_area = (0..image.area_fills.len()).collect();
    Ok(Recognition {
        source_count: original_count,
        changed,
        exterior,
    })
}

fn merge(
    labels: &[i32],
    sizes: &[usize],
    terrain: &[u8],
    w: usize,
    h: usize,
    minimum: usize,
) -> Vec<usize> {
    let mut parent: Vec<_> = (0..sizes.len()).collect();
    if minimum <= 1 {
        return parent;
    }
    let mut counts = sizes.to_vec();
    let mut rank = vec![usize::MAX; sizes.len()];
    let mut order = Vec::new();
    let mut adjacent = vec![HashMap::<usize, usize>::new(); sizes.len()];
    let mut connect = |a: i32, b: i32| {
        if a < 0 || b < 0 || a == b || terrain[a as usize] != terrain[b as usize] {
            return;
        }
        let (a, b) = (a as usize, b as usize);
        if sizes[a] < minimum {
            *adjacent[a].entry(b).or_default() += 1;
        }
        if sizes[b] < minimum {
            *adjacent[b].entry(a).or_default() += 1;
        }
    };
    for y in 0..h {
        for x in 0..w {
            let c = y * w + x;
            let id = labels[c];
            if id >= 0 && rank[id as usize] == usize::MAX {
                rank[id as usize] = order.len();
                order.push(id as usize);
            }
            if x + 1 < w {
                connect(id, labels[c + 1]);
            }
            if y + 1 < h {
                connect(id, labels[c + w]);
            }
        }
    }
    fn root(parent: &[usize], mut id: usize) -> usize {
        while parent[id] != id {
            id = parent[id];
        }
        id
    }
    for _ in 0..2 {
        let mut merged = false;
        for &id in &order {
            let r = root(&parent, id);
            if counts[r] >= minimum {
                continue;
            }
            let mut contacts = HashMap::new();
            for (&next, &count) in &adjacent[id] {
                let target = root(&parent, next);
                if target != r {
                    *contacts.entry(target).or_insert(0usize) += count;
                }
            }
            let target = contacts
                .into_iter()
                .max_by_key(|&(target, contact)| {
                    (
                        counts[target] >= minimum,
                        counts[target],
                        contact,
                        std::cmp::Reverse(rank[target]),
                    )
                })
                .map(|(id, _)| id);
            if let Some(target) = target {
                parent[r] = target;
                counts[target] += counts[r];
                counts[r] = 0;
                merged = true;
            }
        }
        if !merged {
            break;
        }
    }
    (0..parent.len()).map(|id| root(&parent, id)).collect()
}
