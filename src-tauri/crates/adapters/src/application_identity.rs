use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Cursor,
    ops::Range,
    path::{Path, PathBuf},
};

use domain::{
    AppIconDensity, AppIconShape, AppNameLocale, CanonicalAppIcon, CanonicalAppIconProject,
    CanonicalAppNameLocalization, CanonicalAppNameProject, CommandError,
};
use image::{imageops::FilterType, DynamicImage, ImageFormat, ImageReader, RgbaImage};
use quick_xml::{events::Event, Reader};
use sha2::{Digest, Sha256};

use crate::managed_image_preview::{render_frozen_image_preview, FrozenImagePreviewSource};

pub const APP_ICON_FILES: [&str; 10] = [
    "res/mipmap-mdpi/icon.png",
    "res/mipmap-mdpi/round_icon.png",
    "res/mipmap-hdpi/icon.png",
    "res/mipmap-hdpi/round_icon.png",
    "res/mipmap-xhdpi/icon.png",
    "res/mipmap-xhdpi/round_icon.png",
    "res/mipmap-xxhdpi/icon.png",
    "res/mipmap-xxhdpi/round_icon.png",
    "res/mipmap-xxxhdpi/icon.png",
    "res/mipmap-xxxhdpi/round_icon.png",
];

pub const APP_NAME_FILES: [&str; 6] = [
    "res/values/strings.xml",
    "res/values-zh-rCN/strings.xml",
    "res/values-zh-rTW/strings.xml",
    "res/values-ja/strings.xml",
    "res/values-ko/strings.xml",
    "res/values-ru/strings.xml",
];

