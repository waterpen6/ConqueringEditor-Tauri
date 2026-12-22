use super::*;

pub(super) enum ReplacementStaging {
    Directory(storage::DirectoryExchange),
    Validation {
        transaction: storage::WorkingCopyTransaction,
        _temporary: tempfile::TempDir,
        writable: BTreeSet<String>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_validation_writes_cannot_change_live_or_undeclared_files() {
        let root = tempfile::tempdir().unwrap();
        let assets = root.path().join("app/src/main/assets");
        fs::create_dir_all(&assets).unwrap();
        fs::create_dir(root.path().join(".conquering-map-exchange")).unwrap();
        fs::write(assets.join("changed.bin"), b"before").unwrap();
        fs::write(assets.join("retained.bin"), b"retained").unwrap();
        let stage = ReplacementStaging::prepare(&assets, root.path(), "validation-test",
            BTreeSet::from(["changed.bin".into()]), true, &|| false).unwrap();
        stage.stage_file(Path::new("changed.bin"), b"after").unwrap();
        assert!(stage.stage_file(Path::new("retained.bin"), b"bad").is_err());
        assert_eq!(fs::read(assets.join("changed.bin")).unwrap(), b"before");
        assert_eq!(fs::read(assets.join("retained.bin")).unwrap(), b"retained");
        assert_eq!(fs::read(stage.staging_root().join("changed.bin")).unwrap(), b"after");
        assert!(stage.commit().is_err());
    }
}

impl ReplacementStaging {
    pub(super) fn prepare(assets: &Path, root: &Path, operation: &str,
        writable: BTreeSet<String>, detached: bool, canceled: &dyn Fn() -> bool) -> Result<Self, CommandError> {
        if !detached {
            return prepare_directory_exchange_cancellable(assets,
                &deployment_transaction_root(root, DeployTargetScope::Assets), operation, canceled).map(Self::Directory);
        }
        if canceled() { return Err(operation_canceled()); }
        
        
        let temporary = tempfile::Builder::new().prefix("validation-").tempdir_in(root.join(".conquering-map-exchange"))
            .map_err(|error| CommandError::internal(error.to_string()))?;
        let transaction = storage::prepare_derived_working_copy_with_changes(assets, temporary.path(), operation, &writable)?;
        Ok(Self::Validation { transaction, _temporary: temporary, writable })
    }

    pub(super) fn staging_root(&self) -> &Path {
        match self { Self::Directory(value) => value.staging_root(), Self::Validation { transaction, .. } => transaction.staging_root() }
    }

    fn writable_path(&self, relative: &Path) -> Result<PathBuf, CommandError> {
        let name = relative.to_str().ok_or_else(|| CommandError::internal("地图暂存路径编码无效"))?.replace('\\', "/");
        if let Self::Validation { writable, .. } = self {
            if !writable.contains(&name) { return Err(CommandError::internal("地图暂存写入路径未声明")); }
        }
        let mut path = self.staging_root().to_path_buf();
        for part in relative.components() {
            if !matches!(part, std::path::Component::Normal(_)) { return Err(CommandError::internal("地图暂存路径越界")); }
            path.push(part);
            match fs::symlink_metadata(&path) {
                Ok(metadata) if source_entry_is_link_like(&metadata) => return Err(CommandError::internal("地图暂存路径包含链接")),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
                Err(error) => return Err(CommandError::internal(error.to_string())),
                _ => {},
            }
        }
        Ok(path)
    }

    pub(super) fn stage_file(&self, relative: &Path, bytes: &[u8]) -> Result<(), CommandError> {
        if let Self::Directory(value) = self { return value.stage_file(relative, bytes); }
        let path = self.writable_path(relative)?;
        if let Some(parent) = path.parent() { fs::create_dir_all(parent).map_err(|error| CommandError::internal(error.to_string()))?; }
        
        
        fs::write(path, bytes).map_err(|error| CommandError::internal(error.to_string()))
    }

    pub(super) fn stage_files(&self, files: &[(PathBuf, Vec<u8>)]) -> Result<(), CommandError> {
        if let Self::Directory(value) = self { return value.stage_files(files); }
        let names = files.iter().map(|(name, _)| name).collect::<BTreeSet<_>>();
        if names.len() != files.len() { return Err(CommandError::internal("地图批量暂存路径重复")); }
        let workers = std::thread::available_parallelism().map(usize::from).unwrap_or(1).min(8).min(files.len()).max(1);
        std::thread::scope(|scope| {
            let jobs = (0..workers).map(|worker| scope.spawn(move || files.iter().skip(worker).step_by(workers)
                .try_for_each(|(path, bytes)| self.stage_file(path, bytes)))).collect::<Vec<_>>();
            let results = jobs.into_iter().map(|job| job.join()
                .unwrap_or_else(|_| Err(CommandError::internal("地图批量暂存线程异常退出")))).collect::<Vec<_>>();
            results.into_iter().collect::<Result<Vec<_>, _>>().map(|_| ())
        })
    }

    pub(super) fn remove_staged_file(&self, relative: &Path) -> Result<bool, CommandError> {
        if let Self::Directory(value) = self { return value.remove_staged_file(relative); }
        match fs::remove_file(self.writable_path(relative)?) {
            Ok(()) => Ok(true), Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(CommandError::internal(error.to_string())),
        }
    }

    pub(super) fn commit(self) -> Result<storage::DirectoryExchangeResult, CommandError> {
        match self { Self::Directory(value) => value.commit(), Self::Validation { .. } => Err(CommandError::internal("验证副本不能作为目录事务发布")) }
    }
}
