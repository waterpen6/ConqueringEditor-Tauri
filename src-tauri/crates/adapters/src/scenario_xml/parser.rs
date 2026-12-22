use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ListKind {
    Country,
    Area,
    Dialogue,
    Diplomacy,
    Tax,
    Other,
}

pub(super) fn scenario_mode(file_name: &str) -> Result<CanonicalScenarioMode, CommandError> {
    if !is_scenario_xml_file_name(file_name) && !file_name.eq_ignore_ascii_case("tutorails.xml") {
        return Err(invalid("场景 XML 文件名不受支持"));
    }
    if file_name.to_ascii_lowercase().starts_with("conquest_") {
        Ok(CanonicalScenarioMode::Conquest)
    } else {
        Ok(CanonicalScenarioMode::Battle)
    }
}

pub(super) fn parse_scenario_tax_mode(
    values: &BTreeMap<String, String>,
) -> Result<CanonicalScenarioTaxMode, CommandError> {
    let Some(value) = optional_text(values, "taxMode", 32)? else {
        return Ok(CanonicalScenarioTaxMode::Shared);
    };
    Ok(match value.as_str() {
        "independent" | "scenario" | "custom" => CanonicalScenarioTaxMode::Independent,
        _ => CanonicalScenarioTaxMode::Shared,
    })
}

pub(super) fn validate_tax_list_attributes(
    _values: &BTreeMap<String, String>,
) -> Result<(), CommandError> {
    Ok(())
}

pub(super) fn push_tax_override(
    reader: &Reader<&[u8]>,
    event: &BytesStart<'_>,
    overrides: &mut BTreeMap<u32, CanonicalScenarioTaxOverride>,
) -> Result<(), CommandError> {
    let mut values = attributes(reader, event)?;
    let Some(area_id) = runtime_i32(&values, &["id"])
        .filter(|value| *value >= 0)
        .map(|value| value as u32)
        .filter(|value| (*value as usize) < MAX_SCENARIO_TAX_OVERRIDES)
    else {
        return Ok(());
    };
    if overrides.len() >= MAX_SCENARIO_TAX_OVERRIDES && !overrides.contains_key(&area_id) {
        return Ok(());
    }
    let mut area_type = values
        .get("type")
        .map(|value| match value.to_ascii_lowercase().as_str() {
            "capital" => CanonicalAreaType::Capital,
            "port" => CanonicalAreaType::Port,
            "large city" => CanonicalAreaType::LargeCity,
            "normal city" => CanonicalAreaType::NormalCity,
            _ => CanonicalAreaType::Normal,
        });
    let mut tax = optional_clamped_tax_value(&values, "tax")?;
    let mut industry = optional_clamped_tax_value(&values, "industry")?;
    for name in ["id", "type", "tax", "industry"] {
        values.remove(name);
    }
    if let Some(existing) = overrides.get(&area_id) {
        area_type = area_type.or(existing.area_type);
        tax = tax.or(existing.tax);
        industry = industry.or(existing.industry);
        let mut merged = existing.source_attributes.clone();
        merged.extend(values);
        values = merged;
    }
    overrides.insert(
        area_id,
        CanonicalScenarioTaxOverride {
            area_type,
            tax,
            industry,
            source_attributes: values,
        },
    );
    Ok(())
}

pub(super) fn optional_clamped_tax_value(
    values: &BTreeMap<String, String>,
    name: &str,
) -> Result<Option<i32>, CommandError> {
    Ok(runtime_i32(values, &[name]).map(|value| value.clamp(-9_999, 9_999)))
}

