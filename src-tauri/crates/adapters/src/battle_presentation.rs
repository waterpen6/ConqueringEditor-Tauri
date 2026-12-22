use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Cursor,
    ops::Range,
    path::Path,
};

use domain::{
    BattlePresentationIdentity, BattlePresentationSourceAttributes, CanonicalBattleGlobalRules,
    CanonicalBattlePresentation, CanonicalBattlePresentationCoverAsset,
    CanonicalBattlePresentationFile,
    CanonicalBattlePresentationMarker, CanonicalBattlePresentationMarkerList,
    CanonicalBattlePresentationProject, CanonicalBattleVictoryConditionType, CommandError,
};
use image::{imageops::FilterType, ImageFormat, ImageReader};
use quick_xml::{
    events::{BytesEnd, BytesStart, Event},
    Reader, Writer, XmlVersion,
};
use sha2::{Digest, Sha256};

use crate::managed_image_preview::{
    render_exact_frozen_image_preview, FrozenImagePreviewSource,
};

pub const BATTLE_PRESENTATION_FILE: &str = "battlelist.xml";
pub const BATTLE_PANEL_COVER_WIDTH: u32 = 2_000;
pub const BATTLE_PANEL_COVER_HEIGHT: u32 = 1_000;
const BATTLE_PANEL_COVER_MAX_BYTES: u64 = 20 * 1024 * 1024;
const BATTLE_PANEL_COVER_MAX_DIMENSION: u32 = 16_384;
const BATTLE_PANEL_COVER_MAX_PIXELS: u64 = 64 * 1024 * 1024;
const MAX_BATTLE_PRESENTATION_BYTES: u64 = 4 * 1024 * 1024;
const MAX_XML_ELEMENTS: usize = 100_000;
const MAX_XML_DEPTH: usize = 64;
const MAX_MARKERS_PER_LIST: usize = 4_096;
const MAX_SOURCE_ATTRIBUTE_LENGTH: usize = 4_096;

const BATTLE_ATTRIBUTES: &[&str] = &[
    "name",
    "displayorder",
    "centerx",
    "centery",
    "age",
    "agex",
    "agey",
    "victory",
    "greatvictory",
    "victorycondition",
    "victorytarget",
    "greatvictorycondition",
    "greatvictorytarget",
    "title",
    "showtitle",
    "panelmode",
    "buttonimage",
    "titleimage",
    "background",
];
const MARKER_ATTRIBUTES: &[&str] = &["name", "x", "y", "rot", "scale"];
const GLOBAL_RULE_ATTRIBUTES: &[&str] = &[
    "defaultWorldWrap",
    "defaultMaintenanceMoneyEnabled",
    "defaultMaintenanceMoneyRate",
    "defaultMaintenanceIndustryEnabled",
    "defaultMaintenanceIndustryRate",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedBattlePresentation {
    pub bytes: Vec<u8>,
    pub project: CanonicalBattlePresentationProject,
    pub changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedBattlePanelCover {
    pub battlelist_bytes: Vec<u8>,
    pub cover_path: String,
    pub cover_bytes: Vec<u8>,
    pub changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedBattleListMutation {
    pub bytes: Vec<u8>,
    pub project: CanonicalBattlePresentationProject,
    pub changed: bool,
}

#[derive(Debug)]
struct ParsedBattleList {
    project: CanonicalBattlePresentationProject,
    battle_ranges: BTreeMap<(String, u32), Range<usize>>,
    insertion_offset: usize,
    child_indent: Vec<u8>,
    closing_indent: Vec<u8>,
    inline_closing: bool,
    newline: Vec<u8>,
}

#[derive(Debug)]
struct XmlDocument {
    root: XmlElement,
    outer_extensions_present: bool,
}

#[derive(Debug)]
enum XmlNode {
    Element(XmlElement),
    Text { non_whitespace: bool },
    Extension,
}

#[derive(Debug)]
struct XmlElement {
    name: String,
    attributes: BattlePresentationSourceAttributes,
    children: Vec<XmlNode>,
    range: Range<usize>,
    closing_start: Option<usize>,
    empty: bool,
}

impl XmlElement {
    fn direct_elements(&self) -> impl Iterator<Item = &XmlElement> {
        self.children.iter().filter_map(|node| match node {
            XmlNode::Element(element) => Some(element),
            XmlNode::Text { .. } | XmlNode::Extension => None,
        })
    }

    fn has_non_element_extensions(&self) -> bool {
        self.children.iter().any(|node| match node {
            XmlNode::Text { non_whitespace } => *non_whitespace,
            XmlNode::Extension => true,
            XmlNode::Element(_) => false,
        })
    }
}

pub fn inspect_battle_presentation(
    root: &Path,
) -> Result<CanonicalBattlePresentationProject, CommandError> {
    let path = root.join(BATTLE_PRESENTATION_FILE);
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(uninitialized_project());
        }
        Err(error) => {
            return Err(invalid(format!(
                "无法读取 {} 文件身份：{error}",
                path.display()
            )));
        }
    };
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid("battlelist.xml 必须是非符号链接普通文件"));
    }
    if metadata.len() == 0 || metadata.len() > MAX_BATTLE_PRESENTATION_BYTES {
        return Err(invalid(format!(
            "battlelist.xml 大小必须为 1 到 {MAX_BATTLE_PRESENTATION_BYTES} 字节"
        )));
    }
    let bytes = fs::read(&path)
        .map_err(|error| invalid(format!("无法读取 {}：{error}", path.display())))?;
    let mut project = parse_battle_list(&bytes)?.project;
    attach_cover_assets(root, &mut project)?;
    Ok(project)
}

