use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};

use domain::{
    BattleMusicScopeKind, BattleMusicSlot, CanonicalBattleMusicAssignment,
    CanonicalBattleMusicProject, CanonicalBattleMusicTrack, CanonicalMainMenuBackground,
    CanonicalMainMenuBackgroundProject, CommandError, MainMenuBackgroundSlot,
};
use image::{imageops::FilterType, ImageFormat, ImageReader};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::{
    inspect_audio,
    managed_image_preview::{render_exact_frozen_image_preview, FrozenImagePreviewSource},
};

pub const MAIN_MENU_BACKGROUND_FILES: [&str; 4] = [
    "mainbg@2x.webp",
    "mainbg-568h@2x.webp",
    "mainbg-640h@2x.webp",
    "mainbg_iPad.webp",
];
pub const BATTLE_MUSIC_FILES: [&str; 4] =
    ["battle1.mp3", "battle2.mp3", "battle3.mp3", "battle4.mp3"];
pub const BATTLE_MUSIC_CONFIG_FILE: &str = "bgmconfig.xml";
pub const BATTLE_MUSIC_CUSTOM_DIRECTORY: &str = "custom_bgm";

const MAX_SOURCE_IMAGE_BYTES: u64 = 40 * 1024 * 1024;
const MAX_BACKGROUND_BYTES: u64 = 20 * 1024 * 1024;
const MAX_BACKGROUND_TOTAL_BYTES: u64 = 80 * 1024 * 1024;
const MAX_SOURCE_DIMENSION: u32 = 16_384;
const MAX_SOURCE_PIXELS: u64 = 67_108_864;
pub const MAX_BATTLE_MUSIC_BYTES: u64 = 40 * 1024 * 1024;
const MAX_MUSIC_TOTAL_BYTES: u64 = 160 * 1024 * 1024;
const MAX_BATTLE_MUSIC_CONFIG_BYTES: u64 = 1024 * 1024;
const MAX_SCOPED_MUSIC_TOTAL_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const MAX_BATTLE_MUSIC_RESOURCE_BYTES: u64 =
    MAX_MUSIC_TOTAL_BYTES + MAX_SCOPED_MUSIC_TOTAL_BYTES + MAX_BATTLE_MUSIC_CONFIG_BYTES;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterfaceAssetFileContract {
    pub relative_path: String,
    pub sha256: String,
    pub byte_length: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainMenuBackgroundInspection {
    pub files: BTreeMap<String, InterfaceAssetFileContract>,
    pub project: CanonicalMainMenuBackgroundProject,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleMusicInspection {
    pub files: BTreeMap<String, InterfaceAssetFileContract>,
    pub project: CanonicalBattleMusicProject,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterfaceAssetStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedMainMenuBackgrounds {
    pub files: Vec<InterfaceAssetStateFile>,
    pub inspection: MainMenuBackgroundInspection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalBattleMusic {
    pub slot: BattleMusicSlot,
    pub relative_path: String,
    pub bytes: Vec<u8>,
    pub track: CanonicalBattleMusicTrack,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalScopedBattleMusic {
    pub relative_path: String,
    pub bytes: Vec<u8>,
    pub assignment: CanonicalBattleMusicAssignment,
}

#[derive(Debug, Deserialize)]
#[serde(rename = "bgmConfig", deny_unknown_fields)]
struct BattleMusicConfigDocument {
    #[serde(rename = "@version")]
    version: u32,
    #[serde(rename = "track", default)]
    tracks: Vec<BattleMusicConfigTrack>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BattleMusicConfigTrack {
    #[serde(rename = "@scope")]
    scope: BattleMusicScopeKind,
    #[serde(rename = "@id")]
    id: String,
    #[serde(rename = "@file")]
    file: String,
}

pub fn inspect_main_menu_backgrounds(
    assets_root: &Path,
) -> Result<MainMenuBackgroundInspection, CommandError> {
    inspect_main_menu_backgrounds_with_mode(assets_root, true)
}

pub fn inspect_main_menu_backgrounds_for_checkpoint_restore(
    assets_root: &Path,
) -> Result<MainMenuBackgroundInspection, CommandError> {
    inspect_main_menu_backgrounds_with_mode(assets_root, false)
}

fn inspect_main_menu_backgrounds_with_mode(
    assets_root: &Path,
    decode_backgrounds: bool,
) -> Result<MainMenuBackgroundInspection, CommandError> {
    let root = canonical_directory(assets_root, "WC2 assets 根目录")?;
    let mut backgrounds = Vec::new();
    let mut missing_slots = Vec::new();
    let mut files = BTreeMap::new();
    let mut total_bytes = 0u64;

    for slot in MainMenuBackgroundSlot::ALL {
        let (default_path, width, height) = background_contract(slot);
        let legacy_path = default_path.replace(".webp", ".png");
        let relative_path = if !root.join(default_path).try_exists().map_err(|error| invalid_background(format!("无法查询 {default_path}：{error}")))?
            && root.join(&legacy_path).try_exists().map_err(|error| invalid_background(format!("无法查询 {legacy_path}：{error}")))? {
            legacy_path.as_str()
        } else { default_path };
        match read_optional_regular_file(
            &root.join(relative_path),
            MAX_BACKGROUND_BYTES,
            relative_path,
        )? {
            Some(bytes) => {
                total_bytes = checked_total(
                    total_bytes,
                    bytes.len() as u64,
                    MAX_BACKGROUND_TOTAL_BYTES,
                    "主菜单背景总大小超过 80 MiB 安全上限",
                )?;
                inspect_webp_dimensions(
                    &bytes,
                    relative_path,
                    width,
                    height,
                    decode_backgrounds,
                )?;
                let sha256 = sha256_hex(&bytes);
                files.insert(
                    relative_path.into(),
                    InterfaceAssetFileContract {
                        relative_path: relative_path.into(),
                        sha256: sha256.clone(),
                        byte_length: bytes.len() as u64,
                    },
                );
                backgrounds.push(CanonicalMainMenuBackground {
                    slot,
                    path: relative_path.into(),
                    width,
                    height,
                    byte_length: bytes.len() as u64,
                    sha256,
                });
            }
            None => missing_slots.push(slot),
        }
    }

    Ok(MainMenuBackgroundInspection {
        files,
        project: CanonicalMainMenuBackgroundProject {
            initialized: !backgrounds.is_empty(),
            complete: missing_slots.is_empty(),
            backgrounds,
            missing_slots,
        },
    })
}

pub fn generate_main_menu_backgrounds(
    source_path: &Path,
) -> Result<GeneratedMainMenuBackgrounds, CommandError> {
    let (_, bytes) = read_external_file(
        source_path,
        MAX_SOURCE_IMAGE_BYTES,
        "待导入主菜单背景必须是非符号链接普通文件",
    )?;
    let format = image::guess_format(&bytes)
        .map_err(|error| invalid_background(format!("无法识别主菜单背景图片格式：{error}")))?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
    ) {
        return Err(invalid_background("主菜单背景源图只允许 PNG、JPEG 或 WebP"));
    }
    let decoded = image::load_from_memory_with_format(&bytes, format)
        .map_err(|error| invalid_background(format!("主菜单背景源图无法被完整解码：{error}")))?;
    let source_pixels = u64::from(decoded.width())
        .checked_mul(u64::from(decoded.height()))
        .ok_or_else(|| invalid_background("主菜单背景源图像素数量溢出"))?;
    if decoded.width() == 0
        || decoded.height() == 0
        || decoded.width() > MAX_SOURCE_DIMENSION
        || decoded.height() > MAX_SOURCE_DIMENSION
        || source_pixels > MAX_SOURCE_PIXELS
    {
        return Err(invalid_background(
            "主菜单背景源图尺寸或像素数量超过安全上限",
        ));
    }

    let mut files = Vec::with_capacity(4);
    for slot in MainMenuBackgroundSlot::ALL {
        let (relative_path, width, height) = background_contract(slot);
        let resized = decoded.resize_exact(width, height, FilterType::Lanczos3);
        let mut cursor = Cursor::new(Vec::new());
        resized
            .write_to(&mut cursor, ImageFormat::WebP)
            .map_err(|error| invalid_background(format!("无法编码 {relative_path}：{error}")))?;
        let output = cursor.into_inner();
        if output.is_empty() || output.len() as u64 > MAX_BACKGROUND_BYTES {
            return Err(invalid_background(format!(
                "生成的 {relative_path} 为空或超过 20 MiB 安全上限"
            )));
        }
        validate_webp_dimensions(&output, relative_path, width, height)?;
        files.push(InterfaceAssetStateFile {
            relative_path: relative_path.into(),
            bytes: output,
        });
    }
    let inspection = inspect_background_state_files(&files)?;
    if !inspection.project.complete {
        return Err(invalid_background("主菜单背景生成结果缺少固定尺寸槽位"));
    }
    Ok(GeneratedMainMenuBackgrounds { files, inspection })
}

pub fn read_main_menu_background_files(
    root: &Path,
    inspection: &MainMenuBackgroundInspection,
) -> Result<Vec<InterfaceAssetStateFile>, CommandError> {
    read_verified_files(
        root,
        &inspection.files,
        MAX_BACKGROUND_TOTAL_BYTES,
        |path| {
            let slot = background_slot_for_path(path)
                .ok_or_else(|| invalid_background(format!("主菜单背景库存包含未知路径：{path}")))?;
            let (_, width, height) = background_contract(slot);
            Ok((width, height))
        },
    )
}

pub fn render_main_menu_background_preview(
    root: &Path,
    expected: &MainMenuBackgroundInspection,
    slot: MainMenuBackgroundSlot,
) -> Result<Vec<u8>, CommandError> {
    let (_, width, height) = background_contract(slot);
    let background = expected
        .project
        .backgrounds
        .iter()
        .find(|background| background.slot == slot)
        .ok_or_else(|| {
            CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                format!("主菜单背景槽位 {} 不在冻结项目投影中", slot.asset_id()),
                false,
            )
        })?;
    let relative_path = background.path.as_str();
    let contract = expected.files.get(relative_path).ok_or_else(|| {
        preview_unavailable(format!("主菜单背景槽位 {} 尚未关联图片", slot.asset_id()))
    })?;
    if contract.relative_path != background.path
        || contract.byte_length != background.byte_length
        || contract.sha256 != background.sha256
        || background.width != width
        || background.height != height
    {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            format!("主菜单背景槽位 {} 的项目与文件身份不一致", slot.asset_id()),
            false,
        ));
    }
    let label = format!("主菜单背景槽位 {}", slot.asset_id());
    render_exact_frozen_image_preview(FrozenImagePreviewSource {
        root,
        relative_path,
        expected_byte_length: contract.byte_length,
        expected_sha256: &contract.sha256,
        expected_width: width,
        expected_height: height,
        maximum_input_bytes: MAX_BACKGROUND_BYTES,
        label: &label,
    })
}

pub fn inspect_battle_music(assets_root: &Path) -> Result<BattleMusicInspection, CommandError> {
    let root = canonical_directory(assets_root, "WC2 assets 根目录")?;
    let mut tracks = Vec::new();
    let mut assignments = Vec::new();
    let mut missing_slots = Vec::new();
    let mut files = BTreeMap::new();
    let mut total_bytes = 0u64;

    for slot in BattleMusicSlot::ALL {
        let relative_path = battle_music_path(slot);
        match read_optional_regular_file(
            &root.join(relative_path),
            MAX_BATTLE_MUSIC_BYTES,
            relative_path,
        )? {
            Some(bytes) => {
                total_bytes = checked_total(
                    total_bytes,
                    bytes.len() as u64,
                    MAX_MUSIC_TOTAL_BYTES,
                    "战斗音乐总大小超过 160 MiB 安全上限",
                )?;
                let mp3 = inspect_audio(&bytes, relative_path)
                    .map_err(|error| invalid_music(error.message))?;
                let sha256 = sha256_hex(&bytes);
                files.insert(
                    relative_path.into(),
                    InterfaceAssetFileContract {
                        relative_path: relative_path.into(),
                        sha256: sha256.clone(),
                        byte_length: bytes.len() as u64,
                    },
                );
                tracks.push(CanonicalBattleMusicTrack {
                    slot,
                    path: relative_path.into(),
                    mime_type: mp3.mime_type.into(),
                    byte_length: bytes.len() as u64,
                    sha256,
                    frame_count: mp3.frame_count,
                });
            }
            None => missing_slots.push(slot),
        }
    }

    let config_bytes = read_optional_regular_file(
        &root.join(BATTLE_MUSIC_CONFIG_FILE),
        MAX_BATTLE_MUSIC_CONFIG_BYTES,
        BATTLE_MUSIC_CONFIG_FILE,
    )?;
    let config_present = config_bytes.is_some();
    let mut expected_custom_files = BTreeSet::new();
    if let Some(config_bytes) = config_bytes {
        let source = std::str::from_utf8(&config_bytes)
            .map_err(|_| invalid_music("bgmconfig.xml 必须使用 UTF-8 编码"))?;
        reject_unsafe_music_xml(source)?;
        let document: BattleMusicConfigDocument = quick_xml::de::from_str(source)
            .map_err(|error| invalid_music(format!("bgmconfig.xml 无法解析：{error}")))?;
        if document.version != 1 {
            return Err(invalid_music("bgmconfig.xml 仅支持 version=1"));
        }
        let mut scopes = BTreeSet::new();
        let mut scoped_total = 0u64;
        for configured in document.tracks {
            validate_battle_music_scope(configured.scope, &configured.id)?;
            if !scopes.insert((configured.scope, configured.id.clone())) {
                return Err(invalid_music(format!(
                    "bgmconfig.xml 重复声明 {}:{}",
                    configured.scope.asset_id(),
                    configured.id
                )));
            }
            let relative_path = scoped_battle_music_path(configured.scope, &configured.id)?;
            if configured.file != relative_path {
                return Err(invalid_music(format!(
                    "{}:{} 必须使用受控路径 {relative_path}",
                    configured.scope.asset_id(),
                    configured.id
                )));
            }
            let bytes = read_required_regular_file(
                &root.join(&relative_path),
                MAX_BATTLE_MUSIC_BYTES,
                &relative_path,
            )?;
            scoped_total = checked_total(
                scoped_total,
                bytes.len() as u64,
                MAX_SCOPED_MUSIC_TOTAL_BYTES,
                "独立 BGM 总大小超过 2 GiB 安全上限",
            )?;
            let mp3 = inspect_audio(&bytes, &relative_path)
                .map_err(|error| invalid_music(error.message))?;
            let sha256 = sha256_hex(&bytes);
            files.insert(
                relative_path.clone(),
                InterfaceAssetFileContract {
                    relative_path: relative_path.clone(),
                    sha256: sha256.clone(),
                    byte_length: bytes.len() as u64,
                },
            );
            expected_custom_files.insert(relative_path.clone());
            assignments.push(CanonicalBattleMusicAssignment {
                scope_kind: configured.scope,
                scope_id: configured.id,
                path: relative_path,
                mime_type: mp3.mime_type.into(),
                byte_length: bytes.len() as u64,
                sha256,
                frame_count: mp3.frame_count,
                duration_ms: mp3.duration_ms,
            });
        }
        assignments.sort_by(|left, right| {
            (left.scope_kind, left.scope_id.as_str())
                .cmp(&(right.scope_kind, right.scope_id.as_str()))
        });
        files.insert(
            BATTLE_MUSIC_CONFIG_FILE.into(),
            InterfaceAssetFileContract {
                relative_path: BATTLE_MUSIC_CONFIG_FILE.into(),
                sha256: sha256_hex(&config_bytes),
                byte_length: config_bytes.len() as u64,
            },
        );
    }
    validate_scoped_music_inventory(&root, &expected_custom_files)?;

    Ok(BattleMusicInspection {
        files,
        project: CanonicalBattleMusicProject {
            initialized: !tracks.is_empty() || config_present,
            complete: missing_slots.is_empty(),
            tracks,
            missing_slots,
            assignments,
        },
    })
}

pub fn inspect_external_battle_music(
    source_path: &Path,
    slot: BattleMusicSlot,
) -> Result<ExternalBattleMusic, CommandError> {
    let (canonical, bytes) = read_external_file(
        source_path,
        MAX_BATTLE_MUSIC_BYTES,
        "待导入战斗音乐必须是非符号链接普通文件",
    )?;
    if canonical
        .extension()
        .and_then(|extension| extension.to_str())
        .is_none_or(|extension| !extension.eq_ignore_ascii_case("mp3"))
    {
        return Err(invalid_music("待导入战斗音乐扩展名必须是 .mp3"));
    }
    let relative_path = battle_music_path(slot).to_owned();
    let mp3 = inspect_audio(&bytes, &relative_path).map_err(|error| invalid_music(error.message))?;
    Ok(ExternalBattleMusic {
        slot,
        relative_path: relative_path.clone(),
        track: CanonicalBattleMusicTrack {
            slot,
            path: relative_path,
            mime_type: mp3.mime_type.into(),
            byte_length: bytes.len() as u64,
            sha256: sha256_hex(&bytes),
            frame_count: mp3.frame_count,
        },
        bytes,
    })
}

pub fn inspect_external_scoped_battle_music(
    source_path: &Path,
    scope_kind: BattleMusicScopeKind,
    scope_id: &str,
) -> Result<ExternalScopedBattleMusic, CommandError> {
    validate_battle_music_scope(scope_kind, scope_id)?;
    let (canonical, bytes) = read_external_file(
        source_path,
        MAX_BATTLE_MUSIC_BYTES,
        "待导入独立 BGM 必须是非符号链接普通文件",
    )?;
    if canonical
        .extension()
        .and_then(|extension| extension.to_str())
        .is_none_or(|extension| !extension.eq_ignore_ascii_case("mp3"))
    {
        return Err(invalid_music("待导入独立 BGM 扩展名必须是 .mp3"));
    }
    let relative_path = scoped_battle_music_path(scope_kind, scope_id)?;
    let mp3 = inspect_audio(&bytes, &relative_path).map_err(|error| invalid_music(error.message))?;
    let assignment = CanonicalBattleMusicAssignment {
        scope_kind,
        scope_id: scope_id.into(),
        path: relative_path.clone(),
        mime_type: mp3.mime_type.into(),
        byte_length: bytes.len() as u64,
        sha256: sha256_hex(&bytes),
        frame_count: mp3.frame_count,
        duration_ms: mp3.duration_ms,
    };
    Ok(ExternalScopedBattleMusic {
        relative_path,
        bytes,
        assignment,
    })
}

pub fn encode_battle_music_config(
    assignments: &[CanonicalBattleMusicAssignment],
) -> Result<Vec<u8>, CommandError> {
    if assignments.is_empty() {
        return Err(invalid_music("独立 BGM 配置至少包含 1 项"));
    }
    let mut ordered = assignments.to_vec();
    ordered.sort_by(|left, right| {
        (left.scope_kind, left.scope_id.as_str()).cmp(&(right.scope_kind, right.scope_id.as_str()))
    });
    let mut seen = BTreeSet::new();
    let mut source = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<bgmConfig version=\"1\">\n");
    for assignment in &ordered {
        validate_battle_music_scope(assignment.scope_kind, &assignment.scope_id)?;
        if !seen.insert((assignment.scope_kind, assignment.scope_id.clone())) {
            return Err(invalid_music("独立 BGM 配置包含重复作用域"));
        }
        let expected_path = scoped_battle_music_path(assignment.scope_kind, &assignment.scope_id)?;
        if assignment.path != expected_path || !matches!(assignment.mime_type.as_str(), "audio/mpeg" | "audio/flac") {
            return Err(invalid_music("独立 BGM 项目投影包含非受控文件合同"));
        }
        source.push_str(&format!(
            "  <track scope=\"{}\" id=\"{}\" file=\"{}\"/>\n",
            assignment.scope_kind.asset_id(),
            assignment.scope_id,
            assignment.path
        ));
    }
    source.push_str("</bgmConfig>\n");
    if source.len() as u64 > MAX_BATTLE_MUSIC_CONFIG_BYTES {
        return Err(invalid_music("bgmconfig.xml 超过 1 MiB 安全上限"));
    }
    Ok(source.into_bytes())
}

pub fn read_battle_music_files(
    root: &Path,
    inspection: &BattleMusicInspection,
) -> Result<Vec<InterfaceAssetStateFile>, CommandError> {
    let root = canonical_directory(root, "战斗音乐工作副本")?;
    let mut files = Vec::with_capacity(inspection.files.len());
    let mut total = 0u64;
    for contract in inspection.files.values() {
        let maximum = if contract.relative_path == BATTLE_MUSIC_CONFIG_FILE {
            MAX_BATTLE_MUSIC_CONFIG_BYTES
        } else {
            MAX_BATTLE_MUSIC_BYTES
        };
        let bytes = read_required_regular_file(
            &root.join(&contract.relative_path),
            maximum,
            &contract.relative_path,
        )?;
        total = checked_total(
            total,
            bytes.len() as u64,
            MAX_BATTLE_MUSIC_RESOURCE_BYTES,
            "战斗音乐资源总大小超过安全上限",
        )?;
        if let Some(slot) = battle_music_slot_for_path(&contract.relative_path) {
            inspect_audio(&bytes, battle_music_path(slot))
                .map_err(|error| invalid_music(error.message))?;
        } else if contract.relative_path == BATTLE_MUSIC_CONFIG_FILE {
            let source = std::str::from_utf8(&bytes)
                .map_err(|_| invalid_music("bgmconfig.xml 必须使用 UTF-8 编码"))?;
            reject_unsafe_music_xml(source)?;
        } else {
            let assignment = inspection
                .project
                .assignments
                .iter()
                .find(|assignment| assignment.path == contract.relative_path)
                .ok_or_else(|| invalid_music("战斗音乐库存包含未知路径"))?;
            let mp3 = inspect_audio(&bytes, &contract.relative_path)
                .map_err(|error| invalid_music(error.message))?;
            if mp3.frame_count != assignment.frame_count
                || mp3.duration_ms != assignment.duration_ms
            {
                return Err(invalid_music("独立 BGM 帧信息已偏离冻结投影"));
            }
        }
        verify_contract(contract, &bytes, "战斗音乐")?;
        files.push(InterfaceAssetStateFile {
            relative_path: contract.relative_path.clone(),
            bytes,
        });
    }
    Ok(files)
}

pub fn read_battle_music_preview(
    root: &Path,
    inspection: &BattleMusicInspection,
    slot: BattleMusicSlot,
) -> Result<Vec<u8>, CommandError> {
    let relative_path = battle_music_path(slot);
    let track = inspection
        .project
        .tracks
        .iter()
        .find(|track| track.slot == slot)
        .ok_or_else(|| invalid_music(format!("战斗音乐槽位 {} 尚未初始化", slot.asset_id())))?;
    let contract = inspection.files.get(relative_path).ok_or_else(|| {
        invalid_music(format!(
            "战斗音乐槽位 {} 缺少冻结文件合同",
            slot.asset_id()
        ))
    })?;
    if track.path != relative_path
        || !matches!(track.mime_type.as_str(), "audio/mpeg" | "audio/flac")
        || track.byte_length != contract.byte_length
        || track.sha256 != contract.sha256
    {
        return Err(invalid_music(format!(
            "战斗音乐槽位 {} 的项目投影与冻结文件合同不一致",
            slot.asset_id()
        )));
    }
    let root = canonical_directory(root, "战斗音乐工作副本")?;
    let bytes = read_required_regular_file(
        &root.join(relative_path),
        MAX_BATTLE_MUSIC_BYTES,
        relative_path,
    )?;
    let mp3 = inspect_audio(&bytes, relative_path).map_err(|error| invalid_music(error.message))?;
    verify_contract(contract, &bytes, "战斗音乐预览")?;
    if mp3.frame_count != track.frame_count || mp3.mime_type != track.mime_type {
        return Err(invalid_music(format!(
            "战斗音乐槽位 {} 的帧数已偏离冻结投影",
            slot.asset_id()
        )));
    }
    Ok(bytes)
}

pub fn read_scoped_battle_music_preview(
    root: &Path,
    inspection: &BattleMusicInspection,
    scope_kind: BattleMusicScopeKind,
    scope_id: &str,
) -> Result<Vec<u8>, CommandError> {
    validate_battle_music_scope(scope_kind, scope_id)?;
    let assignment = inspection
        .project
        .assignments
        .iter()
        .find(|assignment| {
            assignment.scope_kind == scope_kind && assignment.scope_id == scope_id
        })
        .ok_or_else(|| {
            invalid_music(format!(
                "独立 BGM {}:{} 尚未配置",
                scope_kind.asset_id(),
                scope_id
            ))
        })?;
    let contract = inspection.files.get(&assignment.path).ok_or_else(|| {
        invalid_music("独立 BGM 缺少冻结文件合同")
    })?;
    if !matches!(assignment.mime_type.as_str(), "audio/mpeg" | "audio/flac")
        || assignment.byte_length != contract.byte_length
        || assignment.sha256 != contract.sha256
    {
        return Err(invalid_music("独立 BGM 项目投影与冻结文件合同不一致"));
    }
    let root = canonical_directory(root, "战斗音乐工作副本")?;
    let bytes = read_required_regular_file(
        &root.join(&assignment.path),
        MAX_BATTLE_MUSIC_BYTES,
        &assignment.path,
    )?;
    verify_contract(contract, &bytes, "独立 BGM 预览")?;
    let mp3 = inspect_audio(&bytes, &assignment.path)
        .map_err(|error| invalid_music(error.message))?;
    if mp3.frame_count != assignment.frame_count || mp3.duration_ms != assignment.duration_ms || mp3.mime_type != assignment.mime_type {
        return Err(invalid_music("独立 BGM 帧信息已偏离冻结投影"));
    }
    Ok(bytes)
}

fn inspect_background_state_files(
    files: &[InterfaceAssetStateFile],
) -> Result<MainMenuBackgroundInspection, CommandError> {
    if files.len() != MAIN_MENU_BACKGROUND_FILES.len() {
        return Err(invalid_background("生成结果必须精确包含四个主菜单背景文件"));
    }
    let mut backgrounds = Vec::with_capacity(4);
    let mut contracts = BTreeMap::new();
    let mut total = 0u64;
    for slot in MainMenuBackgroundSlot::ALL {
        let (path, width, height) = background_contract(slot);
        let state = files
            .iter()
            .find(|file| file.relative_path == path)
            .ok_or_else(|| invalid_background(format!("生成结果缺少 {path}")))?;
        total = checked_total(
            total,
            state.bytes.len() as u64,
            MAX_BACKGROUND_TOTAL_BYTES,
            "主菜单背景总大小超过 80 MiB 安全上限",
        )?;
        validate_webp_dimensions(&state.bytes, path, width, height)?;
        let sha256 = sha256_hex(&state.bytes);
        contracts.insert(
            path.into(),
            InterfaceAssetFileContract {
                relative_path: path.into(),
                sha256: sha256.clone(),
                byte_length: state.bytes.len() as u64,
            },
        );
        backgrounds.push(CanonicalMainMenuBackground {
            slot,
            path: path.into(),
            width,
            height,
            byte_length: state.bytes.len() as u64,
            sha256,
        });
    }
    Ok(MainMenuBackgroundInspection {
        files: contracts,
        project: CanonicalMainMenuBackgroundProject {
            initialized: true,
            complete: true,
            backgrounds,
            missing_slots: Vec::new(),
        },
    })
}

fn read_verified_files<F>(
    root: &Path,
    contracts: &BTreeMap<String, InterfaceAssetFileContract>,
    max_total: u64,
    expected_dimensions: F,
) -> Result<Vec<InterfaceAssetStateFile>, CommandError>
where
    F: Fn(&str) -> Result<(u32, u32), CommandError>,
{
    let root = canonical_directory(root, "主菜单背景工作副本")?;
    let mut files = Vec::with_capacity(contracts.len());
    let mut total = 0u64;
    for contract in contracts.values() {
        let bytes = read_required_regular_file(
            &root.join(&contract.relative_path),
            MAX_BACKGROUND_BYTES,
            &contract.relative_path,
        )?;
        total = checked_total(
            total,
            bytes.len() as u64,
            max_total,
            "主菜单背景总大小超过安全上限",
        )?;
        let (width, height) = expected_dimensions(&contract.relative_path)?;
        validate_webp_dimensions(&bytes, &contract.relative_path, width, height)?;
        verify_contract(contract, &bytes, "主菜单背景")?;
        files.push(InterfaceAssetStateFile {
            relative_path: contract.relative_path.clone(),
            bytes,
        });
    }
    Ok(files)
}

fn validate_webp_dimensions(
    bytes: &[u8],
    label: &str,
    expected_width: u32,
    expected_height: u32,
) -> Result<(), CommandError> {
    inspect_webp_dimensions(bytes, label, expected_width, expected_height, true)
}

fn inspect_webp_dimensions(
    bytes: &[u8],
    label: &str,
    expected_width: u32,
    expected_height: u32,
    decode_pixels: bool,
) -> Result<(), CommandError> {
    let expected_format = if label.ends_with(".png") { ImageFormat::Png } else { ImageFormat::WebP };
    if image::guess_format(bytes).ok() != Some(expected_format) {
        return Err(invalid_background(format!("{label} 的真实格式与 PNG/WebP 扩展名不一致")));
    }
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| invalid_background(format!("无法识别 {label} 的图片头：{error}")))?;
    let (width, height) = reader
        .into_dimensions()
        .map_err(|error| invalid_background(format!("无法读取 {label} 的图片尺寸：{error}")))?;
    if (width, height) != (expected_width, expected_height) {
        return Err(invalid_background(format!(
            "{label} 尺寸必须是 {expected_width}x{expected_height}，实际为 {width}x{height}"
        )));
    }
    if decode_pixels {
        image::load_from_memory_with_format(bytes, expected_format)
            .map_err(|error| invalid_background(format!("{label} 无法被完整解码：{error}")))?;
    }
    Ok(())
}

