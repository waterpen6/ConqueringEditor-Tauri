use adapters::{inspect_native_map_visual_manifest, parse_native_package_manifest_v3,
    render_native_map_visual_area_mask_region, NativeMapVisualGeometry, NativeMapVisualMetadata};
use domain::{CanonicalRect, MapVisualAreaMaskRegion};
use serde::Deserialize;
use std::{collections::BTreeMap, error::Error, fs, path::PathBuf};

#[derive(Deserialize)]
struct Area { id: u32, bounds: CanonicalRect }

fn main() -> Result<(), Box<dyn Error>> {
    let root = PathBuf::from(std::env::args().nth(1).ok_or("Pass a native package directory")?);
    let output = PathBuf::from(std::env::args().nth(2).ok_or("Pass an evidence directory")?);
    fs::create_dir_all(&output)?;
    let package = parse_native_package_manifest_v3(&fs::read(root.join("manifest.json"))?)
        .map_err(|error| format!("{error:?}"))?;
    for map in package.maps {
        let areas: Vec<Area> = serde_json::from_slice(&fs::read(root.join(format!("maps/{}/areas.json", map.map_id)))?)?;
        let geometry = NativeMapVisualGeometry {
            wrap_x: map.wrap_x() == Some(true),
            metadata: NativeMapVisualMetadata { map_id: map.map_id, width: map.width, height: map.height, area_count: map.area_count },
            area_bounds: areas.into_iter().map(|area| (area.id, area.bounds)).collect::<BTreeMap<_, _>>(),
        };
        let manifest = inspect_native_map_visual_manifest(&root, &geometry.metadata)
            .map_err(|error| format!("{error:?}"))?;
        let mut partial_alpha = 0usize;
        let mut frame_count = 0usize;
        for atlas in &manifest.area_atlases {
            let texture = image::open(root.join(&atlas.asset_key))?.to_rgba8();
            for frame in &atlas.frames {
                frame_count += 1;
                let mut covered = 0;
                for y in frame.y..frame.y + frame.height {
                    for x in frame.x..frame.x + frame.width {
                        let alpha = texture.get_pixel(x, y)[3];
                        covered += usize::from(alpha > 0);
                        partial_alpha += usize::from(alpha > 0 && alpha < 255);
                    }
                }
                if covered == 0 { return Err(format!("Empty area frame {}", frame.area_id).into()); }
            }
        }
        for id in [0, 86, 500] {
            let bounds = geometry.area_bounds.get(&id).ok_or("Missing verification area")?;
            let left = (bounds.x as u32).saturating_sub(16);
            let top = (bounds.y as u32).saturating_sub(16);
            let width = ((bounds.width as u32) + 32).min(map.width - left);
            let height = ((bounds.height as u32) + 32).min(map.height - top);
            let region = MapVisualAreaMaskRegion { left, top, width, height, sample_step: 1 };
            let bytes = render_native_map_visual_area_mask_region(&root, &geometry, &region)
                .map_err(|error| format!("{error:?}"))?;
            let mut alpha_pixels = 0;
            let mask = image::RgbaImage::from_fn(width, height, |x, y| {
                let index = ((y * width + x) * 2) as usize;
                let packed = u16::from_le_bytes([bytes[index], bytes[index + 1]]);
                let alpha = if (packed & 0x0fff) == id as u16 + 1 { ((packed >> 12) * 17) as u8 } else { 0 };
                alpha_pixels += usize::from(alpha > 0 && alpha < 255);
                image::Rgba([0, 180, 190, alpha])
            });
            if alpha_pixels == 0 { return Err(format!("No antialias coverage for area {id}").into()); }
            mask.save(output.join(format!("area-{id}-mask.png")))?;
            let proof = image::RgbImage::from_fn(width, height, |x, y| {
                let alpha = u32::from(mask.get_pixel(x, y)[3]);
                image::Rgb([0u8, 180, 190].map(|channel| ((u32::from(channel) * alpha + 255 * (255 - alpha) + 127) / 255) as u8))
            });
            image::imageops::resize(&proof, width * 3, height * 3, image::imageops::FilterType::Nearest)
                .save(output.join(format!("area-{id}-mask-proof.png")))?;
            fs::write(output.join(format!("area-{id}-mask.bin")), bytes)?;
            fs::write(output.join(format!("area-{id}-region.json")), serde_json::to_vec(&region)?)?;
        }
        println!("map={} backgrounds={} atlas_pages={} frames={} partial_alpha_pixels={}", map.map_id,
            manifest.background_tiles.len(), manifest.area_atlases.len(), frame_count, partial_alpha);
    }
    Ok(())
}
