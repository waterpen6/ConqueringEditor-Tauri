use std::{
    collections::{BTreeSet, HashSet},
    fs,
    path::Path,
};

use domain::{
    CanonicalCountryProfileProject, CommandError, CountryProfileField,
    COUNTRY_PROFILE_SCHEMA_VERSION,
};

pub const COUNTRY_PROFILES_FILE: &str = "conquering-editor/country-profiles-v1.json";
pub const COUNTRY_DISPLAY_NAMES_FILE: &str = "country_display_names.xml";

pub const MAX_COUNTRY_PROFILES_BYTES: u64 = 8 * 1024 * 1024;
const MAX_COUNTRY_PROFILES: usize = 512;
const MAX_SCENARIO_OVERRIDES: usize = 8_192;

pub fn inspect_country_profile_reference_ids(bytes: &[u8]) -> Result<BTreeSet<String>, CommandError> {
    use quick_xml::{events::Event, Reader};
    let mut reader = Reader::from_reader(bytes);
    let mut ids = BTreeSet::new();
    let mut depth = 0usize;
    let mut root_seen = false;
    loop {
        match reader.read_event().map_err(|error| invalid(format!("无法核对国家引用：{error}")))? {
            event @ (Event::Start(_) | Event::Empty(_)) => {
                let empty = matches!(event, Event::Empty(_));
                let node = match event { Event::Start(node) | Event::Empty(node) => node, _ => unreachable!() };
                if depth == 0 {
                    if root_seen || !matches!(node.name().as_ref(), b"battle" | b"country_display_names") {
                        return Err(invalid("国家引用 XML 根节点不一致"));
                    }
                    root_seen = true;
                }
                if depth >= 64 { return Err(invalid("国家引用 XML 嵌套过深")); }
                for attribute in node.attributes().with_checks(true) {
                    let attribute = attribute.map_err(|error| invalid(error.to_string()))?;
                    if (matches!(node.name().as_ref(), b"country" | b"override") && attribute.key.as_ref() == b"id")
                        || attribute.key.as_ref() == b"country" {
                        let value = attribute.decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
                            .map_err(|error| invalid(error.to_string()))?;
                        if !value.is_empty() { ids.insert(value.into_owned()); }
                    }
                }
                if !empty { depth += 1; }
            }
            Event::End(_) => { depth = depth.checked_sub(1).ok_or_else(|| invalid("国家引用 XML 结束节点不一致"))?; }
            Event::DocType(_) | Event::GeneralRef(_) => return Err(invalid("国家引用 XML 包含不允许的实体声明")),
            Event::Eof => break,
            _ => {}
        }
    }
    if !root_seen || depth != 0 { return Err(invalid("国家引用 XML 结构不完整")); }
    Ok(ids)
}

pub struct GeneratedCountryProfiles {
    pub project: CanonicalCountryProfileProject,
    pub bytes: Vec<u8>,
}



pub fn preserve_scenario_country_profiles(
    project: &CanonicalCountryProfileProject,
    scenarios: &std::collections::BTreeMap<String, Vec<domain::CanonicalScenarioCountry>>,
    removed_scenarios: &BTreeSet<String>,
) -> Result<GeneratedCountryProfiles, CommandError> {
    let mut next = project.clone();
    let existing = project.profiles.iter().map(|profile| profile.country.id.clone()).collect::<BTreeSet<_>>();
    let needed = scenarios.iter().filter(|(file, _)| removed_scenarios.contains(*file))
        .flat_map(|(_, countries)| countries.iter().map(|country| country.id.clone()))
        .filter(|id| !existing.contains(id)).collect::<BTreeSet<_>>();
    for (file, countries) in scenarios {
        for country in countries.iter().filter(|country| needed.contains(&country.id)) {
            let baseline = match next.profiles.iter().find(|profile| profile.country.id == country.id) {
                Some(profile) => &profile.country,
                None => {
                    next.profiles.push(domain::CanonicalCountryProfile { display_name: String::new(), country: country.clone() });
                    continue;
                }
            };
            if removed_scenarios.contains(file) { continue; }
            let baseline = serde_json::to_value(baseline).map_err(|error| invalid(error.to_string()))?;
            let candidate = serde_json::to_value(country).map_err(|error| invalid(error.to_string()))?;
            let mut fields = Vec::new();
            for (name, value) in candidate.as_object().ok_or_else(|| invalid("国家资料不是对象"))? {
                if name == "id" || baseline.get(name) == Some(value) { continue; }
                fields.push(serde_json::from_value(serde_json::Value::String(name.clone()))
                    .map_err(|error| invalid(format!("国家覆盖字段不受支持：{error}")))?);
            }
            if !fields.is_empty() {
                next.scenario_overrides.push(domain::CanonicalCountryScenarioOverride {
                    scenario_file_name: file.clone(), country_id: country.id.clone(), fields,
                });
            }
        }
    }
    generate_country_profiles(&next)
}