pub fn read_verified_battle_presentation_file(
    root: &Path,
    expected: &CanonicalBattlePresentationProject,
) -> Result<Option<Vec<u8>>, CommandError> {
    let actual = inspect_battle_presentation(root)?;
    if &actual != expected {
        return Err(working_copy_error(
            "battlelist.xml 的磁盘内容与受控资源身份不一致",
        ));
    }
    if !actual.initialized {
        return Ok(None);
    }
    fs::read(root.join(BATTLE_PRESENTATION_FILE))
        .map(Some)
        .map_err(|error| invalid(format!("无法读取已复检 battlelist.xml：{error}")))
}

pub fn read_verified_battle_presentation_files(
    root: &Path,
    expected: &CanonicalBattlePresentationProject,
) -> Result<Vec<(String, Vec<u8>)>, CommandError> {
    let actual = inspect_battle_presentation(root)?;
    if &actual != expected {
        return Err(working_copy_error(
            "战役呈现资源的磁盘内容与受控资源身份不一致",
        ));
    }
    if !actual.initialized {
        return Ok(Vec::new());
    }
    let mut files = Vec::new();
    let xml = fs::read(root.join(BATTLE_PRESENTATION_FILE))
        .map_err(|error| invalid(format!("无法读取已复检 battlelist.xml：{error}")))?;
    files.push((BATTLE_PRESENTATION_FILE.into(), xml));
    let mut paths = BTreeSet::new();
    for battle in &actual.battles {
        let Some(background) = battle.background.as_deref() else {
            continue;
        };
        let asset = battle.cover_asset.as_ref().ok_or_else(|| {
            cover_blocked(
                "BATTLE_COVER_EXPORT_BLOCKED",
                format!(
                    "战役 {} {} 的 background {background} 缺少资源投影",
                    battle.series, battle.level
                ),
            )
        })?;
        validate_cover_asset_for_export(asset, &battle.series, battle.level)?;
        if !paths.insert(asset.path.to_ascii_lowercase()) {
            continue;
        }
        let bytes = fs::read(root.join(&asset.path))
            .map_err(|error| invalid(format!("无法读取已复检战役封面 {}：{error}", asset.path)))?;
        validate_webp_cover_bytes(&bytes, &format!("战役封面 {}", asset.path))?;
        if asset.byte_length != Some(bytes.len() as u64)
            || asset.sha256.as_deref() != Some(sha256(&bytes).as_str())
        {
            return Err(working_copy_error(format!(
                "战役封面 {} 的字节身份在读取期间发生变化",
                asset.path
            )));
        }
        files.push((asset.path.clone(), bytes));
    }
    Ok(files)
}

pub fn render_battle_panel_cover_preview(
    root: &Path,
    expected: &CanonicalBattlePresentationProject,
    series: &str,
    level: u32,
) -> Result<Vec<u8>, CommandError> {
    let actual = inspect_battle_presentation(root)?;
    if &actual != expected {
        return Err(working_copy_error(
            "战役单图封面的磁盘内容与受控资源身份不一致",
        ));
    }
    let battle = actual
        .battles
        .iter()
        .find(|battle| battle.series == series && battle.level == level)
        .ok_or_else(|| cover_blocked("BATTLE_COVER_NOT_FOUND", "目标战役不存在"))?;
    let asset = battle.cover_asset.as_ref().ok_or_else(|| {
        cover_blocked(
            "BATTLE_COVER_NOT_FOUND",
            format!("战役 {series} {level} 尚未配置单图封面"),
        )
    })?;
    validate_cover_asset_for_export(asset, series, level)?;
    let byte_length = asset
        .byte_length
        .ok_or_else(|| working_copy_error("战役单图封面缺少文件长度"))?;
    let sha256 = asset
        .sha256
        .as_deref()
        .ok_or_else(|| working_copy_error("战役单图封面缺少 SHA-256"))?;
    render_exact_frozen_image_preview(FrozenImagePreviewSource {
        root,
        relative_path: &asset.path,
        expected_byte_length: byte_length,
        expected_sha256: sha256,
        expected_width: BATTLE_PANEL_COVER_WIDTH,
        expected_height: BATTLE_PANEL_COVER_HEIGHT,
        maximum_input_bytes: BATTLE_PANEL_COVER_MAX_BYTES,
        label: "战役单图封面",
    })
}

fn validate_cover_asset_for_export(
    asset: &CanonicalBattlePresentationCoverAsset,
    series: &str,
    level: u32,
) -> Result<(), CommandError> {
    let diagnostic_is_shared_only = asset
        .editing_blocked_reason
        .as_deref()
        .is_none_or(|reason| {
            reason
                .split("; ")
                .all(|entry| entry.starts_with("SHARED_REFERENCE:"))
        });
    if !asset.managed
        || !asset.available
        || asset.format.as_deref() != Some("webp")
        || asset.width != Some(BATTLE_PANEL_COVER_WIDTH)
        || asset.height != Some(BATTLE_PANEL_COVER_HEIGHT)
        || asset.byte_length.is_none()
        || asset.sha256.is_none()
        || !diagnostic_is_shared_only
    {
        return Err(cover_blocked(
            "BATTLE_COVER_EXPORT_BLOCKED",
            format!(
                "战役 {series} {level} 的封面 {} 未通过受管文件、格式、尺寸或完整性验证",
                asset.path
            ),
        ));
    }
    Ok(())
}

