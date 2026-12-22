use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use crate::io_util::write_json;
use crate::process_tree::ProcessTree;
use crate::protocol::{
    validate_engine_event_payload, EngineCapabilities, EngineEventEnvelope, EngineLimits,
    EnginePolicies, EngineProjectInput, EngineRunResult, EngineRuntimeOptions,
    EngineSimulationRequest, SimulationEventPayload, SimulationStartRequest, ENGINE_PROTOCOL,
};
use crate::supervisor::{EventSink, JobControl};
use crate::SimulationError;

const MAX_ENGINE_LINE_BYTES: usize = 1024 * 1024;
const MAX_STDERR_BYTES: usize = 1024 * 1024;
const MAX_BUFFERED_EVENTS_PER_RUN: usize = 8;
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
const POLL_INTERVAL: Duration = Duration::from_millis(20);
pub(crate) const REQUIRED_ENGINE_EVENTS: [&str; 9] = [
    "runStarted",
    "roundCompleted",
    "combatResolved",
    "territoryChanged",
    "countryDefeated",
    "historicalEventTriggered",
    "unitLifecycle",
    "runCompleted",
    "heartbeat",
];

enum StdoutMessage {
    Line(Vec<u8>),
    ReadFailed(String),
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn execute_engine_instance(
    control: &Arc<JobControl>,
    sink: &EventSink,
    request: &SimulationStartRequest,
    executable: &Path,
    run_directory: &Path,
    run_id: &str,
    run_index: u32,
    worker_index: u16,
    seed: &str,
) -> Result<(), SimulationError> {
    fs::create_dir_all(run_directory)
        .map_err(|error| SimulationError::io("无法创建单轮推演目录", error))?;
    let engine_request = EngineSimulationRequest {
        protocol: ENGINE_PROTOCOL,
        run_id: run_id.into(),
        seed: seed.into(),
        project: EngineProjectInput {
            project_root: request.project_root.clone(),
            asset_root: request.asset_root.clone(),
        },
        scenario: request.scenario.clone(),
        limits: EngineLimits {
            max_rounds: request.max_rounds,
            wall_clock_timeout_seconds: request.run_timeout_seconds,
            heartbeat_timeout_seconds: request.heartbeat_timeout_seconds,
        },
        policies: EnginePolicies {
            choice_policy: request.choice_policy,
        },
        runtime: EngineRuntimeOptions {
            rendering: false,
            audio: false,
            telemetry: "full",
            flush_each_round: true,
        },
    };
    let request_path = run_directory.join("request.json");
    write_json(&request_path, &engine_request, "无法写入单轮引擎请求")?;

    let mut event_file = File::create(run_directory.join("events.ndjson"))
        .map_err(|error| SimulationError::io("无法创建引擎事件日志", error))?;
    let process_tree = Arc::new(ProcessTree::new()?);
    let mut command = Command::new(executable);
    command
        .arg("simulate")
        .arg("--request")
        .arg(&request_path)
        .arg("--output")
        .arg("ndjson")
        .current_dir(run_directory)
        .env("REMAKE_SIMULATION_HEADLESS", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    configure_background_command(&mut command);
    let mut child = command
        .spawn()
        .map_err(|error| SimulationError::io("无法启动无头推演引擎", error))?;
    if let Err(error) = process_tree.attach(&child) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }
    let stdout = match child.stdout.take() {
        Some(stdout) => stdout,
        None => {
            terminate_child(&process_tree, &mut child);
            let _ = child.wait();
            return Err(SimulationError::new(
                "SIMULATION_PIPE_FAILED",
                "引擎 stdout 未建立",
                false,
            ));
        }
    };
    let stderr = match child.stderr.take() {
        Some(stderr) => stderr,
        None => {
            terminate_child(&process_tree, &mut child);
            let _ = child.wait();
            return Err(SimulationError::new(
                "SIMULATION_PIPE_FAILED",
                "引擎 stderr 未建立",
                false,
            ));
        }
    };
    if let Err(error) = control.register_process(run_index, Arc::clone(&process_tree)) {
        terminate_child(&process_tree, &mut child);
        let _ = child.wait();
        return Err(error);
    }

    control.emit(
        sink,
        SimulationEventPayload::RunStarted {
            run_id: run_id.into(),
            run_index,
            seed: seed.into(),
            worker_index,
        },
    );

    let (stdout_sender, stdout_receiver) = mpsc::sync_channel(MAX_BUFFERED_EVENTS_PER_RUN);
    let stdout_reader = spawn_stdout_reader(stdout, stdout_sender);
    let stderr_reader = spawn_stderr_reader(stderr);
    let started_at = Instant::now();
    let mut last_event_at = started_at;
    let mut last_engine_sequence = 0;
    let mut event_count = 0_u64;
    let mut terminal_result = None;
    let mut failure: Option<SimulationError> = None;
    let status = loop {
        while let Ok(message) = stdout_receiver.try_recv() {
            if let Err(error) = handle_stdout_message(
                message,
                run_id,
                run_index,
                &mut last_engine_sequence,
                &mut event_count,
                &mut terminal_result,
                &mut last_event_at,
                &mut event_file,
                control,
                sink,
            ) {
                failure = Some(error);
                break;
            }
        }
        if failure.is_none() {
            if control.is_canceled() {
                failure = Some(SimulationError::new(
                    "SIMULATION_CANCELED",
                    "推演作业已取消",
                    false,
                ));
            } else if started_at.elapsed()
                > Duration::from_secs(request.run_timeout_seconds as u64)
            {
                failure = Some(SimulationError::new(
                    "SIMULATION_RUN_TIMEOUT",
                    format!("引擎实例超过 {} 秒运行上限", request.run_timeout_seconds),
                    true,
                ));
            } else if last_event_at.elapsed()
                > Duration::from_secs(request.heartbeat_timeout_seconds as u64)
            {
                failure = Some(SimulationError::new(
                    "SIMULATION_HEARTBEAT_TIMEOUT",
                    format!(
                        "引擎实例超过 {} 秒未输出事件",
                        request.heartbeat_timeout_seconds
                    ),
                    true,
                ));
            }
        }
        if failure.is_some() {
            terminate_child(&process_tree, &mut child);
        }

        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => thread::sleep(POLL_INTERVAL),
            Err(error) => {
                failure = Some(SimulationError::io("无法读取引擎退出状态", error));
                terminate_child(&process_tree, &mut child);
                match child.wait() {
                    Ok(status) => break status,
                    Err(wait_error) => {
                        control.unregister_process(run_index);
                        return Err(SimulationError::io("无法回收引擎子进程", wait_error));
                    }
                }
            }
        }
    };

