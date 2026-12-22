use super::*;

impl WorkspaceService {
    pub fn manage_mod_release(
        &self,
        request: CommandEnvelope<ReleaseRequest>,
    ) -> Result<CommandResult<ReleaseView>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        self.ensure_no_deployment_recovery_attention()?;
        let summary = self.project_summary()?;
        let root = self
            .root
            .as_ref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        let value = remake_build::mod_release::manage(root, request.payload)?;
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: summary.revision,
            value,
            warnings: Vec::new(),
        })
    }
}