pub fn generate_battle_presentation_update(
    root: &Path,
    expected: &CanonicalBattlePresentationProject,
    replacement: &CanonicalBattlePresentation,
) -> Result<GeneratedBattlePresentation, CommandError> {
    let current = inspect_battle_presentation(root)?;
    if &current != expected {
        return Err(working_copy_error(
            "battlelist.xml 工作副本与注册状态不一致，已拒绝覆盖并发修改",
        ));
    }
    if !current.initialized {
        return Err(CommandError::new(
            "BATTLE_PRESENTATION_UNINITIALIZED",
            "当前工程没有 battlelist.xml，不能在缺少来源结构时创建战役呈现",
            false,
        ));
    }
    validate_battle_presentation(replacement)?;
    let key = (replacement.series.clone(), replacement.level);
    let current_battle = current
        .battles
        .iter()
        .find(|battle| battle_key(battle) == key)
        .ok_or_else(|| {
            CommandError::new(
                "UNKNOWN_BATTLE_PRESENTATION",
                format!(
                    "battlelist.xml 不包含战役 {} {}",
                    replacement.series, replacement.level
                ),
                false,
            )
            .field("battle")
        })?;
    validate_replacement_boundary(current_battle, replacement)?;
    if current_battle == replacement && current_battle.age.is_some() {
        let bytes = read_verified_battle_presentation_file(root, expected)?
            .ok_or_else(|| working_copy_error("已初始化战役呈现缺少 battlelist.xml"))?;
        return Ok(GeneratedBattlePresentation {
            bytes,
            project: current,
            changed: false,
        });
    }

    let source = fs::read(root.join(BATTLE_PRESENTATION_FILE))
        .map_err(|error| invalid(format!("无法读取 battlelist.xml：{error}")))?;
    let parsed = parse_battle_list(&source)?;
    if project_without_cover_assets(&parsed.project) != project_without_cover_assets(expected) {
        return Err(working_copy_error(
            "battlelist.xml 在生成语义修改前未通过二次身份复检",
        ));
    }
    let range = parsed
        .battle_ranges
        .get(&key)
        .ok_or_else(|| working_copy_error("战役呈现缺少已解析的来源字节范围"))?;
    let fragment = rewrite_battle_fragment(&source[range.clone()], current_battle, replacement)?;
    let mut bytes = Vec::with_capacity(
        source
            .len()
            .saturating_sub(range.len())
            .saturating_add(fragment.len()),
    );
    bytes.extend_from_slice(&source[..range.start]);
    bytes.extend_from_slice(&fragment);
    bytes.extend_from_slice(&source[range.end..]);
    if bytes.len() as u64 > MAX_BATTLE_PRESENTATION_BYTES {
        return Err(invalid("修改后的 battlelist.xml 超过 4 MiB 安全上限"));
    }
    let mut generated = parse_battle_list(&bytes)?.project;
    attach_cover_assets(root, &mut generated)?;
    verify_generated_project(&current, replacement, &generated)?;
    Ok(GeneratedBattlePresentation {
        bytes,
        project: generated,
        changed: true,
    })
}

pub fn generate_battle_global_rules_update(
    root: &Path,
    expected: &CanonicalBattlePresentationProject,
    replacement: CanonicalBattleGlobalRules,
) -> Result<GeneratedBattlePresentation, CommandError> {
    if replacement.maintenance_money_rate > 100
        || replacement.maintenance_industry_rate > 100
    {
        return Err(field_error(
            "globalRules",
            "全局资金与工业维护费率必须位于 0 到 100",
        ));
    }
    let current = inspect_battle_presentation(root)?;
    if &current != expected {
        return Err(working_copy_error(
            "battlelist.xml 工作副本与注册状态不一致，已拒绝覆盖并发修改",
        ));
    }
    if !current.initialized {
        return Err(CommandError::new(
            "BATTLE_PRESENTATION_UNINITIALIZED",
            "当前工程没有 battlelist.xml，不能保存战役全局规则",
            false,
        ));
    }
    let source = read_verified_battle_presentation_file(root, expected)?
        .ok_or_else(|| working_copy_error("已初始化战役呈现缺少 battlelist.xml"))?;
    if current.global_rules == replacement {
        return Ok(GeneratedBattlePresentation {
            bytes: source,
            project: current,
            changed: false,
        });
    }
    let bytes = rewrite_battle_global_rules(&source, replacement)?;
    let mut generated = parse_battle_list(&bytes)?.project;
    attach_cover_assets(root, &mut generated)?;
    let mut expected_generated = current.clone();
    expected_generated.global_rules = replacement;
    expected_generated.file = generated.file.clone();
    if generated != expected_generated {
        return Err(working_copy_error(
            "战役全局规则写回意外改变了 battlelist.xml 的其它领域投影",
        ));
    }
    Ok(GeneratedBattlePresentation {
        bytes,
        project: generated,
        changed: true,
    })
}

