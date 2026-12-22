use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    io::Cursor,
    path::{Component, Path, PathBuf},
};

use domain::{
    BattleEntryAtlasKind, BattleEntryTitleLocale, BattlePresentationIdentity,
    CanonicalBattleEntryAtlas, CanonicalBattleEntryAtlasFile, CanonicalBattleEntryAtlasProject,
    CanonicalBattleEntrySprite, CommandError,
};
use image::{
    codecs::webp::WebPEncoder, imageops::FilterType, DynamicImage, ExtendedColorType, GenericImage,
    GenericImageView, ImageEncoder, ImageFormat, ImageReader, RgbaImage,
};
use quick_xml::{events::BytesStart, events::Event, Reader, Writer};
use sha2::{Digest, Sha256};

use crate::managed_image_preview::{
    render_frozen_image_region_preview, FrozenImagePreviewRegion, FrozenImagePreviewSource,
};

const BATTLE_ENTRY_ATLAS_FILE_PAIRS: [(&str, &str); 7] = [
    ("selbattle_hd.xml", "selbattle_hd.webp"),
    ("battlename_cn_hd.xml", "battlename_cn_hd.png"),
    ("battlename_en_hd.xml", "battlename_en_hd.png"),
    ("battlename_tw_hd.xml", "battlename_tw_hd.png"),
    ("battlename_ja_hd.xml", "battlename_ja_hd.png"),
    ("battlename_kr_hd.xml", "battlename_kr_hd.png"),
    ("battlename_ru_hd.xml", "battlename_ru_hd.png"),
];

pub const BATTLE_ENTRY_ATLAS_XML_FILES: [&str; 7] = [
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[0].0,
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[1].0,
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[2].0,
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[3].0,
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[4].0,
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[5].0,
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[6].0,
];

pub const BATTLE_ENTRY_ATLAS_FILES: [&str; 14] = [
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[0].0,
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[0].1,
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[1].0,
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[1].1,
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[2].0,
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[2].1,
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[3].0,
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[3].1,
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[4].0,
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[4].1,
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[5].0,
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[5].1,
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[6].0,
    BATTLE_ENTRY_ATLAS_FILE_PAIRS[6].1,
];

