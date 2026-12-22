use super::{mesh::put_u32, Input};
use std::collections::HashSet;

pub fn encode(
    image: &Input,
    sources: &[usize],
    wrap: bool,
    recognition: Option<(&super::source::Recognition, usize)>,
    fitted_ids: Option<&[i16]>,
) -> Result<Vec<u8>, String> {
    let width = (image.width as f64 * image.scale / 8.0).round() as usize;
    let height = (image.height as f64 * image.scale_y / 8.0).round() as usize;
    let size = width
        .checked_mul(height)
        .ok_or("Invalid output dimensions")?;
    if size > 67_108_864 {
        return Err("Output exceeds native generation capability".into());
    }
    let count = sources.len();
    if fitted_ids.is_some_and(|ids| ids.len() != size) { return Err("Invalid output raster length".into()); }
    let mut sampled = if fitted_ids.is_none() { vec![-1i16; size] } else { Vec::new() };
    let mut bounds = vec![[width, height, 0, 0]; count];
    let mut seen = vec![false; count];
    let xs: Vec<_> = (0..width).map(|x| {
        (((x as f64 + 0.5) * image.width as f64 / width as f64).floor() as usize).min(image.width - 1)
    }).collect();
    for y in 0..height {
        let row = (((y as f64 + 0.5) * image.height as f64 / height as f64).floor() as usize)
            .min(image.height - 1) * image.width;
        for x in 0..width {
            let id = if let Some(ids) = fitted_ids { ids[y * width + x] } else {
                let id = image.ids[row + xs[x]];
                sampled[y * width + x] = id;
                id
            };
            if id < -1 || id >= 0 && id as usize >= count { return Err("Invalid output raster identity".into()); }
            if id < 0 {
                continue;
            }
            let id = id as usize;
            seen[id] = true;
            let b = &mut bounds[id];
            b[0] = b[0].min(x);
            b[1] = b[1].min(y);
            b[2] = b[2].max(x);
            b[3] = b[3].max(y);
        }
    }
    if seen.iter().any(|&v| !v) {
        return Err("Generated regions cannot be represented at the output resolution".into());
    }
    let ids = fitted_ids.unwrap_or(&sampled);
    let mut edges = HashSet::new();
    let mut connect = |a: i16, b: i16| {
        if a >= 0 && b >= 0 && a != b {
            edges.insert(((a.min(b) as u32) << 16) | b.max(a) as u32);
        }
    };
    for y in 0..height {
        for x in 0..width {
            let c = y * width + x;
            if x + 1 < width {
                connect(ids[c], ids[c + 1]);
            } else if wrap {
                connect(ids[c], ids[y * width]);
            }
            if y + 1 < height {
                connect(ids[c], ids[c + width]);
            }
        }
    }
    let mut adjacency = vec![Vec::new(); count];
    for pair in edges {
        let a = (pair >> 16) as usize;
        let b = (pair & 65535) as usize;
        adjacency[a].push(b);
        adjacency[b].push(a);
    }
    let mut spans: Vec<_> = bounds.iter().map(|b| (b[0], b[2] - b[0] + 1)).collect();
    if wrap {
        let mut full = vec![None; count];
        let mut columns: Vec<Vec<bool>> = Vec::new();
        for (id, b) in bounds.iter().enumerate() {
            if b[0] == 0 && b[2] + 1 == width {
                full[id] = Some(columns.len());
                columns.push(vec![false; width]);
            }
        }
        if !columns.is_empty() {
            for (cell, &id) in ids.iter().enumerate() {
                if id >= 0 {
                    if let Some(i) = full[id as usize] {
                        columns[i][cell % width] = true;
                    }
                }
            }
            for (id, index) in full.into_iter().enumerate() {
                let Some(index) = index else {
                    continue;
                };
                let used: Vec<_> = columns[index]
                    .iter()
                    .enumerate()
                    .filter_map(|(x, &v)| v.then_some(x))
                    .collect();
                let mut gap = 0;
                let mut start = used[0];
                for i in 0..used.len() {
                    let a = used[i];
                    let b = used[(i + 1) % used.len()];
                    let size = (b + width - a - 1) % width;
                    if size > gap {
                        gap = size;
                        start = b;
                    }
                }
                spans[id] = (start, width - gap);
            }
        }
    }
    let mut output = Vec::new();
    put_u32(
        &mut output,
        if recognition.is_some() {
            0x324e4757
        } else {
            0x314e4757
        },
    );
    put_u32(&mut output, width as u32);
    put_u32(&mut output, height as u32);
    put_u32(&mut output, count as u32);
    if let Some((r, minimum)) = recognition {
        for n in [r.source_count, r.changed, usize::from(r.exterior), minimum] {
            put_u32(&mut output, n as u32);
        }
    }
    for (id, b) in bounds.iter().enumerate() {
        for n in [
            if recognition.is_some() {
                image.terrain[id] as usize
            } else {
                sources[id]
            },
            spans[id].0,
            b[1],
            spans[id].1,
            b[3] - b[1] + 1,
            adjacency[id].len(),
        ] {
            put_u32(&mut output, n as u32);
        }
        adjacency[id].sort_unstable();
        for &n in &adjacency[id] {
            put_u32(&mut output, n as u32);
        }
    }
    for id in ids {
        output.extend_from_slice(&id.to_le_bytes());
    }
    while output.len() % 4 != 0 {
        output.push(0);
    }
    Ok(output)
}
