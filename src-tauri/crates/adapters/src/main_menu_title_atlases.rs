use std::{
    collections::BTreeMap,
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};

use domain::{
    CanonicalMainMenuElementPosition, CanonicalMainMenuLayout, CanonicalMainMenuTitleAtlas,
    CanonicalMainMenuTitleAtlasProject, CommandError, MainMenuElementId,
    MainMenuTitleAtlasLocale,
};
use image::{imageops::FilterType, ImageFormat, ImageReader};
use quick_xml::{events::BytesStart, events::Event, Reader};
use sha2::{Digest, Sha256};

use crate::managed_image_preview::{render_exact_frozen_image_preview, FrozenImagePreviewSource};

pub const MAIN_MENU_TITLE_ATLAS_FILES: [&str; 4] = [
    "title_cn_hd.xml",
    "title_cn_hd.png",
    "title_hd.xml",
    "title_hd.png",
];
pub const MAIN_MENU_LAYOUT_PATH: &str = "main_menu/layout.xml";

const TITLE_SPRITE_NAME: &str = "title.png";
const TITLE_WIDTH: u32 = 989;
const TITLE_HEIGHT: u32 = 204;
const DEFAULT_REF_X: i32 = 484;
const DEFAULT_REF_Y: i32 = 326;
const MAX_XML_BYTES: u64 = 1024 * 1024;
const MAX_TEXTURE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 18 * 1024 * 1024;
const MAX_SOURCE_BYTES: u64 = 40 * 1024 * 1024;
const MAX_SOURCE_DIMENSION: u32 = 16_384;
const MAX_SOURCE_PIXELS: u64 = 67_108_864;
const MAX_XML_EVENTS: usize = 256;
const MAX_LAYOUT_BYTES: u64 = 64 * 1024;
const MAX_LAYOUT_EVENTS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainMenuTitleAtlasFileContract {
    pub relative_path: String,
    pub sha256: String,
    pub byte_length: u64,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainMenuTitleAtlasInspection {
    pub files: BTreeMap<String, MainMenuTitleAtlasFileContract>,
    pub project: CanonicalMainMenuTitleAtlasProject,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainMenuTitleAtlasStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy)]
struct AtlasSpec {
    locale: MainMenuTitleAtlasLocale,
    xml_path: &'static str,
    texture_path: &'static str,
}

const ATLAS_SPECS: [AtlasSpec; 2] = [
    AtlasSpec {
        locale: MainMenuTitleAtlasLocale::ZhCn,
        xml_path: MAIN_MENU_TITLE_ATLAS_FILES[0],
        texture_path: MAIN_MENU_TITLE_ATLAS_FILES[1],
    },
    AtlasSpec {
        locale: MainMenuTitleAtlasLocale::Default,
        xml_path: MAIN_MENU_TITLE_ATLAS_FILES[2],
        texture_path: MAIN_MENU_TITLE_ATLAS_FILES[3],
    },
];

#[derive(Debug, Clone)]
struct ParsedAtlasXml {
    texture_path: String,
    ref_x: i32,
    ref_y: i32,
    source_extensions_present: bool,
}

