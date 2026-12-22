use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    ops::Range,
    path::{Path, PathBuf},
};

use domain::CommandError;
use quick_xml::{
    events::{BytesEnd, BytesStart, Event},
    Reader, Writer,
};
use sha2::{Digest, Sha256};

const MAX_XML_BYTES: u64 = 16 * 1024 * 1024;
const MAX_XML_EVENTS: usize = 100_000;
const ARMY_VISUAL_PREFIXES: &[&str] = &[
    "artillery",
    "heavytank",
    "infantry",
    "panzer",
    "rocketlauncher",
    "tank",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountryDefinitionKind {
    Army,
    Card,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountryDefinitionXmlContract {
    pub kind: CountryDefinitionKind,
    pub file_name: String,
    pub sha256: String,
    pub groups: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CountryDefinitionGroupMutation {
    CreateEmpty {
        target_key: String,
    },
    Clone {
        source_key: String,
        target_key: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountryDefinitionXmlStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy)]
struct CountryDefinitionSpec {
    file_name: &'static str,
    root: &'static [u8],
    key_attribute: &'static [u8],
}

#[derive(Debug)]
struct CountryDefinitionDocumentIndex {
    groups: BTreeSet<String>,
    ranges: BTreeMap<String, Range<usize>>,
    root_end_start: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountryResourceInventory {
    pub army_definition_groups: BTreeSet<String>,
    pub card_definition_groups: BTreeSet<String>,
    pub atlas_sprites: BTreeMap<String, BTreeSet<String>>,
    pub army_visual_files: Vec<String>,
}

impl CountryDefinitionKind {
    fn spec(self) -> CountryDefinitionSpec {
        match self {
            Self::Army => CountryDefinitionSpec {
                file_name: "armydef.xml",
                root: b"armies",
                key_attribute: b"name",
            },
            Self::Card => CountryDefinitionSpec {
                file_name: "carddef.xml",
                root: b"cards",
                key_attribute: b"call",
            },
        }
    }
}

impl CountryResourceInventory {
    pub fn sprites_for<'a>(&'a self, atlas: &str, suffix: &str) -> Vec<&'a str> {
        self.atlas_sprites
            .get(atlas)
            .into_iter()
            .flatten()
            .filter(|name| name.ends_with(suffix))
            .map(String::as_str)
            .collect()
    }

    pub fn army_visual_files_for<'a>(&'a self, resource_key: &str) -> Vec<&'a str> {
        let marker = format!("_{resource_key}_hd.");
        self.army_visual_files
            .iter()
            .filter(|name| name.contains(&marker))
            .map(String::as_str)
            .collect()
    }
}

pub fn inspect_country_resource_inventory(
    assets_root: &Path,
) -> Result<CountryResourceInventory, CommandError> {
    inspect_country_resource_inventory_with_definitions(assets_root, assets_root)
}

pub fn inspect_country_resource_inventory_with_definitions(
    definitions_root: &Path,
    assets_root: &Path,
) -> Result<CountryResourceInventory, CommandError> {
    let definitions_root = canonical_assets_root(definitions_root)?;
    let assets_root = canonical_assets_root(assets_root)?;
    let army_definition_groups =
        inspect_country_definition_xml(&definitions_root, CountryDefinitionKind::Army)?.groups;
    let card_definition_groups =
        inspect_country_definition_xml(&definitions_root, CountryDefinitionKind::Card)?.groups;

    let mut atlas_sprites = BTreeMap::new();
    for file_name in [
        "flag_hd.xml",
        "flag.xml",
        "selcountry_hd.xml",
        "army_hd.xml",
    ] {
        let sprites = parse_atlas_sprites(&read_regular_file(&assets_root, file_name)?, file_name)?;
        atlas_sprites.insert(file_name.to_string(), sprites);
    }

    Ok(CountryResourceInventory {
        army_definition_groups,
        card_definition_groups,
        atlas_sprites,
        army_visual_files: discover_army_visual_files(&assets_root)?,
    })
}

pub fn inspect_country_definition_xml(
    assets_root: &Path,
    kind: CountryDefinitionKind,
) -> Result<CountryDefinitionXmlContract, CommandError> {
    let root = canonical_assets_root(assets_root)?;
    let spec = kind.spec();
    let bytes = read_regular_file(&root, spec.file_name)?;
    country_definition_contract(&bytes, kind)
}

