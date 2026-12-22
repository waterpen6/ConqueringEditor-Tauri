use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::ErrorKind,
    ops::Range,
    path::Path,
};

use domain::{
    CanonicalConquestCountrySelectStyle, CanonicalConquestListEntry, CanonicalConquestListFile,
    CanonicalConquestListProject, CanonicalScenarioGlobalRules, CommandError,
    ConquestListSourceAttributes,
};
use quick_xml::{events::BytesStart, events::Event, Reader, Writer, XmlVersion};
use sha2::{Digest, Sha256};

pub const CONQUEST_LIST_FILE: &str = "conquestlist.xml";

const MAX_CONQUEST_LIST_BYTES: u64 = 4 * 1024 * 1024;
const MAX_XML_ELEMENTS: usize = 100_000;
const MAX_XML_DEPTH: usize = 64;
const MAX_ATTRIBUTE_NAME_BYTES: usize = 128;
const MAX_ATTRIBUTE_VALUE_BYTES: usize = 4_096;
const GLOBAL_RULE_ATTRIBUTES: &[&str] = &[
    "defaultWorldWrap",
    "defaultMaintenanceMoneyEnabled",
    "defaultMaintenanceMoneyRate",
    "defaultMaintenanceIndustryEnabled",
    "defaultMaintenanceIndustryRate",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedConquestList {
    pub bytes: Vec<u8>,
    pub project: CanonicalConquestListProject,
    pub changed: bool,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConquestListMapReferenceSafety {
    pub root_extensions_present: bool,
    pub entry_display_indexes: BTreeSet<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConquestListMapReplacementInspection {
    pub project: CanonicalConquestListProject,
    pub map_reference_safety: ConquestListMapReferenceSafety,
}

#[derive(Debug)]
struct ParsedConquestList {
    project: CanonicalConquestListProject,
    map_reference_safety: ConquestListMapReferenceSafety,
    entry_ranges: BTreeMap<u32, Range<usize>>,
    insertion_offset: usize,
    child_indent: Vec<u8>,
    closing_indent: Vec<u8>,
    inline_closing: bool,
    newline: Vec<u8>,
}

#[derive(Debug)]
struct XmlElement {
    name: String,
    attributes: ConquestListSourceAttributes,
    direct_battles: Vec<XmlElement>,
    source_extensions_present: bool,
    map_reference_extensions_present: bool,
    range: Range<usize>,
    closing_start: Option<usize>,
}

pub fn inspect_conquest_list(root: &Path) -> Result<CanonicalConquestListProject, CommandError> {
    Ok(inspect_conquest_list_for_map_replacement(root)?.project)
}

pub fn inspect_conquest_list_for_map_replacement(
    root: &Path,
) -> Result<ConquestListMapReplacementInspection, CommandError> {
    let Some(bytes) = read_conquest_list_source(root)? else {
        return Ok(ConquestListMapReplacementInspection {
            project: uninitialized_project(),
            map_reference_safety: ConquestListMapReferenceSafety::default(),
        });
    };
    let parsed = parse_conquest_list(&bytes)?;
    Ok(ConquestListMapReplacementInspection {
        project: project_with_file(parsed.project, &bytes),
        map_reference_safety: parsed.map_reference_safety,
    })
}

fn read_conquest_list_source(root: &Path) -> Result<Option<Vec<u8>>, CommandError> {
    let root = canonical_assets_root(root)?;
    let path = root.join(CONQUEST_LIST_FILE);
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(invalid(format!("无法读取 conquestlist.xml：{error}"))),
    };
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(invalid("conquestlist.xml 必须是非链接普通文件"));
    }
    if metadata.len() == 0 || metadata.len() > MAX_CONQUEST_LIST_BYTES {
        return Err(invalid("conquestlist.xml 大小必须为 1 到 4 MiB"));
    }
    let canonical = fs::canonicalize(&path)
        .map_err(|error| invalid(format!("无法解析 conquestlist.xml：{error}")))?;
    if canonical.parent() != Some(root.as_path()) {
        return Err(invalid("conquestlist.xml 越出受控 assets 根目录"));
    }
    let bytes = fs::read(&canonical)
        .map_err(|error| invalid(format!("无法读取 conquestlist.xml：{error}")))?;
    let final_metadata = fs::symlink_metadata(&path)
        .map_err(|error| invalid(format!("无法复检 conquestlist.xml：{error}")))?;
    let final_canonical = fs::canonicalize(&path)
        .map_err(|error| invalid(format!("无法复检 conquestlist.xml 路径：{error}")))?;
    if is_link_like(&final_metadata)
        || !final_metadata.is_file()
        || final_metadata.len() != bytes.len() as u64
        || final_canonical != canonical
    {
        return Err(invalid("conquestlist.xml 在读取过程中发生变化"));
    }
    Ok(Some(bytes))
}

pub fn read_verified_conquest_list_files(
    root: &Path,
    expected: &CanonicalConquestListProject,
) -> Result<Vec<(String, Vec<u8>)>, CommandError> {
    if !expected.initialized {
        if inspect_conquest_list(root)? != *expected {
            return Err(working_copy_error(
                "征服列表工作副本与未初始化注册状态不一致",
            ));
        }
        return Ok(Vec::new());
    }
    let actual = inspect_conquest_list(root)?;
    if actual != *expected {
        return Err(working_copy_error(
            "conquestlist.xml 的磁盘内容与受控注册状态不一致",
        ));
    }
    let bytes = fs::read(root.join(CONQUEST_LIST_FILE))
        .map_err(|error| invalid(format!("无法读取已复检 conquestlist.xml：{error}")))?;
    let expected_file = expected
        .file
        .as_ref()
        .ok_or_else(|| working_copy_error("已初始化征服列表缺少文件合同"))?;
    if bytes.len() as u64 != expected_file.byte_length
        || format!("{:x}", Sha256::digest(&bytes)) != expected_file.sha256
    {
        return Err(working_copy_error(
            "conquestlist.xml 在领域复检与字节读取之间发生变化",
        ));
    }
    Ok(vec![(CONQUEST_LIST_FILE.into(), bytes)])
}

pub fn generate_conquest_list_addition(
    root: &Path,
    expected: &CanonicalConquestListProject,
    display_index: u32,
) -> Result<GeneratedConquestList, CommandError> {
    if display_index == 0 {
        return Err(mutation_blocked("征服显示序号必须大于 0"));
    }
    let source = verified_initialized_source(root, expected)?;
    let parsed = parse_conquest_list(&source)?;
    if parsed.entry_ranges.contains_key(&display_index) {
        return Err(mutation_blocked(format!(
            "conquestlist.xml 已包含 conquest {display_index}"
        )));
    }
    let mut fragment = Vec::new();
    if parsed.inline_closing {
        fragment.extend_from_slice(&parsed.newline);
    }
    fragment.extend_from_slice(&parsed.child_indent);
    fragment.extend_from_slice(
        format!(
            "<battle name=\"conquest {display_index}\" centerx=\"0\" centery=\"0\"/>"
        )
        .as_bytes(),
    );
    fragment.extend_from_slice(&parsed.newline);
    if parsed.inline_closing {
        fragment.extend_from_slice(&parsed.closing_indent);
    }
    let mut bytes = source.clone();
    bytes.splice(parsed.insertion_offset..parsed.insertion_offset, fragment);
    if bytes.len() as u64 > MAX_CONQUEST_LIST_BYTES {
        return Err(mutation_blocked(
            "新增条目后的 conquestlist.xml 超过 4 MiB 安全上限",
        ));
    }

    let generated = project_with_file(parse_conquest_list(&bytes)?.project, &bytes);
    verify_conquest_addition(expected, &generated, display_index)?;
    Ok(GeneratedConquestList {
        changed: bytes != source,
        bytes,
        project: generated,
    })
}

pub fn generate_conquest_list_removal(
    root: &Path,
    expected: &CanonicalConquestListProject,
    display_index: u32,
) -> Result<GeneratedConquestList, CommandError> {
    let source = verified_initialized_source(root, expected)?;
    let parsed = parse_conquest_list(&source)?;
    let range = parsed.entry_ranges.get(&display_index).ok_or_else(|| {
        mutation_blocked(format!(
            "conquestlist.xml 不包含 conquest {display_index}"
        ))
    })?;
    let mut bytes = source.clone();
    bytes.splice(range.clone(), std::iter::empty());
    let generated = project_with_file(parse_conquest_list(&bytes)?.project, &bytes);
    verify_conquest_removal(expected, &generated, display_index)?;
    Ok(GeneratedConquestList {
        changed: true,
        bytes,
        project: generated,
    })
}

pub fn generate_conquest_global_rules_update(
    root: &Path,
    expected: &CanonicalConquestListProject,
    replacement: CanonicalScenarioGlobalRules,
) -> Result<GeneratedConquestList, CommandError> {
    if replacement.maintenance_money_rate > 100
        || replacement.maintenance_industry_rate > 100
    {
        return Err(mutation_blocked(
            "征服全局资金与工业维护费率必须位于 0 到 100",
        ));
    }
    let source = verified_initialized_source(root, expected)?;
    let current = project_with_file(parse_conquest_list(&source)?.project, &source);
    if &current != expected {
        return Err(working_copy_error(
            "conquestlist.xml 工作副本与注册状态不一致，已拒绝覆盖并发修改",
        ));
    }
    if current.global_rules == replacement {
        return Ok(GeneratedConquestList {
            bytes: source,
            project: current,
            changed: false,
        });
    }
    let bytes = rewrite_conquest_global_rules(&source, replacement)?;
    let generated = project_with_file(parse_conquest_list(&bytes)?.project, &bytes);
    let mut expected_generated = current;
    expected_generated.global_rules = replacement;
    expected_generated.file = generated.file.clone();
    if generated != expected_generated {
        return Err(working_copy_error(
            "征服全局规则写回意外改变了 conquestlist.xml 的其它领域投影",
        ));
    }
    Ok(GeneratedConquestList {
        bytes,
        project: generated,
        changed: true,
    })
}

pub fn generate_conquest_display_order_update(
    root: &Path,
    expected: &CanonicalConquestListProject,
    display_index: u32,
    display_order: String,
) -> Result<GeneratedConquestList, CommandError> {
    let display_order = display_order.trim().to_owned();
    if display_order.is_empty() || display_order.len() > 128 {
        return Err(mutation_blocked(
            "征服显示顺序字符串长度必须为 1 到 128 字节",
        ));
    }
    let parsed_order = display_order
        .parse::<f64>()
        .map_err(|_| mutation_blocked("征服显示顺序必须是有限数字"))?;
    if !parsed_order.is_finite() {
        return Err(mutation_blocked("征服显示顺序必须是有限数字"));
    }
    let source = verified_initialized_source(root, expected)?;
    let parsed = parse_conquest_list(&source)?;
    let current = project_with_file(parsed.project.clone(), &source);
    if &current != expected {
        return Err(working_copy_error(
            "conquestlist.xml 工作副本与注册状态不一致，已拒绝覆盖并发修改",
        ));
    }
    let current_entry = current
        .entries
        .iter()
        .find(|entry| entry.display_index == display_index)
        .ok_or_else(|| {
            mutation_blocked(format!(
                "conquestlist.xml 不包含 conquest {display_index}"
            ))
        })?;
    if current_entry.display_order.as_deref() == Some(display_order.as_str()) {
        return Ok(GeneratedConquestList {
            bytes: source,
            project: current,
            changed: false,
        });
    }
    let range = parsed.entry_ranges.get(&display_index).ok_or_else(|| {
        working_copy_error("征服条目缺少已解析的来源字节范围")
    })?;
    let fragment = rewrite_conquest_display_order(&source[range.clone()], &display_order)?;
    let mut bytes = Vec::with_capacity(
        source
            .len()
            .saturating_sub(range.len())
            .saturating_add(fragment.len()),
    );
    bytes.extend_from_slice(&source[..range.start]);
    bytes.extend_from_slice(&fragment);
    bytes.extend_from_slice(&source[range.end..]);
    if bytes.len() as u64 > MAX_CONQUEST_LIST_BYTES {
        return Err(mutation_blocked(
            "写回显示顺序后的 conquestlist.xml 超过 4 MiB 安全上限",
        ));
    }

    let generated = project_with_file(parse_conquest_list(&bytes)?.project, &bytes);
    let mut expected_generated = current;
    let target = expected_generated
        .entries
        .iter_mut()
        .find(|entry| entry.display_index == display_index)
        .ok_or_else(|| working_copy_error("征服显示顺序目标在规范投影中丢失"))?;
    target.display_order = Some(display_order);
    expected_generated.file = generated.file.clone();
    if generated != expected_generated {
        return Err(working_copy_error(
            "征服显示顺序写回意外改变了 conquestlist.xml 的其它领域投影",
        ));
    }
    Ok(GeneratedConquestList {
        bytes,
        project: generated,
        changed: true,
    })
}

pub fn generate_conquest_country_select_style_update(
    root: &Path,
    expected: &CanonicalConquestListProject,
    display_index: u32,
    style: CanonicalConquestCountrySelectStyle,
) -> Result<GeneratedConquestList, CommandError> {
    let source = verified_initialized_source(root, expected)?;
    let parsed = parse_conquest_list(&source)?;
    let current = project_with_file(parsed.project.clone(), &source);
    if &current != expected {
        return Err(working_copy_error(
            "conquestlist.xml 工作副本与注册状态不一致，已拒绝覆盖并发修改",
        ));
    }
    let current_entry = current
        .entries
        .iter()
        .find(|entry| entry.display_index == display_index)
        .ok_or_else(|| mutation_blocked(format!("conquestlist.xml 不包含 conquest {display_index}")))?;
    if current_entry.country_select_style == style {
        return Ok(GeneratedConquestList {
            bytes: source,
            project: current,
            changed: false,
        });
    }
    let range = parsed.entry_ranges.get(&display_index).ok_or_else(|| {
        working_copy_error("征服条目缺少已解析的来源字节范围")
    })?;
    let fragment = rewrite_conquest_country_select_style(&source[range.clone()], style)?;
    let mut bytes = Vec::with_capacity(
        source.len().saturating_sub(range.len()).saturating_add(fragment.len()),
    );
    bytes.extend_from_slice(&source[..range.start]);
    bytes.extend_from_slice(&fragment);
    bytes.extend_from_slice(&source[range.end..]);
    if bytes.len() as u64 > MAX_CONQUEST_LIST_BYTES {
        return Err(mutation_blocked(
            "写回选国页面样式后的 conquestlist.xml 超过 4 MiB 安全上限",
        ));
    }
    let generated = project_with_file(parse_conquest_list(&bytes)?.project, &bytes);
    let mut expected_generated = current;
    let target = expected_generated
        .entries
        .iter_mut()
        .find(|entry| entry.display_index == display_index)
        .ok_or_else(|| working_copy_error("选国页面样式目标在规范投影中丢失"))?;
    target.country_select_style = style;
    expected_generated.file = generated.file.clone();
    if generated != expected_generated {
        return Err(working_copy_error(
            "选国页面样式写回意外改变了 conquestlist.xml 的其它领域投影",
        ));
    }
    Ok(GeneratedConquestList {
        bytes,
        project: generated,
        changed: true,
    })
}

fn rewrite_conquest_country_select_style(
    fragment: &[u8],
    style: CanonicalConquestCountrySelectStyle,
) -> Result<Vec<u8>, CommandError> {
    let mut reader = Reader::from_reader(fragment);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new(Vec::with_capacity(fragment.len().saturating_add(32)));
    let mut depth = 0usize;
    let mut root_seen = false;
    loop {
        match reader
            .read_event()
            .map_err(|error| invalid(format!("无法读取征服条目片段：{error}")))?
        {
            Event::Start(start) if depth == 0 && start.name().as_ref() == b"battle" => {
                writer
                    .write_event(Event::Start(rewrite_country_select_style_start(start, style)?))
                    .map_err(|error| invalid(format!("无法写回选国页面样式：{error}")))?;
                root_seen = true;
                depth = 1;
            }
            Event::Empty(start) if depth == 0 && start.name().as_ref() == b"battle" => {
                writer
                    .write_event(Event::Empty(rewrite_country_select_style_start(start, style)?))
                    .map_err(|error| invalid(format!("无法写回选国页面样式：{error}")))?;
                root_seen = true;
            }
            Event::Start(start) => {
                writer
                    .write_event(Event::Start(start))
                    .map_err(|error| invalid(format!("无法写回征服条目：{error}")))?;
                depth = depth.saturating_add(1);
            }
            Event::Empty(start) => writer
                .write_event(Event::Empty(start))
                .map_err(|error| invalid(format!("无法写回征服条目：{error}")))?,
            Event::End(end) => {
                if depth == 0 {
                    return Err(invalid("征服条目片段的结束标签不平衡"));
                }
                depth -= 1;
                writer
                    .write_event(Event::End(end))
                    .map_err(|error| invalid(format!("无法写回征服条目：{error}")))?;
            }
            Event::Eof => break,
            event => writer
                .write_event(event)
                .map_err(|error| invalid(format!("无法写回征服条目：{error}")))?,
        }
    }
    if !root_seen || depth != 0 {
        return Err(invalid("征服条目片段结构不完整"));
    }
    Ok(writer.into_inner())
}

fn rewrite_country_select_style_start(
    start: BytesStart<'_>,
    style: CanonicalConquestCountrySelectStyle,
) -> Result<BytesStart<'static>, CommandError> {
    let mut rewritten = BytesStart::new("battle");
    for attribute in start.attributes().with_checks(true) {
        let attribute = attribute
            .map_err(|error| invalid(format!("征服条目属性无效：{error}")))?;
        if attribute.key.as_ref() != b"countryselectstyle" {
            rewritten.push_attribute(attribute.to_owned());
        }
    }
    if matches!(style, CanonicalConquestCountrySelectStyle::New) {
        rewritten.push_attribute(("countryselectstyle", "new"));
    }
    Ok(rewritten.into_owned())
}

