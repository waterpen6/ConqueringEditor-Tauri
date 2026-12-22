use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    ops::Range,
    path::Path,
};

use domain::{
    CanonicalCommanderDefinition, CanonicalCommanderDefinitionFile,
    CanonicalCommanderDefinitionProject, CommandError, CommanderDefinitionSourceAttributes,
};
use quick_xml::{
    events::{BytesStart, Event},
    Reader, Writer, XmlVersion,
};
use sha2::{Digest, Sha256};

pub const COMMANDER_DEFINITIONS_FILE: &str = "commanderdef.xml";
const MAX_XML_BYTES: u64 = 4 * 1_024 * 1_024;
const MAX_EVENTS: usize = 16_384;
const MAX_COMMANDERS: usize = 1_024;
const MAX_ATTRIBUTES: usize = 64;
const MAX_IMPORTED_COMMANDER_NAME_BYTES: usize = 64;
const MAX_RUNTIME_COMMANDER_NAME_BYTES: usize = 19;
const CORE_ATTRIBUTES: [&str; 9] = [
    "name",
    "country",
    "rank",
    "infantry",
    "airforce",
    "artillery",
    "armour",
    "navy",
    "honour",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedCommanderDefinitionUpdate {
    pub bytes: Vec<u8>,
    pub project: CanonicalCommanderDefinitionProject,
    pub changed: bool,
}
#[derive(Debug)]
struct DefinitionRange {
    range: Range<usize>,
    definition: CanonicalCommanderDefinition,
}

#[derive(Debug)]
struct ActiveDefinition {
    start: usize,
    definition: CanonicalCommanderDefinition,
    extensions_present: bool,
}

#[derive(Debug)]
struct DocumentIndex {
    project: CanonicalCommanderDefinitionProject,
    definitions: BTreeMap<String, DefinitionRange>,
    root_insertion: RootInsertion,
}

#[derive(Debug)]
enum RootInsertion {
    BeforeEnd { closing_tag_start: usize },
    ExpandEmpty { range: Range<usize> },
}

pub fn inspect_commander_definitions(
    root: &Path,
) -> Result<CanonicalCommanderDefinitionProject, CommandError> {
    let path = root.join(COMMANDER_DEFINITIONS_FILE);
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(empty_project()),
        Err(error) => {
            return Err(invalid(format!(
                "无法读取 commanderdef.xml 文件身份：{error}"
            )))
        }
    };
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid("commanderdef.xml 必须是非符号链接普通文件"));
    }
    if metadata.len() == 0 || metadata.len() > MAX_XML_BYTES {
        return Err(invalid(format!(
            "commanderdef.xml 大小必须为 1 到 {MAX_XML_BYTES} 字节"
        )));
    }
    let bytes =
        fs::read(&path).map_err(|error| invalid(format!("无法读取 commanderdef.xml：{error}")))?;
    let mut index = parse_document(&bytes)?;
    index.project.file = Some(file_identity(&bytes));
    Ok(index.project)
}

pub fn read_verified_commander_definition_file(
    root: &Path,
    expected: &CanonicalCommanderDefinitionProject,
) -> Result<Option<Vec<u8>>, CommandError> {
    let actual = inspect_commander_definitions(root)?;
    if &actual != expected {
        return Err(working_copy_error(
            "commanderdef.xml 的磁盘内容与受控资源身份不一致",
        ));
    }
    if !actual.initialized {
        return Ok(None);
    }
    fs::read(root.join(COMMANDER_DEFINITIONS_FILE))
        .map(Some)
        .map_err(|error| invalid(format!("无法读取已复检 commanderdef.xml：{error}")))
}

