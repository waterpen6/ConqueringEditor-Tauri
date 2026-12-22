use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};

use domain::{
    CampaignCardSeries, CampaignCardTextMode, CanonicalCampaignCard,
    CanonicalCampaignCardAtlasFile, CanonicalCampaignCardAtlasProject, CommandError,
    MainMenuElementId,
};
use image::{
    codecs::webp::WebPEncoder, imageops::FilterType, DynamicImage, ExtendedColorType, GenericImage,
    GenericImageView, ImageEncoder, ImageFormat, Rgba, RgbaImage,
};
use quick_xml::{events::BytesStart, events::Event, Reader, Writer};
use sha2::{Digest, Sha256};

use crate::managed_image_preview::{
    load_frozen_file, load_frozen_image, render_frozen_image_region_preview, FrozenFileSource,
    FrozenImagePreviewRegion, FrozenImagePreviewSource,
};

pub const CAMPAIGN_CARD_ATLAS_FILES: [&str; 4] = [
    "mui_hd.xml",
    "mui_hd.webp",
    "mui_cn_hd.xml",
    "mui_cn_hd.png",
];
pub const CONQUEST_BUTTON_EXTENDED_ATLAS_FILES: [&str; 2] = ["mui2_hd.xml", "mui2_hd.png"];
pub const MAIN_MENU_AUX_ATLAS_FILES: [&str; 2] = [
    "image_newgame_hd.xml",
    "image_newgame_hd.png",
];