fn rewrite_conquest_display_order(
    fragment: &[u8],
    display_order: &str,
) -> Result<Vec<u8>, CommandError> {
    let mut reader = Reader::from_reader(fragment);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new(Vec::with_capacity(fragment.len().saturating_add(48)));
    let mut depth = 0usize;
    let mut root_seen = false;
    loop {
        match reader
            .read_event()
            .map_err(|error| invalid(format!("无法读取征服条目片段：{error}")))?
        {
            Event::Start(start) if depth == 0 && start.name().as_ref() == b"battle" => {
                writer
                    .write_event(Event::Start(rewrite_display_order_start(
                        start,
                        display_order,
                    )?))
                    .map_err(|error| invalid(format!("无法写回征服显示顺序：{error}")))?;
                root_seen = true;
                depth = 1;
            }
            Event::Empty(start) if depth == 0 && start.name().as_ref() == b"battle" => {
                writer
                    .write_event(Event::Empty(rewrite_display_order_start(
                        start,
                        display_order,
                    )?))
                    .map_err(|error| invalid(format!("无法写回征服显示顺序：{error}")))?;
                root_seen = true;
            }
            Event::Start(start) => {
                writer
                    .write_event(Event::Start(start))
                    .map_err(|error| invalid(format!("无法写回征服条目：{error}")))?;
                depth = depth.saturating_add(1);
            }
            Event::Empty(start) => writer
                .write_event(Event::Empty(start))
                .map_err(|error| invalid(format!("无法写回征服条目：{error}")))?,
            Event::End(end) => {
                if depth == 0 {
                    return Err(invalid("征服条目片段的结束标签不平衡"));
                }
                depth -= 1;
                writer
                    .write_event(Event::End(end))
                    .map_err(|error| invalid(format!("无法写回征服条目：{error}")))?;
            }
            Event::Eof => break,
            event => writer
                .write_event(event)
                .map_err(|error| invalid(format!("无法写回征服条目：{error}")))?,
        }
    }
    if !root_seen || depth != 0 {
        return Err(invalid("征服条目片段结构不完整"));
    }
    Ok(writer.into_inner())
}

