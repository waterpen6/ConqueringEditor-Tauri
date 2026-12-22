use image::{DynamicImage, ImageFormat};




pub(crate) fn decode(bytes: &[u8]) -> Result<DynamicImage, String> {
    let features = webp::BitstreamFeatures::new(bytes)
        .ok_or_else(|| "WebP 文件头无效".to_owned())?;
    if features.has_animation() {
        return image::load_from_memory_with_format(bytes, ImageFormat::WebP)
            .map_err(|error| error.to_string());
    }
    webp::Decoder::new(bytes).decode().map(|image| image.to_image())
        .ok_or_else(|| "WebP 像素数据无法完整解码".to_owned())
}

#[cfg(test)]
mod tests {
    #[test]
    fn lossless_pixels_and_transparency_are_preserved() {
        use image::{ExtendedColorType, ImageEncoder, Rgba, RgbaImage};
        let pixels = RgbaImage::from_fn(512, 512, |x, y|
            Rgba([x as u8, y as u8, (x ^ y) as u8, ((x + y) % 256) as u8]));
        let mut bytes = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
            .write_image(pixels.as_raw(), 512, 512, ExtendedColorType::Rgba8).unwrap();
        assert_eq!(super::decode(&bytes).unwrap().to_rgba8(), pixels);
        bytes.truncate(bytes.len() / 2);
        assert!(super::decode(&bytes).is_err());
    }
}
