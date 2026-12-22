use super::*;

impl WorkspaceService {
    pub(super) fn materialize_edit_version(
        &self,
        operation_id: &str,
        import_id: &str,
        imported: &ImportedPackage,
        encoded: Vec<ArtifactStateFile>,
        spatial_mutation: SpatialMutation,
        verify: impl FnOnce(&BTreeMap<u32, CanonicalMap>) -> Result<(), CommandError>,
    ) -> Result<
        (
            PathBuf,
            ProjectArtifactContract,
            BTreeMap<u32, CanonicalMap>,
        ),
        CommandError,
    > {
        let versions_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .join("versions")
            .join(import_id);
        let mut allowed_changed_files = encoded
            .iter()
            .map(|file| file.relative_path.clone())
            .collect::<BTreeSet<_>>();
        if allowed_changed_files.len() != encoded.len() {
            return Err(CommandError::internal("编辑事务包含重复的目标文件路径"));
        }
        let transaction = if matches!(spatial_mutation, SpatialMutation::Resize { .. }) {
            
            prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?
        } else {
            storage::prepare_derived_working_copy_with_changes(
                &imported.working_copy_path, &versions_root, operation_id, &allowed_changed_files,
            )?
        };
        for file in encoded {
            write_atomic(
                &transaction.staging_root().join(&file.relative_path),
                &file.bytes,
            )?;
        }
        if let SpatialMutation::Resize { map_id } = spatial_mutation {
            let generated = adapters::materialize_project_map_resize_assets(
                &imported.working_copy_path, transaction.staging_root(),
                &imported.contract, map_id,
                |path, bytes| {
                    let destination = transaction.staging_root().join(path);
                    match bytes {
                        Some(bytes) => write_atomic(&destination, bytes),
                        None => fs::remove_file(&destination).map_err(|error|
                            CommandError::new("WORKING_COPY_VERIFICATION_FAILED",
                                format!("无法移除派生副本的旧地图资源 {path}：{error}"), true)),
                    }
                },
            )?;
            allowed_changed_files.extend(generated);
        }
        let (after_contract, maps) = match spatial_mutation {
            SpatialMutation::Resize { map_id } => {
                let contract = refresh_project_artifact_contract_for_map_resize(
                    transaction.staging_root(),
                    &imported.contract,
                    &allowed_changed_files,
                    map_id,
                )?;
                let maps = load_project_artifact_working_copy(transaction.staging_root(), &contract)?;
                (contract, maps)
            }
            _ => adapters::refresh_project_artifact_contract_and_maps(
                transaction.staging_root(),
                &imported.contract,
                &allowed_changed_files,
            )?,
        };
        let maps = maps
            .into_iter()
            .map(|map| (map.map_id, map))
            .collect::<BTreeMap<_, _>>();
        if !viewport_topologies_match(&imported.maps, &maps, spatial_mutation) {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "派生工作副本意外改变了地图网格、标签或空间索引身份",
                false,
            ));
        }
        verify(&maps)?;
        let after_path = transaction.commit()?;
        Ok((after_path, after_contract, maps))
    }


    pub(super) fn restore_edit_version(
        &mut self,
        edit: &SemanticEdit,
        direction: EditDirection,
        next_revision: u64,
    ) -> Result<(), CommandError> {
        match &edit.target {
            SemanticEditTarget::Map { .. } => {
                self.restore_map_edit_version(edit, direction, next_revision)
            }
            SemanticEditTarget::ScenarioLifecycle { .. }
            | SemanticEditTarget::ScenarioArea { .. }
            | SemanticEditTarget::ScenarioAreaEnable { .. }
            | SemanticEditTarget::ScenarioAreaBrush { .. }
            | SemanticEditTarget::ScenarioAreaBatch { .. }
            | SemanticEditTarget::ScenarioDialogues { .. }
            | SemanticEditTarget::ScenarioDiplomacy { .. }
            | SemanticEditTarget::ScenarioMaintenance { .. }
            | SemanticEditTarget::ScenarioTax { .. }
            | SemanticEditTarget::ScenarioWorldWrap { .. }
            | SemanticEditTarget::ScenarioCountries { .. } => {
                self.restore_scenario_edit_version(edit, direction)
            }
            SemanticEditTarget::ArmyDefinitions { .. }
            | SemanticEditTarget::CardDefinitions { .. }
            | SemanticEditTarget::CardUi { .. }
            | SemanticEditTarget::MainHud { .. }
            | SemanticEditTarget::MainMenuBackgrounds { .. }
            | SemanticEditTarget::MainMenuTitleAtlases { .. }
            | SemanticEditTarget::GeneralPortraits { .. }
            | SemanticEditTarget::CountryVisuals { .. }
            | SemanticEditTarget::CommanderDefinitions { .. }
            | SemanticEditTarget::CommanderIdentityRename { .. }
            | SemanticEditTarget::AppBuildIdentity { .. } => {
                self.restore_definition_edit_version(edit, direction)
            }
            SemanticEditTarget::CampaignCardAtlases { .. }
            | SemanticEditTarget::BattleEntryAtlases { .. }
            | SemanticEditTarget::BattlePresentation { .. }
            | SemanticEditTarget::ConquestList { .. }
            | SemanticEditTarget::BattleMusic { .. }
            | SemanticEditTarget::SoundEffects { .. }
            | SemanticEditTarget::GameplayRules { .. }
            | SemanticEditTarget::MapDisplay { .. }
            | SemanticEditTarget::CountryProfiles { .. }
            | SemanticEditTarget::MapObjectScale { .. }
            | SemanticEditTarget::AssetLibrary { .. }
            | SemanticEditTarget::AppIcons { .. }
            | SemanticEditTarget::AppNames { .. }
            | SemanticEditTarget::MedalRules { .. }
            | SemanticEditTarget::StringTables { .. } => {
                self.restore_presentation_edit_version(edit, direction)
            }
            SemanticEditTarget::EventDocument { .. } => {
                self.restore_event_edit_version(edit, direction)
            }
        }
    }
}
