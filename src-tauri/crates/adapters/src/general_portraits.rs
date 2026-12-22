use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};

use domain::{
    CanonicalGeneralPortrait, CanonicalGeneralPortraitConfigFile, CanonicalGeneralPortraitProject,
    CommandError, GeneralPortraitAssetScale,
};
use image::{
    codecs::webp::WebPEncoder, imageops::FilterType, DynamicImage, ExtendedColorType, ImageEncoder,
    ImageFormat, ImageReader, RgbaImage,
};
use quick_xml::{
    events::{BytesStart, Event},
    Reader, Writer, XmlVersion,
};
use sha2::{Digest, Sha256};

use crate::managed_image_preview::{render_frozen_image_preview, FrozenImagePreviewSource};

pub const GENERAL_PORTRAITS_CONFIG_FILE: &str = "generalphotos.xml";
pub const NEW_GENERAL_PORTRAIT_WIDTH: u32 = 250;
pub const NEW_GENERAL_PORTRAIT_HEIGHT: u32 = 260;

const MAX_CONFIG_BYTES: u64 = 4 * 1024 * 1024;
const MAX_PORTRAIT_BYTES: u64 = 32 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 512 * 1024 * 1024;
const MAX_SOURCE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_PORTRAITS: usize = 1024;
const MAX_XML_EVENTS: usize = 16_384;
const MAX_DIMENSION: u32 = 16_384;
const MAX_PIXELS: u64 = 100_000_000;
const MAX_COLLISION_DIRECTORY_ENTRIES: usize = 131_072;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneralPortraitFileContract {
    pub relative_path: String,
    pub byte_length: u64,
    pub sha256: String,
    pub pixel_width: Option<u32>,
    pub pixel_height: Option<u32>,
}
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GeneralPortraitResourceContract {
    pub files: BTreeMap<String, GeneralPortraitFileContract>,
}

