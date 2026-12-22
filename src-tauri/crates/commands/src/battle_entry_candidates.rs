use std::{collections::BTreeSet, fs, path::{Component, Path, PathBuf}};

use adapters::{
    read_battle_entry_candidate_file, BattleEntryAtlasAdditionCandidate,
    BattleEntryCandidateFile,
};
use domain::{BattleEntryAtlasKind, BattleEntryTitleLocale, CommandError};
use serde::Deserialize;
use storage::{prepare_working_copy, write_atomic, WorkingCopyTransaction};

pub(super) const BATTLE_ENTRY_CANDIDATES_FORMAT: &str = "battle-entry-candidates-v1";
pub(super) const BATTLE_ENTRY_CANDIDATES_MANIFEST: &str = "battle-entry-candidates.json";

const MAX_MANIFEST_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
struct CandidateFileContract {
    kind: BattleEntryAtlasKind,
    locale: Option<BattleEntryTitleLocale>,
    relative_path: String,
    byte_length: u64,
    sha256: String,
    format: String,
    width: u32,
    height: u32,
}

#[derive(Debug, Clone)]
pub(super) struct ImportedBattleEntryCandidates {
    pub(super) source_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    files: Vec<CandidateFileContract>,
}

pub(super) struct PreparedBattleEntryCandidateImport {
    source_root: PathBuf,
    transaction: WorkingCopyTransaction,
    files: Vec<CandidateFileContract>,
}

