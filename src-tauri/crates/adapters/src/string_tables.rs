use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    ops::Range,
    path::{Path, PathBuf},
};

use domain::{
    CanonicalStringTableDocument, CanonicalStringTableEntry, CanonicalStringTableProject,
    CommandError, StringTableDevice, StringTableLocale, StringTableValuePatch,
};
use quick_xml::{events::Event, Reader, XmlVersion};
use sha2::{Digest, Sha256};

const MAX_DOCUMENT_BYTES: u64 = 4 * 1024 * 1024;
const MAX_XML_EVENTS: usize = 1_000_000;
const MAX_PATCHES: usize = 256;
const MAX_KEY_RENAMES: usize = 4_096;
const MAX_KEY_BYTES: usize = 1024;
const MAX_VALUE_BYTES: usize = 65_536;
const PLIST_DOCTYPE: &[u8] = b"plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\"";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StringTableFileIdentity {
    pub file_name: &'static str,
    pub locale: StringTableLocale,
    pub device: StringTableDevice,
}

pub const STRING_TABLE_FILE_IDENTITIES: [StringTableFileIdentity; 12] = [
    identity(
        "stringtable_cn.xml",
        StringTableLocale::Cn,
        StringTableDevice::Desktop,
    ),
    identity(
        "stringtable_cn_iPad.xml",
        StringTableLocale::Cn,
        StringTableDevice::Ipad,
    ),
    identity(
        "stringtable_en.xml",
        StringTableLocale::En,
        StringTableDevice::Desktop,
    ),
    identity(
        "stringtable_en_iPad.xml",
        StringTableLocale::En,
        StringTableDevice::Ipad,
    ),
    identity(
        "stringtable_ja.xml",
        StringTableLocale::Ja,
        StringTableDevice::Desktop,
    ),
    identity(
        "stringtable_ja_iPad.xml",
        StringTableLocale::Ja,
        StringTableDevice::Ipad,
    ),
    identity(
        "stringtable_kr.xml",
        StringTableLocale::Kr,
        StringTableDevice::Desktop,
    ),
    identity(
        "stringtable_kr_iPad.xml",
        StringTableLocale::Kr,
        StringTableDevice::Ipad,
    ),
    identity(
        "stringtable_ru.xml",
        StringTableLocale::Ru,
        StringTableDevice::Desktop,
    ),
    identity(
        "stringtable_ru_iPad.xml",
        StringTableLocale::Ru,
        StringTableDevice::Ipad,
    ),
    identity(
        "stringtable_tw.xml",
        StringTableLocale::Tw,
        StringTableDevice::Desktop,
    ),
    identity(
        "stringtable_tw_iPad.xml",
        StringTableLocale::Tw,
        StringTableDevice::Ipad,
    ),
];

