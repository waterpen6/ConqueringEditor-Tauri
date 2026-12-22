mod mesh;
mod metadata;
mod grid_fit;
mod partition;
mod refine;
mod seeds;
mod source;
mod source_water;
mod source_strokes;
mod spatial;
mod topology;
mod png_decode;
mod large_png;
mod span_mesh;
mod generated_boundaries;
mod coastal_ownership;

use std::io::{Read, Write};

pub struct Input {
    pub width: usize,
    pub height: usize,
    pub scale: f64,
    pub scale_y: f64,
    pub rgba: Vec<u8>,
    pub ids: Vec<i16>,
    pub pixel_fills: Vec<i16>,
    pub fills: Vec<[f64; 3]>,
    pub area_fills: Vec<usize>,
    pub terrain: Vec<u8>,
    pub region_by_area: Vec<usize>,
}

fn read_u32(input: &mut impl Read) -> Result<u32, String> {
    let mut b = [0; 4];
    input.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(u32::from_le_bytes(b))
}

fn read_f64(input: &mut impl Read) -> Result<f64, String> {
    let mut b = [0; 8];
    input.read_exact(&mut b).map_err(|e| e.to_string())?;
    let value = f64::from_le_bytes(b);
    if !value.is_finite() {
        return Err("Invalid contour coordinate".into());
    }
    Ok(value)
}