fn read_external_file(
    path: &Path,
    max_bytes: u64,
    invalid_type_message: &str,
) -> Result<(PathBuf, Vec<u8>), CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        CommandError::new(
            "INVALID_INTERFACE_ASSET",
            format!("无法读取待导入文件：{error}"),
            false,
        )
    })?;
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(CommandError::new(
            "INVALID_INTERFACE_ASSET",
            invalid_type_message,
            false,
        ));
    }
    if metadata.len() == 0 || metadata.len() > max_bytes {
        return Err(CommandError::new(
            "INVALID_INTERFACE_ASSET",
            format!("待导入文件必须非空且不超过 {} MiB", max_bytes / 1024 / 1024),
            false,
        ));
    }
    let canonical = fs::canonicalize(path).map_err(|error| {
        CommandError::new(
            "INVALID_INTERFACE_ASSET",
            format!("无法规范化待导入文件：{error}"),
            false,
        )
    })?;
    let bytes = fs::read(&canonical).map_err(|error| {
        CommandError::new(
            "INVALID_INTERFACE_ASSET",
            format!("无法读取待导入文件：{error}"),
            false,
        )
    })?;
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
                    "INVALID_INTERFACE_ASSET",
                    format!("{label} 必须是非符号链接普通文件"),
                    false,
                ));
            }
            if metadata.len() == 0 || metadata.len() > max_bytes {
                return Err(CommandError::new(
                    "INVALID_INTERFACE_ASSET",
                    format!("{label} 必须非空且不超过 {} MiB", max_bytes / 1024 / 1024),
                    false,
                ));
            }
            fs::read(path).map(Some).map_err(|error| {
                CommandError::new(
                    "INVALID_INTERFACE_ASSET",
                    format!("无法读取 {label}：{error}"),
                    true,
                )
            })
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(CommandError::new(
            "INVALID_INTERFACE_ASSET",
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
    read_optional_regular_file(path, max_bytes, label)?.ok_or_else(|| {
        CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            format!("受控工作副本缺少 {label}"),
            false,
        )
    })
}