fn rewrite_battle_global_rules(
    source: &[u8],
    rules: CanonicalBattleGlobalRules,
) -> Result<Vec<u8>, CommandError> {
    let mut reader = Reader::from_reader(source);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new(Vec::with_capacity(source.len().saturating_add(160)));
    let mut root_seen = false;
    loop {
        match reader
            .read_event()
            .map_err(|error| invalid(format!("无法读取 battlelist.xml 全局规则：{error}")))?
        {
            Event::Start(start) if !root_seen && start.name().as_ref() == b"battlelist" => {
                let mut rewritten = BytesStart::new("battlelist");
                for attribute in start.attributes().with_checks(true) {
                    let attribute = attribute
                        .map_err(|error| invalid(format!("无法读取 battlelist 根属性：{error}")))?;
                    let name = std::str::from_utf8(attribute.key.as_ref())
                        .map_err(|_| invalid("battlelist 根属性名必须使用 UTF-8"))?;
                    if !GLOBAL_RULE_ATTRIBUTES.contains(&name) {
                        rewritten.push_attribute(attribute.to_owned());
                    }
                }
                let money_rate = rules.maintenance_money_rate.to_string();
                let industry_rate = rules.maintenance_industry_rate.to_string();
                if rules.world_wrap {
                    rewritten.push_attribute(("defaultWorldWrap", "1"));
                }
                if rules.maintenance_money_enabled {
                    rewritten.push_attribute(("defaultMaintenanceMoneyEnabled", "1"));
                }
                if rules.maintenance_money_rate != 10 {
                    rewritten.push_attribute(("defaultMaintenanceMoneyRate", money_rate.as_str()));
                }
                if rules.maintenance_industry_enabled {
                    rewritten.push_attribute(("defaultMaintenanceIndustryEnabled", "1"));
                }
                if rules.maintenance_industry_rate != 10 {
                    rewritten.push_attribute((
                        "defaultMaintenanceIndustryRate",
                        industry_rate.as_str(),
                    ));
                }
                writer.write_event(Event::Start(rewritten)).map_err(xml_write_error)?;
                root_seen = true;
            }
            Event::Eof => break,
            event => writer.write_event(event.into_owned()).map_err(xml_write_error)?,
        }
    }
    if !root_seen {
        return Err(invalid("battlelist.xml 缺少非空 battlelist 根节点"));
    }
    Ok(writer.into_inner())
}

pub fn generate_battle_presentation_addition(
    root: &Path,
    expected: &CanonicalBattlePresentationProject,
    addition: &CanonicalBattlePresentation,
) -> Result<GeneratedBattleListMutation, CommandError> {
    let source = verified_initialized_battle_list(root, expected)?;
    validate_lifecycle_addition(addition)?;
    let parsed = parse_battle_list(&source)?;
    let key = battle_key(addition);
    if parsed.battle_ranges.contains_key(&key) {
        return Err(lifecycle_blocked(format!(
            "battlelist.xml 已包含战役 {} {}",
            addition.series, addition.level
        )));
    }
    let mut fragment = Vec::new();
    if parsed.inline_closing {
        fragment.extend_from_slice(&parsed.newline);
    }
    fragment.extend_from_slice(&parsed.child_indent);
    let mut writer = Writer::new(Vec::new());
    writer
        .write_event(Event::Empty(battle_start(addition)?))
        .map_err(xml_write_error)?;
    fragment.extend_from_slice(&writer.into_inner());
    fragment.extend_from_slice(&parsed.newline);
    if parsed.inline_closing {
        fragment.extend_from_slice(&parsed.closing_indent);
    }
    let mut bytes = source.clone();
    bytes.splice(parsed.insertion_offset..parsed.insertion_offset, fragment);
    if bytes.len() as u64 > MAX_BATTLE_PRESENTATION_BYTES {
        return Err(lifecycle_blocked(
            "新增条目后的 battlelist.xml 超过 4 MiB 安全上限",
        ));
    }
    let mut generated = parse_battle_list(&bytes)?.project;
    attach_cover_assets(root, &mut generated)?;
    verify_battle_addition(expected, addition, &generated)?;
    Ok(GeneratedBattleListMutation {
        changed: bytes != source,
        bytes,
        project: generated,
    })
}

pub fn generate_battle_presentation_removal(
    root: &Path,
    expected: &CanonicalBattlePresentationProject,
    identity: &BattlePresentationIdentity,
) -> Result<GeneratedBattleListMutation, CommandError> {
    let source = verified_initialized_battle_list(root, expected)?;
    let parsed = parse_battle_list(&source)?;
    let key = (identity.series.to_ascii_lowercase(), identity.level);
    let range = parsed.battle_ranges.get(&key).ok_or_else(|| {
        lifecycle_blocked(format!(
            "battlelist.xml 不包含战役 {} {}",
            identity.series, identity.level
        ))
    })?;
    let mut bytes = source.clone();
    bytes.splice(range.clone(), std::iter::empty());
    let mut generated = parse_battle_list(&bytes)?.project;
    attach_cover_assets(root, &mut generated)?;
    verify_battle_removal(expected, &key, &generated)?;
    Ok(GeneratedBattleListMutation {
        bytes,
        project: generated,
        changed: true,
    })
}