const MAX_SOURCE_IMAGE_BYTES: u64 = 40 * 1024 * 1024;
const MAX_SOURCE_DIMENSION: u32 = 16_384;
const MAX_SOURCE_PIXELS: u64 = 67_108_864;
const MAX_ICON_BYTES: u64 = 4 * 1024 * 1024;
const MAX_ICON_TOTAL_BYTES: u64 = 40 * 1024 * 1024;
const MAX_STRINGS_XML_BYTES: u64 = 4 * 1024 * 1024;
const MAX_APP_NAME_CHARS: usize = 128;
const MAX_XML_EVENTS: usize = 200_000;
const VISIBLE_ALPHA_THRESHOLD: u8 = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationIdentityFileContract {
    pub relative_path: String,
    pub sha256: String,
    pub byte_length: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationIdentityStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppIconInspection {
    pub project: CanonicalAppIconProject,
    pub files: BTreeMap<String, ApplicationIdentityFileContract>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedAppIcons {
    pub files: Vec<ApplicationIdentityStateFile>,
    pub inspection: AppIconInspection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppNameInspection {
    pub project: CanonicalAppNameProject,
    pub files: BTreeMap<String, ApplicationIdentityFileContract>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedAppNames {
    pub files: Vec<ApplicationIdentityStateFile>,
    pub inspection: AppNameInspection,
}

#[derive(Debug, Clone, Copy)]
struct IconSpec {
    density: AppIconDensity,
    size: u32,
    standard_path: &'static str,
    round_path: &'static str,
}

const ICON_SPECS: [IconSpec; 5] = [
    IconSpec {
        density: AppIconDensity::Mdpi,
        size: 48,
        standard_path: APP_ICON_FILES[0],
        round_path: APP_ICON_FILES[1],
    },
    IconSpec {
        density: AppIconDensity::Hdpi,
        size: 72,
        standard_path: APP_ICON_FILES[2],
        round_path: APP_ICON_FILES[3],
    },
    IconSpec {
        density: AppIconDensity::Xhdpi,
        size: 96,
        standard_path: APP_ICON_FILES[4],
        round_path: APP_ICON_FILES[5],
    },
    IconSpec {
        density: AppIconDensity::Xxhdpi,
        size: 180,
        standard_path: APP_ICON_FILES[6],
        round_path: APP_ICON_FILES[7],
    },
    IconSpec {
        density: AppIconDensity::Xxxhdpi,
        size: 192,
        standard_path: APP_ICON_FILES[8],
        round_path: APP_ICON_FILES[9],
    },
];

#[derive(Debug, Clone, Copy)]
struct NameSpec {
    locale: AppNameLocale,
    path: &'static str,
}

const NAME_SPECS: [NameSpec; 6] = [
    NameSpec {
        locale: AppNameLocale::Default,
        path: APP_NAME_FILES[0],
    },
    NameSpec {
        locale: AppNameLocale::ZhCn,
        path: APP_NAME_FILES[1],
    },
    NameSpec {
        locale: AppNameLocale::ZhTw,
        path: APP_NAME_FILES[2],
    },
    NameSpec {
        locale: AppNameLocale::Ja,
        path: APP_NAME_FILES[3],
    },
    NameSpec {
        locale: AppNameLocale::Ko,
        path: APP_NAME_FILES[4],
    },
    NameSpec {
        locale: AppNameLocale::Ru,
        path: APP_NAME_FILES[5],
    },
];

pub fn inspect_app_icons(root: &Path) -> Result<AppIconInspection, CommandError> {
    let root = canonical_directory(root, "应用图标根目录")?;
    let mut icons = Vec::new();
    let mut files = BTreeMap::new();
    let mut missing_paths = Vec::new();
    let mut total_bytes = 0u64;

    for spec in ICON_SPECS {
        for (shape, relative_path) in [
            (AppIconShape::Standard, spec.standard_path),
            (AppIconShape::Round, spec.round_path),
        ] {
            let Some(bytes) = read_optional_regular_file(
                &root.join(relative_path),
                MAX_ICON_BYTES,
                relative_path,
            )?
            else {
                missing_paths.push(relative_path.to_owned());
                continue;
            };
            total_bytes = checked_total(
                total_bytes,
                bytes.len() as u64,
                MAX_ICON_TOTAL_BYTES,
                "应用图标总大小超过 40 MiB 安全上限",
            )?;
            let (width, height) = validate_existing_icon(&bytes, relative_path)?;
            let contract = file_contract(relative_path, &bytes);
            icons.push(CanonicalAppIcon {
                density: spec.density,
                shape,
                path: relative_path.to_owned(),
                width,
                height,
                byte_length: contract.byte_length,
                sha256: contract.sha256.clone(),
            });
            files.insert(relative_path.to_owned(), contract);
        }
    }

    Ok(AppIconInspection {
        project: CanonicalAppIconProject {
            initialized: !icons.is_empty(),
            complete: icons.len() == APP_ICON_FILES.len(),
            icons,
            missing_paths,
        },
        files,
    })
}

pub fn generate_app_icons(source_path: &Path) -> Result<GeneratedAppIcons, CommandError> {
    let (_, bytes) = read_external_regular_file(
        source_path,
        MAX_SOURCE_IMAGE_BYTES,
        "待导入应用图标必须是非符号链接普通文件",
    )?;
    let format = image::guess_format(&bytes)
        .map_err(|error| invalid_icon(format!("无法识别应用图标源图格式：{error}")))?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
    ) {
        return Err(invalid_icon("应用图标源图只支持真实 PNG、JPEG 或 WebP"));
    }
    let reader = ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|error| invalid_icon(format!("无法读取应用图标源图：{error}")))?;
    let (width, height) = reader
        .into_dimensions()
        .map_err(|error| invalid_icon(format!("无法读取应用图标源图尺寸：{error}")))?;
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or_else(|| invalid_icon("应用图标源图像素数量溢出"))?;
    if width == 0
        || height == 0
        || width > MAX_SOURCE_DIMENSION
        || height > MAX_SOURCE_DIMENSION
        || pixels > MAX_SOURCE_PIXELS
    {
        return Err(invalid_icon("应用图标源图尺寸或像素数量超过安全上限"));
    }
    let decoded = image::load_from_memory_with_format(&bytes, format)
        .map_err(|error| invalid_icon(format!("无法解码应用图标源图：{error}")))?
        .to_rgba8();
    let visible = visible_bounds(&decoded)
        .ok_or_else(|| invalid_icon("应用图标源图没有 alpha 大于 8 的可见像素"))?;
    let cropped =
        image::imageops::crop_imm(&decoded, visible.0, visible.1, visible.2, visible.3).to_image();

    let mut files = Vec::with_capacity(APP_ICON_FILES.len());
    for spec in ICON_SPECS {
        let standard = DynamicImage::ImageRgba8(cropped.clone())
            .resize_exact(spec.size, spec.size, FilterType::Lanczos3)
            .to_rgba8();
        files.push(encode_icon(spec.standard_path, standard.clone())?);
        files.push(encode_icon(spec.round_path, round_mask(standard))?);
    }
    let inspection = inspect_generated_icons(&files)?;
    if !inspection.project.complete {
        return Err(invalid_icon("应用图标生成结果缺少固定密度槽位"));
    }
    Ok(GeneratedAppIcons { files, inspection })
}

pub fn read_app_icon_files(
    root: &Path,
    inspection: &AppIconInspection,
) -> Result<Vec<ApplicationIdentityStateFile>, CommandError> {
    let root = canonical_directory(root, "应用图标工作副本")?;
    let mut files = Vec::with_capacity(inspection.files.len());
    let mut total = 0u64;
    for relative_path in APP_ICON_FILES {
        let Some(contract) = inspection.files.get(relative_path) else {
            continue;
        };
        let bytes =
            read_required_regular_file(&root.join(relative_path), MAX_ICON_BYTES, relative_path)?;
        total = checked_total(
            total,
            bytes.len() as u64,
            MAX_ICON_TOTAL_BYTES,
            "应用图标总大小超过 40 MiB 安全上限",
        )?;
        validate_existing_icon(&bytes, relative_path)?;
        verify_contract(contract, &bytes, "应用图标")?;
        files.push(ApplicationIdentityStateFile {
            relative_path: relative_path.to_owned(),
            bytes,
        });
    }
    Ok(files)
}

pub fn render_app_icon_preview(
    root: &Path,
    expected: &AppIconInspection,
    density: AppIconDensity,
    shape: AppIconShape,
) -> Result<Vec<u8>, CommandError> {
    let spec = ICON_SPECS
        .iter()
        .find(|spec| spec.density == density)
        .copied()
        .expect("规范应用图标密度必须存在固定规格");
    let expected_path = match shape {
        AppIconShape::Standard => spec.standard_path,
        AppIconShape::Round => spec.round_path,
    };
    let icon = expected
        .project
        .icons
        .iter()
        .find(|icon| icon.density == density && icon.shape == shape)
        .ok_or_else(|| {
            preview_unavailable(format!(
                "应用图标 {} {} 槽位尚未初始化",
                icon_density_name(density),
                icon_shape_name(shape)
            ))
        })?;
    let contract = expected.files.get(expected_path).ok_or_else(|| {
        working_copy_error(format!(
            "应用图标 {} {} 不在冻结文件库存中",
            icon_density_name(density),
            icon_shape_name(shape)
        ))
    })?;
    if icon.path != expected_path
        || contract.relative_path != expected_path
        || icon.byte_length != contract.byte_length
        || icon.sha256 != contract.sha256
        || icon.width != spec.size
        || icon.height != spec.size
    {
        return Err(working_copy_error(format!(
            "应用图标 {} {} 的槽位、尺寸或文件身份不一致",
            icon_density_name(density),
            icon_shape_name(shape)
        )));
    }
    let label = format!(
        "应用图标 {} {}",
        icon_density_name(density),
        icon_shape_name(shape)
    );
    render_frozen_image_preview(FrozenImagePreviewSource {
        root,
        relative_path: expected_path,
        expected_byte_length: contract.byte_length,
        expected_sha256: &contract.sha256,
        expected_width: spec.size,
        expected_height: spec.size,
        maximum_input_bytes: MAX_ICON_BYTES,
        label: &label,
    })
}

pub fn inspect_app_names(root: &Path) -> Result<AppNameInspection, CommandError> {
    let root = canonical_directory(root, "应用名称根目录")?;
    let mut localizations = Vec::new();
    let mut files = BTreeMap::new();
    let mut missing_locales = Vec::new();
    let mut total_bytes = 0u64;

    for spec in NAME_SPECS {
        let Some(bytes) =
            read_optional_regular_file(&root.join(spec.path), MAX_STRINGS_XML_BYTES, spec.path)?
        else {
            missing_locales.push(spec.locale);
            continue;
        };
        total_bytes = checked_total(
            total_bytes,
            bytes.len() as u64,
            MAX_STRINGS_XML_BYTES * APP_NAME_FILES.len() as u64,
            "应用名称 XML 总大小超过 24 MiB 安全上限",
        )?;
        let document = parse_app_name_document(&bytes, spec.path)?;
        let contract = file_contract(spec.path, &bytes);
        localizations.push(CanonicalAppNameLocalization {
            locale: spec.locale,
            path: spec.path.to_owned(),
            value: document.value,
            byte_length: contract.byte_length,
            sha256: contract.sha256.clone(),
        });
        files.insert(spec.path.to_owned(), contract);
    }
    let distinct_names = localizations
        .iter()
        .map(|localization| localization.value.as_str())
        .collect::<BTreeSet<_>>();
    Ok(AppNameInspection {
        project: CanonicalAppNameProject {
            initialized: !localizations.is_empty(),
            complete: localizations.len() == APP_NAME_FILES.len(),
            synchronized: localizations.len() == APP_NAME_FILES.len() && distinct_names.len() == 1,
            localizations,
            missing_locales,
        },
        files,
    })
}

pub fn generate_app_name_migration(
    source_root: &Path,
    target_root: &Path,
) -> Result<Vec<ApplicationIdentityStateFile>, CommandError> {
    let source = inspect_app_names(source_root)?;
    let target = inspect_app_names(target_root)?;
    let source_files = read_app_name_files(source_root, &source)?;
    let target_files = read_app_name_files(target_root, &target)?;
    let mut result = Vec::new();
    for source_file in source_files {
        let Some(target_file) = target_files.iter().find(|file| file.relative_path == source_file.relative_path) else {
            result.push(source_file);
            continue;
        };
        let original = parse_app_name_document(&source_file.bytes, &source_file.relative_path)?;
        let destination = parse_app_name_document(&target_file.bytes, &target_file.relative_path)?;
        let encoded = encode_android_string(&original.value);
        let mut bytes = target_file.bytes[..destination.value_range.start].to_vec();
        bytes.extend_from_slice(encoded.as_bytes());
        bytes.extend_from_slice(&target_file.bytes[destination.value_range.end..]);
        if parse_app_name_document(&bytes, &source_file.relative_path)?.value != original.value {
            return Err(invalid_name("迁移应用名称后复检不一致"));
        }
        result.push(ApplicationIdentityStateFile { relative_path: source_file.relative_path, bytes });
    }
    Ok(result)
}

pub fn generate_app_name_update(
    root: &Path,
    inspection: &AppNameInspection,
    value: &str,
) -> Result<GeneratedAppNames, CommandError> {
    if !inspection.project.complete {
        return Err(invalid_name(
            "六份应用名称 XML 库存不完整，不能凭空重建其它 Android 字符串资源",
        ));
    }
    let normalized = normalize_app_name(value)?;
    let current_files = read_app_name_files(root, inspection)?;
    let encoded = encode_android_string(&normalized);
    let mut files = Vec::with_capacity(current_files.len());
    for state in current_files {
        let document = parse_app_name_document(&state.bytes, &state.relative_path)?;
        let mut bytes =
            Vec::with_capacity(state.bytes.len() - document.value_range.len() + encoded.len());
        bytes.extend_from_slice(&state.bytes[..document.value_range.start]);
        bytes.extend_from_slice(encoded.as_bytes());
        bytes.extend_from_slice(&state.bytes[document.value_range.end..]);
        let verified = parse_app_name_document(&bytes, &state.relative_path)?;
        if verified.value != normalized {
            return Err(invalid_name(format!(
                "{} 的 app_name 写入后复检不一致",
                state.relative_path
            )));
        }
        files.push(ApplicationIdentityStateFile {
            relative_path: state.relative_path,
            bytes,
        });
    }
    let inspection = inspect_generated_names(&files)?;
    if !inspection.project.complete || !inspection.project.synchronized {
        return Err(invalid_name("六份应用名称 XML 写入后没有形成完整同步聚合"));
    }
    Ok(GeneratedAppNames { files, inspection })
}

pub fn read_app_name_files(
    root: &Path,
    inspection: &AppNameInspection,
) -> Result<Vec<ApplicationIdentityStateFile>, CommandError> {
    let root = canonical_directory(root, "应用名称工作副本")?;
    let mut files = Vec::with_capacity(inspection.files.len());
    for spec in NAME_SPECS {
        let Some(contract) = inspection.files.get(spec.path) else {
            continue;
        };
        let bytes =
            read_required_regular_file(&root.join(spec.path), MAX_STRINGS_XML_BYTES, spec.path)?;
        let document = parse_app_name_document(&bytes, spec.path)?;
        let expected = inspection
            .project
            .localizations
            .iter()
            .find(|localization| localization.locale == spec.locale)
            .ok_or_else(|| invalid_name(format!("{} 缺少冻结的本地化状态", spec.path)))?;
        if document.value != expected.value {
            return Err(working_copy_error(format!(
                "{} 的 app_name 与冻结状态不一致",
                spec.path
            )));
        }
        verify_contract(contract, &bytes, "应用名称 XML")?;
        files.push(ApplicationIdentityStateFile {
            relative_path: spec.path.to_owned(),
            bytes,
        });
    }
    Ok(files)
}

fn inspect_generated_icons(
    states: &[ApplicationIdentityStateFile],
) -> Result<AppIconInspection, CommandError> {
    let mut icons = Vec::with_capacity(states.len());
    let mut files = BTreeMap::new();
    for state in states {
        let spec = icon_spec(&state.relative_path)
            .ok_or_else(|| invalid_icon("应用图标生成结果包含未知路径"))?;
        let shape = if state.relative_path.ends_with("round_icon.png") {
            AppIconShape::Round
        } else {
            AppIconShape::Standard
        };
        validate_png_dimensions(&state.bytes, &state.relative_path, spec.size)?;
        let contract = file_contract(&state.relative_path, &state.bytes);
        icons.push(CanonicalAppIcon {
            density: spec.density,
            shape,
            path: state.relative_path.clone(),
            width: spec.size,
            height: spec.size,
            byte_length: contract.byte_length,
            sha256: contract.sha256.clone(),
        });
        if files
            .insert(state.relative_path.clone(), contract)
            .is_some()
        {
            return Err(invalid_icon("应用图标生成结果包含重复路径"));
        }
    }
    let missing_paths = APP_ICON_FILES
        .iter()
        .filter(|path| !files.contains_key(**path))
        .map(|path| (*path).to_owned())
        .collect::<Vec<_>>();
    Ok(AppIconInspection {
        project: CanonicalAppIconProject {
            initialized: !icons.is_empty(),
            complete: icons.len() == APP_ICON_FILES.len(),
            icons,
            missing_paths,
        },
        files,
    })
}

fn inspect_generated_names(
    states: &[ApplicationIdentityStateFile],
) -> Result<AppNameInspection, CommandError> {
    let by_path = states
        .iter()
        .map(|state| (state.relative_path.as_str(), state))
        .collect::<BTreeMap<_, _>>();
    let mut localizations = Vec::new();
    let mut files = BTreeMap::new();
    let mut missing_locales = Vec::new();
    for spec in NAME_SPECS {
        let Some(state) = by_path.get(spec.path) else {
            missing_locales.push(spec.locale);
            continue;
        };
        let document = parse_app_name_document(&state.bytes, spec.path)?;
        let contract = file_contract(spec.path, &state.bytes);
        localizations.push(CanonicalAppNameLocalization {
            locale: spec.locale,
            path: spec.path.to_owned(),
            value: document.value,
            byte_length: contract.byte_length,
            sha256: contract.sha256.clone(),
        });
        files.insert(spec.path.to_owned(), contract);
    }
    let distinct = localizations
        .iter()
        .map(|localization| localization.value.as_str())
        .collect::<BTreeSet<_>>();
    Ok(AppNameInspection {
        project: CanonicalAppNameProject {
            initialized: !localizations.is_empty(),
            complete: localizations.len() == APP_NAME_FILES.len(),
            synchronized: localizations.len() == APP_NAME_FILES.len() && distinct.len() == 1,
            localizations,
            missing_locales,
        },
        files,
    })
}

fn encode_icon(
    relative_path: &str,
    image: RgbaImage,
) -> Result<ApplicationIdentityStateFile, CommandError> {
    let mut cursor = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image)
        .write_to(&mut cursor, ImageFormat::Png)
        .map_err(|error| invalid_icon(format!("无法编码 {relative_path}：{error}")))?;
    let bytes = cursor.into_inner();
    if bytes.is_empty() || bytes.len() as u64 > MAX_ICON_BYTES {
        return Err(invalid_icon(format!(
            "生成的 {relative_path} 为空或超过 4 MiB 安全上限"
        )));
    }
    Ok(ApplicationIdentityStateFile {
        relative_path: relative_path.to_owned(),
        bytes,
    })
}

fn round_mask(mut image: RgbaImage) -> RgbaImage {
    let size = image.width() as f32;
    let center = (size - 1.0) / 2.0;
    let radius = size / 2.0;
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let dx = x as f32 - center;
        let dy = y as f32 - center;
        let coverage = (radius + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
        pixel.0[3] = (f32::from(pixel.0[3]) * coverage).round() as u8;
    }
    image
}

fn visible_bounds(image: &RgbaImage) -> Option<(u32, u32, u32, u32)> {
    let mut min_x = image.width();
    let mut min_y = image.height();
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut found = false;
    for (x, y, pixel) in image.enumerate_pixels() {
        if pixel.0[3] <= VISIBLE_ALPHA_THRESHOLD {
            continue;
        }
        found = true;
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    found.then_some((min_x, min_y, max_x - min_x + 1, max_y - min_y + 1))
}

fn validate_png_dimensions(
    bytes: &[u8],
    label: &str,
    expected_size: u32,
) -> Result<(), CommandError> {
    let dimensions = validate_existing_icon(bytes, label)?;
    if dimensions != (expected_size, expected_size) {
        return Err(invalid_icon(format!(
            "{label} 尺寸必须是 {expected_size}x{expected_size}，实际为 {}x{}",
            dimensions.0, dimensions.1
        )));
    }
    Ok(())
}

fn validate_existing_icon(bytes: &[u8], label: &str) -> Result<(u32, u32), CommandError> {
    if image::guess_format(bytes).ok() != Some(ImageFormat::Png) {
        return Err(invalid_icon(format!("{label} 的真实格式不是 PNG")));
    }
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| invalid_icon(format!("无法识别 {label}：{error}")))?;
    let dimensions = reader
        .into_dimensions()
        .map_err(|error| invalid_icon(format!("无法读取 {label} 尺寸：{error}")))?;
    let (width, height) = dimensions;
    if width == 0 || height == 0 || width > MAX_SOURCE_DIMENSION
        || height > MAX_SOURCE_DIMENSION
        || u64::from(width) * u64::from(height) > MAX_SOURCE_PIXELS {
        return Err(invalid_icon(format!(
            "{label} 尺寸或像素数量超过安全上限"
        )));
    }
    image::load_from_memory_with_format(bytes, ImageFormat::Png)
        .map_err(|error| invalid_icon(format!("{label} PNG 数据损坏：{error}")))?;
    Ok(dimensions)
}

#[cfg(test)]
#[test]
fn legacy_app_icons_preserve_original_dimensions_and_bytes() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join(APP_ICON_FILES[0]);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let image = DynamicImage::ImageRgba8(RgbaImage::from_pixel(512, 512, image::Rgba([12, 34, 56, 255])));
    let mut output = Cursor::new(Vec::new());
    image.write_to(&mut output, ImageFormat::Png).unwrap();
    let bytes = output.into_inner();
    fs::write(&path, &bytes).unwrap();
    let inspected = inspect_app_icons(directory.path()).unwrap();
    assert_eq!((inspected.project.icons[0].width, inspected.project.icons[0].height), (512, 512));
    assert_eq!(read_app_icon_files(directory.path(), &inspected).unwrap()[0].bytes, bytes);
    assert!(validate_png_dimensions(&bytes, APP_ICON_FILES[0], 48).is_err());
    fs::write(path, b"broken PNG").unwrap();
    assert!(read_app_icon_files(directory.path(), &inspected).is_err());
}