impl GeneralPortraitResourceContract {
    pub fn file_names(&self) -> Vec<String> {
        self.files.keys().cloned().collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneralPortraitInspection {
    pub contract: GeneralPortraitResourceContract,
    pub project: CanonicalGeneralPortraitProject,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneralPortraitStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedGeneralPortraitUpdate {
    pub state_file: GeneralPortraitStateFile,
    pub changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedGeneralPortraitAddition {
    pub state_files: Vec<GeneralPortraitStateFile>,
    pub name: String,
    pub logical_file_name: String,
}

#[derive(Debug, Clone)]
struct PortraitDefinition {
    name: String,
    logical_file_name: String,
    logical_width: String,
    logical_height: String,
    reference_x: String,
}

#[derive(Debug, Clone)]
struct ResolvedPortrait {
    relative_path: String,
    scale: GeneralPortraitAssetScale,
    bytes: Vec<u8>,
    pixel_width: u32,
    pixel_height: u32,
}

pub fn inspect_general_portraits(root: &Path) -> Result<GeneralPortraitInspection, CommandError> {
    inspect_general_portraits_with_mode(root, true)
}

pub fn general_portrait_reference_file_names(root: &Path, names: &BTreeSet<&str>) -> Result<BTreeSet<String>, CommandError> {
    let mut files = BTreeSet::new();
    if names.is_empty() { return Ok(files); }
    let bytes = read_optional_regular_file(&root.join(GENERAL_PORTRAITS_CONFIG_FILE), MAX_CONFIG_BYTES, GENERAL_PORTRAITS_CONFIG_FILE)?
        .ok_or_else(|| invalid("回合详情引用了指挥官头像，但 generalphotos.xml 不存在"))?;
    let definitions = parse_general_photos(&bytes)?;
    files.insert(GENERAL_PORTRAITS_CONFIG_FILE.into());
    for name in names {
        let definition = definitions.iter().find(|entry| entry.name == *name)
            .ok_or_else(|| invalid(format!("回合详情引用的指挥官头像 {name} 不存在，请重新选择已有头像")))?;
        files.insert(definition.logical_file_name.clone());
        files.insert(high_resolution_name(&definition.logical_file_name));
    }
    Ok(files)
}

pub(crate) fn validate_general_portrait_references(root: &Path, names: &std::collections::BTreeSet<&str>) -> Result<(), CommandError> {
    if names.is_empty() { return Ok(()); }
    let bytes = read_optional_regular_file(&root.join(GENERAL_PORTRAITS_CONFIG_FILE), MAX_CONFIG_BYTES, GENERAL_PORTRAITS_CONFIG_FILE)?
        .ok_or_else(|| invalid("回合详情引用了指挥官头像，但 generalphotos.xml 不存在"))?;
    let definitions = parse_general_photos(&bytes)?;
    for name in names {
        let definition = definitions.iter().find(|entry| entry.name == *name)
            .ok_or_else(|| invalid(format!("回合详情引用的指挥官头像 {name} 不存在，请重新选择已有头像")))?;
        if resolve_portrait(root, &definition.logical_file_name, false)?.is_none() {
            return Err(invalid(format!("回合详情引用的指挥官头像 {name} 缺少图片，原设置已保留")));
        }
    }
    Ok(())
}

pub fn inspect_general_portraits_for_checkpoint_restore(
    root: &Path,
) -> Result<GeneralPortraitInspection, CommandError> {
    inspect_general_portraits_with_mode(root, false)
}

fn inspect_general_portraits_with_mode(
    root: &Path,
    decode_portraits: bool,
) -> Result<GeneralPortraitInspection, CommandError> {
    let root = canonical_directory(root, "将领立绘根目录")?;
    let config_path = root.join(GENERAL_PORTRAITS_CONFIG_FILE);
    let config_bytes = match read_optional_regular_file(
        &config_path,
        MAX_CONFIG_BYTES,
        GENERAL_PORTRAITS_CONFIG_FILE,
    )? {
        Some(bytes) => bytes,
        None => {
            return Ok(GeneralPortraitInspection {
                contract: GeneralPortraitResourceContract::default(),
                project: CanonicalGeneralPortraitProject {
                    initialized: false,
                    complete: false,
                    config_file: None,
                    portraits: Vec::new(),
                    missing_assets: Vec::new(),
                },
            });
        }
    };
    let definitions = parse_general_photos(&config_bytes)?;
    let mut contract = GeneralPortraitResourceContract::default();
    contract.files.insert(
        GENERAL_PORTRAITS_CONFIG_FILE.into(),
        file_contract(GENERAL_PORTRAITS_CONFIG_FILE, &config_bytes, None),
    );

    let mut portraits = Vec::with_capacity(definitions.len());
    let mut missing_assets = Vec::new();
    let mut owned_paths = BTreeSet::new();
    let mut total_bytes = config_bytes.len() as u64;
    for definition in definitions {
        let resolved = resolve_portrait(
            &root,
            &definition.logical_file_name,
            decode_portraits,
        )?;
        let portrait = if let Some(resolved) = resolved {
            if !owned_paths.insert(resolved.relative_path.to_ascii_lowercase()) {
                return Err(invalid(format!(
                    "多个将领立绘配置解析到同一个物理文件 {}",
                    resolved.relative_path
                )));
            }
            total_bytes = total_bytes
                .checked_add(resolved.bytes.len() as u64)
                .ok_or_else(|| invalid("将领立绘总大小溢出"))?;
            if total_bytes > MAX_TOTAL_BYTES {
                return Err(invalid("将领立绘聚合总大小超过 512 MiB 安全上限"));
            }
            contract.files.insert(
                resolved.relative_path.clone(),
                file_contract(
                    &resolved.relative_path,
                    &resolved.bytes,
                    Some((resolved.pixel_width, resolved.pixel_height)),
                ),
            );
            CanonicalGeneralPortrait {
                name: definition.name,
                logical_file_name: definition.logical_file_name,
                logical_width: definition.logical_width,
                logical_height: definition.logical_height,
                reference_x: definition.reference_x,
                resolved_file_name: Some(resolved.relative_path),
                asset_scale: Some(resolved.scale),
                pixel_width: Some(resolved.pixel_width),
                pixel_height: Some(resolved.pixel_height),
                byte_length: Some(resolved.bytes.len() as u64),
                sha256: Some(sha256_hex(&resolved.bytes)),
            }
        } else {
            missing_assets.push(definition.logical_file_name.clone());
            CanonicalGeneralPortrait {
                name: definition.name,
                logical_file_name: definition.logical_file_name,
                logical_width: definition.logical_width,
                logical_height: definition.logical_height,
                reference_x: definition.reference_x,
                resolved_file_name: None,
                asset_scale: None,
                pixel_width: None,
                pixel_height: None,
                byte_length: None,
                sha256: None,
            }
        };
        portraits.push(portrait);
    }
    let complete = missing_assets.is_empty();
    Ok(GeneralPortraitInspection {
        contract,
        project: CanonicalGeneralPortraitProject {
            initialized: true,
            complete,
            config_file: Some(CanonicalGeneralPortraitConfigFile {
                path: GENERAL_PORTRAITS_CONFIG_FILE.into(),
                byte_length: config_bytes.len() as u64,
                sha256: sha256_hex(&config_bytes),
            }),
            portraits,
            missing_assets,
        },
    })
}

pub fn general_portrait_inspection_fingerprint(inspection: &GeneralPortraitInspection) -> String {
    let mut digest = Sha256::new();
    digest.update(b"general-portraits-source/v1\0");
    for (path, file) in &inspection.contract.files {
        update_fingerprint_field(&mut digest, path.as_bytes());
        update_fingerprint_field(&mut digest, file.relative_path.as_bytes());
        digest.update(file.byte_length.to_be_bytes());
        update_fingerprint_field(&mut digest, file.sha256.as_bytes());
        update_fingerprint_dimension(&mut digest, file.pixel_width);
        update_fingerprint_dimension(&mut digest, file.pixel_height);
    }
    digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn update_fingerprint_field(digest: &mut Sha256, value: &[u8]) {
    digest.update((value.len() as u64).to_be_bytes());
    digest.update(value);
}

fn update_fingerprint_dimension(digest: &mut Sha256, value: Option<u32>) {
    match value {
        Some(value) => {
            digest.update([1]);
            digest.update(value.to_be_bytes());
        }
        None => digest.update([0]),
    }
}

pub fn read_general_portrait_state_files(
    root: &Path,
    inspection: &GeneralPortraitInspection,
) -> Result<Vec<GeneralPortraitStateFile>, CommandError> {
    let actual = inspect_general_portraits(root)?;
    if &actual != inspection {
        return Err(working_copy_error(
            "将领立绘工作副本的文件库存、像素身份或配置合同已改变",
        ));
    }
    let root = canonical_directory(root, "将领立绘工作副本")?;
    inspection
        .contract
        .files
        .values()
        .map(|contract| {
            let bytes = read_required_regular_file(
                &root.join(&contract.relative_path),
                if contract.relative_path == GENERAL_PORTRAITS_CONFIG_FILE {
                    MAX_CONFIG_BYTES
                } else {
                    MAX_PORTRAIT_BYTES
                },
                &contract.relative_path,
            )?;
            verify_file_contract(contract, &bytes)?;
            Ok(GeneralPortraitStateFile {
                relative_path: contract.relative_path.clone(),
                bytes,
            })
        })
        .collect()
}

pub fn generate_general_portrait_update(
    root: &Path,
    inspection: &GeneralPortraitInspection,
    name: &str,
    source_path: &Path,
) -> Result<GeneratedGeneralPortraitUpdate, CommandError> {
    let actual = inspect_general_portraits(root)?;
    if &actual != inspection {
        return Err(working_copy_error("生成将领立绘前工作副本已偏离冻结合同"));
    }
    if !inspection.project.complete {
        return Err(edit_blocked("将领立绘库存不完整，不能替换单个图片"));
    }
    validate_name(name)?;
    let portrait = inspection
        .project
        .portraits
        .iter()
        .find(|portrait| portrait.name == name)
        .ok_or_else(|| edit_blocked(format!("未找到将领立绘身份 {name}")))?;
    let relative_path = portrait
        .resolved_file_name
        .as_deref()
        .ok_or_else(|| edit_blocked(format!("将领 {name} 没有可替换的物理图片")))?;
    let target_width = portrait
        .pixel_width
        .ok_or_else(|| edit_blocked(format!("将领 {name} 缺少物理图片宽度")))?;
    let target_height = portrait
        .pixel_height
        .ok_or_else(|| edit_blocked(format!("将领 {name} 缺少物理图片高度")))?;
    let source = read_external_image(source_path)?;
    let visible = visible_bounds(&source)
        .ok_or_else(|| invalid_source("待导入将领立绘没有 alpha 大于 8 的可见像素"))?;
    let cropped =
        image::imageops::crop_imm(&source, visible.0, visible.1, visible.2, visible.3).to_image();
    let resized = DynamicImage::ImageRgba8(cropped)
        .resize_exact(target_width, target_height, FilterType::Lanczos3)
        .to_rgba8();
    let bytes = if relative_path.to_ascii_lowercase().ends_with(".png") {
        let mut output = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(resized).write_to(&mut output, ImageFormat::Png)
            .map_err(|error| invalid_source(format!("无法编码将领立绘 PNG：{error}")))?;
        output.into_inner()
    } else {
        encode_lossless_webp(&resized)?
    };
    validate_webp(&bytes, relative_path, Some((target_width, target_height)))?;
    let current = fs::read(root.join(relative_path))
        .map_err(|error| invalid(format!("无法读取当前将领立绘 {relative_path}：{error}")))?;
    Ok(GeneratedGeneralPortraitUpdate {
        changed: current != bytes,
        state_file: GeneralPortraitStateFile {
            relative_path: relative_path.into(),
            bytes,
        },
    })
}

pub fn generate_general_portrait_identity_rename(
    root: &Path,
    inspection: &GeneralPortraitInspection,
    current_name: &str,
    new_name: &str,
) -> Result<GeneratedGeneralPortraitUpdate, CommandError> {
    let actual = inspect_general_portraits(root)?;
    if &actual != inspection {
        return Err(working_copy_error(
            "重命名将领立绘身份前工作副本已偏离冻结合同",
        ));
    }
    if !inspection.project.initialized || !inspection.project.complete {
        return Err(edit_blocked(
            "只有库存完整的 generalphotos.xml 才能重命名将领身份",
        ));
    }
    validate_name(current_name)?;
    validate_new_name(new_name)?;
    let target = inspection
        .project
        .portraits
        .iter()
        .find(|portrait| portrait.name == current_name)
        .ok_or_else(|| edit_blocked(format!("未找到将领立绘身份 {current_name}")))?;
    if inspection.project.portraits.iter().any(|portrait| {
        portrait.name != current_name && portrait.name.eq_ignore_ascii_case(new_name)
    }) {
        return Err(CommandError::new(
            "COMMANDER_IDENTITY_CONFLICT",
            format!("将领立绘身份 {new_name} 已存在"),
            false,
        )
        .field("newName"));
    }
    let contract = inspection
        .contract
        .files
        .get(GENERAL_PORTRAITS_CONFIG_FILE)
        .ok_or_else(|| working_copy_error("generalphotos.xml 合同缺失"))?;
    let bytes = read_required_regular_file(
        &root.join(GENERAL_PORTRAITS_CONFIG_FILE),
        MAX_CONFIG_BYTES,
        GENERAL_PORTRAITS_CONFIG_FILE,
    )?;
    verify_file_contract(contract, &bytes)?;
    if current_name == new_name {
        return Ok(GeneratedGeneralPortraitUpdate {
            state_file: GeneralPortraitStateFile {
                relative_path: GENERAL_PORTRAITS_CONFIG_FILE.into(),
                bytes,
            },
            changed: false,
        });
    }
    let rewritten = rewrite_general_name(&bytes, current_name, new_name)?;
    let before = parse_general_photos(&bytes)?;
    let after = parse_general_photos(&rewritten)?;
    if before.len() != after.len() {
        return Err(working_copy_error(
            "将领立绘身份重命名改变了定义数量",
        ));
    }
    let mut changed = 0usize;
    for (left, right) in before.iter().zip(&after) {
        if left.name == current_name {
            let mut expected = left.clone();
            expected.name = new_name.into();
            if right.name != expected.name
                || right.logical_file_name != expected.logical_file_name
                || right.logical_width != expected.logical_width
                || right.logical_height != expected.logical_height
                || right.reference_x != expected.reference_x
            {
                return Err(working_copy_error(
                    "将领立绘身份重命名后的目标定义不一致",
                ));
            }
            changed = changed.saturating_add(1);
        } else if left.name != right.name
            || left.logical_file_name != right.logical_file_name
            || left.logical_width != right.logical_width
            || left.logical_height != right.logical_height
            || left.reference_x != right.reference_x
        {
            return Err(working_copy_error(
                "将领立绘身份重命名改变了非目标定义",
            ));
        }
    }
    if changed != 1 || target.name != current_name {
        return Err(working_copy_error(
            "将领立绘身份重命名后的目标数量不为 1",
        ));
    }
    Ok(GeneratedGeneralPortraitUpdate {
        state_file: GeneralPortraitStateFile {
            relative_path: GENERAL_PORTRAITS_CONFIG_FILE.into(),
            bytes: rewritten,
        },
        changed: true,
    })
}

pub fn generate_general_portrait_addition(
    root: &Path,
    inspection: &GeneralPortraitInspection,
    name: &str,
    source_path: &Path,
    collision_roots: &[&Path],
) -> Result<GeneratedGeneralPortraitAddition, CommandError> {
    let actual = inspect_general_portraits(root)?;
    if &actual != inspection {
        return Err(working_copy_error("新增将领立绘前工作副本已偏离冻结合同"));
    }
    if !inspection.project.initialized || !inspection.project.complete {
        return Err(edit_blocked(
            "只有已存在且库存完整的 generalphotos.xml 才能新增将领身份",
        ));
    }
    if inspection.project.portraits.len() >= MAX_PORTRAITS {
        return Err(edit_blocked(
            "generalphotos.xml 已达到 1024 个将领的安全上限",
        ));
    }
    validate_new_name(name)?;
    if inspection
        .project
        .portraits
        .iter()
        .any(|portrait| portrait.name.to_lowercase() == name.to_lowercase())
    {
        return Err(CommandError::new(
            "GENERAL_PORTRAIT_NAME_CONFLICT",
            format!("将领名称 {name} 已存在"),
            false,
        )
        .field("name"));
    }

    let source = read_external_image(source_path)?;
    let normalized = normalize_new_general_portrait(&source)?;
    let width = NEW_GENERAL_PORTRAIT_WIDTH;
    let height = NEW_GENERAL_PORTRAIT_HEIGHT;
    let image_bytes = encode_lossless_webp(&normalized)?;
    let logical_file_name = custom_portrait_file_name(root, inspection, name, collision_roots)?;
    validate_webp(&image_bytes, &logical_file_name, Some((width, height)))?;

    let config_contract = inspection
        .contract
        .files
        .get(GENERAL_PORTRAITS_CONFIG_FILE)
        .ok_or_else(|| working_copy_error("新增将领立绘时 generalphotos.xml 合同缺失"))?;
    let config_bytes = read_required_regular_file(
        &root.join(GENERAL_PORTRAITS_CONFIG_FILE),
        MAX_CONFIG_BYTES,
        GENERAL_PORTRAITS_CONFIG_FILE,
    )?;
    verify_file_contract(config_contract, &config_bytes)?;
    let definition = PortraitDefinition {
        name: name.into(),
        logical_file_name: logical_file_name.clone(),
        logical_width: width.to_string(),
        logical_height: height.to_string(),
        reference_x: (width / 2).to_string(),
    };
    let next_config = append_definition(&config_bytes, &definition)?;
    if next_config.len() as u64 > MAX_CONFIG_BYTES {
        return Err(edit_blocked(
            "新增将领后 generalphotos.xml 超过 4 MiB 安全上限",
        ));
    }
    let next_total = inspection
        .contract
        .files
        .values()
        .try_fold(0u64, |total, file| total.checked_add(file.byte_length))
        .and_then(|total| total.checked_sub(config_bytes.len() as u64))
        .and_then(|total| total.checked_add(next_config.len() as u64))
        .and_then(|total| total.checked_add(image_bytes.len() as u64))
        .ok_or_else(|| edit_blocked("新增将领立绘后资源总大小溢出"))?;
    if next_total > MAX_TOTAL_BYTES {
        return Err(edit_blocked(
            "新增将领立绘后聚合总大小超过 512 MiB 安全上限",
        ));
    }

    Ok(GeneratedGeneralPortraitAddition {
        state_files: vec![
            GeneralPortraitStateFile {
                relative_path: GENERAL_PORTRAITS_CONFIG_FILE.into(),
                bytes: next_config,
            },
            GeneralPortraitStateFile {
                relative_path: logical_file_name.clone(),
                bytes: image_bytes,
            },
        ],
        name: name.into(),
        logical_file_name,
    })
}

pub fn render_general_portrait_preview(
    root: &Path,
    inspection: &GeneralPortraitInspection,
    name: &str,
) -> Result<Vec<u8>, CommandError> {
    let portrait = inspection
        .project
        .portraits
        .iter()
        .find(|portrait| portrait.name == name)
        .ok_or_else(|| preview_error(format!("预览 selector 引用了未知将领 {name}")))?;
    let relative_path = portrait
        .resolved_file_name
        .as_deref()
        .ok_or_else(|| preview_error(format!("将领 {name} 缺少立绘文件")))?;
    let contract = inspection.contract.files.get(relative_path).ok_or_else(|| {
        working_copy_error(format!("将领 {name} 的立绘不在冻结文件库存中"))
    })?;
    let width = contract.pixel_width.ok_or_else(|| {
        working_copy_error(format!("将领 {name} 的冻结立绘缺少像素宽度"))
    })?;
    let height = contract.pixel_height.ok_or_else(|| {
        working_copy_error(format!("将领 {name} 的冻结立绘缺少像素高度"))
    })?;
    let label = format!("将领 {name} 立绘");
    render_frozen_image_preview(FrozenImagePreviewSource {
        root,
        relative_path,
        expected_byte_length: contract.byte_length,
        expected_sha256: &contract.sha256,
        expected_width: width,
        expected_height: height,
        maximum_input_bytes: MAX_PORTRAIT_BYTES,
        label: &label,
    })
}

fn parse_general_photos(bytes: &[u8]) -> Result<Vec<PortraitDefinition>, CommandError> {
    std::str::from_utf8(bytes).map_err(|_| invalid("generalphotos.xml 必须使用 UTF-8"))?;
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(false);
    let mut root_open = false;
    let mut root_closed = false;
    let mut open_general: Option<PortraitDefinition> = None;
    let mut definitions = Vec::new();
    let mut names = BTreeSet::new();
    let mut file_names = BTreeSet::new();
    let mut event_count = 0usize;

    loop {
        event_count += 1;
        if event_count > MAX_XML_EVENTS {
            return Err(invalid("generalphotos.xml XML 事件数量超过安全上限"));
        }
        match reader.read_event() {
            Ok(Event::Start(element)) if element.name().as_ref() == b"generals" => {
                if root_open || root_closed || open_general.is_some() || !definitions.is_empty() {
                    return Err(invalid("generalphotos.xml 必须只有一个 generals 根节点"));
                }
                if element.attributes().next().is_some() {
                    return Err(invalid("generals 根节点不允许属性"));
                }
                root_open = true;
            }
            Ok(Event::Empty(element)) if element.name().as_ref() == b"generals" => {
                if root_open || root_closed || !definitions.is_empty() {
                    return Err(invalid("generalphotos.xml 必须只有一个 generals 根节点"));
                }
                if element.attributes().next().is_some() {
                    return Err(invalid("generals 根节点不允许属性"));
                }
                root_closed = true;
            }
            Ok(Event::Empty(element)) if element.name().as_ref() == b"general" => {
                if !root_open || root_closed || open_general.is_some() {
                    return Err(invalid("general 节点必须直接位于 generals 内"));
                }
                let definition = parse_definition(&reader, &element)?;
                insert_definition(&mut definitions, &mut names, &mut file_names, definition)?;
            }
            Ok(Event::Start(element)) if element.name().as_ref() == b"general" => {
                if !root_open || root_closed || open_general.is_some() {
                    return Err(invalid("general 节点嵌套或顺序无效"));
                }
                open_general = Some(parse_definition(&reader, &element)?);
            }
            Ok(Event::End(element)) if element.name().as_ref() == b"general" => {
                let definition = open_general
                    .take()
                    .ok_or_else(|| invalid("general 结束标签没有对应开始标签"))?;
                insert_definition(&mut definitions, &mut names, &mut file_names, definition)?;
            }
            Ok(Event::End(element)) if element.name().as_ref() == b"generals" => {
                if !root_open || root_closed || open_general.is_some() {
                    return Err(invalid("generals 结束标签顺序无效"));
                }
                root_open = false;
                root_closed = true;
            }
            Ok(Event::Text(text)) => {
                let value = text
                    .decode()
                    .map_err(|error| invalid(format!("generalphotos.xml 文本无法解码：{error}")))?;
                if !value.trim().is_empty() {
                    return Err(invalid("generalphotos.xml 只允许节点间空白文本"));
                }
            }
            Ok(Event::Decl(_)) if !root_open && !root_closed && definitions.is_empty() => {}
            Ok(Event::Comment(_)) => {}
            Ok(Event::DocType(_) | Event::GeneralRef(_)) => {
                return Err(invalid("generalphotos.xml 禁止 DTD 和实体引用"));
            }
            Ok(Event::CData(_) | Event::PI(_)) => {
                return Err(invalid("generalphotos.xml 禁止 CDATA 和处理指令"));
            }
            Ok(Event::Eof) => break,
            Ok(_) => return Err(invalid("generalphotos.xml 包含未建模节点或无效嵌套")),
            Err(error) => return Err(invalid(format!("无法解析 generalphotos.xml：{error}"))),
        }
    }
    if root_open || !root_closed || open_general.is_some() {
        return Err(invalid("generalphotos.xml 缺少完整 generals 根节点"));
    }
    Ok(definitions)
}

fn rewrite_general_name(
    bytes: &[u8],
    current_name: &str,
    new_name: &str,
) -> Result<Vec<u8>, CommandError> {
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new(Vec::with_capacity(bytes.len().saturating_add(new_name.len())));
    let mut replaced = 0usize;
    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法重写 generalphotos.xml：{error}")))?;
        match event {
            Event::Start(element) if element.name().as_ref() == b"general" => {
                let (element, matched) = rewrite_general_name_attribute(
                    &reader,
                    &element,
                    current_name,
                    new_name,
                )?;
                replaced = replaced.saturating_add(usize::from(matched));
                writer
                    .write_event(Event::Start(element))
                    .map_err(|error| invalid(format!("无法写入 generalphotos.xml：{error}")))?;
            }
            Event::Empty(element) if element.name().as_ref() == b"general" => {
                let (element, matched) = rewrite_general_name_attribute(
                    &reader,
                    &element,
                    current_name,
                    new_name,
                )?;
                replaced = replaced.saturating_add(usize::from(matched));
                writer
                    .write_event(Event::Empty(element))
                    .map_err(|error| invalid(format!("无法写入 generalphotos.xml：{error}")))?;
            }
            Event::Eof => break,
            event => writer
                .write_event(event)
                .map_err(|error| invalid(format!("无法写入 generalphotos.xml：{error}")))?,
        }
    }
    if replaced != 1 {
        return Err(working_copy_error(format!(
            "将领立绘身份重命名必须精确命中一个定义，实际命中 {replaced} 个"
        )));
    }
    Ok(writer.into_inner())
}

fn rewrite_general_name_attribute<'a>(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'a>,
    current_name: &str,
    new_name: &str,
) -> Result<(BytesStart<'static>, bool), CommandError> {
    let mut rewritten = BytesStart::new("general");
    let mut matched = false;
    for attribute in element.attributes().with_checks(true) {
        let attribute = attribute.map_err(|error| invalid(format!("general 属性无效：{error}")))?;
        let key = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| invalid("general 属性名不是 UTF-8"))?;
        let value = attribute
            .decoded_and_normalized_value(XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|error| invalid(format!("general 属性 {key} 无法解码：{error}")))?;
        if key == "name" && value == current_name {
            rewritten.push_attribute((key, new_name));
            matched = true;
        } else {
            rewritten.push_attribute((key, value.as_ref()));
        }
    }
    Ok((rewritten.into_owned(), matched))
}

fn parse_definition(
    reader: &Reader<&[u8]>,
    element: &quick_xml::events::BytesStart<'_>,
) -> Result<PortraitDefinition, CommandError> {
    let mut attributes = BTreeMap::new();
    for attribute in element.attributes().with_checks(true) {
        let attribute = attribute.map_err(|error| invalid(format!("general 属性无效：{error}")))?;
        let key = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| invalid("general 属性名不是 UTF-8"))?
            .to_owned();
        let value = attribute
            .decoded_and_normalized_value(XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|error| invalid(format!("general 属性 {key} 无法解码：{error}")))?
            .into_owned();
        if attributes.insert(key.clone(), value).is_some() {
            return Err(invalid(format!("general 属性 {key} 重复")));
        }
    }
    let name = take_required(&mut attributes, "name")?;
    let logical_file_name = take_required(&mut attributes, "filename")?;
    let logical_width = take_required(&mut attributes, "w")?;
    let logical_height = take_required(&mut attributes, "h")?;
    let reference_x = take_required(&mut attributes, "refx")?;
    if !attributes.is_empty() {
        return Err(invalid(format!(
            "general {} 包含未建模属性 {}",
            name,
            attributes.keys().cloned().collect::<Vec<_>>().join(", ")
        )));
    }
    validate_name(&name)?;
    validate_file_name(&logical_file_name)?;
    validate_numeric_lexeme(&logical_width, "w", true)?;
    validate_numeric_lexeme(&logical_height, "h", true)?;
    validate_numeric_lexeme(&reference_x, "refx", false)?;
    Ok(PortraitDefinition {
        name,
        logical_file_name,
        logical_width,
        logical_height,
        reference_x,
    })
}

fn insert_definition(
    definitions: &mut Vec<PortraitDefinition>,
    names: &mut BTreeSet<String>,
    file_names: &mut BTreeSet<String>,
    definition: PortraitDefinition,
) -> Result<(), CommandError> {
    if definitions.len() >= MAX_PORTRAITS {
        return Err(invalid("generalphotos.xml 将领数量超过 1024 个安全上限"));
    }
    if !names.insert(definition.name.to_lowercase()) {
        return Err(invalid(format!(
            "generalphotos.xml 包含大小写不敏感的重复将领 {}",
            definition.name
        )));
    }
    if !file_names.insert(definition.logical_file_name.to_ascii_lowercase()) {
        return Err(invalid(format!(
            "generalphotos.xml 包含重复逻辑图片 {}",
            definition.logical_file_name
        )));
    }
    definitions.push(definition);
    Ok(())
}

fn append_definition(
    config_bytes: &[u8],
    definition: &PortraitDefinition,
) -> Result<Vec<u8>, CommandError> {
    parse_general_photos(config_bytes)?;
    let fragment = encode_definition(definition)?;
    let mut reader = Reader::from_reader(config_bytes);
    reader.config_mut().trim_text(false);
    let mut empty_root = None;
    let mut closing_root = None;
    let mut first_definition = None;

    loop {
        let event_start = reader.buffer_position() as usize;
        match reader.read_event() {
            Ok(Event::Empty(element)) if element.name().as_ref() == b"generals" => {
                empty_root = Some(event_start..reader.buffer_position() as usize);
            }
            Ok(Event::Start(element)) if element.name().as_ref() == b"general" => {
                first_definition.get_or_insert(event_start);
            }
            Ok(Event::Empty(element)) if element.name().as_ref() == b"general" => {
                first_definition.get_or_insert(event_start);
            }
            Ok(Event::End(element)) if element.name().as_ref() == b"generals" => {
                closing_root = Some(event_start);
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => {
                return Err(invalid(format!(
                    "定位 generalphotos.xml 写入边界失败：{error}"
                )));
            }
        }
    }

    if let Some(range) = empty_root {
        let root_indent = line_indent(config_bytes, range.start).unwrap_or_default();
        let line_ending = preferred_line_ending(config_bytes);
        let mut replacement = Vec::with_capacity(fragment.len().saturating_add(48));
        replacement.extend_from_slice(b"<generals>");
        replacement.extend_from_slice(line_ending);
        replacement.extend_from_slice(root_indent);
        replacement.push(b'\t');
        replacement.extend_from_slice(&fragment);
        replacement.extend_from_slice(line_ending);
        replacement.extend_from_slice(root_indent);
        replacement.extend_from_slice(b"</generals>");
        let mut output = Vec::with_capacity(
            config_bytes
                .len()
                .saturating_sub(range.len())
                .saturating_add(replacement.len()),
        );
        output.extend_from_slice(&config_bytes[..range.start]);
        output.extend_from_slice(&replacement);
        output.extend_from_slice(&config_bytes[range.end..]);
        return Ok(output);
    }

    let closing_root =
        closing_root.ok_or_else(|| invalid("generalphotos.xml 缺少可写入的 generals 结束边界"))?;
    let mut output = Vec::with_capacity(config_bytes.len().saturating_add(fragment.len() + 16));
    if let Some(closing_line_start) = line_indent_start(config_bytes, closing_root) {
        let child_indent = first_definition
            .and_then(|start| line_indent(config_bytes, start))
            .map(<[u8]>::to_vec)
            .unwrap_or_else(|| {
                let mut indent = config_bytes[closing_line_start..closing_root].to_vec();
                indent.push(b'\t');
                indent
            });
        output.extend_from_slice(&config_bytes[..closing_line_start]);
        output.extend_from_slice(&child_indent);
        output.extend_from_slice(&fragment);
        output.extend_from_slice(preferred_line_ending(config_bytes));
        output.extend_from_slice(&config_bytes[closing_line_start..]);
    } else {
        output.extend_from_slice(&config_bytes[..closing_root]);
        output.extend_from_slice(&fragment);
        output.extend_from_slice(&config_bytes[closing_root..]);
    }
    Ok(output)
}

fn encode_definition(definition: &PortraitDefinition) -> Result<Vec<u8>, CommandError> {
    validate_new_name(&definition.name)?;
    validate_file_name(&definition.logical_file_name)?;
    validate_numeric_lexeme(&definition.logical_width, "w", true)?;
    validate_numeric_lexeme(&definition.logical_height, "h", true)?;
    validate_numeric_lexeme(&definition.reference_x, "refx", false)?;
    let mut element = BytesStart::new("general");
    for (name, value) in [
        ("name", definition.name.as_str()),
        ("filename", definition.logical_file_name.as_str()),
        ("w", definition.logical_width.as_str()),
        ("h", definition.logical_height.as_str()),
        ("refx", definition.reference_x.as_str()),
    ] {
        element.push_attribute((name, value));
    }
    let mut writer = Writer::new(Vec::new());
    writer
        .write_event(Event::Empty(element))
        .map_err(|error| invalid(format!("无法编码新增将领节点：{error}")))?;
    Ok(writer.into_inner())
}

fn preferred_line_ending(bytes: &[u8]) -> &'static [u8] {
    if bytes.windows(2).any(|pair| pair == b"\r\n") {
        b"\r\n"
    } else {
        b"\n"
    }
}

fn line_indent_start(bytes: &[u8], position: usize) -> Option<usize> {
    let line_start = bytes[..position]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |index| index + 1);
    bytes[line_start..position]
        .iter()
        .all(|byte| matches!(byte, b' ' | b'\t'))
        .then_some(line_start)
}