pub fn generate_battle_panel_cover_update(
    root: &Path,
    expected: &CanonicalBattlePresentationProject,
    series: &str,
    level: u32,
    source_path: &Path,
) -> Result<GeneratedBattlePanelCover, CommandError> {
    let current = inspect_battle_presentation(root)?;
    if &current != expected {
        return Err(working_copy_error(
            "battlelist.xml 与受管封面资源的磁盘内容和注册状态不一致",
        ));
    }
    if !current.initialized {
        return Err(CommandError::new(
            "BATTLE_PRESENTATION_UNINITIALIZED",
            "当前工程没有 battlelist.xml，不能创建战役单图封面",
            false,
        ));
    }
    let current_battle = current
        .battles
        .iter()
        .find(|battle| battle.series == series && battle.level == level)
        .ok_or_else(|| {
            CommandError::new(
                "UNKNOWN_BATTLE_PRESENTATION",
                format!("battlelist.xml 不包含战役 {series} {level}"),
                false,
            )
            .field("battle")
        })?;
    let target = resolve_cover_target(root, &current, current_battle, series, level)?;
    let cover_bytes = generate_cover_bytes(source_path)?;
    let source = fs::read(root.join(BATTLE_PRESENTATION_FILE))
        .map_err(|error| invalid(format!("无法读取 battlelist.xml：{error}")))?;
    let parsed = parse_battle_list(&source)?;
    if project_without_cover_assets(&parsed.project) != project_without_cover_assets(&current) {
        return Err(working_copy_error(
            "battlelist.xml 在生成封面前未通过二次领域身份复检",
        ));
    }
    let key = (series.to_owned(), level);
    let range = parsed
        .battle_ranges
        .get(&key)
        .ok_or_else(|| working_copy_error("战役封面目标缺少已解析的来源字节范围"))?;
    let mut replacement = current_battle.clone();
    replacement.panel_mode = Some("image".into());
    replacement.background = Some(target.clone());
    replacement.cover_asset = None;
    validate_cover_replacement_boundary(current_battle, &replacement)?;
    let fragment = rewrite_battle_fragment(&source[range.clone()], current_battle, &replacement)?;
    let mut battlelist_bytes = Vec::with_capacity(
        source
            .len()
            .saturating_sub(range.len())
            .saturating_add(fragment.len()),
    );
    battlelist_bytes.extend_from_slice(&source[..range.start]);
    battlelist_bytes.extend_from_slice(&fragment);
    battlelist_bytes.extend_from_slice(&source[range.end..]);
    if battlelist_bytes.len() as u64 > MAX_BATTLE_PRESENTATION_BYTES {
        return Err(invalid("修改后的 battlelist.xml 超过 4 MiB 安全上限"));
    }
    let target_path = root.join(&target);
    let previous_cover = read_existing_regular_cover(&target_path)?;
    let changed = battlelist_bytes != source || previous_cover.as_deref() != Some(&cover_bytes);
    Ok(GeneratedBattlePanelCover {
        battlelist_bytes,
        cover_path: target,
        cover_bytes,
        changed,
    })
}

fn resolve_cover_target(
    root: &Path,
    project: &CanonicalBattlePresentationProject,
    current: &CanonicalBattlePresentation,
    series: &str,
    level: u32,
) -> Result<String, CommandError> {
    if let Some(asset) = current.cover_asset.as_ref() {
        if !asset.managed {
            return Err(cover_blocked(
                "BATTLE_COVER_UNMANAGED",
                "当前战役引用的单图封面不是受管 battle_cover_*.webp 文件，不能在不确认来源的情况下覆盖",
            ));
        }
        if asset
            .editing_blocked_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("SHARED_REFERENCE:"))
        {
            return Err(cover_blocked(
                "BATTLE_COVER_SHARED",
                "当前封面被多个战役共享，单独替换会意外修改其他战役；请先解除共享引用",
            ));
        }
    }
    let target = if current
        .panel_mode
        .as_deref()
        .is_some_and(|mode| mode == "image")
        && current
            .background
            .as_deref()
            .is_some_and(is_managed_cover_path)
    {
        current.background.clone().expect("background 已确认存在")
    } else {
        deterministic_cover_path(series, level)
    };
    if !is_managed_cover_path(&target) {
        return Err(cover_blocked(
            "BATTLE_COVER_UNSAFE_PATH",
            "战役封面目标路径不是安全的受管 WebP 文件名",
        ));
    }
    for battle in &project.battles {
        if battle.series == current.series && battle.level == current.level {
            continue;
        }
        if battle
            .background
            .as_deref()
            .is_some_and(|path| path.eq_ignore_ascii_case(&target))
        {
            return Err(cover_blocked(
                "BATTLE_COVER_SHARED",
                format!("目标封面 {target} 已被其他战役引用，拒绝覆盖共享资产"),
            ));
        }
    }
    let target_path = root.join(&target);
    match fs::symlink_metadata(&target_path) {
        Ok(metadata) => {
            if is_link_like(&metadata) || !metadata.is_file() {
                return Err(cover_blocked(
                    "BATTLE_COVER_PATH_CONFLICT",
                    format!("封面目标 {target} 不是可安全替换的普通文件"),
                ));
            }
            let same_current = current
                .background
                .as_deref()
                .is_some_and(|path| path.eq_ignore_ascii_case(&target));
            if !same_current {
                return Err(cover_blocked(
                    "BATTLE_COVER_PATH_CONFLICT",
                    format!("封面目标 {target} 已存在但不属于当前战役，拒绝覆盖未管理文件"),
                ));
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(CommandError::new(
                "BATTLE_COVER_READ_FAILED",
                format!("无法检查封面目标 {target}：{error}"),
                true,
            ));
        }
    }
    Ok(target)
}

fn generate_cover_bytes(source_path: &Path) -> Result<Vec<u8>, CommandError> {
    let (bytes, format) = read_external_cover(source_path)?;
    let decoded = image::load_from_memory_with_format(&bytes, format)
        .map_err(|error| cover_invalid(format!("单图封面无法被完整解码：{error}")))?;
    let source_width = decoded.width();
    let source_height = decoded.height();
    let source_ratio = source_width as f64 / source_height as f64;
    let (crop_width, crop_height) = if source_ratio > 2.0 {
        ((source_height.saturating_mul(2)).max(1), source_height)
    } else {
        (source_width, (source_width / 2).max(1))
    };
    let left = (source_width.saturating_sub(crop_width)) / 2;
    let top = (source_height.saturating_sub(crop_height)) / 2;
    let cropped = decoded.crop_imm(left, top, crop_width, crop_height);
    let resized = cropped.resize_exact(
        BATTLE_PANEL_COVER_WIDTH,
        BATTLE_PANEL_COVER_HEIGHT,
        FilterType::Lanczos3,
    );
    let mut output = Cursor::new(Vec::new());
    resized
        .write_to(&mut output, ImageFormat::WebP)
        .map_err(|error| cover_invalid(format!("无法编码单图封面 WebP：{error}")))?;
    let output = output.into_inner();
    validate_webp_cover_bytes(&output, "生成的战役单图封面")?;
    Ok(output)
}