pub fn generate_commander_definition_update(
    root: &Path,
    expected: &CanonicalCommanderDefinitionProject,
    replacement: &CanonicalCommanderDefinition,
) -> Result<GeneratedCommanderDefinitionUpdate, CommandError> {
    validate_commander_definition(replacement)?;
    let actual = inspect_commander_definitions(root)?;
    if &actual != expected {
        return Err(working_copy_error("生成将领配置前工作副本已偏离冻结合同"));
    }
    if !actual.initialized {
        return Err(edit_blocked(
            "当前工程没有 commanderdef.xml，不能凭空创建将领配置",
        ));
    }
    let bytes = read_verified_commander_definition_file(root, expected)?
        .ok_or_else(|| working_copy_error("已初始化的将领配置缺少 XML 文件"))?;
    let index = parse_document(&bytes)?;
    let key = normalized_name(&replacement.name);
    let target = index
        .definitions
        .get(&key)
        .ok_or_else(|| edit_blocked(format!("未找到将领配置 {}", replacement.name)))?;
    verify_edit_boundary(&target.definition, replacement)?;
    if &target.definition == replacement {
        return Ok(GeneratedCommanderDefinitionUpdate {
            bytes,
            project: actual,
            changed: false,
        });
    }
    let fragment = encode_definition(replacement)?;
    let output = replace_range(&bytes, target.range.clone(), &fragment)?;
    let mut reparsed = parse_document(&output)?;
    reparsed.project.file = Some(file_identity(&output));
    verify_single_target_update(&actual, &reparsed.project, replacement)?;
    Ok(GeneratedCommanderDefinitionUpdate {
        bytes: output,
        project: reparsed.project,
        changed: true,
    })
}

pub fn generate_commander_definition_identity_rename(
    root: &Path,
    expected: &CanonicalCommanderDefinitionProject,
    current_name: &str,
    new_name: &str,
) -> Result<GeneratedCommanderDefinitionUpdate, CommandError> {
    let actual = inspect_commander_definitions(root)?;
    if &actual != expected {
        return Err(working_copy_error(
            "重命名将领身份前工作副本已偏离冻结合同",
        ));
    }
    if !actual.initialized {
        return Err(edit_blocked(
            "当前工程没有 commanderdef.xml，不能重命名将领身份",
        ));
    }
    validate_imported_name(current_name)?;
    validate_runtime_name(new_name)?;
    let current_key = normalized_name(current_name);
    let new_key = normalized_name(new_name);
    let bytes = read_verified_commander_definition_file(root, expected)?
        .ok_or_else(|| working_copy_error("已初始化的将领配置缺少 XML 文件"))?;
    let index = parse_document(&bytes)?;
    let target = index
        .definitions
        .get(&current_key)
        .ok_or_else(|| edit_blocked(format!("未找到将领配置 {current_name}")))?;
    if current_key != new_key && index.definitions.contains_key(&new_key) {
        return Err(CommandError::new(
            "COMMANDER_IDENTITY_CONFLICT",
            format!("将领身份 {new_name} 已存在"),
            false,
        )
        .field("newName"));
    }
    if target.definition.name == new_name {
        return Ok(GeneratedCommanderDefinitionUpdate {
            bytes,
            project: actual,
            changed: false,
        });
    }

    let output = rewrite_commander_name(&bytes, current_name, new_name)?;
    let mut reparsed = parse_document(&output)?;
    reparsed.project.file = Some(file_identity(&output));
    verify_identity_rename(&actual, &reparsed.project, current_name, new_name)?;
    Ok(GeneratedCommanderDefinitionUpdate {
        bytes: output,
        project: reparsed.project,
        changed: true,
    })
}

pub fn generate_commander_definition_addition(
    root: &Path,
    expected: &CanonicalCommanderDefinitionProject,
    addition: &CanonicalCommanderDefinition,
) -> Result<GeneratedCommanderDefinitionUpdate, CommandError> {
    validate_commander_definition(addition)?;
    if addition.extensions_present || !addition.source_attributes.is_empty() {
        return Err(CommandError::new(
            "COMMANDER_DEFINITION_ADD_BLOCKED",
            "新增将领不能携带来源中不存在的 XML 扩展或未知属性",
            false,
        )
        .localized("commander-definitions.add.error.extensions")
        .field("definition.sourceAttributes"));
    }
    let actual = inspect_commander_definitions(root)?;
    if &actual != expected {
        return Err(working_copy_error("新增将领前工作副本已偏离冻结合同"));
    }
    if !actual.initialized {
        return Err(CommandError::new(
            "COMMANDER_DEFINITION_ADD_BLOCKED",
            "当前工程没有 commanderdef.xml，不能凭空创建将领配置文件",
            false,
        )
        .localized("commander-definitions.add.error.unsupported"));
    }
    if actual.commanders.len() >= MAX_COMMANDERS {
        return Err(CommandError::new(
            "COMMANDER_DEFINITION_ADD_BLOCKED",
            "将领配置数量已经达到 1024 个安全上限",
            false,
        )
        .localized("commander-definitions.add.error.limit"));
    }
    let bytes = read_verified_commander_definition_file(root, expected)?
        .ok_or_else(|| working_copy_error("已初始化的将领配置缺少 XML 文件"))?;
    let index = parse_document(&bytes)?;
    let key = normalized_name(&addition.name);
    if index.definitions.contains_key(&key) {
        return Err(CommandError::new(
            "COMMANDER_DEFINITION_ADD_BLOCKED",
            format!("将领配置 {} 已存在，新增身份必须唯一", addition.name),
            false,
        )
        .localized("commander-definitions.add.error.duplicate")
        .field("definition.name"));
    }
    let fragment = encode_definition(addition)?;
    let output = append_definition(&bytes, &index, &fragment)?;
    let mut reparsed = parse_document(&output)?;
    reparsed.project.file = Some(file_identity(&output));
    verify_single_append(&actual, &reparsed.project, addition)?;
    Ok(GeneratedCommanderDefinitionUpdate {
        bytes: output,
        project: reparsed.project,
        changed: true,
    })
}