pub fn encode_country_definition_group(
    assets_root: &Path,
    contract: &CountryDefinitionXmlContract,
    mutation: &CountryDefinitionGroupMutation,
) -> Result<CountryDefinitionXmlStateFile, CommandError> {
    let root = canonical_assets_root(assets_root)?;
    let spec = contract.kind.spec();
    if contract.file_name != spec.file_name {
        return Err(definition_error("国家定义合约的文件名与定义类型不一致"));
    }
    let bytes = read_regular_file(&root, spec.file_name)?;
    let current = country_definition_contract(&bytes, contract.kind)?;
    if &current != contract {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            format!("{} 的文件身份、SHA-256 或国家组集合已改变", spec.file_name),
            false,
        ));
    }
    let index = parse_definition_document(&bytes, spec)?;
    let (insert_at, fragment, source_fragment, indent) = match mutation {
        CountryDefinitionGroupMutation::CreateEmpty { target_key } => {
            validate_definition_key(target_key, "targetKey")?;
            if index.groups.contains(target_key) {
                return Err(definition_error(format!(
                    "{} 已包含国家资源组 {target_key}",
                    spec.file_name
                )));
            }
            (
                index.root_end_start,
                encode_empty_definition_group(spec, target_key)?,
                None,
                b"    ".to_vec(),
            )
        }
        CountryDefinitionGroupMutation::Clone {
            source_key,
            target_key,
        } => {
            validate_definition_key(source_key, "sourceKey")?;
            validate_definition_key(target_key, "targetKey")?;
            if source_key == target_key {
                return Err(definition_error("定义组克隆的来源和目标不能相同"));
            }
            let source_range = index.ranges.get(source_key).ok_or_else(|| {
                definition_error(format!(
                    "{} 不包含来源国家资源组 {source_key}",
                    spec.file_name
                ))
            })?;
            if index.groups.contains(target_key) {
                return Err(definition_error(format!(
                    "{} 已包含目标国家资源组 {target_key}",
                    spec.file_name
                )));
            }
            let source = &bytes[source_range.clone()];
            (
                source_range.end,
                rewrite_definition_group_key(source, spec, target_key)?,
                Some(source),
                indentation_before(&bytes, source_range.start).to_vec(),
            )
        }
    };
    let rewritten = insert_definition_fragment(&bytes, insert_at, &fragment, &indent)?;
    let after = country_definition_contract(&rewritten, contract.kind)?;
    let target_key = mutation.target_key();
    let mut expected_groups = contract.groups.clone();
    expected_groups.insert(target_key.to_owned());
    if after.groups != expected_groups {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            format!("{} 写入后的国家组集合与目标不一致", spec.file_name),
            false,
        ));
    }
    if let Some(source) = source_fragment {
        let after_index = parse_definition_document(&rewritten, spec)?;
        let target_range = after_index
            .ranges
            .get(target_key)
            .ok_or_else(|| CommandError::internal("定义组克隆复检时目标片段意外缺失"))?;
        let target = &rewritten[target_range.clone()];
        let normalized_source = rewrite_definition_group_key(source, spec, "__comparison__")?;
        let normalized_target = rewrite_definition_group_key(target, spec, "__comparison__")?;
        if normalized_source != normalized_target {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                format!("{} 克隆后的国家组内容与来源不一致", spec.file_name),
                false,
            ));
        }
    }
    Ok(CountryDefinitionXmlStateFile {
        relative_path: spec.file_name.to_owned(),
        bytes: rewritten,
    })
}

impl CountryDefinitionGroupMutation {
    fn target_key(&self) -> &str {
        match self {
            Self::CreateEmpty { target_key } | Self::Clone { target_key, .. } => target_key,
        }
    }
}

fn canonical_assets_root(path: &Path) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        scan_error(format!(
            "无法读取 WC2 资产根目录 {}：{error}",
            path.display()
        ))
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(scan_error("WC2 资产根目录必须是非符号链接目录"));
    }
    fs::canonicalize(path).map_err(|error| {
        scan_error(format!(
            "无法规范化 WC2 资产根目录 {}：{error}",
            path.display()
        ))
    })
}