const BASE_XML_PATH: &str = CAMPAIGN_CARD_ATLAS_FILES[0];
const BASE_TEXTURE_PATH: &str = CAMPAIGN_CARD_ATLAS_FILES[1];
const TITLE_XML_PATH: &str = CAMPAIGN_CARD_ATLAS_FILES[2];
const TITLE_TEXTURE_PATH: &str = CAMPAIGN_CARD_ATLAS_FILES[3];
const EXTENDED_XML_PATH: &str = CONQUEST_BUTTON_EXTENDED_ATLAS_FILES[0];
const EXTENDED_TEXTURE_PATH: &str = CONQUEST_BUTTON_EXTENDED_ATLAS_FILES[1];
const MAIN_MENU_AUX_XML_PATH: &str = MAIN_MENU_AUX_ATLAS_FILES[0];
const MAIN_MENU_AUX_TEXTURE_PATH: &str = MAIN_MENU_AUX_ATLAS_FILES[1];
const BASE_TEXTURE_WIDTH: u32 = 1024;
const BASE_TEXTURE_HEIGHT: u32 = 1024;
const TITLE_TEXTURE_WIDTH: u32 = 512;
const TITLE_TEXTURE_HEIGHT: u32 = 512;
const MAIN_MENU_AUX_TEXTURE_WIDTH: u32 = 1024;
const MAIN_MENU_AUX_TEXTURE_HEIGHT: u32 = 512;
const CARD_WIDTH: u32 = 424;
const CARD_HEIGHT: u32 = 151;
pub const CAMPAIGN_CARD_TITLE_RASTER_WIDTH: u32 = 384;
pub const CAMPAIGN_CARD_TITLE_RASTER_HEIGHT: u32 = 39;
pub const CAMPAIGN_CARD_TIME_RASTER_WIDTH: u32 = CARD_WIDTH;
pub const CAMPAIGN_CARD_TIME_RASTER_HEIGHT: u32 = CARD_HEIGHT;
const TIME_REGION_X: u32 = 16;
const TIME_REGION_Y: u32 = 77;
const TIME_REGION_WIDTH: u32 = 122;
const TIME_REGION_HEIGHT: u32 = 28;
const TIME_CLEAN_SOURCE_Y: u32 = 107;
const MAX_XML_BYTES: u64 = 2 * 1024 * 1024;
const MAX_TEXTURE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 164 * 1024 * 1024;
const MAX_SOURCE_BYTES: u64 = 40 * 1024 * 1024;
const MAX_SOURCE_DIMENSION: u32 = 16_384;
const MAX_SOURCE_PIXELS: u64 = 67_108_864;
const MAX_XML_EVENTS: usize = 4_096;
const MAX_SPRITES: usize = 512;
const MAX_ATLAS_DIMENSION: u32 = 4_096;
const MAX_ATLAS_PIXELS: u64 = 16_777_216;
const CONQUEST_BUTTON_WIDTH: u32 = 320;
const CONQUEST_BUTTON_HEIGHT: u32 = 109;
const MAX_CONQUEST_BUTTON_INDEX: u32 = 128;
const CONQUEST_BACKGROUND_WIDTH: u32 = 500;
const CONQUEST_BACKGROUND_HEIGHT: u32 = 500;
const MAX_CONQUEST_BACKGROUND_BYTES: u64 = 4 * 1024 * 1024;
const LEGACY_CONQUEST_BACKGROUND_SHEET_PATH: &str = "panelbg_conquest_01.webp";
const LEGACY_CONQUEST_BACKGROUND_MAX_MSE: u64 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CampaignCardAtlasFileContract {
    pub relative_path: String,
    pub sha256: String,
    pub byte_length: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CampaignCardAtlasInspection {
    pub files: BTreeMap<String, CampaignCardAtlasFileContract>,
    pub project: CanonicalCampaignCardAtlasProject,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CampaignCardAtlasStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CampaignCardPreviewLayer {
    Base,
    Title,
    Composition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainMenuPreviewSprite {
    Button,
    CampaignLabel,
    ConquestLabel,
    TutorialLabel,
    CommanderLabel,
    OptionsLabel,
    QuitGameLabel,
    MoreGameButton,
    MailButton,
    NewGameTip,
}

#[derive(Debug, Clone, Copy)]
pub struct CampaignCardManagedTextInput<'a> {
    pub title_png_bytes: &'a [u8],
    pub time_png_bytes: &'a [u8],
    pub clean_base_path: Option<&'a Path>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AtlasSprite {
    name: String,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    ref_x: i32,
    ref_y: i32,
}

#[derive(Debug, Clone)]
struct ParsedAtlas {
    sprites: BTreeMap<String, AtlasSprite>,
    source_extensions_present: bool,
}

#[derive(Debug, Clone, Copy)]
struct AtlasSpec {
    xml_path: &'static str,
    texture_path: &'static str,
    format: ImageFormat,
    width: u32,
    height: u32,
}

const BASE_ATLAS: AtlasSpec = AtlasSpec {
    xml_path: BASE_XML_PATH,
    texture_path: BASE_TEXTURE_PATH,
    format: ImageFormat::WebP,
    width: BASE_TEXTURE_WIDTH,
    height: BASE_TEXTURE_HEIGHT,
};

fn resolve_atlas_spec(root: &Path, spec: AtlasSpec) -> Result<AtlasSpec, CommandError> {
    let spec = resolve_atlas_texture_path(root, spec)?;
    let Some(bytes) = read_optional_regular_file(&root.join(spec.texture_path), MAX_TEXTURE_BYTES, spec.texture_path)? else {
        return Ok(spec);
    };
    if image::guess_format(&bytes).ok() != Some(spec.format) {
        return Err(invalid(format!("{} 的真实格式与协议不一致", spec.texture_path)));
    }
    let (width, height) = image::ImageReader::with_format(Cursor::new(&bytes), spec.format)
        .into_dimensions().map_err(|error| invalid(format!("无法读取 {} 尺寸：{error}", spec.texture_path)))?;
    if width == 0 || height == 0 || width > MAX_ATLAS_DIMENSION || height > MAX_ATLAS_DIMENSION
        || u64::from(width) * u64::from(height) > MAX_ATLAS_PIXELS {
        return Err(invalid(format!("{} 的尺寸超过图集安全上限", spec.texture_path)));
    }
    Ok(AtlasSpec { width, height, ..spec })
}

fn resolve_atlas_texture_path(root: &Path, spec: AtlasSpec) -> Result<AtlasSpec, CommandError> {
    if spec.xml_path != BASE_XML_PATH { return Ok(spec); }
    let Some(bytes) = read_optional_regular_file(&root.join(spec.xml_path), MAX_XML_BYTES, spec.xml_path)? else {
        return Ok(spec);
    };
    let mut reader = Reader::from_reader(bytes.as_slice());
    loop {
        match reader.read_event().map_err(|error| invalid(format!("无法解析 {}：{error}", spec.xml_path)))? {
            Event::Empty(element) if element.name().as_ref() == b"Texture" => {
                let mut values = attributes(&reader, &element, spec.xml_path)?;
                let name = take_required_text(&mut values, "name", spec.xml_path)?;
                return match name.as_str() {
                    "mui_hd.png" => Ok(AtlasSpec { texture_path: "mui_hd.png", format: ImageFormat::Png, ..spec }),
                    "mui_hd.webp" => Ok(spec),
                    _ => Err(invalid("mui_hd.xml 必须引用同名 PNG 或 WebP 图集")),
                };
            }
            Event::Eof => return Ok(spec),
            _ => {}
        }
    }
}

const TITLE_ATLAS: AtlasSpec = AtlasSpec {
    xml_path: TITLE_XML_PATH,
    texture_path: TITLE_TEXTURE_PATH,
    format: ImageFormat::Png,
    width: TITLE_TEXTURE_WIDTH,
    height: TITLE_TEXTURE_HEIGHT,
};

const MAIN_MENU_AUX_ATLAS: AtlasSpec = AtlasSpec {
    xml_path: MAIN_MENU_AUX_XML_PATH,
    texture_path: MAIN_MENU_AUX_TEXTURE_PATH,
    format: ImageFormat::Png,
    width: MAIN_MENU_AUX_TEXTURE_WIDTH,
    height: MAIN_MENU_AUX_TEXTURE_HEIGHT,
};

fn extended_atlas(width: u32, height: u32) -> AtlasSpec {
    AtlasSpec {
        xml_path: EXTENDED_XML_PATH,
        texture_path: EXTENDED_TEXTURE_PATH,
        format: ImageFormat::Png,
        width,
        height,
    }
}

pub fn inspect_campaign_card_atlases(
    assets_root: &Path,
) -> Result<CampaignCardAtlasInspection, CommandError> {
    let root = canonical_directory(assets_root)?;
    let base_spec = resolve_atlas_spec(&root, BASE_ATLAS)?;
    let title_spec = resolve_atlas_spec(&root, TITLE_ATLAS)?;
    let mut bytes_by_path = BTreeMap::new();
    let mut files = BTreeMap::new();
    let mut missing_paths = Vec::new();
    let mut total = 0u64;

    for relative_path in CAMPAIGN_CARD_ATLAS_FILES {
        let logical_path = relative_path;
        let relative_path = if relative_path == BASE_TEXTURE_PATH { base_spec.texture_path } else { relative_path };
        let max_bytes = if relative_path.ends_with(".xml") {
            MAX_XML_BYTES
        } else {
            MAX_TEXTURE_BYTES
        };
        match read_optional_regular_file(&root.join(relative_path), max_bytes, relative_path)? {
            Some(bytes) => {
                total = checked_total(total, bytes.len() as u64)?;
                files.insert(relative_path.into(), file_contract(relative_path, &bytes));
                bytes_by_path.insert(logical_path, bytes);
            }
            None => missing_paths.push(relative_path.into()),
        }
    }

    for relative_path in MAIN_MENU_AUX_ATLAS_FILES {
        let max_bytes = if relative_path.ends_with(".xml") {
            MAX_XML_BYTES
        } else {
            MAX_TEXTURE_BYTES
        };
        if let Some(bytes) =
            read_optional_regular_file(&root.join(relative_path), max_bytes, relative_path)?
        {
            total = checked_total(total, bytes.len() as u64)?;
            files.insert(relative_path.into(), file_contract(relative_path, &bytes));
        }
    }

    let extended_xml = read_optional_regular_file(
        &root.join(EXTENDED_XML_PATH),
        MAX_XML_BYTES,
        EXTENDED_XML_PATH,
    )?;
    let extended_texture = read_optional_regular_file(
        &root.join(EXTENDED_TEXTURE_PATH),
        MAX_TEXTURE_BYTES,
        EXTENDED_TEXTURE_PATH,
    )?;
    match (extended_xml, extended_texture) {
        (None, None) => {}
        (Some(xml), Some(texture)) => {
            total = checked_total(total, xml.len() as u64)?;
            total = checked_total(total, texture.len() as u64)?;
            files.insert(EXTENDED_XML_PATH.into(), file_contract(EXTENDED_XML_PATH, &xml));
            files.insert(
                EXTENDED_TEXTURE_PATH.into(),
                file_contract(EXTENDED_TEXTURE_PATH, &texture),
            );
            bytes_by_path.insert(EXTENDED_XML_PATH, xml);
            bytes_by_path.insert(EXTENDED_TEXTURE_PATH, texture);
        }
        _ => {
            return Err(invalid(
                "扩展征服入口 Atlas 必须同时包含 mui2_hd.xml 与 mui2_hd.png",
            ));
        }
    }

    for index in 1..=MAX_CONQUEST_BUTTON_INDEX {
        let relative_path = conquest_background_path(index);
        let Some(bytes) = read_optional_regular_file(
            &root.join(&relative_path),
            MAX_CONQUEST_BACKGROUND_BYTES,
            &relative_path,
        )? else {
            continue;
        };
        total = checked_total(total, bytes.len() as u64)?;
        validate_conquest_background(&bytes, &relative_path)?;
        files.insert(
            relative_path.clone(),
            file_contract(&relative_path, &bytes),
        );
    }

    let base_atlas = bytes_by_path
        .get(BASE_XML_PATH)
        .map(|bytes| parse_atlas_xml(bytes, base_spec))
        .transpose()?;
    let title_atlas = bytes_by_path
        .get(TITLE_XML_PATH)
        .map(|bytes| parse_atlas_xml(bytes, title_spec))
        .transpose()?;
    let base_texture = bytes_by_path
        .get(BASE_TEXTURE_PATH)
        .map(|bytes| decode_texture(bytes, base_spec))
        .transpose()?;
    let title_texture = bytes_by_path
        .get(TITLE_TEXTURE_PATH)
        .map(|bytes| decode_texture(bytes, title_spec))
        .transpose()?;
    let extended_texture = bytes_by_path
        .get(EXTENDED_TEXTURE_PATH)
        .map(|bytes| decode_dynamic_texture(bytes, EXTENDED_TEXTURE_PATH, ImageFormat::Png))
        .transpose()?;
    let extended_atlas = match (
        bytes_by_path.get(EXTENDED_XML_PATH),
        extended_texture.as_ref(),
    ) {
        (Some(xml), Some(texture)) => Some(parse_atlas_xml(
            xml,
            extended_atlas(texture.width(), texture.height()),
        )?),
        (None, None) => None,
        _ => return Err(invalid("扩展征服入口 Atlas 的 XML 与纹理状态不一致")),
    };

    let mut cards = Vec::new();
    let mut source_extensions_present = base_atlas
        .as_ref()
        .is_some_and(|atlas| atlas.source_extensions_present)
        || title_atlas
            .as_ref()
            .is_some_and(|atlas| atlas.source_extensions_present)
        || extended_atlas
            .as_ref()
            .is_some_and(|atlas| atlas.source_extensions_present);
    if let (Some(base_atlas), Some(title_atlas), Some(base_texture), Some(title_texture)) = (
        base_atlas.as_ref(),
        title_atlas.as_ref(),
        base_texture.as_ref(),
        title_texture.as_ref(),
    ) {
        for series in CampaignCardSeries::ALL {
            let base = required_card_sprite(base_atlas, series, false)?;
            let title = required_card_sprite(title_atlas, series, true)?;
            ensure_target_does_not_overlap(base_atlas, base)?;
            ensure_target_does_not_overlap(title_atlas, title)?;
            let title_pixels = sprite_pixels(title_texture, title);
            let title_is_transparent = title_pixels.chunks_exact(4).all(|pixel| pixel[3] == 0);
            cards.push(CanonicalCampaignCard {
                series,
                title: series.default_title().into(),
                time_text: series.default_time_text().into(),
                base_sprite_name: base.name.clone(),
                title_sprite_name: title.name.clone(),
                base_x: base.x,
                base_y: base.y,
                width: base.width,
                height: base.height,
                base_ref_x: base.ref_x,
                base_ref_y: base.ref_y,
                title_x: title.x,
                title_y: title.y,
                title_width: title.width,
                title_height: title.height,
                title_ref_x: title.ref_x,
                title_ref_y: title.ref_y,
                base_pixel_sha256: sha256_hex(&sprite_pixels(base_texture, base)),
                title_pixel_sha256: sha256_hex(&title_pixels),
                text_mode: if title_is_transparent {
                    CampaignCardTextMode::Embedded
                } else {
                    CampaignCardTextMode::ManagedOverlay
                },
            });
        }
        source_extensions_present |=
            base_atlas.source_extensions_present || title_atlas.source_extensions_present;
    }

    let initialized = files
        .keys()
        .any(|path| !is_conquest_background_path(path));
    let complete = missing_paths.is_empty() && cards.len() == CampaignCardSeries::ALL.len();
    let project_files = files
        .values()
        .map(|file| CanonicalCampaignCardAtlasFile {
            path: file.relative_path.clone(),
            byte_length: file.byte_length,
            sha256: file.sha256.clone(),
        })
        .collect();
    Ok(CampaignCardAtlasInspection {
        files,
        project: CanonicalCampaignCardAtlasProject {
            initialized,
            complete,
            complete_image_editable: complete,
            managed_text_editing_supported: false,
            metadata_synchronized: false,
            source_extensions_present,
            metadata_documents: Vec::new(),
            files: project_files,
            cards,
            missing_paths,
        },
    })
}

pub fn generate_campaign_card_complete_image_files(
    source_path: &Path,
    series: CampaignCardSeries,
    current_root: &Path,
    current: &CampaignCardAtlasInspection,
) -> Result<Vec<CampaignCardAtlasStateFile>, CommandError> {
    let base_spec = resolve_atlas_spec(current_root, BASE_ATLAS)?;
    let actual = inspect_campaign_card_atlases(current_root)?;
    if &actual != current {
        return Err(working_copy_error("四大战役卡片的磁盘内容与注册状态不一致"));
    }
    if !current.project.complete {
        return Err(CommandError::new(
            "CAMPAIGN_CARD_ATLASES_INCOMPLETE",
            "四大战役卡片必须完整包含两份 atlas XML 与两张纹理后才能安全替换",
            false,
        ));
    }

    let replacement = load_complete_card_source(source_path)?;
    let base_xml = read_required_regular_file(
        &current_root.join(BASE_XML_PATH),
        MAX_XML_BYTES,
        BASE_XML_PATH,
    )?;
    let title_xml = read_required_regular_file(
        &current_root.join(TITLE_XML_PATH),
        MAX_XML_BYTES,
        TITLE_XML_PATH,
    )?;
    let base_atlas = parse_atlas_xml(&base_xml, base_spec)?;
    let title_atlas = parse_atlas_xml(&title_xml, resolve_atlas_spec(current_root, TITLE_ATLAS)?)?;
    let base_sprite = required_card_sprite(&base_atlas, series, false)?;
    let title_sprite = required_card_sprite(&title_atlas, series, true)?;
    ensure_target_does_not_overlap(&base_atlas, base_sprite)?;
    ensure_target_does_not_overlap(&title_atlas, title_sprite)?;

    let base_bytes = read_required_regular_file(
        &current_root.join(base_spec.texture_path),
        MAX_TEXTURE_BYTES,
        base_spec.texture_path,
    )?;
    let title_bytes = read_required_regular_file(
        &current_root.join(TITLE_TEXTURE_PATH),
        MAX_TEXTURE_BYTES,
        TITLE_TEXTURE_PATH,
    )?;
    let original_base = decode_texture(&base_bytes, base_spec)?;
    let original_title = decode_texture(&title_bytes, resolve_atlas_spec(current_root, TITLE_ATLAS)?)?;
    let mut edited_base = original_base.clone();
    edited_base
        .copy_from(&replacement, base_sprite.x, base_sprite.y)
        .map_err(|error| invalid(format!("无法写入战役卡片底图精灵：{error}")))?;
    let mut edited_title = original_title.clone();
    clear_sprite(&mut edited_title, title_sprite);

    let encoded_base = encode_atlas_texture(&edited_base, base_spec)?;
    let encoded_title = encode_png(&edited_title)?;
    let verified_base = decode_texture(&encoded_base, base_spec)?;
    let verified_title = decode_texture(&encoded_title, resolve_atlas_spec(current_root, TITLE_ATLAS)?)?;
    verify_target_pixels(&verified_base, base_sprite, &replacement)?;
    verify_outside_unchanged(&original_base, &verified_base, base_sprite)?;
    verify_transparent_target(&verified_title, title_sprite)?;
    verify_outside_unchanged(&original_title, &verified_title, title_sprite)?;

    Ok(vec![
        CampaignCardAtlasStateFile {
            relative_path: base_spec.texture_path.into(),
            bytes: encoded_base,
        },
        CampaignCardAtlasStateFile {
            relative_path: TITLE_TEXTURE_PATH.into(),
            bytes: encoded_title,
        },
    ])
}

pub fn generate_conquest_background_file(
    source_path: &Path,
    index: u32,
    current_root: &Path,
    current: &CampaignCardAtlasInspection,
) -> Result<Vec<CampaignCardAtlasStateFile>, CommandError> {
    if !(1..=MAX_CONQUEST_BUTTON_INDEX).contains(&index) {
        return Err(invalid(format!(
            "征服背景索引必须在 1 到 {MAX_CONQUEST_BUTTON_INDEX} 之间"
        )));
    }
    let actual = inspect_campaign_card_atlases(current_root)?;
    if &actual != current {
        return Err(working_copy_error(
            "征服背景所属视觉资源的磁盘内容与注册状态不一致",
        ));
    }
    let replacement = decode_image_source(source_path, "征服背景")?
        .resize_to_fill(
            CONQUEST_BACKGROUND_WIDTH,
            CONQUEST_BACKGROUND_HEIGHT,
            FilterType::Lanczos3,
        )
        .to_rgba8();
    let bytes = encode_lossless_webp_with_label(&replacement, "征服背景")?;
    let relative_path = conquest_background_path(index);
    validate_conquest_background(&bytes, &relative_path)?;
    if current.files.get(&relative_path).is_some_and(|contract| {
        contract.byte_length == bytes.len() as u64 && contract.sha256 == sha256_hex(&bytes)
    }) {
        return Ok(Vec::new());
    }
    Ok(vec![CampaignCardAtlasStateFile {
        relative_path,
        bytes,
    }])
}

pub fn generate_campaign_card_managed_text_files(
    series: CampaignCardSeries,
    current_root: &Path,
    current: &CampaignCardAtlasInspection,
    input: CampaignCardManagedTextInput<'_>,
) -> Result<Vec<CampaignCardAtlasStateFile>, CommandError> {
    let base_spec = resolve_atlas_spec(current_root, BASE_ATLAS)?;
    let actual = inspect_campaign_card_atlases(current_root)?;
    if &actual != current {
        return Err(working_copy_error("四大战役卡片的磁盘内容与注册状态不一致"));
    }
    if !current.project.complete {
        return Err(CommandError::new(
            "CAMPAIGN_CARD_ATLASES_INCOMPLETE",
            "四大战役卡片必须完整包含两份 atlas XML 与两张纹理后才能生成文字组合",
            false,
        ));
    }

    let title_raster = decode_exact_png(
        input.title_png_bytes,
        CAMPAIGN_CARD_TITLE_RASTER_WIDTH,
        CAMPAIGN_CARD_TITLE_RASTER_HEIGHT,
        "战役卡标题栅格",
    )?;
    let time_raster = decode_exact_png(
        input.time_png_bytes,
        CAMPAIGN_CARD_TIME_RASTER_WIDTH,
        CAMPAIGN_CARD_TIME_RASTER_HEIGHT,
        "战役卡时间栅格",
    )?;
    ensure_alpha_within_region(
        &time_raster,
        TIME_REGION_X,
        TIME_REGION_Y,
        TIME_REGION_WIDTH,
        TIME_REGION_HEIGHT,
        "战役卡时间栅格",
    )?;

    let base_xml = read_required_regular_file(
        &current_root.join(BASE_XML_PATH),
        MAX_XML_BYTES,
        BASE_XML_PATH,
    )?;
    let title_xml = read_required_regular_file(
        &current_root.join(TITLE_XML_PATH),
        MAX_XML_BYTES,
        TITLE_XML_PATH,
    )?;
    let base_atlas = parse_atlas_xml(&base_xml, base_spec)?;
    let title_atlas = parse_atlas_xml(&title_xml, resolve_atlas_spec(current_root, TITLE_ATLAS)?)?;
    let base_sprite = required_card_sprite(&base_atlas, series, false)?;
    let title_sprite = required_card_sprite(&title_atlas, series, true)?;
    ensure_target_does_not_overlap(&base_atlas, base_sprite)?;
    ensure_target_does_not_overlap(&title_atlas, title_sprite)?;

    let base_bytes = read_required_regular_file(
        &current_root.join(base_spec.texture_path),
        MAX_TEXTURE_BYTES,
        base_spec.texture_path,
    )?;
    let title_bytes = read_required_regular_file(
        &current_root.join(TITLE_TEXTURE_PATH),
        MAX_TEXTURE_BYTES,
        TITLE_TEXTURE_PATH,
    )?;
    let original_base = decode_texture(&base_bytes, base_spec)?;
    let original_title = decode_texture(&title_bytes, resolve_atlas_spec(current_root, TITLE_ATLAS)?)?;
    let mut managed_base = match input.clean_base_path {
        Some(path) => load_exact_card_source(path)?,
        None => {
            let mut source = extract_sprite_image(&original_base, base_sprite);
            clear_time_region(&mut source)?;
            source
        }
    };
    image::imageops::overlay(&mut managed_base, &time_raster, 0, 0);

    let mut edited_base = original_base.clone();
    edited_base
        .copy_from(&managed_base, base_sprite.x, base_sprite.y)
        .map_err(|error| invalid(format!("无法写入战役卡片可编辑底图：{error}")))?;

    let next_title_sprite = find_title_raster_target(
        &title_atlas,
        &original_title,
        title_sprite,
        CAMPAIGN_CARD_TITLE_RASTER_WIDTH,
        CAMPAIGN_CARD_TITLE_RASTER_HEIGHT,
    )?;
    let mut edited_title = original_title.clone();
    clear_sprite(&mut edited_title, title_sprite);
    edited_title
        .copy_from(&title_raster, next_title_sprite.x, next_title_sprite.y)
        .map_err(|error| invalid(format!("无法写入战役卡片标题栅格：{error}")))?;

    let encoded_base = encode_atlas_texture(&edited_base, base_spec)?;
    let encoded_title = encode_png(&edited_title)?;
    let verified_base = decode_texture(&encoded_base, base_spec)?;
    let verified_title = decode_texture(&encoded_title, resolve_atlas_spec(current_root, TITLE_ATLAS)?)?;
    verify_target_pixels(&verified_base, base_sprite, &managed_base)?;
    verify_outside_unchanged(&original_base, &verified_base, base_sprite)?;
    verify_target_pixels(&verified_title, &next_title_sprite, &title_raster)?;
    verify_outside_regions_unchanged(
        &original_title,
        &verified_title,
        &[title_sprite, &next_title_sprite],
    )?;
    verify_old_region_cleared(&verified_title, title_sprite, &next_title_sprite)?;

    let mut files = vec![
        CampaignCardAtlasStateFile {
            relative_path: base_spec.texture_path.into(),
            bytes: encoded_base,
        },
        CampaignCardAtlasStateFile {
            relative_path: TITLE_TEXTURE_PATH.into(),
            bytes: encoded_title,
        },
    ];
    if title_sprite.x != next_title_sprite.x
        || title_sprite.y != next_title_sprite.y
        || title_sprite.width != next_title_sprite.width
        || title_sprite.height != next_title_sprite.height
    {
        files.push(CampaignCardAtlasStateFile {
            relative_path: TITLE_XML_PATH.into(),
            bytes: rewrite_title_sprite_bounds(&title_xml, title_sprite, &next_title_sprite, resolve_atlas_spec(current_root, TITLE_ATLAS)?)?,
        });
    }
    Ok(files)
}

pub fn generate_campaign_card_embedded_files(
    series: CampaignCardSeries,
    current_root: &Path,
    current: &CampaignCardAtlasInspection,
) -> Result<Vec<CampaignCardAtlasStateFile>, CommandError> {
    let base_spec = resolve_atlas_spec(current_root, BASE_ATLAS)?;
    let actual = inspect_campaign_card_atlases(current_root)?;
    if &actual != current {
        return Err(working_copy_error("四大战役卡片的磁盘内容与注册状态不一致"));
    }
    if !current.project.complete {
        return Err(CommandError::new(
            "CAMPAIGN_CARD_ATLASES_INCOMPLETE",
            "四大战役卡片库存不完整，不能将独立标题合并进成品卡",
            false,
        ));
    }

    let base_xml = read_required_regular_file(
        &current_root.join(BASE_XML_PATH),
        MAX_XML_BYTES,
        BASE_XML_PATH,
    )?;
    let title_xml = read_required_regular_file(
        &current_root.join(TITLE_XML_PATH),
        MAX_XML_BYTES,
        TITLE_XML_PATH,
    )?;
    let base_atlas = parse_atlas_xml(&base_xml, base_spec)?;
    let title_atlas = parse_atlas_xml(&title_xml, resolve_atlas_spec(current_root, TITLE_ATLAS)?)?;
    let base_sprite = required_card_sprite(&base_atlas, series, false)?;
    let title_sprite = required_card_sprite(&title_atlas, series, true)?;
    ensure_target_does_not_overlap(&base_atlas, base_sprite)?;
    ensure_target_does_not_overlap(&title_atlas, title_sprite)?;

    let base_bytes = read_required_regular_file(
        &current_root.join(base_spec.texture_path),
        MAX_TEXTURE_BYTES,
        base_spec.texture_path,
    )?;
    let title_bytes = read_required_regular_file(
        &current_root.join(TITLE_TEXTURE_PATH),
        MAX_TEXTURE_BYTES,
        TITLE_TEXTURE_PATH,
    )?;
    let original_base = decode_texture(&base_bytes, base_spec)?;
    let original_title = decode_texture(&title_bytes, resolve_atlas_spec(current_root, TITLE_ATLAS)?)?;
    let mut complete_card = extract_sprite_image(&original_base, base_sprite);
    let title = extract_sprite_image(&original_title, title_sprite);
    overlay_title_on_card(&mut complete_card, &title, base_sprite, title_sprite)?;

    let mut edited_base = original_base.clone();
    edited_base
        .copy_from(&complete_card, base_sprite.x, base_sprite.y)
        .map_err(|error| invalid(format!("无法合并战役卡片标题：{error}")))?;
    let mut edited_title = original_title.clone();
    clear_sprite(&mut edited_title, title_sprite);

    let encoded_base = encode_atlas_texture(&edited_base, base_spec)?;
    let encoded_title = encode_png(&edited_title)?;
    let verified_base = decode_texture(&encoded_base, base_spec)?;
    let verified_title = decode_texture(&encoded_title, resolve_atlas_spec(current_root, TITLE_ATLAS)?)?;
    verify_target_pixels(&verified_base, base_sprite, &complete_card)?;
    verify_outside_unchanged(&original_base, &verified_base, base_sprite)?;
    verify_transparent_target(&verified_title, title_sprite)?;
    verify_outside_unchanged(&original_title, &verified_title, title_sprite)?;

    Ok(vec![
        CampaignCardAtlasStateFile {
            relative_path: base_spec.texture_path.into(),
            bytes: encoded_base,
        },
        CampaignCardAtlasStateFile {
            relative_path: TITLE_TEXTURE_PATH.into(),
            bytes: encoded_title,
        },
    ])
}

pub fn read_campaign_card_atlas_files(
    root: &Path,
    expected: &CampaignCardAtlasInspection,
) -> Result<Vec<CampaignCardAtlasStateFile>, CommandError> {
    let actual = inspect_campaign_card_atlases(root)?;
    if &actual != expected {
        return Err(working_copy_error("四大战役卡片文件身份与冻结库存不一致"));
    }
    let mut files = Vec::with_capacity(expected.files.len());
    for contract in expected.files.values() {
        let max_bytes = if is_conquest_background_path(&contract.relative_path) {
            MAX_CONQUEST_BACKGROUND_BYTES
        } else if contract.relative_path.ends_with(".xml") {
            MAX_XML_BYTES
        } else {
            MAX_TEXTURE_BYTES
        };
        let bytes = read_required_regular_file(
            &root.join(&contract.relative_path),
            max_bytes,
            &contract.relative_path,
        )?;
        if bytes.len() as u64 != contract.byte_length || sha256_hex(&bytes) != contract.sha256 {
            return Err(working_copy_error(format!(
                "{} 的长度或 SHA-256 与冻结库存不一致",
                contract.relative_path
            )));
        }
        files.push(CampaignCardAtlasStateFile {
            relative_path: contract.relative_path.clone(),
            bytes,
        });
    }
    Ok(files)
}

pub fn render_campaign_card_sprite_preview(
    root: &Path,
    expected: &CampaignCardAtlasInspection,
    series: CampaignCardSeries,
    layer: CampaignCardPreviewLayer,
) -> Result<Vec<u8>, CommandError> {
    if layer == CampaignCardPreviewLayer::Composition {
        return render_campaign_card_composition_preview(root, expected, series);
    }
    let card = expected
        .project
        .cards
        .iter()
        .find(|card| card.series == series)
        .ok_or_else(|| {
            preview_unavailable(format!(
                "战役系列 {} 尚未形成可证明的底图与标题精灵",
                series.as_str()
            ))
        })?;
    let (spec, sprite_name, expected_name, region, pixel_sha256, layer_name) = match layer {
        CampaignCardPreviewLayer::Base => (
            resolve_atlas_spec(root, BASE_ATLAS)?,
            &card.base_sprite_name,
            format!("button_{}.png", series.as_str()),
            FrozenImagePreviewRegion {
                x: card.base_x,
                y: card.base_y,
                width: card.width,
                height: card.height,
            },
            &card.base_pixel_sha256,
            "base",
        ),
        CampaignCardPreviewLayer::Title => (
            resolve_atlas_spec(root, TITLE_ATLAS)?,
            &card.title_sprite_name,
            format!("m_buttontext_{}.png", series.as_str()),
            FrozenImagePreviewRegion {
                x: card.title_x,
                y: card.title_y,
                width: card.title_width,
                height: card.title_height,
            },
            &card.title_pixel_sha256,
            "title",
        ),
        CampaignCardPreviewLayer::Composition => unreachable!("组合预览已在匹配前处理"),
    };
    let contract = expected.files.get(spec.texture_path).ok_or_else(|| {
        working_copy_error(format!(
            "战役系列 {} 的 {layer_name} 纹理不在冻结文件库存中",
            series.as_str()
        ))
    })?;
    if sprite_name != &expected_name
        || contract.relative_path != spec.texture_path
        || pixel_sha256.len() != 64
    {
        return Err(working_copy_error(format!(
            "战役系列 {} 的 {layer_name} 精灵与文件身份不一致",
            series.as_str()
        )));
    }
    let label = format!("战役系列 {} {layer_name} 精灵", series.as_str());
    render_frozen_image_region_preview(
        FrozenImagePreviewSource {
            root,
            relative_path: spec.texture_path,
            expected_byte_length: contract.byte_length,
            expected_sha256: &contract.sha256,
            expected_width: spec.width,
            expected_height: spec.height,
            maximum_input_bytes: MAX_TEXTURE_BYTES,
            label: &label,
        },
        region,
    )
}

pub fn render_campaign_card_composition_preview(
    root: &Path,
    expected: &CampaignCardAtlasInspection,
    series: CampaignCardSeries,
) -> Result<Vec<u8>, CommandError> {
    let card = expected
        .project
        .cards
        .iter()
        .find(|card| card.series == series)
        .ok_or_else(|| {
            preview_unavailable(format!(
                "战役系列 {} 尚未形成可证明的底图与标题精灵",
                series.as_str()
            ))
        })?;
    let expected_base_name = format!("button_{}.png", series.as_str());
    let expected_title_name = format!("m_buttontext_{}.png", series.as_str());
    if card.base_sprite_name != expected_base_name
        || card.title_sprite_name != expected_title_name
        || card.width != CARD_WIDTH
        || card.height != CARD_HEIGHT
        || card.base_pixel_sha256.len() != 64
        || card.title_pixel_sha256.len() != 64
    {
        return Err(working_copy_error(format!(
            "战役系列 {} 的冻结卡片投影无效",
            series.as_str()
        )));
    }

    let base_label = format!("战役系列 {} base 纹理", series.as_str());
    let title_label = format!("战役系列 {} title 纹理", series.as_str());
    let base_texture = load_frozen_image(&frozen_campaign_texture_source(
        root,
        expected,
        resolve_atlas_spec(root, BASE_ATLAS)?,
        &base_label,
    )?)?;
    let title_texture = load_frozen_image(&frozen_campaign_texture_source(
        root,
        expected,
        resolve_atlas_spec(root, TITLE_ATLAS)?,
        &title_label,
    )?)?;
    let base_sprite = AtlasSprite {
        name: card.base_sprite_name.clone(),
        x: card.base_x,
        y: card.base_y,
        width: card.width,
        height: card.height,
        ref_x: card.base_ref_x,
        ref_y: card.base_ref_y,
    };
    let title_sprite = AtlasSprite {
        name: card.title_sprite_name.clone(),
        x: card.title_x,
        y: card.title_y,
        width: card.title_width,
        height: card.title_height,
        ref_x: card.title_ref_x,
        ref_y: card.title_ref_y,
    };
    verify_sprite_bounds(&base_texture, &base_sprite, &base_label)?;
    verify_sprite_bounds(&title_texture, &title_sprite, &title_label)?;
    let mut composition = extract_sprite_image(&base_texture, &base_sprite);
    let title = extract_sprite_image(&title_texture, &title_sprite);
    if sha256_hex(composition.as_raw()) != card.base_pixel_sha256
        || sha256_hex(title.as_raw()) != card.title_pixel_sha256
    {
        return Err(working_copy_error(format!(
            "战役系列 {} 的冻结精灵像素身份不一致",
            series.as_str()
        )));
    }
    overlay_title_on_card(&mut composition, &title, &base_sprite, &title_sprite)?;
    encode_png(&composition)
}

pub fn render_conquest_button_preview(
    root: &Path,
    expected: &CampaignCardAtlasInspection,
    index: u32,
) -> Result<Vec<u8>, CommandError> {
    if !(1..=MAX_CONQUEST_BUTTON_INDEX).contains(&index) {
        return Err(invalid(format!(
            "征服入口索引必须在 1 到 {MAX_CONQUEST_BUTTON_INDEX} 之间"
        )));
    }
    let mut spec = if index <= 6 {
        resolve_atlas_spec(root, BASE_ATLAS)?
    } else {
        extended_atlas(1, 1)
    };
    let xml_label = format!("征服入口 {index} Atlas 描述文件");
    let texture_label = format!("征服入口 {index} Atlas 纹理");
    let xml = load_frozen_campaign_file(
        root,
        expected,
        spec.xml_path,
        MAX_XML_BYTES,
        &xml_label,
    )?;
    let texture_bytes = load_frozen_campaign_file(
        root,
        expected,
        spec.texture_path,
        MAX_TEXTURE_BYTES,
        &texture_label,
    )?;
    let texture = if index <= 6 {
        decode_texture(&texture_bytes, spec)?
    } else {
        let decoded = decode_dynamic_texture(&texture_bytes, spec.texture_path, spec.format)?;
        spec.width = decoded.width();
        spec.height = decoded.height();
        decoded
    };
    let atlas = parse_atlas_xml(&xml, spec)?;
    let sprite_name = conquest_button_sprite_name(index);
    let sprite = atlas.sprites.get(&sprite_name).ok_or_else(|| {
        preview_unavailable(format!("征服入口精灵 {sprite_name} 尚不存在"))
    })?;
    encode_sprite_preview(&texture, sprite)
}

pub fn render_main_menu_sprite_preview(
    root: &Path,
    expected: &CampaignCardAtlasInspection,
    selector: MainMenuPreviewSprite,
) -> Result<Vec<u8>, CommandError> {
    let (spec, sprite_name) = match selector {
        MainMenuPreviewSprite::Button => (resolve_atlas_spec(root, BASE_ATLAS)?, "button_mainmenu.png"),
        MainMenuPreviewSprite::CampaignLabel => (TITLE_ATLAS, "m_buttontext_campaign.png"),
        MainMenuPreviewSprite::ConquestLabel => (TITLE_ATLAS, "m_buttontext_conquest.png"),
        MainMenuPreviewSprite::TutorialLabel => (TITLE_ATLAS, "m_buttontext_tutorials.png"),
        MainMenuPreviewSprite::CommanderLabel => (TITLE_ATLAS, "m_buttontext_commander.png"),
        MainMenuPreviewSprite::OptionsLabel => (TITLE_ATLAS, "m_buttontext_options.png"),
        MainMenuPreviewSprite::QuitGameLabel => (TITLE_ATLAS, "m_buttontext_quitgame.png"),
        MainMenuPreviewSprite::MoreGameButton => (resolve_atlas_spec(root, BASE_ATLAS)?, "button_moregame.png"),
        MainMenuPreviewSprite::MailButton => (MAIN_MENU_AUX_ATLAS, "button_mail.png"),
        MainMenuPreviewSprite::NewGameTip => (MAIN_MENU_AUX_ATLAS, "new_game_tip.png"),
    };
    let spec = resolve_atlas_spec(root, spec)?;
    let xml = load_frozen_campaign_file(
        root,
        expected,
        spec.xml_path,
        MAX_XML_BYTES,
        "主菜单精灵 Atlas 描述文件",
    )?;
    let texture_bytes = load_frozen_campaign_file(
        root,
        expected,
        spec.texture_path,
        MAX_TEXTURE_BYTES,
        "主菜单精灵 Atlas 纹理",
    )?;
    let texture = decode_texture(&texture_bytes, spec)?;
    let atlas = parse_atlas_xml(&xml, spec)?;
    let sprite = atlas.sprites.get(sprite_name).ok_or_else(|| {
        preview_unavailable(format!("主菜单精灵 {sprite_name} 尚不存在"))
    })?;
    encode_sprite_preview(&texture, sprite)
}

pub fn generate_main_menu_element_visual_files(
    source_path: Option<&Path>,
    element: MainMenuElementId,
    source_assets_root: &Path,
    current_root: &Path,
    current: &CampaignCardAtlasInspection,
) -> Result<Vec<CampaignCardAtlasStateFile>, CommandError> {
    let actual = inspect_campaign_card_atlases(current_root)?;
    if &actual != current {
        return Err(working_copy_error(
            "主菜单按钮 Atlas 的磁盘内容与注册状态不一致",
        ));
    }
    let (spec, sprite_name) = main_menu_element_sprite(element)?;
    let spec = resolve_atlas_spec(current_root, spec)?;
    let xml = read_required_regular_file(
        &current_root.join(spec.xml_path),
        MAX_XML_BYTES,
        spec.xml_path,
    )?;
    let texture_bytes = read_required_regular_file(
        &current_root.join(spec.texture_path),
        MAX_TEXTURE_BYTES,
        spec.texture_path,
    )?;
    let atlas = parse_atlas_xml(&xml, spec)?;
    let original_texture = decode_texture(&texture_bytes, spec)?;
    let sprite = atlas.sprites.get(sprite_name).ok_or_else(|| {
        invalid(format!("主菜单元素 {:?} 缺少精灵 {sprite_name}", element))
    })?;
    ensure_target_does_not_overlap(&atlas, sprite)?;

    let replacement = match source_path {
        Some(path) => decode_image_source(path, "主菜单元素素材")?
            .resize_exact(sprite.width, sprite.height, FilterType::Lanczos3)
            .to_rgba8(),
        None => {
            let source_spec = resolve_atlas_spec(source_assets_root, spec)?;
            let source_xml = read_required_regular_file(
                &source_assets_root.join(source_spec.xml_path),
                MAX_XML_BYTES,
                source_spec.xml_path,
            )?;
            let source_texture_bytes = read_required_regular_file(
                &source_assets_root.join(source_spec.texture_path),
                MAX_TEXTURE_BYTES,
                source_spec.texture_path,
            )?;
            let source_atlas = parse_atlas_xml(&source_xml, source_spec)?;
            let source_sprite = source_atlas.sprites.get(sprite_name).ok_or_else(|| {
                invalid(format!("游戏原始主菜单 Atlas 缺少精灵 {sprite_name}"))
            })?;
            if source_sprite.width != sprite.width || source_sprite.height != sprite.height {
                return Err(working_copy_error(
                    "游戏原始主菜单精灵与当前精灵的固定尺寸不一致",
                ));
            }
            let source_texture = decode_texture(&source_texture_bytes, source_spec)?;
            verify_sprite_bounds(&source_texture, source_sprite, "游戏原始主菜单精灵")?;
            extract_sprite_image(&source_texture, source_sprite)
        }
    };
    if sprite_pixels(&original_texture, sprite) == replacement.as_raw().as_slice() {
        return Ok(Vec::new());
    }
    let mut edited = original_texture.clone();
    edited
        .copy_from(&replacement, sprite.x, sprite.y)
        .map_err(|error| invalid(format!("无法写入主菜单元素精灵：{error}")))?;
    let encoded = encode_atlas_texture(&edited, spec)?;
    let verified = decode_texture(&encoded, spec)?;
    verify_target_pixels(&verified, sprite, &replacement)?;
    verify_outside_unchanged(&original_texture, &verified, sprite)?;
    Ok(vec![CampaignCardAtlasStateFile {
        relative_path: spec.texture_path.into(),
        bytes: encoded,
    }])
}

fn main_menu_element_sprite(
    element: MainMenuElementId,
) -> Result<(AtlasSpec, &'static str), CommandError> {
    match element {
        MainMenuElementId::Campaign => Ok((TITLE_ATLAS, "m_buttontext_campaign.png")),
        MainMenuElementId::Conquest => Ok((TITLE_ATLAS, "m_buttontext_conquest.png")),
        MainMenuElementId::Tutorial => Ok((TITLE_ATLAS, "m_buttontext_tutorials.png")),
        MainMenuElementId::Commander => Ok((TITLE_ATLAS, "m_buttontext_commander.png")),
        MainMenuElementId::Options => Ok((TITLE_ATLAS, "m_buttontext_options.png")),
        MainMenuElementId::QuitGame => Ok((TITLE_ATLAS, "m_buttontext_quitgame.png")),
        MainMenuElementId::MoreGame => Ok((BASE_ATLAS, "button_moregame.png")),
        MainMenuElementId::Mail => Ok((MAIN_MENU_AUX_ATLAS, "button_mail.png")),
        MainMenuElementId::Title => Err(invalid(
            "主菜单标题由独立标题图集管理，不能作为按钮精灵修改",
        )),
    }
}

pub fn render_conquest_background_preview(
    root: &Path,
    expected: &CampaignCardAtlasInspection,
    source_assets_root: &Path,
    index: u32,
) -> Result<Vec<u8>, CommandError> {
    if !(1..=MAX_CONQUEST_BUTTON_INDEX).contains(&index) {
        return Err(invalid(format!(
            "征服背景索引必须在 1 到 {MAX_CONQUEST_BUTTON_INDEX} 之间"
        )));
    }
    let relative_path = conquest_background_path(index);
    let contract = expected.files.get(&relative_path).ok_or_else(|| {
        preview_unavailable(format!("征服 #{index} 尚未配置内部背景"))
    })?;
    let label = format!("征服 #{index} 内部背景");
    let source = FrozenImagePreviewSource {
        root,
        relative_path: &relative_path,
        expected_byte_length: contract.byte_length,
        expected_sha256: &contract.sha256,
        expected_width: CONQUEST_BACKGROUND_WIDTH,
        expected_height: CONQUEST_BACKGROUND_HEIGHT,
        maximum_input_bytes: MAX_CONQUEST_BACKGROUND_BYTES,
        label: &label,
    };
    if let Some(sheet) = read_legacy_conquest_background_sheet(source_assets_root)? {
        let background = load_frozen_image(&source)?;
        if matches_legacy_conquest_background(&sheet, background.as_ref(), index) {
            return Err(preview_unavailable(format!(
                "征服 #{index} 沿用游戏默认背景"
            )));
        }
    }
    crate::managed_image_preview::render_frozen_image_preview(source)
}

fn frozen_campaign_texture_source<'a>(
    root: &'a Path,
    expected: &'a CampaignCardAtlasInspection,
    spec: AtlasSpec,
    label: &'a str,
) -> Result<FrozenImagePreviewSource<'a>, CommandError> {
    let contract = expected.files.get(spec.texture_path).ok_or_else(|| {
        working_copy_error(format!(
            "{} 不在战役卡片冻结文件库存中",
            spec.texture_path
        ))
    })?;
    if contract.relative_path != spec.texture_path {
        return Err(working_copy_error(format!(
            "{} 的冻结文件身份不一致",
            spec.texture_path
        )));
    }
    Ok(FrozenImagePreviewSource {
        root,
        relative_path: spec.texture_path,
        expected_byte_length: contract.byte_length,
        expected_sha256: &contract.sha256,
        expected_width: spec.width,
        expected_height: spec.height,
        maximum_input_bytes: MAX_TEXTURE_BYTES,
        label,
    })
}

