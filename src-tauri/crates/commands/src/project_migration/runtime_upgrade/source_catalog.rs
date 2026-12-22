use super::*;

pub(super) const PATCH_FILE: &str = "app/src/main/cpp/code/llm-commander-upgrade-v1.json";

const MAX_BYTES: usize = 64 * 1024 * 1024;

#[derive(Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manifest { schema_version: u32, migration: String, files: Vec<FilePatch> }

#[derive(Clone, Deserialize, serde::Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct FilePatch {
    pub path: String,
    pub base_sha256: String,
    base_normalized_sha256: String,
    pub target_sha256: String,
    hunks: Vec<Hunk>,
}

#[derive(Clone, Deserialize, serde::Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Hunk { pub before: String, pub after: String }

#[derive(Default)]
pub(super) struct Catalog {
    bytes: Option<Vec<u8>>,
    installed: Option<Vec<u8>>,
    source_hash: Option<String>,
    target_normalized: BTreeMap<String, String>,
    pub files: BTreeMap<String, Vec<FilePatch>>,
}

impl Catalog {
    pub fn load(template: &Path, incoming: &BTreeMap<String, String>) -> Result<Self, CommandError> {
        if !incoming.contains_key(PATCH_FILE) { return Ok(Self::default()); }
        let path = template.join(PATCH_FILE);
        if fs::symlink_metadata(&path).map_err(migration_io)?.len() > MAX_BYTES as u64 {
            return Err(migration_error("模板源码适配清单过大。"));
        }
        let bytes = read_migration_file(template, &path)?;
        if bytes.len() > MAX_BYTES || incoming.get(PATCH_FILE) != Some(&fingerprint(&bytes)) {
            return Err(migration_error("模板源码适配清单过大或已变化，原工程未改动。"));
        }
        let manifest: Manifest = serde_json::from_slice(&bytes)
            .map_err(|e| migration_error(format!("模板源码适配清单无效：{e}")))?;
        if manifest.schema_version != 1 || manifest.migration != "llm-commander-v1" || manifest.files.len() > 1024
            || manifest.files.iter().map(|file| file.path.as_str()).collect::<BTreeSet<_>>().len() > 256 {
            return Err(migration_error("模板源码适配规则不受支持，原工程未改动。"));
        }
        let mut result = Self { bytes: Some(bytes), ..Self::default() };
        let mut targets = BTreeMap::<String, String>::new();
        let mut seen = BTreeSet::new();
        for patch in manifest.files {
            let metadata = patch.path == MANIFEST;
            let hash_valid = |value: &str| value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit());
            if !seen.insert((patch.path.clone(), patch.base_sha256.clone())) || patch.path == PATCH_FILE
                || (!metadata && (!incoming.contains_key(&patch.path)
                    || !DIRECTORIES.iter().any(|directory| patch.path.starts_with(&format!("{directory}/")))))
                || patch.path.contains(['\\', ':']) || patch.path.split('/').any(|part| part == ".." || part == "." || part.is_empty())
                || !hash_valid(&patch.base_sha256) || !hash_valid(&patch.base_normalized_sha256) || !hash_valid(&patch.target_sha256)
                || patch.hunks.is_empty() || patch.hunks.len() > 64
                || patch.hunks.iter().any(|h| h.before.is_empty() || h.after.is_empty() || h.before == h.after) {
                return Err(migration_error("模板源码适配路径、哈希或替换片段无效。"));
            }
            if !targets.contains_key(&patch.path) {
                let target = read_migration_file(template, &template.join(&patch.path))?;
                if fingerprint(&target) != patch.target_sha256 {
                    return Err(migration_error(format!("模板历史适配目标已过期：{}，必须补齐到当前模板后才能升级。", patch.path)));
                }
                targets.insert(patch.path.clone(), String::from_utf8(target)
                    .map_err(|_| migration_error("模板适配源码不是 UTF-8。"))?.replace("\r\n", "\n"));
            }
            
            let target = &targets[&patch.path];
            if !metadata && incoming.get(&patch.path) != Some(&patch.target_sha256) {
                return Err(migration_error(format!("模板历史适配目标已过期：{}，未应用升级。", patch.path)));
            }
            if metadata && fingerprint(&read_migration_file(template, &template.join(MANIFEST))?) != patch.target_sha256 {
                return Err(migration_error("模板运行清单的历史适配目标已过期，未应用升级。"));
            }
            let mut base = target.clone();
            for hunk in patch.hunks.iter().rev() {
                if base.matches(&hunk.after).count() != 1 { return Err(migration_error("模板源码适配片段不能唯一定位。")); }
                base = base.replacen(&hunk.after, &hunk.before, 1);
            }
            if fingerprint(base.as_bytes()) != patch.base_normalized_sha256 {
                return Err(migration_error("模板源码适配无法独立还原历史基线，原工程未改动。"));
            }
            for hunk in &patch.hunks {
                if base.matches(&hunk.before).count() != 1 { return Err(migration_error("模板历史源码包含歧义替换片段。")); }
                base = base.replacen(&hunk.before, &hunk.after, 1);
            }
            if &base != target { return Err(migration_error("模板源码适配正反向校验不一致，未应用升级。")); }
            result.files.entry(patch.path.clone()).or_default().push(patch);
        }
        result.target_normalized = targets.into_iter().map(|(path, text)| (path, fingerprint(text.as_bytes()))).collect();
        Ok(result)
    }

    pub fn verify(&self, template: &Path) -> Result<(), CommandError> {
        if let Some(bytes) = &self.bytes {
            if &read_migration_file(template, &template.join(PATCH_FILE))? != bytes {
                return Err(migration_error("模板源码适配依据在升级期间已变化。"));
            }
        }
        Ok(())
    }

    pub fn clean_base(&self, path: &str, local: &str) -> Option<&str> {
        let hash = fingerprint(local.replace("\r\n", "\n").as_bytes());
        self.files.get(path)?.iter().find(|patch| patch.base_normalized_sha256 == hash)
            .map(|patch| patch.base_sha256.as_str())
    }

    pub fn current_source(&self, path: &str, local: &str) -> bool {
        self.target_normalized.get(path) == Some(&fingerprint(local.replace("\r\n", "\n").as_bytes()))
    }

    pub fn preserves(&self, previous: &[u8]) -> bool {
        self.source_hash.as_deref() == Some(fingerprint(previous).as_str())
    }

    pub fn installed_bytes(&self) -> Option<&[u8]> {
        self.installed.as_deref().or(self.bytes.as_deref())
    }

    pub fn reconcile(&mut self, current: &Path, template: &Path, local: &BTreeMap<String, String>) -> Result<(), CommandError> {
        let Some(expected) = local.get(PATCH_FILE).filter(|_| self.bytes.is_some()) else { return Ok(()); };
        let path = current.join(PATCH_FILE);
        if fs::symlink_metadata(&path).map_err(migration_io)?.len() > MAX_BYTES as u64 {
            return Err(migration_error("工程历史适配清单过大，原件保留。"));
        }
        let previous = read_migration_file(current, &path)?;
        if previous.len() > MAX_BYTES || fingerprint(&previous) != *expected {
            return Err(migration_error("工程历史适配清单过大或已变化，原件保留。"));
        }
        self.source_hash = Some(expected.clone());
        if self.bytes.as_deref() == Some(previous.as_slice()) { return Ok(()); }
        let old: Manifest = serde_json::from_slice(&previous)
            .map_err(|error| migration_error(format!("工程历史适配清单无效，原件保留：{error}")))?;
        if old.schema_version != 1 || old.migration != "llm-commander-v1" || old.files.len() > 1024
            || old.files.iter().map(|file| &file.path).collect::<BTreeSet<_>>().len() > 256 {
            return Err(migration_error("工程历史适配清单版本不受支持，原件保留。"));
        }
        let mut seen = BTreeSet::new();
        let mut by_path = BTreeMap::<String, Vec<FilePatch>>::new();
        for patch in old.files {
            let hash_valid = |value: &str| value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit());
            if !seen.insert((patch.path.clone(), patch.base_sha256.clone())) || patch.path == PATCH_FILE
                || (patch.path != MANIFEST && !DIRECTORIES.iter().any(|dir| patch.path.starts_with(&format!("{dir}/"))))
                || patch.path.contains(['\\', ':']) || patch.path.split('/').any(|part| part == ".." || part == "." || part.is_empty())
                || !hash_valid(&patch.base_sha256) || !hash_valid(&patch.base_normalized_sha256) || !hash_valid(&patch.target_sha256)
                || patch.hunks.is_empty() || patch.hunks.len() > 64
                || patch.hunks.iter().any(|h| h.before.is_empty() || h.after.is_empty() || h.before == h.after) {
                return Err(migration_error("工程历史适配路径、身份或替换片段无效，原件保留。"));
            }
            by_path.entry(patch.path.clone()).or_default().push(patch);
        }
        let mut additions = Vec::new();
        for (path, old) in by_path {
            let next = self.files.get(&path).map(Vec::as_slice).unwrap_or_default();
            if old.iter().all(|patch| next.contains(patch)) { continue; }
            let bytes = read_migration_file(template, &template.join(&path))?;
            let target_hash = fingerprint(&bytes);
            if next.iter().any(|patch| patch.target_sha256 != target_hash) {
                return Err(migration_error("合并历史清单时模板源码已变化。"));
            }
            let target = String::from_utf8(bytes).map_err(|_| migration_error("模板源码不是 UTF-8。"))?.replace("\r\n", "\n");
            self.target_normalized.insert(path.clone(), fingerprint(target.as_bytes()));
            let encoding = if let Some(expected) = local.get(&path) {
                let bytes = read_migration_file(current, &current.join(&path))?;
                if fingerprint(&bytes) != *expected { return Err(migration_error("核对历史源码编码时工程已变化。")); }
                String::from_utf8(bytes).ok().map(|text| (text.replace("\r\n", "\n"), expected.as_str()))
            } else { None };
            let mut bridges = BTreeMap::new();
            for patch in &old {
                if next.contains(patch) { continue; }
                if !bridges.contains_key(&patch.target_sha256) {
                    let bridge = bridge_to_target(&patch.target_sha256, &target, &target_hash,
                        encoding.as_ref().map(|(text, hash)| (text.as_str(), *hash)), &old, next).ok_or_else(|| migration_error(format!(
                        "{} 的历史源码与新版模板缺少可验证的共同基线（{}），原代码和历史记录均已保留。", path, patch.target_sha256)))?;
                    bridges.insert(patch.target_sha256.clone(), bridge);
                }
                let (historical_target, steps) = &bridges[&patch.target_sha256];
                let base = patch.restore(historical_target).ok_or_else(|| migration_error(format!("{path} 的历史源码记录无法独立还原，原件保留。")))?;
                if let Some(retained) = next.iter().find(|next| next.base_sha256 == patch.base_sha256) {
                    if retained.base_normalized_sha256 != patch.base_normalized_sha256 {
                        return Err(migration_error(format!("{path} 的同一历史源码身份对应不同内容，原件保留。")));
                    }
                    continue;
                }
                let mut chain = patch.hunks.clone();
                chain.extend_from_slice(steps);
                let hunks = super::source_hunks::compose(&base, &chain, &target).ok_or_else(|| migration_error(format!(
                    "{path} 的历史源码适配无法无歧义衔接到新版模板，原记录保留。")))?;
                additions.push(FilePatch { path: path.clone(), base_sha256: patch.base_sha256.clone(),
                    base_normalized_sha256: patch.base_normalized_sha256.clone(), target_sha256: target_hash.clone(), hunks });
            }
            
            
            for (hash, (source, steps)) in bridges {
                if source == target || next.iter().any(|patch| patch.base_sha256 == hash) { continue; }
                let hunks = super::source_hunks::compose(&source, &steps, &target).ok_or_else(|| migration_error(format!(
                    "{path} 的中间模板升级路径不能唯一衔接，原件保留。")))?;
                additions.push(FilePatch { path: path.clone(), base_sha256: hash,
                    base_normalized_sha256: fingerprint(source.as_bytes()), target_sha256: target_hash.clone(), hunks });
            }
        }
        if additions.is_empty() { return Ok(()); }
        for patch in additions {
            let files = self.files.entry(patch.path.clone()).or_default();
            if let Some(existing) = files.iter().find(|existing| existing.base_sha256 == patch.base_sha256) {
                if existing.base_normalized_sha256 != patch.base_normalized_sha256 {
                    return Err(migration_error("历史源码衔接包含冲突基线，原件保留。"));
                }
            } else { files.push(patch); }
        }
        let manifest = Manifest { schema_version: 1, migration: "llm-commander-v1".into(),
            files: self.files.values().flatten().cloned().collect() };
        if manifest.files.len() > 1024 || self.files.len() > 256 {
            return Err(migration_error("合并后的历史源码记录超过支持范围，原件保留。"));
        }
        let mut bytes = serde_json::to_vec(&manifest).map_err(|error| migration_error(error.to_string()))?;
        bytes.push(b'\n');
        if bytes.len() > MAX_BYTES { return Err(migration_error("合并后的历史源码清单过大，原件保留。")); }
        self.installed = Some(bytes);
        Ok(())
    }

}