fn read_regular_file(root: &Path, relative_path: &str) -> Result<Vec<u8>, CommandError> {
    let path = root.join(relative_path);
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| scan_error(format!("无法读取国家引用资源 {relative_path}：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(scan_error(format!(
            "国家引用资源必须是普通文件：{relative_path}"
        )));
    }
    if metadata.len() > MAX_XML_BYTES {
        return Err(scan_error(format!(
            "国家引用资源超过 {} 字节上限：{relative_path}",
            MAX_XML_BYTES
        )));
    }
    let canonical = fs::canonicalize(&path)
        .map_err(|error| scan_error(format!("无法规范化国家引用资源 {relative_path}：{error}")))?;
    if !canonical.starts_with(root) {
        return Err(scan_error(format!(
            "国家引用资源越出资产根目录：{relative_path}"
        )));
    }
    fs::read(canonical)
        .map_err(|error| scan_error(format!("无法读取国家引用资源 {relative_path}：{error}")))
}

fn country_definition_contract(
    bytes: &[u8],
    kind: CountryDefinitionKind,
) -> Result<CountryDefinitionXmlContract, CommandError> {
    if bytes.len() as u64 > MAX_XML_BYTES {
        return Err(definition_error("国家定义 XML 超过 16 MiB 安全上限"));
    }
    std::str::from_utf8(bytes).map_err(|_| definition_error("国家定义 XML 必须使用 UTF-8 编码"))?;
    let spec = kind.spec();
    let index = parse_definition_document(bytes, spec)?;
    Ok(CountryDefinitionXmlContract {
        kind,
        file_name: spec.file_name.to_owned(),
        sha256: sha256_hex(bytes),
        groups: index.groups,
    })
}

fn parse_definition_document(
    bytes: &[u8],
    spec: CountryDefinitionSpec,
) -> Result<CountryDefinitionDocumentIndex, CommandError> {
    let (source, base_offset) = if let Some(source) = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]) {
        (source, 3usize)
    } else {
        (bytes, 0usize)
    };
    let mut reader = Reader::from_reader(source);
    reader.config_mut().trim_text(false);
    let mut root_seen = false;
    let mut root_closed = false;
    let mut root_end_start = None;
    let mut depth = 0usize;
    let mut groups = BTreeSet::new();
    let mut ranges = BTreeMap::new();
    let mut active_group: Option<(String, usize, usize)> = None;
    let mut events = 0usize;

    loop {
        events = events.saturating_add(1);
        if events > MAX_XML_EVENTS {
            return Err(definition_error(format!(
                "{} XML 事件数量超过安全上限",
                spec.file_name
            )));
        }
        let event_start = base_offset + reader.buffer_position() as usize;
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                if depth == 0 {
                    if root_seen || root_closed || element.name().as_ref() != spec.root {
                        return Err(definition_error(format!(
                            "{} 根节点不符合冻结协议",
                            spec.file_name
                        )));
                    }
                    root_seen = true;
                } else if depth == 1 && element.name().as_ref() == b"country" {
                    let value = definition_key_attribute(&reader, &element, spec)?;
                    if !groups.insert(value.clone()) {
                        return Err(definition_error(format!(
                            "{} 存在重复国家资源组：{value}",
                            spec.file_name
                        )));
                    }
                    active_group = Some((value, event_start, depth));
                }
                depth = depth.saturating_add(1);
            }
            Ok(Event::Empty(element)) => {
                if depth == 0 {
                    return Err(definition_error(format!(
                        "{} 根节点不能是空节点",
                        spec.file_name
                    )));
                }
                if depth == 1 && element.name().as_ref() == b"country" {
                    let value = definition_key_attribute(&reader, &element, spec)?;
                    if !groups.insert(value.clone()) {
                        return Err(definition_error(format!(
                            "{} 存在重复国家资源组：{value}",
                            spec.file_name
                        )));
                    }
                    ranges.insert(value, event_start..base_offset + reader.buffer_position() as usize);
                }
            }
            Ok(Event::End(element)) => {
                if depth == 0 {
                    return Err(definition_error(format!(
                        "{} XML 结束标签不平衡",
                        spec.file_name
                    )));
                }
                depth -= 1;
                if active_group
                    .as_ref()
                    .is_some_and(|(_, _, group_depth)| *group_depth == depth)
                {
                    if element.name().as_ref() != b"country" {
                        return Err(definition_error(format!(
                            "{} 国家组结束标签无效",
                            spec.file_name
                        )));
                    }
                    let (key, start, _) =
                        active_group.take().expect("国家组深度已经确认存在活动组");
                    ranges.insert(key, start..base_offset + reader.buffer_position() as usize);
                }
                if depth == 0 {
                    if element.name().as_ref() != spec.root || root_closed {
                        return Err(definition_error(format!(
                            "{} 根节点结束标签无效",
                            spec.file_name
                        )));
                    }
                    root_closed = true;
                    root_end_start = Some(event_start);
                }
            }
            Ok(Event::Text(text)) if depth == 0 => {
                let text = text.decode().map_err(|error| {
                    definition_error(format!("{} 文本无法解码：{error}", spec.file_name))
                })?;
                if !text.trim().is_empty() {
                    return Err(definition_error(format!(
                        "{} 根节点外不能包含文本",
                        spec.file_name
                    )));
                }
            }
            Ok(Event::DocType(_) | Event::GeneralRef(_)) => {
                return Err(definition_error(format!(
                    "{} 禁止 DTD 或实体声明",
                    spec.file_name
                )));
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => {
                return Err(definition_error(format!(
                    "{} XML 无法解析：{error}",
                    spec.file_name
                )));
            }
        }
    }
    if !root_seen || !root_closed || depth != 0 || active_group.is_some() {
        return Err(definition_error(format!(
            "{} 缺少完整根节点",
            spec.file_name
        )));
    }
    Ok(CountryDefinitionDocumentIndex {
        groups,
        ranges,
        root_end_start: root_end_start.expect("完整根节点必须记录结束位置"),
    })
}

