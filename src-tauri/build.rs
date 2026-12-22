fn main() {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let path = "resources/audio-tools/ffmpeg.exe";
    println!("cargo:rerun-if-changed={path}");
    println!("cargo:rerun-if-changed=resources/audio-tools/FFmpeg-LICENSE.txt");
    println!("cargo:rerun-if-changed=resources/audio-tools/FFmpeg-BUILD.txt");
    let mut file = std::fs::File::open(path).expect("Bundled FFmpeg is required; see resources/audio-tools/NOTICE.txt");
    let mut hash = Sha256::new();
    let mut buffer = [0; 64 * 1024];
    loop {
        let count = file.read(&mut buffer).expect("Cannot read bundled FFmpeg");
        if count == 0 { break; }
        hash.update(&buffer[..count]);
    }
    assert_eq!(format!("{:x}", hash.finalize()), "e80b02014f56ebd58feca69c37e10755811802d00424f46285033e2be0f604d3", "Bundled FFmpeg differs from the pinned audio build");
    tauri_build::build();
}
