use std::io::{Cursor, Read, Write};

pub fn run(input: &mut impl Read) -> Result<(), String> {
    let width = super::read_u32(input)? as usize;
    let height = super::read_u32(input)? as usize;
    let size = super::read_u32(input)? as usize;
    if width == 0
        || height == 0
        || width > 65535
        || height > 65535
        || width * height > 16_777_216
        || size > 64 * 1024 * 1024
    {
        return Err("Invalid PNG decode request".into());
    }
    let mut bytes = vec![0; size];
    input.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    let mut extra = [0];
    if input.read(&mut extra).map_err(|e| e.to_string())? != 0 {
        return Err("Unexpected PNG decode data".into());
    }
    let mut decoder = png::Decoder::new(Cursor::new(&bytes));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let info = reader.info();
    let (sw, sh) = (info.width as usize, info.height as usize);
    if sw == 0 || sh == 0 || sw > 65535 || sh > 65535 || sw * sh > 1_000_000_000 || info.interlaced
    {
        return Err("Unsupported streaming PNG dimensions or interlace".into());
    }
    let (color, depth) = reader.output_color_type();
    let channels = color.samples();
    let sample_bytes = if depth == png::BitDepth::Sixteen {
        2
    } else {
        1
    };
    let pixel_bytes = channels * sample_bytes;
    let mut pixels = vec![0u8; width * height * 4];
    let mut target_y = 0;
    let mut previous = vec![0; sw * pixel_bytes];
    let (mut repeat_x, mut repeat_y) = (sw, sh);
    for y in 0..sh {
        let row = reader
            .next_row()
            .map_err(|e| e.to_string())?
            .ok_or("Missing PNG row")?;
        let row = row.data();
        if row.len() != sw * pixel_bytes {
            return Err("Invalid PNG scanline length".into());
        }
        if y > 0 && repeat_y > 1 && previous != row {
            repeat_y = gcd(repeat_y, y);
        }
        if repeat_x > 1 {
            for x in 1..sw {
                if row[x * pixel_bytes..(x + 1) * pixel_bytes]
                    != row[(x - 1) * pixel_bytes..x * pixel_bytes]
                {
                    repeat_x = gcd(repeat_x, x);
                    if repeat_x == 1 {
                        break;
                    }
                }
            }
        }
        if repeat_y > 1 {
            previous.copy_from_slice(row);
        }
        while target_y < height && ((target_y * 2 + 1) * sh / (height * 2)).min(sh - 1) == y {
            for x in 0..width {
                let sx = ((x * 2 + 1) * sw / (width * 2)).min(sw - 1);
                let at = (target_y * width + x) * 4;
                let sample = |channel: usize| -> u8 {
                    let p = sx * pixel_bytes + channel * sample_bytes;
                    if sample_bytes == 1 {
                        row[p]
                    } else {
                        ((u16::from_be_bytes([row[p], row[p + 1]]) as u32 + 128) / 257) as u8
                    }
                };
                match color {
                    png::ColorType::Grayscale | png::ColorType::GrayscaleAlpha => {
                        pixels[at..at + 3].fill(sample(0));
                        pixels[at + 3] = if channels == 2 { sample(1) } else { 255 };
                    }
                    png::ColorType::Rgb | png::ColorType::Rgba => {
                        for c in 0..3 {
                            pixels[at + c] = sample(c);
                        }
                        pixels[at + 3] = if channels == 4 { sample(3) } else { 255 };
                    }
                    _ => return Err("Unexpanded PNG palette".into()),
                }
            }
            target_y += 1;
        }
    }
    if reader.next_row().map_err(|e| e.to_string())?.is_some() {
        return Err("Unexpected PNG row".into());
    }
    reader.finish().map_err(|e| e.to_string())?;
    eprintln!("PNG source {sw}x{sh}; exact repeated pixel block {repeat_x}x{repeat_y}");
    let mut output = std::io::stdout().lock();
    output.write_all(&pixels).map_err(|e| e.to_string())
}

fn gcd(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

pub fn rows(
    bytes: &[u8],
    mut accept: impl FnMut(usize, usize, usize, &[u8]) -> Result<(), String>,
) -> Result<(usize, usize), String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let info = reader.info();
    let (w, h) = (info.width as usize, info.height as usize);
    if w == 0 || h == 0 || w > 65535 || h > 65535 || w * h > 1_000_000_000 || info.interlaced {
        return Err("Unsupported streaming PNG dimensions or interlace".into());
    }
    let (color, depth) = reader.output_color_type();
    let channels = color.samples();
    let step = if depth == png::BitDepth::Sixteen {
        2
    } else {
        1
    };
    let mut rgba = vec![0; w * 4];
    for y in 0..h {
        let row = reader
            .next_row()
            .map_err(|e| e.to_string())?
            .ok_or("Missing PNG row")?;
        let row = row.data();
        if row.len() != w * channels * step {
            return Err("Invalid PNG row".into());
        }
        if color == png::ColorType::Rgba && step == 1 {
            accept(w, h, y, row)?;
            continue;
        }
        for x in 0..w {
            let sample = |c: usize| -> u8 {
                let p = (x * channels + c) * step;
                if step == 1 {
                    row[p]
                } else {
                    ((u16::from_be_bytes([row[p], row[p + 1]]) as u32 + 128) / 257) as u8
                }
            };
            let p = x * 4;
            match color {
                png::ColorType::Grayscale | png::ColorType::GrayscaleAlpha => {
                    rgba[p..p + 3].fill(sample(0));
                    rgba[p + 3] = if channels == 2 { sample(1) } else { 255 };
                }
                png::ColorType::Rgb | png::ColorType::Rgba => {
                    for c in 0..3 {
                        rgba[p + c] = sample(c);
                    }
                    rgba[p + 3] = if channels == 4 { sample(3) } else { 255 };
                }
                _ => return Err("Invalid PNG color type".into()),
            }
        }
        accept(w, h, y, &rgba)?;
    }
    if reader.next_row().map_err(|e| e.to_string())?.is_some() {
        return Err("Unexpected PNG row".into());
    }
    reader.finish().map_err(|e| e.to_string())?;
    Ok((w, h))
}
