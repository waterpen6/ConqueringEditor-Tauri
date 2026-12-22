use std::{fs, path::Path};

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 2 { std::process::exit(2); }
    let result = read_request(Path::new(&args[0])).and_then(commands::exchange_game_maps);
    let failed = result.is_err();
    let value = match result {
        Ok(value) => serde_json::json!({"ok": true, "value": value}),
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    };
    let bytes = serde_json::to_vec(&value).expect("serializable map exchange result");
    if fs::write(&args[1], bytes).is_err() { std::process::exit(3); }
    if failed { std::process::exit(1); }
}

fn read_request(path: &Path) -> Result<commands::GameMapExchangeRequest, domain::CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(|e| domain::CommandError::internal(e.to_string()))?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > 65536 {
        return Err(domain::CommandError::new("INVALID_MAP_EXCHANGE", "地图交换请求文件无效", false));
    }
    let bytes = fs::read(path).map_err(|e| domain::CommandError::internal(e.to_string()))?;
    serde_json::from_slice(&bytes).map_err(|e| domain::CommandError::new("INVALID_MAP_EXCHANGE", e.to_string(), false))
}
