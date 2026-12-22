use std::{fs, time::{SystemTime, UNIX_EPOCH}};
use image::{ImageEncoder, Rgba, RgbaImage, imageops::FilterType};

#[test]
fn parallel_manifest_inspection_still_rejects_cross_page_duplicates() {
    let root = std::env::temp_dir().join(format!("native-manifest-{}-{}",
        std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&root).unwrap();
    let mut pixels = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut pixels)
        .write_image(RgbaImage::new(1024, 1024).as_raw(), 1024, 1024, image::ExtendedColorType::Rgba8).unwrap();
    for page in 1..=2 {
        fs::write(root.join(format!("m1_zone1_{page}.webp")), &pixels).unwrap();
        fs::write(root.join(format!("m1_zone1_{page}.xml")), format!(
            "<Texture name='m1_zone1_{page}.webp'/><Images><Image name='0000.png' x='0' y='0' w='8' h='8' refx='0' refy='0'/></Images>"
        )).unwrap();
    }
    let map = adapters::NativeMapVisualMetadata { map_id: 1, width: 1000, height: 500, area_count: 1 };
    assert!(adapters::inspect_native_map_visual_manifest(&root, &map).unwrap_err().message.contains("重复声明"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn legacy_overview_is_pixel_exact_and_does_not_change_the_working_copy() {
    for density in [1, 2] {
        let root = std::env::temp_dir().join(format!("native-overview-{}-{}-{density}",
            std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&root).unwrap();
        let mut expected = RgbaImage::new(250, 125);
        let mut originals = Vec::new();
        for index in 1..=2 {
            let size = 512 * density;
            let pixels = RgbaImage::from_fn(size, size, |x, y|
                Rgba([(x % 251) as u8, (y % 239) as u8, (index * 71) as u8, 255]));
            let content = image::imageops::crop_imm(&pixels, 6 * density, 6 * density, 500 * density, 500 * density).to_image();
            let scaled = image::imageops::resize(&content, 125, 125, FilterType::Lanczos3);
            image::imageops::replace(&mut expected, &scaled, i64::from((index - 1) * 125), 0);
            let mut bytes = Vec::new();
            image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
                .write_image(pixels.as_raw(), size, size, image::ExtendedColorType::Rgba8).unwrap();
            let name = format!("map1_{index}{}.webp", if density == 2 { "@2x" } else { "" });
            fs::write(root.join(&name), &bytes).unwrap();
            originals.push((name, bytes));
        }
        let map = adapters::NativeMapVisualMetadata { map_id: 1, width: 1000, height: 500, area_count: 0 };
        let manifest = adapters::inspect_native_map_visual_manifest(&root, &map).unwrap();
        let overview = manifest.overview.unwrap();
        assert_eq!((overview.pixel_width, overview.pixel_height), (250, 125));
        let bytes = adapters::read_native_map_visual_asset(&root, &map, &overview.asset_key).unwrap();
        assert_eq!(image::load_from_memory(&bytes).unwrap().to_rgba8(), expected);
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
        for (name, bytes) in &originals { assert_eq!(fs::read(root.join(name)).unwrap(), *bytes); }
        
        let supplied = root.join(&overview.asset_key);
        fs::create_dir_all(supplied.parent().unwrap()).unwrap();
        fs::write(&supplied, b"damaged").unwrap();
        assert!(adapters::inspect_native_map_visual_manifest(&root, &map).is_err());
        assert!(adapters::read_native_map_visual_asset(&root, &map, &overview.asset_key).is_err());
        assert_eq!(fs::read(supplied).unwrap(), b"damaged");
        fs::remove_dir_all(root).unwrap();
    }
}
