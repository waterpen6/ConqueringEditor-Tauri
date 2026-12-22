use std::{
    collections::BTreeMap,
    fs,
    path::Path,
};

use domain::{
    CanonicalBattleDialogue, CanonicalCommanderReference, CanonicalScenario,
    CanonicalScenarioMode, CommandError, CommanderReferenceKind,
};
use quick_xml::{
    events::{BytesStart, Event},
    Reader, Writer, XmlVersion,
};
use sha2::{Digest, Sha256};

use crate::scenario_xml::{
    is_scenario_xml_file_name, load_verified_scenario_xml_working_copy, parse_scenario_xml,
    ScenarioXmlContract, ScenarioXmlStateFile,
};

pub const TUTORIAL_SCENARIO_FILE: &str = "tutorails.xml";

const MAX_REFERENCE_DOCUMENT_BYTES: u64 = 16 * 1024 * 1024;
const MAX_REFERENCE_DOCUMENT_ELEMENTS: usize = 100_000;
const MAX_REFERENCE_DOCUMENT_DEPTH: usize = 64;
const MAX_REFERENCE_ATTRIBUTE_COUNT: usize = 128;
const MAX_REFERENCE_ATTRIBUTE_BYTES: usize = 4_096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReferenceListKind {
    Country,
    Dialogue,
    Area,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TutorialCommanderReferenceContract {
    pub file_name: String,
    pub byte_length: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TutorialCommanderReferenceInspection {
    pub contract: TutorialCommanderReferenceContract,
    pub references: Vec<CanonicalCommanderReference>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TutorialCommanderReferenceStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedTutorialCommanderReferenceRename {
    pub state_file: TutorialCommanderReferenceStateFile,
    pub inspection: TutorialCommanderReferenceInspection,
    pub changed: bool,
}

pub fn inspect_scenario_for_commander_references(
    path: &Path,
) -> Result<CanonicalScenario, CommandError> {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| is_scenario_xml_file_name(name))
        .ok_or_else(|| invalid("指挥官引用场景文件名不受支持"))?;
    let bytes = read_regular_xml(path, "场景")?;
    parse_scenario_xml(&bytes, file_name).map_err(|error| {
        invalid(format!(
            "无法为指挥官引用索引解析场景 {file_name}：{}",
            error.message
        ))
    })
}

pub fn commander_references_from_scenario(
    scenario: &CanonicalScenario,
    resource_path: &str,
    tutorial: bool,
) -> Vec<CanonicalCommanderReference> {
    let country_kind = if tutorial {
        CommanderReferenceKind::TutorialCountry
    } else {
        CommanderReferenceKind::ScenarioCountry
    };
    let dialogue_kind = if tutorial {
        CommanderReferenceKind::TutorialDialogue
    } else {
        CommanderReferenceKind::ScenarioDialogue
    };
    let country_references = scenario
        .countries
        .iter()
        .enumerate()
        .filter(|(_, country)| !country.commander.is_empty())
        .map(|(index, country)| CanonicalCommanderReference {
            identity: country.commander.clone(),
            kind: country_kind,
            resource_path: resource_path.to_owned(),
            locator: format!("countries[{index}].commander"),
        });
    let dialogue_references = scenario
        .dialogues
        .iter()
        .enumerate()
        .filter(|(_, dialogue)| !dialogue.commander.is_empty())
        .map(|(index, dialogue)| CanonicalCommanderReference {
            identity: dialogue.commander.clone(),
            kind: dialogue_kind,
            resource_path: resource_path.to_owned(),
            locator: format!("dialogues[{index}].commander"),
        });
    let army_references = scenario.areas.values().flat_map(|area| {
        area.armies.iter().enumerate().filter_map(move |(index, army)| {
            army.source_attributes.get("commanderPortrait").filter(|name| !name.is_empty())
                .map(|name| CanonicalCommanderReference {
                    identity: name.clone(),
                    kind: CommanderReferenceKind::ScenarioArmyPortrait,
                    resource_path: resource_path.to_owned(),
                    locator: format!("areas[{}].armies[{index}].commanderPortrait", area.id),
                })
        })
    });
    country_references.chain(dialogue_references).chain(army_references).collect()
}

pub fn inspect_tutorial_commander_references(
    path: &Path,
    resource_path: &str,
) -> Result<Vec<CanonicalCommanderReference>, CommandError> {
    inspect_tutorial_commander_reference_document(path, resource_path)
        .map(|inspection| inspection.references)
}

pub fn inspect_tutorial_commander_reference_document(
    path: &Path,
    resource_path: &str,
) -> Result<TutorialCommanderReferenceInspection, CommandError> {
    if path.file_name().and_then(|name| name.to_str()) != Some(TUTORIAL_SCENARIO_FILE) {
        return Err(invalid("教程指挥官引用文件必须精确命名为 tutorails.xml"));
    }
    let bytes = read_regular_xml(path, "教程")?;
    let references = inspect_tutorial_commander_reference_bytes(&bytes, resource_path)?;
    Ok(TutorialCommanderReferenceInspection {
        contract: TutorialCommanderReferenceContract {
            file_name: TUTORIAL_SCENARIO_FILE.into(),
            byte_length: bytes.len() as u64,
            sha256: sha256_hex(&bytes),
        },
        references,
    })
}

pub fn read_tutorial_commander_reference_state_file(
    root: &Path,
    expected: &TutorialCommanderReferenceInspection,
    resource_path: &str,
) -> Result<TutorialCommanderReferenceStateFile, CommandError> {
    let actual = inspect_tutorial_commander_reference_document(
        &root.join(TUTORIAL_SCENARIO_FILE),
        resource_path,
    )?;
    if &actual != expected {
        return Err(verification(
            "tutorails.xml 工作副本的引用、长度或 SHA-256 已改变",
        ));
    }
    let bytes = read_regular_xml(&root.join(TUTORIAL_SCENARIO_FILE), "教程")?;
    Ok(TutorialCommanderReferenceStateFile {
        relative_path: TUTORIAL_SCENARIO_FILE.into(),
        bytes,
    })
}

pub fn encode_tutorial_commander_identity_rename(
    root: &Path,
    expected: &TutorialCommanderReferenceInspection,
    resource_path: &str,
    current_name: &str,
    new_name: &str,
) -> Result<GeneratedTutorialCommanderReferenceRename, CommandError> {
    validate_imported_identity_name(current_name)?;
    validate_runtime_identity_name(new_name)?;
    let state = read_tutorial_commander_reference_state_file(root, expected, resource_path)?;
    if current_name == new_name {
        return Ok(GeneratedTutorialCommanderReferenceRename {
            state_file: state,
            inspection: expected.clone(),
            changed: false,
        });
    }
    let (bytes, changed_count) = rewrite_commander_reference_attributes(
        &state.bytes,
        current_name,
        new_name,
        "教程",
    )?;
    if changed_count == 0 {
        return Err(verification(format!(
            "tutorails.xml 不包含要重命名的指挥官身份 {current_name}"
        )));
    }
    let references = inspect_tutorial_commander_reference_bytes(&bytes, resource_path)?;
    let expected_references = expected
        .references
        .iter()
        .cloned()
        .map(|mut reference| {
            if reference.identity == current_name {
                reference.identity = new_name.into();
            }
            reference
        })
        .collect::<Vec<_>>();
    if references != expected_references {
        return Err(verification(
            "tutorails.xml 指挥官身份重命名改变了非目标引用",
        ));
    }
    let inspection = TutorialCommanderReferenceInspection {
        contract: TutorialCommanderReferenceContract {
            file_name: TUTORIAL_SCENARIO_FILE.into(),
            byte_length: bytes.len() as u64,
            sha256: sha256_hex(&bytes),
        },
        references,
    };
    Ok(GeneratedTutorialCommanderReferenceRename {
        state_file: TutorialCommanderReferenceStateFile {
            relative_path: TUTORIAL_SCENARIO_FILE.into(),
            bytes,
        },
        inspection,
        changed: true,
    })
}

pub fn encode_scenario_commander_identity_rename(
    root: &Path,
    contract: &ScenarioXmlContract,
    current_name: &str,
    new_name: &str,
) -> Result<ScenarioXmlStateFile, CommandError> {
    validate_imported_identity_name(current_name)?;
    validate_runtime_identity_name(new_name)?;
    let mut expected = load_verified_scenario_xml_working_copy(root, contract)?;
    let path = root.join(&contract.file_name);
    let source = fs::read(&path).map_err(|error| {
        invalid(format!("无法读取指挥官引用场景 {}：{error}", contract.file_name))
    })?;
    let mut expected_changes = 0usize;
    for country in &mut expected.countries {
        if country.commander == current_name {
            country.commander = new_name.into();
            expected_changes = expected_changes.saturating_add(1);
        }
    }
    for dialogue in &mut expected.dialogues {
        if dialogue.commander == current_name {
            dialogue.commander = new_name.into();
            expected_changes = expected_changes.saturating_add(1);
        }
    }
    for army in expected.areas.values_mut().flat_map(|area| &mut area.armies) {
        if army.source_attributes.get("commanderPortrait").is_some_and(|value| value == current_name) {
            army.source_attributes.insert("commanderPortrait".into(), new_name.into());
            expected_changes += 1;
        }
    }
    if expected_changes == 0 {
        return Err(verification(format!(
            "场景 {} 不包含要重命名的指挥官身份 {current_name}",
            contract.file_name
        )));
    }
    let (bytes, changed_count) = rewrite_commander_reference_attributes(
        &source,
        current_name,
        new_name,
        &contract.file_name,
    )?;
    if changed_count != expected_changes {
        return Err(verification(format!(
            "场景 {} 指挥官引用重命名命中数量不一致",
            contract.file_name
        )));
    }
    let parsed = parse_scenario_xml(&bytes, &contract.file_name)?;
    if parsed != expected {
        return Err(verification(format!(
            "场景 {} 指挥官身份重命名改变了非目标领域状态",
            contract.file_name
        )));
    }
    Ok(ScenarioXmlStateFile {
        relative_path: contract.file_name.clone(),
        bytes,
    })
}

fn inspect_tutorial_commander_reference_bytes(
    bytes: &[u8],
    resource_path: &str,
) -> Result<Vec<CanonicalCommanderReference>, CommandError> {
    let source = std::str::from_utf8(bytes)
        .map_err(|_| invalid("教程 XML 必须使用 UTF-8 编码"))?;
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut depth = 0usize;
    let mut element_count = 0usize;
    let mut root_seen = false;
    let mut root_closed = false;
    let mut current_list = None;
    let mut country_list_seen = false;
    let mut dialogue_list_seen = false;
    let mut country_index = 0usize;
    let mut dialogue_index = 0usize;
    let mut references = Vec::new();

    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法解析教程 XML：{error}")))?;
        match event {
            Event::Start(event) => {
                element_count = element_count.saturating_add(1);
                if element_count > MAX_REFERENCE_DOCUMENT_ELEMENTS
                    || depth >= MAX_REFERENCE_DOCUMENT_DEPTH
                {
                    return Err(invalid("教程 XML 的元素数量或嵌套深度超过安全上限"));
                }
                if depth == 0 {
                    if root_seen || event.name().as_ref() != b"battle" {
                        return Err(invalid("教程 XML 必须只有一个 battle 根节点"));
                    }
                    root_seen = true;
                } else if depth == 1 && event.name().as_ref() == b"list" {
                    let attributes = reference_attributes(&reader, &event)?;
                    current_list = match attributes.get("name").map(String::as_str) {
                        Some("country") => {
                            if country_list_seen {
                                return Err(invalid("教程 XML 包含重复的 country 列表"));
                            }
                            country_list_seen = true;
                            Some(ReferenceListKind::Country)
                        }
                        Some("dialogue") => {
                            if dialogue_list_seen {
                                return Err(invalid("教程 XML 包含重复的 dialogue 列表"));
                            }
                            dialogue_list_seen = true;
                            Some(ReferenceListKind::Dialogue)
                        }
                        _ => Some(ReferenceListKind::Other),
                    };
                } else if depth == 2 {
                    append_tutorial_reference(
                        &reader,
                        &event,
                        current_list,
                        resource_path,
                        &mut country_index,
                        &mut dialogue_index,
                        &mut references,
                    )?;
                }
                depth += 1;
            }
            Event::Empty(event) => {
                element_count = element_count.saturating_add(1);
                if element_count > MAX_REFERENCE_DOCUMENT_ELEMENTS {
                    return Err(invalid("教程 XML 的元素数量超过安全上限"));
                }
                if depth == 0 {
                    return Err(invalid("教程 XML 的 battle 根节点不能为空节点"));
                }
                if depth == 1 && event.name().as_ref() == b"list" {
                    let attributes = reference_attributes(&reader, &event)?;
                    let seen = match attributes.get("name").map(String::as_str) {
                        Some("country") => Some(&mut country_list_seen),
                        Some("dialogue") => Some(&mut dialogue_list_seen),
                        _ => None,
                    };
                    if let Some(seen) = seen {
                        if *seen { return Err(invalid("教程 XML 包含重复的 country 或 dialogue 列表")); }
                        *seen = true;
                    }
                }
                if depth == 2 {
                    append_tutorial_reference(
                        &reader,
                        &event,
                        current_list,
                        resource_path,
                        &mut country_index,
                        &mut dialogue_index,
                        &mut references,
                    )?;
                }
            }
            Event::End(event) => {
                if depth == 0 {
                    return Err(invalid("教程 XML 的结束标签不平衡"));
                }
                depth -= 1;
                if depth == 1 && event.name().as_ref() == b"list" {
                    current_list = None;
                } else if depth == 0 {
                    if event.name().as_ref() != b"battle" || root_closed {
                        return Err(invalid("教程 XML 的根节点结束标签无效"));
                    }
                    root_closed = true;
                }
            }
            Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(invalid("教程 XML 包含不允许的 DTD 或实体引用"));
            }
            Event::Eof => break,
            _ => {}
        }
    }

    if !root_seen || !root_closed || depth != 0 || !country_list_seen || !dialogue_list_seen {
        return Err(invalid(
            "教程 XML 缺少完整 battle 根节点、country 列表或 dialogue 列表",
        ));
    }
    Ok(references)
}

