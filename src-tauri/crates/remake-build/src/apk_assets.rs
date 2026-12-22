use super::*;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

mod cache;


const SCHEMA: u32 = 1;
const MAX_IMAGE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_RECEIPT_BYTES: u64 = 64 * 1024 * 1024;
const TEMPORARY_PREFIX: &str = ".conquering-apk-asset-tmp-";

#[derive(Clone, Deserialize, Serialize)]
struct Asset {
    source_sha256: String,
    sha256: String,
    source_bytes: u64,
    bytes: u64,
}

#[derive(Deserialize, Serialize)]
struct Receipt {
    schema: u32,
    assets: BTreeMap<String, Asset>,
}

fn invalid(message: impl std::fmt::Display) -> CommandError {
    CommandError::new("BUILD_ASSET_OPTIMIZATION_FAILED", message.to_string(), true)
}

pub(super) fn init_script(cache_root: &Path) -> Result<String, CommandError> {
    let executable = env::current_exe().map_err(invalid)?;
    cache::seed_legacy_outputs(cache_root)?;
    let executable_reference = cache_root.join("apk-asset-optimizer.path");
    write_generated_text(cache_root, &executable_reference, &tool_path(&executable)?)?;
    Ok(include_str!("optimize-assets.gradle")
        .replace("__CONQUERING_ASSET_CACHE__", &quote_groovy_path(cache_root)?)
        .replace("__CONQUERING_ASSET_OPTIMIZER__", &quote_groovy_path(&executable_reference)?)
        .replace("__CONQUERING_ASSET_SCHEMA__", &SCHEMA.to_string()))
}


pub fn run_asset_optimizer_cli() -> Option<i32> {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    if args.first().is_none_or(|arg| arg != "--conquering-optimize-apk-assets") {
        return None;
    }
    let result = if args.len() == 4 {
        optimize(Path::new(&args[1]), Path::new(&args[2]), Path::new(&args[3]))
    } else {
        Err(invalid("资源压缩需要构建缓存、合并资源目录和回执路径"))
    };
    Some(match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{}: {}", error.code, error.message);
            1
        }
    })
}

fn read_receipt(path: &Path) -> Result<Receipt, CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(invalid)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > MAX_RECEIPT_BYTES {
        return Err(invalid("构建资源回执不是有界普通文件"));
    }
    let receipt: Receipt = serde_json::from_reader(BufReader::new(fs::File::open(path).map_err(invalid)?))
        .map_err(invalid)?;
    if receipt.assets.len() > MAX_APK_ENTRIES {
        return Err(invalid("构建资源回执条目数量无效"));
    }
    Ok(receipt)
}

fn optimize(cache: &Path, merged: &Path, receipt_path: &Path) -> Result<(), CommandError> {
    let cache = fs::canonicalize(cache).map_err(invalid)?;
    if cache.parent().and_then(Path::file_name).is_none_or(|name| {
        !name.as_encoded_bytes().eq_ignore_ascii_case(b".conquering-editor-build")
    }) || cache.file_name().is_none_or(|name| !name.to_string_lossy().to_ascii_lowercase().starts_with("cache-")) {
        return Err(invalid("资源压缩仅允许编辑器构建缓存"));
    }
    let merged = fs::canonicalize(merged).map_err(invalid)?;
    let intermediates = fs::canonicalize(cache.join("_app/intermediates")).map_err(invalid)?;
    let parent = fs::canonicalize(receipt_path.parent().ok_or_else(|| invalid("回执路径缺少父目录"))?)
        .map_err(invalid)?;
    if !intermediates.starts_with(&cache) || !merged.starts_with(&intermediates) || merged == intermediates || parent != cache
        || receipt_path.file_name().is_none_or(|name| {
            let name = name.to_string_lossy();
            !name.starts_with("apk-assets-") || !name.ends_with(".json")
        }) {
        return Err(invalid("资源压缩目标越过当前工程构建中间目录"));
    }
    let _lock = lock_cache(&cache)?;
    optimize_locked(&cache, &merged, receipt_path)
}