fn load_frozen_campaign_file(
    root: &Path,
    expected: &CampaignCardAtlasInspection,
    relative_path: &str,
    maximum_input_bytes: u64,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    let contract = expected.files.get(relative_path).ok_or_else(|| {
        working_copy_error(format!(
            "{relative_path} 不在战役卡片冻结文件库存中"
        ))
    })?;
    if contract.relative_path != relative_path {
        return Err(working_copy_error(format!(
            "{relative_path} 的冻结文件身份不一致"
        )));
    }
    load_frozen_file(&FrozenFileSource {
        root,
        relative_path,
        expected_byte_length: contract.byte_length,
        expected_sha256: &contract.sha256,
        maximum_input_bytes,
        label,
    })
}

fn verify_sprite_bounds(
    texture: &RgbaImage,
    sprite: &AtlasSprite,
    label: &str,
) -> Result<(), CommandError> {
    let right = sprite.x.checked_add(sprite.width);
    let bottom = sprite.y.checked_add(sprite.height);
    if sprite.width == 0
        || sprite.height == 0
        || right.is_none_or(|right| right > texture.width())
        || bottom.is_none_or(|bottom| bottom > texture.height())
    {
        return Err(working_copy_error(format!("{label} 的冻结精灵区域越界")));
    }
    Ok(())
}