pub(super) fn push_country(
    reader: &Reader<&[u8]>,
    event: &BytesStart<'_>,
    countries: &mut Vec<CanonicalScenarioCountry>,
    country_ids: &mut BTreeSet<String>,
) -> Result<(), CommandError> {
    if countries.len() >= MAX_SCENARIO_COUNTRIES {
        return Err(invalid("场景国家数量超过 1000"));
    }
    let attributes = attributes(reader, event)?;
    let id = required_text(&attributes, "id", 128)?;
    if !country_ids.insert(id.clone()) {
        return Err(invalid(format!("场景国家 ID 重复：{id}")));
    }
    countries.push(CanonicalScenarioCountry {
        id,
        name: text_value(&attributes, "name", 128)?.unwrap_or_default(),
        label: text_value(&attributes, "label", 200)?.unwrap_or_default(),
        
        commander: text_value(&attributes, "commander", 128)?
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "common3".into()),
        ai: text_value(&attributes, "ai", 64)?.unwrap_or_else(|| "1".into()),
        control_mode: text_value(&attributes, "controlMode", 64)?.unwrap_or_default(),
        defeated: text_value(&attributes, "defeated", 64)?.unwrap_or_else(|| "land".into()),
        tax_factor: text_value(&attributes, "taxfactor", 64)?.unwrap_or_else(|| "1.000000".into()),
        money: text_value(&attributes, "money", 32)?.unwrap_or_else(|| "0".into()),
        industry: text_value(&attributes, "industry", 32)?.unwrap_or_else(|| "0".into()),
        tech_level: text_value(&attributes, "techlevel", 32)?.unwrap_or_else(|| "1".into()),
        alliance: text_value(&attributes, "alliance", 32)?.unwrap_or_else(|| "n".into()),
        red: text_value(&attributes, "r", 8)?.unwrap_or_else(|| "255".into()),
        green: text_value(&attributes, "g", 8)?.unwrap_or_else(|| "255".into()),
        blue: text_value(&attributes, "b", 8)?.unwrap_or_else(|| "255".into()),
        
        alpha: text_value(&attributes, "a", 8)?.unwrap_or_else(|| "255".into()),
    });
    Ok(())
}

pub(super) fn parse_area(
    reader: &Reader<&[u8]>,
    event: &BytesStart<'_>,
) -> Result<CanonicalScenarioArea, CommandError> {
    let attributes = attributes(reader, event)?;
    let id = required_u32(&attributes, "id", u32::MAX)?;
    let country_id = text_value(&attributes, "country", 128)?.unwrap_or_default();
    let mut construction_kind = match attributes.get("construction").map(String::as_str) {
        Some("city") => CanonicalConstructionKind::City,
        Some("industry") => CanonicalConstructionKind::Industry,
        Some("airport") => CanonicalConstructionKind::Airport,
        _ => CanonicalConstructionKind::None,
    };
    let raw_level = runtime_i32(&attributes, &["level"]).unwrap_or(0);
    let level = if construction_kind == CanonicalConstructionKind::None || raw_level <= 0 {
        construction_kind = CanonicalConstructionKind::None;
        0
    } else {
        raw_level.clamp(1, i32::from(construction_kind.maximum_level())) as u8
    };
    let installation = match attributes.get("installation").map(String::as_str) {
        None | Some("") | Some("none") => CanonicalInstallation::None,
        Some("fort") => CanonicalInstallation::Fort,
        Some("entrenchment") => CanonicalInstallation::Entrenchment,
        Some("antiaircraft") => CanonicalInstallation::Antiaircraft,
        Some("radar") => CanonicalInstallation::Radar,
        Some(_) => CanonicalInstallation::None,
    };
    Ok(CanonicalScenarioArea {
        id,
        country_id,
        construction: CanonicalConstruction {
            kind: construction_kind,
            level,
        },
        installation,
        armies: Vec::new(),
    })
}

pub(super) fn insert_area(
    areas: &mut BTreeMap<u32, CanonicalScenarioArea>,
    area: CanonicalScenarioArea,
) -> Result<(), CommandError> {
    if areas.len() >= MAX_SCENARIO_AREAS {
        return Err(invalid(format!(
            "场景地块数量超过 {MAX_NATIVE_AREA_COUNT}"
        )));
    }
    let area_id = area.id;
    if areas.insert(area_id, area).is_some() {
        return Err(invalid(format!("场景地块 ID 重复：{area_id}")));
    }
    Ok(())
}