fn line_indent(bytes: &[u8], position: usize) -> Option<&[u8]> {
    let line_start = line_indent_start(bytes, position)?;
    Some(&bytes[line_start..position])
}

fn custom_portrait_file_name(
    root: &Path,
    inspection: &GeneralPortraitInspection,
    name: &str,
    collision_roots: &[&Path],
) -> Result<String, CommandError> {
    let mut slug = String::new();
    let mut separator_pending = false;
    for character in name.chars() {
        if character.is_ascii_alphanumeric() {
            if separator_pending && !slug.is_empty() {
                slug.push('_');
            }
            slug.push(character.to_ascii_lowercase());
            separator_pending = false;
        } else {
            separator_pending = true;
        }
    }
    if slug.is_empty() {
        slug.push_str("custom");
    }
    let base = format!("general_custom_{slug}");
    let mut occupied = BTreeSet::new();
    for portrait in &inspection.project.portraits {
        occupied.insert(portrait.logical_file_name.to_ascii_lowercase());
        if let Some(path) = &portrait.resolved_file_name {
            occupied.insert(path.to_ascii_lowercase());
        }
    }
    let mut roots = vec![root];
    roots.extend(collision_roots.iter().copied());
    for scan_root in roots {
        for (index, entry) in fs::read_dir(scan_root)
            .map_err(|error| invalid(format!("无法扫描将领立绘文件名库存：{error}")))?
            .enumerate()
        {
            if index >= MAX_COLLISION_DIRECTORY_ENTRIES {
                return Err(edit_blocked("将领立绘候选目录条目超过 131072 个安全上限"));
            }
            let entry =
                entry.map_err(|error| invalid(format!("无法读取将领立绘目录项：{error}")))?;
            occupied.insert(entry.file_name().to_string_lossy().to_ascii_lowercase());
        }
    }

    for index in 1..=MAX_PORTRAITS + 2 {
        let candidate = if index == 1 {
            format!("{base}.webp")
        } else {
            format!("{base}_{index}.webp")
        };
        validate_file_name(&candidate)?;
        let candidate_key = candidate.to_ascii_lowercase();
        let two_x_key = high_resolution_name(&candidate).to_ascii_lowercase();
        if !occupied.contains(&candidate_key) && !occupied.contains(&two_x_key) {
            return Ok(candidate);
        }
    }
    Err(edit_blocked("无法为新增将领分配无冲突的 WebP 文件名"))
}

