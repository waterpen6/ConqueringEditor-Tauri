use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use domain::{
    ArmyDefinitionIdentity, CanonicalArmyDefinition, CanonicalArmyDefinitionCatalog,
    CanonicalArmyDefinitionGroup, CanonicalArmyDefinitionPlacement, CanonicalArmyMatchup,
    CommandError,
};
use quick_xml::{
    events::{BytesEnd, BytesStart, Event},
    Reader, Writer,
};

const FILE_NAME: &str = "armydef.xml";
#[path = "army_combat_rules.rs"]
mod combat_rules;
use combat_rules::{rewrite_combat_rules, validate_combat_rules};
const MAX_XML_BYTES: u64 = 16 * 1024 * 1024;
const MAX_EVENTS: usize = 100_000;
const MAX_GROUPS: usize = 1_024;
const MAX_DEFINITIONS: usize = 20_000;
const MAX_MATCHUPS: usize = 256;
const MAX_ATTRIBUTES: usize = 128;
const MAX_VALUE_BYTES: usize = 4_096;
const CORE_ATTRIBUTES: &[&str] = &["type", "strength", "movement", "minatk", "maxatk"];
const ZERO_STRENGTH_UTILITY_TYPES: &[&str] = &[
    "carrier",
    "airstrike",
    "bomber",
    "airborne",
    "nuclearbomb",
    "运输船",
    "空袭",
    "轰炸机",
    "空降兵",
    "核弹",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArmyDefinitionXmlStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
    pub catalog: CanonicalArmyDefinitionCatalog,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArmyDefinitionMutation {
    RemoveCountry { country_id: String },
    SetCombatRules { rules: domain::ArmyCombatRules },
    Put {
        original: Option<ArmyDefinitionIdentity>,
        placement: CanonicalArmyDefinitionPlacement,
    },
    Clone {
        source: ArmyDefinitionIdentity,
        target: ArmyDefinitionIdentity,
    },
    Remove {
        identity: ArmyDefinitionIdentity,
    },
    SetCountries {
        source: ArmyDefinitionIdentity,
        country_ids: Vec<String>,
    },
}

#[derive(Debug, Clone)]
struct DefinitionRange {
    range: std::ops::Range<usize>,
    definition: CanonicalArmyDefinition,
}

#[derive(Debug, Clone)]
struct GroupRange {
    range: std::ops::Range<usize>,
    end_start: usize,
    definitions: BTreeMap<String, DefinitionRange>,
}

#[derive(Debug, Clone)]
struct ActiveGroup {
    country_id: String,
    start: usize,
    attributes: BTreeMap<String, String>,
    definitions: BTreeMap<String, DefinitionRange>,
    definition_order: Vec<String>,
    extensions_present: bool,
}

#[derive(Debug, Clone)]
struct ActiveDefinition {
    army_type: String,
    start: usize,
    attributes: BTreeMap<String, String>,
    matchups: Vec<CanonicalArmyMatchup>,
    extensions_present: bool,
}

struct ParsedArmyAttributes {
    army_type: String,
    attributes: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
struct DocumentIndex {
    catalog: CanonicalArmyDefinitionCatalog,
    groups: BTreeMap<String, GroupRange>,
    root_end_start: usize,
}

pub fn inspect_army_definitions(
    assets_root: &Path,
) -> Result<CanonicalArmyDefinitionCatalog, CommandError> {
    let root = canonical_root(assets_root)?;
    let bytes = read_army_definition(&root)?;
    Ok(parse_document(&bytes)?.catalog)
}

pub fn encode_army_definition_mutation(
    assets_root: &Path,
    mutation: &ArmyDefinitionMutation,
) -> Result<ArmyDefinitionXmlStateFile, CommandError> {
    let root = canonical_root(assets_root)?;
    let bytes = read_army_definition(&root)?;
    let before = parse_document(&bytes)?;
    let rewritten = match mutation {
        ArmyDefinitionMutation::RemoveCountry { country_id } => {
            validate_key(country_id, "countryId")?;
            if country_id.eq_ignore_ascii_case("others") {
                return Err(invalid("通用兵种组不能删除"));
            }
            let group = before.groups.get(country_id);
            if let Some(group) = group {
                let common = before.groups.get("others");
                if let Some(kind) = group.definitions.keys().find(|kind|
                    !common.is_some_and(|g| g.definitions.contains_key(*kind))) {
                    return Err(invalid(format!("兵种 {kind} 没有通用定义，请先为它添加通用兵种，再删除该国家组。")));
                }
            }
            let range = group.map(|g| g.range.clone()).unwrap_or(before.root_end_start..before.root_end_start);
            
            let marker = if before.catalog.removed_country_ids.contains(country_id) {
                String::new()
            } else {
                let id = country_id.replace('%', "%25").replace('-', "%2D");
                format!("<!--ce:army-country-removed:v1:{id}-->")
            };
            replace_range(&bytes, range, marker.as_bytes())?
        }
        ArmyDefinitionMutation::SetCombatRules { rules } => rewrite_combat_rules(&bytes, rules)?,
        ArmyDefinitionMutation::Put {
            original,
            placement,
        } => put_definition(&bytes, &before, original.as_ref(), placement)?,
        ArmyDefinitionMutation::Clone { source, target } => {
            clone_definition(&bytes, &before, source, target)?
        }
        ArmyDefinitionMutation::Remove { identity } => {
            remove_definition(&bytes, &before, identity)?
        }
        ArmyDefinitionMutation::SetCountries {
            source,
            country_ids,
        } => set_countries(&bytes, &before, source, country_ids)?,
    };
    let after = parse_document(&rewritten)?;
    verify_mutation(&before.catalog, &after.catalog, mutation)?;
    Ok(ArmyDefinitionXmlStateFile {
        relative_path: FILE_NAME.into(),
        bytes: rewritten,
        catalog: after.catalog,
    })
}

fn put_definition(
    bytes: &[u8],
    index: &DocumentIndex,
    original: Option<&ArmyDefinitionIdentity>,
    placement: &CanonicalArmyDefinitionPlacement,
) -> Result<Vec<u8>, CommandError> {
    validate_identity(&ArmyDefinitionIdentity::new(
        &placement.country_id,
        &placement.definition.army_type,
    ))?;
    validate_definition(&placement.definition)?;
    let target =
        ArmyDefinitionIdentity::new(&placement.country_id, &placement.definition.army_type);
    validate_new_army_code(index, &target.army_type)?;
    if let Some(original) = original {
        validate_identity(original)?;
        let source = definition_range(index, original)?;
        if original != &target && find_definition(index, &target).is_some() {
            return Err(invalid("目标国家组已存在同 type 兵种定义"));
        }
        let replacement =
            rewrite_definition_fragment(&bytes[source.range.clone()], &placement.definition)?;
        if original.country_id == placement.country_id {
            return replace_range(bytes, source.range.clone(), &replacement);
        }
        let removed = replace_range(bytes, source.range.clone(), b"")?;
        let moved_index = parse_document(&removed)?;
        return insert_definition(&removed, &moved_index, &target.country_id, &replacement);
    }
    if find_definition(index, &target).is_some() {
        return Err(invalid("目标国家组已存在同 type 兵种定义"));
    }
    let fragment = encode_definition(&placement.definition)?;
    insert_definition(bytes, index, &placement.country_id, &fragment)
}

fn clone_definition(
    bytes: &[u8],
    index: &DocumentIndex,
    source: &ArmyDefinitionIdentity,
    target: &ArmyDefinitionIdentity,
) -> Result<Vec<u8>, CommandError> {
    validate_identity(source)?;
    validate_identity(target)?;
    validate_new_army_code(index, &target.army_type)?;
    if source == target {
        return Err(invalid("兵种定义复制的来源和目标不能相同"));
    }
    if find_definition(index, target).is_some() {
        return Err(invalid("目标国家组已存在同 type 兵种定义"));
    }
    let source_range = definition_range(index, source)?;
    let mut definition = source_range.definition.clone();
    if target.army_type != source.army_type
        && definition
            .attributes
            .get("name")
            .is_none_or(|name| name.trim().is_empty())
    {
        definition.attributes.insert("name".into(), source.army_type.clone());
    }
    definition.army_type.clone_from(&target.army_type);
    let fragment = rewrite_definition_fragment(&bytes[source_range.range.clone()], &definition)?;
    insert_definition(bytes, index, &target.country_id, &fragment)
}

fn remove_definition(
    bytes: &[u8],
    index: &DocumentIndex,
    identity: &ArmyDefinitionIdentity,
) -> Result<Vec<u8>, CommandError> {
    validate_identity(identity)?;
    let source = definition_range(index, identity)?;
    replace_range(bytes, line_range(bytes, source.range.clone()), b"")
}

fn set_countries(
    bytes: &[u8],
    index: &DocumentIndex,
    source: &ArmyDefinitionIdentity,
    country_ids: &[String],
) -> Result<Vec<u8>, CommandError> {
    validate_identity(source)?;
    if country_ids.len() > MAX_GROUPS {
        return Err(invalid("兵种可用国家数量超过安全上限"));
    }
    let mut targets = BTreeSet::new();
    for country_id in country_ids {
        validate_key(country_id, "countryIds")?;
        if !targets.insert(country_id.clone()) {
            return Err(invalid("兵种可用国家包含重复项"));
        }
    }
    if targets.is_empty() {
        return Err(invalid("兵种至少需要一个可用国家"));
    }
    let source_range = definition_range(index, source)?;
    let source_fragment = bytes[source_range.range.clone()].to_vec();
    let mut output = bytes.to_vec();
    let existing = catalog_placements(&index.catalog, &source.army_type);
    for identity in existing.iter().rev() {
        if targets.contains(&identity.country_id) {
            continue;
        }
        let current = parse_document(&output)?;
        output = remove_definition(&output, &current, identity)?;
    }
    for country_id in targets {
        let current = parse_document(&output)?;
        let identity = ArmyDefinitionIdentity::new(&country_id, &source.army_type);
        if find_definition(&current, &identity).is_some() {
            continue;
        }
        output = insert_definition(&output, &current, &country_id, &source_fragment)?;
    }
    Ok(output)
}

fn verify_mutation(
    before: &CanonicalArmyDefinitionCatalog,
    after: &CanonicalArmyDefinitionCatalog,
    mutation: &ArmyDefinitionMutation,
) -> Result<(), CommandError> {
    let expected = apply_catalog_mutation(before, mutation)?;
    if &expected != after {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "兵种定义写入后的规范目录与请求目标不一致",
            false,
        ));
    }
    Ok(())
}

