#[path = "../image_preview/mod.rs"]
mod image_preview;

fn main() {
    if let Err(error) = image_preview::run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