fn resolve_portrait(
    root: &Path,
    logical_file_name: &str,
    decode_pixels: bool,
) -> Result<Option<ResolvedPortrait>, CommandError> {
    let high_resolution = high_resolution_name(logical_file_name);
    let candidates = if high_resolution == logical_file_name {
        vec![(
            logical_file_name.to_owned(),
            GeneralPortraitAssetScale::OneX,
        )]
    } else {
        vec![
            (high_resolution, GeneralPortraitAssetScale::TwoX),
            (
                logical_file_name.to_owned(),
                GeneralPortraitAssetScale::OneX,
            ),
        ]
    };
    let mut found = Vec::new();
    for (relative_path, scale) in candidates {
        let path = root.join(&relative_path);
        match fs::symlink_metadata(&path) {
            Ok(metadata) => {
                if is_link_like(&metadata) || !metadata.is_file() {
                    return Err(invalid(format!(
                        "将领立绘 {relative_path} 必须是非符号链接普通文件"
                    )));
                }
                if metadata.len() == 0 || metadata.len() > MAX_PORTRAIT_BYTES {
                    return Err(invalid(format!(
                        "将领立绘 {relative_path} 必须非空且不超过 32 MiB"
                    )));
                }
                let canonical = fs::canonicalize(&path).map_err(|error| {
                    invalid(format!("无法规范化将领立绘 {relative_path}：{error}"))
                })?;
                if !canonical.starts_with(root) {
                    return Err(invalid(format!(
                        "将领立绘 {relative_path} 解析到 assets 根之外"
                    )));
                }
                let bytes = fs::read(&canonical).map_err(|error| {
                    invalid(format!("无法读取将领立绘 {relative_path}：{error}"))
                })?;
                let (pixel_width, pixel_height) =
                    inspect_webp(&bytes, &relative_path, None, decode_pixels)?;
                found.push(ResolvedPortrait {
                    relative_path,
                    scale,
                    bytes,
                    pixel_width,
                    pixel_height,
                });
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(invalid(format!(
                    "无法检查将领立绘 {relative_path}：{error}"
                )));
            }
        }
    }
    if found.len() > 1 {
        return Err(invalid(format!(
            "逻辑图片 {logical_file_name} 的 @2x 与原名物理文件同时存在，运行时选择不明确"
        )));
    }
    Ok(found.pop())
}