#[derive(Debug)]
struct AppNameDocument {
    value: String,
    value_range: Range<usize>,
}

fn parse_app_name_document(bytes: &[u8], label: &str) -> Result<AppNameDocument, CommandError> {
    std::str::from_utf8(bytes).map_err(|_| invalid_name(format!("{label} 必须使用 UTF-8 编码")))?;
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(false);
    let mut root_seen = false;
    let mut root_closed = false;
    let mut depth = 0usize;
    let mut active: Option<(usize, usize)> = None;
    let mut result = None;
    let mut events = 0usize;

    loop {
        events = events.saturating_add(1);
        if events > MAX_XML_EVENTS {
            return Err(invalid_name(format!("{label} XML 事件数量超过安全上限")));
        }
        let event_start = reader.buffer_position() as usize;
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                if active.is_some() {
                    return Err(invalid_name(format!(
                        "{label} 的 app_name 不能包含嵌套 XML 节点"
                    )));
                }
                if depth == 0 {
                    if root_seen || root_closed || element.name().as_ref() != b"resources" {
                        return Err(invalid_name(format!("{label} 根节点必须是 resources")));
                    }
                    root_seen = true;
                } else if depth == 1
                    && element.name().as_ref() == b"string"
                    && string_resource_name(&reader, &element, label)?.as_deref()
                        == Some("app_name")
                {
                    if result.is_some() {
                        return Err(invalid_name(format!("{label} 包含重复 app_name")));
                    }
                    active = Some((depth, reader.buffer_position() as usize));
                }
                depth = depth.saturating_add(1);
            }
            Ok(Event::Empty(element)) => {
                if active.is_some() {
                    return Err(invalid_name(format!(
                        "{label} 的 app_name 不能包含空 XML 节点"
                    )));
                }
                if depth == 1
                    && element.name().as_ref() == b"string"
                    && string_resource_name(&reader, &element, label)?.as_deref()
                        == Some("app_name")
                {
                    return Err(invalid_name(format!(
                        "{label} 的 app_name 不能使用自闭合节点"
                    )));
                }
            }
            Ok(Event::End(element)) => {
                if depth == 0 {
                    return Err(invalid_name(format!("{label} XML 结束标签不平衡")));
                }
                depth -= 1;
                if active.is_some_and(|(target_depth, _)| target_depth == depth) {
                    if element.name().as_ref() != b"string" {
                        return Err(invalid_name(format!("{label} 的 app_name 结束标签无效")));
                    }
                    let (_, value_start) = active.take().expect("app_name 深度已经匹配");
                    let raw_value = std::str::from_utf8(&bytes[value_start..event_start])
                        .map_err(|_| invalid_name(format!("{label} 的 app_name 不是 UTF-8")))?;
                    let xml_value = quick_xml::escape::unescape(raw_value).map_err(|error| {
                        invalid_name(format!("{label} 的 app_name XML 转义无效：{error}"))
                    })?;
                    let value = decode_android_string(&xml_value, label)?;
                    validate_existing_app_name(&value, label)?;
                    result = Some(AppNameDocument {
                        value,
                        value_range: value_start..event_start,
                    });
                }
                if depth == 0 {
                    if element.name().as_ref() != b"resources" || root_closed {
                        return Err(invalid_name(format!("{label} 根节点结束标签无效")));
                    }
                    root_closed = true;
                }
            }
            Ok(Event::DocType(_)) => {
                return Err(invalid_name(format!("{label} 禁止 DTD 或实体声明")));
            }
            Ok(Event::CData(_) | Event::Comment(_) | Event::PI(_)) if active.is_some() => {
                return Err(invalid_name(format!(
                    "{label} 的 app_name 只允许纯文本内容"
                )));
            }
            Ok(Event::Text(text)) if depth == 0 => {
                let text = text
                    .decode()
                    .map_err(|error| invalid_name(format!("{label} 文本无法解码：{error}")))?;
                if !text.trim().is_empty() {
                    return Err(invalid_name(format!("{label} 根节点外不能包含文本")));
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => {
                return Err(invalid_name(format!("{label} XML 无法解析：{error}")));
            }
        }
    }
    if !root_seen || !root_closed || depth != 0 || active.is_some() {
        return Err(invalid_name(format!("{label} 缺少完整 resources 根节点")));
    }
    result.ok_or_else(|| invalid_name(format!("{label} 缺少 string[name=app_name]")))
}

