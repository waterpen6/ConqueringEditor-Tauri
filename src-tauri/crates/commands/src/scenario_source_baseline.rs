use std::path::Path;
use domain::CommandError;



pub(crate) fn recover_legacy_baseline(
    source: &Path, deployed: &Path, file_name: &str, areas_enable: &str,
) -> Result<Option<String>, CommandError> {
    if !source.join(file_name).try_exists().map_err(|error|
        CommandError::new("SCENARIO_BASELINE_READ_FAILED", format!("无法读取剧本来源：{error}"), true))? {
        return Ok(None);
    }
    let retained = adapters::scenario_owned_source_fingerprint(deployed, file_name, areas_enable)?;
    let current = adapters::scenario_owned_source_fingerprint(source, file_name, areas_enable)?;
    Ok((retained == current).then_some(retained))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn shared_enable_baseline_recovers_only_unchanged_source() {
        let source = tempfile::tempdir().unwrap();
        let deployed = tempfile::tempdir().unwrap();
        for root in [source.path(), deployed.path()] {
            fs::write(root.join("battle_allies1.xml"), br#"<battle map="1" areasenable="conquest_1.bin"/>"#).unwrap();
            fs::write(root.join("conquest_1.bin"), [1, 0, 0, 0, 1]).unwrap();
        }
        assert!(recover_legacy_baseline(source.path(), deployed.path(), "battle_allies1.xml", "conquest_1.bin").unwrap().is_some());
        fs::write(source.path().join("conquest_1.bin"), [1, 0, 0, 0, 0]).unwrap();
        assert!(recover_legacy_baseline(source.path(), deployed.path(), "battle_allies1.xml", "conquest_1.bin").unwrap().is_none());
        fs::write(source.path().join("conquest_1.bin"), [1, 0, 0, 0, 1]).unwrap();
        fs::write(source.path().join("battle_allies1.xml"), br#"<battle map="2" areasenable="conquest_1.bin"/>"#).unwrap();
        assert!(recover_legacy_baseline(source.path(), deployed.path(), "battle_allies1.xml", "conquest_1.bin").unwrap().is_none());
    }
}