fn apply_hunks(source: &str, hunks: &[Hunk]) -> Option<String> {
    let mut result = source.to_owned();
    for hunk in hunks {
        if result.matches(&hunk.before).count() != 1 { return None; }
        result = result.replacen(&hunk.before, &hunk.after, 1);
    }
    Some(result)
}

fn matches_source_hash(source: &str, hash: &str) -> bool {
    fingerprint(source.as_bytes()) == hash || fingerprint(source.replace('\n', "\r\n").as_bytes()) == hash
}

fn bridge_to_target(hash: &str, target: &str, target_hash: &str, encoding: Option<(&str, &str)>,
    old: &[FilePatch], next: &[FilePatch]) -> Option<(String, Vec<Hunk>)> {
    
    
    let matches = |text: &str| matches_source_hash(text, hash)
        || encoding.is_some_and(|(canonical, digest)| canonical == text && digest == hash);
    if hash == target_hash || matches(target) { return Some((target.to_owned(), Vec::new())); }
    
    
    for patch in next {
        let base = patch.restore(target)?;
        if patch.base_sha256 == hash || matches(&base) { return Some((base, patch.hunks.clone())); }
    }
    for previous in old.iter().filter(|patch| patch.target_sha256 == hash) {
        for current in next.iter().filter(|patch| patch.base_normalized_sha256 == previous.base_normalized_sha256) {
            let base = current.restore(target)?;
            let Some(historical) = apply_hunks(&base, &previous.hunks) else { continue; };
            if !matches(&historical) { continue; }
            let mut steps: Vec<_> = previous.hunks.iter().rev().map(|hunk|
                Hunk { before: hunk.after.clone(), after: hunk.before.clone() }).collect();
            steps.extend_from_slice(&current.hunks);
            if apply_hunks(&historical, &steps).as_deref() == Some(target) { return Some((historical, steps)); }
        }
    }
    None
}

