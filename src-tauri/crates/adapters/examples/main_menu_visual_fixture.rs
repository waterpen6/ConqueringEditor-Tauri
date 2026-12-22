use std::{fs, path::Path};
use adapters::*;
use domain::{CanonicalMainMenuLayout, MainMenuElementId};

fn write(root: &Path, name: &str, bytes: &[u8]) {
    let path = root.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    assert_eq!(args.len(), 4, "main_menu_visual_fixture SOURCE_ASSETS MARKER_FIXTURE OUTPUT");
    let source = Path::new(&args[1]);
    let markers = Path::new(&args[2]);
    let root = Path::new(&args[3]);
    fs::create_dir_all(root).unwrap();
    for name in CAMPAIGN_CARD_ATLAS_FILES.into_iter().chain(MAIN_MENU_AUX_ATLAS_FILES)
        .chain(MAIN_MENU_TITLE_ATLAS_FILES).chain([MAIN_MENU_LAYOUT_PATH]) {
        if source.join(name).is_file() { write(root, name, &fs::read(source.join(name)).unwrap()); }
    }
    let manifest: serde_json::Value = serde_json::from_slice(&fs::read(markers.join("manifest.json")).unwrap()).unwrap();
    let items = manifest.as_array().unwrap();
    let mut layout = CanonicalMainMenuLayout::default();
    let mut report = Vec::new();
    for (index, element) in layout.elements.iter_mut().enumerate() {
        let marker = markers.join(items[index]["asset"].as_str().unwrap());
        if element.id == MainMenuElementId::Title {
            for file in generate_main_menu_title_atlas_files(&marker, root,
                &inspect_main_menu_title_atlases(root).unwrap()).unwrap() {
                write(root, &file.relative_path, &file.bytes);
            }
            element.x = 190; element.y = 56; element.width = 300; element.height = 64;
        } else {
            for file in generate_main_menu_element_visual_files(Some(&marker), element.id, source,
                root, &inspect_campaign_card_atlases(root).unwrap()).unwrap() {
                write(root, &file.relative_path, &file.bytes);
            }
            element.x = 50 + ((index - 1) % 4) as i32 * 265;
            element.y = 180 + ((index - 1) / 4) as i32 * 170;
            element.width = 160; element.height = 100;
        }
        report.push(serde_json::json!({"id": element.id, "color": items[index]["color"], "layout": element}));
    }
    let file = generate_main_menu_layout_file(root, &inspect_main_menu_title_atlases(root).unwrap(), &layout).unwrap();
    write(root, &file.relative_path, &file.bytes);
    assert_eq!(inspect_main_menu_title_atlases(root).unwrap().project.layout, layout);
    write(root.parent().unwrap(), "menu-manifest.json", &serde_json::to_vec_pretty(&report).unwrap());
    println!("PASS: 9 menu elements imported, resized, repositioned and reopened through production adapters");
}
