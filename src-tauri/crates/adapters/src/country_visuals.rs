use std::{
    cmp::Reverse,
    collections::BinaryHeap,
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};

use domain::{
    CanonicalCountryVisualAtlas, CanonicalCountryVisualProject, CanonicalCountryVisualSprite,
    CommandError,
};
use image::{
    codecs::webp::WebPEncoder, imageops::FilterType, DynamicImage, ExtendedColorType, GenericImage,
    GenericImageView, ImageEncoder, ImageFormat, ImageReader, Rgba, RgbaImage,
};
use quick_xml::{
    events::{BytesStart, Event},
    Reader, Writer,
};
use sha2::{Digest, Sha256};

use crate::managed_image_preview::{
    load_frozen_image, render_frozen_image_region_preview, FrozenImagePreviewRegion,
    FrozenImagePreviewSource,
};

const MAX_DESCRIPTOR_BYTES: u64 = 16 * 1024 * 1024;
const MAX_TEXTURE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ANIMATION_BYTES: u64 = 64 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 512 * 1024 * 1024;
const MAX_XML_EVENTS: usize = 100_000;
const MAX_ATLAS_REPACK_GROUPS: usize = 10_000;
const MAX_TEXTURE_DIMENSION: u32 = 8_192;
const MAX_TEXTURE_PIXELS: u64 = 64 * 1024 * 1024;
const MAX_SOURCE_BYTES: u64 = 64 * 1024 * 1024;

pub const COUNTRY_VISUAL_CORE_DESCRIPTORS: [&str; 4] = [
    "army_hd.xml",
    "flag_hd.xml",
    "flag.xml",
    "selcountry_hd.xml",
];

pub const CARD_VISUAL_FILES: [&str; 2] = ["cardtex_hd.xml", "cardtex_hd.webp"];

pub const MEDAL_VISUAL_FILES: [&str; 2] = ["ui2_hd.xml", "ui2_hd.webp"];

const CARD_VISUAL_DESCRIPTORS: [&str; 1] = [CARD_VISUAL_FILES[0]];
const MEDAL_VISUAL_DESCRIPTORS: [&str; 1] = [MEDAL_VISUAL_FILES[0]];

const CORE_ATLASES: [AtlasSpec<'static>; 4] = [
    AtlasSpec {
        descriptor: "army_hd.xml",
        texture: "army_hd.webp",
        format: ImageFormat::WebP,
    },
    AtlasSpec {
        descriptor: "flag_hd.xml",
        texture: "flag_hd.webp",
        format: ImageFormat::WebP,
    },
    AtlasSpec {
        descriptor: "flag.xml",
        texture: "flag.png",
        format: ImageFormat::Png,
    },
    AtlasSpec {
        descriptor: "selcountry_hd.xml",
        texture: "selcountry_hd.webp",
        format: ImageFormat::WebP,
    },
];

const CARD_ATLAS: AtlasSpec<'static> = AtlasSpec {
    descriptor: CARD_VISUAL_FILES[0],
    texture: CARD_VISUAL_FILES[1],
    format: ImageFormat::WebP,
};

const MEDAL_ATLAS: AtlasSpec<'static> = AtlasSpec {
    descriptor: MEDAL_VISUAL_FILES[0],
    texture: MEDAL_VISUAL_FILES[1],
    format: ImageFormat::WebP,
};