fn read_external_cover(source_path: &Path) -> Result<(Vec<u8>, ImageFormat), CommandError> {
    let metadata = fs::symlink_metadata(source_path)
        .map_err(|error| cover_invalid(format!("无法读取待导入战役封面：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(cover_invalid("待导入战役封面必须是非符号链接普通文件"));
    }
    if metadata.len() == 0 || metadata.len() > BATTLE_PANEL_COVER_MAX_BYTES {
        return Err(cover_invalid("待导入战役封面必须非空且不超过 20 MiB"));
    }
    let canonical = fs::canonicalize(source_path)
        .map_err(|error| cover_invalid(format!("无法规范化待导入战役封面：{error}")))?;
    let bytes = fs::read(&canonical)
        .map_err(|error| cover_invalid(format!("无法读取待导入战役封面：{error}")))?;
    let extension = canonical
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| cover_invalid("待导入战役封面缺少受支持的扩展名"))?;
    let format = image::guess_format(&bytes)
        .map_err(|error| cover_invalid(format!("无法识别战役封面格式：{error}")))?;
    let extension_matches = match format {
        ImageFormat::Png => extension == "png",
        ImageFormat::Jpeg => matches!(extension.as_str(), "jpg" | "jpeg"),
        ImageFormat::WebP => extension == "webp",
        _ => false,
    };
    if !extension_matches
        || !matches!(
            format,
            ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
        )
    {
        return Err(cover_invalid(
            "战役封面只允许扩展名匹配的 PNG、JPEG 或 WebP",
        ));
    }
    let dimensions = ImageReader::with_format(Cursor::new(&bytes), format)
        .into_dimensions()
        .map_err(|error| cover_invalid(format!("无法读取战役封面尺寸：{error}")))?;
    validate_source_dimensions(dimensions.0, dimensions.1)?;
    let decoded = image::load_from_memory_with_format(&bytes, format)
        .map_err(|error| cover_invalid(format!("无法完整解码战役封面：{error}")))?;
    if (decoded.width(), decoded.height()) != dimensions {
        return Err(cover_invalid("战役封面解码尺寸与图片头不一致"));
    }
    Ok((bytes, format))
}

fn validate_source_dimensions(width: u32, height: u32) -> Result<(), CommandError> {
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or_else(|| cover_invalid("战役封面像素数量溢出"))?;
    if width == 0
        || height == 0
        || width > BATTLE_PANEL_COVER_MAX_DIMENSION
        || height > BATTLE_PANEL_COVER_MAX_DIMENSION
        || pixels > BATTLE_PANEL_COVER_MAX_PIXELS
    {
        return Err(cover_invalid("战役封面尺寸或像素数量超过安全上限"));
    }
    Ok(())
}

fn read_existing_regular_cover(path: &Path) -> Result<Option<Vec<u8>>, CommandError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(CommandError::new(
                "BATTLE_COVER_READ_FAILED",
                format!("无法检查战役封面：{error}"),
                true,
            ));
        }
    };
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(cover_invalid("战役封面必须是非符号链接普通文件"));
    }
    if metadata.len() == 0 || metadata.len() > BATTLE_PANEL_COVER_MAX_BYTES {
        return Err(cover_invalid("战役封面大小不在安全范围内"));
    }
    fs::read(path)
        .map(Some)
        .map_err(|error| cover_invalid(format!("无法读取战役封面：{error}")))
}

fn validate_webp_cover_bytes(bytes: &[u8], label: &str) -> Result<(), CommandError> {
    if bytes.is_empty() || bytes.len() as u64 > BATTLE_PANEL_COVER_MAX_BYTES {
        return Err(cover_invalid(format!("{label}为空或超过 20 MiB")));
    }
    if image::guess_format(bytes).ok() != Some(ImageFormat::WebP) {
        return Err(cover_invalid(format!("{label}的真实格式不是 WebP")));
    }
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| cover_invalid(format!("无法识别{label}的图片头：{error}")))?;
    let dimensions = reader
        .into_dimensions()
        .map_err(|error| cover_invalid(format!("无法读取{label}尺寸：{error}")))?;
    if dimensions != (BATTLE_PANEL_COVER_WIDTH, BATTLE_PANEL_COVER_HEIGHT) {
        return Err(cover_invalid(format!(
            "{label}尺寸必须是 {}x{}，实际为 {}x{}",
            BATTLE_PANEL_COVER_WIDTH, BATTLE_PANEL_COVER_HEIGHT, dimensions.0, dimensions.1
        )));
    }
    image::load_from_memory_with_format(bytes, ImageFormat::WebP)
        .map_err(|error| cover_invalid(format!("{label}无法被完整解码：{error}")))?;
    Ok(())
}

fn attach_cover_assets(
    root: &Path,
    project: &mut CanonicalBattlePresentationProject,
) -> Result<(), CommandError> {
    let mut references = BTreeMap::<String, usize>::new();
    for battle in &project.battles {
        if let Some(path) = battle
            .background
            .as_deref()
            .filter(|path| is_managed_cover_path(path))
        {
            *references.entry(path.to_ascii_lowercase()).or_default() += 1;
        }
    }
    for battle in &mut project.battles {
        let Some(path) = battle.background.as_deref() else {
            battle.cover_asset = None;
            continue;
        };
        let mut asset = inspect_cover_asset(root, path)?;
        if references
            .get(&path.to_ascii_lowercase())
            .copied()
            .unwrap_or_default()
            > 1
        {
            append_cover_reason(
                &mut asset.editing_blocked_reason,
                "SHARED_REFERENCE:该封面被多个战役引用",
            );
        }
        battle.cover_asset = Some(asset);
    }
    Ok(())
}