pub fn generate_conquest_button_visual_files(
    source_path: &Path,
    index: u32,
    current_root: &Path,
    current: &CampaignCardAtlasInspection,
) -> Result<Vec<CampaignCardAtlasStateFile>, CommandError> {
    let actual = inspect_campaign_card_atlases(current_root)?;
    if &actual != current {
        return Err(working_copy_error(
            "征服入口 Atlas 的磁盘内容与注册状态不一致",
        ));
    }
    let (spec, xml, mut atlas, original_texture) =
        read_conquest_button_atlas(current_root, index)?;
    let sprite_name = conquest_button_sprite_name(index);
    let existing = atlas.sprites.get(&sprite_name).cloned();
    let target_width = existing
        .as_ref()
        .map_or(CONQUEST_BUTTON_WIDTH, |sprite| sprite.width);
    let target_height = existing
        .as_ref()
        .map_or(CONQUEST_BUTTON_HEIGHT, |sprite| sprite.height);
    let replacement = decode_card_source(source_path)?
        .resize_exact(target_width, target_height, FilterType::Lanczos3)
        .to_rgba8();

    if let Some(sprite) = existing {
        ensure_target_does_not_overlap(&atlas, &sprite)?;
        if sprite_pixels(&original_texture, &sprite) == replacement.as_raw().as_slice() {
            return Ok(Vec::new());
        }
        let mut edited = original_texture.clone();
        edited
            .copy_from(&replacement, sprite.x, sprite.y)
            .map_err(|error| invalid(format!("无法写入征服入口精灵：{error}")))?;
        let encoded = encode_atlas_texture(&edited, spec)?;
        let verified = decode_texture(&encoded, spec)?;
        verify_target_pixels(&verified, &sprite, &replacement)?;
        verify_outside_unchanged(&original_texture, &verified, &sprite)?;
        return Ok(vec![CampaignCardAtlasStateFile {
            relative_path: spec.texture_path.into(),
            bytes: encoded,
        }]);
    }

    if atlas.source_extensions_present {
        return Err(CommandError::new(
            "CONQUEST_BUTTON_ATLAS_EXTENSIONS_LOCKED",
            format!("{} 包含未建模扩展，不能安全新增征服入口精灵", spec.xml_path),
            false,
        ));
    }
    let (x, y, texture_width, texture_height) = find_conquest_button_placement(
        &atlas,
        target_width,
        target_height,
        spec.width,
        spec.height,
        index > 6,
    )?;
    let sprite = AtlasSprite {
        name: sprite_name,
        x,
        y,
        width: target_width,
        height: target_height,
        ref_x: 2,
        ref_y: 2,
    };
    atlas.sprites.insert(sprite.name.clone(), sprite.clone());
    let mut edited = if (texture_width, texture_height) == original_texture.dimensions() {
        original_texture.clone()
    } else {
        let mut expanded = RgbaImage::new(texture_width, texture_height);
        expanded
            .copy_from(&original_texture, 0, 0)
            .map_err(|error| invalid(format!("无法扩展征服入口纹理：{error}")))?;
        expanded
    };
    edited
        .copy_from(&replacement, sprite.x, sprite.y)
        .map_err(|error| invalid(format!("无法新增征服入口精灵：{error}")))?;
    let next_spec = AtlasSpec {
        width: texture_width,
        height: texture_height,
        ..spec
    };
    let encoded_texture = encode_atlas_texture(&edited, next_spec)?;
    let encoded_xml = serialize_atlas_xml(&atlas, next_spec)?;
    let verified_texture = decode_texture(&encoded_texture, next_spec)?;
    let verified_atlas = parse_atlas_xml(&encoded_xml, next_spec)?;
    let verified_sprite = verified_atlas
        .sprites
        .get(&sprite.name)
        .ok_or_else(|| working_copy_error("新增征服入口精灵未通过 XML 回读"))?;
    if verified_sprite != &sprite {
        return Err(working_copy_error("新增征服入口精灵的回读几何不一致"));
    }
    verify_target_pixels(&verified_texture, verified_sprite, &replacement)?;
    verify_preserved_sprite_pixels(
        &original_texture,
        &verified_texture,
        &parse_atlas_xml(&xml, spec)?,
        &verified_atlas,
    )?;
    Ok(vec![
        CampaignCardAtlasStateFile {
            relative_path: spec.xml_path.into(),
            bytes: encoded_xml,
        },
        CampaignCardAtlasStateFile {
            relative_path: spec.texture_path.into(),
            bytes: encoded_texture,
        },
    ])
}