fn string_resource_name(
    reader: &Reader<&[u8]>,
    element: &quick_xml::events::BytesStart<'_>,
    label: &str,
) -> Result<Option<String>, CommandError> {
    let mut value = None;
    for attribute in element.attributes().with_checks(true) {
        let attribute =
            attribute.map_err(|error| invalid_name(format!("{label} XML 属性无效：{error}")))?;
        if attribute.key.as_ref() != b"name" {
            continue;
        }
        if value.is_some() {
            return Err(invalid_name(format!("{label} string 包含重复 name 属性")));
        }
        value = Some(
            attribute
                .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
                .map_err(|error| invalid_name(format!("{label} string name 无法解码：{error}")))?
                .into_owned(),
        );
    }
    Ok(value)
}

fn normalize_app_name(value: &str) -> Result<String, CommandError> {
    let normalized = value.trim();
    validate_app_name(normalized, "待写入应用名称")?;
    Ok(normalized.to_owned())
}

fn validate_existing_app_name(value: &str, label: &str) -> Result<(), CommandError> {
    if value.trim().is_empty() {
        return Err(invalid_name(format!("{label} 的 app_name 不能为空")));
    }
    validate_app_name(value, label)
}

fn validate_app_name(value: &str, label: &str) -> Result<(), CommandError> {
    if value.is_empty() {
        return Err(invalid_name(format!("{label}不能为空")));
    }
    if value.chars().count() > MAX_APP_NAME_CHARS {
        return Err(invalid_name(format!(
            "{label}不能超过 {MAX_APP_NAME_CHARS} 个 Unicode 字符"
        )));
    }
    if value.chars().any(char::is_control) {
        return Err(invalid_name(format!("{label}不能包含控制字符或换行")));
    }
    Ok(())
}

