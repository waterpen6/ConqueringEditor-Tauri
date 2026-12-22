use super::*;

impl WorkspaceService {
    pub(super) fn prepare_country_visual_history_restore(
        &self,
        related: &RelatedCountryVisualEdit,
        direction: EditDirection,
    ) -> Result<PreparedRelatedCountryVisualRestore, CommandError> {
        let (current_path, current_contract, target_path, target_contract) = match direction {
            EditDirection::Undo => (
                &related.after_working_copy_path, &related.after_contract,
                &related.before_working_copy_path, &related.before_contract,
            ),
            EditDirection::Redo => (
                &related.before_working_copy_path, &related.before_contract,
                &related.after_working_copy_path, &related.after_contract,
            ),
        };
        let imported = self.managed_resources
            .get_typed::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
            .ok_or_else(|| history_conflict("历史记录关联的项目级国家视觉工作副本已失效"))?;
        if &imported.working_copy_path != current_path || &imported.contract != current_contract
            || verify_imported_country_visuals(imported).is_err()
        {
            return Err(history_conflict("当前国家视觉工作副本与国家历史记录不一致"));
        }
        let actual = inspect_country_visual_resources(target_path)?;
        if &actual != target_contract {
            return Err(history_conflict("国家视觉历史版本与国家反向差异不一致"));
        }
        Ok(PreparedRelatedCountryVisualRestore {
            target_path: target_path.clone(),
            target_contract: actual,
        })
    }

    pub(super) fn prepare_country_profile_history_restore(
        &self,
        related: &RelatedCountryProfileEdit,
        direction: EditDirection,
    ) -> Result<(PathBuf, CanonicalCountryProfileProject), CommandError> {
        let (current_path, current, target_path, target) = match direction {
            EditDirection::Undo => (
                &related.after_working_copy_path, related.after.as_ref(),
                &related.before_working_copy_path, related.before.as_ref(),
            ),
            EditDirection::Redo => (
                &related.before_working_copy_path, related.before.as_ref(),
                &related.after_working_copy_path, related.after.as_ref(),
            ),
        };
        let imported = self.managed_resources
            .get_typed::<ImportedCountryProfiles>(COUNTRY_PROFILES_IMPORT_ID)
            .ok_or_else(|| history_conflict("历史记录关联的国家通用档案已失效"))?;
        let actual = verify_imported_country_profiles(imported)
            .map_err(|_| history_conflict("当前国家通用档案无法通过资源复检"))?;
        if &imported.working_copy_path != current_path || &actual != current {
            return Err(history_conflict("当前国家通用档案与国家历史记录不一致"));
        }
        let actual = adapters::inspect_country_profiles(target_path)
            .map_err(|_| history_conflict("国家通用档案历史版本无法通过资源复检"))?;
        if &actual != target {
            return Err(history_conflict("国家通用档案历史版本与国家反向差异不一致"));
        }
        Ok((target_path.clone(), actual))
    }
}