fn conquest_button_sprite_name(index: u32) -> String {
    format!("button_conquest{index}.png")
}

fn read_conquest_button_atlas(
    root: &Path,
    index: u32,
) -> Result<(AtlasSpec, Vec<u8>, ParsedAtlas, RgbaImage), CommandError> {
    if !(1..=MAX_CONQUEST_BUTTON_INDEX).contains(&index) {
        return Err(invalid(format!(
            "征服入口索引必须在 1 到 {MAX_CONQUEST_BUTTON_INDEX} 之间"
        )));
    }
    let mut spec = if index <= 6 {
        resolve_atlas_spec(root, BASE_ATLAS)?
    } else {
        let texture = read_required_regular_file(
            &root.join(EXTENDED_TEXTURE_PATH),
            MAX_TEXTURE_BYTES,
            EXTENDED_TEXTURE_PATH,
        )?;
        let decoded = decode_dynamic_texture(
            &texture,
            EXTENDED_TEXTURE_PATH,
            ImageFormat::Png,
        )?;
        extended_atlas(decoded.width(), decoded.height())
    };
    let xml = read_required_regular_file(
        &root.join(spec.xml_path),
        MAX_XML_BYTES,
        spec.xml_path,
    )?;
    let texture = read_required_regular_file(
        &root.join(spec.texture_path),
        MAX_TEXTURE_BYTES,
        spec.texture_path,
    )?;
    let decoded = if index <= 6 {
        decode_texture(&texture, spec)?
    } else {
        let decoded = decode_dynamic_texture(&texture, spec.texture_path, spec.format)?;
        spec.width = decoded.width();
        spec.height = decoded.height();
        decoded
    };
    let atlas = parse_atlas_xml(&xml, spec)?;
    Ok((spec, xml, atlas, decoded))
}

fn decode_dynamic_texture(
    bytes: &[u8],
    texture_path: &str,
    format: ImageFormat,
) -> Result<RgbaImage, CommandError> {
    let reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| invalid(format!("{texture_path} 无法识别真实格式：{error}")))?;
    if reader.format() != Some(format) {
        return Err(invalid(format!("{texture_path} 的真实格式与协议不一致")));
    }
    let (width, height) = reader
        .into_dimensions()
        .map_err(|error| invalid(format!("{texture_path} 无法读取尺寸：{error}")))?;
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or_else(|| invalid(format!("{texture_path} 的像素数量溢出")))?;
    if width == 0
        || height == 0
        || width > MAX_ATLAS_DIMENSION
        || height > MAX_ATLAS_DIMENSION
        || pixels > MAX_ATLAS_PIXELS
        || !width.is_power_of_two()
        || !height.is_power_of_two()
    {
        return Err(invalid(format!(
            "{texture_path} 必须是安全上限内的 2 次幂尺寸纹理"
        )));
    }
    image::load_from_memory_with_format(bytes, format)
        .map(|image| image.to_rgba8())
        .map_err(|error| invalid(format!("{texture_path} 无法完整解码：{error}")))
}

fn encode_atlas_texture(image: &RgbaImage, spec: AtlasSpec) -> Result<Vec<u8>, CommandError> {
    match spec.format {
        ImageFormat::WebP => encode_lossless_webp(image),
        ImageFormat::Png => encode_png(image),
        _ => Err(CommandError::internal("征服入口 Atlas 包含未注册的纹理格式")),
    }
}

fn find_conquest_button_placement(
    atlas: &ParsedAtlas,
    width: u32,
    height: u32,
    mut texture_width: u32,
    mut texture_height: u32,
    allow_growth: bool,
) -> Result<(u32, u32, u32, u32), CommandError> {
    loop {
        let mut xs = BTreeSet::from([1]);
        let mut ys = BTreeSet::from([1]);
        for sprite in atlas.sprites.values() {
            xs.insert(sprite.x.saturating_add(sprite.width).saturating_add(1));
            ys.insert(sprite.y.saturating_add(sprite.height).saturating_add(1));
        }
        for y in ys {
            for &x in &xs {
                if x.checked_add(width).is_none_or(|right| right >= texture_width)
                    || y.checked_add(height).is_none_or(|bottom| bottom >= texture_height)
                {
                    continue;
                }
                let candidate = AtlasSprite {
                    name: String::new(),
                    x,
                    y,
                    width,
                    height,
                    ref_x: 0,
                    ref_y: 0,
                };
                if atlas
                    .sprites
                    .values()
                    .all(|other| !rectangles_overlap_with_padding(&candidate, other))
                {
                    return Ok((x, y, texture_width, texture_height));
                }
            }
        }
        if !allow_growth {
            return Err(invalid(
                "mui_hd Atlas 没有足够的空闲区域新增征服入口精灵",
            ));
        }
        if texture_height <= texture_width && texture_height < MAX_ATLAS_DIMENSION {
            texture_height = texture_height.saturating_mul(2).min(MAX_ATLAS_DIMENSION);
        } else if texture_width < MAX_ATLAS_DIMENSION {
            texture_width = texture_width.saturating_mul(2).min(MAX_ATLAS_DIMENSION);
        } else if texture_height < MAX_ATLAS_DIMENSION {
            texture_height = texture_height.saturating_mul(2).min(MAX_ATLAS_DIMENSION);
        } else {
            return Err(invalid("mui2_hd Atlas 已达到 4096x4096 扩容上限"));
        }
        if u64::from(texture_width) * u64::from(texture_height) > MAX_ATLAS_PIXELS {
            return Err(invalid("mui2_hd Atlas 扩容后的像素数量超过安全上限"));
        }
    }
}

fn rectangles_overlap_with_padding(left: &AtlasSprite, right: &AtlasSprite) -> bool {
    left.x < right.x.saturating_add(right.width).saturating_add(1)
        && right.x < left.x.saturating_add(left.width).saturating_add(1)
        && left.y < right.y.saturating_add(right.height).saturating_add(1)
        && right.y < left.y.saturating_add(left.height).saturating_add(1)
}

fn serialize_atlas_xml(
    atlas: &ParsedAtlas,
    spec: AtlasSpec,
) -> Result<Vec<u8>, CommandError> {
    let mut writer = Writer::new_with_indent(Vec::new(), b' ', 4);
    let mut texture = BytesStart::new("Texture");
    texture.push_attribute(("name", spec.texture_path));
    writer
        .write_event(Event::Empty(texture))
        .map_err(|error| invalid(format!("无法写入 {} Texture：{error}", spec.xml_path)))?;
    writer
        .write_event(Event::Start(BytesStart::new("Images")))
        .map_err(|error| invalid(format!("无法写入 {} Images：{error}", spec.xml_path)))?;
    for sprite in atlas.sprites.values() {
        let x = sprite.x.to_string();
        let y = sprite.y.to_string();
        let width = sprite.width.to_string();
        let height = sprite.height.to_string();
        let ref_x = sprite.ref_x.to_string();
        let ref_y = sprite.ref_y.to_string();
        let mut image = BytesStart::new("Image");
        image.push_attribute(("name", sprite.name.as_str()));
        image.push_attribute(("x", x.as_str()));
        image.push_attribute(("y", y.as_str()));
        image.push_attribute(("w", width.as_str()));
        image.push_attribute(("h", height.as_str()));
        image.push_attribute(("refx", ref_x.as_str()));
        image.push_attribute(("refy", ref_y.as_str()));
        writer
            .write_event(Event::Empty(image))
            .map_err(|error| invalid(format!("无法写入 {} 精灵：{error}", spec.xml_path)))?;
    }
    writer
        .write_event(Event::End(quick_xml::events::BytesEnd::new("Images")))
        .map_err(|error| invalid(format!("无法结束 {} Images：{error}", spec.xml_path)))?;
    let bytes = writer.into_inner();
    if bytes.is_empty() || bytes.len() as u64 > MAX_XML_BYTES {
        return Err(invalid(format!("生成的 {} 为空或超过安全上限", spec.xml_path)));
    }
    Ok(bytes)
}