const ARMY_VISUAL_PREFIXES: [&str; 6] = [
    "artillery",
    "heavytank",
    "infantry",
    "panzer",
    "rocketlauncher",
    "tank",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountryVisualFileContract {
    pub file_name: String,
    pub sha256: String,
    pub byte_len: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtlasSpriteContract {
    pub name: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub reference_x: i32,
    pub reference_y: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountryVisualAtlasContract {
    pub descriptor_file: String,
    pub texture_file: String,
    pub texture_width: u32,
    pub texture_height: u32,
    pub sprites: BTreeMap<String, AtlasSpriteContract>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountryVisualResourceContract {
    pub files: BTreeMap<String, CountryVisualFileContract>,
    pub atlases: BTreeMap<String, CountryVisualAtlasContract>,
    pub animation_sets: BTreeMap<String, BTreeSet<String>>,
    pub compatibility_warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountryVisualStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountryVisualAliasMutation {
    pub descriptor_file: String,
    pub source_sprite: String,
    pub target_sprite: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountryVisualAnimationCloneMutation {
    pub source_stem: String,
    pub target_stem: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountryVisualSpriteMutation {
    pub descriptor_file: String,
    pub sprite_name: String,
    pub template_sprite_name: Option<String>,
    pub source_path: PathBuf,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub reference_x: Option<i32>,
    pub reference_y: Option<i32>,
    pub source_transform: CountryVisualSourceTransform,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountryVisualSpriteRemoval {
    pub descriptor_file: String,
    pub sprite_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CountryVisualSourceTransform {
    #[default]
    Stretch,
    
    StretchCenteredReference,
    
    ResizeExisting,
    CountrySelectButton,
    MapPoleFlag,
    CopyTemplate,
    CardInnerArtwork,
    CardCompleteArtwork,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedCountryVisualSpriteUpdate {
    pub state_files: Vec<CountryVisualStateFile>,
    pub changed: bool,
}

#[derive(Debug, Clone, Copy)]
struct AtlasSpec<'a> {
    descriptor: &'a str,
    texture: &'a str,
    format: ImageFormat,
}

#[derive(Debug)]
struct ParsedAtlas {
    texture_file: String,
    sprites: BTreeMap<String, AtlasSpriteContract>,
    compatibility_warnings: Vec<String>,
    images_content_start: usize,
    images_end_start: usize,
}

impl CountryVisualResourceContract {
    pub fn file_names(&self) -> Vec<String> {
        self.files.keys().cloned().collect()
    }
}

pub fn inspect_country_visual_resources(
    assets_root: &Path,
) -> Result<CountryVisualResourceContract, CommandError> {
    inspect_country_visual_resources_with_mode(assets_root, true)
}

pub fn inspect_country_visual_resources_for_checkpoint_restore(
    assets_root: &Path,
) -> Result<CountryVisualResourceContract, CommandError> {
    inspect_country_visual_resources_with_mode(assets_root, false)
}

fn inspect_country_visual_resources_with_mode(
    assets_root: &Path,
    decode_textures: bool,
) -> Result<CountryVisualResourceContract, CommandError> {
    let root = canonical_visual_root(assets_root)?;
    let standalone = discover_animation_sets(&root)?;
    let core_descriptors = discover_core_files(&root)?;
    let card_descriptors = discover_protocol_files(&root, &CARD_VISUAL_DESCRIPTORS, "卡牌视觉")?;
    let medal_descriptors = discover_protocol_files(&root, &MEDAL_VISUAL_DESCRIPTORS, "勋章视觉")?;
    let mut files = BTreeMap::new();
    let mut atlases = BTreeMap::new();
    let mut compatibility_warnings = Vec::new();
    let mut total_bytes = 0u64;

    let atlas_specs = CORE_ATLASES
        .iter()
        .chain((!card_descriptors.is_empty()).then_some(&CARD_ATLAS))
        .chain((!medal_descriptors.is_empty()).then_some(&MEDAL_ATLAS));
    for spec in atlas_specs {
        if spec.descriptor == "flag.xml" && !core_descriptors.contains("flag.xml") {
            continue;
        }
        let descriptor_bytes =
            read_visual_file(&root, spec.descriptor, MAX_DESCRIPTOR_BYTES, "Atlas 描述")?;
        let parsed = parse_atlas_descriptor(&descriptor_bytes, spec.descriptor)?;
        compatibility_warnings.extend(parsed.compatibility_warnings.iter().cloned());
        let texture_format =
            registered_atlas_texture_format(spec.descriptor, &parsed.texture_file)?;
        let texture_bytes =
            read_visual_file(&root, &parsed.texture_file, MAX_TEXTURE_BYTES, "Atlas 纹理")?;
        add_total_bytes(&mut total_bytes, descriptor_bytes.len(), spec.descriptor)?;
        add_total_bytes(&mut total_bytes, texture_bytes.len(), &parsed.texture_file)?;
        let (texture_width, texture_height) = inspect_texture(
            &texture_bytes,
            &parsed.texture_file,
            texture_format,
            decode_textures,
        )?;
        compatibility_warnings.extend(validate_sprite_geometry(
            spec.descriptor,
            parsed.sprites.values(),
            texture_width,
            texture_height,
        )?);
        insert_file_contract(&mut files, spec.descriptor, &descriptor_bytes)?;
        insert_file_contract(&mut files, &parsed.texture_file, &texture_bytes)?;
        atlases.insert(
            spec.descriptor.to_owned(),
            CountryVisualAtlasContract {
                descriptor_file: spec.descriptor.to_owned(),
                texture_file: parsed.texture_file,
                texture_width,
                texture_height,
                sprites: parsed.sprites,
            },
        );
    }

    for (stem, extensions) in &standalone {
        let descriptor_name = format!("{stem}.xml");
        let texture_name = format!("{stem}.png");
        let animation_name = format!("{stem}.bin");
        if extensions
            != &["bin".to_owned(), "png".to_owned(), "xml".to_owned()]
                .into_iter()
                .collect()
        {
            return Err(visual_error(format!(
                "独立兵种视觉资源 {stem} 必须同时包含 .xml、.png 与 .bin"
            )));
        }
        let descriptor_bytes = read_visual_file(
            &root,
            &descriptor_name,
            MAX_DESCRIPTOR_BYTES,
            "动画 Atlas 描述",
        )?;
        let texture_bytes = read_visual_file(&root, &texture_name, MAX_TEXTURE_BYTES, "动画纹理")?;
        let animation_bytes =
            read_visual_file(&root, &animation_name, MAX_ANIMATION_BYTES, "动画二进制")?;
        add_total_bytes(&mut total_bytes, descriptor_bytes.len(), &descriptor_name)?;
        add_total_bytes(&mut total_bytes, texture_bytes.len(), &texture_name)?;
        add_total_bytes(&mut total_bytes, animation_bytes.len(), &animation_name)?;
        let parsed = parse_atlas_descriptor(&descriptor_bytes, &descriptor_name)?;
        compatibility_warnings.extend(parsed.compatibility_warnings.iter().cloned());
        if parsed.texture_file != texture_name {
            return Err(visual_error(format!(
                "{descriptor_name} 引用纹理 {}，预期为 {texture_name}",
                parsed.texture_file
            )));
        }
        let (texture_width, texture_height) = inspect_texture(
            &texture_bytes,
            &texture_name,
            ImageFormat::Png,
            decode_textures,
        )?;
        compatibility_warnings.extend(validate_sprite_geometry(
            &descriptor_name,
            parsed.sprites.values(),
            texture_width,
            texture_height,
        )?);
        validate_animation_binary(&animation_bytes, &animation_name)?;
        insert_file_contract(&mut files, &descriptor_name, &descriptor_bytes)?;
        insert_file_contract(&mut files, &texture_name, &texture_bytes)?;
        insert_file_contract(&mut files, &animation_name, &animation_bytes)?;
        atlases.insert(
            descriptor_name.clone(),
            CountryVisualAtlasContract {
                descriptor_file: descriptor_name,
                texture_file: texture_name,
                texture_width,
                texture_height,
                sprites: parsed.sprites,
            },
        );
    }

    Ok(CountryVisualResourceContract {
        files,
        atlases,
        animation_sets: standalone,
        compatibility_warnings,
    })
}

pub fn country_visual_resources_present(assets_root: &Path) -> Result<bool, CommandError> {
    let root = canonical_visual_root(assets_root)?;
    let core_files = discover_core_files(&root)?;
    let animation_sets = discover_animation_sets(&root)?;
    if core_files.is_empty() && animation_sets.is_empty() {
        return Ok(false);
    }
    let missing = COUNTRY_VISUAL_CORE_DESCRIPTORS
            .iter()
            .filter(|file_name| **file_name != "flag.xml")
            .filter(|file_name| !core_files.contains(**file_name))
            .copied()
            .collect::<Vec<_>>()
            .join("、");
    if !missing.is_empty() {
        return Err(CommandError::new(
            "INCOMPLETE_COUNTRY_VISUALS",
            format!("国家视觉核心聚合不完整，缺少：{missing}"),
            false,
        ));
    }
    Ok(true)
}

fn registered_atlas_texture_format(
    descriptor_file: &str,
    texture_file: &str,
) -> Result<ImageFormat, CommandError> {
    let stem = descriptor_file
        .strip_suffix(".xml")
        .ok_or_else(|| visual_error("国家视觉 Atlas 描述文件扩展名无效"))?;
    if texture_file == format!("{stem}.png") {
        return Ok(ImageFormat::Png);
    }
    if texture_file == format!("{stem}.webp") {
        return Ok(ImageFormat::WebP);
    }
    Err(visual_error(format!(
        "{descriptor_file} 引用纹理 {texture_file}；仅支持同名 PNG 或 WebP"
    )))
}

fn registered_atlas_spec<'a>(
    descriptor_file: &str,
    atlas: &'a CountryVisualAtlasContract,
) -> Result<AtlasSpec<'a>, CommandError> {
    let registration = CORE_ATLASES
        .iter()
        .chain([&CARD_ATLAS, &MEDAL_ATLAS])
        .find(|spec| spec.descriptor == descriptor_file)
        .ok_or_else(|| visual_error("图片替换只允许写入已注册的国家、卡牌或勋章视觉 Atlas"))?;
    let format = registered_atlas_texture_format(registration.descriptor, &atlas.texture_file)?;
    Ok(AtlasSpec {
        descriptor: registration.descriptor,
        texture: &atlas.texture_file,
        format,
    })
}

pub fn read_country_visual_state_files(
    assets_root: &Path,
    contract: &CountryVisualResourceContract,
) -> Result<Vec<CountryVisualStateFile>, CommandError> {
    let actual = inspect_country_visual_resources(assets_root)?;
    if &actual != contract {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家视觉工作副本的文件库存、SHA-256 或 Atlas 合约已改变",
            false,
        ));
    }
    let root = canonical_visual_root(assets_root)?;
    contract
        .files
        .values()
        .map(|file| {
            let limit = file_limit(&file.file_name);
            Ok(CountryVisualStateFile {
                relative_path: file.file_name.clone(),
                bytes: read_visual_file(&root, &file.file_name, limit, "国家视觉资源")?,
            })
        })
        .collect()
}

pub fn read_country_visual_atlas_texture(
    assets_root: &Path,
    contract: &CountryVisualResourceContract,
    descriptor_file: &str,
) -> Result<Vec<u8>, CommandError> {
    let atlas = contract.atlases.get(descriptor_file).ok_or_else(|| {
        CommandError::new(
            "UNKNOWN_COUNTRY_VISUAL_ATLAS",
            "请求的国家视觉 Atlas 不在当前冻结库存中",
            false,
        )
        .field("descriptorFile")
    })?;
    let texture_file = contract
        .files
        .get(&atlas.texture_file)
        .ok_or_else(|| CommandError::internal("国家视觉 Atlas 的冻结纹理文件意外缺失"))?;
    let root = canonical_visual_root(assets_root)?;
    let bytes = read_visual_file(
        &root,
        &atlas.texture_file,
        file_limit(&atlas.texture_file),
        "国家视觉 Atlas 纹理",
    )?;
    if bytes.len() as u64 != texture_file.byte_len || sha256_hex(&bytes) != texture_file.sha256 {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            format!("{} 的长度或 SHA-256 与冻结库存不一致", atlas.texture_file),
            false,
        ));
    }
    Ok(bytes)
}

pub fn canonical_country_visual_project(
    assets_root: &Path,
    contract: &CountryVisualResourceContract,
) -> Result<CanonicalCountryVisualProject, CommandError> {
    let actual = inspect_country_visual_resources(assets_root)?;
    if &actual != contract {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家视觉投影前的磁盘库存、SHA-256 或 Atlas 合约已改变",
            false,
        ));
    }
    let root = canonical_visual_root(assets_root)?;
    let mut atlases = Vec::with_capacity(contract.atlases.len());
    for atlas in contract.atlases.values() {
        let source = frozen_atlas_texture_source(&root, contract, atlas, "国家视觉纹理")?;
        let texture = load_frozen_image(&source)?;
        let sprites = atlas
            .sprites
            .values()
            .map(|sprite| CanonicalCountryVisualSprite {
                name: sprite.name.clone(),
                x: sprite.x,
                y: sprite.y,
                width: sprite.width,
                height: sprite.height,
                reference_x: sprite.reference_x,
                reference_y: sprite.reference_y,
                pixel_sha256: if sprite_geometry_within_texture(
                    sprite,
                    texture.width(),
                    texture.height(),
                ) {
                    sha256_hex(&sprite_pixels(&texture, sprite))
                } else {
                    sha256_hex(&[])
                },
            })
            .collect();
        atlases.push(CanonicalCountryVisualAtlas {
            descriptor_file: atlas.descriptor_file.clone(),
            texture_file: atlas.texture_file.clone(),
            texture_width: atlas.texture_width,
            texture_height: atlas.texture_height,
            sprites,
        });
    }
    Ok(CanonicalCountryVisualProject { atlases })
}

pub fn render_country_visual_sprite_preview(
    assets_root: &Path,
    contract: &CountryVisualResourceContract,
    descriptor_file: &str,
    sprite_name: &str,
) -> Result<Vec<u8>, CommandError> {
    let atlas = contract
        .atlases
        .get(descriptor_file)
        .ok_or_else(|| visual_error("国家视觉预览 Atlas 不存在"))?;
    let sprite = atlas
        .sprites
        .get(sprite_name)
        .ok_or_else(|| visual_error("国家视觉预览 Sprite 不存在"))?;
    let root = canonical_visual_root(assets_root)?;
    let source = frozen_atlas_texture_source(&root, contract, atlas, "国家视觉纹理")?;
    render_frozen_image_region_preview(
        source,
        FrozenImagePreviewRegion {
            x: sprite.x,
            y: sprite.y,
            width: sprite.width,
            height: sprite.height,
        },
    )
}

pub fn render_card_visual_composition_preview(
    assets_root: &Path,
    contract: &CountryVisualResourceContract,
    descriptor_file: &str,
    sprite_name: &str,
    inner_sprite_name: &str,
    card_type: Option<&str>,
) -> Result<Vec<u8>, CommandError> {
    if descriptor_file != CARD_ATLAS.descriptor {
        return Err(visual_error("卡牌合成预览只允许读取 cardtex_hd.xml"));
    }
    let atlas = contract
        .atlases
        .get(descriptor_file)
        .ok_or_else(|| visual_error("卡牌合成预览 Atlas 不存在"))?;
    let sprite = atlas
        .sprites
        .get(sprite_name)
        .ok_or_else(|| visual_error("卡牌合成预览外框 Sprite 不存在"))?;
    let inner_sprite = atlas
        .sprites
        .get(inner_sprite_name)
        .ok_or_else(|| visual_error("卡牌合成预览内容 Sprite 不存在"))?;
    ensure_previewable_sprite(atlas, sprite, "卡牌合成预览外框 Sprite")?;
    ensure_previewable_sprite(atlas, inner_sprite, "卡牌合成预览内容 Sprite")?;
    let root = canonical_visual_root(assets_root)?;
    let source = frozen_atlas_texture_source(&root, contract, atlas, "卡牌视觉纹理")?;
    let texture = load_frozen_image(&source)?;
    let mut card = texture
        .view(sprite.x, sprite.y, sprite.width, sprite.height)
        .to_image();
    let inner = texture
        .view(
            inner_sprite.x,
            inner_sprite.y,
            inner_sprite.width,
            inner_sprite.height,
        )
        .to_image();
    let (inner_left, inner_top, width, height) =
        card_preview_inner_rect(inner.width(), inner.height(), card_type);
    let inner = image::imageops::resize(&inner, width, height, FilterType::Lanczos3);
    let face_left = -i64::from(sprite.reference_x);
    let face_top = 14 - i64::from(sprite.reference_y);
    image::imageops::overlay(
        &mut card,
        &inner,
        inner_left - face_left,
        inner_top - face_top,
    );

    encode_card_visual_preview(card)
}

pub fn render_complete_card_visual_preview(
    assets_root: &Path,
    contract: &CountryVisualResourceContract,
    descriptor_file: &str,
    sprite_name: &str,
    inner_sprite_name: Option<&str>,
    card_type: Option<&str>,
) -> Result<Vec<u8>, CommandError> {
    if descriptor_file != CARD_ATLAS.descriptor {
        return Err(visual_error("完整卡牌预览只允许读取 cardtex_hd.xml"));
    }
    let atlas = contract
        .atlases
        .get(descriptor_file)
        .ok_or_else(|| visual_error("完整卡牌预览 Atlas 不存在"))?;
    let face_sprite = atlas
        .sprites
        .get(sprite_name)
        .ok_or_else(|| visual_error("完整卡牌预览卡面 Sprite 不存在"))?;
    let common_sprite = atlas
        .sprites
        .get("card_common.png")
        .ok_or_else(|| visual_error("完整卡牌预览缺少 card_common.png"))?;
    let inner_sprite = inner_sprite_name
        .map(|name| {
            atlas
                .sprites
                .get(name)
                .ok_or_else(|| visual_error("完整卡牌预览内容 Sprite 不存在"))
        })
        .transpose()?;
    ensure_previewable_sprite(atlas, face_sprite, "完整卡牌预览卡面 Sprite")?;
    ensure_previewable_sprite(atlas, common_sprite, "完整卡牌预览公共底图 Sprite")?;
    if let Some(inner_sprite) = inner_sprite {
        ensure_previewable_sprite(atlas, inner_sprite, "完整卡牌预览内容 Sprite")?;
    }
    let root = canonical_visual_root(assets_root)?;
    let source = frozen_atlas_texture_source(&root, contract, atlas, "完整卡牌视觉纹理")?;
    let texture = load_frozen_image(&source)?;
    let common = texture
        .view(
            common_sprite.x,
            common_sprite.y,
            common_sprite.width,
            common_sprite.height,
        )
        .to_image();
    let face = texture
        .view(
            face_sprite.x,
            face_sprite.y,
            face_sprite.width,
            face_sprite.height,
        )
        .to_image();
    
    let common_left = -i64::from(common_sprite.reference_x);
    let common_top = -i64::from(common_sprite.reference_y);
    let face_left = -i64::from(face_sprite.reference_x);
    let face_top = 14 - i64::from(face_sprite.reference_y);
    let mut layers = vec![
        CardPreviewLayer {
            image: common,
            left: common_left,
            top: common_top,
        },
        CardPreviewLayer {
            image: face,
            left: face_left,
            top: face_top,
        },
    ];

    if let Some(card_id) = custom_card_runtime_id(sprite_name) {
        
        
        let background_name = format!("card_custom_title_bg_{card_id}.png");
        if let Some(sprite) = atlas.sprites.get(&background_name) {
            ensure_previewable_sprite(atlas, sprite, "完整卡牌预览标题背景 Sprite")?;
            let source = texture
                .view(sprite.x, sprite.y, sprite.width, sprite.height)
                .to_image();
            layers.push(CardPreviewLayer {
                image: image::imageops::resize(&source, 202, 36, FilterType::Lanczos3),
                left: 0,
                top: 14,
            });
        }
        let text_name = format!("card_custom_title_text_{card_id}.png");
        if let Some(sprite) = atlas.sprites.get(&text_name) {
            ensure_previewable_sprite(atlas, sprite, "完整卡牌预览标题文字 Sprite")?;
            let source = texture
                .view(sprite.x, sprite.y, sprite.width, sprite.height)
                .to_image();
            let width = sprite.width.saturating_sub(52).max(1);
            let height = sprite.height.saturating_sub(12).max(1);
            layers.push(CardPreviewLayer {
                image: image::imageops::resize(&source, width, height, FilterType::Lanczos3),
                left: 24,
                top: 14,
            });
        }
    }

    if let Some(inner_sprite) = inner_sprite {
        let source = texture
            .view(
                inner_sprite.x,
                inner_sprite.y,
                inner_sprite.width,
                inner_sprite.height,
            )
            .to_image();
        let (left, top, width, height) =
            card_preview_inner_rect(source.width(), source.height(), card_type);
        layers.push(CardPreviewLayer {
            image: image::imageops::resize(&source, width, height, FilterType::Lanczos3),
            left,
            top,
        });
    }

    compose_card_visual_preview(layers)
}

fn ensure_previewable_sprite(
    atlas: &CountryVisualAtlasContract,
    sprite: &AtlasSpriteContract,
    label: &str,
) -> Result<(), CommandError> {
    if sprite_geometry_within_texture(sprite, atlas.texture_width, atlas.texture_height) {
        return Ok(());
    }
    Err(visual_error(format!(
        "{label} 是原工程中的零尺寸或越界占位，不能安全读取像素；可通过替换图片将其修复为有效矩形"
    )))
}

struct CardPreviewLayer {
    image: RgbaImage,
    left: i64,
    top: i64,
}

fn compose_card_visual_preview(layers: Vec<CardPreviewLayer>) -> Result<Vec<u8>, CommandError> {
    let bounds: Option<(i64, i64, i64, i64)> =
        layers
            .iter()
            .try_fold(None, |bounds: Option<(i64, i64, i64, i64)>, layer| {
                let right = layer
                    .left
                    .checked_add(i64::from(layer.image.width()))
                    .ok_or_else(|| visual_error("完整卡牌预览横向边界溢出"))?;
                let bottom = layer
                    .top
                    .checked_add(i64::from(layer.image.height()))
                    .ok_or_else(|| visual_error("完整卡牌预览纵向边界溢出"))?;
                Ok::<_, CommandError>(Some(match bounds {
                    Some((min_x, min_y, max_x, max_y)) => (
                        min_x.min(layer.left),
                        min_y.min(layer.top),
                        max_x.max(right),
                        max_y.max(bottom),
                    ),
                    None => (layer.left, layer.top, right, bottom),
                }))
            })?;
    let (min_x, min_y, max_x, max_y) =
        bounds.ok_or_else(|| visual_error("完整卡牌预览没有可绘制图层"))?;
    let width = u32::try_from(max_x - min_x).map_err(|_| visual_error("完整卡牌预览宽度无效"))?;
    let height = u32::try_from(max_y - min_y).map_err(|_| visual_error("完整卡牌预览高度无效"))?;
    if width == 0 || height == 0 || width > 1024 || height > 1024 {
        return Err(visual_error("完整卡牌预览尺寸越出安全范围"));
    }
    let mut card = RgbaImage::new(width, height);
    for layer in layers {
        image::imageops::overlay(
            &mut card,
            &layer.image,
            layer.left - min_x,
            layer.top - min_y,
        );
    }
    encode_card_visual_preview(card)
}

fn custom_card_runtime_id(sprite_name: &str) -> Option<u8> {
    let stem = sprite_name
        .strip_prefix("card_custom_")?
        .strip_suffix(".png")?;
    stem.rsplit('_')
        .next()?
        .parse::<u8>()
        .ok()
        .filter(|id| *id <= 127)
}

fn encode_card_visual_preview(card: RgbaImage) -> Result<Vec<u8>, CommandError> {
    let preview = if card.width() <= 512 && card.height() <= 512 {
        card
    } else {
        let ratio = (512.0 / f64::from(card.width().max(card.height()))).min(1.0);
        let width = (f64::from(card.width()) * ratio).round().max(1.0) as u32;
        let height = (f64::from(card.height()) * ratio).round().max(1.0) as u32;
        image::imageops::resize(&card, width, height, FilterType::Lanczos3)
    };
    let mut output = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(preview)
        .write_to(&mut output, ImageFormat::Png)
        .map_err(|error| visual_error(format!("无法编码卡牌合成 PNG 预览：{error}")))?;
    let output = output.into_inner();
    if output.is_empty() || output.len() > 2 * 1024 * 1024 {
        return Err(visual_error("卡牌合成 PNG 预览为空或超过 2 MiB 安全上限"));
    }
    Ok(output)
}

fn frozen_atlas_texture_source<'a>(
    root: &'a Path,
    contract: &'a CountryVisualResourceContract,
    atlas: &'a CountryVisualAtlasContract,
    label: &'a str,
) -> Result<FrozenImagePreviewSource<'a>, CommandError> {
    let texture = contract
        .files
        .get(&atlas.texture_file)
        .ok_or_else(|| CommandError::internal("国家视觉 Atlas 的冻结纹理文件意外缺失"))?;
    Ok(FrozenImagePreviewSource {
        root,
        relative_path: &atlas.texture_file,
        expected_byte_length: texture.byte_len,
        expected_sha256: &texture.sha256,
        expected_width: atlas.texture_width,
        expected_height: atlas.texture_height,
        maximum_input_bytes: MAX_TEXTURE_BYTES,
        label,
    })
}