pub fn validate_commander_definition(
    definition: &CanonicalCommanderDefinition,
) -> Result<(), CommandError> {
    validate_runtime_name(&definition.name)?;
    validate_commander_definition_fields(definition)
}

fn validate_imported_commander_definition(
    definition: &CanonicalCommanderDefinition,
) -> Result<(), CommandError> {
    validate_imported_name(&definition.name)?;
    validate_commander_definition_fields(definition)
}

fn validate_commander_definition_fields(
    definition: &CanonicalCommanderDefinition,
) -> Result<(), CommandError> {
    validate_country(&definition.country)?;
    if definition.rank > 14 {
        return Err(field_error("rank", "将领军衔必须在 0 到 14 之间"));
    }
    for (field, value) in [
        ("infantry", definition.infantry),
        ("airForce", definition.air_force),
        ("artillery", definition.artillery),
        ("armour", definition.armour),
        ("navy", definition.navy),
        ("honour", definition.honour),
    ] {
        if value > 3 {
            return Err(field_error(field, "将领勋章等级必须在 0 到 3 之间"));
        }
    }
    if definition.source_attributes.len() > MAX_ATTRIBUTES {
        return Err(field_error(
            "sourceAttributes",
            "将领扩展属性数量超过安全上限",
        ));
    }
    for (name, value) in &definition.source_attributes {
        if CORE_ATTRIBUTES.contains(&name.as_str()) {
            return Err(field_error(
                "sourceAttributes",
                format!("将领扩展属性不能覆盖核心字段 {name}"),
            ));
        }
        validate_attribute(name, value)?;
    }
    Ok(())
}