    process_tree.terminate();
    for message in stdout_receiver {
        if failure.is_none() {
            if let Err(error) = handle_stdout_message(
                message,
                run_id,
                run_index,
                &mut last_engine_sequence,
                &mut event_count,
                &mut terminal_result,
                &mut last_event_at,
                &mut event_file,
                control,
                sink,
            ) {
                failure = Some(error);
            }
        }
    }
    let _ = stdout_reader.join();
    let stderr_bytes = stderr_reader.join().unwrap_or_default();
    let _ = fs::write(run_directory.join("stderr.log"), &stderr_bytes);
    control.unregister_process(run_index);

    if let Some(error) = failure {
        return Err(error);
    }
    if !status.success() {
        return Err(engine_exit_error(status, &stderr_bytes));
    }
    if event_count == 0 {
        return Err(SimulationError::new(
            "SIMULATION_EMPTY_OUTPUT",
            "引擎正常退出，但没有输出任何 WC2 推演协议 v1 事件",
            false,
        ));
    }
    let Some(terminal_result) = terminal_result else {
        return Err(SimulationError::new(
            "SIMULATION_TERMINAL_EVENT_MISSING",
            "引擎以成功状态退出，但未输出 runCompleted 终态事件",
            false,
        ));
    };
    match terminal_result {
        EngineRunResult::Completed | EngineRunResult::MaximumRoundsReached => Ok(()),
        EngineRunResult::Canceled => Err(SimulationError::new(
            "SIMULATION_CANCELED",
            "引擎报告本轮推演已取消",
            false,
        )),
        EngineRunResult::LoadFailed => Err(SimulationError::new(
            "SIMULATION_ENGINE_LOAD_FAILED",
            "引擎终态报告场景或资源载入失败",
            false,
        )),
        EngineRunResult::EngineFailed => Err(SimulationError::new(
            "SIMULATION_ENGINE_FAILED",
            "引擎终态报告内部运行失败",
            true,
        )),
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_stdout_message(
    message: StdoutMessage,
    run_id: &str,
    run_index: u32,
    last_engine_sequence: &mut u64,
    event_count: &mut u64,
    terminal_result: &mut Option<EngineRunResult>,
    last_event_at: &mut Instant,
    event_file: &mut File,
    control: &JobControl,
    sink: &EventSink,
) -> Result<(), SimulationError> {
    let bytes = match message {
        StdoutMessage::Line(bytes) => bytes,
        StdoutMessage::ReadFailed(message) => {
            return Err(SimulationError::new(
                "SIMULATION_OUTPUT_READ_FAILED",
                message,
                true,
            ))
        }
    };
    if bytes.len() > MAX_ENGINE_LINE_BYTES {
        return Err(SimulationError::new(
            "SIMULATION_EVENT_TOO_LARGE",
            format!("引擎单条事件超过 {} 字节限制", MAX_ENGINE_LINE_BYTES),
            false,
        ));
    }
    let (event, validated_terminal) = validate_engine_event_line(
        &bytes,
        run_id,
        *last_engine_sequence,
        *event_count,
        terminal_result.is_some(),
    )?;
    event_file
        .write_all(&bytes)
        .and_then(|_| event_file.write_all(b"\n"))
        .and_then(|_| event_file.flush())
        .map_err(|error| SimulationError::io("无法持久化引擎事件", error))?;
    let received_at = Instant::now();
    let should_forward = event.event_type != "heartbeat";
    *last_engine_sequence = event.sequence;
    *event_count += 1;
    *terminal_result = validated_terminal;
    *last_event_at = received_at;
    if should_forward {
        control.emit(
            sink,
            SimulationEventPayload::EngineEvent { run_index, event },
        );
    }
    Ok(())
}

pub(crate) fn validate_engine_event_line(
    bytes: &[u8],
    run_id: &str,
    last_engine_sequence: u64,
    event_count: u64,
    terminal_seen: bool,
) -> Result<(EngineEventEnvelope, Option<EngineRunResult>), SimulationError> {
    if bytes.len() > MAX_ENGINE_LINE_BYTES {
        return Err(SimulationError::new(
            "SIMULATION_EVENT_TOO_LARGE",
            format!("引擎单条事件超过 {} 字节限制", MAX_ENGINE_LINE_BYTES),
            false,
        ));
    }
    let event: EngineEventEnvelope = serde_json::from_slice(bytes).map_err(|error| {
        SimulationError::new(
            "SIMULATION_EVENT_INVALID",
            format!("引擎输出不是有效的 WC2 推演协议 v1 NDJSON：{error}"),
            false,
        )
    })?;
    if event.protocol != ENGINE_PROTOCOL || event.run_id != run_id {
        return Err(SimulationError::new(
            "SIMULATION_EVENT_IDENTITY_MISMATCH",
            "引擎事件协议或 runId 与当前实例不一致",
            false,
        ));
    }
    if event.event_type.trim().is_empty() || event.sequence <= last_engine_sequence {
        return Err(SimulationError::new(
            "SIMULATION_EVENT_SEQUENCE_INVALID",
            "引擎事件 type 为空或 sequence 未严格递增",
            false,
        ));
    }
    if terminal_seen {
        return Err(SimulationError::new(
            "SIMULATION_EVENT_AFTER_TERMINAL",
            "引擎在 runCompleted 之后继续输出事件",
            false,
        ));
    }
    if (event_count == 0 && event.event_type != "runStarted")
        || (event_count > 0 && event.event_type == "runStarted")
    {
        return Err(SimulationError::new(
            "SIMULATION_EVENT_ORDER_INVALID",
            "runStarted 必须是且只能是首条引擎事件",
            false,
        ));
    }
    let terminal = validate_engine_event_payload(&event).map_err(|message| {
        SimulationError::new("SIMULATION_EVENT_PAYLOAD_INVALID", message, false)
    })?;
    Ok((event, terminal))
}

pub(crate) fn validate_capabilities(
    capabilities: &EngineCapabilities,
    concurrency: u16,
) -> Result<(), SimulationError> {
    if capabilities.protocol != ENGINE_PROTOCOL
        || !capabilities.headless
        || !capabilities.deterministic_seeds
    {
        return Err(SimulationError::new(
            "SIMULATION_ENGINE_INCOMPATIBLE",
            "无头引擎协议或确定性能力与编辑器不兼容",
            false,
        ));
    }
    if capabilities.engine_version.trim().is_empty()
        || capabilities.engine_version.len() > 64
        || capabilities.build_id.trim().is_empty()
        || capabilities.build_id.len() > 160
    {
        return Err(SimulationError::new(
            "SIMULATION_ENGINE_INCOMPATIBLE",
            "无头引擎 engineVersion 或 buildId 不符合 v1 合同",
            false,
        ));
    }
    let mut supported_event_identities = BTreeSet::new();
    if capabilities.supported_events.iter().any(|event| {
        event.is_empty()
            || event.len() > 80
            || !event.bytes().enumerate().all(|(index, byte)| {
                if index == 0 {
                    byte.is_ascii_lowercase()
                } else {
                    byte.is_ascii_alphanumeric()
                }
            })
            || !supported_event_identities.insert(event.as_str())
    }) {
        return Err(SimulationError::new(
            "SIMULATION_ENGINE_INCOMPATIBLE",
            "无头引擎 supportedEvents 包含非法或重复事件身份",
            false,
        ));
    }
    let missing_events = REQUIRED_ENGINE_EVENTS
        .iter()
        .filter(|required| {
            !capabilities
                .supported_events
                .iter()
                .any(|supported| supported.as_str() == **required)
        })
        .copied()
        .collect::<Vec<_>>();
    if !missing_events.is_empty() {
        return Err(SimulationError::new(
            "SIMULATION_ENGINE_INCOMPATIBLE",
            format!("无头引擎缺少必要遥测事件：{}", missing_events.join("、")),
            false,
        ));
    }
    if capabilities
        .max_parallelism
        .is_some_and(|maximum| maximum == 0 || maximum > 256)
    {
        return Err(SimulationError::new(
            "SIMULATION_ENGINE_INCOMPATIBLE",
            "无头引擎 maxParallelism 必须在 1 到 256 之间",
            false,
        ));
    }
    if capabilities
        .max_parallelism
        .is_some_and(|maximum| concurrency > maximum)
    {
        return Err(SimulationError::new(
            "SIMULATION_ENGINE_PARALLELISM_EXCEEDED",
            format!(
                "请求并发数 {concurrency} 超过引擎声明的上限 {}",
                capabilities.max_parallelism.unwrap_or_default()
            ),
            false,
        ));
    }
    Ok(())
}

pub(crate) fn probe_executable(
    executable: &Path,
    project_root: &Path,
) -> Result<EngineCapabilities, SimulationError> {
    let process_tree = ProcessTree::new()?;
    let mut command = Command::new(executable);
    command
        .arg("capabilities")
        .arg("--format")
        .arg("json")
        .current_dir(project_root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    configure_background_command(&mut command);
    let mut child = command
        .spawn()
        .map_err(|error| SimulationError::io("无法执行无头引擎能力探测", error))?;
    if let Err(error) = process_tree.attach(&child) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }
    let stdout = child.stdout.take().ok_or_else(|| {
        SimulationError::new("SIMULATION_PIPE_FAILED", "能力探测 stdout 未建立", false)
    })?;
    let stderr = child.stderr.take().ok_or_else(|| {
        SimulationError::new("SIMULATION_PIPE_FAILED", "能力探测 stderr 未建立", false)
    })?;
    let stdout_reader = thread::spawn(move || read_capped(stdout, MAX_ENGINE_LINE_BYTES));
    let stderr_reader = thread::spawn(move || read_capped(stderr, MAX_STDERR_BYTES));
    let status = wait_with_timeout(&mut child, PROBE_TIMEOUT, &process_tree)?;
    process_tree.terminate();
    let stdout_bytes = stdout_reader.join().unwrap_or_default();
    let stderr_bytes = stderr_reader.join().unwrap_or_default();
    if !status.success() {
        return Err(engine_exit_error(status, &stderr_bytes));
    }
    serde_json::from_slice::<EngineCapabilities>(&stdout_bytes).map_err(|error| {
        SimulationError::new(
            "SIMULATION_CAPABILITIES_INVALID",
            format!("引擎 capabilities 输出不是有效 JSON：{error}"),
            false,
        )
    })
}

pub(crate) fn engine_candidates(project_root: &Path, explicit: Option<&str>) -> Vec<PathBuf> {
    if let Some(explicit) = explicit.map(str::trim).filter(|value| !value.is_empty()) {
        return vec![PathBuf::from(explicit)];
    }
    let executable_name = if cfg!(windows) {
        "remake-sim.exe"
    } else {
        "remake-sim"
    };
    vec![
        project_root
            .join(".conquering-editor/bin")
            .join(executable_name),
        project_root.join("build/simulation").join(executable_name),
        project_root.join("build/bin").join(executable_name),
        project_root.join(executable_name),
    ]
}

fn wait_with_timeout(
    child: &mut Child,
    timeout: Duration,
    process_tree: &ProcessTree,
) -> Result<ExitStatus, SimulationError> {
    let started_at = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) if started_at.elapsed() < timeout => thread::sleep(POLL_INTERVAL),
            Ok(None) => {
                terminate_child(process_tree, child);
                let status = child
                    .wait()
                    .map_err(|error| SimulationError::io("无法回收超时的引擎进程", error))?;
                return Err(SimulationError::new(
                    "SIMULATION_ENGINE_PROBE_TIMEOUT",
                    format!("引擎能力探测超过 {} 秒，退出状态 {status}", timeout.as_secs()),
                    true,
                ));
            }
            Err(error) => {
                terminate_child(process_tree, child);
                let _ = child.wait();
                return Err(SimulationError::io("无法读取引擎进程状态", error));
            }
        }
    }
}