const fn identity(
    file_name: &'static str,
    locale: StringTableLocale,
    device: StringTableDevice,
) -> StringTableFileIdentity {
    StringTableFileIdentity {
        file_name,
        locale,
        device,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct StringTableEntryContract {
    key: String,
    value: String,
    value_range: Range<usize>,
    key_element_range: Range<usize>,
    string_element_range: Range<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct StringTableDocumentContract {
    file_name: String,
    byte_length: u64,
    sha256: String,
    entries: BTreeMap<String, StringTableEntryContract>,
    shadowed_entries: BTreeMap<String, Vec<StringTableEntryContract>>,
    insertion_offset: usize,
    child_indent: Vec<u8>,
    newline: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringTableResourceContract {
    documents: BTreeMap<String, StringTableDocumentContract>,
}

impl StringTableResourceContract {
    pub fn file_names(&self) -> Vec<String> {
        self.documents.keys().cloned().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.documents.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringTableInspection {
    pub contract: StringTableResourceContract,
    pub project: CanonicalStringTableProject,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringTableStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedStringTableUpdates {
    pub changed_files: Vec<StringTableStateFile>,
    pub inspection: StringTableInspection,
}

pub fn string_table_file_name(
    locale: StringTableLocale,
    device: StringTableDevice,
) -> &'static str {
    STRING_TABLE_FILE_IDENTITIES
        .iter()
        .find(|identity| identity.locale == locale && identity.device == device)
        .map(|identity| identity.file_name)
        .expect("字符串表语言与设备枚举具有固定文件身份")
}

pub fn inspect_string_tables(root: &Path) -> Result<StringTableInspection, CommandError> {
    let root = canonical_directory(root)?;
    let mut contracts = BTreeMap::new();
    let mut documents = Vec::new();
    let mut missing_file_names = Vec::new();

    for identity in STRING_TABLE_FILE_IDENTITIES {
        let path = root.join(identity.file_name);
        let bytes = match read_optional_document(&path, identity.file_name)? {
            Some(bytes) => bytes,
            None => {
                missing_file_names.push(identity.file_name.to_owned());
                continue;
            }
        };
        let contract = parse_document(identity.file_name, &bytes)?;
        documents.push(CanonicalStringTableDocument {
            file_name: identity.file_name.to_owned(),
            locale: identity.locale,
            device: identity.device,
            byte_length: contract.byte_length,
            sha256: contract.sha256.clone(),
            entries: contract
                .entries
                .values()
                .map(|entry| CanonicalStringTableEntry {
                    key: entry.key.clone(),
                    value: entry.value.clone(),
                })
                .collect(),
        });
        contracts.insert(identity.file_name.to_owned(), contract);
    }

    Ok(StringTableInspection {
        contract: StringTableResourceContract {
            documents: contracts,
        },
        project: CanonicalStringTableProject {
            complete: missing_file_names.is_empty(),
            documents,
            missing_file_names,
        },
    })
}

pub fn read_string_table_state_files(
    root: &Path,
    expected: &StringTableResourceContract,
) -> Result<Vec<StringTableStateFile>, CommandError> {
    let root = canonical_directory(root)?;
    let actual = inspect_string_tables(&root)?;
    ensure_contract(expected, &actual.contract)?;
    expected
        .documents
        .iter()
        .map(|(file_name, contract)| {
            let bytes = read_required_document(&root.join(file_name), file_name)?;
            verify_document_contract(contract, &bytes)?;
            Ok(StringTableStateFile {
                relative_path: file_name.clone(),
                bytes,
            })
        })
        .collect()
}

pub fn encode_string_table_updates(
    root: &Path,
    expected: &StringTableResourceContract,
    updates: &[StringTableValuePatch],
) -> Result<EncodedStringTableUpdates, CommandError> {
    if updates.is_empty() || updates.len() > MAX_PATCHES {
        return Err(update_blocked(format!(
            "单次字符串表更新必须包含 1 到 {MAX_PATCHES} 项"
        )));
    }
    let root = canonical_directory(root)?;
    let actual = inspect_string_tables(&root)?;
    ensure_contract(expected, &actual.contract)?;

    let mut coordinates = BTreeSet::new();
    let mut by_file: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for update in updates {
        validate_key(&update.key)?;
        validate_value(&update.value)?;
        if !coordinates.insert((update.locale, update.device, update.key.clone())) {
            return Err(update_blocked(format!(
                "单次请求包含重复字符串表坐标：{:?}/{:?}/{}",
                update.locale, update.device, update.key
            )));
        }
        let file_name = string_table_file_name(update.locale, update.device);
        if !expected.documents.contains_key(file_name) {
            return Err(update_blocked(format!(
                "字符串表 {file_name} 不存在；当前版本禁止隐式创建缺失语言文件"
            )));
        }
        by_file
            .entry(file_name.to_owned())
            .or_default()
            .insert(update.key.clone(), update.value.clone());
    }

    let mut changed_files = Vec::new();
    for (file_name, file_updates) in by_file {
        let contract = expected
            .documents
            .get(&file_name)
            .expect("请求文件已由受控库存验证");
        let source = read_required_document(&root.join(&file_name), &file_name)?;
        verify_document_contract(contract, &source)?;
        if let Some(bytes) = rewrite_document(&source, contract, &file_updates)? {
            parse_document(&file_name, &bytes)?;
            changed_files.push(StringTableStateFile {
                relative_path: file_name,
                bytes,
            });
        }
    }

    let inspection = projected_inspection(&actual, &changed_files)?;
    Ok(EncodedStringTableUpdates {
        changed_files,
        inspection,
    })
}

pub fn encode_string_table_removals(
    root: &Path,
    expected: &StringTableResourceContract,
    keys: &[String],
) -> Result<EncodedStringTableUpdates, CommandError> {
    if keys.is_empty() || keys.len() > MAX_PATCHES {
        return Err(update_blocked(format!(
            "单次字符串表删除必须包含 1 到 {MAX_PATCHES} 个 key"
        )));
    }
    let mut unique = BTreeSet::new();
    for key in keys {
        validate_key(key)?;
        if !unique.insert(key.clone()) {
            return Err(update_blocked(format!(
                "单次字符串表删除包含重复 key：{key}"
            )));
        }
    }

    let root = canonical_directory(root)?;
    let actual = inspect_string_tables(&root)?;
    ensure_contract(expected, &actual.contract)?;
    let mut changed_files = Vec::new();
    for (file_name, contract) in &expected.documents {
        let source = read_required_document(&root.join(file_name), file_name)?;
        verify_document_contract(contract, &source)?;
        let mut ranges = unique
            .iter()
            .flat_map(|key| {
                contract.entries.get(key).into_iter().chain(
                    contract.shadowed_entries.get(key).into_iter().flatten(),
                )
            })
            .flat_map(|entry| {
                [
                    entry.key_element_range.clone(),
                    entry.string_element_range.clone(),
                ]
            })
            .collect::<Vec<_>>();
        if ranges.is_empty() {
            continue;
        }
        ranges.sort_by_key(|range| std::cmp::Reverse(range.start));
        let mut bytes = source.clone();
        let mut previous_start = source.len().saturating_add(1);
        for range in ranges {
            if range.start > range.end || range.end > source.len() || range.end > previous_start {
                return Err(update_blocked(
                    "字符串表删除范围重叠或越界；受控合同可能已损坏",
                ));
            }
            bytes.splice(range.clone(), std::iter::empty());
            previous_start = range.start;
        }
        parse_document(file_name, &bytes)?;
        changed_files.push(StringTableStateFile {
            relative_path: file_name.clone(),
            bytes,
        });
    }
    let inspection = projected_inspection(&actual, &changed_files)?;
    Ok(EncodedStringTableUpdates {
        changed_files,
        inspection,
    })
}

pub fn encode_string_table_key_renames(
    root: &Path,
    expected: &StringTableResourceContract,
    renames: &BTreeMap<String, String>,
) -> Result<EncodedStringTableUpdates, CommandError> {
    if renames.is_empty() || renames.len() > MAX_KEY_RENAMES {
        return Err(update_blocked(format!(
            "单次字符串表 key 重命名必须包含 1 到 {MAX_KEY_RENAMES} 项"
        )));
    }
    let mut new_keys = BTreeSet::new();
    for (current, next) in renames {
        validate_key(current)?;
        validate_key(next)?;
        if current == next {
            return Err(update_blocked(format!(
                "字符串表 key 重命名不能使用相同的新旧 key：{current}"
            )));
        }
        if !new_keys.insert(next.clone()) {
            return Err(update_blocked(format!(
                "字符串表 key 重命名产生重复目标：{next}"
            )));
        }
    }

    let root = canonical_directory(root)?;
    let actual = inspect_string_tables(&root)?;
    ensure_contract(expected, &actual.contract)?;
    if expected.documents.len() != STRING_TABLE_FILE_IDENTITIES.len() {
        return Err(update_blocked(
            "字符串表固定库存不完整，不能执行跨语言 key 重命名",
        ));
    }
    let old_keys = renames.keys().cloned().collect::<BTreeSet<_>>();
    let mut changed_files = Vec::with_capacity(expected.documents.len());
    for (file_name, contract) in &expected.documents {
        for key in &old_keys {
            if !contract.entries.contains_key(key) {
                return Err(update_blocked(format!(
                    "字符串表 {file_name} 缺少待重命名 key：{key}"
                )));
            }
        }
        for next in renames.values() {
            if contract.entries.contains_key(next) && !old_keys.contains(next) {
                return Err(CommandError::new(
                    "STRING_TABLE_KEY_CONFLICT",
                    format!("字符串表 {file_name} 已包含目标 key：{next}"),
                    false,
                ));
            }
        }
        let source = read_required_document(&root.join(file_name), file_name)?;
        verify_document_contract(contract, &source)?;
        let mut replacements = renames
            .iter()
            .flat_map(|(current, next)| {
                let entry = contract
                    .entries
                    .get(current)
                    .expect("待重命名 key 已在受控合同中验证");
                std::iter::once(entry)
                    .chain(contract.shadowed_entries.get(current).into_iter().flatten())
                    .map(move |entry| (entry.key_element_range.clone(), encoded_key_element(next)))
            })
            .collect::<Vec<_>>();
        replacements.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
        let mut bytes = source;
        let mut previous_start = bytes.len().saturating_add(1);
        for (range, replacement) in replacements {
            if range.start > range.end || range.end > bytes.len() || range.end > previous_start {
                return Err(update_blocked(
                    "字符串表 key 重命名范围重叠或越界；受控合同可能已损坏",
                ));
            }
            bytes.splice(range.clone(), replacement);
            previous_start = range.start;
        }
        let parsed = parse_document(file_name, &bytes)?;
        for (current, next) in renames {
            let before = contract
                .entries
                .get(current)
                .expect("旧 key 已验证存在");
            let after = parsed
                .entries
                .get(next)
                .ok_or_else(|| update_blocked(format!("重命名后缺少目标 key：{next}")))?;
            if after.value != before.value {
                return Err(update_blocked(format!(
                    "字符串表 {file_name} 的 key 重命名改变了原 value"
                )));
            }
        }
        changed_files.push(StringTableStateFile {
            relative_path: file_name.clone(),
            bytes,
        });
    }
    let inspection = projected_inspection(&actual, &changed_files)?;
    Ok(EncodedStringTableUpdates {
        changed_files,
        inspection,
    })
}

fn encoded_key_element(value: &str) -> Vec<u8> {
    let escaped = quick_xml::escape::escape(value);
    format!("<key>{escaped}</key>").into_bytes()
}

fn projected_inspection(
    baseline: &StringTableInspection,
    changed_files: &[StringTableStateFile],
) -> Result<StringTableInspection, CommandError> {
    let changed: BTreeMap<&str, &[u8]> = changed_files
        .iter()
        .map(|state| (state.relative_path.as_str(), state.bytes.as_slice()))
        .collect();
    let mut contracts = BTreeMap::new();
    let mut documents = Vec::new();
    for identity in STRING_TABLE_FILE_IDENTITIES {
        let contract = if let Some(bytes) = changed.get(identity.file_name) {
            Some(parse_document(identity.file_name, bytes)?)
        } else {
            baseline.contract.documents.get(identity.file_name).cloned()
        };
        let Some(contract) = contract else {
            continue;
        };
        documents.push(CanonicalStringTableDocument {
            file_name: identity.file_name.to_owned(),
            locale: identity.locale,
            device: identity.device,
            byte_length: contract.byte_length,
            sha256: contract.sha256.clone(),
            entries: contract
                .entries
                .values()
                .map(|entry| CanonicalStringTableEntry {
                    key: entry.key.clone(),
                    value: entry.value.clone(),
                })
                .collect(),
        });
        contracts.insert(identity.file_name.to_owned(), contract);
    }
    Ok(StringTableInspection {
        contract: StringTableResourceContract {
            documents: contracts,
        },
        project: CanonicalStringTableProject {
            complete: baseline.project.missing_file_names.is_empty(),
            documents,
            missing_file_names: baseline.project.missing_file_names.clone(),
        },
    })
}

#[cfg(test)]
#[test]
fn legacy_bom_string_table_preserves_byte_ranges_when_saved() {
    let source = "\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?><!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\"><plist version=\"1.0\"><dict><key>国家</key><string>旧名字</string><key>untouched</key><string>保留</string></dict></plist>".as_bytes();
    let parsed = parse_document("stringtable_cn_iPad.xml", source).unwrap();
    let updates = BTreeMap::from([("国家".into(), "新名字 & 国家".into()), ("added".into(), "新增".into())]);
    let saved = rewrite_document(source, &parsed, &updates).unwrap().unwrap();
    assert!(saved.starts_with(b"\xef\xbb\xbf"));
    assert!(std::str::from_utf8(&saved).unwrap().contains("<key>untouched</key><string>保留</string>"));
    let reopened = parse_document("stringtable_cn_iPad.xml", &saved).unwrap();
    assert_eq!(reopened.entries["国家"].value, "新名字 & 国家");
    assert_eq!(reopened.entries["added"].value, "新增");
    assert!(rewrite_document(&saved, &reopened, &updates).unwrap().is_none());
}

#[cfg(test)]
#[test]
fn legacy_string_table_without_doctype_roundtrips_without_inserting_one() {
    let source = "\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<plist version=\"1.0\"><dict><key>名称</key><string>旧值</string><!-- 原注释 --><key>kept</key><string>保留 &amp; 原文</string></dict></plist>".as_bytes();
    let parsed = parse_document("stringtable_cn.xml", source).unwrap();
    let updates = BTreeMap::from([("名称".into(), "新值 & 内容".into())]);
    let saved = rewrite_document(source, &parsed, &updates).unwrap().unwrap();
    let text = std::str::from_utf8(&saved).unwrap();
    assert!(!text.contains("DOCTYPE"));
    assert!(text.starts_with("\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n"));
    assert!(text.contains("<!-- 原注释 --><key>kept</key><string>保留 &amp; 原文</string>"));
    let reopened = parse_document("stringtable_cn.xml", &saved).unwrap();
    assert_eq!(reopened.entries["名称"].value, "新值 & 内容");
    assert!(rewrite_document(&saved, &reopened, &updates).unwrap().is_none());
}

#[cfg(test)]
#[test]
fn optional_string_table_doctype_does_not_allow_custom_entities_or_bad_structure() {
    for source in [
        "<!DOCTYPE plist [<!ENTITY custom 'text'>]><plist version=\"1.0\"><dict><key>a</key><string>&custom;</string></dict></plist>",
        "<!DOCTYPE plist SYSTEM 'file:///private'><plist version=\"1.0\"><dict></dict></plist>",
        "<plist version=\"1.0\"><dict><key>a</key><string>&custom;</string></dict></plist>",
        "<plist version=\"1.0\"><dict><key>a</key></dict></plist>",
    ] {
        assert!(parse_document("stringtable_cn.xml", source.as_bytes()).is_err(), "{source}");
    }
}

#[cfg(test)]
#[test]
fn legacy_duplicate_string_keys_keep_native_precedence_through_edit_rename_and_delete() {
    let root = tempfile::tempdir().unwrap();
    let source = "\u{feff}<plist version=\"1.0\"><dict>\r\n<key>重复</key><string>原值 &amp; 保留</string>\r\n<key>kept</key><string>untouched</string>\r\n<key>重复</key><string>生效值</string>\r\n</dict></plist>".as_bytes();
    for identity in STRING_TABLE_FILE_IDENTITIES {
        fs::write(root.path().join(identity.file_name), source).unwrap();
    }
    let inspected = inspect_string_tables(root.path()).unwrap();
    let identity = &STRING_TABLE_FILE_IDENTITIES[0];
    assert_eq!(inspected.contract.documents[identity.file_name].entries["重复"].value, "生效值");
    for file in read_string_table_state_files(root.path(), &inspected.contract).unwrap() {
        assert_eq!(file.bytes, source);
    }
    let updated = encode_string_table_updates(root.path(), &inspected.contract, &[StringTableValuePatch {
        locale: identity.locale, device: identity.device, key: "重复".into(), value: "修改后".into(),
    }]).unwrap();
    assert_eq!(updated.changed_files.len(), 1);
    assert_eq!(updated.changed_files[0].bytes, String::from_utf8(source.to_vec()).unwrap().replace("生效值", "修改后").as_bytes());
    for file in &updated.changed_files {
        fs::write(root.path().join(&file.relative_path), &file.bytes).unwrap();
    }
    let reopened = inspect_string_tables(root.path()).unwrap();
    assert_eq!(reopened, updated.inspection);
    let renamed = encode_string_table_key_renames(root.path(), &reopened.contract,
        &BTreeMap::from([("重复".into(), "新键".into())])).unwrap();
    for file in &renamed.changed_files {
        let text = std::str::from_utf8(&file.bytes).unwrap();
        assert!(!text.contains("<key>重复</key>"));
        assert_eq!(text.matches("<key>新键</key>").count(), 2);
        assert!(text.contains("<string>原值 &amp; 保留</string>"));
        fs::write(root.path().join(&file.relative_path), &file.bytes).unwrap();
    }
    assert_eq!(inspect_string_tables(root.path()).unwrap(), renamed.inspection);
    let removed = encode_string_table_removals(root.path(), &renamed.inspection.contract, &["新键".into()]).unwrap();
    for file in &removed.changed_files {
        fs::write(root.path().join(&file.relative_path), &file.bytes).unwrap();
    }
    let final_state = inspect_string_tables(root.path()).unwrap();
    assert_eq!(final_state, removed.inspection);
    assert!(final_state.project.documents.iter().all(|doc| doc.entries.len() == 1 && doc.entries[0].key == "kept"));
    assert_eq!(encode_string_table_updates(root.path(), &inspected.contract, &[StringTableValuePatch {
        locale: identity.locale, device: identity.device, key: "重复".into(), value: "stale".into(),
    }]).unwrap_err().code, "STRING_TABLE_CONTRACT_STALE");
}

fn rewrite_document(
    source: &[u8],
    contract: &StringTableDocumentContract,
    updates: &BTreeMap<String, String>,
) -> Result<Option<Vec<u8>>, CommandError> {
    let mut edits: Vec<(Range<usize>, Vec<u8>)> = Vec::new();
    let mut additions = Vec::new();
    for (key, value) in updates {
        let escaped_value = quick_xml::escape::escape(value).as_bytes().to_vec();
        match contract.entries.get(key) {
            Some(entry) if entry.value == *value => {}
            Some(entry) => edits.push((entry.value_range.clone(), escaped_value)),
            None => additions.push((key, escaped_value)),
        }
    }
    if !additions.is_empty() {
        let mut bytes = Vec::new();
        for (key, escaped_value) in additions {
            bytes.extend_from_slice(&contract.child_indent);
            bytes.extend_from_slice(b"<key>");
            bytes.extend_from_slice(quick_xml::escape::escape(key).as_bytes());
            bytes.extend_from_slice(b"</key>");
            bytes.extend_from_slice(&contract.newline);
            bytes.extend_from_slice(&contract.child_indent);
            bytes.extend_from_slice(b"<string>");
            bytes.extend_from_slice(&escaped_value);
            bytes.extend_from_slice(b"</string>");
            bytes.extend_from_slice(&contract.newline);
        }
        edits.push((contract.insertion_offset..contract.insertion_offset, bytes));
    }
    if edits.is_empty() {
        return Ok(None);
    }
    edits.sort_by_key(|edit| std::cmp::Reverse(edit.0.start));
    let mut rewritten = source.to_vec();
    let mut previous_start = source.len().saturating_add(1);
    for (range, replacement) in edits {
        if range.start > range.end || range.end > source.len() || range.end > previous_start {
            return Err(update_blocked(
                "字符串表更新范围重叠或越界；受控合同可能已损坏",
            ));
        }
        rewritten.splice(range.clone(), replacement);
        previous_start = range.start;
    }
    Ok(Some(rewritten))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveElementKind {
    Key,
    String,
}

#[derive(Debug, Clone, Copy)]
struct ActiveElement {
    kind: ActiveElementKind,
    element_start: usize,
    content_start: usize,
}

#[derive(Debug, Clone)]
struct PendingKey {
    value: String,
    element_range: Range<usize>,
}

fn parse_document(
    file_name: &str,
    bytes: &[u8],
) -> Result<StringTableDocumentContract, CommandError> {
    std::str::from_utf8(bytes)
        .map_err(|_| invalid(format!("{file_name} 必须使用 UTF-8 编码")))?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_DOCUMENT_BYTES {
        return Err(invalid(format!(
            "{file_name} 大小必须为 1 到 {MAX_DOCUMENT_BYTES} 字节"
        )));
    }

    let bom_bytes = if bytes.starts_with(b"\xef\xbb\xbf") { 3 } else { 0 };
    let mut reader = Reader::from_reader(&bytes[bom_bytes..]);
    reader.config_mut().trim_text(false);
    let mut declaration_seen = false;
    let mut doctype_seen = false;
    let mut plist_seen = false;
    let mut plist_open = false;
    let mut dict_seen = false;
    let mut dict_open = false;
    let mut document_closed = false;
    let mut active = None;
    let mut pending_key: Option<PendingKey> = None;
    let mut entries = BTreeMap::new();
    let mut shadowed_entries: BTreeMap<String, Vec<StringTableEntryContract>> = BTreeMap::new();
    let mut events = 0usize;
    let mut first_child_start = None;
    let mut dict_close_start = None;

    loop {
        events = events.saturating_add(1);
        if events > MAX_XML_EVENTS {
            return Err(invalid(format!("{file_name} XML 事件数量超过安全上限")));
        }
        let event_start = bom_bytes + reader.buffer_position() as usize;
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法解析 {file_name}：{error}")))?;
        let position = bom_bytes + reader.buffer_position() as usize;
        match event {
            Event::Decl(declaration) => {
                if declaration_seen || doctype_seen || plist_seen || active.is_some() {
                    return Err(invalid(format!("{file_name} XML 声明位置或数量无效")));
                }
                let version = declaration
                    .version()
                    .map_err(|error| invalid(format!("{file_name} XML 版本声明无效：{error}")))?;
                if version.as_ref() != b"1.0" {
                    return Err(invalid(format!("{file_name} XML 版本必须为 1.0")));
                }
                if let Some(encoding) = declaration.encoding() {
                    let encoding = encoding.map_err(|error| {
                        invalid(format!("{file_name} XML 编码声明无效：{error}"))
                    })?;
                    if !encoding.as_ref().eq_ignore_ascii_case(b"utf-8") {
                        return Err(invalid(format!("{file_name} XML 编码声明必须为 UTF-8")));
                    }
                }
                declaration_seen = true;
            }
            Event::DocType(doctype) => {
                if doctype_seen
                    || plist_seen
                    || active.is_some()
                    || doctype.as_ref() != PLIST_DOCTYPE
                {
                    return Err(invalid(format!(
                        "{file_name} 只允许固定的 Apple plist 1.0 公共 DOCTYPE，且不解析外部实体"
                    )));
                }
                doctype_seen = true;
            }
            Event::Start(element) => {
                if active.is_some() || document_closed {
                    return Err(invalid(format!("{file_name} 包含不支持的嵌套节点")));
                }
                let name = element.name();
                if !plist_seen && name.as_ref() == b"plist" {
                    validate_plist_attributes(&reader, &element, file_name)?;
                    plist_seen = true;
                    plist_open = true;
                } else if plist_open && !dict_seen && name.as_ref() == b"dict" {
                    ensure_no_attributes(&element, file_name, "dict")?;
                    dict_seen = true;
                    dict_open = true;
                } else if dict_open && name.as_ref() == b"key" && pending_key.is_none() {
                    ensure_no_attributes(&element, file_name, "key")?;
                    first_child_start.get_or_insert(event_start);
                    active = Some(ActiveElement {
                        kind: ActiveElementKind::Key,
                        element_start: event_start,
                        content_start: position,
                    });
                } else if dict_open && name.as_ref() == b"string" && pending_key.is_some() {
                    ensure_no_attributes(&element, file_name, "string")?;
                    active = Some(ActiveElement {
                        kind: ActiveElementKind::String,
                        element_start: event_start,
                        content_start: position,
                    });
                } else {
                    return Err(invalid(format!(
                        "{file_name} plist/dict 必须严格交替包含 key 与 string"
                    )));
                }
            }
            Event::End(element) => {
                let name = element.name();
                let end_start = position
                    .checked_sub(name.as_ref().len() + 3)
                    .ok_or_else(|| invalid(format!("{file_name} 结束标签字节范围无效")))?;
                if let Some(current) = active.take() {
                    let expected_name = match current.kind {
                        ActiveElementKind::Key => b"key".as_slice(),
                        ActiveElementKind::String => b"string".as_slice(),
                    };
                    if name.as_ref() != expected_name || current.content_start > end_start {
                        return Err(invalid(format!("{file_name} key/string 结束标签不匹配")));
                    }
                    let raw = std::str::from_utf8(&bytes[current.content_start..end_start])
                        .map_err(|_| invalid(format!("{file_name} 文本不是 UTF-8")))?;
                    let value = quick_xml::escape::unescape(raw)
                        .map_err(|error| invalid(format!("{file_name} 文本实体无效：{error}")))?
                        .into_owned();
                    match current.kind {
                        ActiveElementKind::Key => {
                            validate_key(&value)?;
                            pending_key = Some(PendingKey {
                                value,
                                element_range: current.element_start..position,
                            });
                        }
                        ActiveElementKind::String => {
                            validate_value(&value)?;
                            let pending = pending_key.take().ok_or_else(|| {
                                invalid(format!("{file_name} string 缺少前置 key"))
                            })?;
                            
                            
                            let key = pending.value.clone();
                            if let Some(shadowed) = entries.insert(
                                pending.value.clone(),
                                StringTableEntryContract {
                                    key: pending.value,
                                    value,
                                    value_range: current.content_start..end_start,
                                    key_element_range: pending.element_range,
                                    string_element_range: current.element_start..position,
                                },
                            ) {
                                shadowed_entries.entry(key).or_default().push(shadowed);
                            }
                        }
                    }
                } else if dict_open && name.as_ref() == b"dict" {
                    if pending_key.is_some() {
                        return Err(invalid(format!("{file_name} 存在没有 string 的 key")));
                    }
                    dict_open = false;
                    dict_close_start = Some(end_start);
                } else if plist_open && !dict_open && dict_seen && name.as_ref() == b"plist" {
                    plist_open = false;
                    document_closed = true;
                } else {
                    return Err(invalid(format!("{file_name} 结束标签与 plist 结构不匹配")));
                }
            }
            Event::Text(text) => {
                if active.is_none() {
                    let decoded = text
                        .decode()
                        .map_err(|error| invalid(format!("{file_name} 文本无法解码：{error}")))?;
                    if !decoded.trim().is_empty() {
                        return Err(invalid(format!(
                            "{file_name} key/string 之外只允许空白文本"
                        )));
                    }
                }
            }
            Event::GeneralRef(_) if active.is_some() => {}
            Event::Comment(_) | Event::PI(_) if active.is_none() => {}
            Event::CData(_) => {
                return Err(invalid(format!(
                    "{file_name} 不接受无法证明无损改写的 CDATA"
                )));
            }
            Event::Empty(_) | Event::GeneralRef(_) => {
                return Err(invalid(format!("{file_name} 包含不支持的空节点或实体位置")));
            }
            Event::Eof => break,
            _ => return Err(invalid(format!("{file_name} 包含不支持的 XML 事件"))),
        }
    }

    if !plist_seen
        || !dict_seen
        || !document_closed
        || plist_open
        || dict_open
        || active.is_some()
        || pending_key.is_some()
    {
        return Err(invalid(format!("{file_name} 缺少完整的 plist/dict 结构")));
    }
    let dict_close_start =
        dict_close_start.ok_or_else(|| invalid(format!("{file_name} 缺少 dict 结束标签")))?;
    let insertion_offset = closing_line_start(bytes, dict_close_start);
    let newline = detect_newline(bytes).to_vec();
    let parent_indent = bytes[insertion_offset..dict_close_start].to_vec();
    let child_indent = first_child_start
        .map(|offset| line_indent(bytes, offset))
        .filter(|indent| !indent.is_empty())
        .unwrap_or_else(|| {
            let mut indent = parent_indent;
            indent.push(b'\t');
            indent
        });

    Ok(StringTableDocumentContract {
        file_name: file_name.to_owned(),
        byte_length: bytes.len() as u64,
        sha256: sha256_upper(bytes),
        entries,
        shadowed_entries,
        insertion_offset,
        child_indent,
        newline,
    })
}

fn validate_plist_attributes(
    reader: &Reader<&[u8]>,
    element: &quick_xml::events::BytesStart<'_>,
    file_name: &str,
) -> Result<(), CommandError> {
    let mut version = None;
    for attribute in element.attributes().with_checks(true) {
        let attribute =
            attribute.map_err(|error| invalid(format!("{file_name} plist 属性无效：{error}")))?;
        if attribute.key.as_ref() != b"version" || version.is_some() {
            return Err(invalid(format!(
                "{file_name} plist 只允许唯一 version 属性"
            )));
        }
        version = Some(
            attribute
                .decoded_and_normalized_value(XmlVersion::Explicit1_0, reader.decoder())
                .map_err(|error| invalid(format!("{file_name} plist version 无法解码：{error}")))?
                .into_owned(),
        );
    }
    if version.as_deref() != Some("1.0") {
        return Err(invalid(format!("{file_name} plist version 必须为 1.0")));
    }
    Ok(())
}

fn ensure_no_attributes(
    element: &quick_xml::events::BytesStart<'_>,
    file_name: &str,
    element_name: &str,
) -> Result<(), CommandError> {
    if element.attributes().next().is_some() {
        return Err(invalid(format!(
            "{file_name} 的 {element_name} 节点不允许属性"
        )));
    }
    Ok(())
}

fn validate_key(value: &str) -> Result<(), CommandError> {
    if value.is_empty() || value.len() > MAX_KEY_BYTES {
        return Err(update_blocked(format!(
            "字符串表 key 必须为 1 到 {MAX_KEY_BYTES} 字节"
        )));
    }
    validate_xml_text(value, "字符串表 key")
}

fn validate_value(value: &str) -> Result<(), CommandError> {
    if value.len() > MAX_VALUE_BYTES {
        return Err(update_blocked(format!(
            "字符串表值不得超过 {MAX_VALUE_BYTES} 字节"
        )));
    }
    validate_xml_text(value, "字符串表值")
}

fn validate_xml_text(value: &str, field: &str) -> Result<(), CommandError> {
    if value.chars().any(|character| {
        !matches!(
            character,
            '\u{9}' | '\u{A}' | '\u{D}' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}'
        )
    }) {
        return Err(update_blocked(format!("{field} 包含 XML 1.0 禁止字符")));
    }
    Ok(())
}

fn closing_line_start(bytes: &[u8], close_start: usize) -> usize {
    let mut offset = close_start;
    while offset > 0 && matches!(bytes[offset - 1], b' ' | b'\t') {
        offset -= 1;
    }
    if offset > 0 && bytes[offset - 1] == b'\n' {
        offset
    } else {
        close_start
    }
}

fn line_indent(bytes: &[u8], element_start: usize) -> Vec<u8> {
    let line_start = bytes[..element_start]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |position| position + 1);
    let indent = &bytes[line_start..element_start];
    if indent.iter().all(|byte| matches!(byte, b' ' | b'\t')) {
        indent.to_vec()
    } else {
        Vec::new()
    }
}

fn detect_newline(bytes: &[u8]) -> &'static [u8] {
    if bytes.windows(2).any(|window| window == b"\r\n") {
        b"\r\n"
    } else {
        b"\n"
    }
}

fn canonical_directory(root: &Path) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(root).map_err(|error| {
        invalid(format!(
            "无法读取字符串表根目录 {}：{error}",
            root.display()
        ))
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(invalid("字符串表根目录必须是非符号链接目录"));
    }
    fs::canonicalize(root).map_err(|error| {
        invalid(format!(
            "无法规范化字符串表根目录 {}：{error}",
            root.display()
        ))
    })
}

fn read_optional_document(path: &Path, file_name: &str) -> Result<Option<Vec<u8>>, CommandError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(invalid(format!(
                "无法读取字符串表 {file_name} 文件身份：{error}"
            )))
        }
    };
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid(format!(
            "字符串表 {file_name} 必须是非符号链接普通文件"
        )));
    }
    if metadata.len() == 0 || metadata.len() > MAX_DOCUMENT_BYTES {
        return Err(invalid(format!(
            "字符串表 {file_name} 大小必须为 1 到 {MAX_DOCUMENT_BYTES} 字节"
        )));
    }
    fs::read(path)
        .map(Some)
        .map_err(|error| invalid(format!("无法读取字符串表 {file_name}：{error}")))
}

