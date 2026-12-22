use std::{collections::{BTreeMap, BTreeSet}, fs, path::Path};

use domain::CommandError;
use quick_xml::{events::Event, Reader, XmlVersion};
use serde_json::json;

struct Node {
    tag: String,
    attributes: BTreeMap<String, String>,
}

impl Node {
    fn attribute(&self, name: &str) -> &str {
        self.attributes.get(name).map(String::as_str).unwrap_or("")
    }
}

fn unavailable(path: &Path, reason: impl Into<String>) -> CommandError {
    let reason = reason.into();
    let file = path.file_name().unwrap_or_default().to_string_lossy();
    CommandError::new(
        "SCENARIO_START_UNAVAILABLE",
        format!("剧本 {file} 无法进入游戏：{reason}"),
        false,
    ).details(json!({ "scenarioFile": file, "reason": reason, "failedPhase": "preparing" }))
}

fn scan_xml(
    path: &Path,
    root: &str,
    mut visit: impl FnMut(&Node, Option<&Node>, usize) -> Result<(), CommandError>,
) -> Result<(), CommandError> {
    let bytes = fs::read(path).map_err(|error| unavailable(path, format!("无法读取文件：{error}")))?;
    let mut reader = Reader::from_reader(bytes.as_slice());
    let mut stack = Vec::<Node>::new();
    let mut root_seen = false;
    let mut version = XmlVersion::Implicit1_0;
    loop {
        let event = reader.read_event().map_err(|error| unavailable(path, format!("XML 格式错误：{error}")))?;
        let empty = matches!(&event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                let tag = String::from_utf8(element.name().as_ref().to_vec())
                    .map_err(|_| unavailable(path, "XML 元素名称编码错误"))?;
                if stack.is_empty() {
                    if root_seen || tag != root {
                        return Err(unavailable(path, format!("应包含唯一的 {root} 根元素")));
                    }
                    root_seen = true;
                }
                let mut attributes = BTreeMap::new();
                for attribute in element.attributes() {
                    let attribute = attribute.map_err(|error| unavailable(path, format!("XML 属性错误：{error}")))?;
                    let name = String::from_utf8(attribute.key.as_ref().to_vec())
                        .map_err(|_| unavailable(path, "XML 属性名称编码错误"))?;
                    let value = attribute.decoded_and_normalized_value(version, reader.decoder())
                        .map_err(|error| unavailable(path, format!("XML 属性值错误：{error}")))?;
                    attributes.insert(name, value.into_owned());
                }
                let node = Node { tag, attributes };
                visit(&node, stack.last(), stack.len())?;
                if !empty { stack.push(node); }
            }
            Event::End(_) => { stack.pop(); }
            Event::Decl(declaration) => {
                version = match declaration.version().as_deref() {
                    Ok(b"1.0") => XmlVersion::Explicit1_0,
                    Ok(b"1.1") => XmlVersion::Explicit1_1,
                    _ => return Err(unavailable(path, "XML 版本声明无效")),
                };
            }
            Event::Eof => {
                return if root_seen && stack.is_empty() { Ok(()) }
                    else { Err(unavailable(path, "XML 内容为空或未完整结束")) };
            }
            _ => {}
        }
    }
}

fn is_faction(alliance: &str) -> bool {
    domain::is_custom_alliance_code(alliance)
        || (alliance.len() == 1 && alliance.as_bytes()[0].is_ascii_lowercase()
            && alliance != "d" && alliance != "n")
}

fn validate_campaign(path: &Path) -> Result<(), CommandError> {
    let mut countries = BTreeSet::new();
    let mut players = BTreeSet::new();
    let mut owners = BTreeSet::new();
    scan_xml(path, "battle", |node, parent, depth| {
        if depth != 2 { return Ok(()); }
        let list = parent.filter(|parent| parent.tag == "list").map(|parent| parent.attribute("name"));
        match (node.tag.as_str(), list) {
            ("country", Some("country")) => {
                let id = node.attribute("id");
                if id.is_empty() || node.attribute("name").is_empty() || !countries.insert(id.to_owned()) {
                    return Err(unavailable(path, "国家代码或资源名称为空，或存在重复国家代码。请检查剧本国家属性。"));
                }
                if node.attribute("ai").trim() == "0" && is_faction(node.attribute("alliance")) {
                    players.insert(id.to_owned());
                }
            }
            ("area", Some("area")) if node.attribute("id").parse::<u32>().is_ok() => {
                owners.insert(node.attribute("country").to_owned());
            }
            _ => {}
        }
        Ok(())
    })?;
    if players.is_empty() {
        return Err(unavailable(path, "没有可用的玩家国家。在「地图 → 国家属性」将至少一个参战国家的「控制方」设为「玩家控制」，并为其分配地块；中立国家不能作为玩家。"));
    }
    if players.is_disjoint(&owners) {
        return Err(unavailable(path, format!("玩家国家（{}）没有有效的所属地块。请在地图上设置地块归属后重新构建。", players.into_iter().collect::<Vec<_>>().join("、"))));
    }
    Ok(())
}

pub(super) fn validate(assets: &Path) -> Result<(), CommandError> {
    let catalog = assets.join("battlelist.xml");
    match fs::metadata(&catalog) {
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(unavailable(&catalog, format!("无法读取目录：{error}"))),
    }
    let mut scenarios = BTreeSet::new();
    scan_xml(&catalog, "battlelist", |node, parent, depth| {
        if depth != 1 || node.tag != "battle" || parent.is_none_or(|parent| parent.tag != "battlelist") { return Ok(()); }
        let parts = node.attribute("name").split_whitespace().collect::<Vec<_>>();
        
        if parts.len() == 2 && matches!(parts[0], "axis" | "allies" | "axisplus" | "alliesplus") {
            let level = parts[1].parse::<u32>().ok().filter(|level| *level > 0)
                .ok_or_else(|| unavailable(&catalog, format!("战役入口 {} 的关卡编号无效", node.attribute("name"))))?;
            scenarios.insert(format!("battle_{}{level}.xml", parts[0]));
        }
        Ok(())
    })?;
    for file in scenarios { validate_campaign(&assets.join(file))?; }
    Ok(())
}
