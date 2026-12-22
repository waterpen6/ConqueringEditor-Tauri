use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::ErrorKind,
    path::Path,
};

use domain::{
    CanonicalAreaType, CanonicalBattleDialogue, CanonicalConstruction, CanonicalConstructionKind,
    CanonicalDiplomacyBetrayalPolicy, CanonicalDiplomacyRelation, CanonicalDiplomacyRelationState,
    CanonicalDiplomacyRules, CanonicalInstallation, CanonicalScenario, CanonicalScenarioArea,
    CanonicalScenarioArmy, CanonicalScenarioCountry, CanonicalScenarioMaintenanceRules,
    CanonicalScenarioMode, CanonicalScenarioRuleInheritance, CanonicalScenarioTaxMode,
    CanonicalScenarioTaxOverride, CanonicalScenarioTaxRules, CommandError,
    MAX_NATIVE_AREA_COUNT, MAX_NATIVE_AREA_ID,
};
use quick_xml::{
    events::{BytesEnd, BytesStart, Event},
    Reader, Writer,
};
use sha2::{Digest, Sha256};

use crate::scenario_runtime::{
    inspect_scenario_area_enable_state_file, inspect_scenario_runtime,
    read_scenario_map_area_evidence, ScenarioRuntimeEvidenceContract, ScenarioRuntimeFileContract,
    ScenarioRuntimeStateFile,
};

const MAX_SCENARIO_BYTES: u64 = 64 * 1024 * 1024;
const MAX_SCENARIO_ELEMENTS: usize = 250_000;
const MAX_SCENARIO_DEPTH: usize = 64;
const MAX_SCENARIO_AREAS: usize = MAX_NATIVE_AREA_COUNT as usize;
const MAX_SCENARIO_COUNTRIES: usize = 1_000;
const MAX_AREA_ARMIES: usize = 4;
const MAX_BATTLE_DIALOGUES: usize = 1_000;
const MAX_DIALOGUE_NUMBER: u32 = 1_000_000;
const MAX_DIALOGUE_COMMANDER_BYTES: usize = 64;
const MAX_INLINE_DIALOGUE_BYTES: usize = 127;
const MAX_DIPLOMACY_RELATIONS: usize = 499_500;
const MAX_SCENARIO_TAX_OVERRIDES: usize = MAX_NATIVE_AREA_COUNT as usize;
const MAX_RUNTIME_COUNTRY_ID_BYTES: usize = 7;
const MAX_RUNTIME_COUNTRY_RESOURCE_KEY_BYTES: usize = 7;
const MAX_RUNTIME_COUNTRY_COMMANDER_BYTES: usize = 19;
const MAX_RUNTIME_TECH_LEVEL: u64 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioXmlContract {
    pub file_name: String,
    pub sha256: String,
    pub runtime_evidence: ScenarioRuntimeEvidenceContract,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioXmlInspection {
    pub contract: ScenarioXmlContract,
    pub scenario: CanonicalScenario,
    pub world_wrap_eligibility: domain::ScenarioWorldWrapEligibility,
    pub area_enable_state: Option<domain::ScenarioAreaEnableState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacyMapScenarioInspection {
    pub file_name: String,
    pub map_id: u32,
    pub areas_enable: Option<String>,
    pub referenced_area_ids: BTreeSet<u32>,
    pub area_enable_state: Option<domain::ScenarioAreaEnableState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioXmlStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

pub const SCENARIO_TEMPLATE_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedScenarioTemplate {
    pub template_version: u32,
    pub scenario: CanonicalScenario,
    pub xml: ScenarioXmlStateFile,
    pub runtime_files: Vec<ScenarioRuntimeStateFile>,
    pub map_area_contract: ScenarioRuntimeFileContract,
    pub area_enable_state: domain::ScenarioAreaEnableState,
}

pub fn is_scenario_xml_file_name(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    let Some(stem) = lower.strip_suffix(".xml") else {
        return false;
    };
    if let Some(index) = stem.strip_prefix("conquest_") {
        return !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit());
    }
    let Some(suffix) = stem.strip_prefix("battle_") else {
        return false;
    };
    let split = suffix
        .bytes()
        .position(|byte| byte.is_ascii_digit())
        .unwrap_or(suffix.len());
    split > 0
        && split < suffix.len()
        && suffix[..split]
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'-')
        && suffix[split..].bytes().all(|byte| byte.is_ascii_digit())
}

pub fn generate_scenario_template_v1(
    assets_root: &Path,
    file_name: &str,
    mode: CanonicalScenarioMode,
    map_id: u32,
) -> Result<GeneratedScenarioTemplate, CommandError> {
    if !is_scenario_xml_file_name(file_name)
        || file_name != file_name.to_ascii_lowercase()
        || !file_name.ends_with(".xml")
        || scenario_mode(file_name)? != mode
    {
        return Err(template_blocked(
            "场景模板文件名必须是与模式一致的小写 conquest_数字.xml 或 battle_系列数字.xml",
        ));
    }
    let map_evidence = read_scenario_map_area_evidence(assets_root, map_id)?;
    let stem = file_name
        .strip_suffix(".xml")
        .expect("前面已经验证小写 XML 扩展名");
    let areas_enable = format!("{stem}.bin");
    let dialogue = "\t<list name=\"dialogue\">\n\t</list>\n";
    let bytes = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<battle map=\"{map_id}\" areasenable=\"{areas_enable}\">\n\t<list name=\"country\">\n\t</list>\n{dialogue}\t<list name=\"area\">\n\t</list>\n</battle>\n"
    )
    .into_bytes();
    let scenario = parse_scenario_xml(&bytes, file_name)?;
    if scenario.mode != mode
        || scenario.map_id != map_id
        || scenario.areas_enable.as_deref() != Some(areas_enable.as_str())
        || scenario.world_wrap
        || scenario.rule_inheritance
            != (CanonicalScenarioRuleInheritance {
                world_wrap: true,
                maintenance_money: true,
                maintenance_industry: true,
            })
        || scenario.maintenance != CanonicalScenarioMaintenanceRules::default()
        || scenario.tax_rules != CanonicalScenarioTaxRules::default()
        || !scenario.dialogues.is_empty()
        || scenario.diplomacy.is_some()
        || !scenario.countries.is_empty()
        || !scenario.areas.is_empty()
    {
        return Err(working_copy_error(
            "版本化场景模板重新解析后的领域状态与固定默认值不一致",
        ));
    }

    let area_count = map_evidence.area_count;
    let mut enable_bytes = Vec::with_capacity(4 + area_count as usize);
    enable_bytes.extend_from_slice(
        &i32::try_from(area_count)
            .map_err(|_| template_blocked("地图地块数量无法写入 i32 运行表头"))?
            .to_le_bytes(),
    );
    enable_bytes.resize(4 + area_count as usize, 0);
    let area_enable_state = domain::ScenarioAreaEnableState {
        file_name: areas_enable.clone(),
        area_count,
        enabled_area_count: 0,
        enabled_areas: vec![false; area_count as usize],
    };
    let mut runtime_files = vec![
        ScenarioRuntimeStateFile {
            relative_path: areas_enable,
            bytes: enable_bytes,
        },
        map_evidence.state_file,
    ];
    runtime_files.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
    Ok(GeneratedScenarioTemplate {
        template_version: SCENARIO_TEMPLATE_VERSION,
        scenario,
        xml: ScenarioXmlStateFile {
            relative_path: file_name.into(),
            bytes,
        },
        runtime_files,
        map_area_contract: map_evidence.contract,
        area_enable_state,
    })
}