fn definition_key_attribute(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
    spec: CountryDefinitionSpec,
) -> Result<String, CommandError> {
    let mut value = None;
    for attribute in element.attributes().with_checks(true) {
        let attribute = attribute.map_err(|error| {
            definition_error(format!("{} XML 属性无效：{error}", spec.file_name))
        })?;
        if attribute.key.as_ref() != spec.key_attribute {
            continue;
        }
        if value.is_some() {
            return Err(definition_error(format!(
                "{} 国家组包含重复键属性",
                spec.file_name
            )));
        }
        value = Some(
            attribute
                .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
                .map_err(|error| {
                    definition_error(format!("{} 国家组键属性无法解码：{error}", spec.file_name))
                })?
                .into_owned(),
        );
    }
    let value = value.ok_or_else(|| {
        definition_error(format!(
            "{} 的 country 节点缺少必需属性 {}",
            spec.file_name,
            String::from_utf8_lossy(spec.key_attribute)
        ))
    })?;
    validate_definition_key(&value, "countryKey")?;
    Ok(value)
}

fn validate_definition_key(value: &str, field: &str) -> Result<(), CommandError> {
    if value.is_empty()
        || value.trim() != value
        || value.chars().count() > 128
        || value.chars().any(char::is_control)
    {
        return Err(CommandError::new(
            "INVALID_COUNTRY_DEFINITION",
            "国家定义组键必须为 1 到 128 个字符，首尾无空白且不含控制字符",
            false,
        )
        .field(field));
    }
    Ok(())
}

fn encode_empty_definition_group(
    spec: CountryDefinitionSpec,
    target_key: &str,
) -> Result<Vec<u8>, CommandError> {
    let key_attribute = std::str::from_utf8(spec.key_attribute)
        .map_err(|_| definition_error("冻结的国家定义键属性不是 UTF-8"))?;
    let mut writer = Writer::new(Vec::new());
    let mut start = BytesStart::new("country");
    start.push_attribute((key_attribute, target_key));
    writer
        .write_event(Event::Start(start))
        .and_then(|_| writer.write_event(Event::End(BytesEnd::new("country"))))
        .map_err(|error| definition_error(format!("无法编码空国家定义组：{error}")))?;
    Ok(writer.into_inner())
}