fn verify_contract(
    contract: &InterfaceAssetFileContract,
    bytes: &[u8],
    label: &str,
) -> Result<(), CommandError> {
    if contract.byte_length != bytes.len() as u64 || contract.sha256 != sha256_hex(bytes) {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            format!(
                "{label} {} 的长度或 SHA-256 与注册库存不一致",
                contract.relative_path
            ),
            false,
        ));
    }
    Ok(())
}

fn checked_total(current: u64, added: u64, limit: u64, message: &str) -> Result<u64, CommandError> {
    let total = current
        .checked_add(added)
        .ok_or_else(|| CommandError::new("INTERFACE_ASSET_LIMIT_EXCEEDED", message, false))?;
    if total > limit {
        return Err(CommandError::new(
            "INTERFACE_ASSET_LIMIT_EXCEEDED",
            message,
            false,
        ));
    }
    Ok(total)
}

fn background_contract(slot: MainMenuBackgroundSlot) -> (&'static str, u32, u32) {
    match slot {
        MainMenuBackgroundSlot::Standard => (MAIN_MENU_BACKGROUND_FILES[0], 960, 640),
        MainMenuBackgroundSlot::Wide => (MAIN_MENU_BACKGROUND_FILES[1], 1136, 640),
        MainMenuBackgroundSlot::UltraWide => (MAIN_MENU_BACKGROUND_FILES[2], 1280, 640),
        MainMenuBackgroundSlot::Tablet => (MAIN_MENU_BACKGROUND_FILES[3], 1024, 768),
    }
}

