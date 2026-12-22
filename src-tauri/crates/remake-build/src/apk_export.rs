use super::*;

pub(super) struct StagedApkExport {
    file: tempfile::NamedTempFile,
    directory: PathBuf,
    bytes: u64,
}

fn export_error(error: impl std::fmt::Display) -> CommandError {
    CommandError::new("BUILD_OUTPUT_EXPORT_FAILED", format!("无法暂存 APK 输出：{error}"), true)
        .field("outputDirectory")
}

impl StagedApkExport {
    pub(super) fn prepare(source: &Path, directory: &Path) -> Result<Self, CommandError> {
        let directory = resolve_build_output_directory(directory)?;
        let mut source = BufReader::with_capacity(1024 * 1024, fs::File::open(source).map_err(export_error)?);
        let mut file = tempfile::NamedTempFile::new_in(&directory).map_err(export_error)?;
        let bytes = io::copy(&mut source, file.as_file_mut()).map_err(export_error)?;
        file.as_file().sync_all().map_err(export_error)?;
        fs2::FileExt::lock_shared(file.as_file()).map_err(export_error)?;
        if file.as_file().metadata().map_err(export_error)?.len() != bytes {
            return Err(export_error("APK 暂存大小在回读时变化"));
        }
        Ok(Self { file, directory, bytes })
    }

    pub(super) fn path(&self) -> &Path { self.file.path() }

    pub(super) fn directory(&self) -> &Path { &self.directory }

    
    
    fn matches_verified_file(&self, artifact: &BuildArtifact) -> Result<bool, CommandError> {
        Ok(self.bytes == artifact.bytes
            && fs::canonicalize(self.path()).map_err(export_error)? == artifact.path
            && self.file.as_file().metadata().map_err(export_error)?.len() == self.bytes)
    }

    pub(super) fn finish(self, mut artifact: BuildArtifact, variant: BuildVariant) -> Result<BuildArtifact, CommandError> {
        if !self.matches_verified_file(&artifact)? {
            return Err(CommandError::new("BUILD_OUTPUT_EXPORT_MISMATCH",
                "暂存 APK 与已复检产物不一致，未生成输出文件", false).field("outputDirectory"));
        }
        let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)
            .map_err(|error| CommandError::internal(format!("系统时间早于 Unix 纪元：{error}")))?.as_millis();
        let abi_label = if artifact.abis.len() == BuildTargetAbi::Universal.expected_abis().len()
            && BuildTargetAbi::Universal.expected_abis().iter()
                .all(|expected| artifact.abis.iter().any(|abi| abi == expected)) {
            "universal"
        } else { artifact.abis.first().map_or("unknown", String::as_str) };
        let stem = format!("WorldConqueror2-ModPackage-{}-{abi_label}-{timestamp}", variant.request_name());
        let target = unique_build_output_path(&self.directory, &stem)?;
        let persisted = self.file.persist_noclobber(&target).map_err(|error| export_error(error.error))?;
        persisted.sync_all().map_err(|error| {
            let _ = fs::remove_file(&target);
            export_error(error)
        })?;
        artifact.path = fs::canonicalize(&target).map_err(|error| {
            let _ = fs::remove_file(&target);
            export_error(error)
        })?;
        Ok(artifact)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn artifact(path: &Path) -> BuildArtifact {
        BuildArtifact { path: path.to_owned(), bytes: fs::metadata(path).unwrap().len(),
            sha256: sha256_file(path).unwrap(), abis: vec!["x86".into()],
            slimming_report: None, mumu_acceptance: None }
    }

    #[test]
    fn failed_verification_discards_staging_and_preserves_existing_exports() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("source.apk");
        fs::write(&source, b"independent snapshot").unwrap();
        let output = directory.path().join("output");
        fs::create_dir(&output).unwrap();
        let existing = output.join("previous.apk");
        fs::write(&existing, b"previous package").unwrap();
        let staged = StagedApkExport::prepare(&source, &output).unwrap();
        assert_eq!(fs::read_dir(&output).unwrap().count(), 2);
        drop(staged);
        assert_eq!(fs::read_dir(&output).unwrap().count(), 1);
        assert_eq!(fs::read(existing).unwrap(), b"previous package");
    }

    #[test]
    fn a_different_file_cannot_be_published_as_the_verified_staging_file() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("source.apk");
        fs::write(&source, b"first package").unwrap();
        let checked = artifact(&source);
        fs::write(&source, b"other package").unwrap();
        let output = directory.path().join("output");
        fs::create_dir(&output).unwrap();
        let staged = StagedApkExport::prepare(&source, &output).unwrap();
        assert_eq!(staged.finish(checked, BuildVariant::Coexist).unwrap_err().code, "BUILD_OUTPUT_EXPORT_MISMATCH");
        assert_eq!(fs::read_dir(output).unwrap().count(), 0);
    }

    #[cfg(windows)]
    #[test]
    fn staging_rejects_concurrent_content_writes_while_verification_reads_it() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("source.apk");
        fs::write(&source, b"immutable checked content").unwrap();
        let staged = StagedApkExport::prepare(&source, directory.path()).unwrap();
        let mut writer = fs::OpenOptions::new().write(true).open(staged.path()).unwrap();
        assert!(writer.write_all(b"altered").is_err());
        assert_eq!(fs::read(staged.path()).unwrap(), b"immutable checked content");
    }

    #[test]
    fn exported_bytes_and_installation_snapshot_are_independent() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("source.apk");
        fs::write(&source, b"checked package").unwrap();
        let output = directory.path().join("output");
        fs::create_dir(&output).unwrap();
        let staged = StagedApkExport::prepare(&source, &output).unwrap();
        let checked = artifact(&fs::canonicalize(staged.path()).unwrap());
        let exported = staged.finish(checked, BuildVariant::Coexist).unwrap();
        assert_eq!(sha256_file(&exported.path).unwrap(), exported.sha256);
        fs::write(&exported.path, b"user replaces exported file").unwrap();
        assert_eq!(fs::read(source).unwrap(), b"checked package");
        assert_eq!(fs::read_dir(output).unwrap().count(), 1);
    }
}