fn rewrite_display_order_start(
    start: BytesStart<'_>,
    display_order: &str,
) -> Result<BytesStart<'static>, CommandError> {
    let mut rewritten = BytesStart::new("battle");
    for attribute in start.attributes().with_checks(true) {
        let attribute = attribute
            .map_err(|error| invalid(format!("征服条目属性无效：{error}")))?;
        if attribute.key.as_ref() != b"displayorder" {
            rewritten.push_attribute(attribute.to_owned());
        }
    }
    rewritten.push_attribute(("displayorder", display_order));
    Ok(rewritten.into_owned())
}

fn rewrite_conquest_global_rules(
    source: &[u8],
    rules: CanonicalScenarioGlobalRules,
) -> Result<Vec<u8>, CommandError> {
    let mut reader = Reader::from_reader(source);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new(Vec::with_capacity(source.len().saturating_add(160)));
    let mut root_seen = false;
    loop {
        match reader
            .read_event()
            .map_err(|error| invalid(format!("无法读取 conquestlist.xml 全局规则：{error}")))?
        {
            Event::Start(start) if !root_seen && start.name().as_ref() == b"battlelist" => {
                let mut rewritten = BytesStart::new("battlelist");
                for attribute in start.attributes().with_checks(true) {
                    let attribute = attribute.map_err(|error| {
                        invalid(format!("无法读取 conquestlist 根属性：{error}"))
                    })?;
                    let name = std::str::from_utf8(attribute.key.as_ref())
                        .map_err(|_| invalid("conquestlist 根属性名必须使用 UTF-8"))?;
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
                writer
                    .write_event(Event::Start(rewritten))
                    .map_err(|error| invalid(format!("无法写回 conquestlist.xml：{error}")))?;
                root_seen = true;
            }
            Event::Eof => break,
            event => writer
                .write_event(event.into_owned())
                .map_err(|error| invalid(format!("无法写回 conquestlist.xml：{error}")))?,
        }
    }
    if !root_seen {
        return Err(invalid("conquestlist.xml 缺少非空 battlelist 根节点"));
    }
    let bytes = writer.into_inner();
    if bytes.len() as u64 > MAX_CONQUEST_LIST_BYTES {
        return Err(mutation_blocked(
            "写回全局规则后的 conquestlist.xml 超过 4 MiB 安全上限",
        ));
    }
    Ok(bytes)
}

fn verified_initialized_source(
    root: &Path,
    expected: &CanonicalConquestListProject,
) -> Result<Vec<u8>, CommandError> {
    if !expected.initialized {
        return Err(mutation_blocked(
            "当前工程没有 conquestlist.xml；场景生命周期禁止隐式创建来源清单",
        ));
    }
    let files = read_verified_conquest_list_files(root, expected)?;
    let [(file_name, bytes)] = files.as_slice() else {
        return Err(working_copy_error(
            "已初始化征服列表没有返回唯一受控 XML 文件",
        ));
    };
    if file_name != CONQUEST_LIST_FILE {
        return Err(working_copy_error("征服列表受控文件身份发生变化"));
    }
    Ok(bytes.clone())
}

fn parse_conquest_list(bytes: &[u8]) -> Result<ParsedConquestList, CommandError> {
    if bytes.is_empty() || bytes.len() as u64 > MAX_CONQUEST_LIST_BYTES {
        return Err(invalid("conquestlist.xml 大小不在安全范围内"));
    }
    std::str::from_utf8(bytes).map_err(|_| invalid("conquestlist.xml 必须使用 UTF-8 编码"))?;
    let (source, base_offset) = if let Some(source) = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]) {
        (source, 3usize)
    } else {
        (bytes, 0usize)
    };
    let mut reader = Reader::from_reader(source);
    reader.config_mut().trim_text(false);
    let mut stack = Vec::<XmlElement>::new();
    let mut root = None;
    let mut element_count = 0usize;
    let mut declaration_seen = false;
    let mut outer_extensions_present = false;

    loop {
        let event_start = base_offset.saturating_add(reader.buffer_position() as usize);
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法解析 conquestlist.xml：{error}")))?;
        let event_end = base_offset.saturating_add(reader.buffer_position() as usize);
        match event {
            Event::Start(start) => {
                element_count = element_count.saturating_add(1);
                if element_count > MAX_XML_ELEMENTS || stack.len() >= MAX_XML_DEPTH {
                    return Err(invalid(
                        "conquestlist.xml 的元素数量或嵌套深度超过安全上限",
                    ));
                }
                stack.push(xml_element(
                    &reader,
                    &start,
                    event_start..event_end,
                    None,
                )?);
            }
            Event::Empty(start) => {
                element_count = element_count.saturating_add(1);
                if element_count > MAX_XML_ELEMENTS {
                    return Err(invalid("conquestlist.xml 的元素数量超过安全上限"));
                }
                append_element(
                    &mut stack,
                    &mut root,
                    xml_element(&reader, &start, event_start..event_end, None)?,
                )?;
            }
            Event::End(end) => {
                let mut element = stack
                    .pop()
                    .ok_or_else(|| invalid("conquestlist.xml 的结束标签不平衡"))?;
                if element.name.as_bytes() != end.name().as_ref() {
                    return Err(invalid("conquestlist.xml 的结束标签与起始标签不一致"));
                }
                element.range.end = event_end;
                element.closing_start = Some(event_start);
                append_element(&mut stack, &mut root, element)?;
            }
            Event::Text(text) => {
                let value = std::str::from_utf8(text.as_ref())
                    .map_err(|_| invalid("conquestlist.xml 文本不是 UTF-8"))?;
                if !value.trim().is_empty() {
                    if let Some(parent) = stack.last_mut() {
                        parent.source_extensions_present = true;
                        parent.map_reference_extensions_present = true;
                    } else {
                        return Err(invalid(
                            "conquestlist.xml 根元素外只能包含空白、注释或处理指令",
                        ));
                    }
                }
            }
            Event::CData(_) => {
                if let Some(parent) = stack.last_mut() {
                    parent.source_extensions_present = true;
                    parent.map_reference_extensions_present = true;
                } else {
                    return Err(invalid("conquestlist.xml 根元素外禁止 CDATA"));
                }
            }
            Event::Comment(_) | Event::PI(_) => {
                if let Some(parent) = stack.last_mut() {
                    parent.source_extensions_present = true;
                } else {
                    outer_extensions_present = true;
                }
            }
            Event::Decl(_) => {
                if declaration_seen || !stack.is_empty() || root.is_some() {
                    return Err(invalid("conquestlist.xml 的 XML 声明位置或数量无效"));
                }
                declaration_seen = true;
            }
            Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(invalid("conquestlist.xml 禁止 DTD 和实体引用"));
            }
            Event::Eof => break,
        }
    }
    if !stack.is_empty() {
        return Err(invalid("conquestlist.xml 存在未闭合元素"));
    }
    let mut root = root.ok_or_else(|| invalid("conquestlist.xml 缺少根元素"))?;
    if root.name != "battlelist" {
        return Err(invalid("conquestlist.xml 根元素必须是 battlelist"));
    }
    let root_closing_start = root
        .closing_start
        .ok_or_else(|| invalid("conquestlist.xml 根元素缺少结束标签"))?;
    let newline = detect_newline(bytes).to_vec();
    let insertion_offset = closing_line_start(bytes, root_closing_start);
    let inline_closing = insertion_offset == root_closing_start;
    let root_indent = line_indent(bytes, root.range.start);
    let child_indent = root
        .direct_battles
        .first()
        .map(|element| line_indent(bytes, element.range.start))
        .filter(|indent| !indent.is_empty())
        .unwrap_or_else(|| {
            let mut indent = root_indent.clone();
            indent.push(b'\t');
            indent
        });
    let mut entries = Vec::new();
    let mut entry_ranges = BTreeMap::new();
    let mut opaque_entry_count = 0u32;
    let mut indexes = BTreeSet::new();
    let global_rules = parse_global_rules(&mut root.attributes);
    let root_map_reference_extensions_present =
        root.map_reference_extensions_present || !root.attributes.is_empty();
    let mut map_reference_entry_indexes = BTreeSet::new();
    for (ordinal, battle) in root.direct_battles.into_iter().enumerate() {
        let range = battle.range.clone();
        let map_reference_extensions_present = battle.map_reference_extensions_present;
        let Some(entry) = parse_entry(battle, ordinal)? else {
            opaque_entry_count = opaque_entry_count
                .checked_add(1)
                .ok_or_else(|| invalid("conquestlist.xml 不透明条目数量溢出"))?;
            continue;
        };
        if !indexes.insert(entry.display_index) {
            return Err(invalid(format!(
                "conquestlist.xml 重复声明 conquest {}",
                entry.display_index
            )));
        }
        if map_reference_extensions_present || !entry.source_attributes.is_empty() {
            map_reference_entry_indexes.insert(entry.display_index);
        }
        entry_ranges.insert(entry.display_index, range);
        entries.push(entry);
    }
    entries.sort_by_key(|entry| entry.display_index);
    Ok(ParsedConquestList {
        project: CanonicalConquestListProject {
            initialized: true,
            file: None,
            entries,
            global_rules,
            source_attributes: root.attributes,
            source_extensions_present: root.source_extensions_present || outer_extensions_present,
            opaque_entry_count,
        },
        map_reference_safety: ConquestListMapReferenceSafety {
            root_extensions_present: root_map_reference_extensions_present,
            entry_display_indexes: map_reference_entry_indexes,
        },
        entry_ranges,
        insertion_offset,
        child_indent,
        closing_indent: root_indent,
        inline_closing,
        newline,
    })
}

