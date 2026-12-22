use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Cursor, ErrorKind, Write},
    path::{Path, PathBuf},
};

use domain::{
    CanonicalCardUiAsset, CanonicalCardUiElement, CanonicalCardUiElements, CanonicalCardUiLayout,
    CanonicalCardUiMaterials, CanonicalCardUiProject, CanonicalCardUiStat, CanonicalCardUiStats,
    CanonicalCardUiTitle, CardUiAssetSlot, CardUiMaterialMode, CardUiTitleLayer, CommandError,
};
use image::{ImageFormat, ImageReader};
use quick_xml::{
    events::{BytesDecl, BytesEnd, BytesStart, Event},
    Reader, Writer,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::managed_image_preview::{render_exact_frozen_image_preview, FrozenImagePreviewSource};
use crate::source_game_ui_preview::{
    render_source_atlas_anchored_composition_preview, render_source_atlas_composition_preview,
    render_source_atlas_layered_composition_preview, render_source_atlas_sprite_preview,
    render_source_image_backed_atlas_cropped_composition_preview,
    render_source_image_region_cleared_preview, render_source_image_region_preview,
    ImageBackedAtlasPreview,
};

pub const CARD_UI_DIRECTORY: &str = "card_ui";
pub const CARD_UI_JSON_PATH: &str = "card_ui/layout.json";
pub const CARD_UI_XML_PATH: &str = "card_ui/layout.xml";
pub const CARD_UI_BOARD_WIDTH: u16 = 640;
pub const CARD_UI_BOARD_HEIGHT: u16 = 320;
pub const CARD_UI_TITLE_WIDTH: u32 = 202;
pub const CARD_UI_TITLE_HEIGHT: u32 = 36;
pub const CARD_UI_TITLE_MAX_ID: u8 = 127;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CardUiPreviewDecoration {
    Technology,
    TechnologyRequirement,
    Medal,
    MedalAdd,
    NumericFont,
    NumericFontLarge,
}

const MAX_LAYOUT_BYTES: u64 = 1024 * 1024;
const MAX_IMAGE_BYTES: u64 = 20 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 128 * 1024 * 1024;
const MAX_CARD_UI_FILES: usize = 128;
const MAX_TITLE_ASSET_FILES: usize = 256;
const MAX_IMAGE_DIMENSION: u32 = 8_192;
const MAX_IMAGE_PIXELS: u64 = 16_777_216;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardUiFileContract {
    pub relative_path: String,
    pub sha256: String,
    pub byte_length: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardUiResourceContract {
    pub initialized: bool,
    pub files: BTreeMap<String, CardUiFileContract>,
}

impl CardUiResourceContract {
    pub fn file_names(&self) -> Vec<String> {
        self.files.keys().cloned().collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardUiInspection {
    pub contract: CardUiResourceContract,
    pub project: CanonicalCardUiProject,
}

pub fn card_ui_inspection_fingerprint(inspection: &CardUiInspection) -> String {
    let mut digest = Sha256::new();
    digest.update(b"card-ui-source/v1\0");
    digest.update([u8::from(inspection.contract.initialized)]);
    for (path, file) in &inspection.contract.files {
        update_fingerprint_field(&mut digest, path.as_bytes());
        update_fingerprint_field(&mut digest, file.relative_path.as_bytes());
        digest.update(file.byte_length.to_be_bytes());
        update_fingerprint_field(&mut digest, file.sha256.as_bytes());
    }
    digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardUiStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardUiExternalAsset {
    pub relative_path: String,
    pub bytes: Vec<u8>,
    pub asset: CanonicalCardUiAsset,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardUiExternalTitleAssets {
    pub background: CardUiExternalAsset,
    pub text: CardUiExternalAsset,
}

struct CardUiTitleInventory {
    files: BTreeMap<String, CardUiFileContract>,
    assets: BTreeMap<String, CanonicalCardUiAsset>,
    total_bytes: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename = "cardUi", deny_unknown_fields)]
struct XmlLayout {
    #[serde(rename = "@version")]
    version: u8,
    #[serde(rename = "@width")]
    width: u16,
    #[serde(rename = "@height")]
    height: u16,
    #[serde(rename = "@materialMode")]
    material_mode: String,
    elements: XmlElements,
    materials: XmlMaterials,
    title: XmlTitle,
    stats: XmlStats,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct XmlElements {
    #[serde(rename = "element")]
    values: Vec<XmlElement>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct XmlElement {
    #[serde(rename = "@id")]
    id: String,
    #[serde(rename = "@x")]
    x: i16,
    #[serde(rename = "@y")]
    y: i16,
    #[serde(rename = "@width")]
    width: u16,
    #[serde(rename = "@height")]
    height: u16,
    #[serde(rename = "@rotation")]
    rotation: i16,
    #[serde(rename = "@lockAspect")]
    lock_aspect: String,
    #[serde(rename = "@visible", default)]
    visible: Option<String>,
    #[serde(rename = "@asset")]
    asset: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct XmlMaterials {
    #[serde(rename = "material")]
    values: Vec<XmlMaterial>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct XmlMaterial {
    #[serde(rename = "@type")]
    material_type: String,
    #[serde(rename = "@asset")]
    asset: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct XmlTitle {
    #[serde(rename = "@x")]
    x: i16,
    #[serde(rename = "@y")]
    y: i16,
    #[serde(rename = "@width")]
    width: u16,
    #[serde(rename = "@height")]
    height: u16,
    #[serde(rename = "@fontFamily")]
    font_family: String,
    #[serde(rename = "@fontSize")]
    font_size: u8,
    #[serde(rename = "@color")]
    color: String,
    #[serde(rename = "@strokeColor")]
    stroke_color: String,
    #[serde(rename = "@strokeWidth")]
    stroke_width: u8,
    #[serde(rename = "@shadowColor")]
    shadow_color: String,
    #[serde(rename = "@shadowX")]
    shadow_x: i8,
    #[serde(rename = "@shadowY")]
    shadow_y: i8,
    #[serde(rename = "@shadowBlur")]
    shadow_blur: u8,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct XmlStats {
    #[serde(rename = "stat")]
    values: Vec<XmlStat>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct XmlStat {
    #[serde(rename = "@id")]
    id: String,
    #[serde(rename = "@x")]
    x: i16,
    #[serde(rename = "@y")]
    y: i16,
    #[serde(rename = "@fontSize")]
    font_size: u8,
    #[serde(rename = "@color")]
    color: String,
}

pub fn inspect_card_ui_resource(root: &Path) -> Result<CardUiInspection, CommandError> {
    let root = canonical_directory(root, "Card UI 资产根目录")?;
    let title_inventory = inspect_card_ui_title_inventory(&root)?;
    let card_ui_root = root.join(CARD_UI_DIRECTORY);
    let metadata = match fs::symlink_metadata(&card_ui_root) {
        Ok(metadata) => Some(metadata),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => {
            return Err(invalid(format!("无法读取 Card UI 目录：{error}")));
        }
    };
    if metadata.is_none() {
        return Ok(uninitialized_inspection_with_inventory(title_inventory));
    }
    let metadata = metadata.expect("已验证 Card UI 目录存在");
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(invalid("card_ui 必须是非符号链接目录"));
    }
    let card_ui_root = fs::canonicalize(&card_ui_root)
        .map_err(|error| invalid(format!("无法规范化 Card UI 目录：{error}")))?;
    if card_ui_root.parent() != Some(root.as_path()) {
        return Err(unsafe_path("Card UI 目录越出 WC2 assets 根"));
    }

    let mut files = title_inventory.files;
    let mut bytes_by_path = BTreeMap::new();
    let mut image_assets = title_inventory.assets;
    let mut case_folded = BTreeSet::new();
    let mut total_bytes = title_inventory.total_bytes;
    let mut entries = fs::read_dir(&card_ui_root)
        .map_err(|error| invalid(format!("无法枚举 Card UI 目录：{error}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| invalid(format!("无法枚举 Card UI 目录项：{error}")))?;
    entries.sort_by_key(|entry| entry.file_name());
    if entries.len() > MAX_CARD_UI_FILES {
        return Err(invalid("Card UI 目录超过 128 个文件上限"));
    }

    for entry in entries {
        let file_name = entry
            .file_name()
            .into_string()
            .map_err(|_| invalid("Card UI 文件名必须是 UTF-8"))?;
        validate_inventory_file_name(&file_name)?;
        if !case_folded.insert(file_name.to_lowercase()) {
            return Err(invalid("Card UI 目录含大小写折叠后重复的文件名"));
        }
        let metadata = fs::symlink_metadata(entry.path())
            .map_err(|error| invalid(format!("无法读取 Card UI 文件 {file_name}：{error}")))?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(invalid(format!("Card UI 目录只允许普通文件：{file_name}")));
        }
        let relative_path = format!("{CARD_UI_DIRECTORY}/{file_name}");
        let maximum = if matches!(relative_path.as_str(), CARD_UI_JSON_PATH | CARD_UI_XML_PATH) {
            MAX_LAYOUT_BYTES
        } else {
            MAX_IMAGE_BYTES
        };
        if metadata.len() > maximum {
            return Err(invalid(format!("{relative_path} 超过安全读取上限")));
        }
        total_bytes = total_bytes
            .checked_add(metadata.len())
            .ok_or_else(|| invalid("Card UI 资源总大小溢出"))?;
        if total_bytes > MAX_TOTAL_BYTES {
            return Err(invalid("Card UI 资源总大小超过 128 MiB 上限"));
        }
        let canonical = fs::canonicalize(entry.path())
            .map_err(|error| invalid(format!("无法规范化 {relative_path}：{error}")))?;
        if canonical.parent() != Some(card_ui_root.as_path()) {
            return Err(unsafe_path(format!("{relative_path} 越出 card_ui 目录")));
        }
        let bytes = fs::read(&canonical)
            .map_err(|error| invalid(format!("无法读取 {relative_path}：{error}")))?;
        if relative_path != CARD_UI_JSON_PATH && relative_path != CARD_UI_XML_PATH {
            let asset = inspect_image_bytes(&relative_path, &bytes)?;
            image_assets.insert(relative_path.clone(), asset);
        }
        files.insert(
            relative_path.clone(),
            CardUiFileContract {
                relative_path: relative_path.clone(),
                sha256: sha256_hex(&bytes),
                byte_length: metadata.len(),
            },
        );
        bytes_by_path.insert(relative_path, bytes);
    }

    let json = bytes_by_path.get(CARD_UI_JSON_PATH);
    let xml = bytes_by_path.get(CARD_UI_XML_PATH);
    let initialized = match (json, xml) {
        (None, None) => false,
        (Some(_), Some(_)) => true,
        _ => {
            return Err(CommandError::new(
                "INCOMPLETE_CARD_UI_RESOURCE",
                "Card UI 必须同时提供 layout.json 与 layout.xml",
                false,
            ));
        }
    };
    let layout = if initialized {
        let json_layout = parse_card_ui_json(json.expect("已验证 JSON 存在"))?;
        let xml_layout = parse_card_ui_xml(xml.expect("已验证 XML 存在"))?;
        if json_layout != xml_layout {
            return Err(CommandError::new(
                "CARD_UI_LAYOUT_DIVERGED",
                "card_ui/layout.json 与 layout.xml 的规范语义不一致",
                false,
            ));
        }
        json_layout
    } else {
        default_card_ui_layout()
    };

    let references = asset_references(&layout);
    for (slot, path) in &references {
        if !path.is_empty() && !image_assets.contains_key(path) {
            return Err(invalid(format!(
                "Card UI 槽位 {} 引用了不存在的图片 {path}",
                slot.protocol_name()
            )));
        }
    }
    let mut assets = image_assets.into_values().collect::<Vec<_>>();
    for asset in &mut assets {
        asset.referenced_by = references
            .iter()
            .filter_map(|(slot, path)| (path == &asset.path).then_some(*slot))
            .collect();
    }
    assets.sort_by(|left, right| left.path.cmp(&right.path));

    Ok(CardUiInspection {
        contract: CardUiResourceContract { initialized, files },
        project: CanonicalCardUiProject {
            initialized,
            layout,
            assets,
        },
    })
}

fn inspect_card_ui_title_inventory(root: &Path) -> Result<CardUiTitleInventory, CommandError> {
    let mut files = BTreeMap::new();
    let mut assets = BTreeMap::new();
    let mut pairs = BTreeMap::<u8, BTreeSet<CardUiTitleLayer>>::new();
    let mut total_bytes = 0u64;
    let entries = fs::read_dir(root)
        .map_err(|error| invalid(format!("无法枚举 Card UI 标题资源：{error}")))?;

    for entry in entries {
        let entry =
            entry.map_err(|error| invalid(format!("无法读取 Card UI 标题资源目录项：{error}")))?;
        let file_name = entry
            .file_name()
            .into_string()
            .map_err(|_| invalid("Card UI 标题资源文件名必须是 UTF-8"))?;
        let Some((card_id, layer)) = parse_card_ui_title_asset_file_name(&file_name)? else {
            continue;
        };
        if files.len() >= MAX_TITLE_ASSET_FILES {
            return Err(invalid("Card UI 标题资源超过 256 个文件上限"));
        }
        let metadata = fs::symlink_metadata(entry.path())
            .map_err(|error| invalid(format!("无法读取 Card UI 标题资源 {file_name}：{error}")))?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(invalid(format!(
                "Card UI 标题资源必须是非符号链接普通文件：{file_name}"
            )));
        }
        if metadata.len() > MAX_IMAGE_BYTES {
            return Err(invalid_asset(format!("{file_name} 超过 20 MiB 安全上限")));
        }
        total_bytes = total_bytes
            .checked_add(metadata.len())
            .ok_or_else(|| invalid("Card UI 标题资源总大小溢出"))?;
        if total_bytes > MAX_TOTAL_BYTES {
            return Err(invalid("Card UI 标题资源总大小超过 128 MiB 上限"));
        }
        let canonical = fs::canonicalize(entry.path())
            .map_err(|error| invalid(format!("无法规范化 {file_name}：{error}")))?;
        if canonical.parent() != Some(root) {
            return Err(unsafe_path(format!(
                "Card UI 标题资源 {file_name} 越出 WC2 assets 根"
            )));
        }
        let bytes = fs::read(&canonical)
            .map_err(|error| invalid(format!("无法读取 {file_name}：{error}")))?;
        let asset = inspect_title_image_bytes(&file_name, &bytes)?;
        files.insert(
            file_name.clone(),
            CardUiFileContract {
                relative_path: file_name.clone(),
                sha256: asset.sha256.clone(),
                byte_length: asset.byte_length,
            },
        );
        assets.insert(file_name, asset);
        pairs.entry(card_id).or_default().insert(layer);
    }

    for (card_id, layers) in pairs {
        if layers.len() != 2 {
            let missing = if layers.contains(&CardUiTitleLayer::Background) {
                "text"
            } else {
                "background"
            };
            return Err(CommandError::new(
                "INCOMPLETE_CARD_UI_TITLE_ASSETS",
                format!("Card UI 运行时 ID {card_id} 的标题资源不完整，缺少 {missing} 图层"),
                false,
            ));
        }
    }

    Ok(CardUiTitleInventory {
        files,
        assets,
        total_bytes,
    })
}

fn parse_card_ui_title_asset_file_name(
    file_name: &str,
) -> Result<Option<(u8, CardUiTitleLayer)>, CommandError> {
    let (suffix, layer) = if let Some(suffix) = file_name.strip_prefix("card_custom_title_bg_") {
        (suffix, CardUiTitleLayer::Background)
    } else if let Some(suffix) = file_name.strip_prefix("card_custom_title_text_") {
        (suffix, CardUiTitleLayer::Text)
    } else {
        return Ok(None);
    };
    let id_text = suffix.strip_suffix(".png").ok_or_else(|| {
        invalid_asset(format!(
            "Card UI 标题资源文件名不是规范 PNG 路径：{file_name}"
        ))
    })?;
    let card_id = id_text.parse::<u8>().map_err(|_| {
        invalid_asset(format!(
            "Card UI 标题资源文件名包含无效运行时 ID：{file_name}"
        ))
    })?;
    validate_card_ui_title_id(card_id)?;
    if id_text != card_id.to_string() {
        return Err(invalid_asset(format!(
            "Card UI 标题资源运行时 ID 必须使用无前导零十进制形式：{file_name}"
        )));
    }
    Ok(Some((card_id, layer)))
}

pub fn card_ui_title_asset_path(
    card_id: u8,
    layer: CardUiTitleLayer,
) -> Result<String, CommandError> {
    validate_card_ui_title_id(card_id)?;
    let layer = match layer {
        CardUiTitleLayer::Background => "bg",
        CardUiTitleLayer::Text => "text",
    };
    Ok(format!("card_custom_title_{layer}_{card_id}.png"))
}

fn validate_card_ui_title_id(card_id: u8) -> Result<(), CommandError> {
    if card_id > CARD_UI_TITLE_MAX_ID {
        return Err(invalid_asset(format!(
            "Card UI 标题运行时 ID 必须在 0 到 {CARD_UI_TITLE_MAX_ID} 之间"
        )));
    }
    Ok(())
}

pub fn read_card_ui_state_files(
    root: &Path,
    contract: &CardUiResourceContract,
) -> Result<Vec<CardUiStateFile>, CommandError> {
    let inspection = inspect_card_ui_resource(root)?;
    if &inspection.contract != contract {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "Card UI 工作副本的库存、SHA-256 或初始化状态已改变",
            false,
        ));
    }
    let canonical_root = canonical_directory(root, "Card UI 工作副本")?;
    contract
        .files
        .keys()
        .map(|relative_path| {
            let path =
                canonical_root.join(relative_path.replace('/', std::path::MAIN_SEPARATOR_STR));
            let bytes = fs::read(&path)
                .map_err(|error| invalid(format!("无法读取 {relative_path}：{error}")))?;
            Ok(CardUiStateFile {
                relative_path: relative_path.clone(),
                bytes,
            })
        })
        .collect()
}

pub fn render_card_ui_asset_preview(
    root: &Path,
    source_assets_root: &Path,
    expected_contract: &CardUiResourceContract,
    expected_project: &CanonicalCardUiProject,
    slot: CardUiAssetSlot,
) -> Result<Vec<u8>, CommandError> {
    let relative_path = asset_references(&expected_project.layout)
        .get(&slot)
        .filter(|path| !path.is_empty())
        .cloned();
    if let Some(relative_path) = relative_path {
        return render_verified_card_ui_asset(
            root,
            expected_contract,
            expected_project,
            &relative_path,
            &format!("Card UI 槽位 {}", slot.protocol_name()),
        );
    }
    render_original_card_ui_asset(source_assets_root, slot)
}

fn render_original_card_ui_asset(
    source_assets_root: &Path,
    slot: CardUiAssetSlot,
) -> Result<Vec<u8>, CommandError> {
    let label = format!("Card UI 槽位 {} 原游戏素材", slot.protocol_name());
    match slot {
        CardUiAssetSlot::ElementBackground => render_source_image_region_cleared_preview(
            source_assets_root,
            "buycardbg-568h@2x.webp",
            (242, 467, 654, 173),
            &label,
        ),
        CardUiAssetSlot::ElementTabs => {
            render_source_image_backed_atlas_cropped_composition_preview(
                source_assets_root,
                ImageBackedAtlasPreview {
                    background_path: "board_paper-640h@2x.webp",
                    xml_path: "cardtex_hd.xml",
                    canvas_size: (640, 320),
                    background_size: (640, 202),
                    covered_top: 14,
                    placements: &[
                        ("label_groundforces.png", 0, 370, 136, 140, 25, 188, 77, 63),
                        ("label_navy.png", 0, 367, 136, 140, 100, 188, 77, 63),
                        ("label_airforces.png", 0, 368, 136, 140, 174, 188, 77, 63),
                        ("label_development.png", 0, 368, 135, 140, 250, 188, 77, 63),
                        ("label_strategy.png", 0, 370, 135, 140, 324, 188, 77, 63),
                    ],
                    label: &label,
                },
            )
        }
        CardUiAssetSlot::ElementCardList => render_source_atlas_layered_composition_preview(
            source_assets_root,
            "cardtex_hd.xml",
            599,
            150,
            &[
                ("card_common.png", 110, -6, 111, 162),
                ("card_armour.png", 113, 7, 101, 117),
                ("card_common.png", 223, -6, 111, 162),
                ("card_artillery.png", 226, 7, 101, 117),
                ("card_common.png", 336, -6, 111, 162),
                ("card_rocketlaunch.png", 339, 7, 101, 117),
                ("card_common.png", 449, -6, 111, 162),
                ("card_tank.png", 452, 7, 101, 117),
            ],
            &label,
        ),
        CardUiAssetSlot::ElementCardSlot => render_source_atlas_layered_composition_preview(
            source_assets_root,
            "cardtex_hd.xml",
            100,
            150,
            &[
                ("card_common.png", -3, -6, 111, 162),
                ("card_infantry.png", 0, 7, 101, 117),
            ],
            &label,
        ),
        CardUiAssetSlot::ElementDescription => render_source_image_region_preview(
            source_assets_root,
            "buycardbg-568h@2x.webp",
            (242, 467, 654, 173),
            &label,
        ),
        CardUiAssetSlot::ElementResources => render_source_atlas_sprite_preview(
            source_assets_root,
            "ui1_hd.xml",
            "asset_board.png",
            &label,
        ),
        CardUiAssetSlot::ElementBack => render_source_atlas_composition_preview(
            source_assets_root,
            "ui1_hd.xml",
            32,
            30,
            &[
                ("buttonboard_gray.png", 0, 2, 32, 26),
                ("buttontext_back.png", 5, 3, 22, 24),
            ],
            &label,
        ),
        CardUiAssetSlot::ElementConfirm => render_source_atlas_composition_preview(
            source_assets_root,
            "ui1_hd.xml",
            32,
            30,
            &[
                ("buttonboard_green.png", 1, 2, 30, 26),
                ("buttontext_ok.png", 5, 3, 22, 24),
            ],
            &label,
        ),
        CardUiAssetSlot::MaterialArmy => render_source_atlas_sprite_preview(
            source_assets_root,
            "cardtex_hd.xml",
            "card_template_army.png",
            &label,
        ),
        CardUiAssetSlot::MaterialNavy => render_source_atlas_sprite_preview(
            source_assets_root,
            "cardtex_hd.xml",
            "card_template_navy.png",
            &label,
        ),
        CardUiAssetSlot::MaterialAirforce => render_source_atlas_sprite_preview(
            source_assets_root,
            "cardtex_hd.xml",
            "card_template_airforce.png",
            &label,
        ),
        CardUiAssetSlot::MaterialDevelopment => render_source_atlas_sprite_preview(
            source_assets_root,
            "cardtex_hd.xml",
            "card_template_development.png",
            &label,
        ),
        CardUiAssetSlot::MaterialStrategy => render_source_atlas_sprite_preview(
            source_assets_root,
            "cardtex_hd.xml",
            "card_template_strategy.png",
            &label,
        ),
    }
}

pub fn materialize_original_card_ui_asset(
    source_assets_root: &Path,
    slot: CardUiAssetSlot,
) -> Result<CardUiExternalAsset, CommandError> {
    let relative_path = format!("{CARD_UI_DIRECTORY}/{}.png", slot.file_stem());
    let bytes = render_original_card_ui_asset(source_assets_root, slot)?;
    let mut asset = inspect_image_bytes(&relative_path, &bytes)?;
    asset.referenced_by = vec![slot];
    Ok(CardUiExternalAsset {
        relative_path,
        bytes,
        asset,
    })
}

pub fn render_card_ui_decoration_preview(
    source_assets_root: &Path,
    decoration: CardUiPreviewDecoration,
) -> Result<Vec<u8>, CommandError> {
    match decoration {
        CardUiPreviewDecoration::Technology => render_source_atlas_anchored_composition_preview(
            source_assets_root,
            "ui1_hd.xml",
            &["technology_board.png", "technology_3.png"],
            "Card UI 科技等级原游戏素材",
        ),
        CardUiPreviewDecoration::TechnologyRequirement => {
            render_source_atlas_anchored_composition_preview(
                source_assets_root,
                "ui1_hd.xml",
                &["mark_techrequest.png", "technology_4.png"],
                "Card UI 科技门槛原游戏素材",
            )
        }
        CardUiPreviewDecoration::Medal => render_source_atlas_sprite_preview(
            source_assets_root,
            "ui2_hd.xml",
            "player_medal.png",
            "Card UI 勋章栏原游戏素材",
        ),
        CardUiPreviewDecoration::MedalAdd => render_source_atlas_anchored_composition_preview(
            source_assets_root,
            "ui2_hd.xml",
            &["buymedalbutton.png", "buymedalbutton_add.png"],
            "Card UI 购买勋章按钮原游戏素材",
        ),
        CardUiPreviewDecoration::NumericFont => render_source_image_region_preview(
            source_assets_root,
            "num3_hd.png",
            (0, 0, 128, 64),
            "Card UI 数字字体原游戏素材",
        ),
        CardUiPreviewDecoration::NumericFontLarge => render_source_image_region_preview(
            source_assets_root,
            "num4_hd.png",
            (0, 0, 256, 256),
            "回合收入数字字体原游戏素材",
        ),
    }
}

pub fn render_card_ui_title_asset_preview(
    root: &Path,
    expected_contract: &CardUiResourceContract,
    expected_project: &CanonicalCardUiProject,
    card_id: u8,
    layer: CardUiTitleLayer,
) -> Result<Vec<u8>, CommandError> {
    let relative_path = card_ui_title_asset_path(card_id, layer)?;
    let layer_label = match layer {
        CardUiTitleLayer::Background => "background",
        CardUiTitleLayer::Text => "text",
    };
    render_verified_card_ui_asset(
        root,
        expected_contract,
        expected_project,
        &relative_path,
        &format!("Card UI 运行时 ID {card_id} 标题 {layer_label} 图层"),
    )
}

fn render_verified_card_ui_asset(
    root: &Path,
    contract: &CardUiResourceContract,
    project: &CanonicalCardUiProject,
    relative_path: &str,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    let asset = project
        .assets
        .iter()
        .find(|asset| asset.path == relative_path)
        .ok_or_else(|| {
            CommandError::new(
                "MANAGED_RESOURCE_PREVIEW_UNAVAILABLE",
                format!("{label} 不在冻结资产库存中"),
                false,
            )
            .field("selector")
        })?;
    let contract = contract.files.get(relative_path).ok_or_else(|| {
        CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            format!("{label} 不在冻结文件库存中"),
            false,
        )
    })?;
    if contract.byte_length != asset.byte_length || contract.sha256 != asset.sha256 {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            format!("{label} 的资产与文件身份不一致"),
            false,
        ));
    }
    render_exact_frozen_image_preview(FrozenImagePreviewSource {
        root,
        relative_path,
        expected_byte_length: contract.byte_length,
        expected_sha256: &contract.sha256,
        expected_width: asset.width,
        expected_height: asset.height,
        maximum_input_bytes: MAX_IMAGE_BYTES,
        label,
    })
}

pub fn encode_card_ui_layout_files(
    layout: &CanonicalCardUiLayout,
) -> Result<[CardUiStateFile; 2], CommandError> {
    validate_card_ui_layout(layout)?;
    let mut json = serde_json::to_vec_pretty(layout)
        .map_err(|error| CommandError::internal(format!("无法编码 Card UI JSON：{error}")))?;
    json.push(b'\n');
    let xml = encode_card_ui_xml(layout)?;
    Ok([
        CardUiStateFile {
            relative_path: CARD_UI_JSON_PATH.into(),
            bytes: json,
        },
        CardUiStateFile {
            relative_path: CARD_UI_XML_PATH.into(),
            bytes: xml,
        },
    ])
}

pub fn inspect_external_card_ui_asset(
    source_path: &Path,
    slot: CardUiAssetSlot,
) -> Result<CardUiExternalAsset, CommandError> {
    let metadata = fs::symlink_metadata(source_path)
        .map_err(|error| invalid_asset(format!("无法读取待导入图片：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid_asset("待导入 Card UI 图片必须是非符号链接普通文件"));
    }
    if metadata.len() > MAX_IMAGE_BYTES {
        return Err(invalid_asset("待导入 Card UI 图片超过 20 MiB 上限"));
    }
    let canonical = fs::canonicalize(source_path)
        .map_err(|error| invalid_asset(format!("无法规范化待导入图片：{error}")))?;
    let bytes = fs::read(&canonical)
        .map_err(|error| invalid_asset(format!("无法读取待导入图片：{error}")))?;
    let format = image_format(&bytes)?;
    let extension = canonical_extension(format);
    let relative_path = format!("{CARD_UI_DIRECTORY}/{}.{}", slot.file_stem(), extension);
    let mut asset = inspect_image_bytes(&relative_path, &bytes)?;
    asset.referenced_by = vec![slot];
    Ok(CardUiExternalAsset {
        relative_path,
        bytes,
        asset,
    })
}

pub fn inspect_external_card_ui_title_assets(
    background_source_path: &Path,
    text_source_path: &Path,
    card_id: u8,
) -> Result<CardUiExternalTitleAssets, CommandError> {
    Ok(CardUiExternalTitleAssets {
        background: inspect_external_card_ui_title_asset(
            background_source_path,
            card_id,
            CardUiTitleLayer::Background,
        )?,
        text: inspect_external_card_ui_title_asset(
            text_source_path,
            card_id,
            CardUiTitleLayer::Text,
        )?,
    })
}

pub fn inspect_generated_card_ui_title_text(
    text_png_bytes: &[u8],
    card_id: u8,
) -> Result<CardUiExternalAsset, CommandError> {
    if text_png_bytes.is_empty() || text_png_bytes.len() as u64 > MAX_IMAGE_BYTES {
        return Err(invalid_asset(
            "生成的 Card UI 标题文字 PNG 为空或超过 20 MiB 上限",
        ));
    }
    let relative_path = card_ui_title_asset_path(card_id, CardUiTitleLayer::Text)?;
    let asset = inspect_title_image_bytes(&relative_path, text_png_bytes)?;
    let pixels = image::load_from_memory_with_format(text_png_bytes, ImageFormat::Png)
        .map_err(|error| invalid_asset(format!("生成的标题文字 PNG 无法解码：{error}")))?
        .to_rgba8();
    let has_visible = pixels.pixels().any(|pixel| pixel.0[3] > 0);
    let has_transparent = pixels.pixels().any(|pixel| pixel.0[3] == 0);
    if !has_visible || !has_transparent {
        return Err(invalid_asset(
            "生成的 Card UI 标题文字 PNG 必须同时包含可见文字与透明背景",
        ));
    }
    Ok(CardUiExternalAsset {
        relative_path,
        bytes: text_png_bytes.to_vec(),
        asset,
    })
}

pub fn generate_transparent_card_ui_title_background(
    card_id: u8,
) -> Result<CardUiExternalAsset, CommandError> {
    let relative_path = card_ui_title_asset_path(card_id, CardUiTitleLayer::Background)?;
    let image = image::DynamicImage::ImageRgba8(image::RgbaImage::new(
        CARD_UI_TITLE_WIDTH,
        CARD_UI_TITLE_HEIGHT,
    ));
    let mut output = Cursor::new(Vec::new());
    image
        .write_to(&mut output, ImageFormat::Png)
        .map_err(|error| invalid_asset(format!("无法生成透明标题背景 PNG：{error}")))?;
    let bytes = output.into_inner();
    let asset = inspect_title_image_bytes(&relative_path, &bytes)?;
    Ok(CardUiExternalAsset {
        relative_path,
        bytes,
        asset,
    })
}

fn inspect_external_card_ui_title_asset(
    source_path: &Path,
    card_id: u8,
    layer: CardUiTitleLayer,
) -> Result<CardUiExternalAsset, CommandError> {
    let relative_path = card_ui_title_asset_path(card_id, layer)?;
    let metadata = fs::symlink_metadata(source_path)
        .map_err(|error| invalid_asset(format!("无法读取待导入标题图片：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid_asset(
            "待导入 Card UI 标题图片必须是非符号链接普通文件",
        ));
    }
    if metadata.len() > MAX_IMAGE_BYTES {
        return Err(invalid_asset("待导入 Card UI 标题图片超过 20 MiB 上限"));
    }
    let canonical = fs::canonicalize(source_path)
        .map_err(|error| invalid_asset(format!("无法规范化待导入标题图片：{error}")))?;
    let extension = canonical
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| invalid_asset("待导入标题图片缺少 PNG 扩展名"))?;
    let bytes = fs::read(&canonical)
        .map_err(|error| invalid_asset(format!("无法读取待导入标题图片：{error}")))?;
    if extension != "png" || image_format(&bytes)? != ImageFormat::Png {
        return Err(invalid_asset("Card UI 标题图层必须是真实 PNG 文件"));
    }
    let asset = inspect_title_image_bytes(&relative_path, &bytes)?;
    Ok(CardUiExternalAsset {
        relative_path,
        bytes,
        asset,
    })
}

pub fn validate_card_ui_layout(layout: &CanonicalCardUiLayout) -> Result<(), CommandError> {
    if layout.version != 1
        || layout.width != CARD_UI_BOARD_WIDTH
        || layout.height != CARD_UI_BOARD_HEIGHT
    {
        return Err(invalid("Card UI 规范布局必须是 v1 和 640×320"));
    }
    for (name, element, relative) in element_entries(&layout.elements) {
        let (max_width, max_height) = if relative {
            (598, 150)
        } else {
            (CARD_UI_BOARD_WIDTH, CARD_UI_BOARD_HEIGHT)
        };
        validate_element(name, element, max_width, max_height)?;
    }
    for (slot, path) in asset_references(layout) {
        validate_asset_path(&path, true, slot.protocol_name())?;
    }
    validate_title(&layout.title)?;
    for (name, stat) in stat_entries(&layout.stats) {
        if !(-100..=300).contains(&stat.x)
            || !(-100..=300).contains(&stat.y)
            || !(6..=48).contains(&stat.font_size)
        {
            return Err(invalid(format!("Card UI 数值样式 {name} 超出运行时范围")));
        }
        validate_color(&stat.color, &format!("stats.{name}.color"))?;
    }
    Ok(())
}

pub fn asset_references(layout: &CanonicalCardUiLayout) -> BTreeMap<CardUiAssetSlot, String> {
    BTreeMap::from([
        (
            CardUiAssetSlot::ElementBackground,
            layout.elements.background.asset.clone(),
        ),
        (
            CardUiAssetSlot::ElementTabs,
            layout.elements.tabs.asset.clone(),
        ),
        (
            CardUiAssetSlot::ElementCardList,
            layout.elements.card_list.asset.clone(),
        ),
        (
            CardUiAssetSlot::ElementCardSlot,
            layout.elements.card_slot.asset.clone(),
        ),
        (
            CardUiAssetSlot::ElementDescription,
            layout.elements.description.asset.clone(),
        ),
        (
            CardUiAssetSlot::ElementResources,
            layout.elements.resources.asset.clone(),
        ),
        (
            CardUiAssetSlot::ElementBack,
            layout.elements.back.asset.clone(),
        ),
        (
            CardUiAssetSlot::ElementConfirm,
            layout.elements.confirm.asset.clone(),
        ),
        (CardUiAssetSlot::MaterialArmy, layout.materials.army.clone()),
        (CardUiAssetSlot::MaterialNavy, layout.materials.navy.clone()),
        (
            CardUiAssetSlot::MaterialAirforce,
            layout.materials.airforce.clone(),
        ),
        (
            CardUiAssetSlot::MaterialDevelopment,
            layout.materials.development.clone(),
        ),
        (
            CardUiAssetSlot::MaterialStrategy,
            layout.materials.strategy.clone(),
        ),
    ])
}

pub fn set_asset_reference(
    layout: &mut CanonicalCardUiLayout,
    slot: CardUiAssetSlot,
    path: String,
) {
    match slot {
        CardUiAssetSlot::ElementBackground => layout.elements.background.asset = path,
        CardUiAssetSlot::ElementTabs => layout.elements.tabs.asset = path,
        CardUiAssetSlot::ElementCardList => layout.elements.card_list.asset = path,
        CardUiAssetSlot::ElementCardSlot => layout.elements.card_slot.asset = path,
        CardUiAssetSlot::ElementDescription => layout.elements.description.asset = path,
        CardUiAssetSlot::ElementResources => layout.elements.resources.asset = path,
        CardUiAssetSlot::ElementBack => layout.elements.back.asset = path,
        CardUiAssetSlot::ElementConfirm => layout.elements.confirm.asset = path,
        CardUiAssetSlot::MaterialArmy => layout.materials.army = path,
        CardUiAssetSlot::MaterialNavy => layout.materials.navy = path,
        CardUiAssetSlot::MaterialAirforce => layout.materials.airforce = path,
        CardUiAssetSlot::MaterialDevelopment => layout.materials.development = path,
        CardUiAssetSlot::MaterialStrategy => layout.materials.strategy = path,
    }
}

fn parse_card_ui_json(bytes: &[u8]) -> Result<CanonicalCardUiLayout, CommandError> {
    let layout: CanonicalCardUiLayout = serde_json::from_slice(bytes)
        .map_err(|error| invalid(format!("Card UI JSON 不是严格的 UTF-8 v1 配置：{error}")))?;
    validate_card_ui_layout(&layout)?;
    Ok(layout)
}

fn parse_card_ui_xml(bytes: &[u8]) -> Result<CanonicalCardUiLayout, CommandError> {
    let source = std::str::from_utf8(bytes).map_err(|_| invalid("Card UI XML 必须是 UTF-8"))?;
    validate_xml_envelope(source)?;
    let raw: XmlLayout = quick_xml::de::from_str(source)
        .map_err(|error| invalid(format!("无法解析 Card UI XML：{error}")))?;
    let material_mode = match raw.material_mode.as_str() {
        "overlay" => CardUiMaterialMode::Overlay,
        "replace" => CardUiMaterialMode::Replace,
        _ => return Err(invalid("Card UI materialMode 只能是 overlay 或 replace")),
    };
    let mut elements = unique_by_id(raw.elements.values, |value| value.id.clone(), "element")?;
    let mut materials = unique_by_id(
        raw.materials.values,
        |value| value.material_type.clone(),
        "material",
    )?;
    let mut stats = unique_by_id(raw.stats.values, |value| value.id.clone(), "stat")?;
    require_exact_keys(
        &elements,
        &[
            "background",
            "tabs",
            "cardList",
            "cardSlot",
            "description",
            "resources",
            "back",
            "confirm",
        ],
        "element",
    )?;
    require_exact_keys(
        &materials,
        &["army", "navy", "airforce", "development", "strategy"],
        "material",
    )?;
    require_exact_keys(
        &stats,
        &["attack", "hp", "movement", "price", "industry"],
        "stat",
    )?;
    let layout = CanonicalCardUiLayout {
        version: raw.version,
        width: raw.width,
        height: raw.height,
        material_mode,
        elements: CanonicalCardUiElements {
            background: take_xml_element(&mut elements, "background")?,
            tabs: take_xml_element(&mut elements, "tabs")?,
            card_list: take_xml_element(&mut elements, "cardList")?,
            card_slot: take_xml_element(&mut elements, "cardSlot")?,
            description: take_xml_element(&mut elements, "description")?,
            resources: take_xml_element(&mut elements, "resources")?,
            back: take_xml_element(&mut elements, "back")?,
            confirm: take_xml_element(&mut elements, "confirm")?,
        },
        materials: CanonicalCardUiMaterials {
            army: take_xml_material(&mut materials, "army")?,
            navy: take_xml_material(&mut materials, "navy")?,
            airforce: take_xml_material(&mut materials, "airforce")?,
            development: take_xml_material(&mut materials, "development")?,
            strategy: take_xml_material(&mut materials, "strategy")?,
        },
        title: CanonicalCardUiTitle {
            x: raw.title.x,
            y: raw.title.y,
            width: raw.title.width,
            height: raw.title.height,
            font_family: raw.title.font_family,
            font_size: raw.title.font_size,
            color: raw.title.color,
            stroke_color: raw.title.stroke_color,
            stroke_width: raw.title.stroke_width,
            shadow_color: raw.title.shadow_color,
            shadow_x: raw.title.shadow_x,
            shadow_y: raw.title.shadow_y,
            shadow_blur: raw.title.shadow_blur,
        },
        stats: CanonicalCardUiStats {
            attack: take_xml_stat(&mut stats, "attack")?,
            hp: take_xml_stat(&mut stats, "hp")?,
            movement: take_xml_stat(&mut stats, "movement")?,
            price: take_xml_stat(&mut stats, "price")?,
            industry: take_xml_stat(&mut stats, "industry")?,
        },
    };
    validate_card_ui_layout(&layout)?;
    Ok(layout)
}

fn encode_card_ui_xml(layout: &CanonicalCardUiLayout) -> Result<Vec<u8>, CommandError> {
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2);
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("utf-8"), None)))
        .map_err(xml_encode_error)?;
    let version = layout.version.to_string();
    let width = layout.width.to_string();
    let height = layout.height.to_string();
    let mut root = BytesStart::new("cardUi");
    root.push_attribute(("version", version.as_str()));
    root.push_attribute(("width", width.as_str()));
    root.push_attribute(("height", height.as_str()));
    root.push_attribute((
        "materialMode",
        match layout.material_mode {
            CardUiMaterialMode::Overlay => "overlay",
            CardUiMaterialMode::Replace => "replace",
        },
    ));
    writer
        .write_event(Event::Start(root))
        .map_err(xml_encode_error)?;
    writer
        .write_event(Event::Start(BytesStart::new("elements")))
        .map_err(xml_encode_error)?;
    for (id, element, _) in element_entries(&layout.elements) {
        write_xml_element(&mut writer, id, element)?;
    }
    writer
        .write_event(Event::End(BytesEnd::new("elements")))
        .map_err(xml_encode_error)?;
    writer
        .write_event(Event::Start(BytesStart::new("materials")))
        .map_err(xml_encode_error)?;
    for (material_type, asset) in [
        ("army", &layout.materials.army),
        ("navy", &layout.materials.navy),
        ("airforce", &layout.materials.airforce),
        ("development", &layout.materials.development),
        ("strategy", &layout.materials.strategy),
    ] {
        let mut event = BytesStart::new("material");
        event.push_attribute(("type", material_type));
        event.push_attribute(("asset", asset.as_str()));
        writer
            .write_event(Event::Empty(event))
            .map_err(xml_encode_error)?;
    }
    writer
        .write_event(Event::End(BytesEnd::new("materials")))
        .map_err(xml_encode_error)?;
    write_xml_title(&mut writer, &layout.title)?;
    writer
        .write_event(Event::Start(BytesStart::new("stats")))
        .map_err(xml_encode_error)?;
    for (id, stat) in stat_entries(&layout.stats) {
        write_xml_stat(&mut writer, id, stat)?;
    }
    writer
        .write_event(Event::End(BytesEnd::new("stats")))
        .map_err(xml_encode_error)?;
    writer
        .write_event(Event::End(BytesEnd::new("cardUi")))
        .map_err(xml_encode_error)?;
    writer
        .get_mut()
        .write_all(b"\n")
        .map_err(|error| CommandError::internal(format!("无法结束 Card UI XML：{error}")))?;
    Ok(writer.into_inner().into_inner())
}

fn write_xml_element(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    id: &str,
    element: &CanonicalCardUiElement,
) -> Result<(), CommandError> {
    let x = element.x.to_string();
    let y = element.y.to_string();
    let width = element.width.to_string();
    let height = element.height.to_string();
    let rotation = element.rotation.to_string();
    let mut event = BytesStart::new("element");
    event.push_attribute(("id", id));
    event.push_attribute(("x", x.as_str()));
    event.push_attribute(("y", y.as_str()));
    event.push_attribute(("width", width.as_str()));
    event.push_attribute(("height", height.as_str()));
    event.push_attribute(("rotation", rotation.as_str()));
    event.push_attribute(("lockAspect", if element.lock_aspect { "1" } else { "0" }));
    event.push_attribute(("visible", if element.visible { "1" } else { "0" }));
    event.push_attribute(("asset", element.asset.as_str()));
    writer
        .write_event(Event::Empty(event))
        .map_err(xml_encode_error)
}

fn write_xml_title(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    title: &CanonicalCardUiTitle,
) -> Result<(), CommandError> {
    let values = [
        title.x.to_string(),
        title.y.to_string(),
        title.width.to_string(),
        title.height.to_string(),
        title.font_size.to_string(),
        title.stroke_width.to_string(),
        title.shadow_x.to_string(),
        title.shadow_y.to_string(),
        title.shadow_blur.to_string(),
    ];
    let mut event = BytesStart::new("title");
    event.push_attribute(("x", values[0].as_str()));
    event.push_attribute(("y", values[1].as_str()));
    event.push_attribute(("width", values[2].as_str()));
    event.push_attribute(("height", values[3].as_str()));
    event.push_attribute(("fontFamily", title.font_family.as_str()));
    event.push_attribute(("fontSize", values[4].as_str()));
    event.push_attribute(("color", title.color.as_str()));
    event.push_attribute(("strokeColor", title.stroke_color.as_str()));
    event.push_attribute(("strokeWidth", values[5].as_str()));
    event.push_attribute(("shadowColor", title.shadow_color.as_str()));
    event.push_attribute(("shadowX", values[6].as_str()));
    event.push_attribute(("shadowY", values[7].as_str()));
    event.push_attribute(("shadowBlur", values[8].as_str()));
    writer
        .write_event(Event::Empty(event))
        .map_err(xml_encode_error)
}

fn write_xml_stat(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    id: &str,
    stat: &CanonicalCardUiStat,
) -> Result<(), CommandError> {
    let x = stat.x.to_string();
    let y = stat.y.to_string();
    let font_size = stat.font_size.to_string();
    let mut event = BytesStart::new("stat");
    event.push_attribute(("id", id));
    event.push_attribute(("x", x.as_str()));
    event.push_attribute(("y", y.as_str()));
    event.push_attribute(("fontSize", font_size.as_str()));
    event.push_attribute(("color", stat.color.as_str()));
    writer
        .write_event(Event::Empty(event))
        .map_err(xml_encode_error)
}

fn validate_xml_envelope(source: &str) -> Result<(), CommandError> {
    let lower = source.to_ascii_lowercase();
    if lower.contains("<!doctype") || lower.contains("<!entity") {
        return Err(invalid("Card UI XML 包含不允许的 DTD 或实体声明"));
    }
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(true);
    let mut root_seen = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(event) | Event::Empty(event)) if !root_seen => {
                if event.name().as_ref() != b"cardUi" {
                    return Err(invalid("Card UI XML 根节点必须是 cardUi"));
                }
                root_seen = true;
            }
            Ok(Event::DocType(_) | Event::GeneralRef(_)) => {
                return Err(invalid("Card UI XML 包含不允许的实体"));
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => return Err(invalid(format!("无法解析 Card UI XML：{error}"))),
        }
    }
    if !root_seen {
        return Err(invalid("Card UI XML 缺少根节点"));
    }
    Ok(())
}

fn take_xml_element(
    values: &mut BTreeMap<String, XmlElement>,
    id: &str,
) -> Result<CanonicalCardUiElement, CommandError> {
    let value = values
        .remove(id)
        .ok_or_else(|| invalid(format!("缺少 Card UI element {id}")))?;
    Ok(CanonicalCardUiElement {
        x: value.x,
        y: value.y,
        width: value.width,
        height: value.height,
        rotation: value.rotation,
        lock_aspect: match value.lock_aspect.as_str() {
            "0" => false,
            "1" => true,
            _ => {
                return Err(invalid(format!(
                    "Card UI element {id} 的 lockAspect 必须为 0 或 1"
                )))
            }
        },
        visible: match value.visible.as_deref().unwrap_or("1") {
            "0" => false,
            "1" => true,
            _ => {
                return Err(invalid(format!(
                    "Card UI element {id} 的 visible 必须为 0 或 1"
                )))
            }
        },
        asset: value.asset,
    })
}

fn take_xml_material(
    values: &mut BTreeMap<String, XmlMaterial>,
    id: &str,
) -> Result<String, CommandError> {
    values
        .remove(id)
        .map(|value| value.asset)
        .ok_or_else(|| invalid(format!("缺少 Card UI material {id}")))
}

fn take_xml_stat(
    values: &mut BTreeMap<String, XmlStat>,
    id: &str,
) -> Result<CanonicalCardUiStat, CommandError> {
    let value = values
        .remove(id)
        .ok_or_else(|| invalid(format!("缺少 Card UI stat {id}")))?;
    Ok(CanonicalCardUiStat {
        x: value.x,
        y: value.y,
        font_size: value.font_size,
        color: value.color,
    })
}

fn unique_by_id<T>(
    values: Vec<T>,
    id: impl Fn(&T) -> String,
    kind: &str,
) -> Result<BTreeMap<String, T>, CommandError> {
    let mut result = BTreeMap::new();
    for value in values {
        let key = id(&value);
        if result.insert(key.clone(), value).is_some() {
            return Err(invalid(format!("Card UI XML 含重复 {kind}：{key}")));
        }
    }
    Ok(result)
}

fn require_exact_keys<T>(
    values: &BTreeMap<String, T>,
    expected: &[&str],
    kind: &str,
) -> Result<(), CommandError> {
    let actual = values.keys().map(String::as_str).collect::<BTreeSet<_>>();
    let expected = expected.iter().copied().collect::<BTreeSet<_>>();
    if actual != expected {
        return Err(invalid(format!(
            "Card UI XML 的 {kind} 集合不完整或含未知项"
        )));
    }
    Ok(())
}

fn validate_element(
    name: &str,
    element: &CanonicalCardUiElement,
    max_width: u16,
    max_height: u16,
) -> Result<(), CommandError> {
    let x =
        u16::try_from(element.x).map_err(|_| invalid(format!("elements.{name}.x 不能为负数")))?;
    let y =
        u16::try_from(element.y).map_err(|_| invalid(format!("elements.{name}.y 不能为负数")))?;
    if element.width < 16
        || element.height < 16
        || x.checked_add(element.width)
            .is_none_or(|right| right > max_width)
        || y.checked_add(element.height)
            .is_none_or(|bottom| bottom > max_height)
        || !(-180..=180).contains(&element.rotation)
    {
        return Err(invalid(format!("Card UI 元素 {name} 超出运行时画板范围")));
    }
    validate_asset_path(&element.asset, true, &format!("elements.{name}.asset"))
}

fn validate_title(title: &CanonicalCardUiTitle) -> Result<(), CommandError> {
    if !(-100..=200).contains(&title.x)
        || !(-100..=200).contains(&title.y)
        || !(16..=300).contains(&title.width)
        || !(8..=120).contains(&title.height)
        || !(6..=72).contains(&title.font_size)
        || title.font_family.is_empty()
        || title.font_family.trim() != title.font_family
        || title.font_family.chars().count() > 120
        || title.font_family.chars().any(char::is_control)
        || title.stroke_width > 8
        || !(-12..=12).contains(&title.shadow_x)
        || !(-12..=12).contains(&title.shadow_y)
        || title.shadow_blur > 16
    {
        return Err(invalid("Card UI 标题样式超出运行时范围"));
    }
    validate_color(&title.color, "title.color")?;
    validate_color(&title.stroke_color, "title.strokeColor")?;
    validate_color(&title.shadow_color, "title.shadowColor")
}

fn validate_color(value: &str, field: &str) -> Result<(), CommandError> {
    if value.len() != 7
        || !value.starts_with('#')
        || !value.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        || value.bytes().any(|byte| byte.is_ascii_uppercase())
    {
        return Err(invalid(format!("Card UI 颜色 {field} 必须是小写 #rrggbb")));
    }
    Ok(())
}

fn validate_asset_path(value: &str, allow_empty: bool, field: &str) -> Result<(), CommandError> {
    if allow_empty && value.is_empty() {
        return Ok(());
    }
    let Some(file_name) = value.strip_prefix("card_ui/") else {
        return Err(invalid(format!("{field} 必须引用 card_ui/ 下的图片")));
    };
    validate_inventory_file_name(file_name)?;
    if file_name.contains('/') || !is_supported_image_extension(file_name) {
        return Err(invalid(format!(
            "{field} 必须引用 card_ui/ 下的 PNG/JPEG/WebP 图片"
        )));
    }
    Ok(())
}

fn validate_inventory_file_name(value: &str) -> Result<(), CommandError> {
    if value.is_empty()
        || value.chars().count() > 160
        || value.starts_with('.')
        || value.contains("..")
        || value.contains('/')
        || value.contains('\\')
        || value.contains(':')
        || value.chars().any(char::is_control)
    {
        return Err(unsafe_path("Card UI 文件名包含不安全路径片段"));
    }
    if value != "layout.json" && value != "layout.xml" && !is_supported_image_extension(value) {
        return Err(invalid(format!("Card UI 目录含不受管文件：{value}")));
    }
    Ok(())
}

fn is_supported_image_extension(value: &str) -> bool {
    matches!(
        value
            .rsplit_once('.')
            .map(|(_, extension)| extension.to_ascii_lowercase())
            .as_deref(),
        Some("png" | "jpg" | "jpeg" | "webp")
    )
}

fn inspect_image_bytes(path: &str, bytes: &[u8]) -> Result<CanonicalCardUiAsset, CommandError> {
    let format = image_format(bytes)?;
    let extension = path
        .rsplit_once('.')
        .map(|(_, value)| value.to_ascii_lowercase())
        .ok_or_else(|| invalid_asset(format!("{path} 缺少扩展名")))?;
    validate_extension_for_format(&extension, format)?;
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| invalid_asset(format!("无法识别 {path} 的图片头：{error}")))?;
    let (width, height) = reader
        .into_dimensions()
        .map_err(|error| invalid_asset(format!("无法读取 {path} 的图片尺寸：{error}")))?;
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or_else(|| invalid_asset(format!("{path} 的像素数量溢出")))?;
    if width == 0
        || height == 0
        || width > MAX_IMAGE_DIMENSION
        || height > MAX_IMAGE_DIMENSION
        || pixels > MAX_IMAGE_PIXELS
    {
        return Err(invalid_asset(format!(
            "{path} 的尺寸或像素数量超过安全上限"
        )));
    }
    image::load_from_memory_with_format(bytes, format)
        .map_err(|error| invalid_asset(format!("{path} 无法被完整解码：{error}")))?;
    Ok(CanonicalCardUiAsset {
        path: path.into(),
        mime_type: mime_type(format).into(),
        width,
        height,
        byte_length: bytes.len() as u64,
        sha256: sha256_hex(bytes),
        referenced_by: Vec::new(),
    })
}

fn inspect_title_image_bytes(
    path: &str,
    bytes: &[u8],
) -> Result<CanonicalCardUiAsset, CommandError> {
    if image_format(bytes)? != ImageFormat::Png {
        return Err(invalid_asset(format!("{path} 必须是真实 PNG 文件")));
    }
    let asset = inspect_image_bytes(path, bytes)?;
    if asset.width != CARD_UI_TITLE_WIDTH || asset.height != CARD_UI_TITLE_HEIGHT {
        return Err(invalid_asset(format!(
            "{path} 必须是 {CARD_UI_TITLE_WIDTH}×{CARD_UI_TITLE_HEIGHT} PNG"
        )));
    }
    Ok(asset)
}

fn image_format(bytes: &[u8]) -> Result<ImageFormat, CommandError> {
    match image::guess_format(bytes) {
        Ok(format @ (ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)) => Ok(format),
        Ok(_) => Err(invalid_asset("Card UI 只允许 PNG、JPEG 或 WebP 图片")),
        Err(error) => Err(invalid_asset(format!("无法识别 Card UI 图片格式：{error}"))),
    }
}

fn validate_extension_for_format(extension: &str, format: ImageFormat) -> Result<(), CommandError> {
    let valid = match format {
        ImageFormat::Png => extension == "png",
        ImageFormat::Jpeg => matches!(extension, "jpg" | "jpeg"),
        ImageFormat::WebP => extension == "webp",
        _ => false,
    };
    if valid {
        Ok(())
    } else {
        Err(invalid_asset("Card UI 图片扩展名与真实格式不一致"))
    }
}

fn canonical_extension(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpg",
        ImageFormat::WebP => "webp",
        _ => unreachable!("图片格式已在入口处收敛"),
    }
}