pub fn scenario_owned_source_fingerprint(
    root: &Path,
    file_name: &str,
    areas_enable: &str,
) -> Result<String, CommandError> {
    if !is_scenario_xml_file_name(file_name)
        || !is_safe_owned_file_name(areas_enable, ".bin")
        || file_name.eq_ignore_ascii_case(areas_enable)
    {
        return Err(template_blocked(
            "场景来源指纹只接受一个规范场景 XML 和一个安全地块启用 BIN 文件名",
        ));
    }
    let metadata = fs::symlink_metadata(root)
        .map_err(|error| invalid(format!("无法读取场景来源根目录：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(invalid("场景来源根目录必须是非链接目录"));
    }
    let root = fs::canonicalize(root)
        .map_err(|error| invalid(format!("无法规范化场景来源根目录：{error}")))?;
    let mut hasher = Sha256::new();
    hasher.update(b"scenario-owned-source/v1\0");
    let mut files = [
        (file_name, MAX_SCENARIO_BYTES),
        (areas_enable, 4 + u64::from(MAX_NATIVE_AREA_COUNT)),
    ];
    files.sort_by(|left, right| left.0.cmp(right.0));
    for (name, maximum_bytes) in files {
        hasher.update((name.len() as u32).to_le_bytes());
        hasher.update(name.as_bytes());
        let path = root.join(name);
        let before = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                hasher.update([0]);
                continue;
            }
            Err(error) => {
                return Err(invalid(format!("无法读取场景来源文件 {name}：{error}")));
            }
        };
        if is_link_like(&before) || !before.is_file() || before.len() > maximum_bytes {
            return Err(invalid(format!(
                "场景来源文件 {name} 必须是安全大小内的非链接普通文件"
            )));
        }
        let canonical = fs::canonicalize(&path)
            .map_err(|error| invalid(format!("无法规范化场景来源文件 {name}：{error}")))?;
        if canonical.parent() != Some(root.as_path()) {
            return Err(invalid(format!("场景来源文件 {name} 越出受控根目录")));
        }
        let bytes = fs::read(&canonical)
            .map_err(|error| invalid(format!("无法读取场景来源文件 {name}：{error}")))?;
        let after = fs::symlink_metadata(&path)
            .map_err(|error| invalid(format!("无法复检场景来源文件 {name}：{error}")))?;
        let after_canonical = fs::canonicalize(&path).map_err(|error| {
            invalid(format!("无法复检场景来源文件 {name} 路径：{error}"))
        })?;
        if is_link_like(&after)
            || !after.is_file()
            || after.len() != before.len()
            || after.len() != bytes.len() as u64
            || after_canonical != canonical
        {
            return Err(working_copy_error(format!(
                "场景来源文件 {name} 在指纹读取期间发生变化"
            )));
        }
        hasher.update([1]);
        hasher.update((bytes.len() as u64).to_le_bytes());
        hasher.update(&bytes);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

pub fn inspect_scenario_xml(path: &Path) -> Result<ScenarioXmlInspection, CommandError> {
    inspect_scenario_xml_inner(path, false).map(|(inspection, _)| inspection)
}

pub fn inspect_scenario_profile_countries(path: &Path) -> Result<Vec<CanonicalScenarioCountry>, CommandError> {
    if !path.file_name().and_then(|name| name.to_str()).is_some_and(is_legacy_map_scenario_file_name) {
        return Ok(inspect_scenario_xml(path)?.scenario.countries);
    }
    inspect_legacy_map_scenario_xml(path)?;
    let bytes = fs::read(path).map_err(|error| invalid(format!("无法读取旧式国家资料：{error}")))?;
    let mut reader = Reader::from_reader(bytes.as_slice());
    let mut depth = 0usize;
    let mut country_list = false;
    let mut countries = Vec::new();
    let mut ids = BTreeSet::new();
    loop {
        match reader.read_event().map_err(|error| invalid(error.to_string()))? {
            event @ (Event::Start(_) | Event::Empty(_)) => {
                let empty = matches!(event, Event::Empty(_));
                let mut node = match event { Event::Start(node) | Event::Empty(node) => node, _ => unreachable!() };
                if depth == 1 && node.name().as_ref() == b"list" {
                    country_list = attributes(&reader, &node)?.get("name").is_some_and(|name| name == "country");
                }
                if node.name().as_ref() == b"country" && (depth == 1 || (depth == 2 && country_list)) {
                    if depth == 1 {
                        let values = attributes(&reader, &node)?;
                        if !values.contains_key("id") {
                            let id = required_text(&values, "name", 128)?;
                            node.push_attribute(("id", id.as_str()));
                        }
                    }
                    push_country(&reader, &node, &mut countries, &mut ids)?;
                }
                if !empty { depth += 1; }
            }
            Event::End(_) => {
                depth = depth.checked_sub(1).ok_or_else(|| invalid("旧式国家资料结束标签不平衡"))?;
                if depth == 1 { country_list = false; }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(countries)
}

pub fn inspect_scenario_xml_for_map_compatibility(
    path: &Path,
) -> Result<(ScenarioXmlInspection, bool), CommandError> {
    inspect_scenario_xml_inner(path, true)
}

fn inspect_scenario_xml_inner(
    path: &Path,
    inspect_reference_surface: bool,
) -> Result<(ScenarioXmlInspection, bool), CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| invalid(format!("无法读取场景 XML：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid("场景 XML 必须是普通文件"));
    }
    if metadata.len() > MAX_SCENARIO_BYTES {
        return Err(invalid("场景 XML 超过 16 MiB 安全上限"));
    }
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| is_scenario_xml_file_name(name) || name.eq_ignore_ascii_case("tutorails.xml"))
        .ok_or_else(|| invalid("场景文件名必须匹配 conquest_数字.xml 或 battle_系列数字.xml"))?
        .to_owned();
    let bytes = fs::read(path).map_err(|error| invalid(format!("无法读取场景 XML：{error}")))?;
    let scenario = parse_scenario_xml(&bytes, &file_name)?;
    let source_extensions_present = inspect_reference_surface
        && scenario_source_extensions_present(&bytes)?;
    let runtime = inspect_scenario_runtime(path, &scenario)?;
    Ok((
        ScenarioXmlInspection {
            contract: ScenarioXmlContract {
                file_name,
                sha256: sha256_hex(&bytes),
                runtime_evidence: runtime.contract,
            },
            scenario,
            world_wrap_eligibility: runtime.eligibility,
            area_enable_state: runtime.area_enable_state,
        },
        source_extensions_present,
    ))
}

pub fn is_legacy_map_scenario_file_name(value: &str) -> bool {
    matches!(value.to_ascii_lowercase().as_str(), "conquest.xml" | "tutorails.xml")
}

pub fn is_legacy_tutorial_script_file_name(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.starts_with("tutorails_script")
        && lower.ends_with(".xml")
        && is_safe_owned_file_name(&lower, ".xml")
}

pub fn inspect_legacy_map_scenario_xml(
    path: &Path,
) -> Result<LegacyMapScenarioInspection, CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| invalid(format!("无法读取旧式地图剧本 XML：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid("旧式地图剧本 XML 必须是普通文件"));
    }
    if metadata.len() > MAX_SCENARIO_BYTES {
        return Err(invalid("旧式地图剧本 XML 超过 16 MiB 安全上限"));
    }
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| is_legacy_map_scenario_file_name(name))
        .ok_or_else(|| invalid("旧式地图剧本文件名必须是 conquest.xml 或 tutorails.xml"))?
        .to_owned();
    let bytes = fs::read(path)
        .map_err(|error| invalid(format!("无法读取旧式地图剧本 XML：{error}")))?;
    let source_extensions_present = if file_name.eq_ignore_ascii_case("tutorails.xml") {
        let root = path.parent().ok_or_else(|| invalid("旧式地图剧本 XML 缺少父目录"))?;
        let fuxing = root.join("armydef.xml").try_exists().map_err(|error| invalid(error.to_string()))?
            && crate::inspect_army_definitions(root)?.runtime_profile.as_deref() == Some("fuxing-v1");
        scenario_reference_extensions_present(&bytes, fuxing)?
    } else {
        legacy_conquest_source_extensions_present(&bytes)?
    };
    if source_extensions_present {
        return Err(invalid(
            "旧式地图剧本包含未建模节点或属性，无法证明其中没有旧地图引用",
        ));
    }
    let (map_id, areas_enable, referenced_area_ids) =
        parse_legacy_map_scenario_references(&bytes)?;
    let area_enable_state = match areas_enable.as_deref() {
        None => None,
        Some(file_name) if !is_safe_owned_file_name(file_name, ".bin") => {
            return Err(invalid("旧式地图剧本引用了不安全的 areasenable 文件名"));
        }
        Some(file_name) => {
            let root = path
                .parent()
                .ok_or_else(|| invalid("旧式地图剧本 XML 缺少父目录"))?;
            inspect_scenario_area_enable_state_file(&root.join(file_name))?
        }
    };
    Ok(LegacyMapScenarioInspection {
        file_name,
        map_id,
        areas_enable,
        referenced_area_ids,
        area_enable_state,
    })
}

pub fn inspect_legacy_tutorial_script_xml(
    path: &Path,
) -> Result<BTreeSet<u32>, CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| invalid(format!("无法读取旧式教程脚本 XML：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid("旧式教程脚本 XML 必须是普通文件"));
    }
    if metadata.len() > MAX_SCENARIO_BYTES {
        return Err(invalid("旧式教程脚本 XML 超过 16 MiB 安全上限"));
    }
    path.file_name()
        .and_then(|name| name.to_str())
        .filter(|name| is_legacy_tutorial_script_file_name(name))
        .ok_or_else(|| invalid("旧式教程脚本文件名必须匹配 tutorails_script*.xml"))?;
    let bytes = fs::read(path)
        .map_err(|error| invalid(format!("无法读取旧式教程脚本 XML：{error}")))?;
    let source = std::str::from_utf8(&bytes)
        .map_err(|_| invalid("旧式教程脚本 XML 必须使用 UTF-8 编码"))?;
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let lower = source.to_ascii_lowercase();
    if lower.contains("<!doctype") || lower.contains("<!entity") {
        return Err(invalid("旧式教程脚本 XML 包含不允许的声明"));
    }

    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut depth = 0usize;
    let mut element_count = 0usize;
    let mut root_seen = false;
    let mut root_closed = false;
    let mut referenced_area_ids = BTreeSet::new();
    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法解析旧式教程脚本 XML：{error}")))?;
        match event {
            event @ (Event::Start(_) | Event::Empty(_)) => {
                let empty = matches!(&event, Event::Empty(_));
                let start = match event {
                    Event::Start(start) | Event::Empty(start) => start,
                    _ => return Err(invalid("XML 事件类型无效")),
                };
                if root_closed || depth >= MAX_SCENARIO_DEPTH {
                    return Err(invalid("旧式教程脚本 XML 包含多个根节点或嵌套过深"));
                }
                element_count = element_count.saturating_add(1);
                if element_count > MAX_SCENARIO_ELEMENTS {
                    return Err(invalid("旧式教程脚本 XML 元素数量超过安全上限"));
                }
                let values = attributes(&reader, &start)?;
                if depth == 0 {
                    if root_seen || start.name().as_ref() != b"script" {
                        return Err(invalid("旧式教程脚本 XML 必须只有一个 script 根节点"));
                    }
                    if !values.is_empty() {
                        return Err(invalid(
                            "旧式教程脚本的 script 根节点包含未建模属性",
                        ));
                    }
                    root_seen = true;
                    if empty {
                        root_closed = true;
                    }
                } else {
                    if depth != 1 || !matches!(start.name().as_ref(), b"cmd" | b"cdm") {
                        return Err(invalid("旧式教程脚本包含未建模元素"));
                    }
                    let command = values
                        .get("name")
                        .map(String::as_str)
                        .ok_or_else(|| invalid("旧式教程脚本命令缺少必需 name 属性"))?;
                    validate_legacy_tutorial_command(command, &values)?;
                    if matches!(command, "moveto area" | "sel area") {
                        let value = values.get("id").ok_or_else(|| {
                            invalid("旧式教程脚本的地块命令缺少必需 id 属性")
                        })?;
                        let area_id = value.parse::<u32>().map_err(|_| {
                            invalid("旧式教程脚本的地块命令 id 必须是非负整数")
                        })?;
                        referenced_area_ids.insert(area_id);
                    }
                }
                if !empty {
                    depth += 1;
                }
            }
            Event::End(end) => {
                if depth == 0 {
                    return Err(invalid("旧式教程脚本 XML 包含多余的结束节点"));
                }
                depth -= 1;
                if depth == 0 {
                    if end.name().as_ref() != b"script" {
                        return Err(invalid("旧式教程脚本 XML 根节点闭合无效"));
                    }
                    root_closed = true;
                }
            }
            Event::Text(text) => {
                let text = text
                    .decode()
                    .map_err(|error| invalid(format!("无法解码旧式教程脚本文本：{error}")))?;
                if !text.trim().is_empty() {
                    return Err(invalid("旧式教程脚本 XML 包含未建模文本内容"));
                }
            }
            Event::CData(cdata) if !cdata.as_ref().is_empty() => {
                return Err(invalid("旧式教程脚本 XML 包含未建模 CDATA"));
            }
            Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(invalid("旧式教程脚本 XML 包含不允许的实体"));
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if depth != 0 || !root_seen || !root_closed {
        return Err(invalid("旧式教程脚本 XML 缺少完整的 script 根节点"));
    }
    Ok(referenced_area_ids)
}

pub fn inspect_conquest_country_bindings_xml(
    path: &Path,
) -> Result<BTreeSet<u32>, CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| invalid(format!("无法读取征服国家绑定 XML：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid("征服国家绑定 XML 必须是普通文件"));
    }
    if metadata.len() > MAX_SCENARIO_BYTES {
        return Err(invalid("征服国家绑定 XML 超过 16 MiB 安全上限"));
    }
    path.file_name()
        .and_then(|name| name.to_str())
        .filter(|name| *name == "ew3_conquest_country.xml")
        .ok_or_else(|| invalid("征服国家绑定文件必须精确命名为 ew3_conquest_country.xml"))?;
    let bytes = fs::read(path)
        .map_err(|error| invalid(format!("无法读取征服国家绑定 XML：{error}")))?;
    let source = std::str::from_utf8(&bytes)
        .map_err(|_| invalid("征服国家绑定 XML 必须使用 UTF-8 编码"))?;
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let lower = source.to_ascii_lowercase();
    if lower.contains("<!doctype") || lower.contains("<!entity") {
        return Err(invalid("征服国家绑定 XML 包含不允许的声明"));
    }

    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut stack = Vec::<Vec<u8>>::new();
    let mut element_count = 0usize;
    let mut root_seen = false;
    let mut root_closed = false;
    let mut conquest_ids = BTreeSet::new();
    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法解析征服国家绑定 XML：{error}")))?;
        match event {
            event @ (Event::Start(_) | Event::Empty(_)) => {
                let empty = matches!(&event, Event::Empty(_));
                let start = match event {
                    Event::Start(start) | Event::Empty(start) => start,
                    _ => return Err(invalid("XML 事件类型无效")),
                };
                let depth = stack.len();
                if root_closed || depth >= MAX_SCENARIO_DEPTH {
                    return Err(invalid("征服国家绑定 XML 包含多个根节点或嵌套过深"));
                }
                element_count = element_count.saturating_add(1);
                if element_count > MAX_SCENARIO_ELEMENTS {
                    return Err(invalid("征服国家绑定 XML 元素数量超过安全上限"));
                }
                let values = attributes(&reader, &start)?;
                match depth {
                    0 => {
                        if root_seen || start.name().as_ref() != b"ew3_conquest_country" {
                            return Err(invalid(
                                "征服国家绑定 XML 必须只有一个 ew3_conquest_country 根节点",
                            ));
                        }
                        if !values.is_empty() {
                            return Err(invalid("征服国家绑定根节点包含未建模属性"));
                        }
                        root_seen = true;
                    }
                    1 if start.name().as_ref() == b"conquest" => {
                        if values.keys().any(|name| name != "id") {
                            return Err(invalid("征服国家绑定的 conquest 节点包含未建模属性"));
                        }
                        let id = values
                            .get("id")
                            .ok_or_else(|| invalid("征服国家绑定的 conquest 节点缺少 id"))?
                            .parse::<u32>()
                            .map_err(|_| invalid("征服国家绑定的 conquest.id 必须是正整数"))?;
                        if id == 0 || id > 9_999 || !conquest_ids.insert(id) {
                            return Err(invalid(format!(
                                "征服国家绑定包含越界或重复的 conquest.id={id}"
                            )));
                        }
                    }
                    2 if start.name().as_ref() == b"country" => {
                        const COUNTRY_ATTRIBUTES: [&str; 8] = [
                            "id",
                            "match_name",
                            "name",
                            "flag",
                            "photo",
                            "stars",
                            "intro",
                            "intro_key",
                        ];
                        if let Some(attribute) = values
                            .keys()
                            .find(|name| !COUNTRY_ATTRIBUTES.contains(&name.as_str()))
                        {
                            return Err(invalid(format!(
                                "征服国家绑定的 country 节点包含未建模属性 {attribute:?}"
                            )));
                        }
                        if !values
                            .get("id")
                            .or_else(|| values.get("match_name"))
                            .is_some_and(|value| !value.trim().is_empty())
                        {
                            return Err(invalid(
                                "征服国家绑定的 country 节点必须提供 id 或 match_name",
                            ));
                        }
                    }
                    _ => return Err(invalid("征服国家绑定 XML 包含未建模元素")),
                }
                if empty {
                    if depth == 0 {
                        root_closed = true;
                    }
                } else {
                    stack.push(start.name().as_ref().to_vec());
                }
            }
            Event::End(end) => {
                let Some(start_name) = stack.pop() else {
                    return Err(invalid("征服国家绑定 XML 包含多余的结束节点"));
                };
                if start_name.as_slice() != end.name().as_ref() {
                    return Err(invalid("征服国家绑定 XML 的结束节点不匹配"));
                }
                if stack.is_empty() {
                    root_closed = true;
                }
            }
            Event::Text(text) => {
                let text = text
                    .decode()
                    .map_err(|error| invalid(format!("无法解码征服国家绑定文本：{error}")))?;
                if !text.trim().is_empty() {
                    return Err(invalid("征服国家绑定 XML 包含未建模文本内容"));
                }
            }
            Event::CData(cdata) if !cdata.as_ref().is_empty() => {
                return Err(invalid("征服国家绑定 XML 包含未建模 CDATA"));
            }
            Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(invalid("征服国家绑定 XML 包含不允许的实体"));
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !stack.is_empty() || !root_seen || !root_closed {
        return Err(invalid(
            "征服国家绑定 XML 缺少完整的 ew3_conquest_country 根节点",
        ));
    }
    Ok(conquest_ids)
}

fn scenario_source_extensions_present(bytes: &[u8]) -> Result<bool, CommandError> {
    scenario_reference_extensions_present(bytes, false)
}

fn scenario_reference_extensions_present(bytes: &[u8], fuxing_scalars: bool) -> Result<bool, CommandError> {
    let source = std::str::from_utf8(bytes)
        .map_err(|_| invalid("场景 XML 必须使用 UTF-8 编码"))?;
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut depth = 0usize;
    let mut current_list = None;
    let mut extensions_present = false;

    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法检查场景 XML 扩展：{error}")))?;
        match event {
            Event::Start(start) => {
                let mut values = attributes(&reader, &start)?;
                if fuxing_scalars { exclude_fuxing_reference_scalars(start.name().as_ref(), depth, current_list, &mut values); }
                extensions_present |= scenario_element_has_extensions(
                    start.name().as_ref(),
                    depth,
                    current_list,
                    &values,
                );
                if depth == 1 && start.name().as_ref() == b"list" {
                    current_list = scenario_surface_list_kind(&values);
                }
                depth = depth.saturating_add(1);
            }
            Event::Empty(start) => {
                let mut values = attributes(&reader, &start)?;
                if fuxing_scalars { exclude_fuxing_reference_scalars(start.name().as_ref(), depth, current_list, &mut values); }
                extensions_present |= scenario_element_has_extensions(
                    start.name().as_ref(),
                    depth,
                    current_list,
                    &values,
                );
            }
            Event::End(end) => {
                if depth == 0 {
                    return Err(invalid("场景 XML 的结束标签不平衡"));
                }
                depth -= 1;
                if depth == 1 && end.name().as_ref() == b"list" {
                    current_list = None;
                }
            }
            Event::Text(text) => {
                let text = text
                    .decode()
                    .map_err(|error| invalid(format!("无法检查场景 XML 文本：{error}")))?;
                extensions_present |= !text.trim().is_empty();
            }
            Event::CData(cdata) => {
                extensions_present |= !cdata.as_ref().is_empty();
            }
            Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(invalid("场景 XML 包含不允许的 DTD 或实体引用"));
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(extensions_present)
}

fn exclude_fuxing_reference_scalars(name: &[u8], depth: usize, list: Option<ListKind>, values: &mut BTreeMap<String, String>) {
    
    
    let fields: &[&str] = match (depth, list, name) {
        (2, Some(ListKind::Country), b"country") => &["oil"],
        (2, Some(ListKind::Area), b"area") => &["commoditytype", "fun", "taxrate", "people"],
        (3, Some(ListKind::Area), b"army") => &["designation", "organization"],
        _ => &[],
    };
    for field in fields {
        if values.get(*field).is_some_and(|value| value.parse::<i32>().is_ok()) { values.remove(*field); }
    }
}

fn scenario_surface_list_kind(values: &BTreeMap<String, String>) -> Option<ListKind> {
    match values.get("name").map(String::as_str) {
        Some("country") => Some(ListKind::Country),
        Some("area") => Some(ListKind::Area),
        Some("dialogue") => Some(ListKind::Dialogue),
        Some("diplomacy") => Some(ListKind::Diplomacy),
        Some("tax") => Some(ListKind::Tax),
        _ => None,
    }
}

fn scenario_element_has_extensions(
    name: &[u8],
    depth: usize,
    current_list: Option<ListKind>,
    values: &BTreeMap<String, String>,
) -> bool {
    match depth {
        0 => {
            name != b"battle"
                || attributes_have_unmodeled_names(
                    values,
                    &[
                        "map",
                        "areasenable",
                        "worldWrap",
                        "wrap",
                        "maintenanceMoneyEnabled",
                        "maintenanceMoneyRate",
                        "maintenanceEnabled",
                        "maintenanceRate",
                        "maintenance",
                        "maintenanceIndustryEnabled",
                        "maintenanceIndustryRate",
                        "taxMode",
                        "editorArmyIdentity",
                    ],
                ) || values.get("editorArmyIdentity").is_some_and(|value| value != "stable-v1")
        }
        1 => {
            if name != b"list" {
                return true;
            }
            match scenario_surface_list_kind(values) {
                Some(ListKind::Diplomacy) => attributes_have_unmodeled_names(
                    values,
                    &[
                        "name",
                        "enabled",
                        "allowAlliedAttack",
                        "betrayalPolicy",
                        "allowAlliedOccupation",
                        "alliedOccupationPolicy",
                    ],
                ),
                Some(_) => attributes_have_unmodeled_names(values, &["name"]),
                None => true,
            }
        }
        2 => match current_list {
            Some(ListKind::Country) => {
                name != b"country"
                    || attributes_have_unmodeled_names(
                        values,
                        &country_rewrite::COUNTRY_ATTRIBUTE_NAMES,
                    )
            }
            Some(ListKind::Area) => {
                name != b"area"
                    || attributes_have_unmodeled_names(
                        values,
                        &["id", "country", "construction", "level", "installation"],
                    )
            }
            Some(ListKind::Dialogue) => {
                name != b"dialogue"
                    || attributes_have_unmodeled_names(
                        values,
                        &["commander", "text", "index", "atround", "left"],
                    )
            }
            Some(ListKind::Diplomacy) => {
                name != b"relation"
                    || attributes_have_unmodeled_names(values, &["from", "to", "state"])
            }
            Some(ListKind::Tax) => {
                name != b"area"
                    || attributes_have_unmodeled_names(
                        values,
                        &["id", "type", "tax", "industry"],
                    )
            }
            _ => true,
        },
        3 if current_list == Some(ListKind::Area) => {
            name != b"army"
                || values.get("editorHpMode").is_some_and(|value| value != "absolute-v1")
                || attributes_have_unmodeled_names(
                    values,
                    &[
                        "type",
                        "displayName",
                        "displayname",
                        "editorInstanceId",
                        "editorHpMode",
                        "level",
                        "cards",
                        "movement",
                        "strength",
                        "hp",
                        "currenthp",
                        "maxhp",
                        "maxHp",
                        "minatk",
                        "minAttack",
                        "maxatk",
                        "maxAttack",
                        "exp",
                        "active",
                        "direction",
                        "morale",
                        "moraleupturn",
                        "moraleUpTurn",
                    ],
                )
        }
        _ => true,
    }
}

fn legacy_conquest_source_extensions_present(bytes: &[u8]) -> Result<bool, CommandError> {
    let source = std::str::from_utf8(bytes)
        .map_err(|_| invalid("旧式征服 XML 必须使用 UTF-8 编码"))?;
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut depth = 0usize;
    let mut extensions_present = false;

    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法检查旧式征服 XML 扩展：{error}")))?;
        match event {
            event @ (Event::Start(_) | Event::Empty(_)) => {
                let empty = matches!(&event, Event::Empty(_));
                let start = match event {
                    Event::Start(start) | Event::Empty(start) => start,
                    _ => return Err(invalid("XML 事件类型无效")),
                };
                let values = attributes(&reader, &start)?;
                extensions_present |= match depth {
                    0 => {
                        empty
                            || start.name().as_ref() != b"battle"
                            || attributes_have_unmodeled_names(
                                &values,
                                &["name", "map", "areasenable"],
                            )
                    }
                    1 if start.name().as_ref() == b"country" => {
                        attributes_have_unmodeled_names(&values, &["name", "ai", "money"])
                    }
                    2 if start.name().as_ref() == b"area" => {
                        !values.contains_key("id")
                            || attributes_have_unmodeled_names(&values, &["id", "army"])
                    }
                    _ => true,
                };
                if !empty {
                    depth = depth.saturating_add(1);
                }
            }
            Event::End(_) => {
                if depth == 0 {
                    return Err(invalid("旧式征服 XML 的结束标签不平衡"));
                }
                depth -= 1;
            }
            Event::Text(text) => {
                let text = text
                    .decode()
                    .map_err(|error| invalid(format!("无法检查旧式征服 XML 文本：{error}")))?;
                extensions_present |= !text.trim().is_empty();
            }
            Event::CData(cdata) => {
                extensions_present |= !cdata.as_ref().is_empty();
            }
            Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(invalid("旧式征服 XML 包含不允许的 DTD 或实体引用"));
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(extensions_present)
}

fn attributes_have_unmodeled_names(
    values: &BTreeMap<String, String>,
    allowed: &[&str],
) -> bool {
    values.keys().any(|name| !allowed.contains(&name.as_str()))
}

fn validate_legacy_tutorial_command(
    command: &str,
    attributes: &BTreeMap<String, String>,
) -> Result<(), CommandError> {
    let allowed: &[&str] = match command {
        "clear rect" | "exit" | "hide finger" | "unsel area" | "wait" => &["name"],
        "hide image" | "moveto area" | "sel area" | "show text" => &["name", "id"],
        "finger at" | "finger to" => &["name", "x", "y"],
        "draw rect" => &["name", "x", "y", "w", "h"],
        "show image" => &["name", "id", "x", "y", "w", "h"],
        _ => {
            return Err(invalid(format!(
                "旧式教程脚本包含未建模命令 {command:?}"
            )))
        }
    };
    if let Some(attribute) = attributes
        .keys()
        .find(|attribute| !allowed.contains(&attribute.as_str()))
    {
        return Err(invalid(format!(
            "旧式教程脚本命令 {command:?} 包含未建模属性 {attribute:?}"
        )));
    }
    Ok(())
}

fn parse_legacy_map_scenario_references(
    bytes: &[u8],
) -> Result<(u32, Option<String>, BTreeSet<u32>), CommandError> {
    let source = std::str::from_utf8(bytes)
        .map_err(|_| invalid("旧式地图剧本 XML 必须使用 UTF-8 编码"))?;
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let lower = source.to_ascii_lowercase();
    if lower.contains("<!doctype") || lower.contains("<!entity") {
        return Err(invalid("旧式地图剧本 XML 包含不允许的声明"));
    }
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut depth = 0usize;
    let mut element_count = 0usize;
    let mut root_seen = false;
    let mut root_closed = false;
    let mut map_id = 1u32;
    let mut areas_enable = None;
    let mut referenced_area_ids = BTreeSet::new();

    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法解析旧式地图剧本 XML：{error}")))?;
        match event {
            event @ (Event::Start(_) | Event::Empty(_)) => {
                let empty = matches!(&event, Event::Empty(_));
                let start = match event {
                    Event::Start(start) | Event::Empty(start) => start,
                    _ => return Err(invalid("XML 事件类型无效")),
                };
                if root_closed || depth >= MAX_SCENARIO_DEPTH {
                    return Err(invalid("旧式地图剧本 XML 包含多个根节点或嵌套过深"));
                }
                element_count = element_count.saturating_add(1);
                if element_count > MAX_SCENARIO_ELEMENTS {
                    return Err(invalid("旧式地图剧本 XML 元素数量超过安全上限"));
                }
                let values = attributes(&reader, &start)?;
                if depth == 0 {
                    if root_seen || start.name().as_ref() != b"battle" {
                        return Err(invalid("旧式地图剧本 XML 必须只有一个 battle 根节点"));
                    }
                    map_id = optional_u32(&values, "map", 1, u32::MAX)?;
                    areas_enable = optional_text(&values, "areasenable", 200)?;
                    root_seen = true;
                    if empty {
                        root_closed = true;
                    }
                } else if start.name().as_ref() == b"area" {
                    if let Some(value) = values.get("id") {
                        let area_id = value.parse::<u32>().map_err(|_| {
                            invalid("旧式地图剧本 XML 的 area.id 必须是非负整数")
                        })?;
                        referenced_area_ids.insert(area_id);
                    }
                }
                if !empty {
                    depth += 1;
                }
            }
            Event::End(end) => {
                if depth == 0 {
                    return Err(invalid("旧式地图剧本 XML 包含多余的结束节点"));
                }
                depth -= 1;
                if depth == 0 {
                    if end.name().as_ref() != b"battle" {
                        return Err(invalid("旧式地图剧本 XML 根节点闭合无效"));
                    }
                    root_closed = true;
                }
            }
            Event::Text(text) => {
                let text = text
                    .decode()
                    .map_err(|error| invalid(format!("无法解码旧式地图剧本文本：{error}")))?;
                if !text.trim().is_empty() {
                    return Err(invalid("旧式地图剧本 XML 包含未建模文本内容"));
                }
            }
            Event::CData(cdata) if !cdata.as_ref().is_empty() => {
                return Err(invalid("旧式地图剧本 XML 包含未建模 CDATA"));
            }
            Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(invalid("旧式地图剧本 XML 包含不允许的实体"));
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if depth != 0 || !root_seen || !root_closed {
        return Err(invalid("旧式地图剧本 XML 缺少完整的 battle 根节点"));
    }
    Ok((map_id, areas_enable, referenced_area_ids))
}

pub fn load_scenario_xml_working_copy(
    root: &Path,
    contract: &ScenarioXmlContract,
) -> Result<CanonicalScenario, CommandError> {
    inspect_scenario_xml(&root.join(&contract.file_name)).map(|inspection| inspection.scenario)
}

pub fn load_verified_scenario_xml_working_copy(
    root: &Path,
    contract: &ScenarioXmlContract,
) -> Result<CanonicalScenario, CommandError> {
    load_verified_scenario_xml_inspection(root, contract).map(|inspection| inspection.scenario)
}

pub fn load_verified_scenario_xml_inspection(
    root: &Path,
    contract: &ScenarioXmlContract,
) -> Result<ScenarioXmlInspection, CommandError> {
    let inspection = inspect_scenario_xml(&root.join(&contract.file_name))?;
    if &inspection.contract != contract {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "场景 XML 或运行证据工作副本的文件身份或 SHA-256 已改变",
            false,
        ));
    }
    Ok(inspection)
}

pub fn refresh_scenario_xml_contract(
    root: &Path,
    previous: &ScenarioXmlContract,
) -> Result<ScenarioXmlContract, CommandError> {
    inspect_scenario_xml(&root.join(&previous.file_name)).map(|inspection| inspection.contract)
}

pub fn encode_scenario_area_state(
    root: &Path,
    contract: &ScenarioXmlContract,
    area: &CanonicalScenarioArea,
) -> Result<ScenarioXmlStateFile, CommandError> {
    load_verified_scenario_xml_working_copy(root, contract)?;
    validate_scenario_area(area)?;
    let mut area = area.clone();
    normalize_scenario_area_for_xml(&mut area);
    let path = root.join(&contract.file_name);
    let bytes = fs::read(&path).map_err(|error| invalid(format!("无法读取场景 XML：{error}")))?;
    let bytes = rewrite_scenario_area(&bytes, &area)?;
    let parsed = parse_scenario_xml(&bytes, &contract.file_name)?;
    if !parsed
        .areas
        .get(&area.id)
        .is_some_and(|parsed_area| scenario_area_matches_target(parsed_area, &area))
    {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "场景 XML 写入结果与目标地块对象状态不一致",
            false,
        ));
    }
    Ok(ScenarioXmlStateFile {
        relative_path: contract.file_name.clone(),
        bytes,
    })
}

pub fn encode_scenario_areas_state(
    root: &Path,
    contract: &ScenarioXmlContract,
    replacements: &BTreeMap<u32, Option<CanonicalScenarioArea>>,
) -> Result<ScenarioXmlStateFile, CommandError> {
    let mut expected = load_verified_scenario_xml_working_copy(root, contract)?;
    for (&area_id, replacement) in replacements {
        match replacement {
            Some(area) => {
                if area.id != area_id {
                    return Err(CommandError::internal(
                        "批量场景地块写入的索引与地块 ID 不一致",
                    ));
                }
                validate_scenario_area(area)?;
                let mut area = area.clone();
                normalize_scenario_area_for_xml(&mut area);
                expected.areas.insert(area_id, area);
            }
            None => {
                expected.areas.remove(&area_id);
            }
        }
    }
    let path = root.join(&contract.file_name);
    let source = fs::read(&path).map_err(|error| invalid(format!("无法读取场景 XML：{error}")))?;
    let bytes = rewrite_scenario_areas(&source, replacements)?;
    let parsed = parse_scenario_xml(&bytes, &contract.file_name)?;
    if parsed != expected {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "场景 XML 批量地块写入结果与目标状态不一致",
            false,
        ));
    }
    Ok(ScenarioXmlStateFile {
        relative_path: contract.file_name.clone(),
        bytes,
    })
}



pub fn normalize_scenario_area_for_xml(area: &mut CanonicalScenarioArea) {
    for army in &mut area.armies {
        
        army.max_hp = army.max_hp.or(army.strength);
        army.source_attributes = scenario_army_xml_attributes(army).into_iter().collect();
    }
}

pub fn encode_scenario_dialogues_state(
    root: &Path,
    contract: &ScenarioXmlContract,
    dialogues: &[CanonicalBattleDialogue],
) -> Result<ScenarioXmlStateFile, CommandError> {
    let mut expected = load_verified_scenario_xml_working_copy(root, contract)?;
    validate_battle_dialogues(dialogues)?;
    let path = root.join(&contract.file_name);
    let source = fs::read(&path).map_err(|error| invalid(format!("无法读取场景 XML：{error}")))?;
    let bytes = rewrite_scenario_dialogues(&source, dialogues)?;
    let parsed = parse_scenario_xml(&bytes, &contract.file_name)?;
    expected.dialogues = dialogues.to_vec();
    if parsed != expected {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "场景 XML 写入结果与目标对话状态不一致",
            false,
        ));
    }
    Ok(ScenarioXmlStateFile {
        relative_path: contract.file_name.clone(),
        bytes,
    })
}