fn apply_catalog_mutation(
    catalog: &CanonicalArmyDefinitionCatalog,
    mutation: &ArmyDefinitionMutation,
) -> Result<CanonicalArmyDefinitionCatalog, CommandError> {
    let mut placements =
        catalog
            .groups
            .iter()
            .flat_map(|group| {
                group.definitions.iter().cloned().map(|definition| {
                    CanonicalArmyDefinitionPlacement {
                        country_id: group.country_id.clone(),
                        definition,
                    }
                })
            })
            .collect::<Vec<_>>();
    match mutation {
        ArmyDefinitionMutation::RemoveCountry { country_id } => {
            let mut updated = catalog.clone();
            updated.groups.retain(|group| group.country_id != *country_id);
            if !updated.removed_country_ids.contains(country_id) {
                updated.removed_country_ids.push(country_id.clone());
                updated.removed_country_ids.sort();
            }
            return Ok(updated);
        }
        ArmyDefinitionMutation::SetCombatRules { rules } => {
            validate_combat_rules(rules)?;
            let mut updated = catalog.clone();
            updated.combat_rules = rules.clone();
            return Ok(updated);
        }
        ArmyDefinitionMutation::Put {
            original,
            placement,
        } => {
            if let Some(original) = original {
                let index = placements
                    .iter()
                    .position(|item| placement_matches(item, original))
                    .ok_or_else(|| invalid("来源兵种定义不存在"))?;
                if original.country_id == placement.country_id {
                    placements[index] = placement.clone();
                    return rebuild_catalog(catalog, placements);
                }
                placements.remove(index);
            }
            placements.push(placement.clone());
        }
        ArmyDefinitionMutation::Clone { source, target } => {
            let mut placement = placements
                .iter()
                .find(|item| placement_matches(item, source))
                .cloned()
                .ok_or_else(|| invalid("来源兵种定义不存在"))?;
            placement.country_id.clone_from(&target.country_id);
            if target.army_type != source.army_type
                && placement
                    .definition
                    .attributes
                    .get("name")
                    .is_none_or(|name| name.trim().is_empty())
            {
                placement
                    .definition
                    .attributes
                    .insert("name".into(), source.army_type.clone());
            }
            placement.definition.army_type.clone_from(&target.army_type);
            placements.push(placement);
        }
        ArmyDefinitionMutation::Remove { identity } => {
            placements.retain(|item| !placement_matches(item, identity));
        }
        ArmyDefinitionMutation::SetCountries {
            source,
            country_ids,
        } => {
            let template = placements
                .iter()
                .find(|item| placement_matches(item, source))
                .map(|item| item.definition.clone())
                .ok_or_else(|| invalid("来源兵种定义不存在"))?;
            let countries = country_ids.iter().cloned().collect::<BTreeSet<_>>();
            placements.retain(|item| {
                item.definition.army_type != source.army_type
                    || countries.contains(&item.country_id)
            });
            for country_id in countries {
                if placements.iter().any(|item| {
                    item.country_id == country_id && item.definition.army_type == source.army_type
                }) {
                    continue;
                }
                placements.push(CanonicalArmyDefinitionPlacement {
                    country_id,
                    definition: template.clone(),
                });
            }
        }
    }
    rebuild_catalog(catalog, placements)
}