const MAX_XML_BYTES: u64 = 2 * 1024 * 1024;
const MAX_TEXTURE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 160 * 1024 * 1024;
const MAX_SOURCE_BYTES: u64 = 40 * 1024 * 1024;
const MAX_TEXTURE_DIMENSION: u32 = 8_192;
const MAX_TEXTURE_PIXELS: u64 = 33_554_432;
const MAX_SOURCE_DIMENSION: u32 = 16_384;
const MAX_SOURCE_PIXELS: u64 = 67_108_864;
const MAX_XML_EVENTS: usize = 16_384;
const MAX_SPRITES: usize = 2_048;
const MAX_GENERATED_TITLE_BYTES: usize = 4 * 1024 * 1024;
const MAX_GENERATED_TITLE_WIDTH: u32 = 2_048;
const MAX_GENERATED_TITLE_HEIGHT: u32 = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleEntryAtlasFileContract {
    pub relative_path: String,
    pub sha256: String,
    pub byte_length: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleEntryAtlasInspection {
    pub files: BTreeMap<String, BattleEntryAtlasFileContract>,
    pub project: CanonicalBattleEntryAtlasProject,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleEntryAtlasStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleEntryAtlasAdditionCandidate {
    pub kind: BattleEntryAtlasKind,
    pub locale: Option<BattleEntryTitleLocale>,
    pub source_path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleEntryCandidateFile {
    pub canonical_path: PathBuf,
    pub bytes: Vec<u8>,
    pub format: String,
    pub width: u32,
    pub height: u32,
    pub sha256: String,
}

#[derive(Debug, Clone, Copy)]
struct AtlasSpec {
    xml_path: &'static str,
    texture_path: &'static str,
    kind: BattleEntryAtlasKind,
    locale: Option<BattleEntryTitleLocale>,
    sprite_prefix: &'static str,
}

const ATLAS_SPECS: [AtlasSpec; 7] = [
    AtlasSpec {
        xml_path: BATTLE_ENTRY_ATLAS_XML_FILES[0],
        texture_path: BATTLE_ENTRY_ATLAS_FILES[1],
        kind: BattleEntryAtlasKind::Button,
        locale: None,
        sprite_prefix: "button_",
    },
    AtlasSpec {
        xml_path: BATTLE_ENTRY_ATLAS_XML_FILES[1],
        texture_path: BATTLE_ENTRY_ATLAS_FILES[3],
        kind: BattleEntryAtlasKind::Title,
        locale: Some(BattleEntryTitleLocale::ZhCn),
        sprite_prefix: "text_",
    },
    AtlasSpec {
        xml_path: BATTLE_ENTRY_ATLAS_XML_FILES[2],
        texture_path: BATTLE_ENTRY_ATLAS_FILES[5],
        kind: BattleEntryAtlasKind::Title,
        locale: Some(BattleEntryTitleLocale::Default),
        sprite_prefix: "text_",
    },
    AtlasSpec {
        xml_path: BATTLE_ENTRY_ATLAS_XML_FILES[3],
        texture_path: BATTLE_ENTRY_ATLAS_FILES[7],
        kind: BattleEntryAtlasKind::Title,
        locale: Some(BattleEntryTitleLocale::ZhTw),
        sprite_prefix: "text_",
    },
    AtlasSpec {
        xml_path: BATTLE_ENTRY_ATLAS_XML_FILES[4],
        texture_path: BATTLE_ENTRY_ATLAS_FILES[9],
        kind: BattleEntryAtlasKind::Title,
        locale: Some(BattleEntryTitleLocale::Ja),
        sprite_prefix: "text_",
    },
    AtlasSpec {
        xml_path: BATTLE_ENTRY_ATLAS_XML_FILES[5],
        texture_path: BATTLE_ENTRY_ATLAS_FILES[11],
        kind: BattleEntryAtlasKind::Title,
        locale: Some(BattleEntryTitleLocale::Ko),
        sprite_prefix: "text_",
    },
    AtlasSpec {
        xml_path: BATTLE_ENTRY_ATLAS_XML_FILES[6],
        texture_path: BATTLE_ENTRY_ATLAS_FILES[13],
        kind: BattleEntryAtlasKind::Title,
        locale: Some(BattleEntryTitleLocale::Ru),
        sprite_prefix: "text_",
    },
];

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
    texture_path: String,
    sprites: BTreeMap<String, AtlasSprite>,
    shadowed_sprites: Vec<AtlasSprite>,
    source_extensions_present: bool,
}

impl ParsedAtlas {
    fn all_sprites(&self) -> impl Iterator<Item = &AtlasSprite> {
        self.sprites.values().chain(self.shadowed_sprites.iter())
    }
}

pub fn inspect_battle_entry_atlases(
    assets_root: &Path,
) -> Result<BattleEntryAtlasInspection, CommandError> {
    let root = canonical_directory(assets_root)?;
    let mut files = BTreeMap::new();
    let mut atlases = Vec::new();
    let mut sprites = Vec::new();
    let mut missing_paths = Vec::new();
    let mut texture_owners = BTreeMap::new();
    let mut total = 0u64;
    let mut source_extensions_present = false;

    for spec in ATLAS_SPECS {
        let Some(xml_bytes) =
            read_optional_regular_file(&root.join(spec.xml_path), MAX_XML_BYTES, spec.xml_path)?
        else {
            missing_paths.push(spec.xml_path.into());
            continue;
        };
        total = checked_total(total, xml_bytes.len() as u64)?;
        files.insert(
            spec.xml_path.into(),
            file_contract(spec.xml_path, &xml_bytes),
        );
        let parsed = parse_atlas_xml(&xml_bytes, spec)?;
        let texture_key = ascii_path_key(&parsed.texture_path);
        if let Some(existing) = texture_owners.insert(texture_key, spec.xml_path) {
            return Err(invalid(format!(
                "{} 与 {} 不能共享同一张入口纹理 {}",
                existing, spec.xml_path, parsed.texture_path
            )));
        }
        let Some(texture_bytes) = read_optional_regular_file(
            &root.join(&parsed.texture_path),
            MAX_TEXTURE_BYTES,
            &parsed.texture_path,
        )?
        else {
            missing_paths.push(parsed.texture_path);
            continue;
        };
        total = checked_total(total, texture_bytes.len() as u64)?;
        if files
            .insert(
                parsed.texture_path.clone(),
                file_contract(&parsed.texture_path, &texture_bytes),
            )
            .is_some()
        {
            return Err(invalid("战役入口聚合包含大小写冲突或重复纹理路径"));
        }
        let (texture, format) = decode_texture(&texture_bytes, &parsed.texture_path)?;
        validate_sprite_bounds(&parsed, texture.width(), texture.height(), spec.xml_path)?;
        source_extensions_present |= parsed.source_extensions_present;

        let xml_contract = files.get(spec.xml_path).expect("XML 已在当前分支写入库存");
        let texture_contract = files
            .get(&parsed.texture_path)
            .expect("纹理已在当前分支写入库存");
        atlases.push(CanonicalBattleEntryAtlas {
            kind: spec.kind,
            locale: spec.locale,
            xml_path: spec.xml_path.into(),
            texture_path: parsed.texture_path.clone(),
            texture_format: image_format_name(format).into(),
            texture_width: texture.width(),
            texture_height: texture.height(),
            xml_byte_length: xml_contract.byte_length,
            xml_sha256: xml_contract.sha256.clone(),
            texture_byte_length: texture_contract.byte_length,
            texture_sha256: texture_contract.sha256.clone(),
            source_extensions_present: parsed.source_extensions_present,
        });

        let mut identities = BTreeMap::new();
        for sprite in parsed.sprites.values() {
            let Some(identity) = sprite_identity(&sprite.name, spec.sprite_prefix)? else {
                continue;
            };
            if let Some(existing) = identities.insert(identity.clone(), sprite.name.clone()) {
                return Err(invalid(format!(
                    "{} 中 {} 与 {} 映射到同一战役身份",
                    spec.xml_path, existing, sprite.name
                )));
            }
            sprites.push(CanonicalBattleEntrySprite {
                identity,
                kind: spec.kind,
                locale: spec.locale,
                sprite_name: sprite.name.clone(),
                xml_path: spec.xml_path.into(),
                texture_path: parsed.texture_path.clone(),
                x: sprite.x,
                y: sprite.y,
                width: sprite.width,
                height: sprite.height,
                ref_x: sprite.ref_x,
                ref_y: sprite.ref_y,
                pixel_sha256: sha256_hex(&sprite_pixels(&texture, sprite)),
            });
        }
    }

    missing_paths.sort_by_key(|path| ascii_path_key(path));
    missing_paths.dedup_by(|left, right| left.eq_ignore_ascii_case(right));
    let initialized = !files.is_empty();
    let complete = missing_paths.is_empty() && atlases.len() == ATLAS_SPECS.len();
    let project_files = files
        .values()
        .map(|file| CanonicalBattleEntryAtlasFile {
            path: file.relative_path.clone(),
            byte_length: file.byte_length,
            sha256: file.sha256.clone(),
        })
        .collect();
    Ok(BattleEntryAtlasInspection {
        files,
        project: CanonicalBattleEntryAtlasProject {
            initialized,
            complete,
            source_extensions_present,
            files: project_files,
            atlases,
            sprites,
            missing_paths,
        },
    })
}

pub fn generate_battle_entry_button_file(
    source_path: &Path,
    identity: &BattlePresentationIdentity,
    current_root: &Path,
    current: &BattleEntryAtlasInspection,
) -> Result<BattleEntryAtlasStateFile, CommandError> {
    generate_battle_entry_sprite_file(
        source_path,
        identity,
        BattleEntryAtlasKind::Button,
        None,
        current_root,
        current,
    )
}

pub fn generate_battle_entry_title_file(
    source_path: &Path,
    identity: &BattlePresentationIdentity,
    locale: BattleEntryTitleLocale,
    current_root: &Path,
    current: &BattleEntryAtlasInspection,
) -> Result<BattleEntryAtlasStateFile, CommandError> {
    generate_battle_entry_sprite_file(
        source_path,
        identity,
        BattleEntryAtlasKind::Title,
        Some(locale),
        current_root,
        current,
    )
}

pub fn generate_battle_entry_sprite_edit_files(
    source_path: &Path,
    identity: &BattlePresentationIdentity,
    kind: BattleEntryAtlasKind,
    locale: Option<BattleEntryTitleLocale>,
    current_root: &Path,
    current: &BattleEntryAtlasInspection,
) -> Result<Vec<BattleEntryAtlasStateFile>, CommandError> {
    if current.project.sprites.iter().any(|sprite| {
        sprite.identity == *identity && sprite.kind == kind && sprite.locale == locale
    }) {
        return generate_battle_entry_sprite_file(source_path, identity, kind, locale, current_root, current)
            .map(|file| vec![file]);
    }
    if inspect_battle_entry_atlases(current_root)? != *current {
        return Err(working_copy_error("补齐入口精灵前，图集磁盘内容与受管版本不一致"));
    }
    if !current.project.complete {
        return Err(CommandError::new("BATTLE_ENTRY_ATLASES_INCOMPLETE", "入口图集文件不完整，无法安全添加精灵", false));
    }
    let spec = ATLAS_SPECS.iter().copied().find(|spec| spec.kind == kind && spec.locale == locale)
        .ok_or_else(|| invalid("入口图片类型与语言组合无效"))?;
    let name = battle_entry_sprite_name(spec, identity);
    if sprite_identity(&name, spec.sprite_prefix)?.as_ref() != Some(identity) {
        return Err(invalid("待补齐入口精灵的战役身份无效"));
    }
    generate_battle_entry_atlas_addition_pair_with_growth(source_path, identity, spec, current_root, true)
        .map(Vec::from)
}

pub fn generate_battle_entry_title_raster_files(
    png_bytes: &[u8],
    identity: &BattlePresentationIdentity,
    locale: BattleEntryTitleLocale,
    expected_target: &CanonicalBattleEntrySprite,
    current_root: &Path,
    current: &BattleEntryAtlasInspection,
) -> Result<Vec<BattleEntryAtlasStateFile>, CommandError> {
    let actual = inspect_battle_entry_atlases(current_root)?;
    if &actual != current {
        return Err(working_copy_error(
            "战役入口 Atlas 的磁盘内容与标题生成请求所基于的注册状态不一致",
        ));
    }
    if !current.project.complete {
        return Err(CommandError::new(
            "BATTLE_ENTRY_ATLASES_INCOMPLETE",
            "七份战役入口 Atlas 必须完整后才能生成标题精灵",
            false,
        ));
    }
    let canonical_target = current
        .project
        .sprites
        .iter()
        .find(|sprite| {
            sprite.identity == *identity
                && sprite.kind == BattleEntryAtlasKind::Title
                && sprite.locale == Some(locale)
        })
        .ok_or_else(|| {
            CommandError::new(
                "BATTLE_ENTRY_SPRITE_NOT_FOUND",
                "目标战役在指定语言 Atlas 中没有可生成的标题精灵",
                false,
            )
        })?;
    if canonical_target != expected_target {
        return Err(CommandError::new(
            "STALE_BATTLE_ENTRY_TITLE_TARGET",
            "标题生成所基于的目标精灵几何或像素身份已经失效",
            false,
        ));
    }
    let spec = ATLAS_SPECS
        .iter()
        .copied()
        .find(|spec| spec.xml_path == canonical_target.xml_path)
        .ok_or_else(|| working_copy_error("目标标题精灵指向未注册 Atlas"))?;
    let xml_bytes = read_required_regular_file(
        &current_root.join(spec.xml_path),
        MAX_XML_BYTES,
        spec.xml_path,
    )?;
    let parsed = parse_atlas_xml(&xml_bytes, spec)?;
    ensure_atlas_sprites_do_not_overlap(&parsed, spec.xml_path)?;
    if parsed.texture_path != canonical_target.texture_path {
        return Err(working_copy_error("目标标题 Atlas 的纹理声明发生变化"));
    }
    let target = parsed
        .sprites
        .get(&canonical_target.sprite_name)
        .ok_or_else(|| working_copy_error("目标标题精灵从 XML 中消失"))?;
    ensure_target_does_not_overlap(&parsed, target, spec.xml_path)?;
    let texture_bytes = read_required_regular_file(
        &current_root.join(&parsed.texture_path),
        MAX_TEXTURE_BYTES,
        &parsed.texture_path,
    )?;
    let (original, format) = decode_texture(&texture_bytes, &parsed.texture_path)?;
    validate_sprite_bounds(&parsed, original.width(), original.height(), spec.xml_path)?;
    let replacement = decode_generated_title_raster(png_bytes, target.height)?;

    let mut edited = original.clone();
    let relocated = replacement.dimensions() != (target.width, target.height);
    if !relocated && sprite_image(&original, target) == replacement {
        return Ok(vec![BattleEntryAtlasStateFile {
            relative_path: parsed.texture_path,
            bytes: texture_bytes,
        }]);
    }
    let next_target = if relocated {
        let next_ref_x = adjusted_title_ref_x(target.ref_x, target.width, replacement.width())?;
        find_resized_title_target(
            &parsed,
            &original,
            target,
            replacement.width(),
            replacement.height(),
            next_ref_x,
            spec.xml_path,
        )?
    } else {
        target.clone()
    };
    clear_sprite_region(&mut edited, target);
    edited
        .copy_from(&replacement, next_target.x, next_target.y)
        .map_err(|error| invalid(format!("无法写入生成的战役入口标题：{error}")))?;
    let encoded_texture = encode_texture(&edited, format, &parsed.texture_path)?;
    let (verified_texture, verified_format) =
        decode_texture(&encoded_texture, &parsed.texture_path)?;
    if verified_format != format || verified_texture.dimensions() != original.dimensions() {
        return Err(working_copy_error(
            "生成标题后的入口纹理格式或尺寸发生变化",
        ));
    }
    verify_target_pixels(&verified_texture, &next_target, &replacement)?;
    verify_relocated_source_cleared(&verified_texture, target, &next_target)?;
    verify_outside_regions_unchanged(&original, &verified_texture, &[target, &next_target])?;

    let mut generated = Vec::with_capacity(if relocated { 2 } else { 1 });
    if relocated {
        generated.push(BattleEntryAtlasStateFile {
            relative_path: spec.xml_path.into(),
            bytes: replace_atlas_sprite_definition(
                &xml_bytes,
                &parsed,
                target,
                &next_target,
                spec,
            )?,
        });
    }
    generated.push(BattleEntryAtlasStateFile {
        relative_path: parsed.texture_path,
        bytes: encoded_texture,
    });
    Ok(generated)
}

pub fn generate_battle_entry_atlas_addition_files(
    candidates: &[BattleEntryAtlasAdditionCandidate],
    identity: &BattlePresentationIdentity,
    current_root: &Path,
    current: &BattleEntryAtlasInspection,
) -> Result<Vec<BattleEntryAtlasStateFile>, CommandError> {
    let actual = inspect_battle_entry_atlases(current_root)?;
    if &actual != current {
        return Err(working_copy_error(
            "战役入口 Atlas 的磁盘内容与新增请求所基于的注册状态不一致",
        ));
    }
    if !current.project.complete {
        return Err(CommandError::new(
            "BATTLE_ENTRY_ATLASES_INCOMPLETE",
            "七份战役入口 Atlas 必须完整后才能规划新增精灵",
            false,
        ));
    }
    validate_addition_identity(identity)?;
    let candidates = validate_addition_candidates(candidates)?;
    let mut generated = Vec::with_capacity(BATTLE_ENTRY_ATLAS_FILES.len());
    for spec in ATLAS_SPECS {
        let source_path = candidates
            .get(&(spec.kind, spec.locale))
            .ok_or_else(|| invalid("战役入口候选集合在生成期间丢失 locale 映射"))?;
        generated.extend(generate_battle_entry_atlas_addition_pair(
            source_path,
            identity,
            spec,
            current_root,
        )?);
    }
    Ok(generated)
}

pub fn generate_battle_entry_atlas_removal_files(
    identity: &BattlePresentationIdentity,
    current_root: &Path,
    current: &BattleEntryAtlasInspection,
) -> Result<Vec<BattleEntryAtlasStateFile>, CommandError> {
    let actual = inspect_battle_entry_atlases(current_root)?;
    if &actual != current {
        return Err(working_copy_error(
            "战役入口 Atlas 的磁盘内容与删除请求所基于的注册状态不一致",
        ));
    }
    if !current.project.complete {
        return Err(CommandError::new(
            "BATTLE_ENTRY_ATLASES_INCOMPLETE",
            "七份战役入口 Atlas 必须完整后才能规划删除精灵",
            false,
        ));
    }
    validate_removal_identity(identity)?;
    let matching = current
        .project
        .sprites
        .iter()
        .filter(|sprite| sprite.identity == *identity)
        .count();
    if matching != ATLAS_SPECS.len() {
        return Err(CommandError::new(
            "BATTLE_ENTRY_SPRITE_SET_INCOMPLETE",
            format!(
                "战役入口 {}_{} 必须在按钮与六种语言 Atlas 中各存在一次，当前匹配 {matching} 项",
                identity.series, identity.level
            ),
            false,
        ));
    }
    let mut generated = Vec::with_capacity(BATTLE_ENTRY_ATLAS_FILES.len());
    for spec in ATLAS_SPECS {
        generated.extend(generate_battle_entry_atlas_removal_pair(
            identity,
            spec,
            current_root,
        )?);
    }
    Ok(generated)
}


mod atlas_mutation;
mod preview;
mod parser;
mod image_processing;
mod validation;

use atlas_mutation::*;
use preview::*;
use parser::*;
use image_processing::*;
use validation::*;

pub fn read_battle_entry_atlas_files(
    root: &Path,
    expected: &BattleEntryAtlasInspection,
) -> Result<Vec<BattleEntryAtlasStateFile>, CommandError> {
    let actual = inspect_battle_entry_atlases(root)?;
    if &actual != expected {
        return Err(working_copy_error(
            "战役入口 Atlas 文件身份与冻结库存不一致",
        ));
    }
    expected
        .files
        .values()
        .map(|contract| {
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
            Ok(BattleEntryAtlasStateFile {
                relative_path: contract.relative_path.clone(),
                bytes,
            })
        })
        .collect()
}

pub fn render_battle_entry_sprite_preview(
    current_root: &Path,
    expected: &BattleEntryAtlasInspection,
    identity: &BattlePresentationIdentity,
    kind: BattleEntryAtlasKind,
    locale: Option<BattleEntryTitleLocale>,
) -> Result<Vec<u8>, CommandError> {
    let sprite = expected
        .project
        .sprites
        .iter()
        .find(|sprite| {
            sprite.identity == *identity && sprite.kind == kind && sprite.locale == locale
        })
        .ok_or_else(|| {
            CommandError::new(
                "MANAGED_RESOURCE_PREVIEW_UNAVAILABLE",
                "目标战役未配置入口封面",
                false,
            )
        })?;
    let atlas = expected
        .project
        .atlases
        .iter()
        .find(|atlas| {
            atlas.kind == kind
                && atlas.locale == locale
                && atlas.texture_path == sprite.texture_path
        })
        .ok_or_else(|| working_copy_error("战役入口精灵未关联到冻结 Atlas"))?;
    let contract = expected.files.get(&sprite.texture_path).ok_or_else(|| {
        working_copy_error(format!(
            "战役入口纹理 {} 不在冻结文件库存中",
            sprite.texture_path
        ))
    })?;
    if contract.relative_path != sprite.texture_path
        || contract.byte_length != atlas.texture_byte_length
        || contract.sha256 != atlas.texture_sha256
        || sprite.pixel_sha256.len() != 64
    {
        return Err(working_copy_error("战役入口精灵与冻结纹理身份不一致"));
    }
    let label = format!("战役入口精灵 {}", sprite.sprite_name);
    render_frozen_image_region_preview(
        FrozenImagePreviewSource {
            root: current_root,
            relative_path: &sprite.texture_path,
            expected_byte_length: contract.byte_length,
            expected_sha256: &contract.sha256,
            expected_width: atlas.texture_width,
            expected_height: atlas.texture_height,
            maximum_input_bytes: MAX_TEXTURE_BYTES,
            label: &label,
        },
        FrozenImagePreviewRegion {
            x: sprite.x,
            y: sprite.y,
            width: sprite.width,
            height: sprite.height,
        },
    )
}


pub fn read_battle_entry_candidate_file(
    path: &Path,
) -> Result<BattleEntryCandidateFile, CommandError> {
    let (canonical, bytes) = read_external_file(path)?;
    let (decoded, format) = decode_external_source(&canonical, &bytes)?;
    Ok(BattleEntryCandidateFile {
        canonical_path: canonical,
        width: decoded.width(),
        height: decoded.height(),
        format: image_format_name(format).into(),
        sha256: sha256_hex(&bytes),
        bytes,
    })
}
