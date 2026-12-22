use std::{fs, path::Path};
use domain::CommandError;
use serde::{Deserialize, Serialize};
use crate::source_game_ui_preview::{read_source_file, render_country_portrait_source};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CountrySelectSourceContent {
    pub country_id: String,
    pub match_name: String,
    pub title: String,
    pub description: String,
    pub photo_code: String,
    pub flag_code: String,
}

#[derive(Deserialize, Default)]
struct XmlCountries {
    #[serde(rename = "conquest", default)]
    groups: Vec<XmlConquest>,
    #[serde(rename = "country", default)]
    countries: Vec<XmlCountry>,
}
#[derive(Deserialize)]
struct XmlConquest {
    #[serde(rename = "@id", alias = "@value")]
    index: u32,
    #[serde(rename = "country", default)]
    countries: Vec<XmlCountry>,
}
#[derive(Deserialize, Default)]
struct XmlCountry {
    #[serde(rename = "@conquest", default)]
    conquest: u32,
    #[serde(rename = "@id", default)]
    id: String,
    #[serde(rename = "@match_name", default)]
    match_name: String,
    #[serde(rename = "@name", default)]
    title: String,
    #[serde(rename = "@intro", default)]
    description: String,
    #[serde(rename = "@photo", default)]
    photo: String,
    #[serde(rename = "@flag", default)]
    flag: String,
}

pub fn read_country_select_source_content(root: &Path, index: u32) -> Result<Vec<CountrySelectSourceContent>, CommandError> {
    if !(1..=128).contains(&index) { return Err(invalid("征服索引无效")); }
    let file = "ew3_conquest_country.xml";
    match fs::symlink_metadata(root.join(file)) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(invalid(format!("无法读取国家介绍配置：{error}"))),
        Ok(_) => {}
    }
    let bytes = read_source_file(root, file, 2 * 1024 * 1024, "国家介绍配置")?;
    let source = std::str::from_utf8(&bytes).map_err(|_| invalid("国家介绍配置必须使用 UTF-8"))?;
    if source.to_ascii_lowercase().contains("<!doctype") || source.to_ascii_lowercase().contains("<!entity") {
        return Err(invalid("国家介绍配置不允许 DTD 或实体声明"));
    }
    let mut reader = quick_xml::Reader::from_str(source);
    reader.config_mut().trim_text(true);
    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Decl(_) | quick_xml::events::Event::Comment(_)) => continue,
            Ok(quick_xml::events::Event::Start(node) | quick_xml::events::Event::Empty(node))
                if node.name().as_ref() == b"ew3_conquest_country" => break,
            _ => return Err(invalid("国家介绍配置缺少有效的 ew3_conquest_country 根节点")),
        }
    }
    let parsed: XmlCountries = quick_xml::de::from_str(source).map_err(|error| invalid(format!("国家介绍配置解析失败：{error}")))?;
    let countries = parsed.groups.into_iter().filter(|group| group.index == index).flat_map(|group| group.countries)
        .chain(parsed.countries.into_iter().filter(|country| country.conquest == index));
    let contents: Vec<_> = countries.map(|entry| CountrySelectSourceContent {
        country_id: entry.id,
        match_name: entry.match_name,
        title: entry.title,
        description: entry.description.replace("\\n", "\n"),
        photo_code: entry.photo,
        flag_code: entry.flag,
    }).collect();
    if contents.len() > 4096 { return Err(invalid("国家介绍配置超过 4096 项上限")); }
    Ok(contents)
}

pub fn render_country_select_source_portrait(root: &Path, index: u32, id: &str) -> Result<Vec<u8>, CommandError> {
    crate::main_hud::validate_country_content_target(index, id)?;
    let entries = read_country_select_source_content(root, index)?;
    let content = entries.iter().rev().find(|entry| entry.country_id.eq_ignore_ascii_case(id)
        || entry.match_name.eq_ignore_ascii_case(id));
    let code = content.map(|entry| if entry.photo_code.is_empty() { &entry.flag_code } else { &entry.photo_code })
        .filter(|code| !code.is_empty()).map(String::as_str).unwrap_or(id);
    crate::main_hud::validate_country_content_target(index, code)?;
    render_country_portrait_source(root, code, "国家人物图")
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_COUNTRY_SELECT_CONTENT", message, false)
}
