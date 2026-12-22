use super::*;

pub(super) const BASELINE: &str = ".conquering-editor/runtime-template-baseline-v1.json";
const HISTORY: &str = "conquering-template-history-v1.json";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TemplateHistory { schema_version: u32, releases: Vec<HistoricalTemplate> }
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct HistoricalTemplate { version: String, archive_sha256: String, template_files: BTreeMap<String, String> }

pub(super) struct History {
    bytes: Option<Vec<u8>>,
    releases: Vec<HistoricalTemplate>,
}

impl History {
    pub fn load(template: &Path) -> Result<Self, CommandError> {
        let path = template.join(HISTORY);
        if !path.try_exists().map_err(migration_io)? { return Ok(Self { bytes: None, releases: Vec::new() }); }
        if fs::symlink_metadata(&path).map_err(migration_io)?.len() > 32 * 1024 * 1024 {
            return Err(migration_error("模板历史基线过大"));
        }
        let bytes = read_migration_file(template, &path)?;
        if bytes.len() > 32 * 1024 * 1024 { return Err(migration_error("模板历史基线过大")); }
        let history: TemplateHistory = serde_json::from_slice(&bytes)
            .map_err(|_| migration_error("模板历史基线格式无效"))?;
        if history.schema_version != 1 || history.releases.len() > 200 {
            return Err(migration_error("模板历史基线版本不受支持"));
        }
        let mut versions = BTreeSet::new();
        let mut archives = BTreeMap::new();
        for item in &history.releases {
            if item.version.is_empty() || item.version.len() > 80 || item.version.chars().any(char::is_control)
                || !versions.insert((&item.version, &item.archive_sha256)) || !valid_hash(&item.archive_sha256)
                || item.template_files.is_empty() || item.template_files.len() > 10_000
                || item.template_files.iter().any(|(path, hash)| !managed_path(path) || !valid_hash(hash)) {
                return Err(migration_error("模板历史基线包含无效版本、路径或哈希"));
            }
            if archives.insert(&item.archive_sha256, &item.template_files).is_some_and(|previous| previous != &item.template_files) {
                return Err(migration_error("同一历史模板归档包含冲突的源码基线"));
            }
        }
        Ok(Self { bytes: Some(bytes), releases: history.releases })
    }

    pub fn verify(&self, template: &Path) -> Result<(), CommandError> {
        let path = template.join(HISTORY);
        let current = if path.try_exists().map_err(migration_io)? { Some(read_migration_file(template, &path)?) } else { None };
        if current != self.bytes { return Err(migration_error("升级期间模板历史依据发生变化，未应用升级。")); }
        Ok(())
    }

    pub fn knows(&self, path: &str, hash: &str) -> bool {
        self.releases.iter().any(|item| item.template_files.get(path).is_some_and(|value| value == hash))
    }

    pub fn has_releases(&self) -> bool { !self.releases.is_empty() }

    pub fn absent_from_releases(&self, path: &str) -> bool {
        !self.releases.is_empty() && self.releases.iter().all(|item| !item.template_files.contains_key(path))
    }

    pub fn unchanged_in_releases(&self, path: &str, target: &str) -> bool {
        !self.releases.is_empty() && self.releases.iter().all(|item| item.template_files.get(path).is_some_and(|hash| hash == target))
    }

    pub fn unmarked_bases(&self, local: &BTreeMap<String, String>, incoming: &BTreeMap<String, String>)
        -> (BTreeMap<String, String>, BTreeSet<String>) {
        let known: Vec<_> = local.iter().filter(|(path, hash)| path.as_str() != VERSION_MARKER
            && incoming.get(*path) != Some(*hash) && self.knows(path, hash)).collect();
        let candidates: Vec<_> = self.releases.iter().filter(|item|
            known.iter().all(|(path, hash)| item.template_files.get(*path) == Some(*hash))).collect();
        let mut files = BTreeMap::new();
        let mut additions = BTreeSet::new();
        let Some(first) = candidates.first() else { return (files, additions); };
        for path in incoming.keys() {
            let base = first.template_files.get(path);
            if candidates.iter().any(|item| item.template_files.get(path) != base) { continue; }
            if let Some(base) = base { files.insert(path.clone(), base.clone()); }
            else { additions.insert(path.clone()); }
        }
        (files, additions)
    }
}