fn rewrite_commander_reference_attributes(
    bytes: &[u8],
    current_name: &str,
    new_name: &str,
    context: &str,
) -> Result<(Vec<u8>, usize), CommandError> {
    let has_bom = bytes.starts_with(&[0xEF, 0xBB, 0xBF]);
    let source = if has_bom { &bytes[3..] } else { bytes };
    std::str::from_utf8(source)
        .map_err(|_| invalid(format!("{context} XML 必须使用 UTF-8 编码")))?;
    let mut reader = Reader::from_reader(source);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new(Vec::with_capacity(bytes.len().saturating_add(new_name.len())));
    let mut depth = 0usize;
    let mut current_list = None;
    let mut changed = 0usize;
    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法重写 {context} 指挥官引用：{error}")))?;
        match event {
            Event::Start(element) => {
                if depth == 1 && element.name().as_ref() == b"list" {
                    let attributes = reference_attributes(&reader, &element)?;
                    current_list = Some(match attributes.get("name").map(String::as_str) {
                        Some("country") => ReferenceListKind::Country,
                        Some("dialogue") => ReferenceListKind::Dialogue,
                        Some("area") => ReferenceListKind::Area,
                        _ => ReferenceListKind::Other,
                    });
                    writer.write_event(Event::Start(element)).map_err(|error| {
                        invalid(format!("无法写入 {context} 指挥官引用：{error}"))
                    })?;
                } else if (depth == 2 && is_reference_element(current_list, &element))
                    || (depth == 3 && current_list == Some(ReferenceListKind::Area) && element.name().as_ref() == b"army") {
                    let (element, matched) = rewrite_commander_attribute(
                        &reader,
                        &element,
                        current_name,
                        new_name,
                    )?;
                    changed = changed.saturating_add(usize::from(matched));
                    writer.write_event(Event::Start(element)).map_err(|error| {
                        invalid(format!("无法写入 {context} 指挥官引用：{error}"))
                    })?;
                } else {
                    writer.write_event(Event::Start(element)).map_err(|error| {
                        invalid(format!("无法写入 {context} 指挥官引用：{error}"))
                    })?;
                }
                depth = depth.saturating_add(1);
            }
            Event::Empty(element) if (depth == 2 && is_reference_element(current_list, &element))
                || (depth == 3 && current_list == Some(ReferenceListKind::Area) && element.name().as_ref() == b"army") => {
                let (element, matched) =
                    rewrite_commander_attribute(&reader, &element, current_name, new_name)?;
                changed = changed.saturating_add(usize::from(matched));
                writer.write_event(Event::Empty(element)).map_err(|error| {
                    invalid(format!("无法写入 {context} 指挥官引用：{error}"))
                })?;
            }
            Event::End(element) => {
                if depth == 0 {
                    return Err(invalid(format!("{context} XML 的结束标签不平衡")));
                }
                depth -= 1;
                if depth == 1 && element.name().as_ref() == b"list" {
                    current_list = None;
                }
                writer.write_event(Event::End(element)).map_err(|error| {
                    invalid(format!("无法写入 {context} 指挥官引用：{error}"))
                })?;
            }
            Event::Eof => break,
            event => writer.write_event(event).map_err(|error| {
                invalid(format!("无法写入 {context} 指挥官引用：{error}"))
            })?,
        }
    }
    let mut output = Vec::with_capacity(writer.get_ref().len().saturating_add(3));
    if has_bom {
        output.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    }
    output.extend_from_slice(&writer.into_inner());
    Ok((output, changed))
}