fn parse_document(bytes: &[u8]) -> Result<DocumentIndex, CommandError> {
    if bytes.len() as u64 > MAX_XML_BYTES {
        return Err(invalid("commanderdef.xml 超过 4 MiB 安全上限"));
    }
    std::str::from_utf8(bytes).map_err(|_| invalid("commanderdef.xml 必须使用严格 UTF-8 编码"))?;
    let (xml_bytes, base_offset) = bytes
        .strip_prefix(b"\xef\xbb\xbf")
        .map_or((bytes, 0), |xml| (xml, 3));
    let mut reader = Reader::from_reader(xml_bytes);
    reader.config_mut().trim_text(false);
    let mut root_seen = false;
    let mut root_closed = false;
    let mut depth = 0usize;
    let mut events = 0usize;
    let mut commanders = Vec::new();
    let mut definitions = BTreeMap::new();
    let mut names = BTreeSet::new();
    let mut root_attributes = CommanderDefinitionSourceAttributes::new();
    let mut root_extensions = false;
    let mut active: Option<ActiveDefinition> = None;
    let mut root_insertion = None;

    loop {
        events += 1;
        if events > MAX_EVENTS {
            return Err(invalid("commanderdef.xml 事件数量超过安全上限"));
        }
        let event_start = base_offset + reader.buffer_position() as usize;
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                if depth == 0 {
                    if root_seen || element.name().as_ref() != b"commanders" {
                        return Err(invalid("commanderdef.xml 根节点必须为唯一 commanders"));
                    }
                    root_seen = true;
                    root_attributes = read_attributes(&reader, &element)?;
                } else if depth == 1 && element.name().as_ref() == b"commander" {
                    if active.is_some() || commanders.len() >= MAX_COMMANDERS {
                        return Err(invalid("将领配置嵌套无效或数量超过安全上限"));
                    }
                    active = Some(ActiveDefinition {
                        start: event_start,
                        definition: parse_definition(&reader, &element, false)?,
                        extensions_present: false,
                    });
                } else if let Some(active) = active.as_mut() {
                    active.extensions_present = true;
                } else if depth >= 1 {
                    root_extensions = true;
                }
                depth += 1;
            }
            Ok(Event::Empty(element)) => {
                if depth == 0 {
                    if root_seen || element.name().as_ref() != b"commanders" {
                        return Err(invalid("commanderdef.xml 根节点必须为唯一 commanders"));
                    }
                    root_seen = true;
                    root_closed = true;
                    root_attributes = read_attributes(&reader, &element)?;
                    root_insertion = Some(RootInsertion::ExpandEmpty {
                        range: event_start..base_offset + reader.buffer_position() as usize,
                    });
                } else if depth == 1 && element.name().as_ref() == b"commander" {
                    if commanders.len() >= MAX_COMMANDERS {
                        return Err(invalid("将领配置数量超过安全上限"));
                    }
                    let definition = parse_definition(&reader, &element, false)?;
                    add_definition(
                        &mut commanders,
                        &mut definitions,
                        &mut names,
                        definition,
                        event_start..base_offset + reader.buffer_position() as usize,
                    )?;
                } else if let Some(active) = active.as_mut() {
                    active.extensions_present = true;
                } else if depth >= 1 {
                    root_extensions = true;
                }
            }
            Ok(Event::End(element)) => {
                if depth == 0 {
                    return Err(invalid("commanderdef.xml 结束标签不平衡"));
                }
                depth -= 1;
                if depth == 1 && active.is_some() {
                    if element.name().as_ref() != b"commander" {
                        return Err(invalid("将领配置子节点结束标签无效"));
                    }
                    let mut active = active.take().expect("活动将领已确认");
                    active.definition.extensions_present = active.extensions_present;
                    add_definition(
                        &mut commanders,
                        &mut definitions,
                        &mut names,
                        active.definition,
                        active.start..base_offset + reader.buffer_position() as usize,
                    )?;
                } else if depth == 0 {
                    if element.name().as_ref() != b"commanders" || root_closed {
                        return Err(invalid("commanderdef.xml 根结束标签无效"));
                    }
                    root_closed = true;
                    root_insertion = Some(RootInsertion::BeforeEnd {
                        closing_tag_start: event_start,
                    });
                }
            }
            Ok(Event::Text(text)) => {
                let whitespace = text.decode().is_ok_and(|value| value.trim().is_empty());
                if !whitespace {
                    if let Some(active) = active.as_mut() {
                        active.extensions_present = true;
                    } else if depth == 0 {
                        return Err(invalid("commanderdef.xml 根节点外禁止非空文本"));
                    } else {
                        root_extensions = true;
                    }
                }
            }
            Ok(Event::CData(_) | Event::Comment(_) | Event::PI(_)) => {
                if let Some(active) = active.as_mut() {
                    active.extensions_present = true;
                } else if depth >= 1 {
                    root_extensions = true;
                }
            }
            Ok(Event::DocType(_) | Event::GeneralRef(_)) => {
                return Err(invalid("commanderdef.xml 禁止 DTD 或实体引用"));
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => return Err(invalid(format!("commanderdef.xml 无法解析：{error}"))),
        }
    }
    if !root_seen || !root_closed || depth != 0 || active.is_some() {
        return Err(invalid("commanderdef.xml 缺少完整根节点"));
    }
    let root_insertion = root_insertion
        .ok_or_else(|| invalid("commanderdef.xml 缺少可验证的根节点写入位置"))?;
    Ok(DocumentIndex {
        project: CanonicalCommanderDefinitionProject {
            initialized: true,
            file: None,
            commanders,
            extensions_present: root_extensions,
            source_attributes: root_attributes,
        },
        definitions,
        root_insertion,
    })
}

fn parse_definition(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
    extensions_present: bool,
) -> Result<CanonicalCommanderDefinition, CommandError> {
    let mut attributes = read_attributes(reader, element)?;
    let definition = CanonicalCommanderDefinition {
        name: take_required(&mut attributes, "name")?,
        country: take_required(&mut attributes, "country")?,
        rank: take_level(&mut attributes, "rank", 14)?,
        infantry: take_level(&mut attributes, "infantry", 3)?,
        air_force: take_level(&mut attributes, "airforce", 3)?,
        artillery: take_level(&mut attributes, "artillery", 3)?,
        armour: take_level(&mut attributes, "armour", 3)?,
        navy: take_level(&mut attributes, "navy", 3)?,
        honour: take_level(&mut attributes, "honour", 3)?,
        extensions_present,
        source_attributes: attributes,
    };
    validate_imported_commander_definition(&definition)?;
    Ok(definition)
}