fn card_preview_inner_rect(
    inner_width: u32,
    inner_height: u32,
    card_type: Option<&str>,
) -> (i64, i64, u32, u32) {
    let expanded = matches!(
        card_type
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str(),
        "airforce" | "development" | "strategy"
    );
    let (tune_x, tune_width, tune_height) = if expanded {
        (-4.0, 52.0, 62.0)
    } else {
        (-2.0, 48.0, 46.0)
    };
    
    let logical_width = f64::from(inner_width) / 4.0 - 7.0 + tune_width;
    let logical_height = f64::from(inner_height) / 4.0 - 4.0 + tune_height;
    let left = ((9.5 + tune_x) * 2.0_f64).round() as i64;
    let top = ((25.0 - 4.0) * 2.0_f64).round() as i64;
    let width = (logical_width * 2.0).round().max(1.0) as u32;
    let height = (logical_height * 2.0).round().max(1.0) as u32;
    (left, top, width, height)
}

pub fn generate_country_visual_sprite_update(
    assets_root: &Path,
    contract: &CountryVisualResourceContract,
    mutation: &CountryVisualSpriteMutation,
) -> Result<GeneratedCountryVisualSpriteUpdate, CommandError> {
    validate_sprite_name(&mutation.sprite_name, &mutation.descriptor_file)?;
    if let Some(template) = &mutation.template_sprite_name {
        validate_sprite_name(template, &mutation.descriptor_file)?;
    }
    let registered = CORE_ATLASES
        .iter()
        .chain([&CARD_ATLAS, &MEDAL_ATLAS])
        .find(|spec| spec.descriptor == mutation.descriptor_file)
        .ok_or_else(|| visual_error("图片替换只允许写入已注册的国家、卡牌或勋章视觉 Atlas"))?;
    let actual = inspect_country_visual_resources(assets_root)?;
    if &actual != contract {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家视觉图片写入前的磁盘库存、SHA-256 或 Atlas 合约已改变",
            false,
        ));
    }
    let atlas = contract
        .atlases
        .get(registered.descriptor)
        .ok_or_else(|| visual_error("国家视觉图片目标 Atlas 不在冻结合约中"))?;
    let spec = registered_atlas_spec(registered.descriptor, atlas)?;
    let current = atlas.sprites.get(&mutation.sprite_name);
    let template = match current {
        Some(sprite) => sprite,
        None => {
            let template_name = mutation
                .template_sprite_name
                .as_deref()
                .ok_or_else(|| visual_error("新增国家视觉 Sprite 必须声明已存在的模板 Sprite"))?;
            atlas.sprites.get(template_name).ok_or_else(|| {
                visual_error(format!("目标 Atlas 不包含模板 Sprite {template_name}"))
            })?
        }
    };
    let transform_template =
        if mutation.source_transform == CountryVisualSourceTransform::CopyTemplate {
            let template_name = mutation
                .template_sprite_name
                .as_deref()
                .ok_or_else(|| visual_error("复制卡牌模板必须声明已存在的模板 Sprite"))?;
            atlas.sprites.get(template_name).ok_or_else(|| {
                visual_error(format!("目标 Atlas 不包含模板 Sprite {template_name}"))
            })?
        } else {
            template
        };
    let width = mutation.width.unwrap_or(template.width);
    let height = mutation.height.unwrap_or(template.height);
    validate_requested_sprite_geometry(width, height)?;
    let resize_existing = mutation.source_transform == CountryVisualSourceTransform::ResizeExisting;
    let (mut reference_x, reference_y) = if resize_existing {
        (
            match mutation.reference_x {
                Some(value) => value,
                None => scale_sprite_reference(template.reference_x, template.width, width)?,
            },
            match mutation.reference_y {
                Some(value) => value,
                None => scale_sprite_reference(template.reference_y, template.height, height)?,
            },
        )
    } else {
        (
            mutation.reference_x.unwrap_or(template.reference_x),
            mutation.reference_y.unwrap_or(template.reference_y),
        )
    };
    let replacement = if resize_existing {
        None
    } else {
        Some(load_replacement_image(&mutation.source_path)?)
    };
    let root = canonical_visual_root(assets_root)?;
    let texture_bytes = read_visual_file(
        &root,
        &atlas.texture_file,
        MAX_TEXTURE_BYTES,
        "国家视觉纹理",
    )?;
    let original = decode_texture_bytes(&texture_bytes, &atlas.texture_file)?;
    let source = match replacement {
        Some(source) => transform_replacement_source(
            source,
            width,
            height,
            mutation.source_transform,
            &original,
            transform_template,
        )?,
        None => resize_existing_sprite(&original, template, width, height)?,
    };
    if mutation.source_transform == CountryVisualSourceTransform::StretchCenteredReference {
        
        let (left, _, visible_width, _) = visible_image_rect(&source)?;
        reference_x = i32::try_from(u64::from(left) * 2 + u64::from(visible_width))
            .map(|doubled| (doubled + 1) / 2)
            .map_err(|_| visual_error("兵模可见范围超出锚点坐标范围"))?;
    }

    let overlapping_geometry = current.is_some_and(|target| {
        atlas.sprites.values().any(|candidate| {
            candidate.name != target.name && sprite_rectangles_overlap(candidate, target)
        })
    });
    let fixed_geometry = current.is_some_and(|target| {
        target.width == width
            && target.height == height
            && target.reference_x == reference_x
            && target.reference_y == reference_y
    });
    if let Some(target) = current.filter(|target| {
        !overlapping_geometry
            && fixed_geometry
            && sprite_geometry_within_texture(target, original.width(), original.height())
    }) {
        let before_pixels = sprite_pixels(&original, target);
        if before_pixels == source.as_raw().as_slice() {
            return Ok(GeneratedCountryVisualSpriteUpdate {
                state_files: Vec::new(),
                changed: false,
            });
        }
        let mut edited = original.clone();
        edited
            .copy_from(&source, target.x, target.y)
            .map_err(|error| visual_error(format!("无法写入目标 Sprite 像素：{error}")))?;
        verify_outside_target_unchanged(&original, &edited, target)?;
        verify_sprite_pixels(&edited, target, &source)?;
        let encoded = encode_texture_bytes(&edited, spec.format, spec.texture)?;
        let verified = decode_texture_bytes(&encoded, spec.texture)?;
        verify_outside_target_unchanged(&original, &verified, target)?;
        verify_sprite_pixels(&verified, target, &source)?;
        return Ok(GeneratedCountryVisualSpriteUpdate {
            state_files: vec![CountryVisualStateFile {
                relative_path: spec.texture.to_owned(),
                bytes: encoded,
            }],
            changed: true,
        });
    }

    rebuild_atlas_with_sprite(
        &root,
        contract,
        atlas,
        spec,
        mutation,
        source,
        width,
        height,
        reference_x,
        reference_y,
        original,
    )
}