pub fn encode_scenario_diplomacy_state(
    root: &Path,
    contract: &ScenarioXmlContract,
    diplomacy: Option<&CanonicalDiplomacyRules>,
) -> Result<ScenarioXmlStateFile, CommandError> {
    let mut expected = load_verified_scenario_xml_working_copy(root, contract)?;
    validate_scenario_diplomacy(diplomacy)?;
    let path = root.join(&contract.file_name);
    let source = fs::read(&path).map_err(|error| invalid(format!("无法读取场景 XML：{error}")))?;
    let bytes = rewrite_scenario_diplomacy(&source, diplomacy)?;
    let parsed = parse_scenario_xml(&bytes, &contract.file_name)?;
    expected.diplomacy = diplomacy.cloned();
    if parsed != expected {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "场景 XML 写入结果与目标外交规则不一致",
            false,
        ));
    }
    Ok(ScenarioXmlStateFile {
        relative_path: contract.file_name.clone(),
        bytes,
    })
}

pub fn encode_scenario_world_wrap_state(
    root: &Path,
    contract: &ScenarioXmlContract,
    enabled: bool,
    inherited: bool,
) -> Result<ScenarioXmlStateFile, CommandError> {
    let mut expected = load_verified_scenario_xml_working_copy(root, contract)?;
    let path = root.join(&contract.file_name);
    let source = fs::read(&path).map_err(|error| invalid(format!("无法读取场景 XML：{error}")))?;
    let bytes = rewrite_scenario_world_wrap(&source, enabled, inherited)?;
    let parsed = parse_scenario_xml(&bytes, &contract.file_name)?;
    expected.world_wrap = enabled;
    expected.rule_inheritance.world_wrap = inherited;
    if parsed != expected {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "场景 XML 写入结果与目标地图循环状态不一致",
            false,
        ));
    }
    Ok(ScenarioXmlStateFile {
        relative_path: contract.file_name.clone(),
        bytes,
    })
}