fn read_attributes(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
) -> Result<CommanderDefinitionSourceAttributes, CommandError> {
    let mut attributes = CommanderDefinitionSourceAttributes::new();
    for attribute in element.attributes().with_checks(true) {
        let attribute = attribute.map_err(|error| invalid(format!("XML 属性无效：{error}")))?;
        let name = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| invalid("XML 属性名必须使用 UTF-8"))?
            .to_owned();
        let value = attribute
            .decoded_and_normalized_value(XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|error| invalid(format!("无法解析 XML 属性 {name}：{error}")))?
            .into_owned();
        if attributes.insert(name.clone(), value).is_some() {
            return Err(invalid(format!("XML 属性重复：{name}")));
        }
    }
    if attributes.len() > MAX_ATTRIBUTES {
        return Err(invalid("XML 属性数量超过安全上限"));
    }
    for (name, value) in &attributes {
        validate_attribute(name, value)?;
    }
    Ok(attributes)
}

fn take_required(
    attributes: &mut CommanderDefinitionSourceAttributes,
    name: &str,
) -> Result<String, CommandError> {
    attributes
        .remove(name)
        .ok_or_else(|| invalid(format!("commander 缺少 {name} 属性")))
}

fn take_level(
    attributes: &mut CommanderDefinitionSourceAttributes,
    name: &str,
    maximum: u8,
) -> Result<u8, CommandError> {
    let value = take_required(attributes, name)?;
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(invalid(format!("commander.{name} 必须是无符号十进制整数")));
    }
    let parsed = value
        .parse::<u8>()
        .map_err(|_| invalid(format!("commander.{name} 超出整数范围")))?;
    if parsed > maximum {
        return Err(invalid(format!(
            "commander.{name} 必须在 0 到 {maximum} 之间"
        )));
    }
    Ok(parsed)
}

fn add_definition(
    commanders: &mut Vec<CanonicalCommanderDefinition>,
    definitions: &mut BTreeMap<String, DefinitionRange>,
    names: &mut BTreeSet<String>,
    definition: CanonicalCommanderDefinition,
    range: Range<usize>,
) -> Result<(), CommandError> {
    let key = normalized_name(&definition.name);
    if !names.insert(key.clone()) {
        return Err(invalid(format!(
            "commanderdef.xml 包含大小写不敏感的重复将领 {}",
            definition.name
        )));
    }
    commanders.push(definition.clone());
    definitions.insert(key, DefinitionRange { range, definition });
    Ok(())
}

fn encode_definition(definition: &CanonicalCommanderDefinition) -> Result<Vec<u8>, CommandError> {
    validate_commander_definition(definition)?;
    if definition.extensions_present {
        return Err(edit_blocked(
            "目标将领包含未建模子节点、文本或注释，不能无损改写",
        ));
    }
    let mut start = BytesStart::new("commander");
    let rank = definition.rank.to_string();
    let infantry = definition.infantry.to_string();
    let air_force = definition.air_force.to_string();
    let artillery = definition.artillery.to_string();
    let armour = definition.armour.to_string();
    let navy = definition.navy.to_string();
    let honour = definition.honour.to_string();
    for (name, value) in [
        ("name", definition.name.as_str()),
        ("country", definition.country.as_str()),
        ("rank", rank.as_str()),
        ("infantry", infantry.as_str()),
        ("airforce", air_force.as_str()),
        ("artillery", artillery.as_str()),
        ("armour", armour.as_str()),
        ("navy", navy.as_str()),
        ("honour", honour.as_str()),
    ] {
        start.push_attribute((name, value));
    }
    for (name, value) in &definition.source_attributes {
        start.push_attribute((name.as_str(), value.as_str()));
    }
    let mut writer = Writer::new(Vec::new());
    writer
        .write_event(Event::Empty(start))
        .map_err(|error| invalid(format!("无法编码将领配置：{error}")))?;
    Ok(writer.into_inner())
}

