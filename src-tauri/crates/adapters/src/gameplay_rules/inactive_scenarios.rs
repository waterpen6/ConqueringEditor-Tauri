use super::*;

pub struct GameplayScenarioCatalog<'a> {
    pub project_root: &'a Path,
    pub conquest_list: Option<&'a domain::CanonicalConquestListProject>,
    pub battle_list: Option<&'a domain::CanonicalBattlePresentationProject>,
}

impl<'a> GameplayScenarioCatalog<'a> {
    pub fn new(project_root: &'a Path) -> Self {
        Self { project_root, conquest_list: None, battle_list: None }
    }
}



pub fn inactive_gameplay_scenario_files(
    root: &Path,
    rules: &GameplayRules,
    catalog: GameplayScenarioCatalog<'_>,
) -> Result<BTreeSet<String>, CommandError> {
    let mut inactive = BTreeSet::new();
    let mut battles = None;
    let mut conquests = None;
    let mut conquest_files = None;
    for configured in &rules.scenarios {
        match fs::symlink_metadata(root.join(&configured.file)) {
            Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => continue,
            Ok(_) => return Err(invalid(format!("剧本 {} 必须是非链接普通文件", configured.file))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
            Err(error) => return Err(invalid(format!("无法读取剧本 {}：{error}", configured.file))),
        }
        if !crate::is_scenario_xml_file_name(&configured.file) { continue; }
        let file = configured.file.to_ascii_lowercase();
        let removed = if file.starts_with("conquest_") {
            let list = if let Some(list) = catalog.conquest_list { list } else {
                if conquests.is_none() { conquests = Some(crate::inspect_conquest_list(root)?); }
                conquests.as_ref().unwrap()
            };
            if !list.initialized || list.opaque_entry_count > 0 { continue; }
            if conquest_files.is_none() {
                conquest_files = Some(crate::scenario_identity::conquest_scenario_file_names(catalog.project_root, list)?);
            }
            !conquest_files.as_ref().unwrap().contains(&file)
        } else {
            let list = if let Some(list) = catalog.battle_list { list } else {
                if battles.is_none() { battles = Some(crate::inspect_battle_presentation(root)?); }
                battles.as_ref().unwrap()
            };
            list.initialized && list.opaque_battle_count == 0
                && !list.battles.iter().any(|battle|
                    format!("battle_{}{}.xml", battle.series.to_ascii_lowercase(), battle.level) == file)
        };
        if removed { inactive.insert(configured.file.clone()); }
    }
    Ok(inactive)
}