fn read_external_image(path: &Path) -> Result<RgbaImage, CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| invalid_source(format!("无法读取待导入将领立绘：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(invalid_source("待导入将领立绘必须是非符号链接普通文件"));
    }
    if metadata.len() == 0 || metadata.len() > MAX_SOURCE_BYTES {
        return Err(invalid_source("待导入将领立绘必须非空且不超过 64 MiB"));
    }
    let canonical = fs::canonicalize(path)
        .map_err(|error| invalid_source(format!("无法规范化待导入将领立绘：{error}")))?;
    let bytes = fs::read(canonical)
        .map_err(|error| invalid_source(format!("无法读取待导入将领立绘：{error}")))?;
    let format = image::guess_format(&bytes)
        .map_err(|error| invalid_source(format!("无法识别待导入将领立绘格式：{error}")))?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
    ) {
        return Err(invalid_source("待导入将领立绘只支持真实 PNG、JPEG 或 WebP"));
    }
    let reader = ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|error| invalid_source(format!("无法读取待导入将领立绘：{error}")))?;
    let (width, height) = reader
        .into_dimensions()
        .map_err(|error| invalid_source(format!("无法读取待导入将领立绘尺寸：{error}")))?;
    validate_dimensions(width, height, "待导入将领立绘")?;
    image::load_from_memory_with_format(&bytes, format)
        .map_err(|error| invalid_source(format!("无法完整解码待导入将领立绘：{error}")))
        .map(|image| image.to_rgba8())
}