fn rewrite_commander_name(
    bytes: &[u8],
    current_name: &str,
    new_name: &str,
) -> Result<Vec<u8>, CommandError> {
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(false);
    let mut output = Vec::with_capacity(bytes.len().saturating_add(new_name.len()));
    if bytes.starts_with(b"\xef\xbb\xbf") {
        output.extend_from_slice(b"\xef\xbb\xbf");
    }
    let mut writer = Writer::new(output);
    let mut replaced = 0usize;
    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法重写将领身份：{error}")))?;
        match event {
            Event::Start(element) if element.name().as_ref() == b"commander" => {
                let rewritten = rewrite_name_attribute(&reader, &element, current_name, new_name)?;
                replaced = replaced.saturating_add(usize::from(rewritten.1));
                writer
                    .write_event(Event::Start(rewritten.0))
                    .map_err(|error| invalid(format!("无法写入将领身份：{error}")))?;
            }
            Event::Empty(element) if element.name().as_ref() == b"commander" => {
                let rewritten = rewrite_name_attribute(&reader, &element, current_name, new_name)?;
                replaced = replaced.saturating_add(usize::from(rewritten.1));
                writer
                    .write_event(Event::Empty(rewritten.0))
                    .map_err(|error| invalid(format!("无法写入将领身份：{error}")))?;
            }
            Event::Eof => break,
            event => writer
                .write_event(event)
                .map_err(|error| invalid(format!("无法写入将领配置：{error}")))?,
        }
    }
    if replaced != 1 {
        return Err(working_copy_error(format!(
            "将领身份重命名必须精确命中一个定义，实际命中 {replaced} 个"
        )));
    }
    Ok(writer.into_inner())
}

fn rewrite_name_attribute<'a>(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'a>,
    current_name: &str,
    new_name: &str,
) -> Result<(BytesStart<'static>, bool), CommandError> {
    let mut rewritten = BytesStart::new("commander");
    let mut matched = false;
    for attribute in element.attributes().with_checks(true) {
        let attribute = attribute.map_err(|error| invalid(format!("commander 属性无效：{error}")))?;
        let key = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| invalid("commander 属性名不是 UTF-8"))?;
        let value = attribute
            .decoded_and_normalized_value(XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|error| invalid(format!("commander 属性 {key} 无法解码：{error}")))?;
        if key == "name" && value == current_name {
            rewritten.push_attribute((key, new_name));
            matched = true;
        } else {
            rewritten.push_attribute((key, value.as_ref()));
        }
    }
    Ok((rewritten.into_owned(), matched))
}

fn verify_edit_boundary(
    current: &CanonicalCommanderDefinition,
    replacement: &CanonicalCommanderDefinition,
) -> Result<(), CommandError> {
    if current.name != replacement.name {
        return Err(edit_blocked("将领名称属于全局引用身份，v1 不允许改名"));
    }
    if current.extensions_present != replacement.extensions_present
        || current.source_attributes != replacement.source_attributes
    {
        return Err(edit_blocked(
            "将领未建模 XML 扩展属于只读数据，不能通过字段编辑修改",
        ));
    }
    if current.extensions_present {
        return Err(edit_blocked(
            "目标将领包含未建模子节点、文本或注释，不能无损改写",
        ));
    }
    Ok(())
}

fn verify_single_target_update(
    before: &CanonicalCommanderDefinitionProject,
    after: &CanonicalCommanderDefinitionProject,
    replacement: &CanonicalCommanderDefinition,
) -> Result<(), CommandError> {
    if !after.initialized
        || before.commanders.len() != after.commanders.len()
        || before.extensions_present != after.extensions_present
        || before.source_attributes != after.source_attributes
    {
        return Err(working_copy_error(
            "将领配置写入改变了根结构、扩展属性或定义数量",
        ));
    }
    for (left, right) in before.commanders.iter().zip(&after.commanders) {
        if left.name == replacement.name {
            if right != replacement {
                return Err(working_copy_error("目标将领配置写入结果不一致"));
            }
        } else if left != right {
            return Err(working_copy_error("非目标将领配置在写入时发生变化"));
        }
    }
    Ok(())
}

