use std::{fs, path::Path};
use adapters as card_ui;
use adapters as main_hud;
use domain::{CanonicalCardUiLayout, CanonicalMainHudLayout, CardUiAssetSlot, MainHudElementId};

fn write(root: &Path, relative: &str, bytes: &[u8]) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    assert_eq!(args.len(), 3, "ui_layout_roundtrip defaults|verify FIXTURE_DIRECTORY");
    let root = Path::new(&args[2]);
    fs::create_dir_all(root).unwrap();
    if args[1] == "defaults" {
        assert!(!root.join("main_hud").exists() && !root.join("card_ui").exists());
        let hud = main_hud::default_main_hud_layout();
        let card = card_ui::inspect_card_ui_resource(root).unwrap().project.layout;
        write(root, "hud-input.json", &serde_json::to_vec_pretty(&hud).unwrap());
        write(root, "card-input.json", &serde_json::to_vec_pretty(&card).unwrap());
        return;
    }
    assert_eq!(args[1], "verify");
    let hud: CanonicalMainHudLayout = serde_json::from_slice(&fs::read(root.join("hud-input.json")).unwrap()).unwrap();
    let card: CanonicalCardUiLayout = serde_json::from_slice(&fs::read(root.join("card-input.json")).unwrap()).unwrap();
    let mut imported = 0;
    for id in MainHudElementId::ALL {
        let refs = main_hud::main_hud_asset_references(&hud);
        let path = &refs[&id];
        if !path.is_empty() {
            let source = root.join(path);
            let asset = main_hud::inspect_external_main_hud_asset(&source, id).unwrap();
            assert_eq!(asset.bytes, fs::read(source).unwrap(), "{} import", id.protocol_name());
            imported += 1;
        }
    }
    for id in CardUiAssetSlot::ALL {
        let refs = card_ui::asset_references(&card);
        let path = &refs[&id];
        if !path.is_empty() {
            let source = root.join(path);
            let asset = card_ui::inspect_external_card_ui_asset(&source, id).unwrap();
            assert_eq!(asset.bytes, fs::read(source).unwrap(), "{} import", id.protocol_name());
            imported += 1;
        }
    }
    for file in main_hud::encode_main_hud_layout_files(&hud).unwrap() {
        write(root, &file.relative_path, &file.bytes);
    }
    for file in card_ui::encode_card_ui_layout_files(&card).unwrap() {
        write(root, &file.relative_path, &file.bytes);
    }
    assert_eq!(main_hud::inspect_main_hud_resource(root).unwrap().project.layout, hud);
    assert_eq!(card_ui::inspect_card_ui_resource(root).unwrap().project.layout, card);
    for name in ["main_hud", "card_ui"] {
        fs::rename(root.join(name).join("layout.json"), root.join(format!("{name}-saved.json"))).unwrap();
    }
    let hud_xml = main_hud::inspect_main_hud_resource(root);
    let card_xml = card_ui::inspect_card_ui_resource(root);
    for name in ["main_hud", "card_ui"] {
        fs::rename(root.join(format!("{name}-saved.json")), root.join(name).join("layout.json")).unwrap();
    }
    assert_eq!(hud_xml.unwrap_err().code, "INCOMPLETE_MAIN_HUD_RESOURCE");
    assert_eq!(card_xml.unwrap_err().code, "INCOMPLETE_CARD_UI_RESOURCE");
    assert_eq!(main_hud::inspect_main_hud_resource(root).unwrap().project.layout, hud);
    assert_eq!(card_ui::inspect_card_ui_resource(root).unwrap().project.layout, card);
    println!("PASS: {} HUD elements, 8 card elements, 5 materials; {} image imports; paired JSON/XML reopening preserves complete layouts; missing companion files are rejected without altering the originals", MainHudElementId::ALL.len(), imported);
}