fn rewrite_definition_group_key(
    fragment: &[u8],
    spec: CountryDefinitionSpec,
    target_key: &str,
) -> Result<Vec<u8>, CommandError> {
    validate_definition_key(target_key, "targetKey")?;
    let mut reader = Reader::from_reader(fragment);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new(Vec::with_capacity(fragment.len().saturating_add(64)));
    let mut root_seen = false;
    let mut root_closed = false;
    let mut depth = 0usize;
    loop {
        let event = reader
            .read_event()
            .map_err(|error| definition_error(format!("无法解析待克隆国家定义组：{error}")))?;
        match event {
            Event::Start(element) if depth == 0 => {
                if root_seen || element.name().as_ref() != b"country" {
                    return Err(definition_error(
                        "待克隆定义片段必须只有一个 country 根节点",
                    ));
                }
                root_seen = true;
                depth = 1;
                writer
                    .write_event(Event::Start(rewrite_definition_start(
                        &reader, &element, spec, target_key,
                    )?))
                    .map_err(|error| definition_error(format!("无法编码国家定义组：{error}")))?;
            }
            Event::Start(element) => {
                depth = depth.saturating_add(1);
                writer
                    .write_event(Event::Start(element))
                    .map_err(|error| definition_error(format!("无法编码国家定义组：{error}")))?;
            }
            Event::Empty(element) if depth == 0 => {
                if root_seen || element.name().as_ref() != b"country" {
                    return Err(definition_error(
                        "待克隆定义片段必须只有一个 country 根节点",
                    ));
                }
                root_seen = true;
                root_closed = true;
                writer
                    .write_event(Event::Empty(rewrite_definition_start(
                        &reader, &element, spec, target_key,
                    )?))
                    .map_err(|error| definition_error(format!("无法编码国家定义组：{error}")))?;
            }
            Event::End(element) => {
                if depth == 0 {
                    return Err(definition_error("待克隆定义片段的结束标签不平衡"));
                }
                depth -= 1;
                if depth == 0 {
                    if element.name().as_ref() != b"country" || root_closed {
                        return Err(definition_error("待克隆定义片段的根结束标签无效"));
                    }
                    root_closed = true;
                }
                writer
                    .write_event(Event::End(element))
                    .map_err(|error| definition_error(format!("无法编码国家定义组：{error}")))?;
            }
            Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(definition_error("国家定义组禁止 DTD 或实体声明"));
            }
            Event::Text(text)
                if depth == 0 && !text.decode().is_ok_and(|text| text.trim().is_empty()) =>
            {
                return Err(definition_error("国家定义组根节点外不能包含文本"));
            }
            Event::Eof => break,
            event => {
                writer
                    .write_event(event)
                    .map_err(|error| definition_error(format!("无法编码国家定义组：{error}")))?;
            }
        }
    }
    if !root_seen || !root_closed || depth != 0 {
        return Err(definition_error("待克隆国家定义组不完整"));
    }
    Ok(writer.into_inner())
}

fn rewrite_definition_start(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
    spec: CountryDefinitionSpec,
    target_key: &str,
) -> Result<BytesStart<'static>, CommandError> {
    let qualified_name = element.name();
    let element_name = std::str::from_utf8(qualified_name.as_ref())
        .map_err(|_| definition_error("国家定义 XML 元素名必须使用 UTF-8"))?;
    let mut attributes = Vec::new();
    let mut key_seen = false;
    for attribute in element.attributes().with_checks(true) {
        let attribute = attribute.map_err(|error| {
            definition_error(format!("{} XML 属性无效：{error}", spec.file_name))
        })?;
        let name = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| definition_error("国家定义 XML 属性名必须使用 UTF-8"))?
            .to_owned();
        let mut value = attribute
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|error| definition_error(format!("国家定义 XML 属性无法解码：{error}")))?
            .into_owned();
        if attribute.key.as_ref() == spec.key_attribute {
            if key_seen {
                return Err(definition_error("国家定义组包含重复键属性"));
            }
            key_seen = true;
            value = target_key.to_owned();
        }
        attributes.push((name, value));
    }
    if !key_seen {
        return Err(definition_error("国家定义组缺少必需键属性"));
    }
    let mut start = BytesStart::new(element_name);
    for (name, value) in &attributes {
        start.push_attribute((name.as_str(), value.as_str()));
    }
    Ok(start.into_owned())
}

fn indentation_before(bytes: &[u8], offset: usize) -> &[u8] {
    let line_start = bytes[..offset]
        .iter()
        .rposition(|byte| *byte == b'\n' || *byte == b'\r')
        .map_or(0, |position| position + 1);
    let candidate = &bytes[line_start..offset];
    if candidate.iter().all(|byte| *byte == b' ' || *byte == b'\t') {
        candidate
    } else {
        b"    "
    }
}

