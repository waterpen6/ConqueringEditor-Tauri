use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use domain::{
    CanonicalCardDefinition, CanonicalCardDefinitionCatalog, CanonicalCardDefinitionGroup,
    CanonicalCardDefinitionPlacement, CardDefinitionIdentity, CommandError,
};
use quick_xml::{
    events::{BytesEnd, BytesStart, Event},
    Reader, Writer,
};

const FILE_NAME: &str = "carddef.xml";
const MAX_XML_BYTES: u64 = 16 * 1024 * 1024;
const MAX_EVENTS: usize = 100_000;
const MAX_GROUPS: usize = 1_024;
const MAX_DEFINITIONS: usize = 20_000;
const MAX_ATTRIBUTES: usize = 128;
const MAX_VALUE_BYTES: usize = 4_096;
const AVAILABILITY_ATTRIBUTES: [&str; 2] = ["editorDisabled", "editorDisabledCountries"];
const CORE_ATTRIBUTES: &[&str] = &[
    "id",
    "name",
    "title",
    "type",
    "price",
    "industry",
    "round",
    "tech",
    "relatedArmyId",
    "maxTimes",
    "intro",
    "image",
    "baseimage",
    "introImage",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardDefinitionXmlStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
    pub catalog: CanonicalCardDefinitionCatalog,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardDefinitionMutation {
    Put {
        original: Option<CardDefinitionIdentity>,
        placement: Box<CanonicalCardDefinitionPlacement>,
    },
    Clone {
        source: CardDefinitionIdentity,
        target: CardDefinitionIdentity,
    },
    Remove {
        identity: CardDefinitionIdentity,
    },
    SetCountries {
        source: CardDefinitionIdentity,
        country_ids: Vec<String>,
    },
    Reorder {
        country_id: String,
        ordered_identities: Vec<CardDefinitionIdentity>,
    },
}

#[derive(Debug, Clone)]
struct DefinitionRange {
    range: std::ops::Range<usize>,
    definition: CanonicalCardDefinition,
}

#[derive(Debug, Clone)]
struct GroupRange {
    flat: bool,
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
struct ActiveCard {
    depth: usize,
    storage_key: String,
    start: usize,
    attributes: BTreeMap<String, String>,
    extensions_present: bool,
}

#[derive(Debug, Clone)]
struct DocumentIndex {
    catalog: CanonicalCardDefinitionCatalog,
    groups: BTreeMap<String, GroupRange>,
    root_end_start: usize,
}

pub fn inspect_card_definitions(
    assets_root: &Path,
) -> Result<CanonicalCardDefinitionCatalog, CommandError> {
    let root = canonical_root(assets_root)?;
    Ok(parse_document(&read_card_definition(&root)?)?.catalog)
}

pub fn encode_card_definition_mutation(
    assets_root: &Path,
    mutation: &CardDefinitionMutation,
) -> Result<CardDefinitionXmlStateFile, CommandError> {
    let root = canonical_root(assets_root)?;
    let bytes = read_card_definition(&root)?;
    let before = parse_document(&bytes)?;
    let mut rewritten = match mutation {
        CardDefinitionMutation::Put {
            original,
            placement,
        } => put_definition(&bytes, &before, original.as_ref(), placement)?,
        CardDefinitionMutation::Clone { source, target } => {
            clone_definition(&bytes, &before, source, target)?
        }
        CardDefinitionMutation::Remove { identity } => {
            remove_definition(&bytes, &before, identity)?
        }
        CardDefinitionMutation::SetCountries {
            source,
            country_ids,
        } => set_countries(&bytes, &before, source, country_ids)?,
        CardDefinitionMutation::Reorder {
            country_id,
            ordered_identities,
        } => reorder_definitions(&bytes, &before, country_id, ordered_identities)?,
    };
    if let Some(definition) = changed_availability(&before.catalog, mutation) {
        let current = parse_document(&rewritten)?;
        let mut replacements = Vec::new();
        for group in current.groups.values() {
            for entry in group.definitions.values() {
                if same_runtime_card_id(&entry.definition.id, &definition.id) {
                    let mut updated = entry.definition.clone();
                    copy_availability(definition, &mut updated);
                    if updated != entry.definition {
                        reject_extensions(&entry.definition)?;
                        replacements.push((entry.range.clone(), encode_definition(&updated)?));
                    }
                }
            }
        }
        replacements.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
        for (range, replacement) in replacements {
            rewritten = replace_range(&rewritten, range, &replacement)?;
        }
    }
    let after = parse_document(&rewritten)?;
    verify_mutation(&before.catalog, &after.catalog, mutation)?;
    Ok(CardDefinitionXmlStateFile {
        relative_path: FILE_NAME.into(),
        bytes: rewritten,
        catalog: after.catalog,
    })
}

fn put_definition(
    bytes: &[u8],
    index: &DocumentIndex,
    original: Option<&CardDefinitionIdentity>,
    placement: &CanonicalCardDefinitionPlacement,
) -> Result<Vec<u8>, CommandError> {
    validate_key(&placement.country_id, "countryId")?;
    validate_definition(&placement.definition)?;
    let target = placement.definition.identity(&placement.country_id);
    if let Some(original) = original {
        validate_identity(original)?;
        let source = definition_range(index, original)?;
        if !same_runtime_slot(original, &target)
            && find_definition(index, &placement.country_id, &target).is_some()
        {
            return Err(invalid("目标国家组已存在同身份卡片"));
        }
        reject_extensions(&source.definition)?;
        let replacement = encode_definition(&placement.definition)?;
        if original.country_id == placement.country_id {
            return replace_range(bytes, source.range.clone(), &replacement);
        }
        let removed = replace_range(bytes, line_range(bytes, source.range.clone()), b"")?;
        let moved_index = parse_document(&removed)?;
        return insert_definition(&removed, &moved_index, &placement.country_id, &replacement);
    }
    if find_definition(index, &placement.country_id, &target).is_some() {
        return Err(invalid("目标国家组已存在同身份卡片"));
    }
    insert_definition(
        bytes,
        index,
        &placement.country_id,
        &encode_definition(&placement.definition)?,
    )
}

fn clone_definition(
    bytes: &[u8],
    index: &DocumentIndex,
    source: &CardDefinitionIdentity,
    target: &CardDefinitionIdentity,
) -> Result<Vec<u8>, CommandError> {
    validate_identity(source)?;
    validate_writable_identity(target)?;
    if source == target {
        return Err(invalid("卡片定义复制的来源和目标不能相同"));
    }
    let source_range = definition_range(index, source)?;
    reject_extensions(&source_range.definition)?;
    if find_definition(index, &target.country_id, target).is_some() {
        return Err(invalid("目标国家组已存在同身份卡片"));
    }
    let mut definition = source_range.definition.clone();
    definition.id.clone_from(&target.id);
    definition
        .related_army_id
        .clone_from(&target.related_army_id);
    definition.name.clone_from(&target.name);
    insert_definition(
        bytes,
        index,
        &target.country_id,
        &encode_definition(&definition)?,
    )
}

fn remove_definition(
    bytes: &[u8],
    index: &DocumentIndex,
    identity: &CardDefinitionIdentity,
) -> Result<Vec<u8>, CommandError> {
    validate_identity(identity)?;
    let source = definition_range(index, identity)?;
    replace_range(bytes, line_range(bytes, source.range.clone()), b"")
}

fn set_countries(
    bytes: &[u8],
    index: &DocumentIndex,
    source: &CardDefinitionIdentity,
    country_ids: &[String],
) -> Result<Vec<u8>, CommandError> {
    validate_identity(source)?;
    if country_ids.is_empty() || country_ids.len() > MAX_GROUPS {
        return Err(invalid("卡片至少需要一个可用国家且不能超过安全上限"));
    }
    let mut targets = BTreeSet::new();
    for country_id in country_ids {
        validate_key(country_id, "countryIds")?;
        if !targets.insert(country_id.clone()) {
            return Err(invalid("卡片可用国家包含重复项"));
        }
    }
    let source_range = definition_range(index, source)?;
    reject_extensions(&source_range.definition)?;
    let source_fragment = encode_definition(&source_range.definition)?;
    let mut output = bytes.to_vec();
    let existing = catalog_placements(&index.catalog, source);
    for (country_id, identity) in existing.iter().rev() {
        if targets.contains(country_id) {
            continue;
        }
        let current = parse_document(&output)?;
        output = remove_definition(&output, &current, identity)?;
    }
    for country_id in targets {
        let current = parse_document(&output)?;
        if find_definition(&current, &country_id, source).is_some() {
            continue;
        }
        output = insert_definition(&output, &current, &country_id, &source_fragment)?;
    }
    Ok(output)
}

fn reorder_definitions(
    bytes: &[u8],
    index: &DocumentIndex,
    country_id: &str,
    ordered_identities: &[CardDefinitionIdentity],
) -> Result<Vec<u8>, CommandError> {
    validate_key(country_id, "countryId")?;
    let group = index
        .groups
        .get(country_id)
        .ok_or_else(|| invalid("待排序的卡片国家组不存在"))?;
    if ordered_identities.is_empty()
        || ordered_identities.len() != group.definitions.len()
        || ordered_identities.len() > MAX_DEFINITIONS
    {
        return Err(invalid("卡片排序必须完整包含当前国家组的全部卡片"));
    }

    let mut seen = BTreeSet::new();
    let mut source_ranges = Vec::with_capacity(ordered_identities.len());
    for identity in ordered_identities {
        validate_identity(identity)?;
        if identity.country_id != country_id {
            return Err(invalid("卡片排序不能跨国家组移动卡片"));
        }
        let key = storage_key(&identity.id, &identity.related_army_id, &identity.name);
        if !seen.insert(key.clone()) {
            return Err(invalid("卡片排序包含重复身份"));
        }
        let source = group
            .definitions
            .get(&key)
            .ok_or_else(|| invalid("卡片排序引用了不存在的卡片"))?;
        if source.definition.identity(country_id) != *identity {
            return Err(invalid("卡片定义已变更，请重新排序"));
        }
        source_ranges.push(source.range.clone());
    }

    let mut target_ranges = group
        .definitions
        .values()
        .map(|definition| definition.range.clone())
        .collect::<Vec<_>>();
    target_ranges.sort_by_key(|range| range.start);

    let mut output = Vec::with_capacity(bytes.len());
    let mut cursor = 0usize;
    for (target, source) in target_ranges.iter().zip(source_ranges.iter()) {
        if target.start < cursor || target.end > bytes.len() || source.end > bytes.len() {
            return Err(CommandError::internal("卡片排序写入范围越界"));
        }
        output.extend_from_slice(&bytes[cursor..target.start]);
        output.extend_from_slice(&bytes[source.clone()]);
        cursor = target.end;
    }
    output.extend_from_slice(&bytes[cursor..]);
    Ok(output)
}

fn verify_mutation(
    before: &CanonicalCardDefinitionCatalog,
    after: &CanonicalCardDefinitionCatalog,
    mutation: &CardDefinitionMutation,
) -> Result<(), CommandError> {
    let mut expected = apply_catalog_mutation(before, mutation)?;
    if let Some(definition) = changed_availability(before, mutation) {
        for group in &mut expected.groups {
            for entry in &mut group.definitions {
                if same_runtime_card_id(&entry.id, &definition.id) {
                    copy_availability(definition, entry);
                }
            }
        }
    }
    if &expected != after {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "卡片定义写入后的规范目录与请求目标不一致",
            false,
        ));
    }
    Ok(())
}