fn rebuild_catalog(
    original: &CanonicalArmyDefinitionCatalog,
    placements: Vec<CanonicalArmyDefinitionPlacement>,
) -> Result<CanonicalArmyDefinitionCatalog, CommandError> {
    let mut groups = original
        .groups
        .iter()
        .map(|group| {
            (
                group.country_id.clone(),
                CanonicalArmyDefinitionGroup {
                    country_id: group.country_id.clone(),
                    attributes: group.attributes.clone(),
                    definitions: Vec::new(),
                    extensions_present: group.extensions_present,
                },
            )
        })
        .collect::<BTreeMap<_, _>>();
    for placement in placements {
        let group = groups
            .entry(placement.country_id.clone())
            .or_insert_with(|| CanonicalArmyDefinitionGroup {
                country_id: placement.country_id.clone(),
                attributes: BTreeMap::new(),
                definitions: Vec::new(),
                extensions_present: false,
            });
        if group
            .definitions
            .iter()
            .any(|definition| definition.army_type == placement.definition.army_type)
        {
            return Err(invalid("同一国家组存在重复 type 兵种定义"));
        }
        group.definitions.push(placement.definition);
    }
    let mut ordered = Vec::new();
    for group in &original.groups {
        if let Some(group) = groups.remove(&group.country_id) {
            ordered.push(group);
        }
    }
    ordered.extend(groups.into_values());
    Ok(CanonicalArmyDefinitionCatalog {
        file_name: FILE_NAME.into(),
        groups: ordered,
        removed_country_ids: original.removed_country_ids.clone(),
        runtime_profile: original.runtime_profile.clone(),
        combat_rules: original.combat_rules.clone(),
    })
}

fn parse_document(bytes: &[u8]) -> Result<DocumentIndex, CommandError> {
    if bytes.len() as u64 > MAX_XML_BYTES {
        return Err(invalid("兵种定义 XML 超过 16 MiB 安全上限"));
    }
    std::str::from_utf8(bytes).map_err(|_| invalid("兵种定义 XML 必须使用 UTF-8 编码"))?;
    let (source, base_offset) = if let Some(source) = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]) {
        (source, 3usize)
    } else {
        (bytes, 0usize)
    };
    let mut reader = Reader::from_reader(source);
    reader.config_mut().trim_text(false);
    let mut groups = BTreeMap::new();
    let mut ordered_groups = Vec::new();
    let mut removed_country_ids = BTreeSet::new();
    let mut root_seen = false;
    let mut combat_rules = domain::ArmyCombatRules::default();
    let mut runtime_profile = None;
    let mut root_closed = false;
    let mut root_end_start = None;
    let mut depth = 0usize;
    let mut events = 0usize;
    let mut definition_count = 0usize;
    let mut active_group: Option<ActiveGroup> = None;
    let mut active_definition: Option<ActiveDefinition> = None;
    loop {
        events += 1;
        if events > MAX_EVENTS {
            return Err(invalid("兵种定义 XML 事件数量超过安全上限"));
        }
        let event_start = base_offset + reader.buffer_position() as usize;
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                if depth == 0 {
                    if root_seen || element.name().as_ref() != b"armies" {
                        return Err(invalid("armydef.xml 根节点必须为唯一 armies"));
                    }
                    root_seen = true;
                    for attribute in element.attributes() {
                        let attribute = attribute.map_err(|error| invalid(error.to_string()))?;
                        if attribute.key.as_ref() == b"runtimeProfile" {
                            let profile = attribute.decode_and_unescape_value(reader.decoder())
                                .map_err(|error| invalid(error.to_string()))?.into_owned();
                            if profile.len() > 64 || profile.trim().is_empty() {
                                return Err(invalid("兵种运行配置标记无效"));
                            }
                            runtime_profile = Some(profile);
                            continue;
                        }
                        let target = match attribute.key.as_ref() {
                            b"landattacknavyreceivedbonus" => &mut combat_rules.land_attack_navy_received_bonus_percent,
                            b"navyagainstlandbonus" => &mut combat_rules.navy_against_land_bonus_percent,
                            _ => continue,
                        };
                        *target = std::str::from_utf8(attribute.value.as_ref())
                            .ok().and_then(|value| value.parse().ok())
                            .ok_or_else(|| invalid("全局海陆伤害加成必须是整数百分比"))?;
                    }
                    validate_combat_rules(&combat_rules)?;
                } else if depth == 1 && element.name().as_ref() == b"country" {
                    if active_group.is_some() || groups.len() >= MAX_GROUPS {
                        return Err(invalid("兵种定义国家组无效或超过安全上限"));
                    }
                    let (country_id, attributes) = country_attributes(&reader, &element)?;
                    active_group = Some(ActiveGroup {
                        country_id,
                        start: event_start,
                        attributes,
                        definitions: BTreeMap::new(),
                        definition_order: Vec::new(),
                        extensions_present: false,
                    });
                } else if depth == 2 && element.name().as_ref() == b"army" {
                    if active_group.is_none() || active_definition.is_some() {
                        return Err(invalid("army 节点必须直属 country 且不能嵌套"));
                    }
                    definition_count += 1;
                    if definition_count > MAX_DEFINITIONS {
                        return Err(invalid("兵种定义数量超过安全上限"));
                    }
                    if let Some(parsed) = army_attributes(&reader, &element)? {
                        active_definition = Some(ActiveDefinition {
                            army_type: parsed.army_type,
                            start: event_start,
                            attributes: parsed.attributes,
                            matchups: Vec::new(),
                            extensions_present: false,
                        });
                    } else if let Some(group) = active_group.as_mut() {
                        group.extensions_present = true;
                    }
                } else if depth == 3 && element.name().as_ref() == b"matchup" {
                    return Err(invalid("matchup 必须是空节点"));
                } else if let Some(active) = active_definition.as_mut() {
                    active.extensions_present = true;
                }
                depth += 1;
            }
            Ok(Event::Empty(element)) => {
                if depth == 1 && element.name().as_ref() == b"country" {
                    let (country_id, attributes) = country_attributes(&reader, &element)?;
                    if groups.contains_key(&country_id) || groups.len() >= MAX_GROUPS {
                        return Err(invalid("兵种定义国家组重复或超过安全上限"));
                    }
                    groups.insert(
                        country_id.clone(),
                        GroupRange {
                            range: event_start..base_offset + reader.buffer_position() as usize,
                            end_start: event_start,
                            definitions: BTreeMap::new(),
                        },
                    );
                    ordered_groups.push(CanonicalArmyDefinitionGroup {
                        country_id,
                        attributes,
                        definitions: Vec::new(),
                        extensions_present: false,
                    });
                } else if depth == 2 && element.name().as_ref() == b"army" {
                    definition_count += 1;
                    if let Some(parsed) = army_attributes(&reader, &element)? {
                        let definition = build_definition(
                            &parsed.army_type,
                            parsed.attributes,
                            Vec::new(),
                            false,
                        )?;
                        add_definition(
                            active_group.as_mut(),
                            parsed.army_type,
                            event_start..base_offset + reader.buffer_position() as usize,
                            definition,
                        )?;
                    } else if let Some(group) = active_group.as_mut() {
                        group.extensions_present = true;
                    }
                } else if depth == 3 && element.name().as_ref() == b"matchup" {
                    let matchup = matchup(&reader, &element)?;
                    let Some(active) = active_definition.as_mut() else {
                        return Err(invalid("matchup 必须直属 army"));
                    };
                    if active.matchups.len() >= MAX_MATCHUPS {
                        return Err(invalid("单个兵种克制关系超过安全上限"));
                    }
                    active.matchups.push(matchup);
                } else if let Some(active) = active_definition.as_mut() {
                    active.extensions_present = true;
                }
            }
            Ok(Event::End(element)) => {
                if depth == 0 {
                    return Err(invalid("兵种定义 XML 结束标签不平衡"));
                }
                depth -= 1;
                if depth == 2 && active_definition.is_some() {
                    if element.name().as_ref() != b"army" {
                        return Err(invalid("兵种定义子节点结束标签无效"));
                    }
                    let active = active_definition.take().expect("活动兵种已确认");
                    let definition = build_definition(
                        &active.army_type,
                        active.attributes,
                        active.matchups,
                        active.extensions_present,
                    )?;
                    add_definition(
                        active_group.as_mut(),
                        active.army_type,
                        active.start..base_offset + reader.buffer_position() as usize,
                        definition,
                    )?;
                } else if depth == 1 && active_group.is_some() {
                    if element.name().as_ref() != b"country" {
                        return Err(invalid("兵种定义国家组结束标签无效"));
                    }
                    let active = active_group.take().expect("活动国家组已确认");
                    if groups.contains_key(&active.country_id) {
                        return Err(invalid("兵种定义国家组重复"));
                    }
                    let ordered_definitions = active
                        .definition_order
                        .iter()
                        .map(|army_type| {
                            active
                                .definitions
                                .get(army_type)
                                .expect("定义顺序只能引用已索引定义")
                                .definition
                                .clone()
                        })
                        .collect();
                    groups.insert(
                        active.country_id.clone(),
                        GroupRange {
                            range: active.start..base_offset + reader.buffer_position() as usize,
                            end_start: event_start,
                            definitions: active.definitions,
                        },
                    );
                    ordered_groups.push(CanonicalArmyDefinitionGroup {
                        country_id: active.country_id,
                        attributes: active.attributes,
                        definitions: ordered_definitions,
                        extensions_present: active.extensions_present,
                    });
                } else if depth == 0 {
                    if element.name().as_ref() != b"armies" || root_closed {
                        return Err(invalid("armydef.xml 根结束标签无效"));
                    }
                    root_closed = true;
                    root_end_start = Some(event_start);
                }
            }
            Ok(Event::DocType(_) | Event::GeneralRef(_)) => {
                return Err(invalid("兵种定义 XML 禁止 DTD 或实体引用"));
            }
            Ok(Event::Text(text)) if depth == 3 && active_definition.is_some() => {
                if !text.decode().is_ok_and(|value| value.trim().is_empty()) {
                    if let Some(active) = active_definition.as_mut() {
                        active.extensions_present = true;
                    }
                }
            }
            Ok(Event::Comment(comment)) if depth == 1 => {
                if let Some(raw) = comment.as_ref().strip_prefix(b"ce:army-country-removed:v1:") {
                    let id = std::str::from_utf8(raw).map_err(|_| invalid("国家删除记录编码无效"))?
                        .replace("%2D", "-").replace("%25", "%");
                    validate_key(&id, "countryId")?;
                    if id.eq_ignore_ascii_case("others") || !removed_country_ids.insert(id) {
                        return Err(invalid("兵种国家删除记录重复或无效"));
                    }
                }
            }
            Ok(Event::CData(_) | Event::Comment(_) | Event::PI(_))
                if active_definition.is_some() =>
            {
                if let Some(active) = active_definition.as_mut() {
                    active.extensions_present = true;
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => return Err(invalid(format!("兵种定义 XML 无法解析：{error}"))),
        }
    }
    if !root_seen
        || !root_closed
        || depth != 0
        || active_group.is_some()
        || active_definition.is_some()
    {
        return Err(invalid("兵种定义 XML 缺少完整根节点"));
    }
    Ok(DocumentIndex {
        catalog: CanonicalArmyDefinitionCatalog {
            removed_country_ids: removed_country_ids.into_iter().collect(),
            file_name: FILE_NAME.into(),
            groups: ordered_groups,
            runtime_profile,
            combat_rules,
        },
        groups,
        root_end_start: root_end_start.expect("完整根节点必须有结束位置"),
    })
}