pub fn inspect_main_menu_title_atlases(
    assets_root: &Path,
) -> Result<MainMenuTitleAtlasInspection, CommandError> {
    let root = canonical_directory(assets_root)?;
    let mut bytes_by_path = BTreeMap::new();
    let mut files = BTreeMap::new();
    let mut missing_paths = Vec::new();
    let mut total = 0u64;

    for relative_path in MAIN_MENU_TITLE_ATLAS_FILES {
        let max_bytes = if relative_path.ends_with(".xml") {
            MAX_XML_BYTES
        } else {
            MAX_TEXTURE_BYTES
        };
        match read_optional_regular_file(&root.join(relative_path), max_bytes, relative_path)? {
            Some(bytes) => {
                total = checked_total(total, bytes.len() as u64)?;
                files.insert(relative_path.into(), file_contract(relative_path, &bytes));
                bytes_by_path.insert(relative_path, bytes);
            }
            None => missing_paths.push(relative_path.into()),
        }
    }

    let layout_bytes = read_optional_regular_file(
        &root.join(MAIN_MENU_LAYOUT_PATH),
        MAX_LAYOUT_BYTES,
        MAIN_MENU_LAYOUT_PATH,
    )?;
    let layout_initialized = layout_bytes.is_some();
    let layout = match layout_bytes {
        Some(bytes) => {
            checked_total(total, bytes.len() as u64)?;
            files.insert(
                MAIN_MENU_LAYOUT_PATH.into(),
                file_contract(MAIN_MENU_LAYOUT_PATH, &bytes),
            );
            parse_main_menu_layout(&bytes)?
        }
        None => CanonicalMainMenuLayout::default(),
    };

    let mut atlases = Vec::new();
    for spec in ATLAS_SPECS {
        let parsed_xml = bytes_by_path
            .get(spec.xml_path)
            .map(|bytes| parse_atlas_xml(bytes, spec))
            .transpose()?;
        let texture_path = parsed_xml.as_ref().map(|parsed| parsed.texture_path.clone())
            .unwrap_or_else(|| spec.texture_path.into());
        if texture_path != spec.texture_path { missing_paths.retain(|path| path != spec.texture_path); }
        if let Some(texture) = bytes_by_path.get(texture_path.as_str()) {
            validate_png(texture, &texture_path)?;
        }
        if let (Some(xml), Some(texture), Some(parsed)) = (
            bytes_by_path.get(spec.xml_path),
            bytes_by_path.get(texture_path.as_str()),
            parsed_xml,
        ) {
            atlases.push(CanonicalMainMenuTitleAtlas {
                locale: spec.locale,
                xml_path: spec.xml_path.into(),
                texture_path,
                sprite_name: TITLE_SPRITE_NAME.into(),
                width: TITLE_WIDTH,
                height: TITLE_HEIGHT,
                ref_x: parsed.ref_x,
                ref_y: parsed.ref_y,
                xml_byte_length: xml.len() as u64,
                xml_sha256: sha256_hex(xml),
                texture_byte_length: texture.len() as u64,
                texture_sha256: sha256_hex(texture),
                source_extensions_present: parsed.source_extensions_present,
            });
        }
    }

    let initialized = MAIN_MENU_TITLE_ATLAS_FILES
        .iter()
        .any(|path| files.contains_key(*path));
    let complete = missing_paths.is_empty() && atlases.len() == ATLAS_SPECS.len();
    let synchronized = complete
        && atlases
            .first()
            .zip(atlases.get(1))
            .is_some_and(|(left, right)| left.texture_sha256 == right.texture_sha256);
    Ok(MainMenuTitleAtlasInspection {
        files,
        project: CanonicalMainMenuTitleAtlasProject {
            initialized,
            complete,
            synchronized,
            layout_initialized,
            layout,
            atlases,
            missing_paths,
        },
    })
}

pub fn generate_main_menu_layout_file(
    current_root: &Path,
    current: &MainMenuTitleAtlasInspection,
    layout: &CanonicalMainMenuLayout,
) -> Result<MainMenuTitleAtlasStateFile, CommandError> {
    let actual = inspect_main_menu_title_atlases(current_root)?;
    if &actual != current {
        return Err(working_copy_error(
            "主菜单布局的磁盘内容与注册状态不一致",
        ));
    }
    validate_main_menu_layout(layout)?;
    Ok(MainMenuTitleAtlasStateFile {
        relative_path: MAIN_MENU_LAYOUT_PATH.into(),
        bytes: encode_main_menu_layout(layout),
    })
}