fn lock_cache(cache: &Path) -> Result<fs::File, CommandError> {
    let lock_path = cache.join(".conquering-apk-assets.lock");
    match fs::symlink_metadata(&lock_path) {
        Ok(metadata) if !metadata.is_file() || metadata.file_type().is_symlink() => {
            return Err(invalid("构建资源锁不是普通文件"));
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(invalid(error)),
    }
    let lock = fs::OpenOptions::new().read(true).write(true).create(true).truncate(false)
        .open(lock_path).map_err(invalid)?;
    fs2::FileExt::lock_exclusive(&lock).map_err(invalid)?;
    Ok(lock)
}

fn optimize_locked(cache: &Path, merged: &Path, receipt_path: &Path) -> Result<(), CommandError> {
    
    
    let mut removed = 0;
    for entry in fs::read_dir(&cache).map_err(invalid)? {
        let entry = entry.map_err(invalid)?;
        if entry.file_name().to_string_lossy().starts_with(TEMPORARY_PREFIX) {
            if !entry.file_type().map_err(invalid)?.is_file() {
                return Err(invalid("压缩暂存路径不是普通文件"));
            }
            fs::remove_file(entry.path()).map_err(invalid)?;
            removed += 1;
        }
    }
    if removed > 0 { println!("已回收 {removed} 个中断构建的压缩暂存文件"); }
    let previous = match fs::symlink_metadata(receipt_path) {
        Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {
            match read_receipt(receipt_path) {
                Ok(receipt) if receipt.schema == SCHEMA => receipt.assets,
                Ok(_) => BTreeMap::new(),
                Err(error) => {
                    eprintln!("重新生成派生压缩回执：{}", error.message);
                    BTreeMap::new()
                }
            }
        }
        Ok(_) => return Err(invalid("构建资源回执路径不是普通文件")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => BTreeMap::new(),
        Err(error) => return Err(invalid(error)),
    };
    let encoded_cache = cache::Cache::open(&cache)?;
    let mut files = Vec::new();
    let mut pending = vec![merged.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory).map_err(invalid)? {
            let entry = entry.map_err(invalid)?;
            let kind = entry.file_type().map_err(invalid)?;
            let path = entry.path();
            if kind.is_symlink() || !fs::canonicalize(&path).map_err(invalid)?.starts_with(&merged) {
                return Err(invalid("合并资源中包含链接或越界文件"));
            }
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file() {
                files.push(path);
            } else {
                return Err(invalid("合并资源中包含非普通文件"));
            }
            if files.len() + pending.len() > MAX_APK_ENTRIES {
                return Err(invalid("合并资源条目超过 APK 库存上限"));
            }
        }
    }
    files.sort();
    let next = AtomicUsize::new(0);
    let completed = AtomicUsize::new(0);
    let failed = AtomicBool::new(false);
    
    let workers = thread::available_parallelism().map_or(1, usize::from).min(2);
    let assets = thread::scope(|scope| {
        let handles = (0..workers).map(|_| scope.spawn(|| {
            let mut result = Vec::new();
            loop {
                if failed.load(Ordering::Relaxed) { break; }
                let index = next.fetch_add(1, Ordering::Relaxed);
                let Some(path) = files.get(index) else { break; };
                let name = path.strip_prefix(&merged).map_err(invalid)?.to_string_lossy().replace('\\', "/");
                let asset = optimize_file(path, previous.get(&name), &cache, &encoded_cache).map_err(|error| {
                    failed.store(true, Ordering::Relaxed);
                    invalid(format!("{name}：{}", error.message))
                })?;
                result.push((name, asset));
                let count = completed.fetch_add(1, Ordering::Relaxed) + 1;
                if count % 128 == 0 || count == files.len() {
                    println!("复用已有资源并核对：{count}/{}", files.len());
                }
            }
            Ok::<_, CommandError>(result)
        })).collect::<Vec<_>>();
        let mut assets = BTreeMap::new();
        for handle in handles {
            assets.extend(handle.join().map_err(|_| invalid("资源压缩线程异常退出"))??);
        }
        Ok::<_, CommandError>(assets)
    })?;
    let source: u64 = assets.values().map(|asset| asset.source_bytes).sum();
    let output: u64 = assets.values().map(|asset| asset.bytes).sum();
    let changed = assets.values().filter(|asset| asset.sha256 != asset.source_sha256).count();
    let receipt = Receipt { schema: SCHEMA, assets };
    atomic_write(receipt_path, &serde_json::to_vec(&receipt).map_err(invalid)?, &cache)?;
    encoded_cache.retain_receipts(&cache)?;
    println!("资源准备完成：复用 {changed} 个无损结果，{source} -> {output} 字节；其余资源保持原文件");
    Ok(())
}

fn optimize_file(path: &Path, previous: Option<&Asset>, cache: &Path, encoded_cache: &cache::Cache) -> Result<Asset, CommandError> {
    let metadata = fs::metadata(path).map_err(invalid)?;
    let source_sha256 = sha256_file(path)?;
    if let Some(previous) = previous.filter(|asset| asset.sha256 == source_sha256 && asset.bytes == metadata.len()) {
        encoded_cache.store_file(previous, path, cache)?;
        return Ok(previous.clone());
    }
    let mut asset = Asset { sha256: source_sha256.clone(), source_sha256,
        bytes: metadata.len(), source_bytes: metadata.len() };
    if metadata.len() > MAX_IMAGE_BYTES || !path.extension().is_some_and(|ext| ext.as_encoded_bytes().eq_ignore_ascii_case(b"webp")) {
        return Ok(asset);
    }
    if let Some(output) = encoded_cache.restore(&asset.source_sha256)? {
        if (output.len() as u64) < asset.source_bytes {
            if sha256_file(path)? != asset.source_sha256 {
                return Err(invalid("合并资源在缓存复用期间发生变化"));
            }
            atomic_write(path, &output, cache)?;
            asset.bytes = output.len() as u64;
            asset.sha256 = digest(&output);
            return Ok(asset);
        }
    }
    
    
    
    Ok(asset)
}

fn atomic_write(path: &Path, bytes: &[u8], cache: &Path) -> Result<(), CommandError> {
    let mut temporary = tempfile::Builder::new().prefix(TEMPORARY_PREFIX).tempfile_in(cache).map_err(invalid)?;
    temporary.write_all(bytes).map_err(invalid)?;
    temporary.as_file().sync_all().map_err(invalid)?;
    if sha256_file(temporary.path())? != digest(bytes) {
        return Err(invalid("构建中间文件落盘回读不一致"));
    }
    temporary.persist(path).map_err(invalid)?;
    Ok(())
}

fn digest(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }

pub(super) fn verify(plan: &BuildPlan) -> Result<(), CommandError> {
    let Some(context) = &plan.coexist else { return Ok(()); };
    let receipt = read_receipt(&context.cache_root.join(format!("apk-assets-{}.json", plan.variant.request_name())))?;
    if receipt.schema != SCHEMA { return Err(invalid("APK 无损资源回执版本不匹配")); }
    let mut archive = zip::ZipArchive::new(BufReader::with_capacity(256 * 1024,
        fs::File::open(&plan.artifact_path).map_err(invalid)?)).map_err(invalid)?;
    let mut remaining = receipt.assets.keys().cloned().collect::<BTreeSet<_>>();
    let mut buffer = [0; 64 * 1024];
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(invalid)?;
        if entry.is_dir() { continue; }
        let Some(name) = apk_verification::apk_entry_name(entry.name_raw(), entry.name())
            .strip_prefix("assets/").map(str::to_owned) else { continue; };
        let expected = receipt.assets.get(&name).ok_or_else(|| invalid(format!("APK 出现未核对资源：{name}")))?;
        if !remaining.remove(&name) || entry.size() != expected.bytes {
            return Err(invalid(format!("APK 资源重复或长度不一致：{name}")));
        }
        let mut hasher = Sha256::new();
        loop {
            let count = entry.read(&mut buffer).map_err(invalid)?;
            if count == 0 { break; }
            hasher.update(&buffer[..count]);
        }
        if format!("{:x}", hasher.finalize()) != expected.sha256 {
            return Err(invalid(format!("APK 资源与无损压缩回执不一致：{name}")));
        }
    }
    if let Some(name) = remaining.first() {
        return Err(invalid(format!("APK 缺少合并资源：{name}")));
    }
    Ok(())
}
