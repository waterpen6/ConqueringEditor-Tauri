
use std::path::Path;

pub(crate) fn density(name: &str) -> u32 {
    if name.ends_with("@2x.webp") { 2 } else { 1 }
}

pub(crate) fn name(map_id: u32, index: u32, density: u32) -> String {
    let suffix = if density == 2 { "@2x" } else { "" };
    format!("map{map_id}_{index}{suffix}.webp")
}

pub(crate) fn resolve(root: &Path, map_id: u32, index: u32) -> String {
    let hd = name(map_id, index, 2);
    if root.join(&hd).is_file() { hd } else { name(map_id, index, 1) }
}

pub(crate) fn index(name: &str, map_id: u32) -> Option<u32> {
    let stem = name.strip_prefix(&format!("map{map_id}_"))?.strip_suffix(".webp")?;
    let stem = stem.strip_suffix("@2x").unwrap_or(stem);
    let index = stem.parse::<u32>().ok()?;
    (index > 0 && index.to_string() == stem).then_some(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn density_does_not_change_tile_identity() {
        for density_value in [1, 2] {
            let file = name(7, 19, density_value);
            assert_eq!(index(&file, 7), Some(19));
            assert_eq!(density(&file), density_value);
        }
        for file in ["map7_0.webp", "map7_01.webp", "map7_1@3x.webp", "map8_1@2x.webp"] {
            assert_eq!(index(file, 7), None);
        }
    }
}
