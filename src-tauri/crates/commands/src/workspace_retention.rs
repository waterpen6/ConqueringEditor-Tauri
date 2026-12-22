use super::*;

#[derive(Clone, PartialEq, Eq)]
pub struct WorkspaceRetentionSnapshot {
    pub root: PathBuf,
    pub project: Option<PathBuf>,
    pub session_id: Option<String>,
    revision: Option<u64>,
    pub protected_paths: Vec<PathBuf>,
}

impl WorkspaceService {
    pub fn storage_maintenance_root(&mut self) -> Result<PathBuf, CommandError> {
        self.ensure_working_copy_lock("application-storage-retention")?;
        self.working_copy_root.clone().ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))
    }

    pub fn prepare_storage_retention(
        &mut self,
    ) -> Result<Option<WorkspaceRetentionSnapshot>, CommandError> {
        if self.detached_map_exchange
            || self.semantic_history_interruption.is_some()
            || self.root.is_some() && self.semantic_history.is_none()
            || !self.pending_batch_adoptions.is_empty()
            || !self.deploy_plans.is_empty()
        {
            return Ok(None);
        }
        self.ensure_working_copy_lock("workspace-retention")?;
        let root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .clone();
        let mut protected_paths = Vec::new();
        protected_paths.extend(self.map_visual_compatibility_jobs.values().flat_map(|job| job.protected_paths()));
        protected_paths.extend(self.root.iter().cloned());
        if self.root.is_some() {
            for resource in self.project_session_resources(&root)? {
                for locator in std::iter::once(&resource.current_version)
                    .chain(std::iter::once(&resource.saved_version))
                    .chain(resource.deployed_version.iter())
                {
                    protected_paths.push(root.join(locator));
                }
                if let Some(source) = resource.source_path {
                    protected_paths.push(source.into());
                }
            }
            for snapshot in self.scenario_import_snapshots.values() {
                protected_paths.push(snapshot.scenario.working_copy_path.clone());
                protected_paths.push(snapshot.scenario.source_path.clone());
                if let Some(baseline) = &snapshot.string_tables {
                    protected_paths.push(baseline.working_copy_path.clone());
                }
                if let Some(baseline) = &snapshot.battle_presentation {
                    protected_paths.push(baseline.working_copy_path.clone());
                }
            }
            for candidates in self.imported_battle_entry_candidates.values() {
                protected_paths.push(candidates.working_copy_path.clone());
                protected_paths.push(candidates.source_root.clone());
            }
        }
        protected_paths.sort();
        protected_paths.dedup();
        Ok(Some(WorkspaceRetentionSnapshot {
            root,
            project: self.root.clone(),
            session_id: self.session_id.clone(),
            revision: self.summary.as_ref().map(|summary| summary.revision),
            protected_paths,
        }))
    }

    pub fn accept_storage_retention(
        &mut self,
        snapshot: &WorkspaceRetentionSnapshot,
        plan: storage::WorkingCopyRetentionPlan,
    ) -> Result<Option<storage::RetiredWorkingCopyData>, CommandError> {
        if self.prepare_storage_retention()?.as_ref() != Some(snapshot) {
            return Ok(None);
        }
        plan.retire().map(Some)
    }

    pub fn accept_development_retention(
        &mut self,
        snapshot: &WorkspaceRetentionSnapshot,
        plan: storage::DevelopmentRetentionPlan,
    ) -> Result<Option<storage::RetiredWorkingCopyData>, CommandError> {
        if self.prepare_storage_retention()?.as_ref() != Some(snapshot) {
            return Ok(None);
        }
        plan.retire().map(Some)
    }
}