fn country_attributes(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
) -> Result<(String, BTreeMap<String, String>), CommandError> {
    let mut attributes = read_attributes(reader, element)?;
    let country_id = attributes
        .remove("name")
        .ok_or_else(|| invalid("country 缺少 name 属性"))?;
    validate_key(&country_id, "countryId")?;
    Ok((country_id, attributes))
}

fn army_attributes(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
) -> Result<Option<ParsedArmyAttributes>, CommandError> {
    let mut attributes = read_attributes(reader, element)?;
    let Some(army_type) = attributes.remove("type") else {
        return Ok(None);
    };
    validate_key(&army_type, "armyType")?;
    Ok(Some(ParsedArmyAttributes {
        army_type,
        attributes,
    }))
}

fn matchup(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
) -> Result<CanonicalArmyMatchup, CommandError> {
    let mut attributes = read_attributes(reader, element)?;
    let target = attributes
        .remove("target")
        .ok_or_else(|| invalid("matchup 缺少 target 属性"))?;
    let attack_bonus = attributes
        .remove("attackbonus")
        .unwrap_or_else(|| "0".into());
    let damage_reduction = attributes
        .remove("damagereduction")
        .unwrap_or_else(|| "0".into());
    let value = CanonicalArmyMatchup {
        target,
        attack_bonus,
        damage_reduction,
        attributes,
    };
    validate_imported_matchup(&value)?;
    Ok(value)
}