fn is_reference_element(
    current_list: Option<ReferenceListKind>,
    element: &BytesStart<'_>,
) -> bool {
    matches!(
        (current_list, element.name().as_ref()),
        (Some(ReferenceListKind::Country), b"country")
            | (Some(ReferenceListKind::Dialogue), b"dialogue")
    )
}

fn rewrite_commander_attribute<'a>(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'a>,
    current_name: &str,
    new_name: &str,
) -> Result<(BytesStart<'static>, bool), CommandError> {
    let element_name = std::str::from_utf8(element.name().as_ref())
        .map_err(|_| invalid("指挥官引用节点名不是 UTF-8"))?
        .to_owned();
    let mut rewritten = BytesStart::new(element_name);
    let mut matched = false;
    for attribute in element.attributes().with_checks(true) {
        let attribute = attribute.map_err(|error| invalid(format!("引用属性无效：{error}")))?;
        let key = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| invalid("引用属性名不是 UTF-8"))?;
        let value = attribute
            .decoded_and_normalized_value(XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|error| invalid(format!("引用属性 {key} 无法解码：{error}")))?;
        let target_key = if element.name().as_ref() == b"army" { "commanderPortrait" } else { "commander" };
        if key == target_key && value == current_name {
            rewritten.push_attribute((key, new_name));
            matched = true;
        } else {
            rewritten.push_attribute((key, value.as_ref()));
        }
    }
    Ok((rewritten.into_owned(), matched))
}