fn changed_availability<'a>(
    before: &'a CanonicalCardDefinitionCatalog,
    mutation: &'a CardDefinitionMutation,
) -> Option<&'a CanonicalCardDefinition> {
    let existing_rule = |id: &str| {
        before.groups.iter().flat_map(|group| &group.definitions).find(|entry| {
            same_runtime_card_id(&entry.id, id)
                && AVAILABILITY_ATTRIBUTES.iter().any(|key| entry.attributes.contains_key(*key))
        })
    };
    if let CardDefinitionMutation::Clone { target, .. } = mutation {
        return existing_rule(&target.id);
    }
    let CardDefinitionMutation::Put { original, placement } = mutation else {
        return None;
    };
    let previous = original.as_ref().and_then(|identity| {
        before.groups.iter().find(|group| group.country_id == identity.country_id)
            .and_then(|group| group.definitions.iter().find(|entry| entry.identity(&group.country_id) == *identity))
    });
    if previous.is_none() && AVAILABILITY_ATTRIBUTES.iter().all(|key| !placement.definition.attributes.contains_key(*key)) {
        return existing_rule(&placement.definition.id);
    }
    AVAILABILITY_ATTRIBUTES.iter().any(|key| {
        previous.and_then(|entry| entry.attributes.get(*key)) != placement.definition.attributes.get(*key)
    }).then_some(&placement.definition)
}