fn read_attributes(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
) -> Result<BTreeMap<String, String>, CommandError> {
    let mut attributes = BTreeMap::new();
    for attribute in element.attributes().with_checks(true) {
        let attribute = attribute.map_err(|error| invalid(format!("XML 属性无效：{error}")))?;
        let name = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| invalid("XML 属性名必须使用 UTF-8"))?
            .to_owned();
        let value = attribute
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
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

fn build_definition(
    army_type: &str,
    mut attributes: BTreeMap<String, String>,
    matchups: Vec<CanonicalArmyMatchup>,
    extensions_present: bool,
) -> Result<CanonicalArmyDefinition, CommandError> {
    let strength = numeric_attribute(&mut attributes, "strength", 9_999)?;
    let movement = numeric_attribute(&mut attributes, "movement", 99)?;
    let min_attack = numeric_attribute(&mut attributes, "minatk", 9_999)?;
    let max_attack = numeric_attribute(&mut attributes, "maxatk", 9_999)?;
    let definition = CanonicalArmyDefinition {
        army_type: army_type.into(),
        strength,
        movement,
        min_attack,
        max_attack,
        attributes,
        matchups,
        extensions_present,
    };
    validate_imported_definition(&definition)?;
    Ok(definition)
}

fn numeric_attribute(
    attributes: &mut BTreeMap<String, String>,
    name: &str,
    max: u32,
) -> Result<u32, CommandError> {
    let value = attributes
        .remove(name)
        .ok_or_else(|| invalid(format!("army 缺少 {name} 属性")))?;
    let parsed = value
        .parse::<u32>()
        .map_err(|_| invalid(format!("army.{name} 必须是无符号整数")))?;
    if parsed > max {
        return Err(invalid(format!("army.{name} 超出运行时安全范围")));
    }
    Ok(parsed)
}

fn add_definition(
    active_group: Option<&mut ActiveGroup>,
    army_type: String,
    range: std::ops::Range<usize>,
    definition: CanonicalArmyDefinition,
) -> Result<(), CommandError> {
    let Some(group) = active_group else {
        return Err(invalid("army 节点必须直属 country"));
    };
    if group
        .definitions
        .insert(army_type.clone(), DefinitionRange { range, definition })
        .is_some()
    {
        return Err(invalid(format!("同一国家组存在重复兵种 type：{army_type}")));
    }
    group.definition_order.push(army_type);
    Ok(())
}

fn encode_definition(definition: &CanonicalArmyDefinition) -> Result<Vec<u8>, CommandError> {
    validate_definition(definition)?;
    let mut writer = Writer::new(Vec::new());
    let start = definition_start(definition)?;
    if definition.matchups.is_empty() {
        writer
            .write_event(Event::Empty(start))
            .map_err(|error| invalid(format!("无法编码兵种定义：{error}")))?;
    } else {
        writer
            .write_event(Event::Start(start))
            .map_err(|error| invalid(format!("无法编码兵种定义：{error}")))?;
        for matchup in &definition.matchups {
            writer
                .write_event(Event::Empty(matchup_start(matchup)?))
                .map_err(|error| invalid(format!("无法编码兵种克制：{error}")))?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("army")))
            .map_err(|error| invalid(format!("无法结束兵种定义：{error}")))?;
    }
    Ok(writer.into_inner())
}

fn rewrite_definition_fragment(
    fragment: &[u8],
    definition: &CanonicalArmyDefinition,
) -> Result<Vec<u8>, CommandError> {
    validate_definition(definition)?;
    let mut reader = Reader::from_reader(fragment);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new(Vec::with_capacity(fragment.len().saturating_add(256)));
    let mut depth = 0usize;
    let mut root_seen = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) if depth == 0 && element.name().as_ref() == b"army" => {
                root_seen = true;
                depth = 1;
                writer
                    .write_event(Event::Start(definition_start(definition)?))
                    .map_err(|error| invalid(format!("无法写入兵种定义：{error}")))?;
            }
            Ok(Event::Empty(element)) if depth == 0 && element.name().as_ref() == b"army" => {
                root_seen = true;
                let start = definition_start(definition)?;
                if definition.matchups.is_empty() {
                    writer
                        .write_event(Event::Empty(start))
                        .map_err(|error| invalid(format!("无法写入兵种定义：{error}")))?;
                } else {
                    writer
                        .write_event(Event::Start(start))
                        .map_err(|error| invalid(format!("无法写入兵种定义：{error}")))?;
                    for matchup in &definition.matchups {
                        writer
                            .write_event(Event::Empty(matchup_start(matchup)?))
                            .map_err(|error| invalid(format!("无法写入兵种克制：{error}")))?;
                    }
                    writer
                        .write_event(Event::End(BytesEnd::new("army")))
                        .map_err(|error| invalid(format!("无法结束兵种定义：{error}")))?;
                }
            }
            Ok(Event::Start(element)) => {
                depth += 1;
                writer
                    .write_event(Event::Start(element))
                    .map_err(|error| invalid(format!("无法保留兵种扩展：{error}")))?;
            }
            Ok(Event::Empty(element)) if depth == 1 && element.name().as_ref() == b"matchup" => {}
            Ok(Event::Empty(element)) => {
                writer
                    .write_event(Event::Empty(element))
                    .map_err(|error| invalid(format!("无法保留兵种扩展：{error}")))?;
            }
            Ok(Event::End(element)) if depth == 1 && element.name().as_ref() == b"army" => {
                for matchup in &definition.matchups {
                    writer
                        .write_event(Event::Empty(matchup_start(matchup)?))
                        .map_err(|error| invalid(format!("无法写入兵种克制：{error}")))?;
                }
                writer
                    .write_event(Event::End(element))
                    .map_err(|error| invalid(format!("无法结束兵种定义：{error}")))?;
                depth = 0;
            }
            Ok(Event::End(element)) => {
                depth = depth.saturating_sub(1);
                writer
                    .write_event(Event::End(element))
                    .map_err(|error| invalid(format!("无法保留兵种扩展：{error}")))?;
            }
            Ok(Event::Eof) => break,
            Ok(event) => writer
                .write_event(event)
                .map_err(|error| invalid(format!("无法保留兵种扩展：{error}")))?,
            Err(error) => return Err(invalid(format!("无法解析兵种定义片段：{error}"))),
        }
    }
    if !root_seen || depth != 0 {
        return Err(invalid("待改写兵种定义片段不完整"));
    }
    Ok(writer.into_inner())
}

fn definition_start(
    definition: &CanonicalArmyDefinition,
) -> Result<BytesStart<'static>, CommandError> {
    let mut start = BytesStart::new("army");
    let core = [
        ("type", definition.army_type.clone()),
        ("strength", definition.strength.to_string()),
        ("movement", definition.movement.to_string()),
        ("minatk", definition.min_attack.to_string()),
        ("maxatk", definition.max_attack.to_string()),
    ];
    for (name, value) in &core {
        start.push_attribute((*name, value.as_str()));
    }
    for (name, value) in &definition.attributes {
        if CORE_ATTRIBUTES.contains(&name.as_str()) {
            return Err(invalid(format!("扩展属性不能覆盖核心字段 {name}")));
        }
        start.push_attribute((name.as_str(), value.as_str()));
    }
    Ok(start.into_owned())
}

