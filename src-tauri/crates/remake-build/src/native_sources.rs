use std::{collections::BTreeMap, fs, path::Path};

use domain::CommandError;

const CMAKE_LISTS: &str = "app/src/main/cpp/CMakeLists.txt";
const SOURCE_EXTENSIONS: &[&str] = &[".cpp", ".cc", ".c"];



pub(super) fn verify_listed_sources(root: &Path) -> Result<(), CommandError> {
    let path = root.join(CMAKE_LISTS);
    let Ok(text) = fs::read_to_string(&path) else { return Ok(()); };
    let text = text.lines().map(|line| line.split('#').next().unwrap_or_default()).collect::<Vec<_>>().join("\n");
    let variables = commands(&text, "set").into_iter()
        .filter_map(|tokens| tokens.split_first().map(|(name, values)| (name.to_owned(), values.to_vec())))
        .collect::<BTreeMap<_, _>>();
    let base = path.parent().unwrap_or(root);
    let mut missing = Vec::new();
    for tokens in commands(&text, "add_library") {
        if tokens.iter().any(|token| token == "IMPORTED" || token == "ALIAS" || token == "INTERFACE") { continue; }
        for token in tokens.iter().skip(1) {
            let expanded = token.strip_prefix("${").and_then(|name| name.strip_suffix('}'))
                .map_or_else(|| vec![token.clone()], |name| variables.get(name).cloned().unwrap_or_default());
            for source in expanded {
                if source.contains('$') || !SOURCE_EXTENSIONS.iter().any(|extension| source.ends_with(extension)) { continue; }
                if !base.join(&source).is_file() && !missing.contains(&source) { missing.push(source); }
            }
        }
    }
    if missing.is_empty() { return Ok(()); }
    Err(CommandError::new(
        "NATIVE_SOURCE_MISSING",
        format!(
            "游戏编译清单 {CMAKE_LISTS} 列出的 {} 个源码文件不存在：{}。工程未被修改；请使用新版编辑器重新构建以自动补齐已知运行文件，或用新版模板的逻辑升级补齐后重试",
            missing.len(), missing.join("、"),
        ),
        false,
    ))
}

fn commands(text: &str, name: &str) -> Vec<Vec<String>> {
    let mut result = Vec::new();
    let lower = text.to_ascii_lowercase();
    let mut offset = 0;
    while let Some(found) = lower[offset..].find(name) {
        let start = offset + found;
        offset = start + name.len();
        let boundary = lower[..start].chars().next_back().is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'));
        let rest = lower[offset..].trim_start();
        if !boundary || !rest.starts_with('(') { continue; }
        let open = offset + (lower[offset..].len() - rest.len()) + 1;
        let Some(close) = text[open..].find(')') else { break; };
        result.push(text[open..open + close].split_whitespace().map(|token| token.trim_matches('"').to_owned()).collect());
        offset = open + close;
    }
    result
}