pub fn verify_country_display_names_projection(bytes: &[u8], project: &CanonicalCountryProfileProject) -> Result<(), CommandError> {
    use quick_xml::{events::Event, Reader};
    fn records(bytes: &[u8]) -> Result<Vec<(usize, Vec<u8>, BTreeSet<(Vec<u8>, String)>)>, CommandError> {
        inspect_country_profile_reference_ids(bytes)?;
        let mut reader = Reader::from_reader(bytes);
        let mut depth = 0;
        let mut records = Vec::new();
        loop {
            match reader.read_event().map_err(|error| invalid(error.to_string()))? {
                event @ (Event::Start(_) | Event::Empty(_)) => {
                    let empty = matches!(event, Event::Empty(_));
                    let node = match event { Event::Start(node) | Event::Empty(node) => node, _ => unreachable!() };
                    let attributes = node.attributes().with_checks(true).map(|attribute| {
                        let attribute = attribute.map_err(|error| invalid(error.to_string()))?;
                        let value = attribute.decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
                            .map_err(|error| invalid(error.to_string()))?;
                        Ok((attribute.key.as_ref().to_vec(), value.into_owned()))
                    }).collect::<Result<BTreeSet<_>, CommandError>>()?;
                    records.push((depth, node.name().as_ref().to_vec(), attributes));
                    if !empty { depth += 1; }
                }
                Event::End(_) => { depth -= 1; }
                Event::Text(text) if !text.as_ref().iter().all(u8::is_ascii_whitespace) => {
                    return Err(invalid("国家显示名包含独立文本，原资料已保留，请选择保留国家静态资料后导入"));
                }
                Event::CData(_) | Event::PI(_) => {
                    return Err(invalid("国家显示名包含独立扩展，原资料已保留，请选择保留国家静态资料后导入"));
                }
                Event::Eof => break,
                _ => {}
            }
        }
        records.sort();
        Ok(records)
    }
    if records(bytes)? != records(&generate_country_display_names(project)?)? {
        return Err(invalid("国家显示名存在独立修改，无法与待部署资料安全合并；原资料已保留，请选择保留国家静态资料后导入"));
    }
    Ok(())
}

pub fn generate_country_display_names(project: &CanonicalCountryProfileProject) -> Result<Vec<u8>, CommandError> {
    use quick_xml::{events::{BytesEnd, BytesStart, Event}, Writer};
    let mut normalized = project.clone();
    normalize_and_validate(&mut normalized)?;
    let mut writer = Writer::new(Vec::new());
    let mut root = BytesStart::new("country_display_names");
    root.push_attribute(("version", "1"));
    writer.write_event(Event::Start(root)).map_err(|error| invalid(error.to_string()))?;
    for profile in &normalized.profiles {
        if profile.display_name.is_empty() { continue; }
        let mut node = BytesStart::new("country");
        node.push_attribute(("id", profile.country.id.as_str()));
        node.push_attribute(("name", profile.display_name.as_str()));
        writer.write_event(Event::Empty(node)).map_err(|error| invalid(error.to_string()))?;
    }
    for entry in &normalized.scenario_overrides {
        if !entry.fields.contains(&CountryProfileField::Label) { continue; }
        let mut node = BytesStart::new("override");
        node.push_attribute(("scenario", entry.scenario_file_name.as_str()));
        node.push_attribute(("id", entry.country_id.as_str()));
        writer.write_event(Event::Empty(node)).map_err(|error| invalid(error.to_string()))?;
    }
    writer.write_event(Event::End(BytesEnd::new("country_display_names"))).map_err(|error| invalid(error.to_string()))?;
    Ok(writer.into_inner())
}

