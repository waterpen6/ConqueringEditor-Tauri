use super::*;
use adapters::{inspect_country_profile_reference_ids as country_ids, COUNTRY_DISPLAY_NAMES_FILE, COUNTRY_PROFILES_FILE};

#[derive(Default)]
pub(super) struct CountryCleanup {
    pub written: usize,
    pub removed_ids: BTreeSet<String>,
    pub consumed_drafts: BTreeSet<String>,
}

impl WorkspaceService {
    pub(super) fn stage_map_country_cleanup(
        &self, root: &Path, assets: &Path, staged: &Path,
        removed_scenarios: &BTreeSet<String>, removes_all_maps: bool,
    ) -> Result<CountryCleanup, CommandError> {
        let pending = self.managed_resources.get_typed::<ImportedCountryProfiles>(COUNTRY_PROFILES_IMPORT_ID)
            .filter(|resource| self.managed_resources.deployed_working_copy_path(COUNTRY_PROFILES_IMPORT_ID)
                != Some(resource.working_copy_path.as_path()));
        let project = match pending {
            Some(resource) => verify_imported_country_profiles(resource)?,
            None => adapters::inspect_country_profiles(assets)?,
        };
        let display_names = match pending {
            Some(_) if project.initialized => Some(adapters::generate_country_display_names(&project)?),
            _ => match fs::read(staged.join(COUNTRY_DISPLAY_NAMES_FILE)) {
                Ok(bytes) => Some(bytes),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(error) => return Err(cleanup_error(format!("无法读取国家显示名：{error}"))),
            },
        };
        let mut available = project.profiles.iter().map(|profile| profile.country.id.clone()).collect::<BTreeSet<_>>();
        if let Some(bytes) = &display_names { available.extend(country_ids(bytes)?); }
        if pending.is_some() {
            available.extend(adapters::inspect_country_profiles(assets)?.profiles.into_iter().map(|profile| profile.country.id));
        }
        let mut removed_candidates = BTreeSet::new();
        let mut retained = BTreeSet::new();
        let mut scenarios = discover_scenario_resources(root)?.into_iter()
            .map(|resource| resource.file_name).collect::<BTreeSet<_>>();
        for file in ["conquest.xml", "tutorails.xml"] {
            if assets.join(file).is_file() { scenarios.insert(file.into()); }
        }
        for file in &scenarios {
            let bytes = fs::read(assets.join(file)).map_err(|error| cleanup_error(format!("无法核对剧本 {file} 的国家：{error}")))?;
            let countries = country_ids(&bytes)?;
            if removed_scenarios.contains(file) { removed_candidates.extend(countries); }
            else { retained.extend(countries); }
        }
        
        for scenario in self.imported_scenarios.values() {
            if scenario.source_path.parent() != Some(assets) { continue; }
            let Some(file) = scenario.source_path.file_name().and_then(|name| name.to_str()) else { continue; };
            let inspection = load_verified_scenario_xml_inspection(&scenario.working_copy_path, &scenario.contract)?;
            let countries = inspection.scenario.countries.into_iter().map(|country| country.id);
            if removed_scenarios.contains(file) { removed_candidates.extend(countries); }
            else { retained.extend(countries); }
        }
        let candidates = if removes_all_maps { &available } else { &removed_candidates };
        let removed_ids = candidates.intersection(&available).filter(|id| !retained.contains(*id)).cloned().collect::<BTreeSet<_>>();
        let removed_files = removed_scenarios.iter().map(|file| file.to_ascii_lowercase()).collect::<BTreeSet<_>>();
        let mut expected = project.clone();
        expected.profiles.retain(|profile| !removed_ids.contains(&profile.country.id));
        expected.scenario_overrides.retain(|entry| !removed_ids.contains(&entry.country_id)
            && !removed_files.contains(&entry.scenario_file_name.to_ascii_lowercase()));
        let next_names = display_names.as_ref().map(|bytes| {
            let bytes = adapters::remove_xml_resource_entries(bytes, "country_display_names", "country", "id", &removed_ids)?;
            let bytes = adapters::remove_xml_resource_entries(&bytes, "country_display_names", "override", "id", &removed_ids)?;
            adapters::remove_xml_resource_entries(&bytes, "country_display_names", "override", "scenario", removed_scenarios)
        }).transpose()?;
        if expected == project && next_names == display_names && (pending.is_none() || removed_ids.is_empty()) {
            return Ok(CountryCleanup::default());
        }

        let mut result = CountryCleanup { removed_ids, ..CountryCleanup::default() };
        if pending.is_some() {
            match fs::read(staged.join(COUNTRY_DISPLAY_NAMES_FILE)) {
                Ok(bytes) => adapters::verify_country_display_names_projection(&bytes, &adapters::inspect_country_profiles(assets)?)?,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(cleanup_error(format!("无法复核国家显示名：{error}"))),
            }
            
            self.persist_project_session_checkpoint()?;
            result.consumed_drafts.insert(COUNTRY_PROFILES_IMPORT_ID.into());
        }
        if expected.initialized {
            let generated = adapters::generate_country_profiles(&expected)?;
            write_atomic(&staged.join(COUNTRY_PROFILES_FILE), &generated.bytes)?;
            if adapters::inspect_country_profiles(staged)? != generated.project {
                return Err(cleanup_error("国家静态资料清理后的独立回读结果不一致"));
            }
            result.written += 1;
        }
        if let Some(bytes) = next_names {
            write_atomic(&staged.join(COUNTRY_DISPLAY_NAMES_FILE), &bytes)?;
            let actual = fs::read(staged.join(COUNTRY_DISPLAY_NAMES_FILE))
                .map_err(|error| cleanup_error(format!("无法回读国家显示名：{error}")))?;
            if actual != bytes || !country_ids(&actual)?.is_disjoint(&result.removed_ids) {
                return Err(cleanup_error("国家显示名清理后的独立回读结果不一致"));
            }
            result.written += 1;
        }
        Ok(result)
    }
}

fn cleanup_error(message: impl Into<String>) -> CommandError {
    CommandError::new("MAP_COUNTRY_CLEANUP_BLOCKED", message, false)
}