fn validate_webp(
    bytes: &[u8],
    label: &str,
    expected: Option<(u32, u32)>,
) -> Result<(u32, u32), CommandError> {
    inspect_webp(bytes, label, expected, true)
}

fn inspect_webp(
    bytes: &[u8],
    label: &str,
    expected: Option<(u32, u32)>,
    decode_pixels: bool,
) -> Result<(u32, u32), CommandError> {
    let format = image::guess_format(bytes)
        .map_err(|error| invalid(format!("无法识别将领立绘 {label}：{error}")))?;
    if !matches!(format, ImageFormat::WebP | ImageFormat::Png) {
        return Err(invalid(format!("将领立绘 {label} 必须是真实 PNG 或 WebP")));
    }
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| invalid(format!("无法读取将领立绘 {label}：{error}")))?;
    let (width, height) = reader
        .into_dimensions()
        .map_err(|error| invalid(format!("无法读取将领立绘 {label} 尺寸：{error}")))?;
    validate_dimensions(width, height, label)?;
    if expected.is_some_and(|expected| expected != (width, height)) {
        return Err(invalid(format!("将领立绘 {label} 的生成尺寸发生变化")));
    }
    if decode_pixels {
        image::load_from_memory_with_format(bytes, format)
            .map_err(|error| invalid(format!("无法完整解码将领立绘 {label}：{error}")))?;
    }
    Ok((width, height))
}