fn validate_imported_identity_name(value: &str) -> Result<(), CommandError> {
    validate_identity_name(value, 64)
}

fn validate_runtime_identity_name(value: &str) -> Result<(), CommandError> {
    validate_identity_name(value, 19)
}

fn validate_identity_name(value: &str, maximum_bytes: usize) -> Result<(), CommandError> {
    if value.is_empty()
        || value.trim() != value
        || value.len() > maximum_bytes
        || value.chars().any(char::is_control)
    {
        return Err(invalid(format!(
            "指挥官身份必须为 1 到 {maximum_bytes} 字节、首尾无空白且不含控制字符的 UTF-8 文本"
        )));
    }
    Ok(())
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect()
}

fn verification(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}

pub fn battle_dialogue_string_key(
    scenario: &CanonicalScenario,
    dialogue: &CanonicalBattleDialogue,
) -> Option<String> {
    if scenario.mode != CanonicalScenarioMode::Battle || dialogue.text.is_some() {
        return None;
    }
    let lower = scenario.file_name.to_ascii_lowercase();
    let stem = lower.strip_suffix(".xml")?;
    let suffix = stem.strip_prefix("battle_")?;
    let split = suffix.bytes().position(|byte| byte.is_ascii_digit())?;
    if split == 0
        || split == suffix.len()
        || !suffix[..split]
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'-')
        || !suffix[split..].bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    Some(format!(
        "{} battle {} {} {}",
        &suffix[..split],
        &suffix[split..],
        dialogue.commander,
        dialogue.index
    ))
}