pub fn generate_main_menu_title_atlas_files(
    source_path: &Path,
    current_root: &Path,
    current: &MainMenuTitleAtlasInspection,
) -> Result<Vec<MainMenuTitleAtlasStateFile>, CommandError> {
    let actual = inspect_main_menu_title_atlases(current_root)?;
    if &actual != current {
        return Err(working_copy_error(
            "主菜单标题图集的磁盘内容与注册状态不一致",
        ));
    }
    if current.project.initialized
        && ATLAS_SPECS
            .iter()
            .any(|spec| !current.files.contains_key(spec.xml_path))
    {
        return Err(CommandError::new(
            "MAIN_MENU_TITLE_ATLAS_REPAIR_BLOCKED",
            "部分标题图集缺少 XML；无法确认精灵边界，拒绝猜测性修复",
            false,
        ));
    }

    let texture = generate_title_texture(source_path)?;
    let mut files = Vec::with_capacity(MAIN_MENU_TITLE_ATLAS_FILES.len());
    for spec in ATLAS_SPECS {
        let xml = if current.project.initialized {
            read_required_regular_file(
                &current_root.join(spec.xml_path),
                MAX_XML_BYTES,
                spec.xml_path,
            )?
        } else {
            canonical_atlas_xml(spec)
        };
        let parsed = parse_atlas_xml(&xml, spec)?;
        files.push(MainMenuTitleAtlasStateFile {
            relative_path: spec.xml_path.into(),
            bytes: xml,
        });
        if !files.iter().any(|file| file.relative_path == parsed.texture_path) {
            files.push(MainMenuTitleAtlasStateFile {
                relative_path: parsed.texture_path,
                bytes: texture.clone(),
            });
        }
    }
    Ok(files)
}

pub fn read_main_menu_title_atlas_files(
    root: &Path,
    expected: &MainMenuTitleAtlasInspection,
) -> Result<Vec<MainMenuTitleAtlasStateFile>, CommandError> {
    let actual = inspect_main_menu_title_atlases(root)?;
    if &actual != expected {
        return Err(working_copy_error("主菜单标题图集文件身份与冻结库存不一致"));
    }
    let mut files = Vec::with_capacity(expected.files.len());
    for contract in expected.files.values() {
        let max_bytes = if contract.relative_path.ends_with(".xml") {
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
        files.push(MainMenuTitleAtlasStateFile {
            relative_path: contract.relative_path.clone(),
            bytes,
        });
    }
    Ok(files)
}

pub fn render_main_menu_title_atlas_preview(
    root: &Path,
    expected: &MainMenuTitleAtlasInspection,
    locale: MainMenuTitleAtlasLocale,
) -> Result<Vec<u8>, CommandError> {
    let atlas = expected
        .project
        .atlases
        .iter()
        .find(|atlas| atlas.locale == locale)
        .ok_or_else(|| {
            preview_unavailable(format!(
                "主菜单标题 locale {} 尚未形成完整图集",
                title_locale_name(locale)
            ))
        })?;
    let contract = expected.files.get(&atlas.texture_path).ok_or_else(|| {
        working_copy_error(format!(
            "主菜单标题 locale {} 的纹理不在冻结文件库存中",
            title_locale_name(locale)
        ))
    })?;
    if contract.relative_path != atlas.texture_path
        || contract.byte_length != atlas.texture_byte_length
        || contract.sha256 != atlas.texture_sha256
        || atlas.sprite_name != TITLE_SPRITE_NAME
        || atlas.width != TITLE_WIDTH
        || atlas.height != TITLE_HEIGHT
    {
        return Err(working_copy_error(format!(
            "主菜单标题 locale {} 的图集与文件身份不一致",
            title_locale_name(locale)
        )));
    }
    let label = format!("主菜单标题 locale {}", title_locale_name(locale));
    render_exact_frozen_image_preview(FrozenImagePreviewSource {
        root,
        relative_path: &atlas.texture_path,
        expected_byte_length: contract.byte_length,
        expected_sha256: &contract.sha256,
        expected_width: TITLE_WIDTH,
        expected_height: TITLE_HEIGHT,
        maximum_input_bytes: MAX_TEXTURE_BYTES,
        label: &label,
    })
}

fn generate_title_texture(source_path: &Path) -> Result<Vec<u8>, CommandError> {
    let (_, bytes) = read_external_file(source_path)?;
    let format = image::guess_format(&bytes)
        .map_err(|error| invalid(format!("无法识别主菜单标题图片格式：{error}")))?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
    ) {
        return Err(invalid("主菜单标题源图只允许 PNG、JPEG 或 WebP"));
    }
    let decoded = image::load_from_memory_with_format(&bytes, format)
        .map_err(|error| invalid(format!("主菜单标题源图无法被完整解码：{error}")))?;
    let pixels = u64::from(decoded.width())
        .checked_mul(u64::from(decoded.height()))
        .ok_or_else(|| invalid("主菜单标题源图像素数量溢出"))?;
    if decoded.width() == 0
        || decoded.height() == 0
        || decoded.width() > MAX_SOURCE_DIMENSION
        || decoded.height() > MAX_SOURCE_DIMENSION
        || pixels > MAX_SOURCE_PIXELS
    {
        return Err(invalid("主菜单标题源图尺寸或像素数量超过安全上限"));
    }
    let resized = decoded.resize_exact(TITLE_WIDTH, TITLE_HEIGHT, FilterType::Lanczos3);
    let mut cursor = Cursor::new(Vec::new());
    resized
        .write_to(&mut cursor, ImageFormat::Png)
        .map_err(|error| invalid(format!("无法编码主菜单标题 PNG：{error}")))?;
    let output = cursor.into_inner();
    if output.is_empty() || output.len() as u64 > MAX_TEXTURE_BYTES {
        return Err(invalid("生成的主菜单标题 PNG 为空或超过 8 MiB 安全上限"));
    }
    validate_png(&output, "生成的主菜单标题 PNG")?;
    Ok(output)
}

