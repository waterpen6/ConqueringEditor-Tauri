use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Cursor, ErrorKind, Write},
    path::{Path, PathBuf},
};

use domain::{
    default_interface_screen_elements, default_round_popup_bank, default_round_popup_board, default_round_popup_confirm,
    default_round_popup_industry_text, default_round_popup_medals, default_round_popup_money_text,
    default_round_popup_round_text, CanonicalMainHudAsset, CanonicalMainHudElement,
    CanonicalMainHudElements, CanonicalMainHudLayout, CanonicalMainHudProject,
    CanonicalCountrySelectNewPage, CanonicalFloatingOverlaySettings,
    CanonicalMainHudRect, CanonicalMainHudVariantLayouts, CommandError, MainHudElementId,
};
use image::{DynamicImage, ImageFormat, ImageReader, Rgba, RgbaImage};
use quick_xml::{
    events::{BytesDecl, BytesEnd, BytesStart, Event},
    Reader, Writer,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::managed_image_preview::{render_exact_frozen_image_preview, FrozenImagePreviewSource};
use crate::source_game_ui_preview::{
    render_source_atlas_anchored_composition_preview, render_source_atlas_composition_preview,
    render_source_atlas_sprite_preview, render_source_conquest_country_flags_preview,
    render_source_conquest_country_list_background_preview,
    render_source_conquest_country_list_preview, render_source_conquest_country_map_preview,
    render_source_country_select_new_background_preview,
    render_source_country_select_new_description_board_preview,
    render_source_country_select_new_flag_strip_preview,
    render_source_country_select_new_portrait_preview,
    render_source_cross_atlas_anchored_composition_preview, render_source_image_region_preview,
    render_source_battle_intro_board_preview, render_source_battle_intro_confirm_preview,
    render_source_event_popup_board_preview,
    trim_transparent_preview,
};

pub const MAIN_HUD_DIRECTORY: &str = "main_hud";
pub const MAIN_HUD_JSON_PATH: &str = "main_hud/layout.json";
pub const MAIN_HUD_XML_PATH: &str = "main_hud/layout.xml";
pub const MAIN_HUD_NORMAL_WIDTH: u16 = 480;
pub const MAIN_HUD_NORMAL_HEIGHT: u16 = 320;
pub const MAIN_HUD_WIDE_WIDTH: u16 = 1024;
pub const MAIN_HUD_WIDE_HEIGHT: u16 = 768;
pub const ROUND_START_UI_WIDTH: u16 = 193;
pub const ROUND_START_UI_HEIGHT: u16 = 282;
pub const INTERFACE_SCREEN_WIDTH: u16 = 640;
pub const INTERFACE_SCREEN_HEIGHT: u16 = 360;
pub const BATTLE_INTRO_WIDTH: u16 = 480;
pub const BATTLE_INTRO_HEIGHT: u16 = 320;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VictoryResultPreviewDecoration {
    RoundLabel,
    RatingLabel,
    MedalsLabel,
    RankBadge,
    CommanderMedal,
}

const MAX_LAYOUT_BYTES: u64 = 1024 * 1024;
const MAX_IMAGE_BYTES: u64 = 20 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 128 * 1024 * 1024;
const MAX_FILES: usize = 1024;
const MAX_IMAGE_DIMENSION: u32 = 8_192;
const MAX_IMAGE_PIXELS: u64 = 16_777_216;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainHudFileContract {
    pub relative_path: String,
    pub sha256: String,
    pub byte_length: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainHudResourceContract {
    pub initialized: bool,
    pub files: BTreeMap<String, MainHudFileContract>,
}

impl MainHudResourceContract {
    pub fn file_names(&self) -> Vec<String> {
        self.files.keys().cloned().collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainHudInspection {
    pub contract: MainHudResourceContract,
    pub project: CanonicalMainHudProject,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainHudStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainHudExternalAsset {
    pub relative_path: String,
    pub bytes: Vec<u8>,
    pub asset: CanonicalMainHudAsset,
}

#[derive(Debug, Deserialize)]
#[serde(rename = "mainHud", deny_unknown_fields)]
struct XmlLayout {
    #[serde(rename = "@version")]
    version: u8,
    #[serde(rename = "element")]
    elements: Vec<XmlElement>,
    #[serde(rename = "countrySelectNewPage", default)]
    country_select_new_page: Option<XmlCountrySelectNewPage>,
    #[serde(rename = "floatingOverlay", default)]
    floating_overlay: Option<XmlFloatingOverlay>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct XmlCountrySelectNewPage {
    #[serde(rename = "@starCount", default)]
    star_count: Option<u8>,
    #[serde(rename = "@descriptionVisible", default)]
    description_visible: Option<String>,
    #[serde(rename = "@descriptionText", default)]
    description_text: Option<String>,
    #[serde(rename = "country", default)]
    countries: Vec<XmlCountrySelectContent>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct XmlCountrySelectContent {
    #[serde(rename = "@conquestIndex")]
    conquest_index: u32,
    #[serde(rename = "@countryId")]
    country_id: String,
    #[serde(rename = "@title", default)]
    title: String,
    #[serde(rename = "@description", default)]
    description: String,
    #[serde(rename = "@portrait", default)]
    portrait: String,
    #[serde(rename = "@descriptionImage", default)]
    description_image: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct XmlFloatingOverlay {
    #[serde(rename = "@autoPlay", default)]
    auto_play: Option<String>,
    #[serde(rename = "@diplomacy", default)]
    diplomacy: Option<String>,
    #[serde(rename = "@warEvent", default)]
    war_event: Option<String>,
    #[serde(rename = "@situation", default)]
    situation: Option<String>,
    #[serde(rename = "@llmJournal", default)]
    llm_journal: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct XmlElement {
    #[serde(rename = "@id")]
    id: String,
    #[serde(rename = "@visible")]
    visible: String,
    #[serde(rename = "@asset")]
    asset: String,
    #[serde(rename = "layout")]
    layouts: Vec<XmlRect>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct XmlRect {
    #[serde(rename = "@mode")]
    mode: String,
    #[serde(rename = "@x")]
    x: u16,
    #[serde(rename = "@y")]
    y: u16,
    #[serde(rename = "@width")]
    width: u16,
    #[serde(rename = "@height")]
    height: u16,
}

pub fn inspect_main_hud_resource(root: &Path) -> Result<MainHudInspection, CommandError> {
    let root = canonical_directory(root, "主 HUD 资产根目录")?;
    let resource_root = root.join(MAIN_HUD_DIRECTORY);
    let metadata = match fs::symlink_metadata(&resource_root) {
        Ok(metadata) => Some(metadata),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => return Err(invalid(format!("无法读取 main_hud 目录：{error}"))),
    };
    let Some(metadata) = metadata else {
        return Ok(uninitialized_inspection());
    };
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(invalid("main_hud 必须是非符号链接目录"));
    }
    let resource_root = fs::canonicalize(&resource_root)
        .map_err(|error| invalid(format!("无法规范化 main_hud 目录：{error}")))?;
    if resource_root.parent() != Some(root.as_path()) {
        return Err(unsafe_path("main_hud 目录越出 WC2 assets 根"));
    }

    let mut entries = fs::read_dir(&resource_root)
        .map_err(|error| invalid(format!("无法枚举 main_hud 目录：{error}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| invalid(format!("无法枚举 main_hud 目录项：{error}")))?;
    entries.sort_by_key(|entry| entry.file_name());
    if entries.len() > MAX_FILES {
        return Err(invalid("main_hud 目录超过 1024 个文件上限"));
    }

    let mut files = BTreeMap::new();
    let mut bytes_by_path = BTreeMap::new();
    let mut assets = BTreeMap::new();
    let mut case_folded = BTreeSet::new();
    let mut total_bytes = 0u64;
    for entry in entries {
        let file_name = entry
            .file_name()
            .into_string()
            .map_err(|_| invalid("主 HUD 文件名必须是 UTF-8"))?;
        validate_inventory_file_name(&file_name)?;
        if !case_folded.insert(file_name.to_ascii_lowercase()) {
            return Err(invalid("main_hud 目录含大小写折叠后重复的文件名"));
        }
        let metadata = fs::symlink_metadata(entry.path())
            .map_err(|error| invalid(format!("无法读取主 HUD 文件 {file_name}：{error}")))?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(invalid(format!("main_hud 目录只允许普通文件：{file_name}")));
        }
        let relative_path = format!("{MAIN_HUD_DIRECTORY}/{file_name}");
        let maximum = if matches!(
            relative_path.as_str(),
            MAIN_HUD_JSON_PATH | MAIN_HUD_XML_PATH
        ) {
            MAX_LAYOUT_BYTES
        } else {
            MAX_IMAGE_BYTES
        };
        if metadata.len() > maximum {
            return Err(invalid(format!("{relative_path} 超过安全读取上限")));
        }
        total_bytes = total_bytes
            .checked_add(metadata.len())
            .ok_or_else(|| invalid("主 HUD 资源总大小溢出"))?;
        if total_bytes > MAX_TOTAL_BYTES {
            return Err(invalid("主 HUD 资源总大小超过 128 MiB 上限"));
        }
        let canonical = fs::canonicalize(entry.path())
            .map_err(|error| invalid(format!("无法规范化 {relative_path}：{error}")))?;
        if canonical.parent() != Some(resource_root.as_path()) {
            return Err(unsafe_path(format!("{relative_path} 越出 main_hud 目录")));
        }
        let bytes = fs::read(&canonical)
            .map_err(|error| invalid(format!("无法读取 {relative_path}：{error}")))?;
        if relative_path != MAIN_HUD_JSON_PATH && relative_path != MAIN_HUD_XML_PATH {
            assets.insert(
                relative_path.clone(),
                inspect_image_bytes(&relative_path, &bytes)?,
            );
        }
        files.insert(
            relative_path.clone(),
            MainHudFileContract {
                relative_path: relative_path.clone(),
                sha256: sha256_hex(&bytes),
                byte_length: metadata.len(),
            },
        );
        bytes_by_path.insert(relative_path, bytes);
    }

    let json = bytes_by_path.get(MAIN_HUD_JSON_PATH);
    let xml = bytes_by_path.get(MAIN_HUD_XML_PATH);
    let initialized = match (json, xml) {
        (None, None) => false,
        (Some(_), Some(_)) => true,
        _ => {
            return Err(CommandError::new(
                "INCOMPLETE_MAIN_HUD_RESOURCE",
                "主 HUD 必须同时提供 layout.json 与 layout.xml",
                false,
            ))
        }
    };
    let layout = if initialized {
        let json_layout = parse_main_hud_json(json.expect("已验证 JSON 存在"))?;
        let xml_layout = parse_main_hud_xml(xml.expect("已验证 XML 存在"))?;
        if json_layout != xml_layout {
            return Err(CommandError::new(
                "MAIN_HUD_LAYOUT_DIVERGED",
                "main_hud/layout.json 与 layout.xml 的规范语义不一致",
                false,
            ));
        }
        json_layout
    } else {
        default_main_hud_layout()
    };

    let references = asset_references(&layout).into_iter()
        .chain(country_content_asset_references(&layout).into_iter().map(|((_, _, element), path)| (element, path)))
        .collect::<Vec<_>>();
    for (element, path) in &references {
        if !path.is_empty() && !assets.contains_key(path) {
            return Err(invalid(format!(
                "主 HUD 构件 {} 引用了不存在的图片 {path}",
                element.protocol_name()
            )));
        }
    }
    let mut assets = assets.into_values().collect::<Vec<_>>();
    for asset in &mut assets {
        asset.referenced_by = references
            .iter()
            .filter_map(|(element, path)| (path == &asset.path).then_some(*element))
            .collect();
    }
    assets.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(MainHudInspection {
        contract: MainHudResourceContract { initialized, files },
        project: CanonicalMainHudProject {
            initialized,
            layout,
            assets,
        },
    })
}

pub fn read_main_hud_state_files(
    root: &Path,
    contract: &MainHudResourceContract,
) -> Result<Vec<MainHudStateFile>, CommandError> {
    let inspection = inspect_main_hud_resource(root)?;
    if &inspection.contract != contract {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "主 HUD 工作副本的库存、SHA-256 或初始化状态已改变",
            false,
        ));
    }
    let root = canonical_directory(root, "主 HUD 工作副本")?;
    contract
        .files
        .keys()
        .map(|relative_path| {
            let path = root.join(relative_path.replace('/', std::path::MAIN_SEPARATOR_STR));
            let bytes = fs::read(&path)
                .map_err(|error| invalid(format!("无法读取 {relative_path}：{error}")))?;
            Ok(MainHudStateFile {
                relative_path: relative_path.clone(),
                bytes,
            })
        })
        .collect()
}

pub fn render_main_hud_asset_preview(
    root: &Path,
    source_assets_root: &Path,
    expected_contract: &MainHudResourceContract,
    expected_project: &CanonicalMainHudProject,
    element: MainHudElementId,
    wide: bool,
) -> Result<Vec<u8>, CommandError> {
    let relative_path = asset_references(&expected_project.layout)
        .get(&element)
        .filter(|path| !path.is_empty())
        .cloned();
    let Some(relative_path) = relative_path else {
        return render_original_main_hud_asset(source_assets_root, element, wide);
    };
    let asset = expected_project
        .assets
        .iter()
        .find(|asset| asset.path == relative_path)
        .ok_or_else(|| {
            CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                format!(
                    "主 HUD 构件 {} 的图片不在冻结资产库存中",
                    element.protocol_name()
                ),
                false,
            )
        })?;
    let contract = expected_contract.files.get(&relative_path).ok_or_else(|| {
        CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            format!(
                "主 HUD 构件 {} 的图片不在冻结文件库存中",
                element.protocol_name()
            ),
            false,
        )
    })?;
    if contract.byte_length != asset.byte_length || contract.sha256 != asset.sha256 {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            format!(
                "主 HUD 构件 {} 的资产与文件身份不一致",
                element.protocol_name()
            ),
            false,
        ));
    }
    let label = format!("主 HUD 构件 {}", element.protocol_name());
    render_exact_frozen_image_preview(FrozenImagePreviewSource {
        root,
        relative_path: &relative_path,
        expected_byte_length: contract.byte_length,
        expected_sha256: &contract.sha256,
        expected_width: asset.width,
        expected_height: asset.height,
        maximum_input_bytes: MAX_IMAGE_BYTES,
        label: &label,
    })
}

pub fn render_victory_result_preview_decoration(
    source_assets_root: &Path,
    decoration: VictoryResultPreviewDecoration,
) -> Result<Vec<u8>, CommandError> {
    match decoration {
        VictoryResultPreviewDecoration::RoundLabel => render_source_atlas_sprite_preview(
            source_assets_root,
            "text_cn_hd.xml",
            "text_round.png",
            "胜利结算回合数标题",
        ),
        VictoryResultPreviewDecoration::RatingLabel => render_source_atlas_sprite_preview(
            source_assets_root,
            "text_cn_hd.xml",
            "text_rating.png",
            "胜利结算评级标题",
        ),
        VictoryResultPreviewDecoration::MedalsLabel => render_source_atlas_sprite_preview(
            source_assets_root,
            "text_cn_hd.xml",
            "text_medals.png",
            "胜利结算获得勋章标题",
        ),
        VictoryResultPreviewDecoration::RankBadge => render_source_atlas_sprite_preview(
            source_assets_root,
            "ui2_hd.xml",
            "rank_2.png",
            "胜利结算军衔徽章",
        ),
        VictoryResultPreviewDecoration::CommanderMedal => {
            render_source_atlas_anchored_composition_preview(
                source_assets_root,
                "ui2_hd.xml",
                &["commander_level_1.png", "commander_star_1.png"],
                "胜利结算指挥官等级勋章",
            )
        }
    }
}

fn render_original_main_hud_asset(
    source_assets_root: &Path,
    element: MainHudElementId,
    wide: bool,
) -> Result<Vec<u8>, CommandError> {
    let label = format!("主 HUD 构件 {} 原游戏素材", element.protocol_name());
    if element.is_interface_screen() {
        return render_original_interface_screen_asset(source_assets_root, element, &label);
    }
    let round_popup_button_layers: Option<[&str; 2]> = match element {
        MainHudElementId::RoundPopupBank => Some(["blue_normal.png", "buttontext_bank.png"]),
        MainHudElementId::RoundPopupConfirm => Some(["green_normal.png", "buttontext_ok.png"]),
        _ => None,
    };
    if let Some(layers) = round_popup_button_layers {
        return render_source_atlas_anchored_composition_preview(
            source_assets_root,
            "ui1_hd.xml",
            &layers,
            &label,
        );
    }
    match element {
        MainHudElementId::RoundPopupBoard => {
            return render_source_atlas_sprite_preview(
                source_assets_root,
                "ui1_hd.xml",
                "roundstart_board.png",
                &label,
            );
        }
        MainHudElementId::RoundPopupRoundText
        | MainHudElementId::RoundPopupMoneyText
        | MainHudElementId::RoundPopupIndustryText => {
            return render_source_image_region_preview(
                source_assets_root,
                "num4_hd.png",
                (0, 0, 256, 256),
                &label,
            );
        }
        MainHudElementId::RoundPopupMedals => {
            return render_source_atlas_sprite_preview(
                source_assets_root,
                "ui2_hd.xml",
                "medal_soldiers_1.png",
                &label,
            );
        }
        _ => {}
    }
    let button_atlas = if wide { "ui_iPad.xml" } else { "ui1_hd.xml" };
    let button_layers: Option<[&str; 2]> = match element {
        MainHudElementId::Round => Some(["buttonboard_green.png", "gamebutton_round_normal.png"]),
        MainHudElementId::Card => Some(["buttonboard_blue.png", "gamebutton_card_normal.png"]),
        MainHudElementId::Pause => Some(["buttonboard_red.png", "gamebutton_pause_normal.png"]),
        MainHudElementId::Resources
        | MainHudElementId::TileInfo
        | MainHudElementId::ArmySelector => None,
        MainHudElementId::RoundPopupBoard
        | MainHudElementId::RoundPopupRoundText
        | MainHudElementId::RoundPopupMoneyText
        | MainHudElementId::RoundPopupIndustryText
        | MainHudElementId::RoundPopupMedals
        | MainHudElementId::RoundPopupBank
        | MainHudElementId::RoundPopupConfirm => {
            unreachable!("回合弹窗构件已在前置分支处理")
        }
        _ => unreachable!("新增界面元素已在前置分支处理"),
    };
    if let Some(layers) = button_layers {
        return render_source_atlas_anchored_composition_preview(
            source_assets_root,
            button_atlas,
            &layers,
            &label,
        );
    }
    let sprite_name = match element {
        MainHudElementId::Resources => "asset_board.png",
        MainHudElementId::TileInfo => "income_board.png",
        MainHudElementId::ArmySelector => "choosearmy_board.png",
        MainHudElementId::Round | MainHudElementId::Card | MainHudElementId::Pause => {
            unreachable!("按钮构件已在组合分支处理")
        }
        MainHudElementId::RoundPopupBoard
        | MainHudElementId::RoundPopupRoundText
        | MainHudElementId::RoundPopupMoneyText
        | MainHudElementId::RoundPopupIndustryText
        | MainHudElementId::RoundPopupMedals
        | MainHudElementId::RoundPopupBank
        | MainHudElementId::RoundPopupConfirm => {
            unreachable!("回合弹窗构件已在前置分支处理")
        }
        _ => unreachable!("新增界面元素已在前置分支处理"),
    };
    render_source_atlas_sprite_preview(source_assets_root, "ui1_hd.xml", sprite_name, &label)
}

fn render_original_interface_screen_asset(
    root: &Path,
    element: MainHudElementId,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    let common_button = |background: &'static str, text: &'static str| {
        render_source_cross_atlas_anchored_composition_preview(
            root,
            &[("ui1_hd.xml", background), ("text_cn_hd.xml", text)],
            label,
        )
    };
    let navigation_button = |background: &'static str, text: &'static str| {
        render_source_atlas_anchored_composition_preview(
            root,
            "ui1_hd.xml",
            &[background, text],
            label,
        )
    };
    let preview = match element {
        MainHudElementId::FloatingOverlayAutoPlayButton => render_source_image_region_preview(
            root,
            "ui_slices/button_hosting_normal.png",
            (0, 0, 72, 72),
            label,
        ),
        MainHudElementId::FloatingOverlayDiplomacyButton => render_source_image_region_preview(
            root,
            "ui_slices/button_diplomacy_normal.png",
            (0, 0, 72, 72),
            label,
        ),
        MainHudElementId::FloatingOverlayWarEventButton => render_source_image_region_preview(
            root,
            "ui_slices/button_event_normal.png",
            (0, 0, 72, 72),
            label,
        ),
        MainHudElementId::FloatingOverlayLlmJournalButton => {
            if root.join("ui_slices/button_round_details.png").is_file() {
                render_source_image_region_preview(root, "ui_slices/button_round_details.png", (0, 0, 1254, 1254), label)
            } else {
                render_transparent_preview(label)
            }
        },
        MainHudElementId::FloatingOverlayLlmJournalBackground => {
            if root.join("ui_slices/round_details_background.png").is_file() {
                render_source_image_region_preview(root, "ui_slices/round_details_background.png", (0, 0, 1024, 1536), label)
            } else {
                render_source_image_region_preview(root, "diplomacy_ui/panel_diplomacy_blank_hd.png", (0, 0, 768, 1152), label)
            }
        },
        MainHudElementId::FloatingOverlaySituationButton => render_source_image_region_preview(
            root,
            "ui_slices/button_situation_normal.png",
            (0, 0, 72, 72),
            label,
        ),
        MainHudElementId::FloatingOverlayAutoPlayBackground => render_source_image_region_preview(
            root, "ui_slices/hosting_confirm_dialog_background.png", (0, 0, 1672, 941), label,
        ),
        MainHudElementId::FloatingOverlayDiplomacyBackground => render_source_image_region_preview(
            root, "diplomacy_ui/panel_diplomacy_blank_hd.png", (0, 0, 768, 1152), label,
        ),
        MainHudElementId::FloatingOverlayWarEventBackground => render_source_event_popup_board_preview(root),
        MainHudElementId::FloatingOverlaySituationBackground => {
            render_source_image_region_preview(
                root,
                "ui_slices/global_situation_background.png",
                (0, 0, 1619, 972),
                label,
            )
        },
        MainHudElementId::FloatingOverlayCommandStatus => render_source_image_region_preview(
            root,
            "ui_slices/hosting_command_status.png",
            (0, 0, 1200, 298),
            label,
        ),
        MainHudElementId::FloatingOverlayAutoPlayStatusBar => {
            render_source_image_region_preview(
                root,
                "ui_slices/hosting_running_bar.png",
                (0, 0, 1400, 297),
                label,
            )
        }
        MainHudElementId::BattleIntroBoard => {
            render_source_battle_intro_board_preview(root)
        }
        MainHudElementId::BattleIntroConfirm => {
            render_source_battle_intro_confirm_preview(root)
        }
        MainHudElementId::LoadingScreenBackground => render_loading_background_preview(label),
        MainHudElementId::LoadingScreenTitleDefault => render_source_image_region_preview(
            root,
            "loading_title@2x.png",
            (0, 0, 428, 118),
            label,
        ),
        MainHudElementId::LoadingScreenTitleCn => render_source_image_region_preview(
            root,
            "loading_title_cn@2x.png",
            (0, 0, 428, 118),
            label,
        ),
        MainHudElementId::LoadingScreenIndicatorDefault => render_source_image_region_preview(
            root,
            "loading@2x.png",
            (0, 0, 156, 22),
            label,
        ),
        MainHudElementId::LoadingScreenIndicatorCn => render_source_image_region_preview(
            root,
            "loading_cn@2x.png",
            (0, 0, 156, 22),
            label,
        ),
        MainHudElementId::BankScreenBackground => render_source_image_region_preview(
            root,
            "bankbg-568h@2x.webp",
            (0, 0, 1136, 640),
            label,
        ),
        MainHudElementId::BankScreenTitle => {
            render_source_atlas_sprite_preview(root, "text_cn_hd.xml", "text_bank.png", label)
        }
        MainHudElementId::BankScreenMoney20 => {
            render_source_atlas_sprite_preview(root, "ui2_hd.xml", "button_money20.png", label)
        }
        MainHudElementId::BankScreenMoney100 => {
            render_source_atlas_sprite_preview(root, "ui2_hd.xml", "button_money100.png", label)
        }
        MainHudElementId::BankScreenIndustrial10 => render_source_atlas_sprite_preview(
            root,
            "ui2_hd.xml",
            "button_Industrial10.png",
            label,
        ),
        MainHudElementId::BankScreenIndustrial50 => render_source_atlas_sprite_preview(
            root,
            "ui2_hd.xml",
            "button_Industrial50.png",
            label,
        ),
        MainHudElementId::BankScreenAssetCounter => {
            render_source_atlas_sprite_preview(root, "ui1_hd.xml", "asset_board.png", label)
        }
        MainHudElementId::BankScreenMedalCounter => {
            render_source_atlas_sprite_preview(root, "ui2_hd.xml", "player_medal.png", label)
        }
        MainHudElementId::BankScreenMedalAdd => {
            render_source_atlas_anchored_composition_preview(
                root,
                "ui2_hd.xml",
                &["buymedalbutton.png", "buymedalbutton_add.png"],
                label,
            )
        }
        MainHudElementId::BankScreenTip => render_transparent_preview(label),
        MainHudElementId::BankScreenBack => {
            navigation_button("buttonboard_gray.png", "buttontext_back.png")
        }
        MainHudElementId::PausePopupBoard => {
            render_source_atlas_sprite_preview(root, "ui1_hd.xml", "menubox.png", label)
        }
        MainHudElementId::PausePopupResume => {
            common_button("longgreen_normal.png", "buttontext_resume.png")
        }
        MainHudElementId::PausePopupSave => {
            common_button("longgreen_normal.png", "buttontext_save.png")
        }
        MainHudElementId::PausePopupOptions => {
            common_button("longgreen_normal.png", "buttontext_options.png")
        }
        MainHudElementId::PausePopupRestart => {
            common_button("longred_normal.png", "buttontext_restart.png")
        }
        MainHudElementId::PausePopupQuit => {
            common_button("longred_normal.png", "buttontext_quit.png")
        }
        MainHudElementId::SaveScreenBackground
        | MainHudElementId::OptionsScreenBackground
        | MainHudElementId::CommanderScreenBackground => render_source_image_region_preview(
            root,
            "commonbg-640h@2x.png",
            (0, 0, 1280, 640),
            label,
        ),
        MainHudElementId::SaveScreenAutoSlot => {
            render_source_atlas_sprite_preview(root, "ui2_hd.xml", "btnsaveback2.png", label)
        }
        MainHudElementId::SaveScreenLeftTop
        | MainHudElementId::SaveScreenLeftMiddle
        | MainHudElementId::SaveScreenLeftBottom
        | MainHudElementId::SaveScreenRightTop
        | MainHudElementId::SaveScreenRightMiddle
        | MainHudElementId::SaveScreenRightBottom => {
            render_source_atlas_sprite_preview(root, "ui2_hd.xml", "btnsaveback1.png", label)
        }
        MainHudElementId::SaveScreenBack
        | MainHudElementId::OptionsScreenBack
        | MainHudElementId::CommanderScreenBack
        | MainHudElementId::CountrySelectBack => {
            navigation_button("buttonboard_gray.png", "buttontext_back.png")
        }
        MainHudElementId::SaveScreenConfirm
        | MainHudElementId::OptionsScreenConfirm
        | MainHudElementId::CountrySelectConfirm => {
            navigation_button("buttonboard_green.png", "buttontext_ok.png")
        }
        MainHudElementId::OptionsScreenBoard => render_source_image_region_preview(
            root,
            "board_options@2x.webp",
            (0, 0, 1024, 558),
            label,
        ),
        MainHudElementId::OptionsScreenMusic => {
            render_source_atlas_sprite_preview(root, "text_cn_hd.xml", "text_music.png", label)
        }
        MainHudElementId::OptionsScreenEffects => {
            render_source_atlas_sprite_preview(root, "text_cn_hd.xml", "text_sfx.png", label)
        }
        MainHudElementId::OptionsScreenAnimation => render_source_atlas_sprite_preview(
            root,
            "text_cn_hd.xml",
            "text_animation.png",
            label,
        ),
        MainHudElementId::OptionsScreenSpeed => {
            render_source_atlas_sprite_preview(root, "text_cn_hd.xml", "text_speed.png", label)
        }
        MainHudElementId::CommanderScreenPortrait => render_source_image_region_preview(
            root,
            "commander@2x.png",
            (0, 0, 479, 708),
            label,
        ),
        MainHudElementId::CommanderScreenInfoBoard => render_source_image_region_preview(
            root,
            "board_commander_intro@2x.webp",
            (0, 0, 707, 309),
            label,
        ),
        MainHudElementId::CommanderScreenWoodenBox => render_source_image_region_preview(
            root,
            "commander_woodenbox@2x.png",
            (0, 0, 674, 366),
            label,
        ),
        MainHudElementId::CommanderScreenIntroBoard => render_source_image_region_preview(
            root,
            "board_common@2x.webp",
            (0, 0, 1024, 530),
            label,
        ),
        MainHudElementId::CommanderScreenRankMedal => render_source_atlas_composition_preview(
            root,
            "ui2_hd.xml",
            102,
            135,
            &[
                ("medal_arrow.png", 46, 6, 19, 17),
                ("commander_level_1.png", 27, 28, 60, 95),
                ("commander_star_1.png", 45, 80, 20, 18),
            ],
            label,
        ),
        MainHudElementId::CommanderScreenWarMedals => render_source_atlas_composition_preview(
            root,
            "ui2_hd.xml",
            188,
            142,
            &[
                ("medal_arrow.png", 9, 0, 19, 17),
                ("medal_arrow.png", 68, 0, 19, 17),
                ("medal_arrow.png", 126, 0, 19, 17),
                ("medal_soldiers_0.png", 0, 22, 41, 64),
                ("medal_airforce_0.png", 59, 22, 41, 64),
                ("medal_cannon_0.png", 118, 22, 41, 64),
                ("medal_arrow.png", 38, 56, 19, 17),
                ("medal_arrow.png", 97, 56, 19, 17),
                ("medal_arrow.png", 156, 56, 19, 17),
                ("medal_panzer_0.png", 30, 78, 41, 64),
                ("medal_navy_0.png", 88, 78, 41, 64),
                ("medal_honor_0.png", 147, 78, 41, 64),
            ],
            label,
        ),
        MainHudElementId::CommanderScreenMedalCounter
        | MainHudElementId::CountrySelectMedalCounter => render_source_atlas_composition_preview(
            root,
            "ui2_hd.xml",
            116,
            30,
            &[
                ("player_medal.png", 0, 3, 73, 25),
                ("buymedalbutton.png", 80, 1, 36, 29),
                ("buymedalbutton_add.png", 90, 7, 16, 16),
            ],
            label,
        ),
        MainHudElementId::CommanderScreenUpgrade => {
            render_source_atlas_anchored_composition_preview(
                root,
                "ui2_hd.xml",
                &["buymedalbutton.png", "buymedalbutton_add.png"],
                label,
            )
        }
        MainHudElementId::CountrySelectMap => {
            render_source_conquest_country_map_preview(root, label)
        }
        MainHudElementId::CountrySelectFlags => {
            render_source_conquest_country_flags_preview(root, label)
        }
        MainHudElementId::CountrySelectIntroBoard => {
            render_source_conquest_country_list_background_preview(root, label)
        }
        MainHudElementId::CountrySelectList => {
            render_source_conquest_country_list_preview(root, label)
        }
        MainHudElementId::CountrySelectNewBackground => {
            render_source_country_select_new_background_preview(root, label)
        }
        MainHudElementId::CountrySelectNewFlagStrip => {
            render_source_country_select_new_flag_strip_preview(root, label)
                .or_else(|_| render_source_conquest_country_list_preview(root, label))
        }
        MainHudElementId::CountrySelectNewPortrait => {
            render_source_country_select_new_portrait_preview(root, label)
        }
        MainHudElementId::CountrySelectNewDescriptionBoard => {
            render_source_country_select_new_description_board_preview(root, label)
        }
        MainHudElementId::BattleIntroTitle
        | MainHudElementId::BattleIntroAge
        | MainHudElementId::BattleIntroDescription
        | MainHudElementId::BattleIntroVictory
        | MainHudElementId::BattleIntroGreatVictory
        | MainHudElementId::CountrySelectVictoryText
        | MainHudElementId::OptionsScreenHighDefinition
        | MainHudElementId::CountrySelectNewTitleText
        | MainHudElementId::CountrySelectNewDescriptionText => render_transparent_preview(label),
        MainHudElementId::VictoryResultBackground => render_source_image_region_preview(
            root,
            "commonbg-568h@2x.png",
            (0, 0, 1136, 640),
            label,
        ),
        MainHudElementId::VictoryResultBoard => render_source_image_region_preview(
            root,
            "board_result@2x.webp",
            (0, 0, 680, 544),
            label,
        ),
        MainHudElementId::VictoryResultCommander => render_source_image_region_preview(
            root,
            "commander@2x.png",
            (51, 0, 428, 630),
            label,
        ),
        MainHudElementId::VictoryResultRankStars => render_source_atlas_composition_preview(
            root,
            "ui2_hd.xml",
            122,
            38,
            &[
                ("rank_star.png", 0, 0, 42, 38),
                ("rank_star.png", 40, 0, 42, 38),
                ("rank_star.png", 80, 0, 42, 38),
            ],
            label,
        ),
        MainHudElementId::VictoryResultMedal => render_source_atlas_composition_preview(
            root,
            "ui2_hd.xml",
            32,
            154,
            &[
                ("medal.png", 0, 0, 32, 46),
                ("medal.png", 0, 108, 32, 46),
            ],
            label,
        ),
        MainHudElementId::VictoryResultBack => {
            navigation_button("buttonboard_gray.png", "buttontext_back.png")
        }
        MainHudElementId::VictoryResultNext => {
            navigation_button("buttonboard_green.png", "buttontext_next.png")
        }
        MainHudElementId::VictoryResultRestart => {
            common_button("longred_normal.png", "buttontext_restart.png")
        }
        _ => Err(invalid(format!(
            "界面构件 {} 没有原游戏预览映射",
            element.protocol_name()
        ))),
    }?;
    if matches!(
        element,
        MainHudElementId::PausePopupBoard
            | MainHudElementId::PausePopupResume
            | MainHudElementId::PausePopupSave
            | MainHudElementId::PausePopupOptions
            | MainHudElementId::PausePopupRestart
            | MainHudElementId::PausePopupQuit
            | MainHudElementId::SaveScreenAutoSlot
            | MainHudElementId::SaveScreenLeftTop
            | MainHudElementId::SaveScreenLeftMiddle
            | MainHudElementId::SaveScreenLeftBottom
            | MainHudElementId::SaveScreenRightTop
            | MainHudElementId::SaveScreenRightMiddle
            | MainHudElementId::SaveScreenRightBottom
            | MainHudElementId::SaveScreenBack
            | MainHudElementId::SaveScreenConfirm
            | MainHudElementId::OptionsScreenMusic
            | MainHudElementId::OptionsScreenEffects
            | MainHudElementId::OptionsScreenAnimation
            | MainHudElementId::OptionsScreenSpeed
            | MainHudElementId::OptionsScreenBack
            | MainHudElementId::OptionsScreenConfirm
            | MainHudElementId::CommanderScreenMedalCounter
            | MainHudElementId::CommanderScreenUpgrade
            | MainHudElementId::CommanderScreenBack
            | MainHudElementId::CountrySelectMedalCounter
            | MainHudElementId::CountrySelectBack
            | MainHudElementId::CountrySelectConfirm
            | MainHudElementId::VictoryResultBack
            | MainHudElementId::VictoryResultNext
            | MainHudElementId::VictoryResultRestart
            | MainHudElementId::BankScreenTitle
            | MainHudElementId::BankScreenMoney20
            | MainHudElementId::BankScreenMoney100
            | MainHudElementId::BankScreenIndustrial10
            | MainHudElementId::BankScreenIndustrial50
            | MainHudElementId::BankScreenAssetCounter
            | MainHudElementId::BankScreenMedalCounter
            | MainHudElementId::BankScreenMedalAdd
            | MainHudElementId::BankScreenBack
            | MainHudElementId::FloatingOverlayAutoPlayButton
            | MainHudElementId::FloatingOverlayDiplomacyButton
            | MainHudElementId::FloatingOverlayWarEventButton
            | MainHudElementId::FloatingOverlaySituationButton
            | MainHudElementId::FloatingOverlayLlmJournalButton
            | MainHudElementId::FloatingOverlayCommandStatus
            | MainHudElementId::FloatingOverlayAutoPlayStatusBar
    ) {
        trim_transparent_preview(&preview, label)
    } else {
        Ok(preview)
    }
}

fn render_loading_background_preview(label: &str) -> Result<Vec<u8>, CommandError> {
    let image = RgbaImage::from_pixel(4, 4, Rgba([0, 0, 0, 255]));
    let mut output = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image)
        .write_to(&mut output, ImageFormat::Png)
        .map_err(|error| invalid(format!("无法编码 {label}：{error}")))?;
    Ok(output.into_inner())
}

fn render_transparent_preview(label: &str) -> Result<Vec<u8>, CommandError> {
    let image = RgbaImage::from_pixel(4, 4, Rgba([0, 0, 0, 0]));
    let mut output = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image)
        .write_to(&mut output, ImageFormat::Png)
        .map_err(|error| invalid(format!("无法编码 {label}：{error}")))?;
    Ok(output.into_inner())
}

pub fn encode_main_hud_layout_files(
    layout: &CanonicalMainHudLayout,
) -> Result<[MainHudStateFile; 2], CommandError> {
    validate_main_hud_layout(layout)?;
    let mut json = serde_json::to_vec_pretty(layout)
        .map_err(|error| CommandError::internal(format!("无法编码主 HUD JSON：{error}")))?;
    json.push(b'\n');
    Ok([
        MainHudStateFile {
            relative_path: MAIN_HUD_JSON_PATH.into(),
            bytes: json,
        },
        MainHudStateFile {
            relative_path: MAIN_HUD_XML_PATH.into(),
            bytes: encode_main_hud_xml(layout)?,
        },
    ])
}

pub fn inspect_external_main_hud_asset(
    source_path: &Path,
    element: MainHudElementId,
) -> Result<MainHudExternalAsset, CommandError> {
    let metadata = fs::symlink_metadata(source_path)
        .map_err(|error| invalid_asset(format!("无法读取待导入图片：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid_asset("待导入主 HUD 图片必须是非符号链接普通文件"));
    }
    if metadata.len() == 0 || metadata.len() > MAX_IMAGE_BYTES {
        return Err(invalid_asset("待导入主 HUD 图片必须非空且不超过 20 MiB"));
    }
    let canonical = fs::canonicalize(source_path)
        .map_err(|error| invalid_asset(format!("无法规范化待导入图片：{error}")))?;
    let bytes = fs::read(&canonical)
        .map_err(|error| invalid_asset(format!("无法读取待导入图片：{error}")))?;
    let format = image_format(&bytes)?;
    let relative_path = format!(
        "{MAIN_HUD_DIRECTORY}/{}.{}",
        element.file_stem(),
        canonical_extension(format)
    );
    let mut asset = inspect_image_bytes(&relative_path, &bytes)?;
    asset.referenced_by = vec![element];
    Ok(MainHudExternalAsset {
        relative_path,
        bytes,
        asset,
    })
}

pub fn validate_main_hud_layout(layout: &CanonicalMainHudLayout) -> Result<(), CommandError> {
    if layout.version != 1 {
        return Err(invalid("主 HUD 规范布局版本必须是 1"));
    }
    for (element, value) in element_entries(layout) {
        let (normal_width, normal_height) = element_canvas_size(element, false);
        let (wide_width, wide_height) = element_canvas_size(element, true);
        let minimum_size = if element.is_loading_screen() { 1 } else { 16 };
        validate_rect(
            element.protocol_name(),
            "normal",
            &value.layouts.normal,
            normal_width,
            normal_height,
            minimum_size,
        )?;
        validate_rect(
            element.protocol_name(),
            "wide",
            &value.layouts.wide,
            wide_width,
            wide_height,
            minimum_size,
        )?;
        if matches!(
            element,
            MainHudElementId::LoadingScreenTip
                | MainHudElementId::BattleIntroTitle
                | MainHudElementId::BattleIntroAge
                | MainHudElementId::BattleIntroDescription
                | MainHudElementId::BattleIntroVictory
                | MainHudElementId::BattleIntroGreatVictory
                | MainHudElementId::CountrySelectVictoryText
                | MainHudElementId::OptionsScreenHighDefinition
                | MainHudElementId::CountrySelectNewTitleText
                | MainHudElementId::CountrySelectNewDescriptionText
        ) && !value.asset.is_empty()
        {
            return Err(invalid("文字区域不能引用图片素材"));
        }
        validate_asset_path(
            &value.asset,
            &format!("elements.{}.asset", element.protocol_name()),
        )?;
    }
    if layout.country_select_new_page.star_count > 6 {
        return Err(invalid("欧三页面星星数量必须位于 0 到 6"));
    }
    if layout.country_select_new_page.description_text.chars().count() > 4096 {
        return Err(invalid("欧三页面描述文字不能超过 4096 个字符"));
    }
    if layout.country_select_new_page.countries.len() > 4096 {
        return Err(invalid("欧三页面国家内容超过 4096 项上限"));
    }
    let mut identities = BTreeSet::new();
    for content in &layout.country_select_new_page.countries {
        validate_country_content_target(content.conquest_index, &content.country_id)?;
        if !identities.insert((content.conquest_index, content.country_id.to_ascii_lowercase())) {
            return Err(invalid("同一征服剧本不能重复配置同一个国家"));
        }
        if content.title.chars().count() > 128 || content.description.chars().count() > 4096 {
            return Err(invalid("国家标题或介绍超过长度上限"));
        }
        validate_asset_path(&content.portrait, "country.portrait")?;
        validate_asset_path(&content.description_image, "country.descriptionImage")?;
    }
    Ok(())
}

pub fn validate_country_content_target(index: u32, id: &str) -> Result<(), CommandError> {
    if !(1..=128).contains(&index) || id.is_empty() || id.len() > 64
        || !id.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-') {
        return Err(invalid("国家内容必须使用有效的征服索引与国家 ID"));
    }
    Ok(())
}

pub fn country_content_asset_references(layout: &CanonicalMainHudLayout) -> BTreeMap<(u32, String, MainHudElementId), String> {
    let mut references = BTreeMap::new();
    for content in &layout.country_select_new_page.countries {
        for (element, path) in [
            (MainHudElementId::CountrySelectNewPortrait, &content.portrait),
            (MainHudElementId::CountrySelectNewDescriptionImage, &content.description_image),
        ] {
            if !path.is_empty() {
                references.insert((content.conquest_index, content.country_id.clone(), element), path.clone());
            }
        }
    }
    references
}

pub fn asset_references(layout: &CanonicalMainHudLayout) -> BTreeMap<MainHudElementId, String> {
    element_entries(layout)
        .into_iter()
        .map(|(id, element)| (id, element.asset.clone()))
        .collect()
}

pub fn set_asset_reference(
    layout: &mut CanonicalMainHudLayout,
    element: MainHudElementId,
    path: String,
) {
    element_mut(layout, element).asset = path;
}

pub fn default_main_hud_layout() -> CanonicalMainHudLayout {
    let element =
        |normal: CanonicalMainHudRect, wide: CanonicalMainHudRect| CanonicalMainHudElement {
            visible: true,
            asset: String::new(),
            layouts: CanonicalMainHudVariantLayouts { normal, wide },
        };
    let rect = |x, y, width, height| CanonicalMainHudRect {
        x,
        y,
        width,
        height,
    };
    CanonicalMainHudLayout {
        version: 1,
        elements: CanonicalMainHudElements {
            round: element(rect(448, 290, 32, 30), rect(984, 730, 40, 38)),
            card: element(rect(0, 290, 32, 30), rect(0, 730, 40, 38)),
            pause: element(rect(448, 0, 32, 30), rect(984, 0, 40, 38)),
            resources: element(rect(0, 0, 104, 38), rect(0, 0, 104, 38)),
            tile_info: element(rect(0, 0, 104, 38), rect(0, 0, 104, 38)),
            army_selector: element(rect(420, 40, 60, 240), rect(964, 264, 60, 240)),
            round_popup_board: default_round_popup_board(),
            round_popup_round_text: default_round_popup_round_text(),
            round_popup_money_text: default_round_popup_money_text(),
            round_popup_industry_text: default_round_popup_industry_text(),
            round_popup_medals: default_round_popup_medals(),
            round_popup_bank: default_round_popup_bank(),
            round_popup_confirm: default_round_popup_confirm(),
        },
        interface_screens: default_interface_screen_elements(),
        country_select_new_page: CanonicalCountrySelectNewPage::default(),
        floating_overlay: CanonicalFloatingOverlaySettings::default(),
    }
}

fn parse_main_hud_json(bytes: &[u8]) -> Result<CanonicalMainHudLayout, CommandError> {
    let mut layout: CanonicalMainHudLayout = serde_json::from_slice(bytes)
        .map_err(|error| invalid(format!("主 HUD JSON 不是严格的 UTF-8 v1 配置：{error}")))?;
    for (id, element) in default_interface_screen_elements() {
        layout.interface_screens.entry(id).or_insert(element);
    }
    migrate_legacy_country_select_background(&mut layout);
    migrate_legacy_relation_icon(&mut layout);
    validate_main_hud_layout(&layout)?;
    Ok(layout)
}

fn migrate_legacy_relation_icon(layout: &mut CanonicalMainHudLayout) {
    let Some(element) = layout.interface_screens.get_mut("floatingOverlayCommandStatus") else {
        return;
    };
    for rect in [&mut element.layouts.normal, &mut element.layouts.wide] {
        if rect.x == 56 && rect.y == 32 && rect.width == 28 && rect.height == 28 {
            *rect = CanonicalMainHudRect { x: 155, y: 159, width: 330, height: 42 };
        }
    }
}

fn migrate_legacy_country_select_background(layout: &mut CanonicalMainHudLayout) {
    const ELEMENT: &str = "countrySelectIntroBoard";
    const LEGACY: CanonicalMainHudRect = CanonicalMainHudRect {
        x: 291,
        y: 68,
        width: 249,
        height: 190,
    };
    let Some(element) = layout.interface_screens.get_mut(ELEMENT) else {
        return;
    };
    if !element.visible
        || !element.asset.is_empty()
        || element.layouts.normal != LEGACY
        || element.layouts.wide != LEGACY
    {
        return;
    }
    if let Some(default) = default_interface_screen_elements().get(ELEMENT) {
        element.layouts = default.layouts.clone();
    }
}

fn parse_optional_xml_bool(
    value: Option<&str>,
    fallback: bool,
    field: &str,
) -> Result<bool, CommandError> {
    match value {
        None => Ok(fallback),
        Some("0") => Ok(false),
        Some("1") => Ok(true),
        Some(_) => Err(invalid(format!("{field} 必须为 0 或 1"))),
    }
}

fn parse_main_hud_xml(bytes: &[u8]) -> Result<CanonicalMainHudLayout, CommandError> {
    let source = std::str::from_utf8(bytes).map_err(|_| invalid("主 HUD XML 必须是 UTF-8"))?;
    validate_xml_envelope(source)?;
    let raw: XmlLayout = quick_xml::de::from_str(source)
        .map_err(|error| invalid(format!("无法解析主 HUD XML：{error}")))?;
    let mut elements = BTreeMap::new();
    for element in raw.elements {
        if elements.insert(element.id.clone(), element).is_some() {
            return Err(invalid("主 HUD XML 含重复 element"));
        }
    }
    let expected = MainHudElementId::ALL
        .into_iter()
        .map(MainHudElementId::protocol_name)
        .map(str::to_owned)
        .collect::<BTreeSet<_>>();
    let required = [
        MainHudElementId::Round,
        MainHudElementId::Card,
        MainHudElementId::Pause,
        MainHudElementId::Resources,
        MainHudElementId::TileInfo,
        MainHudElementId::ArmySelector,
    ]
    .into_iter()
    .map(MainHudElementId::protocol_name)
    .map(str::to_owned)
    .collect::<BTreeSet<_>>();
    let provided = elements.keys().cloned().collect::<BTreeSet<_>>();
    if !provided.is_subset(&expected) || !required.is_subset(&provided) {
        return Err(invalid("主 HUD XML 的 element 集合不完整或含未知项"));
    }
    let mut take = |id: MainHudElementId| -> Result<CanonicalMainHudElement, CommandError> {
        let value = elements
            .remove(id.protocol_name())
            .ok_or_else(|| invalid("主 HUD XML 缺少固定构件"))?;
        let mut layouts = BTreeMap::new();
        for layout in value.layouts {
            if layouts.insert(layout.mode.clone(), layout).is_some() {
                return Err(invalid(format!(
                    "主 HUD 构件 {} 含重复 layout mode",
                    id.protocol_name()
                )));
            }
        }
        if layouts.keys().map(String::as_str).collect::<BTreeSet<_>>()
            != BTreeSet::from(["normal", "wide"])
        {
            return Err(invalid(format!(
                "主 HUD 构件 {} 必须完整提供 normal 与 wide 布局",
                id.protocol_name()
            )));
        }
        let rect = |value: XmlRect| CanonicalMainHudRect {
            x: value.x,
            y: value.y,
            width: value.width,
            height: value.height,
        };
        Ok(CanonicalMainHudElement {
            visible: match value.visible.as_str() {
                "0" => false,
                "1" => true,
                _ => return Err(invalid("主 HUD visible 必须为 0 或 1")),
            },
            asset: value.asset,
            layouts: CanonicalMainHudVariantLayouts {
                normal: rect(layouts.remove("normal").expect("已验证 normal 存在")),
                wide: rect(layouts.remove("wide").expect("已验证 wide 存在")),
            },
        })
    };
    let mut interface_screens = default_interface_screen_elements();
    for id in MainHudElementId::ALL
        .into_iter()
        .filter(|id| id.is_interface_screen())
    {
        if provided.contains(id.protocol_name()) {
            interface_screens.insert(id.protocol_name().to_owned(), take(id)?);
        }
    }
    let country_select_new_page = if let Some(value) = raw.country_select_new_page {
        let description_visible = match value.description_visible.as_deref() {
            None | Some("1") => true,
            Some("0") => false,
            Some(_) => return Err(invalid("欧三页面 descriptionVisible 必须为 0 或 1")),
        };
        CanonicalCountrySelectNewPage {
            star_count: value.star_count.unwrap_or(3),
            description_text: value.description_text.unwrap_or_default(),
            description_visible,
            countries: value.countries.into_iter().map(|content| domain::CanonicalCountrySelectContent {
                conquest_index: content.conquest_index,
                country_id: content.country_id,
                title: content.title,
                description: content.description,
                portrait: content.portrait,
                description_image: content.description_image,
            }).collect(),
        }
    } else {
        CanonicalCountrySelectNewPage::default()
    };
    let floating_overlay = if let Some(value) = raw.floating_overlay {
        CanonicalFloatingOverlaySettings {
            llm_journal: parse_optional_xml_bool(value.llm_journal.as_deref(), true, "悬浮窗 llmJournal")?,
            auto_play: parse_optional_xml_bool(
                value.auto_play.as_deref(),
                true,
                "悬浮窗 autoPlay",
            )?,
            diplomacy: parse_optional_xml_bool(
                value.diplomacy.as_deref(),
                true,
                "悬浮窗 diplomacy",
            )?,
            war_event: parse_optional_xml_bool(
                value.war_event.as_deref(),
                true,
                "悬浮窗 warEvent",
            )?,
            situation: parse_optional_xml_bool(
                value.situation.as_deref(),
                true,
                "悬浮窗 situation",
            )?,
        }
    } else {
        CanonicalFloatingOverlaySettings::default()
    };
    let mut layout = CanonicalMainHudLayout {
        version: raw.version,
        elements: CanonicalMainHudElements {
            round: take(MainHudElementId::Round)?,
            card: take(MainHudElementId::Card)?,
            pause: take(MainHudElementId::Pause)?,
            resources: take(MainHudElementId::Resources)?,
            tile_info: take(MainHudElementId::TileInfo)?,
            army_selector: take(MainHudElementId::ArmySelector)?,
            round_popup_board: if provided
                .contains(MainHudElementId::RoundPopupBoard.protocol_name())
            {
                take(MainHudElementId::RoundPopupBoard)?
            } else {
                default_round_popup_board()
            },
            round_popup_round_text: if provided
                .contains(MainHudElementId::RoundPopupRoundText.protocol_name())
            {
                take(MainHudElementId::RoundPopupRoundText)?
            } else {
                default_round_popup_round_text()
            },
            round_popup_money_text: if provided
                .contains(MainHudElementId::RoundPopupMoneyText.protocol_name())
            {
                take(MainHudElementId::RoundPopupMoneyText)?
            } else {
                default_round_popup_money_text()
            },
            round_popup_industry_text: if provided
                .contains(MainHudElementId::RoundPopupIndustryText.protocol_name())
            {
                take(MainHudElementId::RoundPopupIndustryText)?
            } else {
                default_round_popup_industry_text()
            },
            round_popup_medals: if provided
                .contains(MainHudElementId::RoundPopupMedals.protocol_name())
            {
                take(MainHudElementId::RoundPopupMedals)?
            } else {
                default_round_popup_medals()
            },
            round_popup_bank: if provided.contains(MainHudElementId::RoundPopupBank.protocol_name())
            {
                take(MainHudElementId::RoundPopupBank)?
            } else {
                default_round_popup_bank()
            },
            round_popup_confirm: if provided
                .contains(MainHudElementId::RoundPopupConfirm.protocol_name())
            {
                take(MainHudElementId::RoundPopupConfirm)?
            } else {
                default_round_popup_confirm()
            },
        },
        interface_screens,
        country_select_new_page,
        floating_overlay,
    };
    migrate_legacy_country_select_background(&mut layout);
    migrate_legacy_relation_icon(&mut layout);
    validate_main_hud_layout(&layout)?;
    Ok(layout)
}

fn encode_main_hud_xml(layout: &CanonicalMainHudLayout) -> Result<Vec<u8>, CommandError> {
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2);
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("utf-8"), None)))
        .map_err(xml_encode_error)?;
    let version = layout.version.to_string();
    let mut root = BytesStart::new("mainHud");
    root.push_attribute(("version", version.as_str()));
    writer
        .write_event(Event::Start(root))
        .map_err(xml_encode_error)?;
    for (id, element) in element_entries(layout) {
        let mut node = BytesStart::new("element");
        node.push_attribute(("id", id.protocol_name()));
        node.push_attribute(("visible", if element.visible { "1" } else { "0" }));
        node.push_attribute(("asset", element.asset.as_str()));
        writer
            .write_event(Event::Start(node))
            .map_err(xml_encode_error)?;
        write_xml_rect(&mut writer, "normal", &element.layouts.normal)?;
        write_xml_rect(&mut writer, "wide", &element.layouts.wide)?;
        writer
            .write_event(Event::End(BytesEnd::new("element")))
            .map_err(xml_encode_error)?;
    }
    let star_count = layout.country_select_new_page.star_count.to_string();
    let description_visible = if layout.country_select_new_page.description_visible {
        "1"
    } else {
        "0"
    };
    let mut new_page = BytesStart::new("countrySelectNewPage");
    new_page.push_attribute(("starCount", star_count.as_str()));
    new_page.push_attribute(("descriptionVisible", description_visible));
    push_text_attribute(&mut new_page, "descriptionText", &layout.country_select_new_page.description_text);
    writer
        .write_event(Event::Start(new_page))
        .map_err(xml_encode_error)?;
    for content in &layout.country_select_new_page.countries {
        let mut node = BytesStart::new("country");
        let index = content.conquest_index.to_string();
        node.push_attribute(("conquestIndex", index.as_str()));
        node.push_attribute(("countryId", content.country_id.as_str()));
        push_text_attribute(&mut node, "title", &content.title);
        push_text_attribute(&mut node, "description", &content.description);
        node.push_attribute(("portrait", content.portrait.as_str()));
        node.push_attribute(("descriptionImage", content.description_image.as_str()));
        writer.write_event(Event::Empty(node)).map_err(xml_encode_error)?;
    }
    writer.write_event(Event::End(BytesEnd::new("countrySelectNewPage"))).map_err(xml_encode_error)?;
    let mut floating_overlay = BytesStart::new("floatingOverlay");
    floating_overlay.push_attribute((
        "autoPlay",
        if layout.floating_overlay.auto_play { "1" } else { "0" },
    ));
    floating_overlay.push_attribute((
        "diplomacy",
        if layout.floating_overlay.diplomacy { "1" } else { "0" },
    ));
    floating_overlay.push_attribute((
        "warEvent",
        if layout.floating_overlay.war_event { "1" } else { "0" },
    ));
    floating_overlay.push_attribute((
        "situation",
        if layout.floating_overlay.situation { "1" } else { "0" },
    ));
    floating_overlay.push_attribute(("llmJournal", if layout.floating_overlay.llm_journal { "1" } else { "0" }));
    writer
        .write_event(Event::Empty(floating_overlay))
        .map_err(xml_encode_error)?;
    writer
        .write_event(Event::End(BytesEnd::new("mainHud")))
        .map_err(xml_encode_error)?;
    writer
        .get_mut()
        .write_all(b"\n")
        .map_err(|error| CommandError::internal(format!("无法结束主 HUD XML：{error}")))?;
    Ok(writer.into_inner().into_inner())
}