fn parse_global_rules(
    attributes: &mut ConquestListSourceAttributes,
) -> CanonicalScenarioGlobalRules {
    let boolean = |attributes: &mut ConquestListSourceAttributes, name: &str| {
        attributes
            .remove(name)
            .and_then(|value| value.parse::<i32>().ok())
            .is_some_and(|value| value != 0)
    };
    let rate = |attributes: &mut ConquestListSourceAttributes, name: &str| {
        attributes
            .remove(name)
            .and_then(|value| value.parse::<i32>().ok())
            .map_or(10, |value| value.clamp(0, 100) as u8)
    };
    CanonicalScenarioGlobalRules {
        world_wrap: boolean(attributes, "defaultWorldWrap"),
        maintenance_money_enabled: boolean(attributes, "defaultMaintenanceMoneyEnabled"),
        maintenance_money_rate: rate(attributes, "defaultMaintenanceMoneyRate"),
        maintenance_industry_enabled: boolean(
            attributes,
            "defaultMaintenanceIndustryEnabled",
        ),
        maintenance_industry_rate: rate(attributes, "defaultMaintenanceIndustryRate"),
    }
}

fn append_element(
    stack: &mut [XmlElement],
    root: &mut Option<XmlElement>,
    child: XmlElement,
) -> Result<(), CommandError> {
    let direct_root_child = stack.len() == 1;
    if let Some(parent) = stack.last_mut() {
        if direct_root_child && child.name == "battle" {
            parent.direct_battles.push(child);
        } else {
            let map_independent = is_map_independent_presentation_child(parent, &child);
            parent.source_extensions_present = true;
            if !map_independent {
                parent.map_reference_extensions_present = true;
            }
        }
        return Ok(());
    }
    if root.replace(child).is_some() {
        return Err(invalid(
            "conquestlist.xml 必须且只能包含一个根元素",
        ));
    }
    Ok(())
}

