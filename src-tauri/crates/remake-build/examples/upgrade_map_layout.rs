use std::path::Path;

fn main() {
    let roots: Vec<_> = std::env::args_os().skip(1).collect();
    if roots.is_empty() { eprintln!("Usage: upgrade_map_layout PROJECT_ROOT ..."); std::process::exit(2); }
    for root in roots {
        match remake_build::prepare_map_layout_compatibility(Path::new(&root)) {
            Ok(messages) => println!("{}", serde_json::json!({"root": root.to_string_lossy(), "messages": messages})),
            Err(error) => { eprintln!("{}: {}", error.code, error.message); std::process::exit(1); }
        }
    }
}