fn copy_availability(source: &CanonicalCardDefinition, target: &mut CanonicalCardDefinition) {
    for key in AVAILABILITY_ATTRIBUTES {
        if let Some(value) = source.attributes.get(key) {
            target.attributes.insert(key.into(), value.clone());
        } else {
            target.attributes.remove(key);
        }
    }
}

fn apply_catalog_mutation(
    catalog: &CanonicalCardDefinitionCatalog,
    mutation: &CardDefinitionMutation,
) -> Result<CanonicalCardDefinitionCatalog, CommandError> {
    if let CardDefinitionMutation::Reorder {
        country_id,
        ordered_identities,
    } = mutation
    {
        validate_key(country_id, "countryId")?;
        let mut reordered = catalog.clone();
        let group = reordered
            .groups
            .iter_mut()
            .find(|group| group.country_id == *country_id)
            .ok_or_else(|| invalid("待排序的卡片国家组不存在"))?;
        if ordered_identities.is_empty() || ordered_identities.len() != group.definitions.len() {
            return Err(invalid("卡片排序必须完整包含当前国家组的全部卡片"));
        }
        let mut seen = BTreeSet::new();
        let mut definitions = Vec::with_capacity(ordered_identities.len());
        for identity in ordered_identities {
            validate_identity(identity)?;
            if identity.country_id != *country_id {
                return Err(invalid("卡片排序不能跨国家组移动卡片"));
            }
            let key = storage_key(&identity.id, &identity.related_army_id, &identity.name);
            if !seen.insert(key) {
                return Err(invalid("卡片排序包含重复身份"));
            }
            let definition = group
                .definitions
                .iter()
                .find(|definition| definition.identity(country_id) == *identity)
                .cloned()
                .ok_or_else(|| invalid("卡片排序引用了不存在的卡片"))?;
            definitions.push(definition);
        }
        group.definitions = definitions;
        return Ok(reordered);
    }

    let mut placements =
        catalog
            .groups
            .iter()
            .flat_map(|group| {
                group.definitions.iter().cloned().map(|definition| {
                    CanonicalCardDefinitionPlacement {
                        country_id: group.country_id.clone(),
                        definition,
                    }
                })
            })
            .collect::<Vec<_>>();
    match mutation {
        CardDefinitionMutation::Put {
            original,
            placement,
        } => {
            if let Some(original) = original {
                let index = placements
                    .iter()
                    .position(|item| {
                        item.country_id == original.country_id
                            && item.definition.identity(&item.country_id) == *original
                    })
                    .ok_or_else(|| invalid("来源卡片定义不存在"))?;
                if original.country_id == placement.country_id {
                    placements[index] = placement.as_ref().clone();
                    return rebuild_catalog(catalog, placements);
                }
                placements.remove(index);
            }
            placements.push(placement.as_ref().clone());
        }
        CardDefinitionMutation::Clone { source, target } => {
            let mut placement = placements
                .iter()
                .find(|item| {
                    item.country_id == source.country_id
                        && item.definition.identity(&item.country_id) == *source
                })
                .cloned()
                .ok_or_else(|| invalid("来源卡片定义不存在"))?;
            placement.country_id = target.country_id.clone();
            placement.definition.id.clone_from(&target.id);
            placement
                .definition
                .related_army_id
                .clone_from(&target.related_army_id);
            placement.definition.name.clone_from(&target.name);
            placements.push(placement);
        }
        CardDefinitionMutation::Remove { identity } => {
            placements.retain(|item| item.definition.identity(&item.country_id) != *identity);
        }
        CardDefinitionMutation::SetCountries {
            source,
            country_ids,
        } => {
            let template = placements
                .iter()
                .find(|item| {
                    item.country_id == source.country_id
                        && item.definition.identity(&item.country_id) == *source
                })
                .map(|item| item.definition.clone())
                .ok_or_else(|| invalid("来源卡片定义不存在"))?;
            let countries = country_ids.iter().cloned().collect::<BTreeSet<_>>();
            placements.retain(|item| {
                !same_card_key(&item.definition, source) || countries.contains(&item.country_id)
            });
            for country_id in countries {
                if placements.iter().any(|item| {
                    item.country_id == country_id && same_card_key(&item.definition, source)
                }) {
                    continue;
                }
                placements.push(CanonicalCardDefinitionPlacement {
                    country_id,
                    definition: template.clone(),
                });
            }
        }
        CardDefinitionMutation::Reorder { .. } => unreachable!("排序已在上方处理"),
    }
    rebuild_catalog(catalog, placements)
}