fn is_map_independent_presentation_child(parent: &XmlElement, child: &XmlElement) -> bool {
    if child.map_reference_extensions_present {
        return false;
    }
    if parent.name == "list"
        && parent.attributes.get("type").map(String::as_str) == Some("flag")
        && child.name == "flag"
    {
        return ["name", "x", "y"]
            .iter()
            .all(|name| child.attributes.contains_key(*name))
            && child
                .attributes
                .keys()
                .all(|name| matches!(name.as_str(), "name" | "x" | "y" | "scale"));
    }
    parent.name == "battle"
        && child.name == "list"
        && child.attributes.len() == 1
        && child.attributes.get("type").map(String::as_str) == Some("flag")
}

fn xml_element(
    reader: &Reader<&[u8]>,
    start: &BytesStart<'_>,
    range: Range<usize>,
    closing_start: Option<usize>,
) -> Result<XmlElement, CommandError> {
    let name = std::str::from_utf8(start.name().as_ref())
        .map_err(|_| invalid("conquestlist.xml 元素名不是 UTF-8"))?
        .to_owned();
    if name.is_empty()
        || name.len() > MAX_ATTRIBUTE_NAME_BYTES
        || name
            .bytes()
            .any(|byte| byte.is_ascii_whitespace() || byte.is_ascii_control())
    {
        return Err(invalid("conquestlist.xml 包含无效元素名"));
    }
    Ok(XmlElement {
        name,
        attributes: collect_attributes(reader, start)?,
        direct_battles: Vec::new(),
        source_extensions_present: false,
        map_reference_extensions_present: false,
        range,
        closing_start,
    })
}