pub(super) fn push_army(
    reader: &Reader<&[u8]>,
    event: &BytesStart<'_>,
    area: &mut CanonicalScenarioArea,
    stable_army_ids: bool,
) -> Result<(), CommandError> {
    if area.armies.len() >= MAX_AREA_ARMIES {
        return Ok(());
    }
    let source_attributes = attributes(reader, event)?;
    let unit_type = text_value(&source_attributes, "type", 128)?
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "infantry".into());
    validate_unit_type(&unit_type)?;
    let display_name = text_value(&source_attributes, "displayName", 32)?
        .or(text_value(&source_attributes, "displayname", 32)?)
        .and_then(|value| {
            (!value.trim().is_empty()).then_some(value)
        });
    let min_attack = runtime_clamped_u32(&source_attributes, &["minatk", "minAttack"], 9_999);
    let raw_max_attack =
        runtime_clamped_u32(&source_attributes, &["maxatk", "maxAttack"], 9_999);
    let max_attack = raw_max_attack.map(|maximum| {
        min_attack.map_or(maximum, |minimum| maximum.max(minimum))
    });
    let strength = runtime_clamped_u32(&source_attributes, &["strength"], 9_999);
    let max_hp = runtime_clamped_u32(&source_attributes, &["maxhp", "maxHp"], 9_999)
        .or(strength);
    let hp_limit = max_hp.filter(|maximum| *maximum > 0).unwrap_or(9_999);
    let hp = runtime_clamped_u32(&source_attributes, &["hp", "currenthp"], hp_limit);
    let direction = runtime_f64(&source_attributes, "direction").map(|value| {
        if value < 0.0 { -1 } else { 1 }
    });
    let instance_id = match source_attributes.get("editorInstanceId").filter(|_| stable_army_ids) {
        Some(value) if domain::valid_army_instance_identity(value) => value.clone(),
        Some(_) => return Err(invalid("驻军稳定身份格式无效，原始文件已保留")),
        None => format!("area:{}:army:{}", area.id, area.armies.len()),
    };
    area.armies.push(CanonicalScenarioArmy {
        instance_id,
        unit_type,
        display_name,
        level: runtime_i32(&source_attributes, &["level"])
            .unwrap_or(1)
            .clamp(0, 4) as u8,
        cards: runtime_i32(&source_attributes, &["cards"])
            .unwrap_or(0)
            .clamp(0, 15) as u32,
        strength,
        hp,
        max_hp,
        movement: runtime_clamped_u32(&source_attributes, &["movement"], 99)
            .map(|value| value as u8),
        min_attack,
        max_attack,
        exp: runtime_clamped_u32(&source_attributes, &["exp"], 999_999),
        active: runtime_i32(&source_attributes, &["active"]).map(|value| value != 0),
        direction,
        
        
        morale: runtime_clamped_u32(&source_attributes, &["morale"], u8::MAX.into())
            .map(|value| value as u8),
        morale_up_turn: runtime_clamped_u32(
            &source_attributes,
            &["moraleupturn", "moraleUpTurn"],
            99,
        )
        .map(|value| value as u8),
        source_attributes,
    });
    Ok(())
}

fn runtime_i32(values: &BTreeMap<String, String>, names: &[&str]) -> Option<i32> {
    names.iter().find_map(|name| {
        values
            .get(*name)
            .and_then(|value| value.trim().parse::<i32>().ok())
    })
}

fn runtime_clamped_u32(
    values: &BTreeMap<String, String>,
    names: &[&str],
    maximum: u32,
) -> Option<u32> {
    runtime_i32(values, names).map(|value| value.clamp(0, maximum as i32) as u32)
}

fn runtime_f64(values: &BTreeMap<String, String>, name: &str) -> Option<f64> {
    values
        .get(name)
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|value| value.is_finite())
}

pub(super) fn push_dialogue(
    reader: &Reader<&[u8]>,
    event: &BytesStart<'_>,
    dialogues: &mut Vec<CanonicalBattleDialogue>,
) -> Result<(), CommandError> {
    if dialogues.len() >= MAX_BATTLE_DIALOGUES {
        return Err(invalid("场景对话数量超过 1000"));
    }
    let values = attributes(reader, event)?;
    dialogues.push(CanonicalBattleDialogue {
        commander: values
            .get("commander")
            .cloned()
            .unwrap_or_else(|| "Guider".into()),
        text: values.get("text").cloned(),
        index: runtime_i32(&values, &["index"]).unwrap_or(1).max(0) as u32,
        at_round: runtime_i32(&values, &["atround"])
            .unwrap_or(1)
            .max(0) as u32,
        left: runtime_i32(&values, &["left"]).unwrap_or(0) != 0,
    });
    Ok(())
}