pub fn generate_country_visual_sprite_removal(
    assets_root: &Path,
    contract: &CountryVisualResourceContract,
    removal: &CountryVisualSpriteRemoval,
) -> Result<GeneratedCountryVisualSpriteUpdate, CommandError> {
    validate_sprite_name(&removal.sprite_name, &removal.descriptor_file)?;
    let registered = CORE_ATLASES
        .iter()
        .chain([&CARD_ATLAS, &MEDAL_ATLAS])
        .find(|spec| spec.descriptor == removal.descriptor_file)
        .ok_or_else(|| visual_error("图片删除只允许修改已注册的国家、卡牌或勋章视觉 Atlas"))?;
    let actual = inspect_country_visual_resources(assets_root)?;
    if &actual != contract {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家视觉图片删除前的磁盘库存、SHA-256 或 Atlas 合约已改变",
            false,
        ));
    }
    let atlas = contract
        .atlases
        .get(registered.descriptor)
        .ok_or_else(|| visual_error("国家视觉图片目标 Atlas 不在冻结合约中"))?;
    let Some(target) = atlas.sprites.get(&removal.sprite_name) else {
        return Ok(GeneratedCountryVisualSpriteUpdate {
            state_files: Vec::new(),
            changed: false,
        });
    };
    if atlas.sprites.values().any(|candidate| {
        candidate.name != target.name && sprite_rectangles_overlap(candidate, target)
    }) {
        return Err(CommandError::new(
            "COUNTRY_VISUAL_REMOVE_BLOCKED",
            "目标 Sprite 与其他 Sprite 共用纹理区域，不能在不破坏其他资源的前提下删除",
            false,
        ));
    }

    let spec = registered_atlas_spec(registered.descriptor, atlas)?;
    let root = canonical_visual_root(assets_root)?;
    let texture_bytes = read_visual_file(
        &root,
        &atlas.texture_file,
        MAX_TEXTURE_BYTES,
        "国家视觉纹理",
    )?;
    let original = decode_texture_bytes(&texture_bytes, &atlas.texture_file)?;
    if !sprite_geometry_within_texture(target, original.width(), original.height()) {
        return Err(CommandError::new(
            "COUNTRY_VISUAL_REMOVE_BLOCKED",
            "目标 Sprite 是零尺寸或越界占位，无法安全清理其纹理区域",
            false,
        ));
    }

    let descriptor_bytes =
        read_visual_file(&root, spec.descriptor, MAX_DESCRIPTOR_BYTES, "Atlas 描述")?;
    let parsed = parse_atlas_descriptor(&descriptor_bytes, spec.descriptor)?;
    if parsed.texture_file != atlas.texture_file || parsed.sprites != atlas.sprites {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家视觉删除前的 XML 与冻结 Atlas 合约不一致",
            false,
        ));
    }
    let mut rewritten_sprites = atlas.sprites.clone();
    rewritten_sprites.remove(&removal.sprite_name);
    let rewritten_descriptor = rewrite_atlas_sprites(
        &descriptor_bytes,
        parsed.images_content_start,
        parsed.images_end_start,
        rewritten_sprites.values(),
    )?;
    let verified_descriptor = parse_atlas_descriptor(&rewritten_descriptor, spec.descriptor)?;
    if verified_descriptor.texture_file != atlas.texture_file
        || verified_descriptor.sprites != rewritten_sprites
    {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家视觉删除后的 XML 与声明式 Sprite 合约不一致",
            false,
        ));
    }

    let mut edited = original.clone();
    for y in target.y..target.y + target.height {
        for x in target.x..target.x + target.width {
            edited.put_pixel(x, y, Rgba([0, 0, 0, 0]));
        }
    }
    verify_outside_target_unchanged(&original, &edited, target)?;
    if sprite_pixels(&edited, target).iter().any(|channel| *channel != 0) {
        return Err(CommandError::internal("目标 Sprite 的纹理区域未完全清空"));
    }
    let encoded_texture = encode_texture_bytes(&edited, spec.format, spec.texture)?;
    let verified_texture = decode_texture_bytes(&encoded_texture, spec.texture)?;
    if verified_texture.dimensions() != original.dimensions() {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家视觉删除意外改变纹理尺寸",
            false,
        ));
    }
    verify_outside_target_unchanged(&original, &verified_texture, target)?;
    if sprite_pixels(&verified_texture, target)
        .iter()
        .any(|channel| *channel != 0)
    {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家视觉删除后的目标纹理区域不是透明像素",
            false,
        ));
    }
    verify_non_target_files_unchanged(&root, contract, spec)?;

    Ok(GeneratedCountryVisualSpriteUpdate {
        state_files: vec![
            CountryVisualStateFile {
                relative_path: spec.descriptor.to_owned(),
                bytes: rewritten_descriptor,
            },
            CountryVisualStateFile {
                relative_path: spec.texture.to_owned(),
                bytes: encoded_texture,
            },
        ],
        changed: true,
    })
}