impl PreparedBattleEntryCandidateImport {
    pub(super) fn commit(self) -> Result<ImportedBattleEntryCandidates, CommandError> {
        let working_copy_path = self.transaction.commit()?;
        verify_candidate_files(&working_copy_path, &self.files)?;
        Ok(ImportedBattleEntryCandidates {
            source_root: self.source_root,
            working_copy_path,
            files: self.files,
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CandidateManifest {
    format: String,
    button: String,
    titles: CandidateTitleManifest,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CandidateTitleManifest {
    zh_cn: String,
    default: String,
    zh_tw: String,
    ja: String,
    ko: String,
    ru: String,
}

#[derive(Debug, Clone, Copy)]
struct CandidateSpec<'a> {
    kind: BattleEntryAtlasKind,
    locale: Option<BattleEntryTitleLocale>,
    source_name: &'a str,
    target_stem: &'static str,
}

pub(super) fn prepare_candidate_bundle(
    source_root: &Path,
    imports_root: &Path,
    operation_id: &str,
) -> Result<PreparedBattleEntryCandidateImport, CommandError> {
    let manifest = read_manifest(source_root)?;
    let specs = candidate_specs(&manifest);
    let mut source_names = BTreeSet::new();
    for spec in &specs {
        let key = validate_direct_child_name(spec.source_name)?;
        if !source_names.insert(key) {
            return Err(candidate_error(
                "战役入口候选清单不能把同一个文件重复映射到多个 kind 或 locale",
            ));
        }
    }

    let transaction = prepare_working_copy(imports_root, operation_id)?;
    let mut contracts = Vec::with_capacity(specs.len());
    for spec in specs {
        let source_path = source_root.join(spec.source_name);
        let source = read_battle_entry_candidate_file(&source_path)
            .map_err(|error| error.field(candidate_field(spec.kind, spec.locale)))?;
        if source.canonical_path.parent() != Some(source_root) {
            return Err(candidate_error(
                "战役入口候选必须是清单目录中的直接普通文件",
            ));
        }
        let extension = normalized_extension(&source)?;
        let relative_path = format!("{}.{}", spec.target_stem, extension);
        write_atomic(
            &transaction.staging_root().join(&relative_path),
            &source.bytes,
        )?;
        contracts.push(candidate_contract(spec, relative_path, &source));
    }
    verify_candidate_files(transaction.staging_root(), &contracts)?;
    Ok(PreparedBattleEntryCandidateImport {
        source_root: source_root.to_path_buf(),
        transaction,
        files: contracts,
    })
}

pub(super) fn verify_imported_candidates(
    imported: &ImportedBattleEntryCandidates,
) -> Result<Vec<BattleEntryAtlasAdditionCandidate>, CommandError> {
    verify_candidate_files(&imported.working_copy_path, &imported.files)?;
    Ok(imported
        .files
        .iter()
        .map(|file| BattleEntryAtlasAdditionCandidate {
            kind: file.kind,
            locale: file.locale,
            source_path: imported.working_copy_path.join(&file.relative_path),
        })
        .collect())
}

fn read_manifest(source_root: &Path) -> Result<CandidateManifest, CommandError> {
    let path = source_root.join(BATTLE_ENTRY_CANDIDATES_MANIFEST);
    let metadata = fs::symlink_metadata(&path).map_err(|error| {
        candidate_error(format!(
            "无法读取 {}：{error}",
            BATTLE_ENTRY_CANDIDATES_MANIFEST
        ))
        .field("artifactPath")
    })?;
    if entry_is_link_like(&metadata) || !metadata.is_file() {
        return Err(candidate_error(format!(
            "{} 必须是非符号链接普通文件",
            BATTLE_ENTRY_CANDIDATES_MANIFEST
        )));
    }
    if metadata.len() == 0 || metadata.len() > MAX_MANIFEST_BYTES {
        return Err(candidate_error(format!(
            "{} 必须非空且不超过 64 KiB",
            BATTLE_ENTRY_CANDIDATES_MANIFEST
        )));
    }
    let bytes = fs::read(&path).map_err(|error| {
        candidate_error(format!(
            "无法读取 {}：{error}",
            BATTLE_ENTRY_CANDIDATES_MANIFEST
        ))
    })?;
    let manifest = serde_json::from_slice::<CandidateManifest>(&bytes).map_err(|error| {
        candidate_error(format!(
            "{} 不是严格 JSON 清单：{error}",
            BATTLE_ENTRY_CANDIDATES_MANIFEST
        ))
    })?;
    if manifest.format != BATTLE_ENTRY_CANDIDATES_FORMAT {
        return Err(candidate_error(format!(
            "候选清单 format 必须是 {}",
            BATTLE_ENTRY_CANDIDATES_FORMAT
        ))
        .field("format"));
    }
    Ok(manifest)
}

fn candidate_specs(manifest: &CandidateManifest) -> [CandidateSpec<'_>; 7] {
    [
        CandidateSpec {
            kind: BattleEntryAtlasKind::Button,
            locale: None,
            source_name: &manifest.button,
            target_stem: "button",
        },
        CandidateSpec {
            kind: BattleEntryAtlasKind::Title,
            locale: Some(BattleEntryTitleLocale::ZhCn),
            source_name: &manifest.titles.zh_cn,
            target_stem: "title-zh-cn",
        },
        CandidateSpec {
            kind: BattleEntryAtlasKind::Title,
            locale: Some(BattleEntryTitleLocale::Default),
            source_name: &manifest.titles.default,
            target_stem: "title-default",
        },
        CandidateSpec {
            kind: BattleEntryAtlasKind::Title,
            locale: Some(BattleEntryTitleLocale::ZhTw),
            source_name: &manifest.titles.zh_tw,
            target_stem: "title-zh-tw",
        },
        CandidateSpec {
            kind: BattleEntryAtlasKind::Title,
            locale: Some(BattleEntryTitleLocale::Ja),
            source_name: &manifest.titles.ja,
            target_stem: "title-ja",
        },
        CandidateSpec {
            kind: BattleEntryAtlasKind::Title,
            locale: Some(BattleEntryTitleLocale::Ko),
            source_name: &manifest.titles.ko,
            target_stem: "title-ko",
        },
        CandidateSpec {
            kind: BattleEntryAtlasKind::Title,
            locale: Some(BattleEntryTitleLocale::Ru),
            source_name: &manifest.titles.ru,
            target_stem: "title-ru",
        },
    ]
}

fn candidate_contract(
    spec: CandidateSpec<'_>,
    relative_path: String,
    source: &BattleEntryCandidateFile,
) -> CandidateFileContract {
    CandidateFileContract {
        kind: spec.kind,
        locale: spec.locale,
        relative_path,
        byte_length: source.bytes.len() as u64,
        sha256: source.sha256.clone(),
        format: source.format.clone(),
        width: source.width,
        height: source.height,
    }
}

fn verify_candidate_files(
    root: &Path,
    contracts: &[CandidateFileContract],
) -> Result<(), CommandError> {
    for contract in contracts {
        let actual = read_battle_entry_candidate_file(&root.join(&contract.relative_path))?;
        if actual.bytes.len() as u64 != contract.byte_length
            || actual.sha256 != contract.sha256
            || actual.format != contract.format
            || actual.width != contract.width
            || actual.height != contract.height
        {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                format!(
                    "战役入口候选 {} 与冻结的长度、SHA-256、格式或尺寸不一致",
                    contract.relative_path
                ),
                false,
            ));
        }
    }
    Ok(())
}

fn validate_direct_child_name(value: &str) -> Result<String, CommandError> {
    if value.is_empty() || value != value.trim() || value.contains('\0') {
        return Err(candidate_error(
            "战役入口候选文件名不能为空、包含首尾空白或 NUL",
        ));
    }
    let mut components = Path::new(value).components();
    let Some(Component::Normal(name)) = components.next() else {
        return Err(candidate_error(
            "战役入口候选必须使用清单目录中的直接相对文件名",
        ));
    };
    if components.next().is_some() {
        return Err(candidate_error(
            "战役入口候选必须使用清单目录中的直接相对文件名",
        ));
    }
    let name = name
        .to_str()
        .ok_or_else(|| candidate_error("战役入口候选文件名必须是 UTF-8"))?;
    Ok(name.to_lowercase())
}

fn normalized_extension(source: &BattleEntryCandidateFile) -> Result<&'static str, CommandError> {
    match source.format.as_str() {
        "png" => Ok("png"),
        "webp" => Ok("webp"),
        "jpeg" => Ok("jpg"),
        _ => Err(candidate_error("战役入口候选使用了未注册图片格式")),
    }
}

fn candidate_field(
    kind: BattleEntryAtlasKind,
    locale: Option<BattleEntryTitleLocale>,
) -> &'static str {
    match (kind, locale) {
        (BattleEntryAtlasKind::Button, None) => "button",
        (BattleEntryAtlasKind::Title, Some(BattleEntryTitleLocale::ZhCn)) => "titles.zhCn",
        (BattleEntryAtlasKind::Title, Some(BattleEntryTitleLocale::Default)) => "titles.default",
        (BattleEntryAtlasKind::Title, Some(BattleEntryTitleLocale::ZhTw)) => "titles.zhTw",
        (BattleEntryAtlasKind::Title, Some(BattleEntryTitleLocale::Ja)) => "titles.ja",
        (BattleEntryAtlasKind::Title, Some(BattleEntryTitleLocale::Ko)) => "titles.ko",
        (BattleEntryAtlasKind::Title, Some(BattleEntryTitleLocale::Ru)) => "titles.ru",
        _ => "candidates",
    }
}

#[cfg(unix)]
fn entry_is_link_like(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

#[cfg(windows)]
fn entry_is_link_like(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;

    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    metadata.file_type().is_symlink()
        || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

fn candidate_error(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_BATTLE_ENTRY_CANDIDATES", message, false)
}