fn verify_preserved_sprite_pixels(
    before_texture: &RgbaImage,
    after_texture: &RgbaImage,
    before_atlas: &ParsedAtlas,
    after_atlas: &ParsedAtlas,
) -> Result<(), CommandError> {
    for before in before_atlas.sprites.values() {
        let after = after_atlas
            .sprites
            .get(&before.name)
            .ok_or_else(|| working_copy_error(format!("{} 在新增精灵后丢失", before.name)))?;
        if before != after || sprite_pixels(before_texture, before) != sprite_pixels(after_texture, after)
        {
            return Err(working_copy_error(format!(
                "{} 在新增征服入口精灵时发生非目标变化",
                before.name
            )));
        }
    }
    Ok(())
}

fn parse_atlas_xml(bytes: &[u8], spec: AtlasSpec) -> Result<ParsedAtlas, CommandError> {
    std::str::from_utf8(bytes).map_err(|_| invalid(format!("{} 必须使用 UTF-8", spec.xml_path)))?;
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(false);
    let mut texture_seen = false;
    let mut images_open = false;
    let mut images_closed = false;
    let mut sprites = BTreeMap::new();
    let mut source_extensions_present = false;
    let mut event_count = 0usize;

    loop {
        event_count += 1;
        if event_count > MAX_XML_EVENTS {
            return Err(invalid(format!(
                "{} XML 事件数量超过安全上限",
                spec.xml_path
            )));
        }
        match reader.read_event() {
            Ok(Event::Empty(element)) if element.name().as_ref() == b"Texture" => {
                if texture_seen || images_open || images_closed {
                    return Err(invalid(format!(
                        "{} 的 Texture 节点顺序无效",
                        spec.xml_path
                    )));
                }
                let mut values = attributes(&reader, &element, spec.xml_path)?;
                require_text(&mut values, "name", spec.texture_path, spec.xml_path)?;
                source_extensions_present |= !values.is_empty();
                texture_seen = true;
            }
            Ok(Event::Start(element)) if element.name().as_ref() == b"Images" => {
                if !texture_seen || images_open || images_closed {
                    return Err(invalid(format!("{} 的 Images 节点顺序无效", spec.xml_path)));
                }
                source_extensions_present |=
                    !attributes(&reader, &element, spec.xml_path)?.is_empty();
                images_open = true;
            }
            Ok(Event::Empty(element)) if element.name().as_ref() == b"Image" => {
                if !images_open || images_closed || sprites.len() >= MAX_SPRITES {
                    return Err(invalid(format!(
                        "{} 的精灵数量或节点位置无效",
                        spec.xml_path
                    )));
                }
                let mut values = attributes(&reader, &element, spec.xml_path)?;
                let name = take_required_text(&mut values, "name", spec.xml_path)?;
                if name.is_empty() || name.len() > 200 || !name.ends_with(".png") {
                    return Err(invalid(format!("{} 包含无效精灵名", spec.xml_path)));
                }
                let sprite = AtlasSprite {
                    name: name.clone(),
                    x: take_u32(&mut values, "x", spec.xml_path)?,
                    y: take_u32(&mut values, "y", spec.xml_path)?,
                    width: take_u32(&mut values, "w", spec.xml_path)?,
                    height: take_u32(&mut values, "h", spec.xml_path)?,
                    ref_x: take_optional_i32(&mut values, "refx", 0, spec.xml_path)?,
                    ref_y: take_optional_i32(&mut values, "refy", 0, spec.xml_path)?,
                };
                if sprite
                    .x
                    .checked_add(sprite.width)
                    .is_none_or(|right| right > spec.width)
                    || sprite
                        .y
                        .checked_add(sprite.height)
                        .is_none_or(|bottom| bottom > spec.height)
                {
                    return Err(invalid(format!(
                        "{} 的精灵 {} 超出 {}x{} 纹理边界",
                        spec.xml_path, name, spec.width, spec.height
                    )));
                }
                source_extensions_present |= !values.is_empty();
                if sprites.insert(name.clone(), sprite).is_some() {
                    return Err(invalid(format!("{} 的精灵名 {} 重复", spec.xml_path, name)));
                }
            }
            Ok(Event::End(element)) if element.name().as_ref() == b"Images" => {
                if !images_open || images_closed || sprites.is_empty() {
                    return Err(invalid(format!("{} 的 Images 结束标签无效", spec.xml_path)));
                }
                images_open = false;
                images_closed = true;
            }
            Ok(Event::Text(text)) => {
                let value = text
                    .decode()
                    .map_err(|error| invalid(format!("{} 文本无法解码：{error}", spec.xml_path)))?;
                if !value.trim().is_empty() {
                    return Err(invalid(format!("{} 只允许空白文本", spec.xml_path)));
                }
            }
            Ok(Event::Decl(_)) if !texture_seen => {}
            Ok(Event::Comment(_)) => source_extensions_present = true,
            Ok(Event::DocType(_) | Event::GeneralRef(_)) => {
                return Err(invalid(format!("{} 禁止 DTD 和实体引用", spec.xml_path)));
            }
            Ok(Event::CData(_) | Event::PI(_)) => {
                return Err(invalid(format!("{} 禁止 CDATA 和处理指令", spec.xml_path)));
            }
            Ok(Event::Eof) => break,
            Ok(_) => return Err(invalid(format!("{} 包含不受支持的额外结构", spec.xml_path))),
            Err(error) => return Err(invalid(format!("无法解析 {}：{error}", spec.xml_path))),
        }
    }
    if !texture_seen || images_open || !images_closed || sprites.is_empty() {
        return Err(invalid(format!(
            "{} 缺少完整 Texture + Images 片段",
            spec.xml_path
        )));
    }
    Ok(ParsedAtlas {
        sprites,
        source_extensions_present,
    })
}

fn required_card_sprite(
    atlas: &ParsedAtlas,
    series: CampaignCardSeries,
    title: bool,
) -> Result<&AtlasSprite, CommandError> {
    let name = if title {
        format!("m_buttontext_{}.png", series.as_str())
    } else {
        format!("button_{}.png", series.as_str())
    };
    let sprite = atlas
        .sprites
        .get(&name)
        .ok_or_else(|| invalid(format!("共享 atlas 缺少固定精灵 {name}")))?;
    if sprite.width == 0 || sprite.height == 0 {
        return Err(invalid(format!("战役入口精灵 {name} 是零尺寸占位，替换为有效图片前不可编辑")));
    }
    if !title && (sprite.width != CARD_WIDTH || sprite.height != CARD_HEIGHT) {
        return Err(invalid(format!(
            "{name} 必须保持 {CARD_WIDTH}x{CARD_HEIGHT}，实际为 {}x{}",
            sprite.width, sprite.height
        )));
    }
    if title && (sprite.width > 512 || sprite.height > TITLE_TEXTURE_HEIGHT) {
        return Err(invalid(format!("{name} 的标题精灵尺寸超过安全上限")));
    }
    Ok(sprite)
}

fn ensure_target_does_not_overlap(
    atlas: &ParsedAtlas,
    target: &AtlasSprite,
) -> Result<(), CommandError> {
    if let Some(other) = atlas
        .sprites
        .values()
        .find(|other| other.name != target.name && rectangles_overlap(target, other))
    {
        return Err(CommandError::new(
            "CAMPAIGN_CARD_ATLAS_OVERLAP",
            format!(
                "目标精灵 {} 与 {} 像素区域重叠，拒绝破坏共享 atlas",
                target.name, other.name
            ),
            false,
        ));
    }
    Ok(())
}

fn rectangles_overlap(left: &AtlasSprite, right: &AtlasSprite) -> bool {
    left.width > 0 && left.height > 0 && right.width > 0 && right.height > 0
        && left.x < right.x + right.width
        && right.x < left.x + left.width
        && left.y < right.y + right.height
        && right.y < left.y + left.height
}

#[cfg(test)]
mod legacy_placeholder_tests {
    use super::*;

    #[test]
    fn legacy_hidden_button_does_not_disable_campaign_card_editing() {
        let xml = format!("<Texture name=\"{}\"/><Images><Image name=\"button_axis.png\" x=\"0\" y=\"0\" w=\"{CARD_WIDTH}\" h=\"{CARD_HEIGHT}\"/><Image name=\"button_mainmenu.png\" x=\"10\" y=\"10\" w=\"0\" h=\"0\" refx=\"4\" refy=\"3\"/></Images>", BASE_ATLAS.texture_path);
        let atlas = parse_atlas_xml(xml.as_bytes(), BASE_ATLAS).unwrap();
        let card = required_card_sprite(&atlas, CampaignCardSeries::Axis, false).unwrap();
        assert_eq!(atlas.sprites["button_mainmenu.png"].width, 0);
        assert_eq!(atlas.sprites["button_mainmenu.png"].ref_x, 4);
        ensure_target_does_not_overlap(&atlas, card).unwrap();
        let texture = RgbaImage::new(BASE_ATLAS.width, BASE_ATLAS.height);
        let preview = encode_sprite_preview(&texture, &atlas.sprites["button_mainmenu.png"]).unwrap();
        let decoded = image::load_from_memory(&preview).unwrap().to_rgba8();
        assert_eq!(decoded.dimensions(), (1, 1));
        assert_eq!(decoded.get_pixel(0, 0).0, [0, 0, 0, 0]);
        let invalid = xml.replace(&format!("w=\"{CARD_WIDTH}\""), "w=\"0\"");
        let atlas = parse_atlas_xml(invalid.as_bytes(), BASE_ATLAS).unwrap();
        assert!(required_card_sprite(&atlas, CampaignCardSeries::Axis, false).is_err());
        let out_of_bounds = xml.replace("x=\"10\"", "x=\"999999\"");
        assert!(parse_atlas_xml(out_of_bounds.as_bytes(), BASE_ATLAS).is_err());
    }

    #[test]
    fn legacy_wide_title_atlas_keeps_dimensions_through_preview_and_edit() {
        let root = tempfile::tempdir().unwrap();
        let texture = RgbaImage::from_pixel(947, 247, image::Rgba([70, 90, 110, 255]));
        fs::write(root.path().join(TITLE_TEXTURE_PATH), encode_png(&texture).unwrap()).unwrap();
        let mut titles = String::new();
        let mut bases = String::new();
        for (index, series) in ["axis", "allies", "wto", "nato"].into_iter().enumerate() {
            titles.push_str(&format!("<Image name=\"m_buttontext_{series}.png\" x=\"0\" y=\"{}\" w=\"128\" h=\"40\"/>", index * 40));
            bases.push_str(&format!("<Image name=\"button_{series}.png\" x=\"0\" y=\"{}\" w=\"{CARD_WIDTH}\" h=\"{CARD_HEIGHT}\"/>", index as u32 * CARD_HEIGHT));
        }
        titles.push_str("<Image name=\"m_buttontext_commander.png\" x=\"515\" y=\"0\" w=\"256\" h=\"77\"/>");
        fs::write(root.path().join(TITLE_XML_PATH), format!("<Texture name=\"{TITLE_TEXTURE_PATH}\"/><Images>{titles}</Images>")).unwrap();
        fs::write(root.path().join(BASE_XML_PATH), format!("<Texture name=\"mui_hd.png\"/><Images>{bases}</Images>")).unwrap();
        fs::write(root.path().join("mui_hd.png"), encode_png(&RgbaImage::from_pixel(1024,1024,image::Rgba([80,90,100,255]))).unwrap()).unwrap();
        let inspection = inspect_campaign_card_atlases(root.path()).unwrap();
        assert!(inspection.project.complete);
        let preview = render_main_menu_sprite_preview(root.path(), &inspection, MainMenuPreviewSprite::CommanderLabel).unwrap();
        assert_eq!(image::load_from_memory(&preview).unwrap().dimensions(), (256,77));
        let replacement = root.path().join("replacement.png");
        fs::write(&replacement, encode_png(&RgbaImage::from_pixel(256,77,image::Rgba([1,2,3,255]))).unwrap()).unwrap();
        let files = generate_main_menu_element_visual_files(Some(&replacement), MainMenuElementId::Commander, root.path(), root.path(), &inspection).unwrap();
        assert_eq!(files.len(), 1);
        let edited = image::load_from_memory(&files[0].bytes).unwrap().to_rgba8();
        assert_eq!(edited.dimensions(), texture.dimensions());
        assert_eq!(edited.get_pixel(600,20).0, [1,2,3,255]);
        assert_eq!(edited.get_pixel(0,0), texture.get_pixel(0,0));
    }
}

fn decode_texture(bytes: &[u8], spec: AtlasSpec) -> Result<RgbaImage, CommandError> {
    if image::guess_format(bytes).ok() != Some(spec.format) {
        return Err(invalid(format!(
            "{} 的真实格式与协议不一致",
            spec.texture_path
        )));
    }
    let decoded = image::load_from_memory_with_format(bytes, spec.format)
        .map_err(|error| invalid(format!("{} 无法完整解码：{error}", spec.texture_path)))?;
    if decoded.dimensions() != (spec.width, spec.height) {
        return Err(invalid(format!(
            "{} 尺寸必须是 {}x{}，实际为 {}x{}",
            spec.texture_path,
            spec.width,
            spec.height,
            decoded.width(),
            decoded.height()
        )));
    }
    Ok(decoded.to_rgba8())
}