pub fn encode_scenario_maintenance_state(
    root: &Path,
    contract: &ScenarioXmlContract,
    maintenance: &CanonicalScenarioMaintenanceRules,
    inheritance: CanonicalScenarioRuleInheritance,
) -> Result<ScenarioXmlStateFile, CommandError> {
    let mut expected = load_verified_scenario_xml_working_copy(root, contract)?;
    validate_scenario_maintenance(maintenance)?;
    let path = root.join(&contract.file_name);
    let source = fs::read(&path).map_err(|error| invalid(format!("无法读取场景 XML：{error}")))?;
    let bytes = rewrite_scenario_maintenance(&source, maintenance, inheritance)?;
    let parsed = parse_scenario_xml(&bytes, &contract.file_name)?;
    expected.maintenance = maintenance.clone();
    expected.rule_inheritance.maintenance_money = inheritance.maintenance_money;
    expected.rule_inheritance.maintenance_industry = inheritance.maintenance_industry;
    if parsed != expected {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "场景 XML 写入结果与目标维护费规则不一致",
            false,
        ));
    }
    Ok(ScenarioXmlStateFile {
        relative_path: contract.file_name.clone(),
        bytes,
    })
}

pub fn encode_scenario_tax_state(
    root: &Path,
    contract: &ScenarioXmlContract,
    tax_rules: &CanonicalScenarioTaxRules,
    area_count: Option<u32>,
) -> Result<ScenarioXmlStateFile, CommandError> {
    let mut expected = load_verified_scenario_xml_working_copy(root, contract)?;
    validate_scenario_tax_rules(tax_rules, area_count)?;
    let path = root.join(&contract.file_name);
    let source = fs::read(&path).map_err(|error| invalid(format!("无法读取场景 XML：{error}")))?;
    let bytes = rewrite_scenario_tax(&source, tax_rules)?;
    let parsed = parse_scenario_xml(&bytes, &contract.file_name)?;
    expected.tax_rules = tax_rules.clone();
    if parsed != expected {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "场景 XML 写入结果与目标税收覆盖规则不一致",
            false,
        ));
    }
    Ok(ScenarioXmlStateFile {
        relative_path: contract.file_name.clone(),
        bytes,
    })
}

