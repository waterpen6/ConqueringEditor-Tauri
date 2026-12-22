
use super::ProjectMapCatalog;
use domain::CommandError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, io::Read, path::{Path, PathBuf}};

const SCHEMA: &str = "project-map-catalog-v1-native-source-v6";
const MAX_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CachedCatalog {
    schema: String,
    checksum: String,
    catalog: ProjectMapCatalog,
}

fn cache_path(root: &Path, project: &str) -> Option<PathBuf> {
    let directory = root.join("project-map-catalog-cache");
    if !directory.exists() { fs::create_dir_all(&directory).ok()?; }
    let metadata = fs::symlink_metadata(&directory).ok()?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() { return None; }
    let canonical_root = fs::canonicalize(root).ok()?;
    let directory = fs::canonicalize(directory).ok()?;
    if directory != canonical_root.join("project-map-catalog-cache") { return None; }
    Some(directory.join(format!("{:x}.json", Sha256::digest(project.as_bytes()))))
}

pub(super) fn load(root: &Path, project: &str, fingerprint: &str) -> Option<ProjectMapCatalog> {
    let path = cache_path(root, project)?;
    let metadata = fs::symlink_metadata(&path).ok()?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > MAX_BYTES { return None; }
    let canonical = fs::canonicalize(&path).ok()?;
    if canonical.parent() != path.parent() { return None; }
    let mut bytes = Vec::new();
    fs::File::open(path).ok()?.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MAX_BYTES { return None; }
    let cached: CachedCatalog = serde_json::from_slice(&bytes).ok()?;
    if cached.schema != SCHEMA || cached.catalog.root_path != project || cached.catalog.fingerprint != fingerprint {
        return None;
    }
    let payload = serde_json::to_vec(&cached.catalog).ok()?;
    if cached.checksum != format!("{:x}", Sha256::digest(&payload)) { return None; }
    Some(cached.catalog)
}

pub(super) fn save(root: &Path, catalog: &ProjectMapCatalog) -> Result<(), CommandError> {
    let path = cache_path(root, &catalog.root_path)
        .ok_or_else(|| CommandError::internal("地图目录缓存路径不可用"))?;
    let payload = serde_json::to_vec(catalog).map_err(|error| CommandError::internal(error.to_string()))?;
    let bytes = serde_json::to_vec(&CachedCatalog {
        schema: SCHEMA.into(), checksum: format!("{:x}", Sha256::digest(&payload)), catalog: catalog.clone(),
    }).map_err(|error| CommandError::internal(error.to_string()))?;
    if bytes.len() as u64 > MAX_BYTES { return Err(CommandError::internal("地图目录缓存超过大小上限")); }
    storage::write_atomic(&path, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_reuse_requires_source_identity_and_intact_payload() {
        let root = tempfile::tempdir().unwrap();
        let catalog = ProjectMapCatalog { root_path: "project-a".into(), maps: vec![],
            fingerprint: "a".repeat(64), missing_scenario_lists: true };
        save(root.path(), &catalog).unwrap();
        assert!(load(root.path(), "project-a", &catalog.fingerprint).is_some());
        assert!(load(root.path(), "project-b", &catalog.fingerprint).is_none());
        assert!(load(root.path(), "project-a", &"b".repeat(64)).is_none());
        let path = cache_path(root.path(), "project-a").unwrap();
        let mut cached: CachedCatalog = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        cached.catalog.missing_scenario_lists = false;
        fs::write(&path, serde_json::to_vec(&cached).unwrap()).unwrap();
        assert!(load(root.path(), "project-a", &catalog.fingerprint).is_none());
        fs::write(path, b"incomplete").unwrap();
        assert!(load(root.path(), "project-a", &catalog.fingerprint).is_none());
    }
}
