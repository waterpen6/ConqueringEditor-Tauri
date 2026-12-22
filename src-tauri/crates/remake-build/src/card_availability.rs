use std::{fs, io::Write, path::Path};

use domain::CommandError;

use super::environment::canonical_project_file;

pub(super) const RUNTIME_SOURCE: &str = include_str!("card_availability.cpp");
const MARKER: &str = "// conquering-editor-card-availability/v1";
const SOURCE_PATH: &str = "app/src/main/cpp/code/GUICardRelated.cpp";
const INCLUDE: &str = "#include \"easytech.h\"";
const LOAD: &str = "static std::vector<CARD_ID> BuildVisibleCardIds(int tab, CCountry *country) {";
const LOOKUP: &str = "static void AppendVisibleCardId(std::vector<CARD_ID> &cards, CARD_ID cardId, int tab, CCountry *country) {";
const LOAD_RULES: &str = "    LoadEditorCardAvailability();";
const FILTER: &str = "    if (IsEditorCardDisabled(static_cast<int>(cardId), country != nullptr ? country->name : \"others\")) return;";



pub(super) fn prepare(root: &Path, assets: &Path) -> Result<(), CommandError> {
    if !has_rules(assets)? {
        return Ok(());
    }
    let source_path = canonical_project_file(root, SOURCE_PATH, "卡片列表运行时代码")?;
    let original = fs::read_to_string(&source_path).map_err(io_error)?;
    let source = original.replace("\r\n", "\n");
    if source.contains(MARKER) {
        if source.contains(RUNTIME_SOURCE.trim_end())
            && source.contains(&format!("{LOAD}\n{LOAD_RULES}"))
            && source.contains(&format!("{LOOKUP}\n{FILTER}"))
        {
            return Ok(());
        }
        return Err(unsupported());
    }
    for anchor in [INCLUDE, LOAD, LOOKUP] {
        if source.matches(anchor).count() != 1 {
            return Err(unsupported());
        }
    }
    if !source.contains("if (card == nullptr || card->type != tab)") {
        return Err(unsupported());
    }
    let updated = source
        .replacen(INCLUDE, &format!("{INCLUDE}\n\n{RUNTIME_SOURCE}"), 1)
        .replacen(LOAD, &format!("{LOAD}\n{LOAD_RULES}"), 1)
        .replacen(LOOKUP, &format!("{LOOKUP}\n{FILTER}"), 1);
    let updated = if original.contains("\r\n") { updated.replace('\n', "\r\n") } else { updated };
    let mut temporary = tempfile::NamedTempFile::new_in(source_path.parent().expect("已验证工程文件"))
        .map_err(io_error)?;
    temporary.write_all(updated.as_bytes()).map_err(io_error)?;
    temporary.as_file().sync_all().map_err(io_error)?;
    if fs::read_to_string(&source_path).map_err(io_error)? != original {
        return Err(CommandError::new("CARD_RUNTIME_SOURCE_CHANGED", "卡片运行时代码在准备期间发生变化，请重新构建", true));
    }
    temporary.persist(&source_path).map_err(|error| io_error(error.error))?;
    Ok(())
}

fn has_rules(assets: &Path) -> Result<bool, CommandError> {
    let path = assets.join("carddef.xml");
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(io_error(error)),
    };
    let mut reader = quick_xml::Reader::from_reader(bytes.as_slice());
    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Start(node) | quick_xml::events::Event::Empty(node))
                if node.name().as_ref() == b"card" => {
                for attribute in node.attributes() {
                    let attribute = attribute.map_err(|_| unsupported())?;
                    if matches!(attribute.key.as_ref(), b"editorDisabled" | b"editorDisabledCountries") {
                        return Ok(true);
                    }
                }
            }
            Ok(quick_xml::events::Event::Eof) => return Ok(false),
            Err(_) => return Err(unsupported()),
            _ => {}
        }
    }
}

fn unsupported() -> CommandError {
    CommandError::new("CARD_AVAILABILITY_RUNTIME_UNSUPPORTED", "当前游戏模板的卡片读取或列表实现不兼容禁用规则，请更新游戏模板后重新构建", false)
}

fn io_error(error: std::io::Error) -> CommandError {
    CommandError::new("CARD_AVAILABILITY_RUNTIME_IO", format!("无法准备卡片禁用运行时：{error}"), true)
}