fn load_complete_card_source(path: &Path) -> Result<RgbaImage, CommandError> {
    let decoded = decode_card_source(path)?;
    Ok(decoded
        .resize_exact(CARD_WIDTH, CARD_HEIGHT, FilterType::Lanczos3)
        .to_rgba8())
}

fn load_exact_card_source(path: &Path) -> Result<RgbaImage, CommandError> {
    let decoded = decode_card_source(path)?;
    if decoded.dimensions() != (CARD_WIDTH, CARD_HEIGHT) {
        return Err(invalid(format!(
            "重新启用文字覆盖所用的干净底图必须是 {CARD_WIDTH}x{CARD_HEIGHT}，实际为 {}x{}",
            decoded.width(),
            decoded.height()
        )));
    }
    Ok(decoded.to_rgba8())
}

fn decode_card_source(path: &Path) -> Result<DynamicImage, CommandError> {
    decode_image_source(path, "战役卡片")
}

fn decode_image_source(path: &Path, label: &str) -> Result<DynamicImage, CommandError> {
    let (_, bytes) = read_external_file(path, label)?;
    let format = image::guess_format(&bytes)
        .map_err(|error| invalid(format!("无法识别{label}图片格式：{error}")))?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
    ) {
        return Err(invalid(format!("{label}源图只允许 PNG、JPEG 或 WebP")));
    }
    let decoded = image::load_from_memory_with_format(&bytes, format)
        .map_err(|error| invalid(format!("{label}源图无法完整解码：{error}")))?;
    let pixels = u64::from(decoded.width())
        .checked_mul(u64::from(decoded.height()))
        .ok_or_else(|| invalid(format!("{label}源图像素数量溢出")))?;
    if decoded.width() == 0
        || decoded.height() == 0
        || decoded.width() > MAX_SOURCE_DIMENSION
        || decoded.height() > MAX_SOURCE_DIMENSION
        || pixels > MAX_SOURCE_PIXELS
    {
        return Err(invalid(format!("{label}源图尺寸或像素数量超过安全上限")));
    }
    Ok(decoded)
}

fn decode_exact_png(
    bytes: &[u8],
    width: u32,
    height: u32,
    label: &str,
) -> Result<RgbaImage, CommandError> {
    if bytes.is_empty() || bytes.len() as u64 > MAX_SOURCE_BYTES {
        return Err(invalid(format!("{label}为空或超过安全上限")));
    }
    if image::guess_format(bytes).ok() != Some(ImageFormat::Png) {
        return Err(invalid(format!("{label}必须是签名有效的 PNG")));
    }
    let decoded = image::load_from_memory_with_format(bytes, ImageFormat::Png)
        .map_err(|error| invalid(format!("{label}无法完整解码：{error}")))?;
    if decoded.dimensions() != (width, height) {
        return Err(invalid(format!(
            "{label}尺寸必须是 {width}x{height}，实际为 {}x{}",
            decoded.width(),
            decoded.height()
        )));
    }
    Ok(decoded.to_rgba8())
}

fn ensure_alpha_within_region(
    image: &RgbaImage,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    label: &str,
) -> Result<(), CommandError> {
    for pixel_y in 0..image.height() {
        for pixel_x in 0..image.width() {
            let inside =
                pixel_x >= x && pixel_x < x + width && pixel_y >= y && pixel_y < y + height;
            if !inside && image.get_pixel(pixel_x, pixel_y)[3] != 0 {
                return Err(invalid(format!(
                    "{label}在受控文字区域外包含非透明像素：({pixel_x}, {pixel_y})"
                )));
            }
        }
    }
    Ok(())
}

fn extract_sprite_image(texture: &RgbaImage, sprite: &AtlasSprite) -> RgbaImage {
    image::imageops::crop_imm(texture, sprite.x, sprite.y, sprite.width, sprite.height).to_image()
}

fn encode_sprite_preview(texture: &RgbaImage, sprite: &AtlasSprite) -> Result<Vec<u8>, CommandError> {
    if sprite.width == 0 || sprite.height == 0 {
        if sprite.x.checked_add(sprite.width).is_none_or(|right| right > texture.width())
            || sprite.y.checked_add(sprite.height).is_none_or(|bottom| bottom > texture.height()) {
            return Err(working_copy_error("界面预览精灵区域越界"));
        }
        return encode_png(&RgbaImage::new(1, 1));
    }
    verify_sprite_bounds(texture, sprite, "界面预览精灵")?;
    encode_png(&extract_sprite_image(texture, sprite))
}

fn clear_time_region(card: &mut RgbaImage) -> Result<(), CommandError> {
    let source = image::imageops::crop_imm(
        card,
        TIME_REGION_X,
        TIME_CLEAN_SOURCE_Y,
        TIME_REGION_WIDTH,
        TIME_REGION_HEIGHT,
    )
    .to_image();
    card.copy_from(&source, TIME_REGION_X, TIME_REGION_Y)
        .map_err(|error| invalid(format!("无法恢复战役卡时间文字下方的干净底图：{error}")))
}

fn overlay_title_on_card(
    card: &mut RgbaImage,
    title: &RgbaImage,
    base_sprite: &AtlasSprite,
    title_sprite: &AtlasSprite,
) -> Result<(), CommandError> {
    let x = i64::from(base_sprite.ref_x) - i64::from(title_sprite.ref_x);
    let y = i64::from(base_sprite.ref_y) - i64::from(title_sprite.ref_y);
    if x < 0
        || y < 0
        || x + i64::from(title.width()) > i64::from(card.width())
        || y + i64::from(title.height()) > i64::from(card.height())
    {
        return Err(invalid("战役卡标题 ref 坐标超出 424x151 成品卡边界"));
    }
    image::imageops::overlay(card, title, x, y);
    Ok(())
}

fn encode_lossless_webp(image: &RgbaImage) -> Result<Vec<u8>, CommandError> {
    encode_lossless_webp_with_label(image, "战役卡片共享纹理")
}

fn encode_lossless_webp_with_label(
    image: &RgbaImage,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    let mut output = Vec::new();
    WebPEncoder::new_lossless(&mut output)
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            ExtendedColorType::Rgba8,
        )
        .map_err(|error| invalid(format!("无法编码{label} WebP：{error}")))?;
    if output.is_empty() || output.len() as u64 > MAX_TEXTURE_BYTES {
        return Err(invalid(format!("生成的{label} WebP 为空或超过 16 MiB")));
    }
    Ok(output)
}

fn encode_png(image: &RgbaImage) -> Result<Vec<u8>, CommandError> {
    let mut output = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image.clone())
        .write_to(&mut output, ImageFormat::Png)
        .map_err(|error| invalid(format!("无法编码战役卡片标题 PNG：{error}")))?;
    let output = output.into_inner();
    if output.is_empty() || output.len() as u64 > MAX_TEXTURE_BYTES {
        return Err(invalid("生成的战役卡片标题 PNG 为空或超过 16 MiB"));
    }
    Ok(output)
}

fn clear_sprite(image: &mut RgbaImage, sprite: &AtlasSprite) {
    for y in sprite.y..sprite.y + sprite.height {
        for x in sprite.x..sprite.x + sprite.width {
            image.put_pixel(x, y, Rgba([0, 0, 0, 0]));
        }
    }
}

fn find_title_raster_target(
    atlas: &ParsedAtlas,
    texture: &RgbaImage,
    current: &AtlasSprite,
    width: u32,
    height: u32,
) -> Result<AtlasSprite, CommandError> {
    if current.width == width && current.height == height {
        return Ok(current.clone());
    }
    let mut x_candidates = BTreeSet::from([0, 1]);
    let mut y_candidates = BTreeSet::from([0, 1]);
    for sprite in atlas.sprites.values() {
        x_candidates.insert(sprite.x.saturating_add(sprite.width).saturating_add(1));
        y_candidates.insert(sprite.y.saturating_add(sprite.height).saturating_add(1));
    }
    for y in y_candidates {
        for &x in &x_candidates {
            let candidate = AtlasSprite {
                name: current.name.clone(),
                x,
                y,
                width,
                height,
                ref_x: current.ref_x,
                ref_y: current.ref_y,
            };
            if title_region_available(atlas, texture, current, &candidate) {
                return Ok(candidate);
            }
        }
    }
    Err(CommandError::new(
        "CAMPAIGN_CARD_TITLE_ATLAS_FULL",
        "标题 Atlas 没有足够的透明空闲区域容纳可编辑战役标题；拒绝覆盖其它精灵",
        false,
    ))
}

fn title_region_available(
    atlas: &ParsedAtlas,
    texture: &RgbaImage,
    current: &AtlasSprite,
    candidate: &AtlasSprite,
) -> bool {
    if candidate.x + candidate.width > texture.width()
        || candidate.y + candidate.height > texture.height()
        || atlas
            .sprites
            .values()
            .any(|sprite| sprite.name != current.name && rectangles_overlap(sprite, candidate))
    {
        return false;
    }
    for y in candidate.y..candidate.y + candidate.height {
        for x in candidate.x..candidate.x + candidate.width {
            if !sprite_contains(current, x, y) && texture.get_pixel(x, y)[3] != 0 {
                return false;
            }
        }
    }
    true
}

fn sprite_contains(sprite: &AtlasSprite, x: u32, y: u32) -> bool {
    x >= sprite.x && x < sprite.x + sprite.width && y >= sprite.y && y < sprite.y + sprite.height
}

fn rewrite_title_sprite_bounds(
    source: &[u8],
    current: &AtlasSprite,
    replacement: &AtlasSprite,
    spec: AtlasSpec,
) -> Result<Vec<u8>, CommandError> {
    let mut reader = Reader::from_reader(source);
    reader.config_mut().trim_text(false);
    let mut buffer = Vec::new();
    loop {
        let event_start = reader.buffer_position() as usize;
        let event = reader
            .read_event_into(&mut buffer)
            .map_err(|error| invalid(format!("无法定位标题 Atlas 目标精灵：{error}")))?;
        let event_end = reader.buffer_position() as usize;
        match event {
            Event::Empty(element) if element.name().as_ref() == b"Image" => {
                let mut values = attributes(&reader, &element, "标题 Atlas Image")?;
                if values.get("name").map(String::as_str) != Some(current.name.as_str()) {
                    buffer.clear();
                    continue;
                }
                values.insert("x".into(), replacement.x.to_string());
                values.insert("y".into(), replacement.y.to_string());
                values.insert("w".into(), replacement.width.to_string());
                values.insert("h".into(), replacement.height.to_string());
                let mut ordered = Vec::new();
                for key in ["name", "x", "y", "w", "h", "refx", "refy"] {
                    if let Some(value) = values.remove(key) {
                        ordered.push((key.to_owned(), value));
                    }
                }
                ordered.extend(values);
                let mut start = BytesStart::new("Image");
                for (key, value) in &ordered {
                    start.push_attribute((key.as_str(), value.as_str()));
                }
                let mut writer = Writer::new(Vec::new());
                writer
                    .write_event(Event::Empty(start))
                    .map_err(|error| invalid(format!("无法改写标题 Atlas 目标精灵：{error}")))?;
                let mut output = Vec::with_capacity(source.len() + 64);
                output.extend_from_slice(&source[..event_start]);
                output.extend_from_slice(&writer.into_inner());
                output.extend_from_slice(&source[event_end..]);
                let parsed = parse_atlas_xml(&output, spec)?;
                let actual = parsed
                    .sprites
                    .get(&current.name)
                    .ok_or_else(|| invalid("改写后的标题 Atlas 丢失目标精灵"))?;
                if actual != replacement {
                    return Err(working_copy_error(
                        "改写后的标题 Atlas 目标精灵边界与请求不一致",
                    ));
                }
                return Ok(output);
            }
            Event::Eof => return Err(invalid("标题 Atlas 缺少待改写的战役标题精灵")),
            _ => buffer.clear(),
        }
    }
}

fn verify_target_pixels(
    actual: &RgbaImage,
    target: &AtlasSprite,
    expected: &RgbaImage,
) -> Result<(), CommandError> {
    for local_y in 0..target.height {
        for local_x in 0..target.width {
            if actual.get_pixel(target.x + local_x, target.y + local_y)
                != expected.get_pixel(local_x, local_y)
            {
                return Err(working_copy_error(
                    "战役卡片编码后的目标精灵像素与输入不一致",
                ));
            }
        }
    }
    Ok(())
}

