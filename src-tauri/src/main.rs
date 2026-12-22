#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Some(code) = remake_build::run_asset_optimizer_cli() {
        std::process::exit(code);
    }
    conquering_editor_lib::run();
}