pub fn encode_country_visual_aliases(
    assets_root: &Path,
    contract: &CountryVisualResourceContract,
    mutations: &[CountryVisualAliasMutation],
) -> Result<Vec<CountryVisualStateFile>, CommandError> {
    if mutations.is_empty() {
        return Ok(Vec::new());
    }
    let actual = inspect_country_visual_resources(assets_root)?;
    if &actual != contract {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家视觉别名写入前的文件库存、SHA-256 或 Atlas 合约已改变",
            false,
        ));
    }
    let root = canonical_visual_root(assets_root)?;
    let core_descriptors = CORE_ATLASES
        .iter()
        .map(|spec| spec.descriptor)
        .collect::<BTreeSet<_>>();
    let mut grouped = BTreeMap::<&str, Vec<&CountryVisualAliasMutation>>::new();
    let mut targets = BTreeSet::new();
    for mutation in mutations {
        if !core_descriptors.contains(mutation.descriptor_file.as_str()) {
            return Err(visual_error(format!(
                "视觉别名只允许写入四个核心 Atlas：{}",
                mutation.descriptor_file
            )));
        }
        validate_sprite_name(&mutation.source_sprite, &mutation.descriptor_file)?;
        validate_sprite_name(&mutation.target_sprite, &mutation.descriptor_file)?;
        if mutation.source_sprite == mutation.target_sprite {
            return Err(visual_error("视觉别名的来源与目标名称不能相同"));
        }
        if !targets.insert((
            mutation.descriptor_file.as_str(),
            mutation.target_sprite.as_str(),
        )) {
            return Err(visual_error(format!(
                "视觉别名目标重复：{} / {}",
                mutation.descriptor_file, mutation.target_sprite
            )));
        }
        let atlas = contract
            .atlases
            .get(&mutation.descriptor_file)
            .ok_or_else(|| visual_error("视觉别名目标 Atlas 不在冻结合约中"))?;
        if !atlas.sprites.contains_key(&mutation.source_sprite) {
            return Err(visual_error(format!(
                "{} 不包含视觉别名来源 {}",
                mutation.descriptor_file, mutation.source_sprite
            )));
        }
        if atlas.sprites.contains_key(&mutation.target_sprite) {
            return Err(visual_error(format!(
                "{} 已包含视觉别名目标 {}",
                mutation.descriptor_file, mutation.target_sprite
            )));
        }
        grouped
            .entry(mutation.descriptor_file.as_str())
            .or_default()
            .push(mutation);
    }

    grouped
        .into_iter()
        .map(|(descriptor_file, mut descriptor_mutations)| {
            descriptor_mutations
                .sort_by(|left, right| left.target_sprite.cmp(&right.target_sprite));
            let bytes =
                read_visual_file(&root, descriptor_file, MAX_DESCRIPTOR_BYTES, "Atlas 描述")?;
            let parsed = parse_atlas_descriptor(&bytes, descriptor_file)?;
            let atlas = contract
                .atlases
                .get(descriptor_file)
                .expect("已验证的核心 Atlas 必须存在于冻结合约");
            if parsed.texture_file != atlas.texture_file || parsed.sprites != atlas.sprites {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    format!("{descriptor_file} 的磁盘内容与冻结 Atlas 合约不一致"),
                    false,
                ));
            }
            let rewritten = insert_alias_sprites(
                &bytes,
                parsed.images_end_start,
                atlas,
                &descriptor_mutations,
            )?;
            let after = parse_atlas_descriptor(&rewritten, descriptor_file)?;
            verify_alias_result(atlas, &after, &descriptor_mutations, descriptor_file)?;
            Ok(CountryVisualStateFile {
                relative_path: descriptor_file.to_owned(),
                bytes: rewritten,
            })
        })
        .collect()
}