fn push_text_attribute(node: &mut BytesStart<'_>, name: &'static str, value: &str) {
    
    let escaped = quick_xml::escape::escape(value)
        .replace('\n', "&#10;").replace('\r', "&#13;").replace('\t', "&#9;");
    node.push_attribute(quick_xml::events::attributes::Attribute {
        key: quick_xml::name::QName(name.as_bytes()),
        value: std::borrow::Cow::Owned(escaped.into_bytes()),
    });
}

fn write_xml_rect(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    mode: &str,
    rect: &CanonicalMainHudRect,
) -> Result<(), CommandError> {
    let values = [rect.x, rect.y, rect.width, rect.height].map(|value| value.to_string());
    let mut node = BytesStart::new("layout");
    node.push_attribute(("mode", mode));
    node.push_attribute(("x", values[0].as_str()));
    node.push_attribute(("y", values[1].as_str()));
    node.push_attribute(("width", values[2].as_str()));
    node.push_attribute(("height", values[3].as_str()));
    writer
        .write_event(Event::Empty(node))
        .map_err(xml_encode_error)
}

fn validate_xml_envelope(source: &str) -> Result<(), CommandError> {
    let lower = source.to_ascii_lowercase();
    if lower.contains("<!doctype") || lower.contains("<!entity") {
        return Err(invalid("主 HUD XML 包含不允许的 DTD 或实体声明"));
    }
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(true);
    let mut root_seen = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(event) | Event::Empty(event)) if !root_seen => {
                if event.name().as_ref() != b"mainHud" {
                    return Err(invalid("主 HUD XML 根节点必须是 mainHud"));
                }
                root_seen = true;
            }
            Ok(Event::DocType(_) | Event::GeneralRef(_)) => {
                return Err(invalid("主 HUD XML 包含不允许的实体"));
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => return Err(invalid(format!("无法解析主 HUD XML：{error}"))),
        }
    }
    if !root_seen {
        return Err(invalid("主 HUD XML 缺少根节点"));
    }
    Ok(())
}