fn terminate_child(process_tree: &ProcessTree, child: &mut Child) {
    process_tree.terminate();
    let _ = child.kill();
}

fn spawn_stdout_reader(
    stdout: impl Read + Send + 'static,
    sender: mpsc::SyncSender<StdoutMessage>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        loop {
            match read_bounded_line(&mut reader, MAX_ENGINE_LINE_BYTES) {
                Ok(None) => break,
                Ok(Some(line)) if line.is_empty() => continue,
                Ok(Some(line)) => {
                    if sender.send(StdoutMessage::Line(line)).is_err() {
                        break;
                    }
                }
                Err(error) => {
                    let _ = sender.send(StdoutMessage::ReadFailed(format!(
                        "读取引擎 stdout 失败：{error}"
                    )));
                    break;
                }
            }
        }
    })
}

fn read_bounded_line(
    reader: &mut impl BufRead,
    limit: usize,
) -> std::io::Result<Option<Vec<u8>>> {
    let mut line = Vec::with_capacity(4096.min(limit.saturating_add(1)));
    let mut saw_bytes = false;
    loop {
        let buffer = reader.fill_buf()?;
        if buffer.is_empty() {
            if !saw_bytes {
                return Ok(None);
            }
            break;
        }
        saw_bytes = true;
        let newline = buffer.iter().position(|byte| *byte == b'\n');
        let content_length = newline.unwrap_or(buffer.len());
        let remaining = limit.saturating_add(1).saturating_sub(line.len());
        let copy_length = content_length.min(remaining);
        line.extend_from_slice(&buffer[..copy_length]);
        let consumed = newline.map_or(buffer.len(), |index| index + 1);
        reader.consume(consumed);
        if newline.is_some() {
            break;
        }
    }
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    Ok(Some(line))
}

fn spawn_stderr_reader(stderr: impl Read + Send + 'static) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || read_capped(stderr, MAX_STDERR_BYTES))
}

fn read_capped(mut reader: impl Read, limit: usize) -> Vec<u8> {
    let mut retained = Vec::new();
    let mut buffer = [0_u8; 8192];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(count) => {
                let remaining = limit.saturating_sub(retained.len());
                retained.extend_from_slice(&buffer[..count.min(remaining)]);
            }
        }
    }
    retained
}

fn engine_exit_error(status: ExitStatus, stderr: &[u8]) -> SimulationError {
    let detail = String::from_utf8_lossy(stderr);
    let detail = detail.trim();
    let detail = if detail.is_empty() {
        "引擎未提供 stderr"
    } else {
        detail
    };
    SimulationError::new(
        "SIMULATION_ENGINE_EXITED",
        format!(
            "无头引擎异常退出（{status}）：{}",
            detail.chars().take(600).collect::<String>()
        ),
        true,
    )
}

#[cfg(windows)]
fn configure_background_command(command: &mut Command) {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn configure_background_command(_command: &mut Command) {}
