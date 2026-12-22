use domain::CommandError;
use std::{collections::BTreeMap, io::Cursor, sync::{Mutex, OnceLock}};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioInspection {
    pub mime_type: &'static str,
    pub frame_count: u64,
    pub duration_ms: u64,
}

pub fn inspect_preview_audio(bytes: &[u8], label: &str) -> Result<AudioInspection, CommandError> {
    if bytes.starts_with(b"RIFF") {
        let wav = crate::asset_library::inspect_wav(bytes, label)?;
        return Ok(AudioInspection {
            mime_type: "audio/wav",
            frame_count: (wav.data_length / wav.block_align) as u64,
            duration_ms: wav.duration_ms,
        });
    }
    inspect_audio(bytes, label)
}

pub fn inspect_audio(bytes: &[u8], label: &str) -> Result<AudioInspection, CommandError> {
    if !bytes.starts_with(b"fLaC") {
        let mp3 = inspect_mp3(bytes, label)?;
        return Ok(AudioInspection { mime_type: "audio/mpeg", frame_count: mp3.frame_count, duration_ms: mp3.duration_ms });
    }
    static CACHE: OnceLock<Mutex<BTreeMap<[u8; 32], AudioInspection>>> = OnceLock::new();
    let key: [u8; 32] = Sha256::digest(bytes).into();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(cached) = cache.lock().map_err(|_| invalid("音频校验缓存锁失效"))?.get(&key) {
        return Ok(*cached);
    }
    let failure = |error: String| CommandError::new("INVALID_FLAC", format!("FLAC 音频 {label} 无法完整解码：{error}"), false);
    
    
    const LEGACY_PLAYER_TAG: &[u8] = b"\xf0\x00\xff\x0f\x44\x44\x40\x48\x46\x3c\x36\x0e\x55\xff\xf0";
    let stream = bytes.strip_suffix(LEGACY_PLAYER_TAG).unwrap_or(bytes);
    let mut reader = claxon::FlacReader::new(Cursor::new(stream)).map_err(|error| failure(error.to_string()))?;
    let info = reader.streaminfo();
    if info.sample_rate == 0 || info.channels == 0 { return Err(failure("采样率或声道数为零".into())); }
    let mut samples = 0u64;
    for sample in reader.samples() {
        sample.map_err(|error| failure(error.to_string()))?;
        samples += 1;
    }
    let frames = samples / u64::from(info.channels);
    if frames == 0 || !samples.is_multiple_of(u64::from(info.channels)) || info.samples.is_some_and(|expected| expected != frames) {
        return Err(failure("采样帧数量与 STREAMINFO 不一致".into()));
    }
    let inspection = AudioInspection { mime_type: "audio/flac", frame_count: frames,
        duration_ms: (frames * 1000).div_ceil(u64::from(info.sample_rate)) };
    let mut cache = cache.lock().map_err(|_| invalid("音频校验缓存锁失效"))?;
    if cache.len() >= 32 { cache.clear(); }
    cache.insert(key, inspection);
    Ok(inspection)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mp3FrameInspection {
    pub offset: usize,
    pub byte_length: usize,
    pub sample_rate: u32,
    pub samples_per_frame: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp3Inspection {
    pub frame_count: u64,
    pub duration_ms: u64,
    pub id3v2_length: usize,
    pub audio_end: usize,
    pub frames: Vec<Mp3FrameInspection>,
}

pub fn inspect_mp3(bytes: &[u8], label: &str) -> Result<Mp3Inspection, CommandError> {
    let mut offset = 0usize;
    if bytes.starts_with(b"ID3") {
        if bytes.len() < 10 || bytes[6..10].iter().any(|byte| byte & 0x80 != 0) {
            return Err(invalid(format!("MP3 ID3v2 头无效：{label}")));
        }
        let tag_size = bytes[6..10]
            .iter()
            .fold(0usize, |size, byte| (size << 7) | usize::from(*byte));
        offset = 10usize
            .checked_add(tag_size)
            .and_then(|value| value.checked_add(usize::from(bytes[5] & 0x10 != 0) * 10))
            .ok_or_else(|| invalid("MP3 ID3v2 长度溢出"))?;
        if offset > bytes.len() {
            return Err(invalid(format!("MP3 ID3v2 内容被截断：{label}")));
        }
    }
    let id3v2_length = offset;
    let mut frames = Vec::new();
    let mut duration_micros = 0u128;
    let mut audio_end = offset;
    while offset < bytes.len() {
        if bytes.len() - offset == 128 && &bytes[offset..offset + 3] == b"TAG" {
            audio_end = offset;
            offset = bytes.len();
            break;
        }
        if bytes.len() - offset < 4 {
            return Err(invalid(format!("MP3 帧头被截断：{label}")));
        }
        let header = u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap());
        let (frame_length, sample_rate, samples_per_frame) = mp3_frame_parameters(header)
            .ok_or_else(|| invalid(format!("MP3 帧头参数无效：{label}")))?;
        let frame_offset = offset;
        offset = offset
            .checked_add(frame_length)
            .ok_or_else(|| invalid("MP3 帧长度溢出"))?;
        if offset > bytes.len() {
            return Err(invalid(format!("MP3 帧内容被截断：{label}")));
        }
        audio_end = offset;
        duration_micros = duration_micros
            .checked_add(
                u128::from(samples_per_frame)
                    .checked_mul(1_000_000)
                    .ok_or_else(|| invalid("MP3 时长溢出"))?
                    / u128::from(sample_rate),
            )
            .ok_or_else(|| invalid("MP3 时长溢出"))?;
        frames.push(Mp3FrameInspection {
            offset: frame_offset,
            byte_length: frame_length,
            sample_rate,
            samples_per_frame,
        });
    }
    if offset != bytes.len() || frames.is_empty() {
        return Err(invalid(format!("MP3 不含完整音频帧：{label}")));
    }
    let frame_count = u64::try_from(frames.len()).map_err(|_| invalid("MP3 帧数量溢出"))?;
    let duration_ms = u64::try_from(duration_micros.div_ceil(1_000))
        .map_err(|_| invalid("MP3 时长溢出"))?;
    Ok(Mp3Inspection {
        frame_count,
        duration_ms,
        id3v2_length,
        audio_end,
        frames,
    })
}

fn mp3_frame_parameters(header: u32) -> Option<(usize, u32, u16)> {
    if header & 0xffe0_0000 != 0xffe0_0000 {
        return None;
    }
    let version = (header >> 19) & 0x03;
    let layer = (header >> 17) & 0x03;
    let bitrate_index = ((header >> 12) & 0x0f) as usize;
    let sample_index = ((header >> 10) & 0x03) as usize;
    if version == 1 || layer == 0 || bitrate_index == 0 || bitrate_index == 15 || sample_index == 3
    {
        return None;
    }
    const MPEG1_LAYER1: [u32; 14] = [
        32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448,
    ];
    const MPEG1_LAYER2: [u32; 14] = [
        32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384,
    ];
    const MPEG1_LAYER3: [u32; 14] = [
        32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ];
    const MPEG2_LAYER1: [u32; 14] = [
        32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256,
    ];
    const MPEG2_LAYER23: [u32; 14] = [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
    let bitrate = if version == 3 {
        match layer {
            3 => MPEG1_LAYER1[bitrate_index - 1],
            2 => MPEG1_LAYER2[bitrate_index - 1],
            1 => MPEG1_LAYER3[bitrate_index - 1],
            _ => return None,
        }
    } else if layer == 3 {
        MPEG2_LAYER1[bitrate_index - 1]
    } else {
        MPEG2_LAYER23[bitrate_index - 1]
    } * 1_000;
    let base_sample_rate = [44_100u32, 48_000, 32_000][sample_index];
    let sample_rate = match version {
        3 => base_sample_rate,
        2 => base_sample_rate / 2,
        0 => base_sample_rate / 4,
        _ => return None,
    };
    let padding = (header >> 9) & 1;
    let length = if layer == 3 {
        ((12 * bitrate / sample_rate) + padding) * 4
    } else if layer == 1 && version != 3 {
        (72 * bitrate / sample_rate) + padding
    } else {
        (144 * bitrate / sample_rate) + padding
    };
    let samples_per_frame = match layer {
        3 => 384,
        2 => 1_152,
        1 if version == 3 => 1_152,
        1 => 576,
        _ => return None,
    };
    usize::try_from(length)
        .ok()
        .filter(|length| *length >= 4)
        .map(|length| (length, sample_rate, samples_per_frame))
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_MP3", message, false)
}