fn parse_main_menu_layout(bytes: &[u8]) -> Result<CanonicalMainMenuLayout, CommandError> {
    std::str::from_utf8(bytes)
        .map_err(|_| invalid(format!("{MAIN_MENU_LAYOUT_PATH} 必须使用 UTF-8")))?;
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(false);
    let mut root_open = false;
    let mut root_closed = false;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut elements = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut event_count = 0usize;

    loop {
        event_count += 1;
        if event_count > MAX_LAYOUT_EVENTS {
            return Err(invalid("主菜单布局 XML 事件数量超过安全上限"));
        }
        match reader.read_event() {
            Ok(Event::Start(element)) if element.name().as_ref() == b"mainMenuLayout" => {
                if root_open || root_closed {
                    return Err(invalid("主菜单布局只能包含一个根节点"));
                }
                let mut values = attributes(&reader, &element, MAIN_MENU_LAYOUT_PATH)?;
                require_u32(&mut values, "version", 1, MAIN_MENU_LAYOUT_PATH)?;
                width = take_required_u32(&mut values, "width", MAIN_MENU_LAYOUT_PATH)?;
                height = take_required_u32(&mut values, "height", MAIN_MENU_LAYOUT_PATH)?;
                if !values.is_empty() {
                    return Err(invalid("主菜单布局根节点包含不受支持的属性"));
                }
                root_open = true;
            }
            Ok(Event::Empty(element)) if element.name().as_ref() == b"element" => {
                if !root_open || root_closed {
                    return Err(invalid("主菜单布局 element 节点位置无效"));
                }
                let mut values = attributes(&reader, &element, MAIN_MENU_LAYOUT_PATH)?;
                let id_text = take_required_text(&mut values, "id", MAIN_MENU_LAYOUT_PATH)?;
                let id = parse_main_menu_element_id(&id_text)?;
                let x = take_required_i32(&mut values, "x", MAIN_MENU_LAYOUT_PATH)?;
                let y = take_required_i32(&mut values, "y", MAIN_MENU_LAYOUT_PATH)?;
                let defaults = CanonicalMainMenuElementPosition::default_for(id);
                let width = take_optional_u32(
                    &mut values,
                    "width",
                    defaults.width,
                    MAIN_MENU_LAYOUT_PATH,
                )?;
                let height = take_optional_u32(
                    &mut values,
                    "height",
                    defaults.height,
                    MAIN_MENU_LAYOUT_PATH,
                )?;
                let visible = take_optional_bool(
                    &mut values,
                    "visible",
                    true,
                    MAIN_MENU_LAYOUT_PATH,
                )?;
                if !values.is_empty() {
                    return Err(invalid(format!(
                        "主菜单元素 {id_text} 包含不受支持的属性"
                    )));
                }
                if !seen.insert(id) {
                    return Err(invalid(format!("主菜单元素 {id_text} 重复")));
                }
                elements.push(CanonicalMainMenuElementPosition {
                    id,
                    x,
                    y,
                    width,
                    height,
                    visible,
                });
            }
            Ok(Event::End(element)) if element.name().as_ref() == b"mainMenuLayout" => {
                if !root_open || root_closed {
                    return Err(invalid("主菜单布局根节点结束标签无效"));
                }
                root_open = false;
                root_closed = true;
            }
            Ok(Event::Text(text)) => {
                let value = text.decode().map_err(|error| {
                    invalid(format!("主菜单布局文本无法解码：{error}"))
                })?;
                if !value.trim().is_empty() {
                    return Err(invalid("主菜单布局只允许空白文本"));
                }
            }
            Ok(Event::Decl(_)) if !root_open && !root_closed => {}
            Ok(Event::Comment(_)) => {}
            Ok(Event::DocType(_) | Event::GeneralRef(_)) => {
                return Err(invalid("主菜单布局禁止 DTD 和实体引用"));
            }
            Ok(Event::CData(_) | Event::PI(_)) => {
                return Err(invalid("主菜单布局禁止 CDATA 和处理指令"));
            }
            Ok(Event::Eof) => break,
            Ok(_) => return Err(invalid("主菜单布局包含不受支持的节点")),
            Err(error) => return Err(invalid(format!("无法解析主菜单布局：{error}"))),
        }
    }
    if root_open || !root_closed {
        return Err(invalid("主菜单布局缺少完整根节点"));
    }
    let layout = CanonicalMainMenuLayout {
        version: 1,
        width,
        height,
        elements,
    };
    validate_main_menu_layout(&layout)?;
    Ok(layout)
}