pub fn encode_scenario_country_state(
    root: &Path,
    contract: &ScenarioXmlContract,
    original_id: Option<&str>,
    country: &CanonicalScenarioCountry,
) -> Result<ScenarioXmlStateFile, CommandError> {
    let current = load_verified_scenario_xml_working_copy(root, contract)?;
    validate_scenario_country(country)?;
    let original = original_id.and_then(|id| current.countries.iter().find(|item| item.id == id));
    if original_id.is_some() && original.is_none() {
        return Err(CommandError::new(
            "UNKNOWN_SCENARIO_COUNTRY",
            "场景 XML 不包含要更新的国家",
            false,
        )
        .field("originalId"));
    }
    if original_id.is_none() && current.countries.len() >= MAX_SCENARIO_COUNTRIES {
        return Err(CommandError::new(
            "SCENARIO_COUNTRY_LIMIT",
            "场景国家数量已达到 1000 个安全上限",
            false,
        ));
    }
    if current
        .countries
        .iter()
        .any(|item| item.id == country.id && Some(item.id.as_str()) != original_id)
    {
        return Err(CommandError::new(
            "DUPLICATE_SCENARIO_COUNTRY",
            format!("场景国家 ID 重复：{}", country.id),
            false,
        )
        .field("country.id"));
    }

    let path = root.join(&contract.file_name);
    let source = fs::read(&path).map_err(|error| invalid(format!("无法读取场景 XML：{error}")))?;
    let bytes = rewrite_scenario_country(
        &source,
        ScenarioCountryMutation::Put {
            original_id,
            replacement: country,
        },
    )?;
    let parsed = parse_scenario_xml(&bytes, &contract.file_name)?;
    let mut expected = current;
    if let Some(original_id) = original_id {
        let entry = expected
            .countries
            .iter_mut()
            .find(|item| item.id == original_id)
            .expect("更新前已经验证目标国家存在");
        *entry = country.clone();
        if original_id != country.id {
            for area in expected.areas.values_mut() {
                if area.country_id == original_id {
                    area.country_id.clone_from(&country.id);
                }
            }
        }
    } else {
        expected.countries.push(country.clone());
    }
    if parsed != expected {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "场景 XML 写入结果与目标国家状态不一致",
            false,
        ));
    }
    Ok(ScenarioXmlStateFile {
        relative_path: contract.file_name.clone(),
        bytes,
    })
}

pub fn encode_scenario_countries_state(
    root: &Path,
    contract: &ScenarioXmlContract,
    countries: &[CanonicalScenarioCountry],
) -> Result<ScenarioXmlStateFile, CommandError> {
    let mut expected = load_verified_scenario_xml_working_copy(root, contract)?;
    if countries.len() != expected.countries.len() || countries.iter().zip(&expected.countries)
        .any(|(after, before)| after.id != before.id) {
        return Err(invalid("国家档案批量修改不能增加、删除或重排剧本国家"));
    }
    let mut bytes = fs::read(root.join(&contract.file_name))
        .map_err(|error| invalid(format!("无法读取场景 XML：{error}")))?;
    for (country, before) in countries.iter().zip(&expected.countries) {
        validate_scenario_country(country)?;
        if country != before {
            bytes = rewrite_scenario_country(&bytes, ScenarioCountryMutation::Put {
                original_id: Some(&country.id), replacement: country,
            })?;
        }
    }
    expected.countries = countries.to_vec();
    if parse_scenario_xml(&bytes, &contract.file_name)? != expected {
        return Err(invalid("国家档案批量写入改变了预期之外的剧本内容"));
    }
    Ok(ScenarioXmlStateFile { relative_path: contract.file_name.clone(), bytes })
}

pub fn encode_scenario_country_alliance_state(
    root: &Path,
    contract: &ScenarioXmlContract,
    country_ids: &[String],
    alliance: &str,
) -> Result<ScenarioXmlStateFile, CommandError> {
    if country_ids.is_empty() || country_ids.len() > MAX_SCENARIO_COUNTRIES {
        return Err(CommandError::new(
            "INVALID_SCENARIO_ALLIANCE_ASSIGNMENT",
            "阵营成员变更必须包含 1 到 1000 个国家",
            false,
        )
        .field("countryIds"));
    }
    validate_managed_alliance_code(alliance)?;

    let current = load_verified_scenario_xml_working_copy(root, contract)?;
    let mut target_ids = BTreeSet::new();
    for (index, country_id) in country_ids.iter().enumerate() {
        validate_country_identifier(country_id, &format!("countryIds[{index}]"))?;
        if !target_ids.insert(country_id.clone()) {
            return Err(CommandError::new(
                "DUPLICATE_SCENARIO_COUNTRY",
                format!("阵营成员变更重复包含国家 {country_id}"),
                false,
            )
            .field(format!("countryIds[{index}]")));
        }
    }

    let mut expected = current;
    let mut matched = BTreeSet::new();
    for country in &mut expected.countries {
        if target_ids.contains(&country.id) {
            country.alliance = alliance.into();
            matched.insert(country.id.clone());
        }
    }
    if matched != target_ids {
        let missing = target_ids
            .difference(&matched)
            .next()
            .expect("集合不相等时应存在缺失国家");
        return Err(CommandError::new(
            "UNKNOWN_SCENARIO_COUNTRY",
            format!("场景 XML 不包含要调整阵营的国家 {missing}"),
            false,
        )
        .field("countryIds"));
    }

    let path = root.join(&contract.file_name);
    let source = fs::read(&path).map_err(|error| invalid(format!("无法读取场景 XML：{error}")))?;
    let bytes = rewrite_scenario_country_alliances(&source, &target_ids, alliance)?;
    let parsed = parse_scenario_xml(&bytes, &contract.file_name)?;
    if parsed != expected {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "场景 XML 写入结果与目标阵营成员状态不一致",
            false,
        ));
    }
    Ok(ScenarioXmlStateFile {
        relative_path: contract.file_name.clone(),
        bytes,
    })
}

pub fn encode_scenario_country_removal(
    root: &Path,
    contract: &ScenarioXmlContract,
    country_id: &str,
    clear_owned_areas: bool,
) -> Result<ScenarioXmlStateFile, CommandError> {
    validate_country_identifier(country_id, "countryId")?;
    let current = load_verified_scenario_xml_working_copy(root, contract)?;
    if !current
        .countries
        .iter()
        .any(|country| country.id == country_id)
    {
        return Err(CommandError::new(
            "UNKNOWN_SCENARIO_COUNTRY",
            "场景 XML 不包含要删除的国家",
            false,
        )
        .field("countryId"));
    }
    let owned_area_count = current
        .areas
        .values()
        .filter(|area| area.country_id == country_id)
        .count();
    if owned_area_count > 0 && !clear_owned_areas {
        return Err(CommandError::new(
            "SCENARIO_COUNTRY_IN_USE",
            format!(
                "国家 {country_id} 仍拥有 {owned_area_count} 个地块；必须显式确认清空领土与对象"
            ),
            false,
        )
        .field("clearOwnedAreas")
        .details(serde_json::json!({ "ownedAreaCount": owned_area_count })));
    }

    let path = root.join(&contract.file_name);
    let source = fs::read(&path).map_err(|error| invalid(format!("无法读取场景 XML：{error}")))?;
    let bytes = rewrite_scenario_country(
        &source,
        ScenarioCountryMutation::Remove {
            country_id,
            clear_owned_areas,
        },
    )?;
    let mut expected = current;
    expected
        .countries
        .retain(|country| country.id != country_id);
    if let Some(diplomacy) = &mut expected.diplomacy {
        diplomacy.relations.retain(|relation| relation.from != country_id && relation.to != country_id);
    }
    let bytes = remove_country_diplomacy_relations(&bytes, country_id)?;
    let parsed = parse_scenario_xml(&bytes, &contract.file_name)?;
    if clear_owned_areas {
        for area in expected.areas.values_mut() {
            if area.country_id == country_id {
                clear_scenario_area(area);
            }
        }
    }
    if parsed != expected {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "场景 XML 写入结果与国家删除目标不一致",
            false,
        ));
    }
    Ok(ScenarioXmlStateFile {
        relative_path: contract.file_name.clone(),
        bytes,
    })
}

pub fn encode_scenario_country_reassignment_removal(
    root: &Path,
    contract: &ScenarioXmlContract,
    country_id: &str,
    replacement_country_id: &str,
) -> Result<ScenarioXmlStateFile, CommandError> {
    validate_country_identifier(country_id, "countryId")?;
    validate_country_identifier(replacement_country_id, "replacementCountryId")?;
    if country_id == replacement_country_id {
        return Err(CommandError::new(
            "SCENARIO_COUNTRY_REASSIGNMENT_SELF_REFERENCE",
            "领土接收国家不能与要删除的国家相同",
            false,
        )
        .field("replacementCountryId"));
    }

    let current = load_verified_scenario_xml_working_copy(root, contract)?;
    if !current
        .countries
        .iter()
        .any(|country| country.id == country_id)
    {
        return Err(CommandError::new(
            "UNKNOWN_SCENARIO_COUNTRY",
            "场景 XML 不包含要删除的国家",
            false,
        )
        .field("countryId"));
    }
    if !current
        .countries
        .iter()
        .any(|country| country.id == replacement_country_id)
    {
        return Err(CommandError::new(
            "UNKNOWN_SCENARIO_COUNTRY_REASSIGNMENT_TARGET",
            "场景 XML 不包含领土接收国家",
            false,
        )
        .field("replacementCountryId"));
    }

    let path = root.join(&contract.file_name);
    let source = fs::read(&path).map_err(|error| invalid(format!("无法读取场景 XML：{error}")))?;
    let bytes = rewrite_scenario_country(
        &source,
        ScenarioCountryMutation::RemoveAndReassign {
            country_id,
            replacement_country_id,
        },
    )?;
    let parsed = parse_scenario_xml(&bytes, &contract.file_name)?;
    let mut expected = current;
    expected
        .countries
        .retain(|country| country.id != country_id);
    for area in expected.areas.values_mut() {
        if area.country_id == country_id {
            area.country_id = replacement_country_id.to_string();
        }
    }
    if parsed != expected {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "场景 XML 写入结果与国家删除及领土重分配目标不一致",
            false,
        ));
    }
    Ok(ScenarioXmlStateFile {
        relative_path: contract.file_name.clone(),
        bytes,
    })
}

struct RootAttributeReplacement<'a> {
    name: &'a str,
    value: &'a str,
    insert_if_missing: bool,
    remove: bool,
}

fn rewrite_scenario_world_wrap(
    bytes: &[u8],
    enabled: bool,
    inherited: bool,
) -> Result<Vec<u8>, CommandError> {
    let value = if enabled { "1" } else { "0" };
    rewrite_scenario_root_attributes(
        bytes,
        &[
            RootAttributeReplacement {
                name: "worldWrap",
                value,
                insert_if_missing: !inherited,
                remove: inherited,
            },
            
            RootAttributeReplacement {
                name: "wrap",
                value,
                insert_if_missing: false,
                remove: inherited,
            },
        ],
        "地图循环规则",
    )
}

fn rewrite_scenario_maintenance(
    bytes: &[u8],
    maintenance: &CanonicalScenarioMaintenanceRules,
    inheritance: CanonicalScenarioRuleInheritance,
) -> Result<Vec<u8>, CommandError> {
    let money_enabled = if maintenance.money_enabled { "1" } else { "0" };
    let industry_enabled = if maintenance.industry_enabled { "1" } else { "0" };
    let money_rate = maintenance.money_rate.to_string();
    let industry_rate = maintenance.industry_rate.to_string();
    let replacements = [
        RootAttributeReplacement {
            name: "maintenanceMoneyEnabled",
            value: money_enabled,
            insert_if_missing: !inheritance.maintenance_money,
            remove: inheritance.maintenance_money,
        },
        RootAttributeReplacement {
            name: "maintenanceMoneyRate",
            value: &money_rate,
            insert_if_missing: !inheritance.maintenance_money,
            remove: inheritance.maintenance_money,
        },
        RootAttributeReplacement {
            name: "maintenanceIndustryEnabled",
            value: industry_enabled,
            insert_if_missing: !inheritance.maintenance_industry,
            remove: inheritance.maintenance_industry,
        },
        RootAttributeReplacement {
            name: "maintenanceIndustryRate",
            value: &industry_rate,
            insert_if_missing: !inheritance.maintenance_industry,
            remove: inheritance.maintenance_industry,
        },
        RootAttributeReplacement {
            name: "maintenanceEnabled",
            value: money_enabled,
            insert_if_missing: !inheritance.maintenance_money,
            remove: inheritance.maintenance_money,
        },
        RootAttributeReplacement {
            name: "maintenanceRate",
            value: &money_rate,
            insert_if_missing: !inheritance.maintenance_money,
            remove: inheritance.maintenance_money,
        },
        
        
        RootAttributeReplacement {
            name: "maintenance",
            value: money_enabled,
            insert_if_missing: false,
            remove: inheritance.maintenance_money,
        },
    ];
    rewrite_scenario_root_attributes(bytes, &replacements, "维护费规则")
}