pub fn inspect_country_profiles(
    root: &Path,
) -> Result<CanonicalCountryProfileProject, CommandError> {
    let path = root.join(COUNTRY_PROFILES_FILE);
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(CanonicalCountryProfileProject::default())
        }
        Err(error) => {
            return Err(invalid(format!(
                "无法读取国家通用档案元数据：{error}"
            )))
        }
    };
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(invalid("国家通用档案必须是非符号链接普通文件"));
    }
    let canonical_root = fs::canonicalize(root)
        .map_err(|error| invalid(format!("无法规范化国家通用档案根目录：{error}")))?;
    let canonical_path = fs::canonicalize(&path)
        .map_err(|error| invalid(format!("无法规范化国家通用档案文件：{error}")))?;
    if !canonical_path.starts_with(&canonical_root) {
        return Err(invalid("国家通用档案解析到了受管资源根目录之外"));
    }
    if metadata.len() == 0 || metadata.len() > MAX_COUNTRY_PROFILES_BYTES {
        return Err(invalid(format!(
            "国家通用档案大小必须在 1 到 {MAX_COUNTRY_PROFILES_BYTES} 字节之间"
        )));
    }
    let bytes = fs::read(&canonical_path)
        .map_err(|error| invalid(format!("无法读取国家通用档案：{error}")))?;
    let mut project: CanonicalCountryProfileProject = serde_json::from_slice(&bytes)
        .map_err(|error| invalid(format!("国家通用档案 JSON 无效：{error}")))?;
    project.initialized = true;
    normalize_and_validate(&mut project)?;
    Ok(project)
}

pub fn generate_country_profiles(
    project: &CanonicalCountryProfileProject,
) -> Result<GeneratedCountryProfiles, CommandError> {
    let mut normalized = project.clone();
    normalized.initialized = true;
    normalize_and_validate(&mut normalized)?;
    let mut bytes = serde_json::to_vec_pretty(&normalized)
        .map_err(|error| CommandError::internal(format!("国家通用档案编码失败：{error}")))?;
    bytes.push(b'\n');
    if bytes.len() as u64 > MAX_COUNTRY_PROFILES_BYTES {
        return Err(invalid(format!(
            "国家通用档案编码后超过 {MAX_COUNTRY_PROFILES_BYTES} 字节"
        )));
    }
    Ok(GeneratedCountryProfiles {
        project: normalized,
        bytes,
    })
}

pub fn read_verified_country_profiles_file(
    root: &Path,
    expected: &CanonicalCountryProfileProject,
) -> Result<Option<Vec<u8>>, CommandError> {
    if !expected.initialized {
        return Ok(None);
    }
    let actual = inspect_country_profiles(root)?;
    if &actual != expected {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家通用档案文件与注册领域状态不一致",
            false,
        ));
    }
    let path = root.join(COUNTRY_PROFILES_FILE);
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| invalid(format!("无法复检国家通用档案元数据：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(invalid("国家通用档案复检时不再是普通文件"));
    }
    let canonical_root = fs::canonicalize(root)
        .map_err(|error| invalid(format!("无法复检国家通用档案根目录：{error}")))?;
    let canonical_path = fs::canonicalize(&path)
        .map_err(|error| invalid(format!("无法复检国家通用档案文件：{error}")))?;
    if !canonical_path.starts_with(&canonical_root) {
        return Err(invalid("国家通用档案复检时解析到了受管资源根目录之外"));
    }
    let bytes = fs::read(&canonical_path)
        .map_err(|error| invalid(format!("无法读取国家通用档案：{error}")))?;
    Ok(Some(bytes))
}

fn normalize_and_validate(
    project: &mut CanonicalCountryProfileProject,
) -> Result<(), CommandError> {
    if project.version != COUNTRY_PROFILE_SCHEMA_VERSION {
        return Err(invalid(format!(
            "不支持国家通用档案版本 {}，当前仅支持 {}",
            project.version, COUNTRY_PROFILE_SCHEMA_VERSION
        )));
    }
    if project.profiles.len() > MAX_COUNTRY_PROFILES {
        return Err(invalid(format!(
            "国家通用档案最多包含 {MAX_COUNTRY_PROFILES} 个国家"
        )));
    }
    if project.scenario_overrides.len() > MAX_SCENARIO_OVERRIDES {
        return Err(invalid(format!(
            "国家剧本覆盖最多包含 {MAX_SCENARIO_OVERRIDES} 条记录"
        )));
    }

    let mut ids = HashSet::new();
    for profile in &project.profiles {
        validate_country_id(&profile.country.id)?;
        if !ids.insert(profile.country.id.clone()) {
            return Err(invalid(format!(
                "国家通用档案包含重复国家 ID：{}",
                profile.country.id
            )));
        }
        if profile.display_name.chars().count() > 80
            || profile.display_name.chars().any(char::is_control)
        {
            return Err(invalid(format!(
                "国家 {} 的显示名超过 80 个字符或包含控制字符",
                profile.country.id
            )));
        }
        validate_country_strings(&profile.country)?;
    }

    let known_ids = ids;
    let mut override_keys = HashSet::new();
    for override_entry in &mut project.scenario_overrides {
        validate_scenario_file_name(&override_entry.scenario_file_name)?;
        validate_country_id(&override_entry.country_id)?;
        if !known_ids.contains(&override_entry.country_id) {
            return Err(invalid(format!(
                "剧本 {} 的覆盖引用了不存在的国家 {}",
                override_entry.scenario_file_name, override_entry.country_id
            )));
        }
        let key = format!(
            "{}\u{0}{}",
            override_entry.scenario_file_name.to_lowercase(),
            override_entry.country_id
        );
        if !override_keys.insert(key) {
            return Err(invalid(format!(
                "剧本 {} 的国家 {} 覆盖记录重复",
                override_entry.scenario_file_name, override_entry.country_id
            )));
        }
        let fields = override_entry
            .fields
            .iter()
            .copied()
            .collect::<BTreeSet<CountryProfileField>>();
        override_entry.fields = fields.into_iter().collect();
    }

    project
        .profiles
        .sort_by(|left, right| left.country.id.cmp(&right.country.id));
    project.scenario_overrides.sort_by(|left, right| {
        left.scenario_file_name
            .to_lowercase()
            .cmp(&right.scenario_file_name.to_lowercase())
            .then_with(|| left.country_id.cmp(&right.country_id))
    });
    Ok(())
}

