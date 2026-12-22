use super::*;

pub(super) fn verify_file_batch(
    resource: &ImportedGameplayRules,
    staged_assets: &Path,
    applied_files: &[String],
    removed_files: &[String],
) -> Result<(), CommandError> {
    
    
    let temporary = tempfile::tempdir()
        .map_err(|error| CommandError::internal(format!("无法准备玩法规则校验目录：{error}")))?;
    let mut copied = BTreeSet::new();
    let mut copy_input = |name: &str| -> Result<(), CommandError> {
        let relative = deployment_relative_path(DeployTargetScope::Assets, DeployTargetScope::App, name)?;
        if !copied.insert(relative.to_ascii_lowercase()) {
            return Ok(());
        }
        if removed_files.iter().any(|path| path.eq_ignore_ascii_case(&relative)) {
            return Ok(());
        }
        let changed = applied_files.iter().any(|path| path.eq_ignore_ascii_case(&relative));
        let source = if changed { staged_assets } else { &resource.source_assets_root };
        let path = source.join(name);
        if !changed {
            match fs::symlink_metadata(&path) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(error) => return Err(CommandError::new(
                    "DEPLOYMENT_VERIFICATION_FAILED", format!("无法读取玩法校验依赖 {name}：{error}"), false,
                )),
                Ok(_) => {},
            }
        }
        
        let bytes = read_working_copy_file(source, &path)?;
        storage::write_atomic(&temporary.path().join(name), &bytes)
    };
    copy_input(GAMEPLAY_RULES_FILE)?;
    for name in adapters::gameplay_icon_names(&resource.project) {
        copy_input(&name)?;
    }
    for name in ["battlelist.xml", "conquestlist.xml"] { copy_input(name)?; }
    for configured in &resource.project.scenarios { copy_input(&configured.file)?; }
    let inactive = adapters::inactive_gameplay_scenario_files(temporary.path(), &resource.project,
        adapters::GameplayScenarioCatalog::new(resource.project_root()?))?;
    for id in resource.project.maps.iter().map(|map| map.map_id)
        .chain(resource.project.scenarios.iter().filter(|scenario| !inactive.contains(&scenario.file)).map(|scenario| scenario.map_id))
    {
        copy_input(&format!("area{id}.bin"))?;
    }
    for configured in resource.project.scenarios.iter().filter(|scenario| !inactive.contains(&scenario.file)) {
        let path = temporary.path().join(&configured.file);
        let bytes = read_working_copy_file(temporary.path(), &path)?;
        let scenario = adapters::parse_scenario_xml(&bytes, &configured.file)?;
        for name in adapters::scenario_runtime_dependency_names(&scenario) {
            copy_input(&name)?;
        }
    }
    let portraits = resource.project.scenarios.iter().filter(|scenario| !inactive.contains(&scenario.file))
        .filter_map(|scenario| scenario.llm.as_ref()).flat_map(|llm| &llm.countries)
        .map(|country| country.portrait.as_str()).filter(|name| !name.is_empty()).collect::<BTreeSet<_>>();
    if !portraits.is_empty() {
        copy_input(adapters::GENERAL_PORTRAITS_CONFIG_FILE)?;
        for name in adapters::general_portrait_reference_file_names(temporary.path(), &portraits)? {
            copy_input(&name)?;
        }
    }
    
    
    resource.verify_staged(temporary.path())
}
