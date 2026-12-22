use std::{fs, io::Read, path::{Path, PathBuf}, process::{Child, Command, Stdio}, time::{Duration, Instant}};

use adapters::{inspect_preview_audio, MAX_BATTLE_MUSIC_BYTES};
use domain::CommandError;

use super::error;

const INPUT_FORMATS: &str = "wav,mp3,flac,ogg,mov,aac,asf,aiff,amr,ape,wv,tta,caf,ac3,au";

struct Converter(Child);
impl Drop for Converter {
    fn drop(&mut self) {
        
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn executable() -> Result<PathBuf, CommandError> {
    let application = std::env::current_exe().map_err(|cause| error(cause.to_string()))?;
    let installed = application.parent().ok_or_else(|| error("无法定位音频转换组件"))?
        .join("audio-tools").join("ffmpeg.exe");
    if installed.is_file() { return Ok(installed); }
    #[cfg(debug_assertions)]
    {
        let development = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/audio-tools/ffmpeg.exe");
        if development.is_file() { return Ok(development); }
    }
    Err(error("音频转换组件缺失，请重新安装当前版本编辑器；原音效未改动。"))
}


pub(super) fn prepare(bytes: &[u8], target_name: &str) -> Result<Vec<u8>, CommandError> {
    let extension = Path::new(target_name).extension().and_then(|value| value.to_str())
        .unwrap_or("").to_ascii_lowercase();
    let (mime, codec) = match extension.as_str() {
        "wav" => ("audio/wav", "pcm_s16le"),
        "mp3" => ("audio/mpeg", "libmp3lame"),
        "flac" => ("audio/flac", "flac"),
        _ => return Err(error("不支持的目标音效格式")),
    };
    if bytes.is_empty() || bytes.len() as u64 > MAX_BATTLE_MUSIC_BYTES {
        return Err(error("音频为空或超过 40 MiB 导入上限；原音效未改动。"));
    }
    if let Ok(inspection) = inspect_preview_audio(bytes, target_name) {
        if inspection.mime_type == mime { return Ok(bytes.to_vec()); }
    }

    let scratch = tempfile::Builder::new().prefix("conquering-audio-").tempdir()
        .map_err(|cause| error(format!("无法准备音频转换：{cause}")))?;
    let input = scratch.path().join("source.audio");
    let output = scratch.path().join(format!("converted.{extension}"));
    let diagnostics = scratch.path().join("conversion.log");
    fs::write(&input, bytes).map_err(|cause| error(cause.to_string()))?;
    let mut command = Command::new(executable()?);
    command.args(["-nostdin", "-hide_banner", "-loglevel", "error", "-xerror", "-n",
        "-protocol_whitelist", "file", "-format_whitelist", INPUT_FORMATS, "-err_detect", "explode", "-threads", "1", "-i"])
        .arg(&input)
        .args(["-map", "0:a:0", "-vn", "-sn", "-dn", "-map_metadata", "-1",
            "-map_chapters", "-1", "-threads", "1", "-ac", "2", "-ar", "44100", "-c:a", codec]);
    if extension == "mp3" { command.args(["-b:a", "192k", "-write_xing", "0", "-id3v2_version", "0"]); }
    if extension == "flac" { command.args(["-sample_fmt", "s16"]); }
    command.args(["-f", &extension]).arg(&output)
        .stdin(Stdio::null()).stdout(Stdio::null())
        .stderr(fs::File::create(&diagnostics).map_err(|cause| error(cause.to_string()))?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut process = Converter(command.spawn().map_err(|cause| error(format!("无法启动音频转换：{cause}")))?);
    let started = Instant::now();
    let status = loop {
        if let Some(status) = process.0.try_wait().map_err(|cause| error(cause.to_string()))? { break status; }
        if started.elapsed() > Duration::from_secs(120) {
            return Err(error("音频转换超时，原音效未改动。请换用较短的音频后重试。"));
        }
        if output.try_exists().map_err(|cause| error(cause.to_string()))?
            && fs::metadata(&output).map_err(|cause| error(cause.to_string()))?.len() > MAX_BATTLE_MUSIC_BYTES {
            return Err(error("转换后的音效超过 40 MiB，原音效未改动。请缩短音频后重试。"));
        }
        if fs::metadata(&diagnostics).map_err(|cause| error(cause.to_string()))?.len() > 64 * 1024 {
            return Err(error("音频解码出现过多错误，原音效未改动。请检查源文件。"));
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    if !status.success() {
        let mut details = Vec::new();
        fs::File::open(&diagnostics).map_err(|cause| error(cause.to_string()))?
            .take(4096).read_to_end(&mut details).map_err(|cause| error(cause.to_string()))?;
        return Err(error("无法转换此音频，原音效未改动。文件可能损坏、受保护或编码不受支持，请换用其他音频文件。")
            .details(serde_json::json!({ "converter": String::from_utf8_lossy(&details), "exitCode": status.code() })));
    }
    let mut converted = Vec::new();
    fs::File::open(&output).map_err(|cause| error(cause.to_string()))?
        .take(MAX_BATTLE_MUSIC_BYTES + 1).read_to_end(&mut converted).map_err(|cause| error(cause.to_string()))?;
    if converted.len() as u64 > MAX_BATTLE_MUSIC_BYTES {
        return Err(error("转换后的音效超过 40 MiB，原音效未改动。请缩短音频后重试。"));
    }
    if inspect_preview_audio(&converted, target_name)?.mime_type != mime {
        return Err(error("音频转换结果格式校验失败，原音效未改动。"));
    }
    Ok(converted)
}