fn append_tutorial_reference(
    reader: &Reader<&[u8]>,
    event: &quick_xml::events::BytesStart<'_>,
    current_list: Option<ReferenceListKind>,
    resource_path: &str,
    country_index: &mut usize,
    dialogue_index: &mut usize,
    references: &mut Vec<CanonicalCommanderReference>,
) -> Result<(), CommandError> {
    let (expected_name, kind, index) = match current_list {
        Some(ReferenceListKind::Country) => (
            b"country".as_slice(),
            CommanderReferenceKind::TutorialCountry,
            country_index,
        ),
        Some(ReferenceListKind::Dialogue) => (
            b"dialogue".as_slice(),
            CommanderReferenceKind::TutorialDialogue,
            dialogue_index,
        ),
        _ => return Ok(()),
    };
    if event.name().as_ref() != expected_name {
        return Ok(());
    }
    let attributes = reference_attributes(reader, event)?;
    let current_index = *index;
    *index = current_index.saturating_add(1);
    let Some(identity) = attributes
        .get("commander")
        .filter(|identity| !identity.is_empty())
    else {
        return Ok(());
    };
    references.push(CanonicalCommanderReference {
        identity: identity.clone(),
        kind,
        resource_path: resource_path.to_owned(),
        locator: match kind {
            CommanderReferenceKind::TutorialCountry => {
                format!("countries[{current_index}].commander")
            }
            CommanderReferenceKind::TutorialDialogue => {
                format!("dialogues[{current_index}].commander")
            }
            _ => unreachable!(),
        },
    });
    Ok(())
}