fn validate_main_menu_layout(layout: &CanonicalMainMenuLayout) -> Result<(), CommandError> {
    if layout.version != 1 || layout.width != 1136 || layout.height != 640 {
        return Err(invalid("主菜单布局必须使用 v1 的 1136x640 逻辑画布"));
    }
    if layout.elements.len() != MainMenuElementId::ALL.len() {
        return Err(invalid("主菜单布局必须完整声明全部界面元素"));
    }
    let mut seen = std::collections::BTreeSet::new();
    for element in &layout.elements {
        if !seen.insert(element.id) {
            return Err(invalid(format!(
                "主菜单元素 {} 重复",
                main_menu_element_id(element.id)
            )));
        }
        if !(-1280..=2560).contains(&element.x) || !(-1280..=1920).contains(&element.y) {
            return Err(invalid(format!(
                "主菜单元素 {} 的坐标超过安全范围",
                main_menu_element_id(element.id)
            )));
        }
        if !(16..=2272).contains(&element.width) || !(16..=1280).contains(&element.height) {
            return Err(invalid(format!(
                "主菜单元素 {} 的尺寸超过安全范围",
                main_menu_element_id(element.id)
            )));
        }
    }
    if MainMenuElementId::ALL
        .iter()
        .any(|id| !seen.contains(id))
    {
        return Err(invalid("主菜单布局缺少必需界面元素"));
    }
    Ok(())
}

fn encode_main_menu_layout(layout: &CanonicalMainMenuLayout) -> Vec<u8> {
    let positions = layout
        .elements
        .iter()
        .map(|element| (element.id, element))
        .collect::<BTreeMap<_, _>>();
    let mut xml = format!(
        "<mainMenuLayout version=\"1\" width=\"{}\" height=\"{}\">\n",
        layout.width, layout.height
    );
    for id in MainMenuElementId::ALL {
        if let Some(element) = positions.get(&id) {
            xml.push_str(&format!(
                "    <element id=\"{}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" visible=\"{}\" />\n",
                main_menu_element_id(id),
                element.x,
                element.y,
                element.width,
                element.height,
                element.visible
            ));
        }
    }
    xml.push_str("</mainMenuLayout>\n");
    xml.into_bytes()
}

fn parse_main_menu_element_id(value: &str) -> Result<MainMenuElementId, CommandError> {
    MainMenuElementId::ALL
        .into_iter()
        .find(|id| main_menu_element_id(*id) == value)
        .ok_or_else(|| invalid(format!("未知主菜单元素 ID：{value}")))
}