fn validate_dimensions(width: u32, height: u32, label: &str) -> Result<(), CommandError> {
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or_else(|| invalid(format!("{label} 像素数量溢出")))?;
    if width == 0
        || height == 0
        || width > MAX_DIMENSION
        || height > MAX_DIMENSION
        || pixels > MAX_PIXELS
    {
        return Err(invalid(format!("{label} 尺寸或像素数量超过安全上限")));
    }
    Ok(())
}

fn visible_bounds(image: &RgbaImage) -> Option<(u32, u32, u32, u32)> {
    let mut min_x = image.width();
    let mut min_y = image.height();
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut found = false;
    for (x, y, pixel) in image.enumerate_pixels() {
        if pixel.0[3] <= 8 {
            continue;
        }
        found = true;
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    found.then(|| (min_x, min_y, max_x - min_x + 1, max_y - min_y + 1))
}

fn normalize_new_general_portrait(source: &RgbaImage) -> Result<RgbaImage, CommandError> {
    let visible = visible_bounds(source)
        .ok_or_else(|| invalid_source("待导入将领立绘没有 alpha 大于 8 的可见像素"))?;
    let cropped =
        image::imageops::crop_imm(source, visible.0, visible.1, visible.2, visible.3).to_image();
    Ok(DynamicImage::ImageRgba8(cropped)
        .resize_exact(
            NEW_GENERAL_PORTRAIT_WIDTH,
            NEW_GENERAL_PORTRAIT_HEIGHT,
            FilterType::Lanczos3,
        )
        .to_rgba8())
}

fn encode_lossless_webp(image: &RgbaImage) -> Result<Vec<u8>, CommandError> {
    let mut output = Vec::new();
    WebPEncoder::new_lossless(&mut output)
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            ExtendedColorType::Rgba8,
        )
        .map_err(|error| invalid_source(format!("无法编码将领立绘 WebP：{error}")))?;
    if output.is_empty() || output.len() as u64 > MAX_PORTRAIT_BYTES {
        return Err(invalid_source("生成的将领立绘为空或超过 32 MiB 安全上限"));
    }
    Ok(output)
}