fn background_slot_for_path(path: &str) -> Option<MainMenuBackgroundSlot> {
    MainMenuBackgroundSlot::ALL
        .into_iter()
        .find(|slot| {
            let canonical = background_contract(*slot).0;
            canonical == path || canonical.replace(".webp", ".png") == path
        })
}

fn battle_music_path(slot: BattleMusicSlot) -> &'static str {
    match slot {
        BattleMusicSlot::Battle1 => BATTLE_MUSIC_FILES[0],
        BattleMusicSlot::Battle2 => BATTLE_MUSIC_FILES[1],
        BattleMusicSlot::Battle3 => BATTLE_MUSIC_FILES[2],
        BattleMusicSlot::Battle4 => BATTLE_MUSIC_FILES[3],
    }
}

fn battle_music_slot_for_path(path: &str) -> Option<BattleMusicSlot> {
    BattleMusicSlot::ALL
        .into_iter()
        .find(|slot| battle_music_path(*slot) == path)
}

fn validate_battle_music_scope(
    scope_kind: BattleMusicScopeKind,
    scope_id: &str,
) -> Result<(), CommandError> {
    let valid = match scope_kind {
        BattleMusicScopeKind::Campaign => matches!(scope_id, "axis" | "allies" | "wto" | "nato"),
        BattleMusicScopeKind::Conquest => scope_id
            .parse::<u32>()
            .ok()
            .is_some_and(|value| value > 0 && value.to_string() == scope_id),
        BattleMusicScopeKind::Scenario => is_battle_music_scenario_id(scope_id),
    };
    if valid {
        Ok(())
    } else {
        Err(invalid_music(format!(
            "无效的独立 BGM 作用域 {}:{}",
            scope_kind.asset_id(),
            scope_id
        )))
    }
}

