use super::Input;
use std::collections::BTreeMap;

pub fn prepare(image: &mut Input, sources: &mut Vec<usize>) -> Result<Option<Vec<i16>>, String> {
    let columns = (image.width as f64 * image.scale / 8.0).round() as usize;
    let rows = (image.height as f64 * image.scale_y / 8.0).round() as usize;
    let size = columns.checked_mul(rows).ok_or("Invalid output dimensions")?;
    if columns == 0 || rows == 0 || size > 67_108_864 {
        return Err("Output exceeds native generation capability".into());
    }
    
    
    if columns >= image.width && rows >= image.height { return Ok(None); }
    let count = sources.len();
    let mut grid = vec![-1i16; size];
    let mut counts = vec![0usize; count];
    let xs: Vec<_> = (0..columns).map(|x| {
        (((x as f64 + 0.5) * image.width as f64 / columns as f64).floor() as usize).min(image.width - 1)
    }).collect();
    for y in 0..rows {
        let row = (((y as f64 + 0.5) * image.height as f64 / rows as f64).floor() as usize)
            .min(image.height - 1) * image.width;
        for x in 0..columns {
            let id = image.ids[row + xs[x]];
            grid[y * columns + x] = id;
            if id >= 0 { counts[id as usize] += 1; }
        }
    }
    if counts.iter().all(|&count| count > 0) { return Ok(Some(grid)); }
    let mut footprints: Vec<Option<BTreeMap<usize, usize>>> = counts.iter()
        .map(|&count| (count == 0).then(BTreeMap::new)).collect();
    let mut sizes = vec![0usize; count];
    for y in 0..image.height {
        let row = (((y as f64 + 0.5) * rows as f64 / image.height as f64).floor() as usize)
            .min(rows - 1) * columns;
        for x in 0..image.width {
            let id = image.ids[y * image.width + x];
            if id < 0 { continue; }
            let id = id as usize;
            let Some(footprint) = &mut footprints[id] else { continue; };
            let cell = row + (((x as f64 + 0.5) * columns as f64 / image.width as f64).floor() as usize).min(columns - 1);
            *footprint.entry(cell).or_default() += 1;
            sizes[id] += 1;
        }
    }
    let mut missing: Vec<_> = (0..count).filter(|&id| counts[id] == 0).collect();
    missing.sort_unstable_by_key(|&id| (std::cmp::Reverse(sizes[id]), id));
    for &id in &missing {
        let mut candidates: Vec<_> = footprints[id].as_ref().unwrap().iter().map(|(&c, &n)| (c, n)).collect();
        candidates.sort_unstable_by_key(|&(cell, weight)| (std::cmp::Reverse(weight), cell));
        if let Some((cell, _)) = candidates.into_iter().find(|&(cell, _)| grid[cell] < 0 || counts[grid[cell] as usize] > 1) {
            if grid[cell] >= 0 { counts[grid[cell] as usize] -= 1; }
            grid[cell] = id as i16;
            counts[id] = 1;
        }
    }
    let mut terrain_owner = [None; 2];
    for id in 0..count {
        let kind = image.terrain[id] as usize;
        if counts[id] > 0 && terrain_owner[kind].is_none_or(|previous: usize| counts[id] > counts[previous]) {
            terrain_owner[kind] = Some(id);
        }
    }
    let mut owners: Vec<_> = (0..count).collect();
    for &id in &missing {
        if counts[id] > 0 { continue; }
        
        
        let target = footprints[id].as_ref().unwrap().iter().filter(|(&cell, _)| grid[cell] >= 0)
            .min_by_key(|(&cell, &weight)| (image.terrain[grid[cell] as usize] != image.terrain[id], std::cmp::Reverse(weight), cell))
            .map(|(&cell, _)| grid[cell] as usize).ok_or("Invalid source region footprint")?;
        owners[id] = if image.terrain[target] == image.terrain[id] { target }
            else { terrain_owner[image.terrain[id] as usize].unwrap_or(target) };
    }
    let survivors: Vec<_> = (0..count).filter(|&id| owners[id] == id).collect();
    let mut remap = vec![0i16; count];
    for (next, &old) in survivors.iter().enumerate() { remap[old] = next as i16; }
    for id in 0..count { remap[id] = remap[owners[id]]; }
    for id in &mut image.ids { if *id >= 0 { *id = remap[*id as usize]; } }
    for id in &mut grid { if *id >= 0 { *id = remap[*id as usize]; } }
    image.area_fills = survivors.iter().map(|&id| image.area_fills[id]).collect();
    image.terrain = survivors.iter().map(|&id| image.terrain[id]).collect();
    image.region_by_area = survivors.iter().map(|&id| image.region_by_area[id]).collect();
    *sources = survivors.iter().map(|&id| sources[id]).collect();
    Ok(Some(grid))
}