fn matchup_start(matchup: &CanonicalArmyMatchup) -> Result<BytesStart<'static>, CommandError> {
    validate_matchup(matchup)?;
    let mut start = BytesStart::new("matchup");
    start.push_attribute(("target", matchup.target.as_str()));
    start.push_attribute(("attackbonus", matchup.attack_bonus.as_str()));
    start.push_attribute(("damagereduction", matchup.damage_reduction.as_str()));
    for (name, value) in &matchup.attributes {
        if matches!(name.as_str(), "target" | "attackbonus" | "damagereduction") {
            return Err(invalid(format!("克制扩展属性不能覆盖核心字段 {name}")));
        }
        start.push_attribute((name.as_str(), value.as_str()));
    }
    Ok(start.into_owned())
}

fn insert_definition(
    bytes: &[u8],
    index: &DocumentIndex,
    country_id: &str,
    fragment: &[u8],
) -> Result<Vec<u8>, CommandError> {
    validate_key(country_id, "countryId")?;
    if let Some(group) = index.groups.get(country_id) {
        let group_fragment = &bytes[group.range.clone()];
        if group_fragment
            .iter()
            .rev()
            .copied()
            .find(|byte| !byte.is_ascii_whitespace())
            == Some(b'>')
            && group_fragment
                .iter()
                .rev()
                .copied()
                .find(|byte| !byte.is_ascii_whitespace() && *byte != b'>')
                == Some(b'/')
        {
            let expanded = expand_empty_group(group_fragment, fragment)?;
            return replace_range(bytes, group.range.clone(), &expanded);
        }
        return insert_fragment(
            bytes,
            group.end_start,
            fragment,
            indentation_before(bytes, group.range.start).len() + 4,
        );
    }
    let group = encode_group(country_id, fragment)?;
    insert_fragment(bytes, index.root_end_start, &group, 4)
}

fn expand_empty_group(group: &[u8], definition: &[u8]) -> Result<Vec<u8>, CommandError> {
    let mut reader = Reader::from_reader(group);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new(Vec::new());
    let mut found = false;
    loop {
        match reader.read_event() {
            Ok(Event::Empty(start)) if start.name().as_ref() == b"country" && !found => {
                found = true;
                writer
                    .write_event(Event::Start(start))
                    .map_err(|error| invalid(format!("无法展开空国家组：{error}")))?;
                writer.get_mut().extend_from_slice(definition);
                writer
                    .write_event(Event::End(BytesEnd::new("country")))
                    .map_err(|error| invalid(format!("无法结束国家组：{error}")))?;
            }
            Ok(Event::Eof) => break,
            Ok(event) => writer
                .write_event(event)
                .map_err(|error| invalid(format!("无法保留国家组：{error}")))?,
            Err(error) => return Err(invalid(format!("无法解析空国家组：{error}"))),
        }
    }
    if !found {
        return Err(invalid("待展开国家组不是空节点"));
    }
    Ok(writer.into_inner())
}

fn encode_group(country_id: &str, definition: &[u8]) -> Result<Vec<u8>, CommandError> {
    let mut writer = Writer::new(Vec::new());
    let mut start = BytesStart::new("country");
    start.push_attribute(("name", country_id));
    writer
        .write_event(Event::Start(start))
        .map_err(|error| invalid(format!("无法编码国家组：{error}")))?;
    writer.get_mut().extend_from_slice(definition);
    writer
        .write_event(Event::End(BytesEnd::new("country")))
        .map_err(|error| invalid(format!("无法结束国家组：{error}")))?;
    Ok(writer.into_inner())
}

fn insert_fragment(
    bytes: &[u8],
    at: usize,
    fragment: &[u8],
    spaces: usize,
) -> Result<Vec<u8>, CommandError> {
    let newline: &[u8] = if bytes.windows(2).any(|pair| pair == b"\r\n") {
        b"\r\n"
    } else {
        b"\n"
    };
    let mut insertion = Vec::new();
    if at > 0 && !matches!(bytes[at - 1], b'\n' | b'\r') {
        insertion.extend_from_slice(newline);
    }
    insertion.extend(std::iter::repeat_n(b' ', spaces));
    insertion.extend_from_slice(fragment);
    insertion.extend_from_slice(newline);
    replace_range(bytes, at..at, &insertion)
}

fn replace_range(
    bytes: &[u8],
    range: std::ops::Range<usize>,
    replacement: &[u8],
) -> Result<Vec<u8>, CommandError> {
    if range.start > range.end || range.end > bytes.len() {
        return Err(CommandError::internal("兵种定义写入范围越界"));
    }
    let size = bytes
        .len()
        .saturating_sub(range.len())
        .saturating_add(replacement.len());
    if size as u64 > MAX_XML_BYTES {
        return Err(invalid("兵种定义写入后超过 16 MiB 安全上限"));
    }
    let mut output = Vec::with_capacity(size);
    output.extend_from_slice(&bytes[..range.start]);
    output.extend_from_slice(replacement);
    output.extend_from_slice(&bytes[range.end..]);
    Ok(output)
}

fn line_range(bytes: &[u8], range: std::ops::Range<usize>) -> std::ops::Range<usize> {
    let start = bytes[..range.start]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(range.start, |position| position + 1);
    let end = bytes[range.end..]
        .iter()
        .position(|byte| *byte == b'\n')
        .map_or(range.end, |position| range.end + position + 1);
    if bytes[start..range.start]
        .iter()
        .all(|byte| matches!(byte, b' ' | b'\t' | b'\r'))
    {
        start..end
    } else {
        range
    }
}

fn indentation_before(bytes: &[u8], offset: usize) -> &[u8] {
    let start = bytes[..offset]
        .iter()
        .rposition(|byte| matches!(byte, b'\n' | b'\r'))
        .map_or(0, |position| position + 1);
    let candidate = &bytes[start..offset];
    if candidate.iter().all(|byte| matches!(byte, b' ' | b'\t')) {
        candidate
    } else {
        b"    "
    }
}

fn find_definition<'a>(
    index: &'a DocumentIndex,
    identity: &ArmyDefinitionIdentity,
) -> Option<&'a DefinitionRange> {
    index
        .groups
        .get(&identity.country_id)?
        .definitions
        .get(&identity.army_type)
}

fn definition_range<'a>(
    index: &'a DocumentIndex,
    identity: &ArmyDefinitionIdentity,
) -> Result<&'a DefinitionRange, CommandError> {
    find_definition(index, identity).ok_or_else(|| {
        invalid(format!(
            "兵种定义不存在：{}/{}",
            identity.country_id, identity.army_type
        ))
    })
}

fn catalog_placements(
    catalog: &CanonicalArmyDefinitionCatalog,
    army_type: &str,
) -> Vec<ArmyDefinitionIdentity> {
    catalog
        .groups
        .iter()
        .filter(|group| {
            group
                .definitions
                .iter()
                .any(|definition| definition.army_type == army_type)
        })
        .map(|group| ArmyDefinitionIdentity::new(&group.country_id, army_type))
        .collect()
}

