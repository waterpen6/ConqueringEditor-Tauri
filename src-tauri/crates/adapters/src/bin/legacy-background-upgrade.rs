use std::{fs, path::PathBuf};
use image::{codecs::webp::WebPEncoder, ExtendedColorType, ImageEncoder, RgbaImage};
use sha2::{Digest, Sha256};


#[path = "../native_source/pkm.rs"]
mod pkm;
mod support {
    pub const MAX_IMAGE_DIMENSION: u32 = 1024;
    pub const MAX_IMAGE_PIXELS: u64 = 1024 * 1024;
    pub fn invalid(message: impl Into<String>) -> domain::CommandError {
        domain::CommandError::new("INVALID_LEGACY_BACKGROUND", message, false)
    }
    pub fn limit(message: impl Into<String>) -> domain::CommandError { invalid(message) }
}

fn encode(image: &RgbaImage) -> Vec<u8> {
    let mut bytes = Vec::new();
    WebPEncoder::new_lossless(&mut bytes).write_image(
        image.as_raw(), image.width(), image.height(), ExtendedColorType::Rgba8,
    ).unwrap();
    assert_eq!(image::load_from_memory(&bytes).unwrap().to_rgba8(), *image);
    bytes
}

fn quarter(source: &RgbaImage, x: u32, y: u32) -> RgbaImage {
    
    
    
    RgbaImage::from_fn(512, 512, |px, py| {
        let sx = 12 + x * 500 + px.saturating_sub(6).min(499);
        let sy = 12 + y * 500 + py.saturating_sub(6).min(499);
        *source.get_pixel(sx, sy)
    })
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    assert_eq!(args.len(), 4, "legacy-background-upgrade <source-assets> <new-output> <world-width> <world-height>");
    let root = PathBuf::from(&args[0]);
    let output = PathBuf::from(&args[1]);
    let width: u32 = args[2].parse().unwrap();
    let height: u32 = args[3].parse().unwrap();
    assert!(width > 0 && height > 0 && width % 1000 == 0 && height % 1000 == 0);
    assert!(!output.exists(), "refusing to replace an existing migration output");
    fs::create_dir_all(&output).unwrap();
    let source_columns = width / 1000;
    let target_columns = width / 500;
    let count = source_columns * (height / 1000);
    let mut receipt = Vec::new();
    for index in 1..=count {
        let name = format!("map1_{index}@2x.pkm");
        let bytes = fs::read(root.join(&name)).unwrap();
        let decoded = pkm::decode_pkm_etc1(&bytes).unwrap();
        assert_eq!(decoded.dimensions(), (1024, 1024));
        let mut targets = Vec::new();
        for dy in 0..2 {
            for dx in 0..2 {
                let column = (index - 1) % source_columns * 2 + dx;
                let row = (index - 1) / source_columns * 2 + dy;
                let target = format!("map1_{}.webp", row * target_columns + column + 1);
                let cropped = quarter(&decoded, dx, dy);
                for y in 0..500 {
                    for x in 0..500 {
                        assert_eq!(cropped.get_pixel(x + 6,y + 6), decoded.get_pixel(12 + dx * 500 + x,12 + dy * 500 + y));
                    }
                }
                let encoded = encode(&cropped);
                fs::write(output.join(&target), &encoded).unwrap();
                assert_eq!(fs::read(output.join(&target)).unwrap(), encoded);
                targets.push(serde_json::json!({"path":target,"sha256":format!("{:x}",Sha256::digest(&encoded))}));
            }
        }
        receipt.push(serde_json::json!({"source":name,"sourceSha256":format!("{:x}",Sha256::digest(&bytes)),"targets":targets}));
        if index % 32 == 0 { eprintln!("converted {index}/{count}"); }
    }
    fs::write(output.join("migration-receipt.json"),serde_json::to_vec_pretty(&serde_json::json!({
        "version":1,"worldTileSizeBefore":1000,"worldTileSizeAfter":500,
        "sourcePixelComparison":true,"losslessEncodeReadback":true,"files":receipt,
    })).unwrap()).unwrap();
    println!("{}: {count} original tiles converted without changing content pixels", output.display());
}