fn collect_attributes(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
) -> Result<ConquestListSourceAttributes, CommandError> {
    let mut values = BTreeMap::new();
    for attribute in element.attributes().with_checks(true) {
        let attribute =
            attribute.map_err(|error| invalid(format!("conquestlist.xml 属性无效：{error}")))?;
        let name = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| invalid("conquestlist.xml 属性名不是 UTF-8"))?
            .to_owned();
        if name.is_empty()
            || name.len() > MAX_ATTRIBUTE_NAME_BYTES
            || name
                .bytes()
                .any(|byte| byte.is_ascii_whitespace() || byte.is_ascii_control())
        {
            return Err(invalid("conquestlist.xml 包含无效属性名"));
        }
        let value = attribute
            .decoded_and_normalized_value(XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|error| {
                invalid(format!("conquestlist.xml 属性 {name} 无法解码：{error}"))
            })?
            .into_owned();
        if value.len() > MAX_ATTRIBUTE_VALUE_BYTES
            || value
                .chars()
                .any(|character| character.is_control() && !matches!(character, '\t' | '\n' | '\r'))
        {
            return Err(invalid(format!(
                "conquestlist.xml 属性 {name} 超过长度上限或包含控制字符"
            )));
        }
        if values.insert(name.clone(), value).is_some() {
            return Err(invalid(format!("conquestlist.xml 包含重复属性 {name}")));
        }
    }
    Ok(values)
}

