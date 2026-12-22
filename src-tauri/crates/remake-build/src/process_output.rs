use super::*;

pub(super) fn configure_gradle_output(command: &mut Command) {
    
    
    let mut options = command.get_envs().find_map(|(key, value)|
        (key == "GRADLE_OPTS").then(|| value.map(std::ffi::OsStr::to_os_string)))
        .unwrap_or_else(|| env::var_os("GRADLE_OPTS")).unwrap_or_default();
    options.push(" -Dfile.encoding=UTF-8 -Dsun.stdout.encoding=UTF-8 -Dsun.stderr.encoding=UTF-8");
    command.env("GRADLE_OPTS", options);
}

pub(super) fn spawn_output_reader<R: Read + Send + 'static>(
    stream: R,
    is_stderr: bool,
    sender: Sender<ProcessLine>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut reader = stream;
        let mut bytes = Vec::new();
        let mut buffer = [0u8; 8192];
        let mut truncated = false;
        let send = |bytes: &[u8], truncated: bool| {
            sanitize_process_line(bytes, truncated).is_none_or(|message|
                sender.send(ProcessLine { is_stderr, message }).is_ok())
        };
        loop {
            match reader.read(&mut buffer) {
                Ok(0) => { send(&bytes, truncated); break; }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => {
                    let _ = sender.send(ProcessLine { is_stderr: true, message: format!("构建输出读取失败：{error}") });
                    break;
                }
                Ok(count) => {
                    for byte in &buffer[..count] {
                        if matches!(byte, b'\n' | b'\r') {
                            if !send(&bytes, truncated) { return; }
                            bytes.clear();
                            truncated = false;
                        } else if bytes.len() < 64 * 1024 {
                            bytes.push(*byte);
                        } else {
                            truncated = true;
                        }
                    }
                }
            }
        }
    })
}

#[derive(Debug)]
pub(super) struct ProcessLine {
    pub(super) is_stderr: bool,
    pub(super) message: String,
}

#[derive(Default)]
pub(super) struct BuildDiagnostics {
    pub(super) lines: VecDeque<String>,
    in_failure_section: bool,
    cmake_detail_lines: u8,
}

impl BuildDiagnostics {
    fn capture(&mut self, message: &str) {
        if message.starts_with("* ") {
            self.in_failure_section = message.starts_with("* What went wrong:");
        }
        let normalized = message.to_ascii_lowercase();
        let specific_error = normalized.contains("error:")
            || normalized.contains("undefined reference")
            || normalized.contains("non-ascii")
            || normalized.contains("no cached version of")
            || normalized.contains("no cached resource")
            || normalized.contains("sockettimeoutexception")
            || normalized.contains("read timed out")
            || normalized.contains("connect timed out")
            || normalized.contains("unknownhostexception")
            || normalized.contains("sslhandshakeexception")
            || normalized.contains("pkix")
            || normalized.starts_with("downloading http")
            || normalized.contains("could not get")
            || normalized.contains("could not head");
        let cmake_error = normalized.contains("cmake error");
        
        let cmake_detail = !cmake_error && self.cmake_detail_lines > 0;
        self.cmake_detail_lines = if cmake_error { 4 } else { self.cmake_detail_lines.saturating_sub(1) };
        let root_cause = normalized.starts_with("caused by:") || specific_error || cmake_error || cmake_detail;
        
        if (self.in_failure_section || root_cause || normalized.contains("cannot find symbol"))
            && !self.lines.iter().any(|line| line == message)
        {
            if self.lines.len() == 64 {
                if !root_cause { return; }
                self.lines.pop_front();
            }
            self.lines.push_back(message.to_owned());
        }
    }
}

fn sanitize_process_line(bytes: &[u8], truncated: bool) -> Option<String> {
    let decoded = decode_process_line(bytes, truncated);
    let message = decoded
        .trim()
        .chars()
        .filter(|character| !character.is_control() || *character == '\t')
        .take(16 * 1024)
        .collect::<String>();
    (!message.is_empty()).then_some(message)
}