impl FilePatch {
    fn restore(&self, target: &str) -> Option<String> {
        let mut base = target.to_owned();
        for hunk in self.hunks.iter().rev() {
            if base.matches(&hunk.after).count() != 1 { return None; }
            base = base.replacen(&hunk.after, &hunk.before, 1);
        }
        if fingerprint(base.as_bytes()) != self.base_normalized_sha256 { return None; }
        (apply_hunks(&base, &self.hunks)?.as_str() == target).then_some(base)
    }

    pub fn merge(&self, original: &str) -> Option<Vec<u8>> {
        let mut merged = original.to_owned();
        let mut applied = Vec::new();
        for hunk in &self.hunks {
            let normalized = merged.replace("\r\n", "\n");
            let before = normalized.matches(&hunk.before).count();
            let after = normalized.matches(&hunk.after).count();
            
            
            if after == 1 && (before == 0 || (hunk.after.contains(&hunk.before)
                && !normalized.replacen(&hunk.after, "", 1).contains(&hunk.before))) {
                continue;
            }
            if before != 1 || (after != 0 && (!hunk.before.contains(&hunk.after)
                || normalized.replacen(&hunk.before, "", 1).contains(&hunk.after))) {
                return None;
            }
            let start = normalized.find(&hunk.before)?;
            let end = start + hunk.before.len();
            let actual_start = original_offset(&merged, start);
            let actual_end = original_offset(&merged, end);
            let newline = if merged[actual_start..actual_end].contains("\r\n") { "\r\n" } else { "\n" };
            merged.replace_range(actual_start..actual_end, &hunk.after.replace('\n', newline));
            applied.push(hunk);
        }
        let normalized = merged.replace("\r\n", "\n");
        if self.hunks.iter().any(|h| normalized.matches(&h.after).count() != 1) { return None; }
        let mut restored = normalized;
        for hunk in applied.iter().rev() {
            if restored.matches(&hunk.after).count() != 1 { return None; }
            restored = restored.replacen(&hunk.after, &hunk.before, 1);
        }
        if restored != original.replace("\r\n", "\n") { return None; }
        Some(merged.into_bytes())
    }
}