fn reference_attributes(
    reader: &Reader<&[u8]>,
    event: &quick_xml::events::BytesStart<'_>,
) -> Result<BTreeMap<String, String>, CommandError> {
    let mut values = BTreeMap::new();
    for (index, attribute) in event.attributes().with_checks(true).enumerate() {
        if index >= MAX_REFERENCE_ATTRIBUTE_COUNT {
            return Err(invalid("教程 XML 单个元素的属性数量超过安全上限"));
        }
        let attribute = attribute.map_err(|error| invalid(format!("XML 属性无效：{error}")))?;
        let name = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| invalid("XML 属性名必须使用 UTF-8"))?
            .to_owned();
        if name.is_empty() || name.len() > 128 {
            return Err(invalid("XML 属性名为空或超出长度上限"));
        }
        let value = attribute
            .decoded_and_normalized_value(XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|error| invalid(format!("无法解析 XML 属性 {name}：{error}")))?
            .into_owned();
        if value.len() > MAX_REFERENCE_ATTRIBUTE_BYTES || value.chars().any(|value| value == '\0')
        {
            return Err(invalid(format!("XML 属性 {name} 超出长度或包含 NUL")));
        }
        if values.insert(name.clone(), value).is_some() {
            return Err(invalid(format!("XML 属性重复：{name}")));
        }
    }
    Ok(values)
}

fn read_regular_xml(path: &Path, label: &str) -> Result<Vec<u8>, CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| invalid(format!("无法读取{label} XML 元数据：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid(format!("{label} XML 必须是非符号链接的普通文件")));
    }
    if metadata.len() > MAX_REFERENCE_DOCUMENT_BYTES {
        return Err(invalid(format!("{label} XML 超过 16 MiB 安全上限")));
    }
    fs::read(path).map_err(|error| invalid(format!("无法读取{label} XML：{error}")))
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_COMMANDER_REFERENCE_DOCUMENT", message, false)
}