fn rebuild_catalog(
    original: &CanonicalCardDefinitionCatalog,
    placements: Vec<CanonicalCardDefinitionPlacement>,
) -> Result<CanonicalCardDefinitionCatalog, CommandError> {
    let mut groups = original
        .groups
        .iter()
        .map(|group| {
            (
                group.country_id.clone(),
                CanonicalCardDefinitionGroup {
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
            .or_insert_with(|| CanonicalCardDefinitionGroup {
                country_id: placement.country_id.clone(),
                attributes: BTreeMap::new(),
                definitions: Vec::new(),
                extensions_present: false,
            });
        if group
            .definitions
            .iter()
            .any(|definition| same_card_definition_key(definition, &placement.definition))
        {
            return Err(invalid("同一国家组存在重复卡片身份"));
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
    Ok(CanonicalCardDefinitionCatalog {
        file_name: FILE_NAME.into(),
        groups: ordered,
    })
}

fn parse_document(bytes: &[u8]) -> Result<DocumentIndex, CommandError> {
    if bytes.len() as u64 > MAX_XML_BYTES {
        return Err(invalid("卡片定义 XML 超过 16 MiB 安全上限"));
    }
    std::str::from_utf8(bytes).map_err(|_| invalid("卡片定义 XML 必须使用 UTF-8 编码"))?;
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
    let mut events = 0usize;
    let mut definition_count = 0usize;
    let mut active_group: Option<ActiveGroup> = None;
    let mut active_card: Option<ActiveCard> = None;
    let mut groups = BTreeMap::new();
    let mut ordered_groups = Vec::new();
    let mut flat_group = ActiveGroup {
        country_id: "others".into(), start: 0, attributes: BTreeMap::new(),
        definitions: BTreeMap::new(), definition_order: Vec::new(), extensions_present: false,
    };

    loop {
        events += 1;
        if events > MAX_EVENTS {
            return Err(invalid("卡片定义 XML 事件数量超过安全上限"));
        }
        let event_start = base_offset + reader.buffer_position() as usize;
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                if depth == 0 {
                    if root_seen || element.name().as_ref() != b"cards" {
                        return Err(invalid("carddef.xml 根节点必须为唯一 cards"));
                    }
                    root_seen = true;
                } else if depth == 1 && matches!(element.name().as_ref(), b"country" | b"list") {
                    if active_group.is_some() || groups.len() >= MAX_GROUPS {
                        return Err(invalid("卡片定义国家组无效或超过安全上限"));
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
                } else if (depth == 1 || depth == 2 && active_group.is_some()) && element.name().as_ref() == b"card" {
                    if active_card.is_some() {
                        return Err(invalid("card 节点必须直属 country 且不能嵌套"));
                    }
                    definition_count += 1;
                    if definition_count > MAX_DEFINITIONS {
                        return Err(invalid("卡片定义数量超过安全上限"));
                    }
                    let attributes = read_attributes(&reader, &element)?;
                    let group = if depth == 1 { &mut flat_group } else { active_group.as_mut().expect("已确认国家组") };
                    let Some(id) = attributes.get("id") else {
                        group.extensions_present = true;
                        depth += 1;
                        continue;
                    };
                    let name = attributes.get("name").cloned().unwrap_or_default();
                    let related = attributes.get("relatedArmyId").cloned().unwrap_or_default();
                    active_card = Some(ActiveCard {
                        depth,
                        storage_key: storage_key(id, &related, &name),
                        start: event_start,
                        attributes,
                        extensions_present: false,
                    });
                } else if let Some(card) = active_card.as_mut() {
                    card.extensions_present = true;
                } else if depth >= 2 {
                    if let Some(group) = active_group.as_mut() {
                        group.extensions_present = true;
                    }
                }
                depth += 1;
            }
            Ok(Event::Empty(element)) => {
                if depth == 1 && matches!(element.name().as_ref(), b"country" | b"list") {
                    let (country_id, attributes) = country_attributes(&reader, &element)?;
                    if groups.contains_key(&country_id) || groups.len() >= MAX_GROUPS {
                        return Err(invalid("卡片定义国家组重复或超过安全上限"));
                    }
                    groups.insert(
                        country_id.clone(),
                        GroupRange {
                            flat: false,
                            range: event_start..base_offset + reader.buffer_position() as usize,
                            end_start: event_start,
                            definitions: BTreeMap::new(),
                        },
                    );
                    ordered_groups.push(CanonicalCardDefinitionGroup {
                        country_id,
                        attributes,
                        definitions: Vec::new(),
                        extensions_present: false,
                    });
                } else if (depth == 1 || depth == 2 && active_group.is_some()) && element.name().as_ref() == b"card" {
                    definition_count += 1;
                    if definition_count > MAX_DEFINITIONS {
                        return Err(invalid("卡片定义数量超过安全上限"));
                    }
                    let attributes = read_attributes(&reader, &element)?;
                    let group = if depth == 1 { &mut flat_group } else { active_group.as_mut().expect("已确认国家组") };
                    let Some(id) = attributes.get("id") else {
                        group.extensions_present = true;
                        continue;
                    };
                    let name = attributes.get("name").cloned().unwrap_or_default();
                    let related = attributes.get("relatedArmyId").cloned().unwrap_or_default();
                    let definition = build_definition(&attributes, false)?;
                    let key = storage_key(id, &related, &name);
                    add_definition(
                        group,
                        key,
                        event_start..base_offset + reader.buffer_position() as usize,
                        definition.clone(),
                    )?;
                } else if let Some(card) = active_card.as_mut() {
                    card.extensions_present = true;
                } else if depth >= 2 {
                    if let Some(group) = active_group.as_mut() {
                        group.extensions_present = true;
                    }
                }
            }
            Ok(Event::End(element)) => {
                if depth == 0 {
                    return Err(invalid("卡片定义 XML 结束标签不平衡"));
                }
                depth -= 1;
                if active_card.as_ref().is_some_and(|card| card.depth == depth) {
                    if element.name().as_ref() != b"card" {
                        return Err(invalid("卡片定义子节点结束标签无效"));
                    }
                    let active = active_card.take().expect("活动卡片已经确认存在");
                    let definition =
                        build_definition(&active.attributes, active.extensions_present)?;
                    let group = if depth == 1 { &mut flat_group } else { active_group.as_mut().expect("已确认国家组") };
                    add_definition(
                        group,
                        active.storage_key,
                        active.start..base_offset + reader.buffer_position() as usize,
                        definition.clone(),
                    )?;
                }
                if depth == 1 && active_group.is_some() {
                    if !matches!(element.name().as_ref(), b"country" | b"list") {
                        return Err(invalid("卡片定义国家组结束标签无效"));
                    }
                    let group = active_group.take().expect("活动国家组已经确认存在");
                    if groups.contains_key(&group.country_id) {
                        return Err(invalid("卡片定义国家组重复"));
                    }
                    groups.insert(
                        group.country_id.clone(),
                        GroupRange {
                            flat: false,
                            range: group.start..base_offset + reader.buffer_position() as usize,
                            end_start: event_start,
                            definitions: group.definitions.clone(),
                        },
                    );
                    ordered_groups.push(CanonicalCardDefinitionGroup {
                        country_id: group.country_id,
                        attributes: group.attributes,
                        definitions: group
                            .definition_order
                            .iter()
                            .filter_map(|key| {
                                group
                                    .definitions
                                    .get(key)
                                    .map(|item| item.definition.clone())
                            })
                            .collect(),
                        extensions_present: group.extensions_present,
                    });
                }
                if depth == 0 {
                    if element.name().as_ref() != b"cards" || root_closed {
                        return Err(invalid("卡片定义根节点结束标签无效"));
                    }
                    root_closed = true;
                    root_end_start = Some(event_start);
                }
            }
            Ok(Event::Text(text)) => {
                if let Some(card) = active_card.as_mut() {
                    if !text
                        .decode()
                        .map_err(|_| invalid("卡片文本无法解码"))?
                        .trim()
                        .is_empty()
                    {
                        card.extensions_present = true;
                    }
                }
            }
            Ok(Event::Comment(_) | Event::CData(_) | Event::PI(_)) => {
                if let Some(card) = active_card.as_mut() {
                    card.extensions_present = true;
                } else if depth >= 2 {
                    if let Some(group) = active_group.as_mut() {
                        group.extensions_present = true;
                    }
                }
            }
            Ok(Event::DocType(_) | Event::GeneralRef(_)) => {
                return Err(invalid("卡片定义 XML 禁止 DTD 或实体声明"));
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => return Err(invalid(format!("卡片定义 XML 无法解析：{error}"))),
        }
    }
    if !root_seen || !root_closed || depth != 0 || active_group.is_some() || active_card.is_some() {
        return Err(invalid("卡片定义 XML 缺少完整根节点"));
    }
    let flat_definitions = flat_group.definition_order.iter()
        .filter_map(|key| flat_group.definitions.get(key).map(|item| item.definition.clone())).collect::<Vec<_>>();
    if let Some(defaults) = groups.get_mut("others") {
        for (key, definition) in flat_group.definitions {
            if defaults.definitions.insert(key, definition).is_some() {
                return Err(invalid("平铺卡片与通用国家组存在重复卡片身份"));
            }
        }
        let group = ordered_groups.iter_mut().find(|group| group.country_id == "others").expect("通用组存在");
        group.definitions.splice(0..0, flat_definitions);
        group.extensions_present |= flat_group.extensions_present;
    } else {
        groups.insert("others".into(), GroupRange {
            flat: true, range: 0..bytes.len(), end_start: root_end_start.expect("完整根节点"),
            definitions: flat_group.definitions,
        });
        ordered_groups.insert(0, CanonicalCardDefinitionGroup {
            country_id: "others".into(), attributes: BTreeMap::new(),
            definitions: flat_definitions, extensions_present: flat_group.extensions_present,
        });
    }
    Ok(DocumentIndex {
        catalog: CanonicalCardDefinitionCatalog {
            file_name: FILE_NAME.into(),
            groups: ordered_groups,
        },
        groups,
        root_end_start: root_end_start.expect("完整根节点必须记录结束位置"),
    })
}

fn country_attributes(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
) -> Result<(String, BTreeMap<String, String>), CommandError> {
    let mut attributes = read_attributes(reader, element)?;
    let country_id = attributes
        .remove("call")
        .ok_or_else(|| invalid("country 缺少 call 属性"))?;
    validate_key(&country_id, "countryId")?;
    Ok((country_id, attributes))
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
        validate_attribute(&name, &value)?;
        if attributes.insert(name.clone(), value).is_some() {
            return Err(invalid(format!("XML 属性重复：{name}")));
        }
    }
    if attributes.len() > MAX_ATTRIBUTES {
        return Err(invalid("XML 属性数量超过安全上限"));
    }
    Ok(attributes)
}

fn build_definition(
    attributes: &BTreeMap<String, String>,
    extensions_present: bool,
) -> Result<CanonicalCardDefinition, CommandError> {
    let id = attributes
        .get("id")
        .cloned()
        .ok_or_else(|| invalid("card 缺少 id 属性"))?;
    let definition = CanonicalCardDefinition {
        id,
        name: attributes.get("name").cloned().unwrap_or_default(),
        title: attributes.get("title").cloned().unwrap_or_default(),
        card_type: attributes
            .get("type")
            .cloned()
            .unwrap_or_else(|| "strategy".into()),
        price: signed_cost_text(attributes, "price")?,
        industry: signed_industry_text(attributes)?,
        round: numeric_text(attributes, "round", "0", 9_999)?,
        tech: numeric_text(attributes, "tech", "1", 5)?,
        related_army_id: attributes.get("relatedArmyId").cloned().unwrap_or_default(),
        max_times: numeric_text(attributes, "maxTimes", "0", 9_999)?,
        intro: attributes.get("intro").cloned().unwrap_or_default(),
        image: attributes.get("image").cloned().unwrap_or_default(),
        base_image: attributes.get("baseimage").cloned().unwrap_or_default(),
        intro_image: attributes.get("introImage").cloned().unwrap_or_default(),
        attributes: attributes
            .iter()
            .filter(|(name, _)| !CORE_ATTRIBUTES.contains(&name.as_str()))
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect(),
        extensions_present,
    };
    validate_imported_definition(&definition)?;
    Ok(definition)
}

fn numeric_text(
    attributes: &BTreeMap<String, String>,
    name: &str,
    fallback: &str,
    max: u32,
) -> Result<String, CommandError> {
    let value = attributes.get(name).map(String::as_str).unwrap_or(fallback);
    let parsed = value
        .parse::<u32>()
        .map_err(|_| invalid(format!("card.{name} 必须是十进制无符号整数")))?;
    if parsed > max {
        return Err(invalid(format!("card.{name} 超出运行时安全范围")));
    }
    Ok(value.to_owned())
}

fn signed_industry_text(
    attributes: &BTreeMap<String, String>,
) -> Result<String, CommandError> {
    signed_cost_text(attributes, "industry")
}

fn signed_cost_text(attributes: &BTreeMap<String, String>, field: &str) -> Result<String, CommandError> {
    let value = attributes
        .get(field)
        .map(String::as_str)
        .unwrap_or("0");
    let parsed = value.parse::<i32>().map_err(|_| {
        invalid(format!("card.{field} 必须是 32 位十进制整数"))
    })?;
    if parsed > 999_999 {
        return Err(
            invalid(format!("card.{field} 超出 WC2 运行时上限 999999"))
        );
    }
    Ok(value.to_owned())
}

fn add_definition(
    active_group: &mut ActiveGroup,
    key: String,
    range: std::ops::Range<usize>,
    definition: CanonicalCardDefinition,
) -> Result<(), CommandError> {
    if active_group
        .definitions
        .insert(key.clone(), DefinitionRange { range, definition })
        .is_some()
    {
        return Err(invalid("同一国家组存在重复卡片身份"));
    }
    active_group.definition_order.push(key);
    Ok(())
}

fn encode_definition(definition: &CanonicalCardDefinition) -> Result<Vec<u8>, CommandError> {
    validate_definition(definition)?;
    let mut writer = Writer::new(Vec::new());
    writer
        .write_event(Event::Empty(definition_start(definition)?))
        .map_err(|error| invalid(format!("无法编码卡片定义：{error}")))?;
    Ok(writer.into_inner())
}

fn definition_start(
    definition: &CanonicalCardDefinition,
) -> Result<BytesStart<'static>, CommandError> {
    let mut start = BytesStart::new("card");
    let known = [
        ("id", definition.id.clone()),
        ("name", definition.name.clone()),
        ("title", definition.title.clone()),
        ("type", definition.card_type.clone()),
        ("price", definition.price.clone()),
        ("industry", definition.industry.clone()),
        ("round", definition.round.clone()),
        ("tech", definition.tech.clone()),
        ("relatedArmyId", definition.related_army_id.clone()),
        ("maxTimes", definition.max_times.clone()),
        ("intro", definition.intro.clone()),
        ("image", definition.image.clone()),
        ("baseimage", definition.base_image.clone()),
        ("introImage", definition.intro_image.clone()),
    ];
    for (name, value) in &known {
        if value.is_empty()
            && matches!(
                *name,
                "title" | "relatedArmyId" | "intro" | "image" | "baseimage" | "introImage"
            )
        {
            continue;
        }
        push_text_attribute(&mut start, name, value);
    }
    for (name, value) in &definition.attributes {
        if CORE_ATTRIBUTES.contains(&name.as_str()) {
            return Err(invalid(format!("扩展属性不能覆盖卡片核心字段 {name}")));
        }
        push_text_attribute(&mut start, name, value);
    }
    Ok(start.into_owned())
}

fn push_text_attribute(node: &mut BytesStart<'_>, name: &str, value: &str) {
    
    let escaped = quick_xml::escape::escape(value)
        .replace('\n', "&#10;").replace('\r', "&#13;").replace('\t', "&#9;");
    node.push_attribute(quick_xml::events::attributes::Attribute {
        key: quick_xml::name::QName(name.as_bytes()),
        value: std::borrow::Cow::Owned(escaped.into_bytes()),
    });
}

fn insert_definition(
    bytes: &[u8],
    index: &DocumentIndex,
    country_id: &str,
    fragment: &[u8],
) -> Result<Vec<u8>, CommandError> {
    validate_key(country_id, "countryId")?;
    if let Some(group) = index.groups.get(country_id) {
        if group.flat {
            return insert_fragment(bytes, group.end_start, fragment, 4);
        }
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
            return replace_range(
                bytes,
                group.range.clone(),
                &expand_empty_group(group_fragment, fragment)?,
            );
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
            Ok(Event::Empty(start)) if matches!(start.name().as_ref(), b"country" | b"list") && !found => {
                found = true;
                let end = start.to_end().into_owned();
                writer
                    .write_event(Event::Start(start))
                    .map_err(|error| invalid(format!("无法展开空国家组：{error}")))?;
                writer.get_mut().extend_from_slice(definition);
                writer
                    .write_event(Event::End(end))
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
    start.push_attribute(("call", country_id));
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
        return Err(CommandError::internal("卡片定义写入范围越界"));
    }
    let size = bytes
        .len()
        .saturating_sub(range.len())
        .saturating_add(replacement.len());
    if size as u64 > MAX_XML_BYTES {
        return Err(invalid("卡片定义写入后超过 16 MiB 安全上限"));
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
        && bytes[range.end..end].iter().all(u8::is_ascii_whitespace)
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

fn canonical_root(path: &Path) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| invalid(format!("无法读取卡片定义目录：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(invalid("卡片定义目录必须是非符号链接目录"));
    }
    fs::canonicalize(path).map_err(|error| invalid(format!("无法规范化卡片定义目录：{error}")))
}

fn read_card_definition(root: &Path) -> Result<Vec<u8>, CommandError> {
    let path = root.join(FILE_NAME);
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| invalid(format!("无法读取 carddef.xml：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() || metadata.len() > MAX_XML_BYTES {
        return Err(invalid("carddef.xml 必须是大小不超过 16 MiB 的普通文件"));
    }
    let canonical = fs::canonicalize(&path)
        .map_err(|error| invalid(format!("无法规范化 carddef.xml：{error}")))?;
    if !canonical.starts_with(root) {
        return Err(invalid("carddef.xml 越出资产根目录"));
    }
    fs::read(canonical).map_err(|error| invalid(format!("无法读取 carddef.xml：{error}")))
}

fn find_definition<'a>(
    index: &'a DocumentIndex,
    country_id: &str,
    identity: &CardDefinitionIdentity,
) -> Option<&'a DefinitionRange> {
    index.groups.get(country_id)?.definitions.get(&storage_key(
        &identity.id,
        &identity.related_army_id,
        &identity.name,
    ))
}

fn definition_range<'a>(
    index: &'a DocumentIndex,
    identity: &CardDefinitionIdentity,
) -> Result<&'a DefinitionRange, CommandError> {
    let definition = find_definition(index, &identity.country_id, identity)
        .ok_or_else(|| invalid("卡片定义不存在"))?;
    if definition.definition.identity(&identity.country_id) != *identity {
        return Err(invalid("卡片定义已变更，请重新选择后再操作"));
    }
    Ok(definition)
}

fn catalog_placements(
    catalog: &CanonicalCardDefinitionCatalog,
    identity: &CardDefinitionIdentity,
) -> Vec<(String, CardDefinitionIdentity)> {
    catalog
        .groups
        .iter()
        .filter_map(|group| {
            group
                .definitions
                .iter()
                .find(|definition| same_card_key(definition, identity))
                .map(|definition| {
                    (
                        group.country_id.clone(),
                        definition.identity(&group.country_id),
                    )
                })
        })
        .collect()
}

fn same_card_key(definition: &CanonicalCardDefinition, identity: &CardDefinitionIdentity) -> bool {
    same_runtime_card_id(&definition.id, &identity.id)
}

fn same_card_definition_key(
    left: &CanonicalCardDefinition,
    right: &CanonicalCardDefinition,
) -> bool {
    same_runtime_card_id(&left.id, &right.id)
}

fn storage_key(id: &str, related_army_id: &str, name: &str) -> String {
    parse_runtime_card_id(id).map_or_else(
        || format!("legacy\u{0}{id}\u{0}{related_army_id}\u{0}{name}"),
        |runtime_id| format!("runtime\u{0}{runtime_id}"),
    )
}

fn same_runtime_card_id(left: &str, right: &str) -> bool {
    match (parse_runtime_card_id(left), parse_runtime_card_id(right)) {
        (Some(left), Some(right)) => left == right,
        _ => left == right,
    }
}

fn same_runtime_slot(left: &CardDefinitionIdentity, right: &CardDefinitionIdentity) -> bool {
    left.country_id == right.country_id && same_runtime_card_id(&left.id, &right.id)
}

fn parse_runtime_card_id(value: &str) -> Option<u8> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value.parse::<u8>().ok().filter(|value| *value <= 127)
}

fn validate_identity(identity: &CardDefinitionIdentity) -> Result<(), CommandError> {
    validate_key(&identity.country_id, "countryId")?;
    validate_key(&identity.id, "id")?;
    if !identity.related_army_id.is_empty() {
        validate_key(&identity.related_army_id, "relatedArmyId")?;
    }
    if identity.name.len() > MAX_VALUE_BYTES || identity.name.chars().any(char::is_control) {
        return Err(invalid("卡片名称超过安全范围"));
    }
    Ok(())
}

fn validate_definition(definition: &CanonicalCardDefinition) -> Result<(), CommandError> {
    validate_imported_definition(definition)?;
    validate_writable_identity(&definition.identity("others"))?;
    if !matches!(
        definition.card_type.as_str(),
        "army" | "navy" | "airforce" | "development" | "strategy"
    ) {
        return Err(invalid("卡片类别必须是 army、navy、airforce、development 或 strategy"));
    }
    let tech = definition
        .tech
        .parse::<u32>()
        .map_err(|_| invalid("card.tech 必须是十进制无符号整数"))?;
    if !(1..=5).contains(&tech) {
        return Err(invalid("card.tech 必须在 1..5 范围"));
    }
    Ok(())
}

fn validate_writable_identity(identity: &CardDefinitionIdentity) -> Result<(), CommandError> {
    validate_identity(identity)?;
    if parse_runtime_card_id(&identity.id).is_none() {
        return Err(invalid("card.id 必须是 0..127 的十进制无符号整数").field("card.id"));
    }
    if identity.name.is_empty() || identity.name.trim() != identity.name {
        return Err(invalid("卡片 name 不能为空且首尾不能有空白").field("card.name"));
    }
    Ok(())
}

fn validate_imported_definition(
    definition: &CanonicalCardDefinition,
) -> Result<(), CommandError> {
    validate_identity(&definition.identity("others"))?;
    if definition.attributes.get("editorDisabled").is_some_and(|value| value != "0" && value != "1") {
        return Err(invalid("全局禁用状态必须为 0 或 1"));
    }
    if let Some(countries) = definition.attributes.get("editorDisabledCountries") {
        let mut seen = BTreeSet::new();
        for country in countries.split(',').filter(|value| !value.is_empty()) {
            validate_key(country, "editorDisabledCountries")?;
            if country == "others" || !seen.insert(country) {
                return Err(invalid("禁用国家不能包含通用组或重复国家"));
            }
        }
    }
    validate_attribute("intro", &definition.intro)?;
    if definition.card_type.len() > 64 || definition.card_type.chars().any(char::is_control) {
        return Err(invalid("卡片类别无效"));
    }
    for (field, value, max) in [
        ("round", &definition.round, 9_999),
        ("tech", &definition.tech, 5),
        ("maxTimes", &definition.max_times, 9_999),
    ] {
        let parsed = value
            .parse::<u32>()
            .map_err(|_| invalid(format!("card.{field} 必须是十进制无符号整数")))?;
        if parsed > max {
            return Err(invalid(format!("card.{field} 超出运行时安全范围")));
        }
    }
    let price = definition.price.parse::<i32>().map_err(|_| invalid("card.price 必须是 32 位十进制整数"))?;
    if price > 999_999 { return Err(invalid("card.price 超出 WC2 运行时上限 999999")); }
    let industry = definition.industry.parse::<i32>().map_err(|_| {
        invalid("card.industry 必须是 32 位十进制整数").field("card.industry")
    })?;
    if industry > 999_999 {
        return Err(
            invalid("card.industry 超出 WC2 运行时上限 999999").field("card.industry")
        );
    }
    if definition.attributes.len() > MAX_ATTRIBUTES {
        return Err(invalid("卡片扩展属性超过安全上限"));
    }
    for (name, value) in &definition.attributes {
        validate_attribute(name, value)?;
        if CORE_ATTRIBUTES.contains(&name.as_str()) {
            return Err(invalid(format!("扩展属性不能覆盖卡片核心字段 {name}")));
        }
    }
    Ok(())
}

fn reject_extensions(definition: &CanonicalCardDefinition) -> Result<(), CommandError> {
    if definition.extensions_present {
        return Err(CommandError::new(
            "CARD_DEFINITION_EXTENSIONS_UNSUPPORTED",
            "当前卡片包含未建模的子节点或注释结构，已阻断写入以避免有损转换",
            false,
        ));
    }
    Ok(())
}

fn validate_key(value: &str, field: &str) -> Result<(), CommandError> {
    if value.is_empty()
        || value.trim() != value
        || value.len() > 128
        || value
            .chars()
            .any(|c| c.is_control() || matches!(c, '<' | '>' | '&'))
    {
        return Err(invalid(format!(
            "{field} 必须为 1 到 128 个字符，且不含控制字符、<、>、&"
        )));
    }
    Ok(())
}

fn validate_attribute(name: &str, value: &str) -> Result<(), CommandError> {
    if name.is_empty()
        || name.len() > 128
        || name.chars().any(char::is_control)
        || value.len() > MAX_VALUE_BYTES
        || value.chars().any(|character| {
            character.is_control()
                && !(name == "intro" && matches!(character, '\n' | '\r' | '\t'))
        })
    {
        return Err(invalid("XML 属性名或值超过安全范围"));
    }
    Ok(())
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_CARD_DEFINITION", message, false)
}

#[cfg(test)]
mod legacy_tests {
    use super::*;

    #[test]
    fn legacy_cards_edit_save_reopen_preserves_format_and_extensions() {
        for wrapper in ["flat", "country", "list"] {
            let dir = tempfile::tempdir().unwrap();
            let card = r#"<card id="21" name="Research" type="strategy" price="-40" industry="-10" tech="1" custom="keep" intro="old"/>"#;
            let body = if wrapper == "flat" { card.to_owned() } else {
                format!(r#"<{wrapper} call="others" customGroup="keep">{card}</{wrapper}>"#)
            };
            let original = format!("\u{feff}<cards customRoot=\"keep\">\r\n{body}\r\n<!--keep-->\r\n</cards>");
            fs::write(dir.path().join(FILE_NAME), original.as_bytes()).unwrap();
            let before = inspect_card_definitions(dir.path()).unwrap();
            let mut definition = before.groups[0].definitions[0].clone();
            let identity = definition.identity("others");
            definition.intro = "new description".into();
            let saved = encode_card_definition_mutation(dir.path(), &CardDefinitionMutation::Put {
                original: Some(identity.clone()),
                placement: Box::new(CanonicalCardDefinitionPlacement { country_id: "others".into(), definition }),
            }).unwrap();
            let xml = String::from_utf8(saved.bytes.clone()).unwrap();
            assert!(xml.starts_with('\u{feff}'));
            assert!(xml.contains("<!--keep-->"));
            assert!(xml.contains(r#"customRoot="keep""#));
            assert!(xml.contains(r#"custom="keep""#));
            assert_eq!(xml.contains("<country"), wrapper == "country");
            assert_eq!(xml.contains("<list"), wrapper == "list");
            fs::write(dir.path().join(FILE_NAME), &saved.bytes).unwrap();
            assert_eq!(inspect_card_definitions(dir.path()).unwrap(), saved.catalog);
            assert_eq!(saved.catalog.groups[0].definitions[0].price, "-40");
            let cloned = encode_card_definition_mutation(dir.path(), &CardDefinitionMutation::Clone {
                source: identity.clone(), target: CardDefinitionIdentity { country_id: "cn".into(), ..identity.clone() },
            }).unwrap();
            fs::write(dir.path().join(FILE_NAME), cloned.bytes).unwrap();
            let removed = encode_card_definition_mutation(dir.path(), &CardDefinitionMutation::Remove { identity }).unwrap();
            fs::write(dir.path().join(FILE_NAME), &removed.bytes).unwrap();
            assert_eq!(inspect_card_definitions(dir.path()).unwrap(), removed.catalog);
            assert_eq!(removed.catalog.groups.iter().find(|g| g.country_id == "cn").unwrap().definitions.len(), 1);
        }
    }

    #[test]
    fn legacy_cards_keep_nested_extensions_and_reject_invalid_structure() {
        let source = br#"<cards><card id="0" name="Infantry"><custom/></card><list call="cn"><card id="21" name="Research"/></list></cards>"#;
        let parsed = parse_document(source).unwrap();
        assert!(parsed.catalog.groups[0].definitions[0].extensions_present);
        assert_eq!(parsed.catalog.groups[1].country_id, "cn");
        assert!(parse_document(br#"<cards><card id="1" name="A"/><card id="1" name="B"/></cards>"#).is_err());
        assert!(parse_document(br#"<!DOCTYPE cards SYSTEM "file"><cards></cards>"#).is_err());
        assert!(parse_document(br#"<cards><list call="cn"><card id="0" name="A"/></country></cards>"#).is_err());
    }
}