fn validate_country_id(value: &str) -> Result<(), CommandError> {
    if value.is_empty()
        || value.len() > 24
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    {
        return Err(invalid(format!(
            "国家 ID {value:?} 只能包含 ASCII 字母、数字、下划线或连字符，且不超过 24 字节"
        )));
    }
    Ok(())
}

fn validate_scenario_file_name(value: &str) -> Result<(), CommandError> {
    if value.is_empty()
        || value.len() > 255
        || value.contains('/')
        || value.contains('\\')
        || value.chars().any(char::is_control)
        || !value.to_ascii_lowercase().ends_with(".xml")
    {
        return Err(invalid(format!("剧本文件名 {value:?} 无效")));
    }
    Ok(())
}

fn validate_country_strings(country: &domain::CanonicalScenarioCountry) -> Result<(), CommandError> {
    if !matches!(country.control_mode.as_str(), "" | "fixed") {
        return Err(invalid("国家控制策略必须为游戏默认或 fixed"));
    }
    for (field, value, maximum) in [
        ("name", country.name.as_str(), 128usize),
        ("label", country.label.as_str(), 256usize),
        ("commander", country.commander.as_str(), 128usize),
        ("ai", country.ai.as_str(), 32usize),
        ("defeated", country.defeated.as_str(), 64usize),
        ("taxFactor", country.tax_factor.as_str(), 32usize),
        ("money", country.money.as_str(), 32usize),
        ("industry", country.industry.as_str(), 32usize),
        ("techLevel", country.tech_level.as_str(), 32usize),
        ("alliance", country.alliance.as_str(), 24usize),
        ("red", country.red.as_str(), 8usize),
        ("green", country.green.as_str(), 8usize),
        ("blue", country.blue.as_str(), 8usize),
        ("alpha", country.alpha.as_str(), 8usize),
    ] {
        if value.len() > maximum || value.chars().any(char::is_control) {
            return Err(invalid(format!(
                "国家 {} 的字段 {field} 超过 {maximum} 字节或包含控制字符",
                country.id
            )));
        }
    }
    Ok(())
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

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_COUNTRY_PROFILES", message, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_country_catalog_keeps_scenario_overrides_on_roundtrip() {
        let mut project = CanonicalCountryProfileProject::default();
        project.profiles = (0..401).map(|id| domain::CanonicalCountryProfile {
            display_name: String::new(), country: domain::CanonicalScenarioCountry::default_for(format!("mod_{id}")),
        }).collect();
        project.scenario_overrides = (0..2925).map(|index| domain::CanonicalCountryScenarioOverride {
            scenario_file_name: format!("conquest_{}.xml", index % 82 + 1),
            country_id: format!("mod_{}", index % 401),
            fields: vec![CountryProfileField::Name, CountryProfileField::Ai, CountryProfileField::Defeated,
                CountryProfileField::Money, CountryProfileField::Industry, CountryProfileField::Alliance,
                CountryProfileField::TaxFactor, CountryProfileField::Alpha],
        }).collect();
        let generated = generate_country_profiles(&project).unwrap();
        assert!(generated.bytes.len() > 512 * 1024);
        let mut reopened: CanonicalCountryProfileProject = serde_json::from_slice(&generated.bytes).unwrap();
        normalize_and_validate(&mut reopened).unwrap();
        assert_eq!(reopened, generated.project);
        reopened.scenario_overrides.push(reopened.scenario_overrides[0].clone());
        assert!(generate_country_profiles(&reopened).is_err());
    }
}
