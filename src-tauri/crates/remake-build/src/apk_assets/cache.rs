use super::*;



pub(super) const PROFILE: &str = "vp8l-exact-m5-q100-v1";

pub(super) struct Cache {
    root: PathBuf,
    entries: BTreeMap<String, String>,
    files: Vec<PathBuf>,
}

fn hash(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

impl Cache {
    pub(super) fn open(root: &Path) -> Result<Self, CommandError> {
        let directory = ensure_project_owned_directory(root,
            &root.join(format!("lossless-assets-{SCHEMA}-{PROFILE}")), "无损资源缓存")?;
        let mut entries = BTreeMap::new();
        let mut files = Vec::new();
        for entry in fs::read_dir(&directory).map_err(invalid)? {
            let entry = entry.map_err(invalid)?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let Some((source, output)) = name.strip_suffix(".webp").and_then(|name| name.split_once('-')) else { continue; };
            if !hash(source) || !hash(output) { continue; }
            if !entry.file_type().map_err(invalid)?.is_file() {
                return Err(invalid("无损资源缓存条目不是普通文件"));
            }
            entries.insert(source.to_owned(), output.to_owned());
            files.push(entry.path());
            if files.len() > MAX_APK_ENTRIES * 4 { return Err(invalid("无损资源缓存条目超出上限")); }
        }
        Ok(Self { root: directory, entries, files })
    }

    fn path(&self, source: &str, output: &str) -> Result<PathBuf, CommandError> {
        if !hash(source) || !hash(output) { return Err(invalid("无损资源缓存摘要格式无效")); }
        Ok(self.root.join(format!("{source}-{output}.webp")))
    }

    pub(super) fn restore(&self, source: &str) -> Result<Option<Vec<u8>>, CommandError> {
        let Some(expected) = self.entries.get(source) else { return Ok(None); };
        let path = self.path(source, expected)?;
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(invalid(error)),
        };
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            return Err(invalid("无损资源缓存条目不是普通文件"));
        }
        if metadata.len() > MAX_IMAGE_BYTES { return Ok(None); }
        let mut bytes = Vec::new();
        fs::File::open(path).map_err(invalid)?.take(MAX_IMAGE_BYTES + 1)
            .read_to_end(&mut bytes).map_err(invalid)?;
        if bytes.len() as u64 != metadata.len() || digest(&bytes) != *expected { return Ok(None); }
        Ok(Some(bytes))
    }

    pub(super) fn store_file(&self, asset: &Asset, source: &Path, staging: &Path) -> Result<(), CommandError> {
        if asset.sha256 == asset.source_sha256 || asset.bytes > MAX_IMAGE_BYTES { return Ok(()); }
        let target = self.path(&asset.source_sha256, &asset.sha256)?;
        match fs::symlink_metadata(&target) {
            Ok(metadata) if !metadata.is_file() || metadata.file_type().is_symlink() => {
                return Err(invalid("无损资源缓存目标不是普通文件"));
            }
            
            
            Ok(metadata) if metadata.len() == asset.bytes && self.entries.contains_key(&asset.source_sha256) => return Ok(()),
            Ok(_) => {},
            Err(error) if error.kind() == io::ErrorKind::NotFound => {},
            Err(error) => return Err(invalid(error)),
        }
        let mut bytes = Vec::new();
        fs::File::open(source).map_err(invalid)?.take(MAX_IMAGE_BYTES + 1)
            .read_to_end(&mut bytes).map_err(invalid)?;
        if bytes.len() as u64 != asset.bytes || digest(&bytes) != asset.sha256 {
            return Err(invalid("已验证的压缩资源在缓存前变化"));
        }
        atomic_write(&target, &bytes, staging)
    }

    #[cfg(test)]
    pub(super) fn store_bytes(&self, asset: &Asset, bytes: &[u8], staging: &Path) -> Result<(), CommandError> {
        if asset.bytes != bytes.len() as u64 || digest(bytes) != asset.sha256 {
            return Err(invalid("压缩缓存内容与完整校验回执不一致"));
        }
        atomic_write(&self.path(&asset.source_sha256, &asset.sha256)?, bytes, staging)
    }

    pub(super) fn retain_receipts(&self, root: &Path) -> Result<(), CommandError> {
        let mut retained = BTreeSet::new();
        for variant in ["debug", "slimDebug", "coexist", "slimCoexist"] {
            let receipt = root.join(format!("apk-assets-{variant}.json"));
            if !receipt.try_exists().map_err(invalid)? { continue; }
            let receipt = match read_receipt(&receipt) {
                Ok(receipt) if receipt.schema == SCHEMA => receipt,
                
                
                _ => return Ok(()),
            };
            for asset in receipt.assets.into_values() {
                retained.insert(self.path(&asset.source_sha256, &asset.sha256)?);
            }
        }
        let mut retained_busy = 0;
        for path in &self.files {
            if !retained.contains(path) {
                if let Err(error) = fs::remove_file(path) {
                    if error.kind() != io::ErrorKind::NotFound { retained_busy += 1; }
                }
            }
        }
        if retained_busy > 0 { eprintln!("保留 {retained_busy} 个暂时无法回收的压缩缓存文件"); }
        Ok(())
    }
}

