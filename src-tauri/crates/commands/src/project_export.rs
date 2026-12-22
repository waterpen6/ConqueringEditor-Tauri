use super::*;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportGameProjectPayload {
    pub target_path: String,
}

pub struct GameProjectExportSnapshot {
    pub operation_id: String,
    pub project_root: PathBuf,
    pub working_copy_root: PathBuf,
    pub checkpoint: ProjectSessionCheckpoint,
    pub completed_transactions: BTreeMap<PathBuf, String>,
    pub transaction: storage::AtomicFileTransaction,
}

impl WorkspaceService {
    pub fn prepare_game_project_export(
        &self,
        request: CommandEnvelope<ExportGameProjectPayload>,
    ) -> Result<GameProjectExportSnapshot, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let project_root = self.root.clone()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        let recovery = settle_deployment_recovery(&project_root)?;
        if recovery.requires_attention {
            return Err(deployment_recovery_error(&recovery));
        }
        let completed_transactions = recovery.entries.into_iter()
            .filter(|entry| matches!(entry.state.as_str(), "committed" | "rolledBack" | "recovered"))
            .filter_map(|entry| entry.manifest_sha256.map(|hash| (PathBuf::from(entry.transaction_path), hash)))
            .collect();
        let summary = self.project_summary()?;
        if summary.dirty || !self.pending_batch_adoptions.is_empty() {
            return Err(CommandError::new("PROJECT_EXPORT_UNSAVED", "工程尚有未完成的保存，请保存完成后导出。", true));
        }
        let working_copy_root = self.working_copy_root.clone()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let target = Path::new(request.payload.target_path.trim());
        if target.extension().and_then(|value| value.to_str()).is_none_or(|value| !value.eq_ignore_ascii_case("zip")) {
            return Err(CommandError::new("INVALID_EXPORT_TARGET", "游戏工程必须导出为 .zip 文件。", false));
        }
        let transaction = storage::prepare_atomic_file_write(target, &request.operation_id)?;
        if transaction.target_path().starts_with(&project_root)
            || transaction.target_path().starts_with(&working_copy_root)
        {
            return Err(CommandError::new("UNSAFE_PATH", "请选择工程目录和编辑器工作副本之外的位置保存压缩包。", false));
        }
        Ok(GameProjectExportSnapshot {
            operation_id: request.operation_id,
            project_root,
            working_copy_root,
            checkpoint: self.prepare_project_session_checkpoint()?,
            completed_transactions,
            transaction,
        })
    }
}