fn canonical_directory(path: &Path, label: &str) -> Result<PathBuf, CommandError> {
    let metadata =
        fs::symlink_metadata(path).map_err(|error| invalid(format!("无法读取{label}：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(invalid(format!("{label}必须是非符号链接目录")));
    }
    fs::canonicalize(path).map_err(|error| invalid(format!("无法规范化{label}：{error}")))
}

fn read_optional_regular_file(
    path: &Path,
    maximum: u64,
    label: &str,
) -> Result<Option<Vec<u8>>, CommandError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if is_link_like(&metadata) || !metadata.is_file() {
                return Err(invalid(format!("{label} 必须是非符号链接普通文件")));
            }
            if metadata.len() == 0 || metadata.len() > maximum {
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
    maximum: u64,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    read_optional_regular_file(path, maximum, label)?
        .ok_or_else(|| working_copy_error(format!("将领立绘工作副本缺少 {label}")))
}

fn verify_file_contract(
    contract: &GeneralPortraitFileContract,
    bytes: &[u8],
) -> Result<(), CommandError> {
    if bytes.len() as u64 != contract.byte_length || sha256_hex(bytes) != contract.sha256 {
        return Err(working_copy_error(format!(
            "将领立绘文件 {} 的长度或 SHA-256 已改变",
            contract.relative_path
        )));
    }
    if let (Some(width), Some(height)) = (contract.pixel_width, contract.pixel_height) {
        validate_webp(bytes, &contract.relative_path, Some((width, height)))?;
    }
    Ok(())
}

fn file_contract(
    relative_path: &str,
    bytes: &[u8],
    dimensions: Option<(u32, u32)>,
) -> GeneralPortraitFileContract {
    GeneralPortraitFileContract {
        relative_path: relative_path.into(),
        byte_length: bytes.len() as u64,
        sha256: sha256_hex(bytes),
        pixel_width: dimensions.map(|value| value.0),
        pixel_height: dimensions.map(|value| value.1),
    }
}

fn take_required(
    attributes: &mut BTreeMap<String, String>,
    name: &str,
) -> Result<String, CommandError> {
    attributes
        .remove(name)
        .ok_or_else(|| invalid(format!("general 节点缺少 {name} 属性")))
}

fn validate_name(value: &str) -> Result<(), CommandError> {
    if value.is_empty()
        || value != value.trim()
        || value.len() > 64
        || value.chars().any(char::is_control)
    {
        return Err(invalid(
            "将领名称必须是 1..64 UTF-8 字节、无首尾空白和控制字符",
        ));
    }
    Ok(())
}

fn validate_new_name(value: &str) -> Result<(), CommandError> {
    validate_name(value).map_err(|error| {
        CommandError::new("INVALID_GENERAL_PORTRAIT_NAME", error.message, false).field("name")
    })?;
    if value
        .chars()
        .any(|character| matches!(character, '<' | '>' | '"' | '\'' | '&'))
        || value.contains("  ")
        || value
            .chars()
            .any(|character| character.is_whitespace() && character != ' ')
    {
        return Err(CommandError::new(
            "INVALID_GENERAL_PORTRAIT_NAME",
            "新增将领名称必须使用规范单空格，且不能包含 XML 保留标点",
            false,
        )
        .field("name"));
    }
    Ok(())
}

fn validate_file_name(value: &str) -> Result<(), CommandError> {
    let lower = value.to_ascii_lowercase();
    if value.is_empty()
        || value != value.trim()
        || value.len() > 128
        || !(lower.ends_with(".webp") || lower.ends_with(".png"))
        || value.contains('/')
        || value.contains('\\')
        || value == "."
        || value == ".."
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b'@'))
    {
        return Err(invalid("general filename 必须是安全的 ASCII PNG 或 WebP 文件名"));
    }
    Ok(())
}

fn validate_numeric_lexeme(value: &str, field: &str, positive: bool) -> Result<(), CommandError> {
    if value.is_empty() || value != value.trim() || value.len() > 32 {
        return Err(invalid(format!("general {field} 数值字面量无效")));
    }
    let parsed = value
        .parse::<f32>()
        .map_err(|_| invalid(format!("general {field} 不是有效单精度数值")))?;
    if !parsed.is_finite() || parsed.abs() > MAX_DIMENSION as f32 || (positive && parsed <= 0.0) {
        return Err(invalid(format!("general {field} 超出安全范围")));
    }
    Ok(())
}

fn high_resolution_name(value: &str) -> String {
    let Some((stem, extension)) = value.rsplit_once('.') else {
        return value.to_owned();
    };
    if stem.to_ascii_lowercase().ends_with("@2x") {
        value.to_owned()
    } else {
        format!("{stem}@2x.{extension}")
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
    CommandError::new("INVALID_GENERAL_PORTRAITS", message, false)
}

fn invalid_source(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_GENERAL_PORTRAIT_SOURCE", message, false).field("sourcePath")
}

fn edit_blocked(message: impl Into<String>) -> CommandError {
    CommandError::new("GENERAL_PORTRAIT_EDIT_BLOCKED", message, false)
}

fn preview_error(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_MANAGED_RESOURCE_PREVIEW", message, false).field("selector")
}

fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}