fn placement_matches(
    placement: &CanonicalArmyDefinitionPlacement,
    identity: &ArmyDefinitionIdentity,
) -> bool {
    placement.country_id == identity.country_id
        && placement.definition.army_type == identity.army_type
}

fn validate_identity(identity: &ArmyDefinitionIdentity) -> Result<(), CommandError> {
    validate_key(&identity.country_id, "countryId")?;
    validate_key(&identity.army_type, "armyType")
}

fn validate_definition(definition: &CanonicalArmyDefinition) -> Result<(), CommandError> {
    validate_imported_definition(definition)?;
    if definition.strength == 0 && !is_zero_strength_utility_type(&definition.army_type) {
        return Err(invalid(
            "只有 carrier、airstrike、bomber、airborne 和 nuclearbomb 工具兵种可以使用 0 血量",
        ));
    }
    validate_runtime_attributes(definition)?;
    for matchup in &definition.matchups {
        validate_matchup(matchup)?;
    }
    Ok(())
}

fn validate_imported_definition(
    definition: &CanonicalArmyDefinition,
) -> Result<(), CommandError> {
    validate_key(&definition.army_type, "armyType")?;
    if definition.strength > 9_999
        || definition.movement > 99
        || definition.min_attack > 9_999
        || definition.max_attack > 9_999
    {
        return Err(invalid("兵种基础数值超出 WC2 安全范围"));
    }
    if definition.min_attack > definition.max_attack {
        return Err(invalid("兵种最小攻击不能大于最大攻击"));
    }
    if definition.attributes.len() > MAX_ATTRIBUTES || definition.matchups.len() > MAX_MATCHUPS {
        return Err(invalid("兵种扩展属性或克制关系超过安全上限"));
    }
    for (name, value) in &definition.attributes {
        validate_attribute(name, value)?;
    }
    let mut targets = BTreeSet::new();
    for matchup in &definition.matchups {
        validate_imported_matchup(matchup)?;
        if !targets.insert(matchup.target.clone()) {
            return Err(invalid("兵种克制目标重复"));
        }
    }
    Ok(())
}

fn validate_matchup(matchup: &CanonicalArmyMatchup) -> Result<(), CommandError> {
    validate_imported_matchup(matchup)?;
    validate_matchup_number("attackBonus", &matchup.attack_bonus, 1_000.0)?;
    validate_matchup_number("damageReduction", &matchup.damage_reduction, 100.0)
}

fn validate_imported_matchup(matchup: &CanonicalArmyMatchup) -> Result<(), CommandError> {
    validate_key(&matchup.target, "matchup.target")?;
    for (field, value) in [
        ("attackBonus", &matchup.attack_bonus),
        ("damageReduction", &matchup.damage_reduction),
    ] {
        validate_matchup_number(field, value, 1_000.0)?;
    }
    for (name, value) in &matchup.attributes {
        validate_attribute(name, value)?;
    }
    Ok(())
}

fn validate_matchup_number(field: &str, value: &str, max: f64) -> Result<(), CommandError> {
    let number = value
        .parse::<f64>()
        .map_err(|_| invalid(format!("{field} 必须是数字")))?;
    if !number.is_finite() || !(0.0..=max).contains(&number) {
        return Err(invalid(format!("{field} 超出 0..{max} 范围")));
    }
    Ok(())
}

fn is_zero_strength_utility_type(army_type: &str) -> bool {
    ZERO_STRENGTH_UTILITY_TYPES
        .iter()
        .any(|candidate| candidate.eq_ignore_ascii_case(army_type))
}

#[cfg(test)]
mod army_runtime_profile_tests {
    use super::*;

    #[test]
    fn profile_and_mod_extensions_survive_a_unit_edit() {
        let bytes = br#"<armies runtimeProfile="fuxing-v1" author="original"><country name="H74"><army type="farmer" strength="30" movement="2" minatk="6" maxatk="6" army="1" weapon="0" counter="0"><custom value="retain"/></army></country></armies>"#;
        let before = parse_document(bytes).unwrap();
        assert_eq!(before.catalog.runtime_profile.as_deref(), Some("fuxing-v1"));
        let identity = ArmyDefinitionIdentity::new("H74", "farmer");
        let mut definition = before.catalog.groups[0].definitions[0].clone();
        definition.strength = 31;
        let placement = CanonicalArmyDefinitionPlacement { country_id: "H74".into(), definition };
        let rewritten = put_definition(bytes, &before, Some(&identity), &placement).unwrap();
        let after = parse_document(&rewritten).unwrap();
        assert_eq!(after.catalog.runtime_profile, before.catalog.runtime_profile);
        assert_eq!(after.catalog.groups[0].definitions[0], placement.definition);
        let text = std::str::from_utf8(&rewritten).unwrap();
        assert!(text.contains("author=\"original\""));
        assert!(text.contains("<custom value=\"retain\"/>"));
    }