fn mime_type(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Png => "image/png",
        ImageFormat::Jpeg => "image/jpeg",
        ImageFormat::WebP => "image/webp",
        _ => unreachable!("图片格式已在入口处收敛"),
    }
}

fn element_entries(
    elements: &CanonicalCardUiElements,
) -> [(&'static str, &CanonicalCardUiElement, bool); 8] {
    [
        ("background", &elements.background, false),
        ("tabs", &elements.tabs, false),
        ("cardList", &elements.card_list, false),
        ("cardSlot", &elements.card_slot, true),
        ("description", &elements.description, false),
        ("resources", &elements.resources, false),
        ("back", &elements.back, false),
        ("confirm", &elements.confirm, false),
    ]
}

fn stat_entries(stats: &CanonicalCardUiStats) -> [(&'static str, &CanonicalCardUiStat); 5] {
    [
        ("attack", &stats.attack),
        ("hp", &stats.hp),
        ("movement", &stats.movement),
        ("price", &stats.price),
        ("industry", &stats.industry),
    ]
}

fn default_card_ui_layout() -> CanonicalCardUiLayout {
    let element = |x, y, width, height, lock_aspect| CanonicalCardUiElement {
        x,
        y,
        width,
        height,
        rotation: 0,
        lock_aspect,
        visible: true,
        asset: String::new(),
    };
    let stat = |x, y, color: &str| CanonicalCardUiStat {
        x,
        y,
        font_size: 12,
        color: color.into(),
    };
    CanonicalCardUiLayout {
        version: 1,
        width: CARD_UI_BOARD_WIDTH,
        height: CARD_UI_BOARD_HEIGHT,
        material_mode: CardUiMaterialMode::Overlay,
        elements: CanonicalCardUiElements {
            background: element(0, 0, 640, 320, true),
            tabs: element(0, 0, 640, 320, false),
            card_list: element(21, 27, 599, 150, false),
            card_slot: element(0, 0, 100, 150, true),
            description: element(121, 234, 327, 86, false),
            resources: element(0, 0, 104, 38, true),
            back: element(0, 290, 32, 30, true),
            confirm: element(608, 290, 32, 30, true),
        },
        materials: CanonicalCardUiMaterials {
            army: String::new(),
            navy: String::new(),
            airforce: String::new(),
            development: String::new(),
            strategy: String::new(),
        },
        title: CanonicalCardUiTitle {
            x: 6,
            y: 4,
            width: 88,
            height: 22,
            font_family: "Microsoft YaHei".into(),
            font_size: 16,
            color: "#ffe192".into(),
            stroke_color: "#5c120c".into(),
            stroke_width: 2,
            shadow_color: "#30100c".into(),
            shadow_x: 1,
            shadow_y: 1,
            shadow_blur: 0,
        },
        stats: CanonicalCardUiStats {
            attack: stat(26, 108, "#4ba8e4"),
            hp: stat(61, 108, "#4ba8e4"),
            movement: stat(90, 108, "#4ba8e4"),
            price: stat(45, 130, "#0f2632"),
            industry: stat(88, 130, "#0f2632"),
        },
    }
}

fn uninitialized_inspection_with_inventory(inventory: CardUiTitleInventory) -> CardUiInspection {
    CardUiInspection {
        contract: CardUiResourceContract {
            initialized: false,
            files: inventory.files,
        },
        project: CanonicalCardUiProject {
            initialized: false,
            layout: default_card_ui_layout(),
            assets: inventory.assets.into_values().collect(),
        },
    }
}

fn canonical_directory(path: &Path, label: &str) -> Result<PathBuf, CommandError> {
    let metadata =
        fs::symlink_metadata(path).map_err(|error| invalid(format!("无法读取{label}：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(invalid(format!("{label}必须是非符号链接目录")));
    }
    fs::canonicalize(path).map_err(|error| invalid(format!("无法规范化{label}：{error}")))
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn update_fingerprint_field(digest: &mut Sha256, value: &[u8]) {
    digest.update((value.len() as u64).to_be_bytes());
    digest.update(value);
}

fn xml_encode_error(error: std::io::Error) -> CommandError {
    CommandError::internal(format!("无法编码 Card UI XML：{error}"))
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_CARD_UI_RESOURCE", message, false)
}

fn invalid_asset(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_CARD_UI_ASSET", message, false)
}

fn unsafe_path(message: impl Into<String>) -> CommandError {
    CommandError::new("UNSAFE_PATH", message, false)
}