fn rewrite_scenario_root_attributes(
    bytes: &[u8],
    replacements: &[RootAttributeReplacement<'_>],
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    let source = std::str::from_utf8(bytes).map_err(|_| invalid("场景 XML 必须使用 UTF-8 编码"))?;
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new(Vec::with_capacity(bytes.len().saturating_add(128)));
    let mut depth = 0usize;
    let mut root_seen = false;
    let mut root_closed = false;
    let mut replaced = BTreeSet::new();
    let replacement_names = replacements.iter().map(|item| item.name).collect::<BTreeSet<_>>();
    if replacement_names.len() != replacements.len() {
        return Err(invalid(format!("{label}的根属性替换表包含重复名称")));
    }

    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法重写{label}：{error}")))?;
        match event {
            Event::Start(event) if depth == 0 => {
                if root_seen || event.name().as_ref() != b"battle" {
                    return Err(invalid("场景 XML 必须且只能包含一个 battle 根节点"));
                }
                let mut rewritten = BytesStart::new("battle");
                let mut seen_attributes = BTreeSet::new();
                for attribute in event.attributes().with_checks(true) {
                    let attribute = attribute
                        .map_err(|error| invalid(format!("无法读取 battle 根属性：{error}")))?;
                    let name = std::str::from_utf8(attribute.key.as_ref())
                        .map_err(|_| invalid("battle 根属性名必须使用 UTF-8"))?;
                    if !seen_attributes.insert(name.to_owned()) {
                        return Err(invalid(format!("battle 根节点包含重复的 {name} 属性")));
                    }
                    if let Some(replacement) = replacements.iter().find(|item| item.name == name) {
                        if !replacement.remove {
                            rewritten.push_attribute((replacement.name, replacement.value));
                        }
                        replaced.insert(replacement.name);
                    } else {
                        rewritten.push_attribute(attribute.to_owned());
                    }
                }
                for replacement in replacements {
                    if !replacement.remove
                        && replacement.insert_if_missing
                        && !replaced.contains(replacement.name)
                    {
                        rewritten.push_attribute((replacement.name, replacement.value));
                        replaced.insert(replacement.name);
                    }
                }
                writer
                    .write_event(Event::Start(rewritten))
                    .map_err(|error| invalid(format!("无法写入{label}：{error}")))?;
                root_seen = true;
                depth = 1;
            }
            Event::Start(event) => {
                writer
                    .write_event(Event::Start(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入{label}：{error}")))?;
                depth += 1;
            }
            Event::End(event) => {
                if depth == 0 {
                    return Err(invalid("场景 XML 的结束标签不平衡"));
                }
                depth -= 1;
                if depth == 0 {
                    if event.name().as_ref() != b"battle" || root_closed {
                        return Err(invalid("场景 XML 的 battle 根节点无效"));
                    }
                    root_closed = true;
                }
                writer
                    .write_event(Event::End(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入{label}：{error}")))?;
            }
            Event::Eof => break,
            event => {
                writer
                    .write_event(event.into_owned())
                    .map_err(|error| invalid(format!("无法写入{label}：{error}")))?;
            }
        }
    }
    if depth != 0 || !root_seen || !root_closed {
        return Err(invalid("无法定位完整的 battle 根节点"));
    }
    Ok(writer.into_inner())
}

mod parse_cache;

pub fn parse_scenario_xml(bytes: &[u8], file_name: &str) -> Result<CanonicalScenario, CommandError> {
    parse_cache::parse(bytes, file_name)
}

fn parse_scenario_xml_uncached(
    bytes: &[u8],
    file_name: &str,
) -> Result<CanonicalScenario, CommandError> {
    if bytes.len() as u64 > MAX_SCENARIO_BYTES {
        return Err(invalid("场景 XML 超过 16 MiB 安全上限"));
    }
    let source = std::str::from_utf8(bytes)
        .map_err(|_| invalid("场景 XML 必须使用 UTF-8 编码"))?;
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mode = scenario_mode(file_name)?;
    let scenario_id = file_name
        .rsplit_once('.')
        .filter(|(_, extension)| extension.eq_ignore_ascii_case("xml"))
        .map_or(file_name, |(stem, _)| stem)
        .to_owned();
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut depth = 0usize;
    let mut element_count = 0usize;
    let mut root_seen = false;
    let mut root_closed = false;
    let mut map_id = 1u32;
    let mut areas_enable = None;
    let mut world_wrap = false;
    let mut stable_army_ids = false;
    let mut rule_inheritance = CanonicalScenarioRuleInheritance::default();
    let mut maintenance = CanonicalScenarioMaintenanceRules::default();
    let mut tax_rules = CanonicalScenarioTaxRules::default();
    let mut dialogues = Vec::new();
    let mut diplomacy = None;
    let mut current_list: Option<ListKind> = None;
    let mut country_list_seen = false;
    let mut area_list_seen = false;
    let mut dialogue_list_seen = false;
    let mut diplomacy_list_seen = false;
    let mut tax_list_seen = false;
    let mut diplomacy_relation_ids = BTreeSet::new();
    let mut countries = Vec::new();
    let mut country_ids = BTreeSet::new();
    let mut areas = BTreeMap::new();
    let mut current_area: Option<CanonicalScenarioArea> = None;
    let mut open_army_depth: Option<usize> = None;
    let mut open_diplomacy_relation_depth: Option<usize> = None;
    let mut open_tax_area_depth: Option<usize> = None;

    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法解析场景 XML {file_name}（字节位置 {}）：{error}", reader.error_position())))?;
        match event {
            Event::Start(event) => {
                element_count = element_count.saturating_add(1);
                if element_count > MAX_SCENARIO_ELEMENTS || depth >= MAX_SCENARIO_DEPTH {
                    return Err(invalid("场景 XML 的元素数量或嵌套深度超过安全上限"));
                }
                if open_army_depth.is_some_and(|army_depth| depth > army_depth) {
                    return Err(invalid("army 节点不能包含子元素"));
                }
                if open_diplomacy_relation_depth
                    .is_some_and(|relation_depth| depth > relation_depth)
                {
                    return Err(invalid("diplomacy relation 节点不能包含子元素"));
                }
                if open_tax_area_depth.is_some_and(|area_depth| depth > area_depth) {
                    return Err(invalid("tax area 节点不能包含子元素"));
                }
                if depth == 0 {
                    if root_seen || event.name().as_ref() != b"battle" {
                        return Err(invalid("场景 XML 必须只有一个 battle 根节点"));
                    }
                    let attributes = attributes(&reader, &event)?;
                    map_id = optional_u32(&attributes, "map", 1, u32::MAX)?;
                    areas_enable = optional_text(&attributes, "areasenable", 200)?;
                    world_wrap = if let Some(value) = attributes.get("worldWrap") {
                        value.parse::<i32>().ok().is_some_and(|value| value != 0)
                    } else {
                        attributes.get("wrap")
                            .and_then(|value| value.parse::<i32>().ok()) == Some(1)
                    };
                    stable_army_ids = attributes.get("editorArmyIdentity").is_some_and(|value| value == "stable-v1");
                    rule_inheritance = CanonicalScenarioRuleInheritance {
                        world_wrap: !attributes.contains_key("worldWrap")
                            && !attributes.contains_key("wrap"),
                        maintenance_money: ![
                            "maintenanceMoneyEnabled",
                            "maintenanceMoneyRate",
                            "maintenanceEnabled",
                            "maintenanceRate",
                            "maintenance",
                        ]
                        .iter()
                        .any(|name| attributes.contains_key(*name)),
                        maintenance_industry: ![
                            "maintenanceIndustryEnabled",
                            "maintenanceIndustryRate",
                        ]
                        .iter()
                        .any(|name| attributes.contains_key(*name)),
                    };
                    maintenance = parse_scenario_maintenance(&attributes)?;
                    tax_rules.mode = parse_scenario_tax_mode(&attributes)?;
                    root_seen = true;
                } else if depth == 1 && event.name().as_ref() == b"list" {
                    let attributes = attributes(&reader, &event)?;
                    current_list = match attributes.get("name").map(String::as_str) {
                        Some("country") => {
                            if country_list_seen {
                                return Err(invalid("场景 XML 包含重复的 country 列表"));
                            }
                            country_list_seen = true;
                            Some(ListKind::Country)
                        }
                        Some("area") => {
                            if area_list_seen {
                                return Err(invalid("场景 XML 包含重复的 area 列表"));
                            }
                            area_list_seen = true;
                            Some(ListKind::Area)
                        }
                        Some("dialogue") => {
                            if dialogue_list_seen {
                                return Err(invalid("场景 XML 包含重复的 dialogue 列表"));
                            }
                            dialogue_list_seen = true;
                            Some(ListKind::Dialogue)
                        }
                        Some("diplomacy") => {
                            if diplomacy_list_seen {
                                return Err(invalid("场景 XML 包含重复的 diplomacy 列表"));
                            }
                            diplomacy_list_seen = true;
                            diplomacy = Some(parse_diplomacy_list(&attributes)?);
                            Some(ListKind::Diplomacy)
                        }
                        Some("tax") => {
                            if tax_list_seen {
                                return Err(invalid("场景 XML 包含重复的 tax 列表"));
                            }
                            validate_tax_list_attributes(&attributes)?;
                            tax_list_seen = true;
                            Some(ListKind::Tax)
                        }
                        _ => Some(ListKind::Other),
                    };
                } else if depth == 2 && current_list == Some(ListKind::Country) {
                    if event.name().as_ref() == b"country" {
                        push_country(&reader, &event, &mut countries, &mut country_ids)?;
                    }
                } else if depth == 2
                    && current_list == Some(ListKind::Area)
                    && event.name().as_ref() == b"area"
                {
                    if current_area.is_some() {
                        return Err(invalid("场景 XML 的 area 节点不能嵌套"));
                    }
                    current_area = Some(parse_area(&reader, &event)?);
                } else if depth == 3 && event.name().as_ref() == b"army" {
                    if let Some(area) = current_area.as_mut() {
                        push_army(&reader, &event, area, stable_army_ids)?;
                        open_army_depth = Some(depth);
                    }
                } else if depth == 2
                    && current_list == Some(ListKind::Dialogue)
                    && event.name().as_ref() == b"dialogue"
                {
                    push_dialogue(&reader, &event, &mut dialogues)?;
                } else if depth == 2 && current_list == Some(ListKind::Diplomacy) {
                    if event.name().as_ref() == b"relation" {
                        push_diplomacy_relation(
                            &reader,
                            &event,
                            diplomacy.as_mut().expect("diplomacy 列表已经初始化"),
                            &mut diplomacy_relation_ids,
                        )?;
                        open_diplomacy_relation_depth = Some(depth);
                    }
                } else if depth == 2
                    && current_list == Some(ListKind::Tax)
                    && event.name().as_ref() == b"area"
                {
                    push_tax_override(&reader, &event, &mut tax_rules.overrides)?;
                    open_tax_area_depth = Some(depth);
                }
                depth += 1;
            }
            Event::Empty(event) => {
                element_count = element_count.saturating_add(1);
                if element_count > MAX_SCENARIO_ELEMENTS {
                    return Err(invalid("场景 XML 的元素数量超过安全上限"));
                }
                if depth == 0 {
                    return Err(invalid("battle 根节点不能为空节点"));
                }
                if depth == 1 && event.name().as_ref() == b"list" {
                    let attributes = attributes(&reader, &event)?;
                    match attributes.get("name").map(String::as_str) {
                        Some("country") => {
                            if country_list_seen {
                                return Err(invalid("场景 XML 包含重复的 country 列表"));
                            }
                            country_list_seen = true;
                        }
                        Some("area") => {
                            if area_list_seen {
                                return Err(invalid("场景 XML 包含重复的 area 列表"));
                            }
                            area_list_seen = true;
                        }
                        Some("dialogue") => {
                            if dialogue_list_seen {
                                return Err(invalid("场景 XML 包含重复的 dialogue 列表"));
                            }
                            dialogue_list_seen = true;
                        }
                        Some("diplomacy") => {
                            if diplomacy_list_seen {
                                return Err(invalid("场景 XML 包含重复的 diplomacy 列表"));
                            }
                            diplomacy_list_seen = true;
                            diplomacy = Some(parse_diplomacy_list(&attributes)?);
                        }
                        Some("tax") => {
                            if tax_list_seen {
                                return Err(invalid("场景 XML 包含重复的 tax 列表"));
                            }
                            validate_tax_list_attributes(&attributes)?;
                            tax_list_seen = true;
                        }
                        _ => {}
                    }
                } else if depth == 2
                    && current_list == Some(ListKind::Country)
                    && event.name().as_ref() == b"country"
                {
                    push_country(&reader, &event, &mut countries, &mut country_ids)?;
                } else if depth == 2
                    && current_list == Some(ListKind::Area)
                    && event.name().as_ref() == b"area"
                {
                    let area = parse_area(&reader, &event)?;
                    insert_area(&mut areas, area)?;
                } else if depth == 3 && event.name().as_ref() == b"army" {
                    if let Some(area) = current_area.as_mut() {
                        push_army(&reader, &event, area, stable_army_ids)?;
                    }
                } else if depth == 2 && current_list == Some(ListKind::Dialogue) {
                    if event.name().as_ref() != b"dialogue" {
                        return Err(invalid("dialogue 列表包含不受支持的元素"));
                    }
                    push_dialogue(&reader, &event, &mut dialogues)?;
                } else if depth == 2 && current_list == Some(ListKind::Diplomacy) {
                    if event.name().as_ref() == b"relation" {
                        push_diplomacy_relation(
                            &reader,
                            &event,
                            diplomacy.as_mut().expect("diplomacy 列表已经初始化"),
                            &mut diplomacy_relation_ids,
                        )?;
                    }
                } else if depth == 2
                    && current_list == Some(ListKind::Tax)
                    && event.name().as_ref() == b"area"
                {
                    push_tax_override(&reader, &event, &mut tax_rules.overrides)?;
                }
            }
            Event::End(event) => {
                if depth == 0 {
                    return Err(invalid("场景 XML 的结束标签不平衡"));
                }
                depth -= 1;
                if open_army_depth == Some(depth) {
                    if event.name().as_ref() != b"army" {
                        return Err(invalid("army 节点的结束标签无效"));
                    }
                    open_army_depth = None;
                } else if open_diplomacy_relation_depth == Some(depth) {
                    if event.name().as_ref() != b"relation" {
                        return Err(invalid("diplomacy relation 节点的结束标签无效"));
                    }
                    open_diplomacy_relation_depth = None;
                } else if open_tax_area_depth == Some(depth) {
                    if event.name().as_ref() != b"area" {
                        return Err(invalid("tax area 节点的结束标签无效"));
                    }
                    open_tax_area_depth = None;
                } else if depth == 2
                    && current_list == Some(ListKind::Area)
                    && event.name().as_ref() == b"area"
                {
                    let area = current_area
                        .take()
                        .ok_or_else(|| invalid("area 节点的结束标签缺少起始节点"))?;
                    insert_area(&mut areas, area)?;
                } else if depth == 1 && event.name().as_ref() == b"list" {
                    current_list = None;
                } else if depth == 0 {
                    if event.name().as_ref() != b"battle" || root_closed {
                        return Err(invalid("场景 XML 的根节点结束标签无效"));
                    }
                    root_closed = true;
                }
            }
            Event::Text(event) => {
                if open_army_depth.is_some() {
                    let text = event
                        .decode()
                        .map_err(|error| invalid(format!("无法解析 army 文本：{error}")))?;
                    if !text.trim().is_empty() {
                        return Err(invalid("army 节点不能包含文本"));
                    }
                }
                if current_list == Some(ListKind::Diplomacy) && depth >= 2 {
                    let text = event.decode().map_err(|error| {
                        invalid(format!("无法解析 diplomacy 列表文本：{error}"))
                    })?;
                    if !text.trim().is_empty() {
                        return Err(invalid("diplomacy 列表不能包含文本内容"));
                    }
                }
                if current_list == Some(ListKind::Tax) && depth >= 2 {
                    let text = event
                        .decode()
                        .map_err(|error| invalid(format!("无法解析 tax 列表文本：{error}")))?;
                    if !text.trim().is_empty() {
                        return Err(invalid("tax 列表不能包含文本内容"));
                    }
                }
            }
            Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(invalid("场景 XML 包含不允许的 DTD 或实体引用"));
            }
            Event::Eof => break,
            _ => {}
        }
    }

    if !root_seen || !root_closed || depth != 0 || !area_list_seen {
        return Err(invalid("场景 XML 缺少完整 battle 根节点或 area 列表"));
    }
    if open_diplomacy_relation_depth.is_some() {
        return Err(invalid("diplomacy relation 节点未完整关闭"));
    }
    if open_tax_area_depth.is_some() {
        return Err(invalid("tax area 节点未完整关闭"));
    }
    if let Some(rules) = diplomacy.as_mut() {
        rules
            .relations
            .sort_by(|left, right| (&left.from, &left.to).cmp(&(&right.from, &right.to)));
        validate_scenario_diplomacy(Some(rules)).map_err(|error| invalid(error.message))?;
    }
    let mut army_identities = BTreeSet::new();
    for army in areas.values().flat_map(|area| &area.armies) {
        if !army_identities.insert(&army.instance_id) {
            return Err(invalid(format!("驻军实例 ID 跨地块重复：{}", army.instance_id)));
        }
    }
    Ok(CanonicalScenario {
        id: scenario_id,
        file_name: file_name.to_owned(),
        mode,
        map_id,
        areas_enable,
        world_wrap,
        stable_army_ids,
        rule_inheritance,
        maintenance,
        tax_rules,
        dialogues,
        diplomacy,
        countries,
        areas,
    })
}
mod area_rewrite;
mod map_replacement;
mod migration;
pub use migration::encode_migrated_scenario;
mod legacy_migration;
pub use legacy_migration::encode_legacy_reference_migration;
pub use map_replacement::{encode_scenario_map_switch, encode_scenario_map_reset, encode_legacy_scenario_map_reset, encode_detached_tutorial_commands};
mod country_rewrite;
#[cfg(test)]
mod extension_tests;
mod parser;
mod rule_rewrite;
mod value_parsing;

use area_rewrite::*;
use country_rewrite::*;
use parser::*;
use rule_rewrite::*;
use value_parsing::*;

pub fn validate_scenario_diplomacy(
    diplomacy: Option<&CanonicalDiplomacyRules>,
) -> Result<(), CommandError> {
    let Some(diplomacy) = diplomacy else {
        return Ok(());
    };
    if diplomacy.relations.len() > MAX_DIPLOMACY_RELATIONS {
        return Err(CommandError::new(
            "SCENARIO_DIPLOMACY_LIMIT",
            "外交关系不能超过 499500 个无序阵营对",
            false,
        )
        .field("diplomacy.relations"));
    }
    let mut previous: Option<(&str, &str)> = None;
    for (position, relation) in diplomacy.relations.iter().enumerate() {
        let path = format!("diplomacy.relations[{position}]");
        if !is_canonical_diplomacy_alliance(&relation.from) {
            return Err(CommandError::new(
                "INVALID_SCENARIO_DIPLOMACY",
                "外交关系 from 必须是有效非中立阵营代码（字母或 xrrggbb）",
                false,
            )
            .field(format!("{path}.from")));
        }
        if !is_canonical_diplomacy_alliance(&relation.to) {
            return Err(CommandError::new(
                "INVALID_SCENARIO_DIPLOMACY",
                "外交关系 to 必须是有效非中立阵营代码（字母或 xrrggbb）",
                false,
            )
            .field(format!("{path}.to")));
        }
        if relation.from >= relation.to {
            return Err(CommandError::new(
                "INVALID_SCENARIO_DIPLOMACY",
                "外交关系必须使用 from < to 的规范无序阵营对，且不能引用自身",
                false,
            )
            .field(path));
        }
        let current = (relation.from.as_str(), relation.to.as_str());
        if previous.is_some_and(|previous| previous >= current) {
            return Err(CommandError::new(
                "INVALID_SCENARIO_DIPLOMACY",
                "外交关系必须按阵营对升序排列且不能重复",
                false,
            )
            .field(path));
        }
        previous = Some(current);
    }
    Ok(())
}

pub fn validate_scenario_maintenance(
    maintenance: &CanonicalScenarioMaintenanceRules,
) -> Result<(), CommandError> {
    for (field, value) in [
        ("maintenance.moneyRate", maintenance.money_rate),
        ("maintenance.industryRate", maintenance.industry_rate),
    ] {
        if value > 100 {
            return Err(CommandError::new(
                "INVALID_SCENARIO_MAINTENANCE",
                format!("维护费字段 {field} 必须在 0 到 100 之间"),
                false,
            )
            .field(field));
        }
    }
    Ok(())
}

pub fn validate_scenario_tax_rules(
    tax_rules: &CanonicalScenarioTaxRules,
    area_count: Option<u32>,
) -> Result<(), CommandError> {
    if tax_rules.overrides.len() > MAX_SCENARIO_TAX_OVERRIDES {
        return Err(CommandError::new(
            "INVALID_SCENARIO_TAX",
            format!("场景税收覆盖数量超过 {MAX_NATIVE_AREA_COUNT} 个安全上限"),
            false,
        )
        .field("taxRules.overrides"));
    }
    for (&area_id, value) in &tax_rules.overrides {
        let path = format!("taxRules.overrides.{area_id}");
        if area_id > MAX_NATIVE_AREA_ID {
            return Err(CommandError::new(
                "INVALID_SCENARIO_TAX",
                format!(
                    "场景税收覆盖地块 {area_id} 超过 0..{MAX_NATIVE_AREA_ID} 安全范围"
                ),
                false,
            )
            .field(path));
        }
        if area_count.is_some_and(|count| area_id >= count) {
            return Err(CommandError::new(
                "UNKNOWN_SCENARIO_AREA",
                format!("场景税收覆盖地块 {area_id} 超出当前地图地块数量"),
                false,
            )
            .field(path));
        }
        for (field, number) in [("tax", value.tax), ("industry", value.industry)] {
            if number.is_some_and(|number| !(-9_999..=9_999).contains(&number)) {
                return Err(CommandError::new(
                    "INVALID_SCENARIO_TAX",
                    format!("场景税收字段 {path}.{field} 必须在 -9999 到 9999 之间"),
                    false,
                )
                .field(format!("{path}.{field}")));
            }
        }
        for (name, attribute_value) in &value.source_attributes {
            if matches!(name.as_str(), "id" | "type" | "tax" | "industry")
                || name.len() > 128
                || !is_xml_attribute_name(name)
                || attribute_value.len() > 4096
            {
                return Err(CommandError::new(
                    "INVALID_SCENARIO_TAX",
                    format!("场景税收覆盖地块 {area_id} 包含无效扩展属性 {name}"),
                    false,
                )
                .field(format!("{path}.sourceAttributes")));
            }
        }
    }
    Ok(())
}


pub fn validate_scenario_country(country: &CanonicalScenarioCountry) -> Result<(), CommandError> {
    validate_runtime_country_key(
        &country.id,
        MAX_RUNTIME_COUNTRY_ID_BYTES,
        "country.id",
    )?;
    validate_runtime_country_key(
        &country.name,
        MAX_RUNTIME_COUNTRY_RESOURCE_KEY_BYTES,
        "country.name",
    )?;
    validate_country_text(&country.label, 200, "country.label")?;
    validate_required_country_text(
        &country.commander,
        MAX_RUNTIME_COUNTRY_COMMANDER_BYTES,
        "country.commander",
    )?;
    if !matches!(country.ai.as_str(), "0" | "1") {
        return Err(invalid_country_field(
            "country.ai",
            "国家字段 country.ai 必须是 0（玩家）或 1（电脑）",
        ));
    }
    if !matches!(country.control_mode.as_str(), "" | "fixed") {
        return Err(invalid_country_field("country.controlMode", "国家控制策略必须为游戏默认或 fixed"));
    }
    if !matches!(country.defeated.as_str(), "land" | "army" | "core" | "capitallost" | "legacycore"
        | "all" | "area" | "total" | "none" | "never") {
        return Err(invalid_country_field(
            "country.defeated",
            "国家字段 country.defeated 必须是受支持的战败规则",
        ));
    }
    if !domain::is_custom_alliance_code(&country.alliance)
        && !domain::is_numeric_alliance_code(&country.alliance)
        && (country.alliance.len() != 1 || !country.alliance.as_bytes()[0].is_ascii_lowercase())
    {
        return Err(invalid_country_field(
            "country.alliance",
            "国家字段 country.alliance 必须是小写字母、非负 32 位整数或 xrrggbb 颜色代码",
        ));
    }
    validate_decimal(&country.tax_factor, "country.taxFactor", 0.0, 1_000.0)?;
    validate_signed_resource(&country.money, "country.money")?;
    validate_signed_resource(&country.industry, "country.industry")?;
    validate_unsigned_range(
        &country.tech_level,
        "country.techLevel",
        1,
        MAX_RUNTIME_TECH_LEVEL,
    )?;
    validate_unsigned(&country.red, "country.red", 255)?;
    validate_unsigned(&country.green, "country.green", 255)?;
    validate_unsigned(&country.blue, "country.blue", 255)?;
    validate_unsigned(&country.alpha, "country.alpha", 255)?;
    Ok(())
}

fn validate_runtime_country_key(
    value: &str,
    maximum_bytes: usize,
    field: &str,
) -> Result<(), CommandError> {
    if value.is_empty()
        || value.trim() != value
        || value.len() > maximum_bytes
        || value.chars().any(char::is_control)
    {
        return Err(invalid_country_field(
            field,
            format!(
                "国家字段 {field} 必须为 1 到 {maximum_bytes} 字节，且首尾无空白或控制字符"
            ),
        ));
    }
    Ok(())
}

fn validate_required_country_text(
    value: &str,
    maximum_bytes: usize,
    field: &str,
) -> Result<(), CommandError> {
    if value.is_empty()
        || value.trim() != value
        || value.len() > maximum_bytes
        || value.chars().any(char::is_control)
    {
        return Err(invalid_country_field(
            field,
            format!(
                "国家字段 {field} 必须为 1 到 {maximum_bytes} 字节，且首尾无空白或控制字符"
            ),
        ));
    }
    Ok(())
}

fn validate_country_identifier(value: &str, field: &str) -> Result<(), CommandError> {
    if value.trim() != value || value.is_empty() || value.chars().count() > 128 {
        return Err(CommandError::new(
            "INVALID_SCENARIO_COUNTRY",
            "国家 ID 必须为 1 到 128 个字符，且首尾不能包含空白",
            false,
        )
        .field(field));
    }
    validate_country_text(value, 128, field)
}

fn validate_country_text(value: &str, maximum: usize, field: &str) -> Result<(), CommandError> {
    if value.chars().count() > maximum || value.chars().any(char::is_control) {
        return Err(CommandError::new(
            "INVALID_SCENARIO_COUNTRY",
            format!("国家字段 {field} 超过 {maximum} 个字符或包含控制字符"),
            false,
        )
        .field(field));
    }
    Ok(())
}

fn validate_unsigned(value: &str, field: &str, maximum: u64) -> Result<(), CommandError> {
    if value.is_empty()
        || value.trim() != value
        || value
            .parse::<u64>()
            .ok()
            .is_none_or(|number| number > maximum)
    {
        return Err(CommandError::new(
            "INVALID_SCENARIO_COUNTRY",
            format!("国家字段 {field} 必须是 0 到 {maximum} 的整数"),
            false,
        )
        .field(field));
    }
    Ok(())
}

fn validate_signed_resource(value: &str, field: &str) -> Result<(), CommandError> {
    if value.trim() != value || value.parse::<i32>().is_err() {
        return Err(invalid_country_field(
            field,
            format!("国家字段 {field} 必须是 -2147483648 到 2147483647 的整数"),
        ));
    }
    Ok(())
}

fn validate_unsigned_range(
    value: &str,
    field: &str,
    minimum: u64,
    maximum: u64,
) -> Result<(), CommandError> {
    if value.is_empty()
        || value.trim() != value
        || value
            .parse::<u64>()
            .ok()
            .is_none_or(|number| number < minimum || number > maximum)
    {
        return Err(invalid_country_field(
            field,
            format!("国家字段 {field} 必须是 {minimum} 到 {maximum} 的整数"),
        ));
    }
    Ok(())
}

fn invalid_country_field(field: &str, message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_SCENARIO_COUNTRY", message, false).field(field)
}

fn validate_decimal(
    value: &str,
    field: &str,
    minimum: f64,
    maximum: f64,
) -> Result<(), CommandError> {
    if value.is_empty()
        || value.trim() != value
        || value
            .parse::<f64>()
            .ok()
            .filter(|number| number.is_finite())
            .is_none_or(|number| number < minimum || number > maximum)
    {
        return Err(CommandError::new(
            "INVALID_SCENARIO_COUNTRY",
            format!("国家字段 {field} 必须是 {minimum} 到 {maximum} 的有限数值"),
            false,
        )
        .field(field));
    }
    Ok(())
}

pub fn validate_scenario_army_morale(
    morale: Option<u8>,
    runtime_profile: Option<&str>,
) -> Result<(), CommandError> {
    let maximum = if runtime_profile == Some("fuxing-v1") { 12 } else { 2 };
    if morale.is_some_and(|value| value > maximum) {
        return Err(CommandError::new(
            "INVALID_SCENARIO_OBJECT",
            format!("当前游戏的士气状态必须在 0 到 {maximum} 之间"),
            false,
        ).field("morale"));
    }
    Ok(())
}

pub fn validate_scenario_area(area: &CanonicalScenarioArea) -> Result<(), CommandError> {
    validate_construction(area.construction.kind, area.construction.level, area.id)?;
    if area.country_id.is_empty() && !area.armies.is_empty() {
        return Err(CommandError::new(
            "INVALID_SCENARIO_OBJECT",
            "无所属国家的地块不能配置驻军",
            false,
        )
        .field("countryId"));
    }
    if area.armies.len() > MAX_AREA_ARMIES {
        return Err(CommandError::new(
            "INVALID_SCENARIO_OBJECT",
            "每个地块最多配置 4 个驻军",
            false,
        )
        .field("armies"));
    }
    let mut instance_ids = BTreeSet::new();
    for (index, army) in area.armies.iter().enumerate() {
        validate_unit_type(&army.unit_type)?;
        if army.display_name.as_ref().is_some_and(|value| {
            value.chars().count() > 32 || value.chars().any(char::is_control)
        }) {
            return Err(CommandError::new(
                "INVALID_SCENARIO_OBJECT",
                format!("第 {} 个驻军的兵种显示名必须不超过 32 个字符且不能包含控制字符", index + 1),
                false,
            )
            .field(format!("armies.{index}.displayName")));
        }
        if army.level > 4 || army.cards > 15 {
            return Err(CommandError::new(
                "INVALID_SCENARIO_OBJECT",
                format!("第 {} 个驻军的等级或卡片位超出 WC2 范围", index + 1),
                false,
            ));
        }
        if army.hp == Some(0) {
            return Err(CommandError::new(
                "INVALID_SCENARIO_OBJECT",
                format!("第 {} 个驻军的当前 HP 必须在 1 到 9999 之间", index + 1),
                false,
            )
            .field(format!("armies.{index}.hp")));
        }
        if !instance_ids.insert(&army.instance_id) {
            return Err(CommandError::new(
                "INVALID_SCENARIO_OBJECT",
                "驻军实例 ID 不能重复",
                false,
            ));
        }
        for (value, maximum, label) in [
            (army.strength, 9999, "strength"),
            (army.hp, 9999, "hp"),
            (army.max_hp, 9999, "maxHp"),
            (army.min_attack, 9999, "minAttack"),
            (army.max_attack, 9999, "maxAttack"),
            (army.exp, 999_999, "exp"),
        ] {
            if value.is_some_and(|value| value > maximum) {
                return Err(CommandError::new(
                    "INVALID_SCENARIO_OBJECT",
                    format!("驻军字段 {label} 超出 0 到 {maximum}"),
                    false,
                ));
            }
        }
        if army.movement.is_some_and(|value| value > 99)
            || army.morale_up_turn.is_some_and(|value| value > 99)
            || army.direction.is_some_and(|value| !matches!(value, -1 | 1))
            || army
                .min_attack
                .zip(army.max_attack)
                .is_some_and(|(min, max)| max < min)
            || army
                .hp
                .zip(army.max_hp.or(army.strength))
                .is_some_and(|(hp, max)| max > 0 && hp > max)
        {
            return Err(CommandError::new(
                "INVALID_SCENARIO_OBJECT",
                format!("第 {} 个驻军的实例数值组合无效", index + 1),
                false,
            ));
        }
    }
    Ok(())
}

pub fn validate_battle_dialogues(
    dialogues: &[CanonicalBattleDialogue],
) -> Result<(), CommandError> {
    if dialogues.len() > MAX_BATTLE_DIALOGUES {
        return Err(CommandError::new(
            "SCENARIO_DIALOGUE_LIMIT",
            "每个战役场景最多包含 1000 条对话",
            false,
        )
        .field("dialogues"));
    }
    let mut identities = BTreeSet::new();
    for (position, dialogue) in dialogues.iter().enumerate() {
        validate_battle_dialogue(dialogue, position)?;
        if !identities.insert((dialogue.commander.as_str(), dialogue.index)) {
            return Err(CommandError::new(
                "DUPLICATE_SCENARIO_DIALOGUE_KEY",
                format!(
                    "第 {} 条对话与既有对话使用了相同的说话人和索引",
                    position + 1
                ),
                false,
            )
            .field(format!("dialogues[{position}].index")));
        }
    }
    Ok(())
}

fn validate_battle_dialogue(
    dialogue: &CanonicalBattleDialogue,
    position: usize,
) -> Result<(), CommandError> {
    let field = |name: &str| format!("dialogues[{position}].{name}");
    if dialogue.commander.trim().is_empty()
        || dialogue.commander != dialogue.commander.trim()
        || dialogue.commander.len() > MAX_DIALOGUE_COMMANDER_BYTES
        || dialogue.commander.chars().any(char::is_control)
    {
        return Err(CommandError::new(
            "INVALID_SCENARIO_DIALOGUE",
            format!(
                "第 {} 条对话的说话人必须为 1 到 {} 字节且不能包含首尾空白或控制字符",
                position + 1,
                MAX_DIALOGUE_COMMANDER_BYTES
            ),
            false,
        )
        .field(field("commander")));
    }
    if dialogue.text.as_ref().is_some_and(|text| {
        text.len() > MAX_INLINE_DIALOGUE_BYTES || text.chars().any(char::is_control)
    }) {
        return Err(CommandError::new(
            "INVALID_SCENARIO_DIALOGUE",
            format!(
                "第 {} 条内联对话必须不超过 {} 字节且不能包含控制字符",
                position + 1,
                MAX_INLINE_DIALOGUE_BYTES
            ),
            false,
        )
        .field(field("text")));
    }
    if dialogue.index == 0 || dialogue.index > MAX_DIALOGUE_NUMBER {
        return Err(CommandError::new(
            "INVALID_SCENARIO_DIALOGUE",
            format!("第 {} 条对话的索引必须在 1 到 1000000 之间", position + 1),
            false,
        )
        .field(field("index")));
    }
    if dialogue.at_round == 0 || dialogue.at_round > MAX_DIALOGUE_NUMBER {
        return Err(CommandError::new(
            "INVALID_SCENARIO_DIALOGUE",
            format!(
                "第 {} 条对话的触发回合必须在 1 到 1000000 之间",
                position + 1
            ),
            false,
        )
        .field(field("atRound")));
    }
    Ok(())
}

fn validate_unit_type(value: &str) -> Result<(), CommandError> {
    if value.is_empty()
        || value.chars().count() > 128
        || value
            .chars()
            .any(|character| character.is_control() || matches!(character, '<' | '>' | '&'))
    {
        return Err(CommandError::new(
            "INVALID_SCENARIO_OBJECT",
            "兵种标识必须为 1 到 128 个不含控制字符或 XML 分隔符的字符",
            false,
        )
        .field("unitType"));
    }
    Ok(())
}

fn is_xml_attribute_name(value: &str) -> bool {
    let mut bytes = value.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || matches!(first, b'_' | b':'))
        && bytes
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b':' | b'-' | b'.'))
}

fn is_safe_owned_file_name(value: &str, extension: &str) -> bool {
    !value.is_empty()
        && value.len() <= 200
        && value.to_ascii_lowercase().ends_with(extension)
        && value.bytes().enumerate().all(|(index, byte)| {
            byte.is_ascii_alphanumeric()
                || matches!(byte, b'_' | b'-')
                || (byte == b'.' && index > 0)
        })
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

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect()
}

fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}

fn template_blocked(message: impl Into<String>) -> CommandError {
    CommandError::new("SCENARIO_TEMPLATE_BLOCKED", message, false)
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_SCENARIO_XML", message, false)
}