fn inspect_cover_asset(
    root: &Path,
    path: &str,
) -> Result<CanonicalBattlePresentationCoverAsset, CommandError> {
    let managed = is_managed_cover_path(path);
    let mut asset = CanonicalBattlePresentationCoverAsset {
        path: path.into(),
        managed,
        available: false,
        format: None,
        width: None,
        height: None,
        byte_length: None,
        sha256: None,
        editing_blocked_reason: (!managed)
            .then(|| "UNMANAGED_PATH:background 不是受管 battle_cover_*.webp 文件名".into()),
    };
    if !managed {
        return Ok(asset);
    }
    let file = root.join(path);
    let metadata = match fs::symlink_metadata(&file) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            asset.editing_blocked_reason = Some("MISSING_FILE:受管封面文件不存在".into());
            return Ok(asset);
        }
        Err(error) => {
            return Err(CommandError::new(
                "BATTLE_COVER_READ_FAILED",
                format!("无法检查战役封面 {path}：{error}"),
                true,
            ));
        }
    };
    if is_link_like(&metadata) || !metadata.is_file() {
        asset.editing_blocked_reason = Some("INVALID_FILE:受管封面不是普通文件".into());
        return Ok(asset);
    }
    asset.byte_length = Some(metadata.len());
    if metadata.len() == 0 || metadata.len() > BATTLE_PANEL_COVER_MAX_BYTES {
        asset.editing_blocked_reason = Some("INVALID_FILE:受管封面大小超过安全范围".into());
        return Ok(asset);
    }
    let bytes = fs::read(&file).map_err(|error| {
        CommandError::new(
            "BATTLE_COVER_READ_FAILED",
            format!("无法读取战役封面 {path}：{error}"),
            true,
        )
    })?;
    asset.available = true;
    asset.sha256 = Some(sha256(&bytes));
    let format = image::guess_format(&bytes).ok();
    asset.format = format.map(image_format_name);
    if format != Some(ImageFormat::WebP) {
        asset.editing_blocked_reason = Some("INVALID_WEBP:受管封面的真实格式不是 WebP".into());
        return Ok(asset);
    }
    let dimensions =
        match ImageReader::with_format(Cursor::new(&bytes), ImageFormat::WebP).into_dimensions() {
            Ok(dimensions) => dimensions,
            Err(_) => {
                asset.editing_blocked_reason = Some("INVALID_WEBP:受管封面无法读取尺寸".into());
                return Ok(asset);
            }
        };
    asset.width = Some(dimensions.0);
    asset.height = Some(dimensions.1);
    if let Err(error) = validate_source_dimensions(dimensions.0, dimensions.1) {
        asset.editing_blocked_reason = Some(format!("INVALID_DIMENSIONS:{}", error.message));
        return Ok(asset);
    }
    if dimensions != (BATTLE_PANEL_COVER_WIDTH, BATTLE_PANEL_COVER_HEIGHT) {
        asset.editing_blocked_reason = Some(format!(
            "COVER_DIMENSIONS:受管封面必须是 {}x{}",
            BATTLE_PANEL_COVER_WIDTH, BATTLE_PANEL_COVER_HEIGHT
        ));
        return Ok(asset);
    }
    let decoded = match image::load_from_memory_with_format(&bytes, ImageFormat::WebP) {
        Ok(decoded) => decoded,
        Err(_) => {
            asset.editing_blocked_reason = Some("INVALID_WEBP:受管封面无法被完整解码".into());
            return Ok(asset);
        }
    };
    if (decoded.width(), decoded.height()) != dimensions {
        asset.editing_blocked_reason = Some("INVALID_WEBP:受管封面解码尺寸与图片头不一致".into());
    }
    Ok(asset)
}

fn append_cover_reason(reason: &mut Option<String>, addition: &str) {
    match reason {
        Some(current) => {
            if !current.contains(addition) {
                current.push_str("; ");
                current.push_str(addition);
            }
        }
        None => *reason = Some(addition.into()),
    }
}

fn is_managed_cover_path(path: &str) -> bool {
    if path.trim() != path || path.is_empty() || path.len() > 128 {
        return false;
    }
    if path.contains('/') || path.contains('\\') {
        return false;
    }
    let normalized = path.to_ascii_lowercase();
    let prefix = "battle_cover_";
    let Some(stem) = normalized.strip_suffix(".webp") else {
        return false;
    };
    stem.len() > prefix.len()
        && stem.starts_with(prefix)
        && stem
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
}

fn deterministic_cover_path(series: &str, level: u32) -> String {
    let mut normalized = String::new();
    for byte in series.bytes() {
        if byte.is_ascii_alphanumeric() {
            normalized.push(byte.to_ascii_lowercase() as char);
        } else if byte == b'-' || byte == b'_' {
            normalized.push('_');
        }
    }
    if normalized.is_empty() {
        normalized.push_str("battle");
    }
    format!("battle_cover_{normalized}_{level:02}.webp")
}

fn image_format_name(format: ImageFormat) -> String {
    match format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpeg",
        ImageFormat::WebP => "webp",
        _ => "other",
    }
    .into()
}

fn cover_invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_BATTLE_PANEL_COVER", message, false)
}