fn decode_process_line(bytes: &[u8], truncated: bool) -> std::borrow::Cow<'_, str> {
    match std::str::from_utf8(bytes) {
        Ok(text) => return text.into(),
        Err(error) if truncated && error.error_len().is_none() => {
            return std::str::from_utf8(&bytes[..error.valid_up_to()]).unwrap().into();
        }
        _ => {}
    }
    #[cfg(windows)]
    if let Some(text) = decode_windows_line(bytes, unsafe { windows_sys::Win32::Globalization::GetACP() }, truncated) {
        return text.into();
    }
    String::from_utf8_lossy(bytes)
}

#[cfg(windows)]
fn decode_windows_line(bytes: &[u8], code_page: u32, truncated: bool) -> Option<String> {
    use windows_sys::Win32::Globalization::{MultiByteToWideChar, MB_ERR_INVALID_CHARS};
    let mut length = i32::try_from(bytes.len()).ok()?;
    let mut count = unsafe { MultiByteToWideChar(code_page, MB_ERR_INVALID_CHARS, bytes.as_ptr(), length, std::ptr::null_mut(), 0) };
    
    
    if count == 0 && truncated {
        for removed in 1..=3.min(length - 1) {
            let prefix = length - removed;
            count = unsafe { MultiByteToWideChar(code_page, MB_ERR_INVALID_CHARS, bytes.as_ptr(), prefix, std::ptr::null_mut(), 0) };
            if count > 0 { length = prefix; break; }
        }
    }
    if count == 0 { return None; }
    let mut output = vec![0u16; count as usize];
    if unsafe { MultiByteToWideChar(code_page, MB_ERR_INVALID_CHARS, bytes.as_ptr(), length, output.as_mut_ptr(), count) } != count { return None; }
    String::from_utf16(&output).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_progress_survives_byte_boundaries_carriage_returns_and_truncation() {
        struct OneByte(io::Cursor<Vec<u8>>);
        impl Read for OneByte {
            fn read(&mut self, output: &mut [u8]) -> io::Result<usize> { self.0.read(&mut output[..1]) }
        }
        let first = "无损压缩与资源核对：768/6757";
        let long = "中".repeat(30_000);
        let input = format!("{first}\r中文路径 C:/工程/地图.webp\r\n{long}\n构建完成");
        let (sender, receiver) = mpsc::channel();
        spawn_output_reader(OneByte(io::Cursor::new(input.into_bytes())), false, sender).join().unwrap();
        let lines = receiver.into_iter().map(|line| line.message).collect::<Vec<_>>();
        assert_eq!(lines, [first.to_owned(), "中文路径 C:/工程/地图.webp".into(), "中".repeat(16 * 1024), "构建完成".into()]);
    }

    #[cfg(windows)]
    #[test]
    fn legacy_windows_gbk_output_remains_readable() {
        assert_eq!(decode_windows_line(&[0xb9, 0xb9, 0xbd, 0xa8, 0xcd, 0xea, 0xb3, 0xc9], 936, false).as_deref(), Some("构建完成"));
        assert_eq!(decode_windows_line(&[0xb9, 0xb9, 0xbd, 0xa8, 0xcd], 936, true).as_deref(), Some("构建"));
        assert!(decode_windows_line(&[0xb9, 0xb9, 0xbd, 0xa8, 0xcd], 936, false).is_none());
        assert_eq!(sanitize_process_line("构建完成 ✓".as_bytes(), false).as_deref(), Some("构建完成 ✓"));
    }

    #[test]
    fn gradle_output_options_preserve_custom_launcher_options() {
        let mut command = Command::new("java");
        command.env("JAVA_OPTS", "-Dfile.encoding=GBK");
        command.env("GRADLE_OPTS", "-Xmx512m -Dcustom.option=value");
        configure_gradle_output(&mut command);
        let options = command.get_envs().find(|(key, _)| *key == "GRADLE_OPTS").unwrap().1.unwrap().to_string_lossy();
        assert!(options.starts_with("-Xmx512m -Dcustom.option=value "));
        assert!(options.ends_with("-Dsun.stderr.encoding=UTF-8"));
        assert_eq!(command.get_envs().find(|(key, _)| *key == "JAVA_OPTS").unwrap().1.unwrap(), "-Dfile.encoding=GBK");
    }
}

