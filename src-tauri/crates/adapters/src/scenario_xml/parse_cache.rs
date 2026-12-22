use super::*;
use std::{collections::VecDeque, sync::{Arc, Mutex, OnceLock}};

struct Entry {
    digest: [u8; 32],
    file_name: String,
    source_bytes: usize,
    scenario: Arc<CanonicalScenario>,
}

static PARSED: OnceLock<Mutex<VecDeque<Entry>>> = OnceLock::new();
const MAX_CACHED_SOURCE_BYTES: usize = 16 * 1024 * 1024;
const MAX_CACHED_AREAS: usize = 100_000;

pub(super) fn parse(bytes: &[u8], file_name: &str) -> Result<CanonicalScenario, CommandError> {
    if bytes.len() as u64 > MAX_SCENARIO_BYTES { return Err(invalid("场景 XML 超过 16 MiB 安全上限")); }
    let digest: [u8; 32] = Sha256::digest(bytes).into();
    let cache = PARSED.get_or_init(|| Mutex::new(VecDeque::new()));
    let existing = {
        let mut entries = cache.lock().map_err(|_| invalid("剧本解析缓存锁失效"))?;
        entries.iter().position(|entry| entry.digest == digest && entry.file_name == file_name).map(|index| {
            let entry = entries.remove(index).unwrap();
            let scenario = Arc::clone(&entry.scenario);
            entries.push_back(entry);
            scenario
        })
    };
    if let Some(scenario) = existing { return Ok((*scenario).clone()); }
    let scenario = parse_scenario_xml_uncached(bytes, file_name)?;
    if scenario.areas.len() <= MAX_CACHED_AREAS {
        let mut entries = cache.lock().map_err(|_| invalid("剧本解析缓存锁失效"))?;
        while !entries.is_empty() && (entries.len() >= 4
            || entries.iter().map(|entry| entry.source_bytes).sum::<usize>() + bytes.len() > MAX_CACHED_SOURCE_BYTES
            || entries.iter().map(|entry| entry.scenario.areas.len()).sum::<usize>() + scenario.areas.len() > MAX_CACHED_AREAS) {
            entries.pop_front();
        }
        entries.push_back(Entry { digest, file_name: file_name.into(), source_bytes: bytes.len(), scenario: Arc::new(scenario.clone()) });
    }
    Ok(scenario)
}