fn cover_blocked(code: &str, message: impl Into<String>) -> CommandError {
    CommandError::new(code, message, false).field("battle.coverAsset")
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

pub fn validate_battle_presentation(
    battle: &CanonicalBattlePresentation,
) -> Result<(), CommandError> {
    let parsed_key = parse_battle_name(&battle.name).ok_or_else(|| {
        field_error(
            "battle.name",
            "战役 name 必须匹配“小写系列 空格 正整数”，系列可包含连字符",
        )
    })?;
    if parsed_key != battle_key(battle) {
        return Err(field_error(
            "battle.name",
            "战役 name 与 series/level 身份不一致",
        ));
    }
    validate_optional_integer(&battle.center_x, "battle.centerX", -100_000, 100_000, true)?;
    validate_optional_decimal(
        &battle.display_order,
        "battle.displayOrder",
        -1_000_000_000.0,
        1_000_000_000.0,
    )?;
    validate_optional_integer(&battle.center_y, "battle.centerY", -100_000, 100_000, true)?;
    validate_optional_integer(&battle.age_x, "battle.ageX", -100_000, 100_000, true)?;
    validate_optional_integer(&battle.age_y, "battle.ageY", -100_000, 100_000, true)?;
    validate_optional_integer(&battle.victory, "battle.victory", 1, 100_000, false)?;
    validate_optional_integer(
        &battle.great_victory,
        "battle.greatVictory",
        1,
        100_000,
        false,
    )?;
    let victory_turns = battle
        .victory
        .as_deref()
        .and_then(|value| value.trim().parse::<i64>().ok());
    let great_victory_turns = battle
        .great_victory
        .as_deref()
        .and_then(|value| value.trim().parse::<i64>().ok());
    if let (Some(victory_turns), Some(great_victory_turns)) =
        (victory_turns, great_victory_turns)
    {
        if great_victory_turns > victory_turns {
            return Err(field_error(
                "battle.greatVictory",
                "重大胜利回合数不能大于初始胜利回合数",
            ));
        }
    }
    validate_victory_condition(
        battle.victory_condition,
        battle.victory_target.as_deref(),
        false,
        "battle.victoryCondition",
    )?;
    validate_victory_condition(
        battle.great_victory_condition,
        battle.great_victory_target.as_deref(),
        true,
        "battle.greatVictoryCondition",
    )?;
    validate_optional_text(&battle.age, "battle.age", 64)?;
    validate_optional_text(&battle.title, "battle.title", 512)?;
    validate_optional_text(&battle.button_image, "battle.buttonImage", 260)?;
    validate_optional_text(&battle.title_image, "battle.titleImage", 260)?;
    validate_optional_text(&battle.background, "battle.background", 260)?;
    validate_optional_text(&battle.panel_mode, "battle.panelMode", 64)?;
    if battle.panel_mode.as_deref() == Some("image") && battle.background.is_none() {
        return Err(field_error(
            "battle.panelMode",
            "image 面板模式必须同时引用单图封面",
        ));
    }
    validate_source_attributes(&battle.source_attributes, BATTLE_ATTRIBUTES, "battle")?;
    validate_marker_list(&battle.flags, "flag")?;
    validate_marker_list(&battle.arrows, "arrow")?;
    Ok(())
}

fn validate_victory_condition(
    kind: CanonicalBattleVictoryConditionType,
    target: Option<&str>,
    great: bool,
    field: &str,
) -> Result<(), CommandError> {
    if !great && kind == CanonicalBattleVictoryConditionType::TurnLimit {
        return Err(field_error(field, "普通胜利目标不能使用回合阈值；回合数只负责失败期限"));
    }
    let requires_target = matches!(
        kind,
        CanonicalBattleVictoryConditionType::OccupyArea
            | CanonicalBattleVictoryConditionType::DefeatArmy
    );
    if !requires_target {
        if target.is_some() {
            return Err(field_error(field, "当前胜利条件类型不能携带目标"));
        }
        return Ok(());
    }
    let target = target.ok_or_else(|| field_error(field, "当前胜利条件缺少目标"))?;
    if target.trim() != target || target.is_empty() || target.len() > 64 || !target.is_ascii() {
        return Err(field_error(field, "胜利条件目标必须是 1 到 64 字节的规范 ASCII 标识"));
    }
    match kind {
        CanonicalBattleVictoryConditionType::OccupyArea => {
            let area = target
                .parse::<u32>()
                .map_err(|_| field_error(field, "占领目标必须是规范地块 ID"))?;
            if target != area.to_string() {
                return Err(field_error(field, "占领目标必须使用规范十进制地块 ID"));
            }
        }
        CanonicalBattleVictoryConditionType::DefeatArmy => {
            if !domain::valid_army_instance_identity(target) {
                return Err(field_error(field, "兵模目标必须是有效的驻军实例身份"));
            }
            if !target.starts_with("area:") { return Ok(()); }
            let parts = target.split(':').collect::<Vec<_>>();
            if parts.len() != 4 || parts[0] != "area" || parts[2] != "army" {
                return Err(field_error(field, "兵模目标必须匹配 area:<地块>:army:<序号>"));
            }
            let area = parts[1]
                .parse::<u32>()
                .map_err(|_| field_error(field, "兵模目标地块无效"))?;
            let army = parts[3]
                .parse::<u32>()
                .map_err(|_| field_error(field, "兵模目标序号无效"))?;
            if parts[1] != area.to_string() || parts[3] != army.to_string() {
                return Err(field_error(field, "兵模目标必须使用规范十进制标识"));
            }
        }
        CanonicalBattleVictoryConditionType::EliminateEnemies
        | CanonicalBattleVictoryConditionType::TurnLimit => unreachable!(),
    }
    Ok(())
}



mod parser;
mod rewrite;
mod validation;
mod verification;

use parser::*;
use rewrite::*;
use validation::*;
use verification::*;