fn validate_rect(
    element: &str,
    mode: &str,
    rect: &CanonicalMainHudRect,
    board_width: u16,
    board_height: u16,
    minimum_size: u16,
) -> Result<(), CommandError> {
    if rect.width < minimum_size
        || rect.height < minimum_size
        || rect
            .x
            .checked_add(rect.width)
            .is_none_or(|right| right > board_width)
        || rect
            .y
            .checked_add(rect.height)
            .is_none_or(|bottom| bottom > board_height)
    {
        return Err(invalid(format!(
            "主 HUD 构件 {element} 的 {mode} 矩形超出运行时画板"
        )));
    }
    Ok(())
}

fn element_canvas_size(element: MainHudElementId, wide: bool) -> (u16, u16) {
    if element.is_loading_screen() {
        return if wide {
            (MAIN_HUD_WIDE_WIDTH, MAIN_HUD_WIDE_HEIGHT)
        } else {
            (MAIN_HUD_NORMAL_WIDTH, MAIN_HUD_NORMAL_HEIGHT)
        };
    }
    if matches!(
        element,
        MainHudElementId::BattleIntroBoard | MainHudElementId::BattleIntroConfirm
        | MainHudElementId::BattleIntroTitle
        | MainHudElementId::BattleIntroAge
        | MainHudElementId::BattleIntroDescription
        | MainHudElementId::BattleIntroVictory
        | MainHudElementId::BattleIntroGreatVictory
    ) {
        return (BATTLE_INTRO_WIDTH, BATTLE_INTRO_HEIGHT);
    }
    if element.is_interface_screen() {
        return (INTERFACE_SCREEN_WIDTH, INTERFACE_SCREEN_HEIGHT);
    }
    match element {
        MainHudElementId::RoundPopupBoard
        | MainHudElementId::RoundPopupRoundText
        | MainHudElementId::RoundPopupMoneyText
        | MainHudElementId::RoundPopupIndustryText
        | MainHudElementId::RoundPopupMedals
        | MainHudElementId::RoundPopupBank
        | MainHudElementId::RoundPopupConfirm => (ROUND_START_UI_WIDTH, ROUND_START_UI_HEIGHT),
        _ if wide => (MAIN_HUD_WIDE_WIDTH, MAIN_HUD_WIDE_HEIGHT),
        _ => (MAIN_HUD_NORMAL_WIDTH, MAIN_HUD_NORMAL_HEIGHT),
    }
}