pub(super) fn historical_baseline(current: &Path, history: &History, inventory: &BTreeMap<String, String>) -> Result<Option<Baseline>, CommandError> {
    let marker = if current.join(VERSION_MARKER).try_exists().map_err(migration_io)? {
        String::from_utf8(read_migration_file(current, &current.join(VERSION_MARKER))?).ok()
    } else { None };
    let version = marker.as_deref().map(|s| s.trim_start_matches('\u{feff}').trim()).filter(|s| !s.is_empty());
    
    
    let mut recognized = BTreeMap::new();
    let paths: BTreeSet<_> = history.releases.iter().flat_map(|item| item.template_files.keys())
        .filter(|path| path.as_str() != VERSION_MARKER).collect();
    for path in &paths {
        if let Some(local) = inventory.get(*path) {
            if history.releases.iter().any(|item| item.template_files.get(*path) == Some(local)) {
                recognized.insert((*path).clone(), local.clone());
            }
        }
    }
    if !recognized.is_empty() && paths.iter().all(|path| inventory.get(*path).is_none() || recognized.contains_key(*path)) {
        
        
        for path in paths {
            if !inventory.contains_key(path) && history.releases.iter().all(|item| item.template_files.contains_key(path)) {
                let hashes: BTreeSet<_> = history.releases.iter().filter_map(|item| item.template_files.get(path)).collect();
                if hashes.len() != 1 { return Ok(None); }
                recognized.insert(path.clone(), (*hashes.first().unwrap()).clone());
            }
        }
        return Ok(Some(Baseline { schema_version: 1, template_files: recognized, build_contracts: BTreeMap::new() }));
    }
    let candidates: Vec<_> = history.releases.iter().filter(|item| {
        if version.is_some_and(|v| v == item.version) { return true; }
        
        item.template_files.iter().filter(|(path, _)| path.as_str() != VERSION_MARKER)
            .all(|(path, hash)| inventory.get(path) == Some(hash))
    }).collect();
    let mut matched = candidates.iter().copied().filter(|item| {
        candidates.iter().all(|other| {
            item.template_files.keys().chain(other.template_files.keys()).all(|path| {
                let expected = item.template_files.get(path);
                let alternative = other.template_files.get(path);
                expected == alternative || alternative.is_none() || inventory.get(path) != alternative
            })
        })
    });
    let Some(candidate) = matched.next() else {
        
        
        return Ok(None);
    };
    if matched.any(|other| other.template_files != candidate.template_files) {
        return Ok(None);
    }
    let mut template_files = candidate.template_files.clone();
    
    
    template_files.extend(recognized);
    Ok(Some(Baseline { schema_version: 1, template_files, build_contracts: BTreeMap::new() }))
}

#[derive(Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Baseline {
    pub schema_version: u32,
    pub template_files: BTreeMap<String, String>,
    #[serde(default)]
    pub build_contracts: BTreeMap<String, BuildContract>,
}

#[derive(Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct BuildContract {
    pub template: String,
    pub installed: String,
}