fn encode_android_string(value: &str) -> String {
    let mut android = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '\\' => android.push_str("\\\\"),
            '\'' => android.push_str("\\'"),
            '"' => android.push_str("\\\""),
            _ => android.push(character),
        }
    }
    quick_xml::escape::escape(&android).into_owned()
}

fn decode_android_string(value: &str, label: &str) -> Result<String, CommandError> {
    let mut result = String::with_capacity(value.len());
    let mut characters = value.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            result.push(character);
            continue;
        }
        let escaped = characters
            .next()
            .ok_or_else(|| invalid_name(format!("{label} 的 app_name 包含悬空反斜杠")))?;
        match escaped {
            'n' => result.push('\n'),
            'r' => result.push('\r'),
            't' => result.push('\t'),
            'u' => {
                let digits = characters.by_ref().take(4).collect::<String>();
                if digits.len() != 4 {
                    return Err(invalid_name(format!(
                        "{label} 的 app_name 包含不完整 Unicode 转义"
                    )));
                }
                let code = u32::from_str_radix(&digits, 16)
                    .map_err(|_| invalid_name(format!("{label} 的 app_name Unicode 转义无效")))?;
                let decoded = char::from_u32(code).ok_or_else(|| {
                    invalid_name(format!("{label} 的 app_name Unicode 转义不是有效字符"))
                })?;
                result.push(decoded);
            }
            other => result.push(other),
        }
    }
    Ok(result)
}