    #[test]
    fn missing_profile_keeps_legacy_catalog_and_checkpoint_contract() {
        let index = parse_document(br#"<armies><country name="others"><army type="infantry" strength="100" movement="2" minatk="4" maxatk="6"/></country></armies>"#).unwrap();
        assert_eq!(index.catalog.runtime_profile, None);
        let json = serde_json::to_value(&index.catalog).unwrap();
        assert!(json.get("runtimeProfile").is_none());
        let restored: CanonicalArmyDefinitionCatalog = serde_json::from_value(json).unwrap();
        assert_eq!(restored, index.catalog);
    }
}

fn validate_runtime_attributes(
    definition: &CanonicalArmyDefinition,
) -> Result<(), CommandError> {
    validate_choice_attribute(&definition.attributes, "domain", &["land", "navy"])?;
    validate_choice_attribute(&definition.attributes, "productionrule", &["city", "industry", "either", "both", "any"])?;
    validate_choice_attribute(
        &definition.attributes,
        "targeting",
        &[
            "adjacent",
            "range",
            "airstrike",
            "remote",
            "remotecombat",
            "airborne",
            "transport",
        ],
    )?;
    validate_choice_attribute(
        &definition.attributes,
        "attackclass",
        &["direct", "artillery", "rocket", "air"],
    )?;

    for name in [
        "retainmoveonkill",
        "fortsecondattack",
        "canoccupy",
        "entrenchmentstop",
        "airforce",
        "airunit",
        "transportunit",
        "sailor",
        "mobileretreat",
        "crosscountry",
    ] {
        validate_optional_integer_attribute(&definition.attributes, name, 0, 1)?;
    }
    for (name, min, max) in [
        ("minrange", 1, 99),
        ("maxrange", 1, 99),
        ("constructiondamagechance", 0, 100),
        ("attackcost", 0, 99),
        ("productioncitylevel", 1, 10),
        ("productionindustrylevel", 1, 10),
        ("adjacentsplashpercent", 0, 100),
    ] {
        validate_optional_integer_attribute(&definition.attributes, name, min, max)?;
    }
    for (name, min, max) in [
        ("attackmultiplier", 0.0, 10.0),
        ("receiveddamagemultiplier", 0.0, 10.0),
        ("radardamagemultiplier", 0.0, 10.0),
        ("combatradius", 0.0, 5_000.0),
        ("radiuspertech", 0.0, 1_000.0),
        ("radiusmedalbonus", 0.0, 5_000.0),
        ("maxcombatradius", 0.0, 5_000.0),
        ("splashfalloff", 0.0, 100.0),
        ("stacksplashfalloff", 0.0, 100.0),
        ("sailorwaterattackbonus", 0.0, 1_000.0),
    ] {
        validate_optional_float_attribute(&definition.attributes, name, min, max)?;
    }

    let min_range = optional_integer_attribute(&definition.attributes, "minrange")?;
    let max_range = optional_integer_attribute(&definition.attributes, "maxrange")?;
    if min_range.zip(max_range).is_some_and(|(min, max)| min > max) {
        return Err(invalid("兵种 minrange 不能大于 maxrange"));
    }
    if definition
        .attributes
        .get("targeting")
        .is_some_and(|value| value.eq_ignore_ascii_case("adjacent"))
        && (min_range.is_some_and(|value| value != 1)
            || max_range.is_some_and(|value| value != 1))
    {
        return Err(invalid(
            "targeting=adjacent 时 minrange 和 maxrange 只能为 1",
        ));
    }
    validate_counter_classes(definition.attributes.get("counterclasses"))
}

fn validate_choice_attribute(
    attributes: &BTreeMap<String, String>,
    name: &str,
    choices: &[&str],
) -> Result<(), CommandError> {
    let Some(value) = attributes.get(name) else {
        return Ok(());
    };
    if choices
        .iter()
        .any(|candidate| candidate.eq_ignore_ascii_case(value))
    {
        return Ok(());
    }
    Err(invalid(format!("army.{name} 不是 WC2 运行时支持的值")))
}

fn optional_integer_attribute(
    attributes: &BTreeMap<String, String>,
    name: &str,
) -> Result<Option<i32>, CommandError> {
    attributes
        .get(name)
        .map(|value| {
            value
                .parse::<i32>()
                .map_err(|_| invalid(format!("army.{name} 必须是 32 位整数")))
        })
        .transpose()
}

fn validate_optional_integer_attribute(
    attributes: &BTreeMap<String, String>,
    name: &str,
    min: i32,
    max: i32,
) -> Result<(), CommandError> {
    if optional_integer_attribute(attributes, name)?
        .is_some_and(|value| !(min..=max).contains(&value))
    {
        return Err(invalid(format!("army.{name} 超出 {min}..{max} 范围")));
    }
    Ok(())
}

fn validate_optional_float_attribute(
    attributes: &BTreeMap<String, String>,
    name: &str,
    min: f64,
    max: f64,
) -> Result<(), CommandError> {
    let Some(value) = attributes.get(name) else {
        return Ok(());
    };
    let number = value
        .parse::<f64>()
        .map_err(|_| invalid(format!("army.{name} 必须是数字")))?;
    if !number.is_finite() || !(min..=max).contains(&number) {
        return Err(invalid(format!("army.{name} 超出 {min}..{max} 范围")));
    }
    Ok(())
}

fn validate_counter_classes(value: Option<&String>) -> Result<(), CommandError> {
    let Some(value) = value else {
        return Ok(());
    };
    if value.eq_ignore_ascii_case("none") {
        return Ok(());
    }
    let mut seen = BTreeSet::new();
    for item in value.split(',') {
        let normalized = item.trim().to_ascii_lowercase();
        if item.trim() != item
            || !matches!(normalized.as_str(), "direct" | "artillery" | "rocket" | "air")
            || !seen.insert(normalized)
        {
            return Err(invalid(
                "army.counterclasses 只能是 none 或由 direct、artillery、rocket、air 组成的无重复逗号列表",
            ));
        }
    }
    if seen.is_empty() {
        return Err(invalid("army.counterclasses 不能是空列表"));
    }
    Ok(())
}

fn validate_key(value: &str, field: &str) -> Result<(), CommandError> {
    if value.is_empty()
        || value.trim() != value
        || value.chars().count() > 128
        || value
            .chars()
            .any(|character| character.is_control() || matches!(character, '<' | '>' | '&'))
    {
        return Err(
            invalid(format!("{field} 必须为 1 到 128 个安全字符且首尾无空白")).field(field),
        );
    }
    Ok(())
}

fn validate_new_army_code(index: &DocumentIndex, value: &str) -> Result<(), CommandError> {
    
    if index.groups.values().any(|group| group.definitions.contains_key(value)) {
        return Ok(());
    }
    let mut bytes = value.bytes();
    if value.len() <= 128
        && bytes.next().is_some_and(|first| first.is_ascii_alphabetic() || first == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    {
        return Ok(());
    }
    Err(invalid("新兵种代码须以英文字母或下划线开头，仅使用英文字母、数字、下划线和连字符；中文请填写在显示名称中").field("armyType"))
}

fn validate_attribute(name: &str, value: &str) -> Result<(), CommandError> {
    let mut bytes = name.bytes();
    let valid_name = bytes
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || matches!(first, b'_' | b':'))
        && bytes
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b':' | b'-' | b'.'));
    if !valid_name
        || name.len() > 128
        || value.len() > MAX_VALUE_BYTES
        || value.chars().any(|character| {
            character == '\0' || character == '\u{fffe}' || character == '\u{ffff}'
        })
    {
        return Err(invalid(format!("兵种定义扩展属性 {name} 无效")));
    }
    Ok(())
}

fn canonical_root(path: &Path) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| invalid(format!("无法读取国家定义目录：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(invalid("国家定义目录必须是非符号链接目录"));
    }
    fs::canonicalize(path).map_err(|error| invalid(format!("无法规范化国家定义目录：{error}")))
}

fn read_army_definition(root: &Path) -> Result<Vec<u8>, CommandError> {
    let path = root.join(FILE_NAME);
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| invalid(format!("无法读取 armydef.xml：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() || metadata.len() > MAX_XML_BYTES {
        return Err(invalid("armydef.xml 必须是 16 MiB 内的普通文件"));
    }
    let canonical = fs::canonicalize(&path)
        .map_err(|error| invalid(format!("无法规范化 armydef.xml：{error}")))?;
    if !canonical.starts_with(root) {
        return Err(invalid("armydef.xml 越出国家定义目录"));
    }
    fs::read(canonical).map_err(|error| invalid(format!("无法读取 armydef.xml：{error}")))
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_ARMY_DEFINITION", message, false)
}