pub(super) fn load(current: &Path) -> Result<Option<(Baseline, Vec<u8>)>, CommandError> {
    let path = current.join(BASELINE);
    if !path.try_exists().map_err(migration_io)? { return Ok(None); }
    let bytes = read_migration_file(current, &path)?;
    if bytes.len() > 2 * 1024 * 1024 {
        return Err(migration_error("自定义运行代码升级基线超过大小限制，原件未改动。"));
    }
    let baseline: Baseline = serde_json::from_slice(&bytes)
        .map_err(|error| migration_error(format!("自定义运行代码升级基线无效：{error}")))?;
    if baseline.schema_version != 1 || baseline.template_files.len() > 10_000
        || baseline.template_files.iter().any(|(path, hash)| !managed_path(path) || !valid_hash(hash))
        || baseline.build_contracts.keys().any(|path| !BUILD_CONTRACT.contains(&path.as_str()))
        || baseline.build_contracts.values().any(|item| !valid_hash(&item.template) || !valid_hash(&item.installed)) {
        return Err(migration_error("自定义运行代码升级基线版本、路径或哈希无效，原件未改动。"));
    }
    Ok(Some((baseline, bytes)))
}

fn valid_hash(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|value| value.is_ascii_hexdigit())
}

fn managed_path(value: &str) -> bool {
    !value.contains(['\\', ':']) && !value.split('/').any(|part| part.is_empty() || part == "." || part == "..")
        && (FILES.contains(&value) || value == VERSION_MARKER
            || DIRECTORIES.iter().any(|directory| value.strip_prefix(directory).is_some_and(|tail| tail.starts_with('/'))))
}

pub(super) fn contract_hash(path: &str, bytes: &[u8]) -> Result<String, CommandError> {
    let tokens = adapters::runtime_build_contract(path, bytes)?;
    let bytes = serde_json::to_vec(&tokens).map_err(|error| migration_error(error.to_string()))?;
    Ok(fingerprint(&bytes))
}

pub(super) fn preserved_paths(
    baseline: &Baseline,
    current: &BTreeMap<String, String>,
    template: &BTreeMap<String, String>,
) -> Result<BTreeSet<String>, CommandError> {
    let mut preserve = BTreeSet::new();
    let mut conflicts = Vec::new();
    for (path, incoming) in template {
        
        if path == VERSION_MARKER { continue; }
        let local = current.get(path);
        let base = baseline.template_files.get(path);
        if local == Some(incoming) || local == base { continue; }
        if base == Some(incoming) {
            
            preserve.insert(path.clone());
        } else {
            conflicts.push(path.clone());
        }
    }
    if conflicts.is_empty() { return Ok(preserve); }
    Err(migration_error(format!(
        "模板与 MOD 同时修改了 {} 个运行文件，不能自动覆盖自定义功能。请合并这些文件后更新升级基线；当前代码、资源和基线均未改动：{}",
        conflicts.len(), conflicts.join("、"),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn files(items: &[(&str, &str)]) -> BTreeMap<String, String> {
        items.iter().map(|(key,value)| (key.to_string(),value.to_string())).collect()
    }
    #[test]
    fn preserves_mod_edits_and_deletions_when_template_did_not_change() {
        let a = "app/src/main/cpp/code/A.cpp";
        let b = "app/src/main/java/B.java";
        let baseline = Baseline { schema_version:1, template_files:files(&[(a,"base"),(b,"base")]), build_contracts:BTreeMap::new() };
        let local = files(&[(a,"mod")]);
        let incoming = files(&[(a,"base"),(b,"base"),("app/libs/new.jar","new")]);
        assert_eq!(preserved_paths(&baseline,&local,&incoming).unwrap(),BTreeSet::from([a.into(),b.into()]));
    }
    #[test]
    fn rejects_overlapping_changes_and_new_template_name_collisions() {
        let path = "app/src/main/cpp/code/A.cpp";
        let baseline = Baseline { schema_version:1, template_files:files(&[(path,"base")]), build_contracts:BTreeMap::new() };
        assert!(preserved_paths(&baseline,&files(&[(path,"mod")]),&files(&[(path,"new")])).is_err());
        let unique = "app/libs/user.jar";
        assert!(preserved_paths(&baseline,&files(&[(unique,"mod")]),&files(&[(unique,"new")])).is_err());
        assert!(preserved_paths(&baseline,&files(&[(path,"base")]),&files(&[(path,"new")])).unwrap().is_empty());
    }
}