fn verify_transparent_target(actual: &RgbaImage, target: &AtlasSprite) -> Result<(), CommandError> {
    for y in target.y..target.y + target.height {
        for x in target.x..target.x + target.width {
            if actual.get_pixel(x, y) != &Rgba([0, 0, 0, 0]) {
                return Err(working_copy_error("战役卡片编码后的标题精灵未保持全透明"));
            }
        }
    }
    Ok(())
}

fn verify_outside_unchanged(
    before: &RgbaImage,
    after: &RgbaImage,
    target: &AtlasSprite,
) -> Result<(), CommandError> {
    if before.dimensions() != after.dimensions() {
        return Err(working_copy_error("共享 atlas 编码后尺寸发生变化"));
    }
    for y in 0..before.height() {
        for x in 0..before.width() {
            let inside = x >= target.x
                && x < target.x + target.width
                && y >= target.y
                && y < target.y + target.height;
            if !inside && before.get_pixel(x, y) != after.get_pixel(x, y) {
                return Err(working_copy_error(format!(
                    "共享 atlas 非目标像素在 ({x}, {y}) 发生变化"
                )));
            }
        }
    }
    Ok(())
}

fn verify_outside_regions_unchanged(
    before: &RgbaImage,
    after: &RgbaImage,
    targets: &[&AtlasSprite],
) -> Result<(), CommandError> {
    if before.dimensions() != after.dimensions() {
        return Err(working_copy_error("共享 atlas 编码后尺寸发生变化"));
    }
    for y in 0..before.height() {
        for x in 0..before.width() {
            if !targets.iter().any(|target| sprite_contains(target, x, y))
                && before.get_pixel(x, y) != after.get_pixel(x, y)
            {
                return Err(working_copy_error(format!(
                    "共享 atlas 非目标像素在 ({x}, {y}) 发生变化"
                )));
            }
        }
    }
    Ok(())
}

fn verify_old_region_cleared(
    actual: &RgbaImage,
    previous: &AtlasSprite,
    current: &AtlasSprite,
) -> Result<(), CommandError> {
    for y in previous.y..previous.y + previous.height {
        for x in previous.x..previous.x + previous.width {
            if !sprite_contains(current, x, y) && actual.get_pixel(x, y)[3] != 0 {
                return Err(working_copy_error(
                    "战役标题移动后旧精灵区域仍包含非透明残留",
                ));
            }
        }
    }
    Ok(())
}

fn sprite_pixels(image: &RgbaImage, sprite: &AtlasSprite) -> Vec<u8> {
    let mut output = Vec::with_capacity((sprite.width * sprite.height * 4) as usize);
    for y in sprite.y..sprite.y + sprite.height {
        for x in sprite.x..sprite.x + sprite.width {
            output.extend_from_slice(&image.get_pixel(x, y).0);
        }
    }
    output
}

fn attributes(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
    label: &str,
) -> Result<BTreeMap<String, String>, CommandError> {
    let mut result = BTreeMap::new();
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|error| invalid(format!("{label} 属性无效：{error}")))?;
        let key = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| invalid(format!("{label} 属性名不是 UTF-8")))?
            .to_owned();
        let value = attribute
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|error| invalid(format!("{label} 属性 {key} 无法解码：{error}")))?
            .into_owned();
        if result.insert(key.clone(), value).is_some() {
            return Err(invalid(format!("{label} 属性 {key} 重复")));
        }
    }
    Ok(result)
}

fn require_text(
    attributes: &mut BTreeMap<String, String>,
    key: &str,
    expected: &str,
    label: &str,
) -> Result<(), CommandError> {
    let value = attributes
        .remove(key)
        .ok_or_else(|| invalid(format!("{label} 缺少 {key} 属性")))?;
    if value != expected {
        return Err(invalid(format!("{label} 的 {key} 必须是 {expected}")));
    }
    Ok(())
}

fn take_required_text(
    attributes: &mut BTreeMap<String, String>,
    key: &str,
    label: &str,
) -> Result<String, CommandError> {
    attributes
        .remove(key)
        .ok_or_else(|| invalid(format!("{label} 缺少 {key} 属性")))
}

fn take_u32(
    attributes: &mut BTreeMap<String, String>,
    key: &str,
    label: &str,
) -> Result<u32, CommandError> {
    attributes
        .remove(key)
        .ok_or_else(|| invalid(format!("{label} 缺少 {key} 属性")))?
        .parse::<u32>()
        .map_err(|_| invalid(format!("{label} 的 {key} 必须是 32 位非负整数")))
}

fn take_optional_i32(
    attributes: &mut BTreeMap<String, String>,
    key: &str,
    default: i32,
    label: &str,
) -> Result<i32, CommandError> {
    attributes.remove(key).map_or(Ok(default), |value| {
        value
            .parse::<i32>()
            .map_err(|_| invalid(format!("{label} 的 {key} 必须是 32 位整数")))
    })
}

fn read_external_file(path: &Path, label: &str) -> Result<(PathBuf, Vec<u8>), CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| invalid(format!("无法读取待导入{label}：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(invalid(format!("待导入{label}必须是非符号链接普通文件")));
    }
    if metadata.len() == 0 || metadata.len() > MAX_SOURCE_BYTES {
        return Err(invalid(format!("待导入{label}必须非空且不超过 40 MiB")));
    }
    let canonical = fs::canonicalize(path)
        .map_err(|error| invalid(format!("无法规范化待导入{label}：{error}")))?;
    let bytes = fs::read(&canonical)
        .map_err(|error| invalid(format!("无法读取待导入{label}：{error}")))?;
    Ok((canonical, bytes))
}

fn read_optional_regular_file(
    path: &Path,
    max_bytes: u64,
    label: &str,
) -> Result<Option<Vec<u8>>, CommandError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if is_link_like(&metadata) || !metadata.is_file() {
                return Err(invalid(format!("{label} 必须是非符号链接普通文件")));
            }
            if metadata.len() == 0 || metadata.len() > max_bytes {
                return Err(invalid(format!("{label} 为空或超过安全上限")));
            }
            fs::read(path)
                .map(Some)
                .map_err(|error| invalid(format!("无法读取 {label}：{error}")))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(invalid(format!("无法检查 {label}：{error}"))),
    }
}

fn read_required_regular_file(
    path: &Path,
    max_bytes: u64,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    read_optional_regular_file(path, max_bytes, label)?
        .ok_or_else(|| working_copy_error(format!("受控工作副本缺少 {label}")))
}

fn canonical_directory(path: &Path) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| invalid(format!("无法读取 WC2 assets 根目录：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(invalid("WC2 assets 根必须是非符号链接目录"));
    }
    fs::canonicalize(path)
        .map_err(|error| invalid(format!("无法规范化 WC2 assets 根目录：{error}")))
}

fn checked_total(current: u64, added: u64) -> Result<u64, CommandError> {
    let total = current
        .checked_add(added)
        .ok_or_else(|| invalid("四大战役卡片资源总大小溢出"))?;
    if total > MAX_TOTAL_BYTES {
        return Err(invalid(
            "战役卡片、征服入口与征服背景资源总大小超过 164 MiB 安全上限",
        ));
    }
    Ok(total)
}

fn conquest_background_path(index: u32) -> String {
    format!("panelbg_conquest_01_{index}.webp")
}

fn is_conquest_background_path(path: &str) -> bool {
    path.strip_prefix("panelbg_conquest_01_")
        .and_then(|suffix| suffix.strip_suffix(".webp"))
        .and_then(|index| index.parse::<u32>().ok())
        .is_some_and(|index| (1..=MAX_CONQUEST_BUTTON_INDEX).contains(&index))
}

fn decode_conquest_background(bytes: &[u8], label: &str) -> Result<RgbaImage, CommandError> {
    if bytes.is_empty() || bytes.len() as u64 > MAX_CONQUEST_BACKGROUND_BYTES {
        return Err(invalid(format!("{label} 为空或超过 4 MiB 安全上限")));
    }
    if image::guess_format(bytes).ok() != Some(ImageFormat::WebP) {
        return Err(invalid(format!("{label} 的真实格式不是 WebP")));
    }
    let image = image::load_from_memory_with_format(bytes, ImageFormat::WebP)
        .map_err(|error| invalid(format!("{label} 无法完整解码：{error}")))?;
    if image.dimensions() != (CONQUEST_BACKGROUND_WIDTH, CONQUEST_BACKGROUND_HEIGHT) {
        return Err(invalid(format!(
            "{label} 尺寸必须是 {CONQUEST_BACKGROUND_WIDTH}x{CONQUEST_BACKGROUND_HEIGHT}，实际为 {}x{}",
            image.width(),
            image.height()
        )));
    }
    Ok(image.to_rgba8())
}

fn validate_conquest_background(bytes: &[u8], label: &str) -> Result<(), CommandError> {
    decode_conquest_background(bytes, label).map(|_| ())
}

fn read_legacy_conquest_background_sheet(
    root: &Path,
) -> Result<Option<RgbaImage>, CommandError> {
    let Some(bytes) = read_optional_regular_file(
        &root.join(LEGACY_CONQUEST_BACKGROUND_SHEET_PATH),
        MAX_SOURCE_BYTES,
        LEGACY_CONQUEST_BACKGROUND_SHEET_PATH,
    )? else {
        return Ok(None);
    };
    let format = image::guess_format(&bytes).map_err(|error| {
        invalid(format!(
            "{LEGACY_CONQUEST_BACKGROUND_SHEET_PATH} 无法识别真实格式：{error}"
        ))
    })?;
    if format != ImageFormat::WebP {
        return Err(invalid(format!(
            "{LEGACY_CONQUEST_BACKGROUND_SHEET_PATH} 的真实格式不是 WebP"
        )));
    }
    let image = image::load_from_memory_with_format(&bytes, ImageFormat::WebP).map_err(|error| {
        invalid(format!(
            "{LEGACY_CONQUEST_BACKGROUND_SHEET_PATH} 无法完整解码：{error}"
        ))
    })?;
    let (width, height) = image.dimensions();
    let pixels = u64::from(width).saturating_mul(u64::from(height));
    if width == 0
        || height == 0
        || width > MAX_SOURCE_DIMENSION
        || height > MAX_SOURCE_DIMENSION
        || pixels > MAX_SOURCE_PIXELS
        || width % CONQUEST_BACKGROUND_WIDTH != 0
        || height % CONQUEST_BACKGROUND_HEIGHT != 0
    {
        return Ok(None);
    }
    Ok(Some(image.to_rgba8()))
}

fn matches_legacy_conquest_background(
    sheet: &RgbaImage,
    background: &RgbaImage,
    index: u32,
) -> bool {
    if index == 0
        || background.dimensions() != (CONQUEST_BACKGROUND_WIDTH, CONQUEST_BACKGROUND_HEIGHT)
    {
        return false;
    }
    let columns = sheet.width() / CONQUEST_BACKGROUND_WIDTH;
    if columns == 0 {
        return false;
    }
    let tile = index - 1;
    let source_x = (tile % columns) * CONQUEST_BACKGROUND_WIDTH;
    let source_y = (tile / columns) * CONQUEST_BACKGROUND_HEIGHT;
    if source_x
        .checked_add(CONQUEST_BACKGROUND_WIDTH)
        .is_none_or(|right| right > sheet.width())
        || source_y
            .checked_add(CONQUEST_BACKGROUND_HEIGHT)
            .is_none_or(|bottom| bottom > sheet.height())
    {
        return false;
    }

    
    let maximum_squared_error = u64::from(CONQUEST_BACKGROUND_WIDTH)
        * u64::from(CONQUEST_BACKGROUND_HEIGHT)
        * 4
        * LEGACY_CONQUEST_BACKGROUND_MAX_MSE;
    let mut squared_error = 0u64;
    for y in 0..CONQUEST_BACKGROUND_HEIGHT {
        for x in 0..CONQUEST_BACKGROUND_WIDTH {
            let expected = sheet.get_pixel(source_x + x, source_y + y).0;
            let actual = background.get_pixel(x, y).0;
            for channel in 0..4 {
                let difference = i32::from(expected[channel]) - i32::from(actual[channel]);
                squared_error = squared_error.saturating_add((difference * difference) as u64);
                if squared_error > maximum_squared_error {
                    return false;
                }
            }
        }
    }
    true
}

fn file_contract(relative_path: &str, bytes: &[u8]) -> CampaignCardAtlasFileContract {
    CampaignCardAtlasFileContract {
        relative_path: relative_path.into(),
        sha256: sha256_hex(bytes),
        byte_length: bytes.len() as u64,
    }
}

#[cfg(unix)]
fn is_link_like(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

#[cfg(windows)]
fn is_link_like(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    metadata.file_type().is_symlink()
        || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_CAMPAIGN_CARD_ATLASES", message, false)
}

fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}

fn preview_unavailable(message: impl Into<String>) -> CommandError {
    CommandError::new("MANAGED_RESOURCE_PREVIEW_UNAVAILABLE", message, false)
}