pub fn encode_country_visual_animation_clones(
    assets_root: &Path,
    contract: &CountryVisualResourceContract,
    mutations: &[CountryVisualAnimationCloneMutation],
) -> Result<Vec<CountryVisualStateFile>, CommandError> {
    if mutations.is_empty() {
        return Ok(Vec::new());
    }
    let actual = inspect_country_visual_resources(assets_root)?;
    if &actual != contract {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家动画克隆前的文件库存、SHA-256 或 Atlas 合约已改变",
            false,
        ));
    }
    let root = canonical_visual_root(assets_root)?;
    let expected_extensions = ["bin".to_owned(), "png".to_owned(), "xml".to_owned()]
        .into_iter()
        .collect::<BTreeSet<_>>();
    let existing_names = contract
        .files
        .keys()
        .map(|name| name.to_lowercase())
        .collect::<BTreeSet<_>>();
    let mut targets = BTreeSet::new();
    let mut ordered = mutations.iter().collect::<Vec<_>>();
    ordered.sort_by(|left, right| left.target_stem.cmp(&right.target_stem));
    let mut state_files = Vec::with_capacity(ordered.len().saturating_mul(3));

    for mutation in ordered {
        validate_animation_clone_stem(&mutation.source_stem, "sourceStem")?;
        validate_animation_clone_stem(&mutation.target_stem, "targetStem")?;
        if mutation.source_stem == mutation.target_stem {
            return Err(visual_error("国家动画克隆的来源与目标不能相同"));
        }
        if animation_kind(&mutation.source_stem) != animation_kind(&mutation.target_stem) {
            return Err(visual_error(
                "国家动画克隆必须保留兵种前缀，只允许更换国家资源键",
            ));
        }
        if contract.animation_sets.get(&mutation.source_stem) != Some(&expected_extensions) {
            return Err(visual_error(format!(
                "国家动画克隆来源不完整或不存在：{}",
                mutation.source_stem
            )));
        }
        if contract.animation_sets.contains_key(&mutation.target_stem)
            || !targets.insert(mutation.target_stem.to_lowercase())
        {
            return Err(visual_error(format!(
                "国家动画克隆目标已存在或重复：{}",
                mutation.target_stem
            )));
        }
        for extension in ["bin", "png", "xml"] {
            let target_name = format!("{}.{}", mutation.target_stem, extension);
            if existing_names.contains(&target_name.to_lowercase()) {
                return Err(visual_error(format!(
                    "国家动画克隆目标文件已存在：{target_name}"
                )));
            }
        }

        let source_descriptor = format!("{}.xml", mutation.source_stem);
        let source_texture = format!("{}.png", mutation.source_stem);
        let target_descriptor = format!("{}.xml", mutation.target_stem);
        let target_texture = format!("{}.png", mutation.target_stem);
        let descriptor_bytes = read_visual_file(
            &root,
            &source_descriptor,
            MAX_DESCRIPTOR_BYTES,
            "动画 Atlas 描述",
        )?;
        let source_atlas = parse_atlas_descriptor(&descriptor_bytes, &source_descriptor)?;
        if source_atlas.texture_file != source_texture {
            return Err(visual_error(format!(
                "{source_descriptor} 的纹理引用与来源动画身份不一致"
            )));
        }
        let rewritten = rewrite_animation_texture_reference(
            &descriptor_bytes,
            &source_descriptor,
            &source_texture,
            &target_texture,
        )?;
        let target_atlas = parse_atlas_descriptor(&rewritten, &target_descriptor)?;
        if target_atlas.texture_file != target_texture
            || target_atlas.sprites != source_atlas.sprites
        {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                format!("{target_descriptor} 的克隆结果改变了非纹理引用语义"),
                false,
            ));
        }

        state_files.push(CountryVisualStateFile {
            relative_path: target_descriptor,
            bytes: rewritten,
        });
        for extension in ["png", "bin"] {
            let source_name = format!("{}.{}", mutation.source_stem, extension);
            state_files.push(CountryVisualStateFile {
                relative_path: format!("{}.{}", mutation.target_stem, extension),
                bytes: read_visual_file(
                    &root,
                    &source_name,
                    file_limit(&source_name),
                    "独立兵种视觉资源",
                )?,
            });
        }
    }
    Ok(state_files)
}