fn parse_entry(
    battle: XmlElement,
    ordinal: usize,
) -> Result<Option<CanonicalConquestListEntry>, CommandError> {
    let mut attributes = battle.attributes;
    let name = attributes.remove("name").unwrap_or_default();
    let Some(display_index) = parse_conquest_name(&name) else {
        return Ok(None);
    };
    let display_order = optional_number(attributes.remove("displayorder"), "displayorder")?;
    let center_x = optional_number(attributes.remove("centerx"), "centerx")?;
    let center_y = optional_number(attributes.remove("centery"), "centery")?;
    let background = optional_text(attributes.remove("background"), "background")?;
    let country_select_style = match attributes.remove("countryselectstyle").as_deref() {
        None | Some("original") => CanonicalConquestCountrySelectStyle::Original,
        Some("new") => CanonicalConquestCountrySelectStyle::New,
        Some(_) => {
            return Err(invalid(
                "conquestlist.xml 的 countryselectstyle 必须是 original 或 new",
            ))
        }
    };
    Ok(Some(CanonicalConquestListEntry {
        source_ordinal: u32::try_from(ordinal)
            .map_err(|_| invalid("conquestlist.xml 来源序号超过 u32 范围"))?,
        display_index,
        name,
        display_order,
        center_x,
        center_y,
        background,
        country_select_style,
        source_attributes: attributes,
        source_extensions_present: battle.source_extensions_present,
    }))
}

fn parse_conquest_name(value: &str) -> Option<u32> {
    let lower = value.trim().to_ascii_lowercase();
    let suffix = lower.strip_prefix("conquest")?;
    let digits = suffix.trim_start_matches(|character: char| {
        character.is_ascii_whitespace() || matches!(character, '_' | '-')
    });
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u32>().ok().filter(|value| *value > 0)
}

fn optional_number(value: Option<String>, field: &str) -> Result<Option<String>, CommandError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let parsed = value
        .trim()
        .parse::<f64>()
        .map_err(|_| invalid(format!("conquestlist.xml 的 {field} 必须是有限数字")))?;
    if !parsed.is_finite() {
        return Err(invalid(format!(
            "conquestlist.xml 的 {field} 必须是有限数字"
        )));
    }
    Ok(Some(value))
}

fn optional_text(value: Option<String>, field: &str) -> Result<Option<String>, CommandError> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.trim().is_empty() {
        return Err(invalid(format!(
            "conquestlist.xml 的 {field} 不能为空字符串"
        )));
    }
    Ok(Some(value))
}