fn original_offset(text: &str, normalized: usize) -> usize {
    let bytes = text.as_bytes();
    let mut offset = 0;
    for (index, byte) in bytes.iter().enumerate() {
        if offset == normalized { return index; }
        if *byte != b'\r' || bytes.get(index + 1) != Some(&b'\n') { offset += 1; }
    }
    bytes.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retained_history_keeps_size_hash_and_concurrent_change_checks() {
        let directory = tempfile::tempdir().unwrap();
        let current = directory.path().join("current");
        let template = directory.path().join("template");
        fs::create_dir_all(&current).unwrap();
        let path = template.join(PATCH_FILE);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let current = fs::canonicalize(current).unwrap();
        let template = fs::canonicalize(template).unwrap();
        let path = template.join(PATCH_FILE);
        let mut bytes = br#"{"schemaVersion":1,"migration":"llm-commander-v1","files":[]}"#.to_vec();
        bytes.resize(17 * 1024 * 1024, b' ');
        fs::write(&path, &bytes).unwrap();
        let mut incoming = BTreeMap::from([(PATCH_FILE.to_owned(), fingerprint(&bytes))]);
        let prepared = Catalog::load(&template, &incoming).unwrap();
        prepared.verify(&template).unwrap();

        bytes.push(b'\n');
        fs::write(&path, &bytes).unwrap();
        assert!(Catalog::load(&template, &incoming).is_err());
        assert!(prepared.verify(&template).is_err());

        bytes.resize(MAX_BYTES + 1, b' ');
        fs::write(&path, &bytes).unwrap();
        incoming.insert(PATCH_FILE.to_owned(), fingerprint(&bytes));
        assert!(Catalog::load(&template, &incoming).is_err());
        assert_eq!(fs::read_dir(&current).unwrap().count(), 0);
    }
}