fn verify_identity_rename(
    before: &CanonicalCommanderDefinitionProject,
    after: &CanonicalCommanderDefinitionProject,
    current_name: &str,
    new_name: &str,
) -> Result<(), CommandError> {
    if !after.initialized
        || before.commanders.len() != after.commanders.len()
        || before.extensions_present != after.extensions_present
        || before.source_attributes != after.source_attributes
    {
        return Err(working_copy_error(
            "将领身份重命名改变了根结构、扩展属性或定义数量",
        ));
    }
    let mut changed = 0usize;
    for (left, right) in before.commanders.iter().zip(&after.commanders) {
        if left.name == current_name {
            let mut expected = left.clone();
            expected.name = new_name.into();
            if right != &expected {
                return Err(working_copy_error("将领身份重命名后的定义状态不一致"));
            }
            changed = changed.saturating_add(1);
        } else if left != right {
            return Err(working_copy_error(
                "将领身份重命名改变了非目标定义",
            ));
        }
    }
    if changed != 1 {
        return Err(working_copy_error(
            "将领身份重命名后的目标定义数量不为 1",
        ));
    }
    Ok(())
}

fn verify_single_append(
    before: &CanonicalCommanderDefinitionProject,
    after: &CanonicalCommanderDefinitionProject,
    addition: &CanonicalCommanderDefinition,
) -> Result<(), CommandError> {
    if !after.initialized
        || after.commanders.len() != before.commanders.len() + 1
        || before.extensions_present != after.extensions_present
        || before.source_attributes != after.source_attributes
        || before.commanders.as_slice()
            != &after.commanders[..before.commanders.len()]
        || after.commanders.last() != Some(addition)
    {
        return Err(working_copy_error(
            "新增将领写入改变了既有定义、根结构或追加顺序",
        ));
    }
    Ok(())
}

fn append_definition(
    bytes: &[u8],
    index: &DocumentIndex,
    fragment: &[u8],
) -> Result<Vec<u8>, CommandError> {
    match &index.root_insertion {
        RootInsertion::BeforeEnd { closing_tag_start } => {
            let closing_tag_start = *closing_tag_start;
            let Some((line_start, closing_indent)) = line_indentation(bytes, closing_tag_start)
            else {
                return replace_range(
                    bytes,
                    closing_tag_start..closing_tag_start,
                    fragment,
                );
            };
            let line_ending = line_ending_before(bytes, line_start)
                .unwrap_or_else(|| preferred_line_ending(bytes));
            let child_indent = index
                .definitions
                .values()
                .max_by_key(|definition| definition.range.start)
                .and_then(|definition| line_indentation(bytes, definition.range.start))
                .map(|(_, indent)| indent.to_vec())
                .unwrap_or_else(|| nested_indent(closing_indent));
            let mut insertion = Vec::with_capacity(
                child_indent.len() + fragment.len() + line_ending.len() + closing_indent.len(),
            );
            insertion.extend_from_slice(&child_indent);
            insertion.extend_from_slice(fragment);
            insertion.extend_from_slice(line_ending);
            insertion.extend_from_slice(closing_indent);
            replace_range(bytes, line_start..closing_tag_start, &insertion)
        }
        RootInsertion::ExpandEmpty { range } => {
            let root = bytes
                .get(range.clone())
                .ok_or_else(|| CommandError::internal("将领配置根节点范围越界"))?;
            if !root.ends_with(b"/>") {
                return Err(working_copy_error("空 commanders 根节点字节形态无法安全展开"));
            }
            let root_indent = line_indentation(bytes, range.start)
                .map(|(_, indent)| indent)
                .unwrap_or_default();
            let child_indent = nested_indent(root_indent);
            let line_ending = preferred_line_ending(bytes);
            let mut replacement = Vec::with_capacity(
                root.len()
                    + child_indent.len()
                    + fragment.len()
                    + root_indent.len()
                    + line_ending.len() * 2
                    + 16,
            );
            replacement.extend_from_slice(&root[..root.len() - 2]);
            replacement.push(b'>');
            replacement.extend_from_slice(line_ending);
            replacement.extend_from_slice(&child_indent);
            replacement.extend_from_slice(fragment);
            replacement.extend_from_slice(line_ending);
            replacement.extend_from_slice(root_indent);
            replacement.extend_from_slice(b"</commanders>");
            replace_range(bytes, range.clone(), &replacement)
        }
    }
}

fn line_indentation(bytes: &[u8], position: usize) -> Option<(usize, &[u8])> {
    if position > bytes.len() {
        return None;
    }
    let line_start = bytes[..position]
        .iter()
        .rposition(|byte| matches!(*byte, b'\n' | b'\r'))
        .map_or(0, |index| index + 1);
    let indent = &bytes[line_start..position];
    indent
        .iter()
        .all(|byte| matches!(*byte, b' ' | b'\t'))
        .then_some((line_start, indent))
}