pub(super) fn parse_diplomacy_list(
    values: &BTreeMap<String, String>,
) -> Result<CanonicalDiplomacyRules, CommandError> {
    let betrayal_policy = if values
        .get("betrayalPolicy")
        .is_some_and(|value| value.eq_ignore_ascii_case("none"))
    {
        CanonicalDiplomacyBetrayalPolicy::None
    } else {
        CanonicalDiplomacyBetrayalPolicy::War
    };
    let allied_occupation_policy = if values
        .get("alliedOccupationPolicy")
        .is_some_and(|value| value.eq_ignore_ascii_case("none"))
    {
        CanonicalDiplomacyBetrayalPolicy::None
    } else {
        CanonicalDiplomacyBetrayalPolicy::War
    };
    Ok(CanonicalDiplomacyRules {
        enabled: optional_bool(values, "enabled")?.unwrap_or(false),
        allow_allied_attack: optional_bool(values, "allowAlliedAttack")?.unwrap_or(false),
        betrayal_policy,
        allow_allied_occupation: optional_bool(values, "allowAlliedOccupation")?
            .unwrap_or(false),
        allied_occupation_policy,
        relations: Vec::new(),
    })
}

pub(super) fn push_diplomacy_relation(
    reader: &Reader<&[u8]>,
    event: &BytesStart<'_>,
    diplomacy: &mut CanonicalDiplomacyRules,
    identities: &mut BTreeSet<(String, String)>,
) -> Result<(), CommandError> {
    let values = attributes(reader, event)?;
    let Some(mut from) = values
        .get("from")
        .and_then(|value| parse_diplomacy_alliance(value).ok())
    else {
        return Ok(());
    };
    let Some(mut to) = values
        .get("to")
        .and_then(|value| parse_diplomacy_alliance(value).ok())
    else {
        return Ok(());
    };
    if from == to {
        return Ok(());
    }
    if from > to {
        std::mem::swap(&mut from, &mut to);
    }
    let state = match values
        .get("state")
        .map(|value| value.to_ascii_lowercase())
        .as_deref()
    {
        Some("war") => CanonicalDiplomacyRelationState::War,
        Some("peace") => CanonicalDiplomacyRelationState::Peace,
        Some("alliance") => CanonicalDiplomacyRelationState::Alliance,
        _ => return Ok(()),
    };
    if !identities.insert((from.clone(), to.clone())) {
        if let Some(existing) = diplomacy
            .relations
            .iter_mut()
            .find(|relation| relation.from == from && relation.to == to)
        {
            existing.state = state;
        }
        return Ok(());
    }
    if diplomacy.relations.len() >= MAX_DIPLOMACY_RELATIONS {
        return Ok(());
    }
    diplomacy
        .relations
        .push(CanonicalDiplomacyRelation { from, to, state });
    Ok(())
}

pub(super) fn parse_diplomacy_alliance(value: &str) -> Result<String, CommandError> {
    if is_canonical_diplomacy_alliance(value) {
        return Ok(value.into());
    }
    let numeric = value
        .parse::<i32>()
        .ok()
        .filter(|numeric| *numeric > 0);
    let Some(numeric) = numeric else {
        return Err(invalid(format!("diplomacy 阵营标识无效：{value}")));
    };
    let alliance = if (0x01000000..=0x01ffffff).contains(&numeric) {
        format!("x{:06x}", numeric & 0xffffff)
    } else if numeric > 26 {
        numeric.to_string()
    } else {
        char::from(b'a' + numeric as u8 - 1).to_string()
    };
    if !is_canonical_diplomacy_alliance(&alliance) {
        return Err(invalid(format!(
            "diplomacy 阵营标识为运行时保留值：{value}"
        )));
    }
    Ok(alliance)
}

pub(super) fn is_canonical_diplomacy_alliance(value: &str) -> bool {
    domain::is_custom_alliance_code(value)
        || (domain::is_numeric_alliance_code(value) && value.parse::<i32>().is_ok_and(|id|
            id > 26 && id != 93 && !(0x01000000..=0x01ffffff).contains(&id)))
        || value.len() == 1
        && value
            .as_bytes()
            .first()
            .is_some_and(|value| value.is_ascii_lowercase() && !matches!(value, b'd' | b'n'))
}