fn insert_definition_fragment(
    bytes: &[u8],
    insert_at: usize,
    fragment: &[u8],
    indent: &[u8],
) -> Result<Vec<u8>, CommandError> {
    if insert_at > bytes.len() {
        return Err(CommandError::internal("国家定义组插入位置越界"));
    }
    let line_ending: &[u8] = if bytes.windows(2).any(|pair| pair == b"\r\n") {
        b"\r\n"
    } else {
        b"\n"
    };
    let mut insertion = Vec::with_capacity(
        line_ending
            .len()
            .saturating_mul(2)
            .saturating_add(indent.len())
            .saturating_add(fragment.len()),
    );
    if insert_at > 0 && !matches!(bytes[insert_at - 1], b'\n' | b'\r') {
        insertion.extend_from_slice(line_ending);
    }
    insertion.extend_from_slice(indent);
    insertion.extend_from_slice(fragment);
    if insert_at == bytes.len() || !matches!(bytes[insert_at], b'\n' | b'\r') {
        insertion.extend_from_slice(line_ending);
    }
    let output_len = bytes
        .len()
        .checked_add(insertion.len())
        .ok_or_else(|| definition_error("国家定义 XML 写入后大小溢出"))?;
    if output_len as u64 > MAX_XML_BYTES {
        return Err(definition_error("国家定义 XML 写入后超过 16 MiB 安全上限"));
    }
    let mut output = Vec::with_capacity(output_len);
    output.extend_from_slice(&bytes[..insert_at]);
    output.extend_from_slice(&insertion);
    output.extend_from_slice(&bytes[insert_at..]);
    Ok(output)
}

fn parse_atlas_sprites(bytes: &[u8], file_name: &str) -> Result<BTreeSet<String>, CommandError> {
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(true);
    let mut sprites = BTreeSet::new();
    let mut events = 0usize;

    loop {
        events = events.saturating_add(1);
        if events > MAX_XML_EVENTS {
            return Err(scan_error(format!("{file_name} XML 事件数量超过安全上限")));
        }
        match reader.read_event() {
            Ok(Event::Start(element)) | Ok(Event::Empty(element))
                if element.name().as_ref() == b"Image" =>
            {
                let name = required_attribute(&reader, &element, b"name", file_name)?;
                
                
                sprites.insert(name);
            }
            Ok(Event::DocType(_)) => {
                return Err(scan_error(format!("{file_name} 禁止 DTD 或实体声明")));
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => return Err(scan_error(format!("{file_name} XML 无法解析：{error}"))),
        }
    }
    if sprites.is_empty() {
        return Err(scan_error(format!("{file_name} 不包含任何 Image 图集项")));
    }
    Ok(sprites)
}

fn required_attribute(
    reader: &Reader<&[u8]>,
    element: &quick_xml::events::BytesStart<'_>,
    name: &[u8],
    file_name: &str,
) -> Result<String, CommandError> {
    for attribute in element.attributes().with_checks(false) {
        let attribute =
            attribute.map_err(|error| scan_error(format!("{file_name} XML 属性无效：{error}")))?;
        if attribute.key.as_ref() != name {
            continue;
        }
        let value = attribute
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|error| scan_error(format!("{file_name} XML 属性无法解码：{error}")))?
            .trim()
            .to_string();
        if value.is_empty() {
            break;
        }
        return Ok(value);
    }
    Err(scan_error(format!(
        "{file_name} 的 {} 节点缺少必需属性 {}",
        String::from_utf8_lossy(element.name().as_ref()),
        String::from_utf8_lossy(name)
    )))
}

fn discover_army_visual_files(root: &Path) -> Result<Vec<String>, CommandError> {
    let mut files = Vec::new();
    let entries = fs::read_dir(root)
        .map_err(|error| scan_error(format!("无法枚举 WC2 资产目录：{error}")))?;
    
    for entry in entries {
        let entry = entry.map_err(|error| scan_error(format!("无法读取资产目录项：{error}")))?;
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        let supported_extension = [".xml", ".png", ".webp", ".bin"]
            .iter()
            .any(|extension| lower.ends_with(extension));
        if supported_extension
            && ARMY_VISUAL_PREFIXES
                .iter()
                .any(|prefix| lower.starts_with(&format!("{prefix}_")))
        {
            let file_type = entry
                .file_type()
                .map_err(|error| scan_error(format!("无法读取资产目录项类型：{error}")))?;
            if !file_type.is_file() || file_type.is_symlink() {
                continue;
            }
            files.push(name);
        }
    }
    files.sort();
    Ok(files)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:X}", hasher.finalize())
}

fn definition_error(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_COUNTRY_DEFINITION", message, false)
}

fn scan_error(message: impl Into<String>) -> CommandError {
    CommandError::new("COUNTRY_REFERENCE_SCAN_FAILED", message, false)
}