fn line_ending_before(bytes: &[u8], line_start: usize) -> Option<&'static [u8]> {
    if line_start >= 2 && &bytes[line_start - 2..line_start] == b"\r\n" {
        Some(b"\r\n")
    } else if line_start >= 1 && bytes[line_start - 1] == b'\n' {
        Some(b"\n")
    } else if line_start >= 1 && bytes[line_start - 1] == b'\r' {
        Some(b"\r")
    } else {
        None
    }
}

fn preferred_line_ending(bytes: &[u8]) -> &'static [u8] {
    if bytes.windows(2).any(|window| window == b"\r\n") {
        b"\r\n"
    } else if bytes.contains(&b'\r') && !bytes.contains(&b'\n') {
        b"\r"
    } else {
        b"\n"
    }
}

fn nested_indent(parent: &[u8]) -> Vec<u8> {
    let mut indent = parent.to_vec();
    if parent.last() == Some(&b'\t') {
        indent.push(b'\t');
    } else {
        indent.extend_from_slice(b"  ");
    }
    indent
}

fn replace_range(
    bytes: &[u8],
    range: Range<usize>,
    replacement: &[u8],
) -> Result<Vec<u8>, CommandError> {
    if range.start > range.end || range.end > bytes.len() {
        return Err(CommandError::internal("将领配置写入范围越界"));
    }
    let size = bytes
        .len()
        .saturating_sub(range.len())
        .saturating_add(replacement.len());
    if size as u64 > MAX_XML_BYTES {
        return Err(invalid("commanderdef.xml 写入后超过 4 MiB 安全上限"));
    }
    let mut output = Vec::with_capacity(size);
    output.extend_from_slice(&bytes[..range.start]);
    output.extend_from_slice(replacement);
    output.extend_from_slice(&bytes[range.end..]);
    Ok(output)
}

fn validate_imported_name(value: &str) -> Result<(), CommandError> {
    validate_name(value, MAX_IMPORTED_COMMANDER_NAME_BYTES)
}

fn validate_runtime_name(value: &str) -> Result<(), CommandError> {
    validate_name(value, MAX_RUNTIME_COMMANDER_NAME_BYTES)
}

fn validate_name(value: &str, maximum_bytes: usize) -> Result<(), CommandError> {
    if value.is_empty()
        || value.len() > maximum_bytes
        || value.trim() != value
        || value.chars().any(char::is_control)
    {
        return Err(field_error(
            "name",
            format!("将领名称必须是 1..{maximum_bytes} UTF-8 字节、无首尾空白和控制字符"),
        ));
    }
    Ok(())
}

fn validate_country(value: &str) -> Result<(), CommandError> {
    if value.is_empty()
        || value.len() > 32
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    {
        return Err(field_error(
            "country",
            "将领国家标识必须是 1..32 个 ASCII 字母、数字、下划线或连字符",
        ));
    }
    Ok(())
}

fn validate_attribute(name: &str, value: &str) -> Result<(), CommandError> {
    if name.is_empty()
        || name.len() > 64
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b':' | b'.'))
        || value.len() > 4_096
        || value.chars().any(char::is_control)
    {
        return Err(invalid("commanderdef.xml 包含无效或过长扩展属性"));
    }
    Ok(())
}

fn file_identity(bytes: &[u8]) -> CanonicalCommanderDefinitionFile {
    CanonicalCommanderDefinitionFile {
        path: COMMANDER_DEFINITIONS_FILE.into(),
        byte_length: bytes.len() as u64,
        sha256: format!("{:x}", Sha256::digest(bytes)),
    }
}

fn empty_project() -> CanonicalCommanderDefinitionProject {
    CanonicalCommanderDefinitionProject {
        initialized: false,
        file: None,
        commanders: Vec::new(),
        extensions_present: false,
        source_attributes: CommanderDefinitionSourceAttributes::new(),
    }
}

fn normalized_name(value: &str) -> String {
    value.to_lowercase()
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_COMMANDER_DEFINITIONS", message, false)
}

fn edit_blocked(message: impl Into<String>) -> CommandError {
    CommandError::new("COMMANDER_DEFINITION_EDIT_BLOCKED", message, false)
}

fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}

fn field_error(field: &str, message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_COMMANDER_DEFINITION", message, false).field(field)
}