fn validate_asset_path(value: &str, field: &str) -> Result<(), CommandError> {
    if value.is_empty() {
        return Ok(());
    }
    let Some(file_name) = value.strip_prefix("main_hud/") else {
        return Err(invalid(format!("{field} 必须引用 main_hud/ 下的图片")));
    };
    validate_inventory_file_name(file_name)?;
    if file_name.contains('/') || !is_supported_image_extension(file_name) {
        return Err(invalid(format!(
            "{field} 必须引用 main_hud/ 下的 PNG/JPEG/WebP 图片"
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
        return Err(unsafe_path("主 HUD 文件名包含不安全路径片段"));
    }
    if value != "layout.json" && value != "layout.xml" && !is_supported_image_extension(value) {
        return Err(invalid(format!("main_hud 目录含不受管文件：{value}")));
    }
    Ok(())
}

fn inspect_image_bytes(path: &str, bytes: &[u8]) -> Result<CanonicalMainHudAsset, CommandError> {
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
    Ok(CanonicalMainHudAsset {
        path: path.into(),
        mime_type: mime_type(format).into(),
        width,
        height,
        byte_length: bytes.len() as u64,
        sha256: sha256_hex(bytes),
        referenced_by: Vec::new(),
    })
}

fn image_format(bytes: &[u8]) -> Result<ImageFormat, CommandError> {
    match image::guess_format(bytes) {
        Ok(format @ (ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)) => Ok(format),
        Ok(_) => Err(invalid_asset("主 HUD 只允许 PNG、JPEG 或 WebP 图片")),
        Err(error) => Err(invalid_asset(format!("无法识别主 HUD 图片格式：{error}"))),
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
        Err(invalid_asset("主 HUD 图片扩展名与真实格式不一致"))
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

fn is_supported_image_extension(value: &str) -> bool {
    matches!(
        value
            .rsplit_once('.')
            .map(|(_, extension)| extension.to_ascii_lowercase())
            .as_deref(),
        Some("png" | "jpg" | "jpeg" | "webp")
    )
}

fn element_entries(
    layout: &CanonicalMainHudLayout,
) -> Vec<(MainHudElementId, &CanonicalMainHudElement)> {
    let elements = &layout.elements;
    let mut entries = vec![
        (MainHudElementId::Round, &elements.round),
        (MainHudElementId::Card, &elements.card),
        (MainHudElementId::Pause, &elements.pause),
        (MainHudElementId::Resources, &elements.resources),
        (MainHudElementId::TileInfo, &elements.tile_info),
        (MainHudElementId::ArmySelector, &elements.army_selector),
        (
            MainHudElementId::RoundPopupBoard,
            &elements.round_popup_board,
        ),
        (
            MainHudElementId::RoundPopupRoundText,
            &elements.round_popup_round_text,
        ),
        (
            MainHudElementId::RoundPopupMoneyText,
            &elements.round_popup_money_text,
        ),
        (
            MainHudElementId::RoundPopupIndustryText,
            &elements.round_popup_industry_text,
        ),
        (
            MainHudElementId::RoundPopupMedals,
            &elements.round_popup_medals,
        ),
        (MainHudElementId::RoundPopupBank, &elements.round_popup_bank),
        (
            MainHudElementId::RoundPopupConfirm,
            &elements.round_popup_confirm,
        ),
    ];
    entries.extend(
        MainHudElementId::ALL
            .into_iter()
            .filter(|id| id.is_interface_screen())
            .filter_map(|id| {
                layout
                    .interface_screens
                    .get(id.protocol_name())
                    .map(|element| (id, element))
            }),
    );
    entries
}

fn element_mut(
    layout: &mut CanonicalMainHudLayout,
    id: MainHudElementId,
) -> &mut CanonicalMainHudElement {
    if id.is_interface_screen() {
        return layout
            .interface_screens
            .get_mut(id.protocol_name())
            .expect("规范界面布局必须包含全部新增画面元素");
    }
    let elements = &mut layout.elements;
    match id {
        MainHudElementId::Round => &mut elements.round,
        MainHudElementId::Card => &mut elements.card,
        MainHudElementId::Pause => &mut elements.pause,
        MainHudElementId::Resources => &mut elements.resources,
        MainHudElementId::TileInfo => &mut elements.tile_info,
        MainHudElementId::ArmySelector => &mut elements.army_selector,
        MainHudElementId::RoundPopupBoard => &mut elements.round_popup_board,
        MainHudElementId::RoundPopupRoundText => &mut elements.round_popup_round_text,
        MainHudElementId::RoundPopupMoneyText => &mut elements.round_popup_money_text,
        MainHudElementId::RoundPopupIndustryText => &mut elements.round_popup_industry_text,
        MainHudElementId::RoundPopupMedals => &mut elements.round_popup_medals,
        MainHudElementId::RoundPopupBank => &mut elements.round_popup_bank,
        MainHudElementId::RoundPopupConfirm => &mut elements.round_popup_confirm,
        _ => unreachable!("新增界面元素已在 interface_screens 分支处理"),
    }
}

fn uninitialized_inspection() -> MainHudInspection {
    MainHudInspection {
        contract: MainHudResourceContract {
            initialized: false,
            files: BTreeMap::new(),
        },
        project: CanonicalMainHudProject {
            initialized: false,
            layout: default_main_hud_layout(),
            assets: Vec::new(),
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

fn xml_encode_error(error: std::io::Error) -> CommandError {
    CommandError::internal(format!("无法编码主 HUD XML：{error}"))
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_MAIN_HUD_RESOURCE", message, false)
}

fn invalid_asset(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_MAIN_HUD_ASSET", message, false)
}

fn unsafe_path(message: impl Into<String>) -> CommandError {
    CommandError::new("UNSAFE_PATH", message, false)
}