pub(super) fn seed_legacy_outputs(root: &Path) -> Result<(), CommandError> {
    let _lock = lock_cache(root)?;
    let cache = Cache::open(root)?;
    let marker = cache.root.join("seeded");
    if marker.is_file() { return Ok(()); }
    for variant in ["debug", "slimDebug", "coexist", "slimCoexist"] {
        let receipt = root.join(format!("apk-assets-{variant}.json"));
        if !receipt.try_exists().map_err(invalid)? { continue; }
        let merged = root.join(format!("_app/intermediates/merged_assets/{variant}/out"));
        if !merged.try_exists().map_err(invalid)? { continue; }
        let receipt = match read_receipt(&receipt) {
            Ok(receipt) => receipt,
            Err(error) => {
                eprintln!("旧压缩回执无法复用，将由构建重新生成：{}", error.message);
                continue;
            }
        };
        if receipt.schema != SCHEMA { continue; }
        for (name, asset) in receipt.assets {
            if asset.source_sha256 == asset.sha256 { continue; }
            let relative = Path::new(&name);
            if name.contains(':') || relative.components().any(|part| !matches!(part, std::path::Component::Normal(_))) {
                return Err(invalid("旧压缩回执的资源路径越界"));
            }
            let path = merged.join(relative);
            if !path.try_exists().map_err(invalid)? { continue; }
            let metadata = fs::symlink_metadata(&path).map_err(invalid)?;
            if !metadata.is_file() || metadata.file_type().is_symlink() || !fs::canonicalize(&path).map_err(invalid)?.starts_with(root) {
                return Err(invalid("旧压缩输出不是当前工程的普通文件"));
            }
            if metadata.len() == asset.bytes && sha256_file(&path)? == asset.sha256 {
                cache.store_file(&asset, &path, root)?;
            }
        }
    }
    atomic_write(&marker, PROFILE.as_bytes(), root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_sources_and_corrupt_cached_bytes_cannot_reuse_a_previous_result() {
        let directory = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(directory.path()).unwrap();
        let source = root.join("encoded.webp");
        fs::write(&source, b"validated encoded pixels").unwrap();
        let asset = Asset { source_sha256: digest(b"original source"), sha256: sha256_file(&source).unwrap(), source_bytes: 100, bytes: fs::metadata(&source).unwrap().len() };
        let cache = Cache::open(&root).unwrap();
        cache.store_file(&asset, &source, &root).unwrap();
        let cache = Cache::open(&root).unwrap();
        assert_eq!(cache.restore(&asset.source_sha256).unwrap().unwrap(), fs::read(&source).unwrap());
        assert!(cache.restore(&digest(b"changed source")).unwrap().is_none());
        let cached = cache.path(&asset.source_sha256, &asset.sha256).unwrap();
        fs::write(&cached, b"corrupted encoded pixels").unwrap();
        assert!(cache.restore(&asset.source_sha256).unwrap().is_none());
        cache.store_bytes(&asset, &fs::read(&source).unwrap(), &root).unwrap();
        assert_eq!(cache.restore(&asset.source_sha256).unwrap().unwrap(), fs::read(source).unwrap());
    }

    #[test]
    fn legacy_output_is_seeded_before_merge_and_other_variants_are_retained() {
        let directory = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(directory.path()).unwrap();
        let merged = root.join("_app/intermediates/merged_assets/coexist/out");
        fs::create_dir_all(&merged).unwrap();
        let encoded = b"independently verified encoded pixels";
        fs::write(merged.join("map.webp"), encoded).unwrap();
        let asset = Asset { source_sha256: digest(b"original"), sha256: digest(encoded), source_bytes: 100, bytes: encoded.len() as u64 };
        let receipt = Receipt { schema: SCHEMA, assets: [("map.webp".into(), asset.clone())].into() };
        fs::write(root.join("apk-assets-coexist.json"), serde_json::to_vec(&receipt).unwrap()).unwrap();
        seed_legacy_outputs(&root).unwrap();
        let cache = Cache::open(&root).unwrap();
        assert_eq!(cache.restore(&asset.source_sha256).unwrap().unwrap(), encoded);
        
        
        fs::write(merged.join("map.webp"), b"original").unwrap();
        seed_legacy_outputs(&root).unwrap();
        let debug_asset = Asset { source_sha256: digest(b"debug-original"), ..asset.clone() };
        cache.store_bytes(&debug_asset, encoded, &root).unwrap();
        fs::write(root.join("apk-assets-debug.json"), serde_json::to_vec(&Receipt {
            schema: SCHEMA, assets: [("debug.webp".into(), debug_asset.clone())].into(),
        }).unwrap()).unwrap();
        let orphan = Asset { source_sha256: digest(b"orphan"), ..asset.clone() };
        cache.store_bytes(&orphan, encoded, &root).unwrap();
        let cache = Cache::open(&root).unwrap();
        cache.retain_receipts(&root).unwrap();
        assert!(cache.restore(&asset.source_sha256).unwrap().is_some());
        assert!(cache.restore(&debug_asset.source_sha256).unwrap().is_some());
        assert!(cache.restore(&orphan.source_sha256).unwrap().is_none());
        cache.store_bytes(&orphan, encoded, &root).unwrap();
        fs::write(root.join("apk-assets-debug.json"), b"interrupted receipt").unwrap();
        cache.retain_receipts(&root).unwrap();
        assert!(cache.restore(&orphan.source_sha256).unwrap().is_some());
    }
}