fn validate_animation_clone_stem(stem: &str, field: &str) -> Result<(), CommandError> {
    let file_name = format!("{stem}.xml");
    match parse_animation_file_name(&file_name)? {
        Some((parsed, extension)) if parsed == stem && extension == "xml" => Ok(()),
        _ => Err(visual_error(format!(
            "国家动画克隆的 {field} 不是受支持的独立兵种视觉身份：{stem}"
        ))),
    }
}

fn animation_kind(stem: &str) -> &str {
    stem.split_once('_').map_or(stem, |(kind, _)| kind)
}

fn rewrite_animation_texture_reference(
    bytes: &[u8],
    file_name: &str,
    source_texture: &str,
    target_texture: &str,
) -> Result<Vec<u8>, CommandError> {
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(false);
    let mut texture_range = None;
    loop {
        let start = reader.buffer_position() as usize;
        let event = reader
            .read_event()
            .map_err(|error| visual_error(format!("{file_name} XML 无法解析：{error}")))?;
        match event {
            Event::Empty(element) if element.name().as_ref() == b"Texture" => {
                let attributes = atlas_attributes(&reader, &element, file_name)?;
                ensure_exact_attributes(&attributes, &["name"], file_name, "Texture")?;
                if attributes.get("name").map(String::as_str) != Some(source_texture) {
                    return Err(visual_error(format!(
                        "{file_name} 的 Texture@name 与冻结来源不一致"
                    )));
                }
                texture_range = Some((start, reader.buffer_position() as usize));
                break;
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let (start, end) = texture_range
        .ok_or_else(|| visual_error(format!("{file_name} 缺少可重写的 Texture 节点")))?;
    if start > end || end > bytes.len() {
        return Err(CommandError::internal("动画纹理引用位置越出 XML 文档"));
    }
    let mut element = BytesStart::new("Texture");
    element.push_attribute(("name", target_texture));
    let mut writer = Writer::new(Vec::new());
    writer
        .write_event(Event::Empty(element))
        .map_err(|error| visual_error(format!("无法编码动画纹理引用：{error}")))?;
    let replacement = writer.into_inner();
    let mut rewritten = Vec::with_capacity(
        bytes
            .len()
            .saturating_sub(end.saturating_sub(start))
            .saturating_add(replacement.len()),
    );
    rewritten.extend_from_slice(&bytes[..start]);
    rewritten.extend_from_slice(&replacement);
    rewritten.extend_from_slice(&bytes[end..]);
    Ok(rewritten)
}


mod discovery;
mod files;
mod repack;

use discovery::*;
use files::*;
use repack::*;

#[cfg(test)]
#[test]
fn legacy_hd_country_visuals_preserve_missing_standard_flag_slot() {
    let root = tempfile::tempdir().unwrap();
    let image = DynamicImage::ImageRgba8(RgbaImage::from_pixel(2, 2, Rgba([10, 20, 30, 255])));
    let mut encoded = Cursor::new(Vec::new());
    image.write_to(&mut encoded, ImageFormat::Png).unwrap();
    for stem in ["army_hd", "flag_hd", "selcountry_hd"] {
        fs::write(root.path().join(format!("{stem}.png")), encoded.get_ref()).unwrap();
        fs::write(root.path().join(format!("{stem}.xml")), format!(
            "<Texture name=\"{stem}.png\"/><Images><Image name=\"sample.png\" x=\"0\" y=\"0\" w=\"2\" h=\"2\" refx=\"0\" refy=\"0\"/></Images>"
        )).unwrap();
    }
    assert!(country_visual_resources_present(root.path()).unwrap());
    let contract = inspect_country_visual_resources(root.path()).unwrap();
    assert_eq!(contract.atlases.len(), 3);
    assert!(!contract.files.contains_key("flag.xml"));
    assert!(!root.path().join("flag.xml").exists());
    assert_eq!(inspect_country_visual_resources_for_checkpoint_restore(root.path()).unwrap(), contract);
    fs::write(root.path().join("flag.xml"), b"invalid XML").unwrap();
    assert!(inspect_country_visual_resources(root.path()).is_err());
}
