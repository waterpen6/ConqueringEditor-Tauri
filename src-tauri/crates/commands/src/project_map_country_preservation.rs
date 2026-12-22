use super::*;
use adapters::{COUNTRY_DISPLAY_NAMES_FILE, COUNTRY_PROFILES_FILE};

impl WorkspaceService {
    pub(super) fn stage_map_country_preservation(
        &self,
        root: &Path,
        assets: &Path,
        staged: &Path,
        removed_scenarios: &BTreeSet<String>,
    ) -> Result<country_cleanup::CountryCleanup, CommandError> {
        if removed_scenarios.is_empty() {
            return Ok(country_cleanup::CountryCleanup::default());
        }
        let pending = self.managed_resources.get_typed::<ImportedCountryProfiles>(COUNTRY_PROFILES_IMPORT_ID)
            .filter(|resource| self.managed_resources.deployed_working_copy_path(COUNTRY_PROFILES_IMPORT_ID)
                != Some(resource.working_copy_path.as_path()));
        let project = match pending {
            Some(resource) => verify_imported_country_profiles(resource)?,
            None => adapters::inspect_country_profiles(assets)?,
        };
        let mut files = discover_scenario_resources(root)?.into_iter()
            .map(|resource| resource.file_name).collect::<BTreeSet<_>>();
        for file in ["conquest.xml", "tutorails.xml"] {
            if assets.join(file).is_file() { files.insert(file.into()); }
        }
        let mut scenarios = BTreeMap::new();
        for file in files {
            
            let imported = self.imported_scenarios.values().find(|scenario| {
                scenario.source_path == assets.join(&file)
            });
            let countries = match imported {
                Some(scenario) => load_verified_scenario_xml_inspection(
                    &scenario.working_copy_path, &scenario.contract,
                )?.scenario.countries,
                None => adapters::inspect_scenario_profile_countries(&assets.join(&file))?,
            };
            scenarios.insert(file, countries);
        }
        let generated = adapters::preserve_scenario_country_profiles(&project, &scenarios, removed_scenarios)?;
        if generated.project == project || (!project.initialized && generated.project.profiles.is_empty()) {
            return Ok(country_cleanup::CountryCleanup::default());
        }

        let mut result = country_cleanup::CountryCleanup::default();
        if pending.is_some() {
            match fs::read(staged.join(COUNTRY_DISPLAY_NAMES_FILE)) {
                Ok(bytes) => adapters::verify_country_display_names_projection(
                    &bytes, &adapters::inspect_country_profiles(assets)?,
                )?,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(CommandError::internal(format!("无法读取国家显示名：{error}"))),
            }
            self.persist_project_session_checkpoint()?;
            result.consumed_drafts.insert(COUNTRY_PROFILES_IMPORT_ID.into());
            let names = adapters::generate_country_display_names(&generated.project)?;
            write_atomic(&staged.join(COUNTRY_DISPLAY_NAMES_FILE), &names)?;
            if fs::read(staged.join(COUNTRY_DISPLAY_NAMES_FILE)).map_err(|error| CommandError::internal(error.to_string()))? != names {
                return Err(CommandError::internal("保留国家显示名的独立回读结果不一致"));
            }
            result.written += 1;
        }
        
        
        write_atomic(&staged.join(COUNTRY_PROFILES_FILE), &generated.bytes)?;
        if adapters::inspect_country_profiles(staged)? != generated.project {
            return Err(CommandError::internal("保留国家静态资料的独立回读结果不一致"));
        }
        result.consumed_drafts.insert(COUNTRY_PROFILES_IMPORT_ID.into());
        result.written += 1;
        Ok(result)
    }
}