fn main_menu_element_id(id: MainMenuElementId) -> &'static str {
    match id {
        MainMenuElementId::Title => "title",
        MainMenuElementId::Campaign => "campaign",
        MainMenuElementId::Conquest => "conquest",
        MainMenuElementId::Tutorial => "tutorial",
        MainMenuElementId::Commander => "commander",
        MainMenuElementId::Options => "options",
        MainMenuElementId::QuitGame => "quitGame",
        MainMenuElementId::MoreGame => "moreGame",
        MainMenuElementId::Mail => "mail",
    }
}

fn parse_atlas_xml(bytes: &[u8], spec: AtlasSpec) -> Result<ParsedAtlasXml, CommandError> {
    std::str::from_utf8(bytes).map_err(|_| invalid(format!("{} 必须使用 UTF-8", spec.xml_path)))?;
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(false);
    let mut texture_seen = false;
    let mut texture_path = spec.texture_path.to_owned();
    let mut images_open = false;
    let mut images_closed = false;
    let mut image_seen = false;
    let mut ref_x = DEFAULT_REF_X;
    let mut ref_y = DEFAULT_REF_Y;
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
                let mut attributes = attributes(&reader, &element, spec.xml_path)?;
                texture_path = take_required_text(&mut attributes, "name", spec.xml_path)?;
                if !ATLAS_SPECS.iter().any(|candidate| candidate.texture_path == texture_path) {
                    return Err(invalid(format!("{} 的 Texture name 不属于标题图集", spec.xml_path)));
                }
                source_extensions_present |= !attributes.is_empty();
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
                if !images_open || images_closed || image_seen {
                    return Err(invalid(format!(
                        "{} 必须只包含一个 title.png 精灵",
                        spec.xml_path
                    )));
                }
                let mut attributes = attributes(&reader, &element, spec.xml_path)?;
                require_text(&mut attributes, "name", TITLE_SPRITE_NAME, spec.xml_path)?;
                require_u32(&mut attributes, "x", 0, spec.xml_path)?;
                require_u32(&mut attributes, "y", 0, spec.xml_path)?;
                require_u32(&mut attributes, "w", TITLE_WIDTH, spec.xml_path)?;
                require_u32(&mut attributes, "h", TITLE_HEIGHT, spec.xml_path)?;
                ref_x = take_optional_i32(&mut attributes, "refx", DEFAULT_REF_X, spec.xml_path)?;
                ref_y = take_optional_i32(&mut attributes, "refy", DEFAULT_REF_Y, spec.xml_path)?;
                source_extensions_present |= !attributes.is_empty();
                image_seen = true;
            }
            Ok(Event::End(element)) if element.name().as_ref() == b"Images" => {
                if !images_open || images_closed || !image_seen {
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
            Ok(_) => {
                return Err(invalid(format!(
                    "{} 包含额外节点或非空精灵；整图替换不安全",
                    spec.xml_path
                )));
            }
            Err(error) => return Err(invalid(format!("无法解析 {}：{error}", spec.xml_path))),
        }
    }
    if !texture_seen || images_open || !images_closed || !image_seen {
        return Err(invalid(format!(
            "{} 缺少完整 Texture + Images/title.png 片段",
            spec.xml_path
        )));
    }
    Ok(ParsedAtlasXml {
        texture_path,
        ref_x,
        ref_y,
        source_extensions_present,
    })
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