pub fn run() -> Result<(), String> {
    let started = std::time::Instant::now();
    let profile = std::env::var_os("WC2_PREVIEW_TIMING").is_some();
    let mut input = std::io::stdin().lock();
    let version = read_u32(&mut input)?;
    if version == 0x31445057 { return png_decode::run(&mut input); }
    if version == 0x314c5057 || version == 0x324c5057 {
        return large_png::run(&mut input, version == 0x324c5057);
    }
    if version == 0x31545057 { return topology::run(&mut input); }
    if version != 0x31435057
        && version != 0x32435057
        && version != 0x33435057
        && version != 0x34435057
        && version != 0x35435057
    {
        return Err("Invalid contour request version".into());
    }
    let width = read_u32(&mut input)? as usize;
    let height = read_u32(&mut input)? as usize;
    let areas = read_u32(&mut input)? as usize;
    let count = read_u32(&mut input)? as usize;
    let scale = read_f64(&mut input)?;
    let source_scale_y = if version == 0x35435057 { read_f64(&mut input)? } else { scale };
    let generation = if matches!(version, 0x32435057 | 0x33435057 | 0x34435057) {
        Some((
            read_u32(&mut input)? as usize,
            read_f64(&mut input)?,
            read_u32(&mut input)?,
            read_f64(&mut input)?,
        ))
    } else {
        None
    };
    let raw = if version == 0x33435057 || version == 0x34435057 {
        Some((
            read_u32(&mut input)? as usize,
            read_u32(&mut input)?,
            read_f64(&mut input)?,
            read_u32(&mut input)?,
        ))
    } else {
        None
    };
    let follow_source = if version == 0x34435057 {
        match read_u32(&mut input)? {
            0 => false,
            1 => true,
            _ => return Err("Invalid source following option".into()),
        }
    } else {
        true
    };
    if raw.is_some_and(|(minimum, threshold, tolerance, mode)| {
        minimum > 1_000_000_000 || threshold > 255 || !(0.0..=255.0).contains(&tolerance) || mode > 2
    }) || raw.is_some() && areas != 0
    {
        return Err("Invalid source recognition options".into());
    }
    if generation.is_some_and(|(target, ratio, wrap, y)| {
        target == 0 || target > 32768 || !(1.0..=99.0).contains(&ratio) || wrap > 1 || y <= 0.0
    }) {
        return Err("Invalid generation options".into());
    }
    let cells = width
        .checked_mul(height)
        .ok_or("Invalid contour dimensions")?;
    if width == 0
        || height == 0
        || cells > 16_777_216
        || raw.is_none() && areas == 0
        || areas > 32768
        || count == 0
        || count > 64
        || scale <= 0.0
        || source_scale_y <= 0.0
    {
        return Err("Contour request exceeds the native calculation contract".into());
    }
    let mut fills = Vec::with_capacity(count);
    for _ in 0..count {
        fills.push([
            read_f64(&mut input)?,
            read_f64(&mut input)?,
            read_f64(&mut input)?,
        ]);
    }
    let mut area_fills = Vec::with_capacity(areas);
    let mut terrain = Vec::with_capacity(areas);
    for _ in 0..areas {
        let fill = read_u32(&mut input)? as usize;
        let land = read_u32(&mut input)?;
        if fill >= count || land > 1 {
            return Err("Invalid contour area metadata".into());
        }
        area_fills.push(fill);
        terrain.push(land as u8);
    }
    let mut rgba = vec![0; cells * 4];
    input.read_exact(&mut rgba).map_err(|e| e.to_string())?;
    let mut bytes = vec![0; if raw.is_some() { 0 } else { cells * 2 }];
    input.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    let ids: Vec<i16> = bytes
        .chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]))
        .collect();
    if ids
        .iter()
        .any(|&id| id < -1 || id >= 0 && id as usize >= areas)
    {
        return Err("Invalid contour area identity".into());
    }
    input.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    let pixel_fills: Vec<i16> = bytes
        .chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]))
        .collect();
    if pixel_fills
        .iter()
        .any(|&id| id < -1 || id >= 0 && id as usize >= count)
    {
        return Err("Invalid contour fill identity".into());
    }
    let mut extra = [0];
    if input.read(&mut extra).map_err(|e| e.to_string())? != 0 {
        return Err("Unexpected contour request data".into());
    }
    let mut image = Input {
        width,
        height,
        scale,
        scale_y: generation.map_or(source_scale_y, |v| v.3),
        rgba,
        ids,
        pixel_fills,
        fills,
        area_fills,
        terrain,
        region_by_area: (0..areas).collect(),
    };
    let recognition = if let Some((minimum, threshold, tolerance, mode)) = raw {
        Some(source::recognize(
            &mut image,
            threshold as u8,
            tolerance,
            minimum,
            mode,
            follow_source,
        )?)
    } else {
        None
    };
    if profile {
        eprintln!("source {}", started.elapsed().as_millis());
    }
    if !follow_source {
        partition::terrain_regions(&mut image, generation.unwrap().2 == 1)?;
    }
    let mut sources = if let Some((target, ratio, wrap, _)) = generation {
        Some(partition::subdivide(&mut image, target, ratio, wrap == 1)?)
    } else {
        None
    };
    let grid = sources.as_mut().map(|sources| grid_fit::prepare(&mut image, sources)).transpose()?.flatten();
    if profile {
        eprintln!("partition {}", started.elapsed().as_millis());
    }
    let output = std::thread::scope(|scope| -> Result<Vec<u8>, String> {
        let ridges = scope.spawn(|| refine::ridges(&image));
        let metadata = sources.as_ref().map(|sources| {
            scope.spawn(|| {
                metadata::encode(
                    &image,
                    sources,
                    generation.unwrap().2 == 1,
                    recognition.as_ref().map(|r| (r, raw.unwrap().0)),
                    grid.as_deref(),
                )
            })
        });
        let mut mesh = mesh::Mesh::new(&image);
        if profile {
            eprintln!("mesh {}", started.elapsed().as_millis());
        }
        mesh.fit(&image);
        refine::preserve_narrow_terrain(&mut mesh, &image);
        if profile {
            eprintln!("fit {}", started.elapsed().as_millis());
        }
        refine::constrain(&mut mesh, None)?;
        if profile {
            eprintln!("constrain {}", started.elapsed().as_millis());
        }
        let ridges = ridges.join().map_err(|_| "Source ridge worker failed")?;
        refine::coverage(&mut mesh, &image, &ridges)?;
        if profile {
            eprintln!("coverage {}", started.elapsed().as_millis());
        }
        generated_boundaries::smooth(&mut mesh, &image, 1.0, 1.0)?;
        let geometry = mesh.encode(&image);
        if profile {
            eprintln!("encode {}", started.elapsed().as_millis());
        }
        if let Some(metadata) = metadata {
            let mut output = metadata
                .join()
                .map_err(|_| "Generation metadata worker failed")??;
            output.extend_from_slice(&geometry);
            Ok(output)
        } else {
            Ok(geometry)
        }
    })?;
    std::io::stdout()
        .lock()
        .write_all(&output)
        .map_err(|e| e.to_string())
}
