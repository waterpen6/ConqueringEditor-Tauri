use super::*;

pub(super) fn attributes(
    reader: &Reader<&[u8]>,
    event: &BytesStart<'_>,
) -> Result<BTreeMap<String, String>, CommandError> {
    let mut values = BTreeMap::new();
    for attribute in event.attributes().with_checks(true) {
        let attribute = attribute.map_err(|error| invalid(format!("XML 属性无效：{error}")))?;
        let name = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| invalid("XML 属性名必须使用 UTF-8"))?
            .to_owned();
        if name.len() > 128 || !is_xml_attribute_name(&name) {
            return Err(invalid(format!("XML 属性名无效：{name}")));
        }
        let value = attribute
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|error| invalid(format!("无法解析 XML 属性 {name}：{error}")))?
            .into_owned();
        if value.len() > 4096 || value.chars().any(|character| character == '\0') {
            return Err(invalid(format!("XML 属性 {name} 超出长度或包含 NUL")));
        }
        if values.insert(name.clone(), value).is_some() {
            return Err(invalid(format!("XML 属性重复：{name}")));
        }
    }
    Ok(values)
}

pub(super) fn event_u32_attribute(
    reader: &Reader<&[u8]>,
    event: &BytesStart<'_>,
    name: &str,
) -> Result<Option<u32>, CommandError> {
    let values = attributes(reader, event)?;
    values
        .get(name)
        .map(|value| {
            value
                .parse::<u32>()
                .map_err(|_| invalid(format!("XML 属性 {name} 必须是非负整数")))
        })
        .transpose()
}

pub(super) fn required_text(
    values: &BTreeMap<String, String>,
    name: &str,
    maximum: usize,
) -> Result<String, CommandError> {
    text_value(values, name, maximum)?
        .filter(|value| !value.is_empty())
        .ok_or_else(|| invalid(format!("缺少必填 XML 属性 {name}")))
}

pub(super) fn optional_text(
    values: &BTreeMap<String, String>,
    name: &str,
    maximum: usize,
) -> Result<Option<String>, CommandError> {
    text_value(values, name, maximum).map(|value| value.filter(|text| !text.is_empty()))
}

pub(super) fn text_value(
    values: &BTreeMap<String, String>,
    name: &str,
    maximum: usize,
) -> Result<Option<String>, CommandError> {
    values
        .get(name)
        .map(|value| {
            if value.chars().count() > maximum
                || value
                    .chars()
                    .any(|character| character.is_control() && !character.is_whitespace())
            {
                return Err(invalid(format!("XML 属性 {name} 包含控制字符或超出长度")));
            }
            Ok(value.clone())
        })
        .transpose()
}

pub(super) fn required_u32(
    values: &BTreeMap<String, String>,
    name: &str,
    maximum: u32,
) -> Result<u32, CommandError> {
    values
        .get(name)
        .ok_or_else(|| invalid(format!("缺少必填 XML 属性 {name}")))
        .and_then(|value| parse_u32(value, name, 0, maximum))
}

pub(super) fn optional_u32(
    values: &BTreeMap<String, String>,
    name: &str,
    fallback: u32,
    maximum: u32,
) -> Result<u32, CommandError> {
    values
        .get(name)
        .map(|value| parse_u32(value, name, 0, maximum))
        .unwrap_or(Ok(fallback))
}

pub(super) fn optional_bool(
    values: &BTreeMap<String, String>,
    name: &str,
) -> Result<Option<bool>, CommandError> {
    Ok(values.get(name).map(|value| {
        value.parse::<i32>().map_or_else(
            |_| matches!(value.to_ascii_lowercase().as_str(), "true" | "yes" | "on"),
            |value| value != 0,
        )
    }))
}

pub(super) fn parse_scenario_maintenance(
    values: &BTreeMap<String, String>,
) -> Result<CanonicalScenarioMaintenanceRules, CommandError> {
    Ok(CanonicalScenarioMaintenanceRules {
        money_enabled: maintenance_enabled(
            values,
            &["maintenanceMoneyEnabled", "maintenanceEnabled", "maintenance"],
            false,
        )?,
        money_rate: maintenance_rate(
            values,
            &["maintenanceMoneyRate", "maintenanceRate"],
            10,
        )?,
        industry_enabled: maintenance_enabled(
            values,
            &["maintenanceIndustryEnabled"],
            false,
        )?,
        industry_rate: maintenance_rate(values, &["maintenanceIndustryRate"], 10)?,
    })
}

pub(super) fn maintenance_integer(
    values: &BTreeMap<String, String>,
    names: &[&str],
) -> Result<Option<i32>, CommandError> {
    Ok(names
        .iter()
        .find_map(|name| values.get(*name).and_then(|value| value.parse::<i32>().ok())))
}

pub(super) fn maintenance_enabled(
    values: &BTreeMap<String, String>,
    names: &[&str],
    fallback: bool,
) -> Result<bool, CommandError> {
    Ok(maintenance_integer(values, names)?.map_or(fallback, |value| value != 0))
}

pub(super) fn maintenance_rate(
    values: &BTreeMap<String, String>,
    names: &[&str],
    fallback: u8,
) -> Result<u8, CommandError> {
    Ok(maintenance_integer(values, names)?.map_or(fallback, |value| value.clamp(0, 100) as u8))
}

pub(super) fn parse_u32(value: &str, name: &str, minimum: u32, maximum: u32) -> Result<u32, CommandError> {
    let parsed = value
        .parse::<u32>()
        .map_err(|_| invalid(format!("XML 属性 {name} 必须是非负整数")))?;
    if parsed < minimum || parsed > maximum {
        return Err(invalid(format!(
            "XML 属性 {name} 必须在 {minimum} 到 {maximum} 之间"
        )));
    }
    Ok(parsed)
}

pub(super) fn validate_construction(
    kind: CanonicalConstructionKind,
    level: u8,
    area_id: u32,
) -> Result<(), CommandError> {
    let maximum = kind.maximum_level();
    let valid = if kind == CanonicalConstructionKind::None {
        level == 0
    } else {
        level >= 1 && level <= maximum
    };
    if !valid {
        return Err(invalid(format!(
            "地块 {area_id} 的 {} 建筑等级必须在 {} 到 {maximum} 之间",
            kind.as_xml_str(),
            if maximum == 0 { 0 } else { 1 }
        )));
    }
    Ok(())
}