fn project_with_file(
    mut project: CanonicalConquestListProject,
    bytes: &[u8],
) -> CanonicalConquestListProject {
    project.file = Some(CanonicalConquestListFile {
        path: CONQUEST_LIST_FILE.into(),
        byte_length: bytes.len() as u64,
        sha256: format!("{:x}", Sha256::digest(bytes)),
    });
    project
}

fn verify_conquest_addition(
    before: &CanonicalConquestListProject,
    after: &CanonicalConquestListProject,
    display_index: u32,
) -> Result<(), CommandError> {
    verify_project_boundary(before, after)?;
    if after.entries.len() != before.entries.len() + 1
        || !before.entries.iter().all(|entry| {
            after
                .entries
                .iter()
                .find(|candidate| candidate.display_index == entry.display_index)
                .is_some_and(|candidate| entry_semantics_match(entry, candidate))
        })
    {
        return Err(working_copy_error(
            "新增征服条目时意外改变了其它 conquestlist.xml 条目",
        ));
    }
    let added = after
        .entries
        .iter()
        .find(|entry| entry.display_index == display_index)
        .ok_or_else(|| working_copy_error("新增后的 conquestlist.xml 缺少目标条目"))?;
    if added.name != format!("conquest {display_index}")
        || added.display_order.is_some()
        || added.center_x.as_deref() != Some("0")
        || added.center_y.as_deref() != Some("0")
        || added.background.is_some()
        || added.country_select_style != CanonicalConquestCountrySelectStyle::Original
        || !added.source_attributes.is_empty()
        || added.source_extensions_present
    {
        return Err(working_copy_error(
            "新增征服条目未保持版本化默认值或引入了来源扩展",
        ));
    }
    Ok(())
}

fn verify_conquest_removal(
    before: &CanonicalConquestListProject,
    after: &CanonicalConquestListProject,
    display_index: u32,
) -> Result<(), CommandError> {
    verify_project_boundary(before, after)?;
    if after.entries.len() + 1 != before.entries.len()
        || after
            .entries
            .iter()
            .any(|entry| entry.display_index == display_index)
        || before
            .entries
            .iter()
            .filter(|entry| entry.display_index != display_index)
            .any(|entry| {
                !after
                    .entries
                    .iter()
                    .find(|candidate| candidate.display_index == entry.display_index)
                    .is_some_and(|candidate| entry_semantics_match(entry, candidate))
            })
    {
        return Err(working_copy_error(
            "删除征服条目时意外改变了其它 conquestlist.xml 条目",
        ));
    }
    Ok(())
}

fn verify_project_boundary(
    before: &CanonicalConquestListProject,
    after: &CanonicalConquestListProject,
) -> Result<(), CommandError> {
    if !before.initialized
        || !after.initialized
        || before.global_rules != after.global_rules
        || before.source_attributes != after.source_attributes
        || before.source_extensions_present != after.source_extensions_present
        || before.opaque_entry_count != after.opaque_entry_count
    {
        return Err(working_copy_error(
            "conquestlist.xml 增删意外改变了根属性、不透明条目或扩展状态",
        ));
    }
    Ok(())
}

fn entry_semantics_match(
    left: &CanonicalConquestListEntry,
    right: &CanonicalConquestListEntry,
) -> bool {
    left.display_index == right.display_index
        && left.name == right.name
        && left.display_order == right.display_order
        && left.center_x == right.center_x
        && left.center_y == right.center_y
        && left.background == right.background
        && left.country_select_style == right.country_select_style
        && left.source_attributes == right.source_attributes
        && left.source_extensions_present == right.source_extensions_present
}

fn detect_newline(bytes: &[u8]) -> &'static [u8] {
    if bytes.windows(2).any(|window| window == b"\r\n") {
        b"\r\n"
    } else {
        b"\n"
    }
}

fn closing_line_start(bytes: &[u8], closing_start: usize) -> usize {
    let line_start = bytes[..closing_start]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |index| index + 1);
    if bytes[line_start..closing_start]
        .iter()
        .all(|byte| matches!(*byte, b' ' | b'\t' | b'\r'))
    {
        line_start
    } else {
        closing_start
    }
}

fn line_indent(bytes: &[u8], offset: usize) -> Vec<u8> {
    let line_start = bytes[..offset]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |index| index + 1);
    bytes[line_start..offset]
        .iter()
        .copied()
        .take_while(|byte| matches!(*byte, b' ' | b'\t' | b'\r'))
        .filter(|byte| *byte != b'\r')
        .collect()
}

fn canonical_assets_root(root: &Path) -> Result<std::path::PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(root)
        .map_err(|error| invalid(format!("无法读取征服列表 assets 根目录：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(invalid("征服列表 assets 根目录必须是非链接目录"));
    }
    fs::canonicalize(root)
        .map_err(|error| invalid(format!("无法解析征服列表 assets 根目录：{error}")))
}

fn uninitialized_project() -> CanonicalConquestListProject {
    CanonicalConquestListProject {
        initialized: false,
        file: None,
        entries: Vec::new(),
        global_rules: CanonicalScenarioGlobalRules::default(),
        source_attributes: BTreeMap::new(),
        source_extensions_present: false,
        opaque_entry_count: 0,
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

fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}

fn mutation_blocked(message: impl Into<String>) -> CommandError {
    CommandError::new("CONQUEST_LIST_MUTATION_BLOCKED", message, false)
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_CONQUEST_LIST", message, false)
}