fn read_required_document(path: &Path, file_name: &str) -> Result<Vec<u8>, CommandError> {
    read_optional_document(path, file_name)?
        .ok_or_else(|| stale_contract(format!("受控字符串表 {file_name} 在复检时已不存在")))
}

fn ensure_contract(
    expected: &StringTableResourceContract,
    actual: &StringTableResourceContract,
) -> Result<(), CommandError> {
    if expected != actual {
        return Err(stale_contract(
            "字符串表磁盘库存或字节身份已偏离受控基线，请重新打开工程",
        ));
    }
    Ok(())
}

fn verify_document_contract(
    expected: &StringTableDocumentContract,
    bytes: &[u8],
) -> Result<(), CommandError> {
    if expected.byte_length != bytes.len() as u64 || expected.sha256 != sha256_upper(bytes) {
        return Err(stale_contract(format!(
            "字符串表 {} 的字节身份已偏离受控基线",
            expected.file_name
        )));
    }
    Ok(())
}

fn sha256_upper(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect()
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_STRING_TABLES", message, false)
}

fn stale_contract(message: impl Into<String>) -> CommandError {
    CommandError::new("STRING_TABLE_CONTRACT_STALE", message, false)
}

fn update_blocked(message: impl Into<String>) -> CommandError {
    CommandError::new("STRING_TABLE_UPDATE_BLOCKED", message, false)
}