pub(super) fn drain_process_lines(
    receiver: &Receiver<ProcessLine>,
    log_tail: &mut VecDeque<String>,
    pending_message: &mut Option<String>,
    diagnostics: &mut BuildDiagnostics,
    build_log: &mut build_log::BuildLog,
) -> usize {
    let mut drained = 0;
    
    for line in receiver.try_iter().take(1024) {
        drained += 1;
        diagnostics.capture(&line.message);
        let log_line = if line.is_stderr {
            format!("stderr: {}", line.message)
        } else {
            line.message.clone()
        };
        if log_tail.len() == MAX_LOG_TAIL_LINES {
            log_tail.pop_front();
        }
        build_log.line(&log_line);
        log_tail.push_back(log_line);
        *pending_message = Some(line.message.chars().take(MAX_PROGRESS_MESSAGE_CHARS).collect());
    }
    drained
}

pub(super) fn join_output_reader(handle: Option<thread::JoinHandle<()>>) {
    if let Some(handle) = handle {
        let _ = handle.join();
    }
}

pub(super) fn ensure_success(status: ExitStatus, log_tail: &VecDeque<String>, diagnostics: &BuildDiagnostics) -> Result<(), CommandError> {
    if status.success() {
        return Ok(());
    }
    let summary = primary_build_failure(&diagnostics.lines).or_else(|| primary_build_failure(log_tail));
    let mut error = CommandError::new(
        "BUILD_FAILED",
        match status.code() {
            Some(code) => summary.map_or_else(
                || format!("Gradle 构建失败，退出码 {code}"),
                |line| format!("Gradle 构建失败，退出码 {code}：{line}"),
            ),
            None => "Gradle 构建被外部信号终止".into(),
        },
        false,
    );
    error.details = Some(json!({
        "exitCode": status.code(),
        "diagnostics": diagnostics.lines,
        "logTail": log_tail.iter().cloned().collect::<Vec<_>>()
    }));
    Err(error)
}

fn primary_build_failure(log_tail: &VecDeque<String>) -> Option<&str> {
    const SPECIFIC_MARKERS: [&str; 17] = [
        "sockettimeoutexception",
        "read timed out",
        "connect timed out",
        "unknownhostexception",
        "sslhandshakeexception",
        "pkix",
        "no cached resource",
        "connection refused",
        "non-ascii",
        "sdk location not found",
        "java_home is set to an invalid directory",
        "no cached version of",
        "undefined reference",
        "cannot find symbol",
        "no matching function",
        "could not resolve",
        "execution failed for task",
    ];
    for marker in SPECIFIC_MARKERS {
        if let Some(line) = log_tail
            .iter()
            .rev()
            .find(|line| line.to_ascii_lowercase().contains(marker))
        {
            return Some(line);
        }
    }
    log_tail.iter().rev().find_map(|line| {
        let normalized = line.to_ascii_lowercase();
        (normalized.contains("error:")
            && !normalized.contains("linker command failed"))
            .then_some(line.as_str())
    }).or_else(|| {
        let start = log_tail.iter().position(|line| line.contains("* What went wrong:"))?;
        log_tail.iter().skip(start + 1)
            .find(|line| !line.trim_start_matches("stderr: ").trim().is_empty())
            .map(String::as_str)
    })
}


pub(super) fn operation_canceled() -> CommandError {
    CommandError::new("OPERATION_CANCELED", "构建操作已取消", false)
}

#[cfg(windows)]
pub(super) fn configure_hidden_process(command: &mut Command) {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub(super) fn configure_hidden_process(_command: &mut Command) {}

#[cfg(windows)]
pub(super) fn terminate_process_tree(child: &mut Child) {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut taskkill = Command::new("taskkill.exe");
    taskkill
        .args(["/PID", &child.id().to_string(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    let _ = taskkill.status();
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(not(windows))]
pub(super) fn terminate_process_tree(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}