fn scoped_battle_music_path(
    scope_kind: BattleMusicScopeKind,
    scope_id: &str,
) -> Result<String, CommandError> {
    validate_battle_music_scope(scope_kind, scope_id)?;
    let suffix = match scope_kind {
        BattleMusicScopeKind::Campaign => format!("campaign-{scope_id}"),
        BattleMusicScopeKind::Conquest => format!("conquest-{scope_id}"),
        BattleMusicScopeKind::Scenario => format!(
            "scenario-{}",
            scope_id
                .strip_suffix(".xml")
                .ok_or_else(|| invalid_music("剧本 BGM ID 缺少 .xml 扩展名"))?
        ),
    };
    Ok(format!("{BATTLE_MUSIC_CUSTOM_DIRECTORY}/{suffix}.mp3"))
}

fn is_battle_music_scenario_id(value: &str) -> bool {
    if value.len() > 31 || value != value.to_ascii_lowercase() {
        return false;
    }
    let Some(stem) = value.strip_suffix(".xml") else {
        return false;
    };
    if let Some(index) = stem.strip_prefix("conquest_") {
        return !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit());
    }
    let Some(suffix) = stem.strip_prefix("battle_") else {
        return false;
    };
    let split = suffix
        .bytes()
        .position(|byte| byte.is_ascii_digit())
        .unwrap_or(suffix.len());
    split > 0
        && split < suffix.len()
        && suffix[..split]
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'-')
        && suffix[split..].bytes().all(|byte| byte.is_ascii_digit())
}