fn icon_spec(path: &str) -> Option<IconSpec> {
    ICON_SPECS
        .into_iter()
        .find(|spec| path == spec.standard_path || path == spec.round_path)
}

fn file_contract(relative_path: &str, bytes: &[u8]) -> ApplicationIdentityFileContract {
    ApplicationIdentityFileContract {
        relative_path: relative_path.to_owned(),
        sha256: sha256_hex(bytes),
        byte_length: bytes.len() as u64,
    }
}

fn verify_contract(
    contract: &ApplicationIdentityFileContract,
    bytes: &[u8],
    label: &str,
) -> Result<(), CommandError> {
    if contract.byte_length != bytes.len() as u64 || contract.sha256 != sha256_hex(bytes) {
        return Err(working_copy_error(format!(
            "{label} {} 的长度或 SHA-256 与冻结状态不一致",
            contract.relative_path
        )));
    }
    Ok(())
}

fn read_external_regular_file(
    path: &Path,
    max_bytes: u64,
    invalid_type_message: &str,
) -> Result<(PathBuf, Vec<u8>), CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| invalid_icon(format!("无法读取待导入应用图标：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(invalid_icon(invalid_type_message));
    }
    if metadata.len() == 0 || metadata.len() > max_bytes {
        return Err(invalid_icon(format!(
            "待导入应用图标必须非空且不超过 {} MiB",
            max_bytes / 1024 / 1024
        )));
    }
    let canonical = fs::canonicalize(path)
        .map_err(|error| invalid_icon(format!("无法规范化应用图标源文件：{error}")))?;
    let bytes = fs::read(&canonical)
        .map_err(|error| invalid_icon(format!("无法读取应用图标源文件：{error}")))?;
    if bytes.len() as u64 != metadata.len() {
        return Err(invalid_icon("应用图标源文件在读取期间发生变化"));
    }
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
                return Err(CommandError::new(
                    "INVALID_APPLICATION_IDENTITY",
                    format!("{label} 必须是非符号链接普通文件"),
                    false,
                ));
            }
            if metadata.len() == 0 || metadata.len() > max_bytes {
                return Err(CommandError::new(
                    "INVALID_APPLICATION_IDENTITY",
                    format!("{label} 必须非空且不超过 {} MiB", max_bytes / 1024 / 1024),
                    false,
                ));
            }
            let bytes = fs::read(path).map_err(|error| {
                CommandError::new("READ_FAILED", format!("无法读取 {label}：{error}"), true)
            })?;
            if bytes.len() as u64 != metadata.len() {
                return Err(CommandError::new(
                    "READ_CHANGED",
                    format!("{label} 在读取期间发生变化"),
                    true,
                ));
            }
            Ok(Some(bytes))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(CommandError::new(
            "READ_FAILED",
            format!("无法检查 {label}：{error}"),
            true,
        )),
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