fn require_u32(
    attributes: &mut BTreeMap<String, String>,
    key: &str,
    expected: u32,
    label: &str,
) -> Result<(), CommandError> {
    let value = attributes
        .remove(key)
        .ok_or_else(|| invalid(format!("{label} 缺少 {key} 属性")))?;
    if value.parse::<u32>().ok() != Some(expected) {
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
        .filter(|value| !value.is_empty())
        .ok_or_else(|| invalid(format!("{label} 缺少非空 {key} 属性")))
}

fn take_required_u32(
    attributes: &mut BTreeMap<String, String>,
    key: &str,
    label: &str,
) -> Result<u32, CommandError> {
    take_required_text(attributes, key, label)?
        .parse::<u32>()
        .map_err(|_| invalid(format!("{label} 的 {key} 必须是 32 位无符号整数")))
}

fn take_required_i32(
    attributes: &mut BTreeMap<String, String>,
    key: &str,
    label: &str,
) -> Result<i32, CommandError> {
    take_required_text(attributes, key, label)?
        .parse::<i32>()
        .map_err(|_| invalid(format!("{label} 的 {key} 必须是 32 位整数")))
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

fn take_optional_u32(
    attributes: &mut BTreeMap<String, String>,
    key: &str,
    default: u32,
    label: &str,
) -> Result<u32, CommandError> {
    attributes.remove(key).map_or(Ok(default), |value| {
        value
            .parse::<u32>()
            .map_err(|_| invalid(format!("{label} 的 {key} 必须是 32 位无符号整数")))
    })
}

fn take_optional_bool(
    attributes: &mut BTreeMap<String, String>,
    key: &str,
    default: bool,
    label: &str,
) -> Result<bool, CommandError> {
    attributes.remove(key).map_or(Ok(default), |value| match value.as_str() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(invalid(format!("{label} 的 {key} 必须是 true 或 false"))),
    })
}

fn validate_png(bytes: &[u8], label: &str) -> Result<(), CommandError> {
    if image::guess_format(bytes).ok() != Some(ImageFormat::Png) {
        return Err(invalid(format!("{label} 的真实格式不是 PNG")));
    }
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| invalid(format!("无法识别 {label} 的图片头：{error}")))?;
    let dimensions = reader
        .into_dimensions()
        .map_err(|error| invalid(format!("无法读取 {label} 的尺寸：{error}")))?;
    if dimensions != (TITLE_WIDTH, TITLE_HEIGHT) {
        return Err(invalid(format!(
            "{label} 尺寸必须是 {TITLE_WIDTH}x{TITLE_HEIGHT}，实际为 {}x{}",
            dimensions.0, dimensions.1
        )));
    }
    image::load_from_memory_with_format(bytes, ImageFormat::Png)
        .map_err(|error| invalid(format!("{label} 无法被完整解码：{error}")))?;
    Ok(())
}

fn canonical_atlas_xml(spec: AtlasSpec) -> Vec<u8> {
    format!(
        "<Texture name=\"{}\" />\n<Images>\n    <Image name=\"{}\" x=\"0\" y=\"0\" w=\"{}\" h=\"{}\" refx=\"{}\" refy=\"{}\" />\n</Images>\n",
        spec.texture_path,
        TITLE_SPRITE_NAME,
        TITLE_WIDTH,
        TITLE_HEIGHT,
        DEFAULT_REF_X,
        DEFAULT_REF_Y
    )
    .into_bytes()
}

fn read_external_file(path: &Path) -> Result<(PathBuf, Vec<u8>), CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| invalid(format!("无法读取待导入主菜单标题：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(invalid("待导入主菜单标题必须是非符号链接普通文件"));
    }
    if metadata.len() == 0 || metadata.len() > MAX_SOURCE_BYTES {
        return Err(invalid("待导入主菜单标题必须非空且不超过 40 MiB"));
    }
    let canonical = fs::canonicalize(path)
        .map_err(|error| invalid(format!("无法规范化待导入主菜单标题：{error}")))?;
    let bytes = fs::read(&canonical)
        .map_err(|error| invalid(format!("无法读取待导入主菜单标题：{error}")))?;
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
        .ok_or_else(|| invalid("主菜单标题图集总大小溢出"))?;
    if total > MAX_TOTAL_BYTES {
        return Err(invalid("主菜单标题图集总大小超过 18 MiB 安全上限"));
    }
    Ok(total)
}

fn file_contract(relative_path: &str, bytes: &[u8]) -> MainMenuTitleAtlasFileContract {
    MainMenuTitleAtlasFileContract {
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
    CommandError::new("INVALID_MAIN_MENU_TITLE_ATLASES", message, false)
}

fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}

fn preview_unavailable(message: impl Into<String>) -> CommandError {
    CommandError::new("MANAGED_RESOURCE_PREVIEW_UNAVAILABLE", message, false)
}

fn title_locale_name(locale: MainMenuTitleAtlasLocale) -> &'static str {
    match locale {
        MainMenuTitleAtlasLocale::ZhCn => "zhCn",
        MainMenuTitleAtlasLocale::Default => "default",
    }
}