fn reject_unsafe_music_xml(source: &str) -> Result<(), CommandError> {
    let lowercase = source.to_ascii_lowercase();
    if lowercase.contains("<!doctype") || lowercase.contains("<!entity") {
        return Err(invalid_music("bgmconfig.xml 禁止 DTD 与实体声明"));
    }
    Ok(())
}

fn validate_scoped_music_inventory(
    root: &Path,
    expected: &BTreeSet<String>,
) -> Result<(), CommandError> {
    let directory = root.join(BATTLE_MUSIC_CUSTOM_DIRECTORY);
    match fs::symlink_metadata(&directory) {
        Ok(metadata) => {
            if is_link_like(&metadata) || !metadata.is_dir() {
                return Err(invalid_music("custom_bgm 必须是非符号链接普通目录"));
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return if expected.is_empty() {
                Ok(())
            } else {
                Err(invalid_music("独立 BGM 配置缺少 custom_bgm 目录"))
            };
        }
        Err(error) => {
            return Err(invalid_music(format!("无法检查 custom_bgm 目录：{error}")))
        }
    }
    let mut actual = BTreeSet::new();
    for entry in fs::read_dir(&directory)
        .map_err(|error| invalid_music(format!("无法读取 custom_bgm 目录：{error}")))?
    {
        let entry = entry
            .map_err(|error| invalid_music(format!("无法读取 custom_bgm 目录项：{error}")))?;
        let metadata = fs::symlink_metadata(entry.path())
            .map_err(|error| invalid_music(format!("无法检查 custom_bgm 目录项：{error}")))?;
        if is_link_like(&metadata) || !metadata.is_file() {
            return Err(invalid_music("custom_bgm 仅允许受控的普通 MP3 文件"));
        }
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| invalid_music("custom_bgm 文件名必须是有效 UTF-8"))?;
        actual.insert(format!("{BATTLE_MUSIC_CUSTOM_DIRECTORY}/{name}"));
    }
    if &actual != expected {
        return Err(invalid_music("custom_bgm 文件库存与 bgmconfig.xml 不一致"));
    }
    Ok(())
}

fn canonical_directory(path: &Path, label: &str) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        CommandError::new(
            "INVALID_INTERFACE_ASSET_ROOT",
            format!("无法读取{label}：{error}"),
            false,
        )
    })?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(CommandError::new(
            "INVALID_INTERFACE_ASSET_ROOT",
            format!("{label}必须是非符号链接目录"),
            false,
        ));
    }
    fs::canonicalize(path).map_err(|error| {
        CommandError::new(
            "INVALID_INTERFACE_ASSET_ROOT",
            format!("无法规范化{label}：{error}"),
            false,
        )
    })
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

fn invalid_background(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_MAIN_MENU_BACKGROUNDS", message, false)
}

fn invalid_music(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_BATTLE_MUSIC", message, false)
}

fn preview_unavailable(message: impl Into<String>) -> CommandError {
    CommandError::new("MANAGED_RESOURCE_PREVIEW_UNAVAILABLE", message, false)
}