fn canonical_directory(path: &Path, label: &str) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        CommandError::new(
            "INVALID_APPLICATION_IDENTITY",
            format!("无法读取{label}：{error}"),
            true,
        )
    })?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(CommandError::new(
            "INVALID_APPLICATION_IDENTITY",
            format!("{label}必须是非符号链接目录"),
            false,
        ));
    }
    fs::canonicalize(path).map_err(|error| {
        CommandError::new(
            "INVALID_APPLICATION_IDENTITY",
            format!("无法规范化{label}：{error}"),
            true,
        )
    })
}

fn checked_total(current: u64, added: u64, max: u64, message: &str) -> Result<u64, CommandError> {
    let total = current
        .checked_add(added)
        .ok_or_else(|| CommandError::internal("应用标识资源总大小溢出"))?;
    if total > max {
        return Err(CommandError::new(
            "APPLICATION_IDENTITY_LIMIT_EXCEEDED",
            message,
            false,
        ));
    }
    Ok(total)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

fn is_link_like(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

fn invalid_icon(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_APP_ICON", message, false)
}

fn invalid_name(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_APP_NAME", message, false)
}

fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}

fn preview_unavailable(message: impl Into<String>) -> CommandError {
    CommandError::new("MANAGED_RESOURCE_PREVIEW_UNAVAILABLE", message, false)
}

fn icon_density_name(density: AppIconDensity) -> &'static str {
    match density {
        AppIconDensity::Mdpi => "mdpi",
        AppIconDensity::Hdpi => "hdpi",
        AppIconDensity::Xhdpi => "xhdpi",
        AppIconDensity::Xxhdpi => "xxhdpi",
        AppIconDensity::Xxxhdpi => "xxxhdpi",
    }
}

fn icon_shape_name(shape: AppIconShape) -> &'static str {
    match shape {
        AppIconShape::Standard => "standard",
        AppIconShape::Round => "round",
    }
}
