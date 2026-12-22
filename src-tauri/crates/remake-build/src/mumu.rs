use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine as _};
use domain::{CommandError, MumuDeviceDescriptor, MumuDeviceList, MumuDeviceState};
use serde::Deserialize;
use serde_json::json;

use crate::{
    canonical_project_root, configure_hidden_process, operation_canceled, terminate_process_tree,
    BuildArtifact, BuildProgressUpdate,
};

pub const MUMU_ACCEPTANCE_TOTAL_STEPS: u64 = 10;

const MAX_CLI_OUTPUT_BYTES: usize = 4 * 1024 * 1024;
const MAX_REPORT_LOG_LINES: usize = 2_000;
const CLI_QUERY_TIMEOUT: Duration = Duration::from_secs(10);
const CLI_CONTROL_TIMEOUT: Duration = Duration::from_secs(30);
const CLI_INSTALL_TIMEOUT: Duration = Duration::from_secs(180);
const ANDROID_BOOT_TIMEOUT: Duration = Duration::from_secs(150);
const COLD_START_TIMEOUT: Duration = Duration::from_secs(30);
const MONITOR_DURATION: Duration = Duration::from_secs(5);
const POLL_INTERVAL: Duration = Duration::from_secs(2);
const SIMULATION_POLL_INTERVAL: Duration = Duration::from_millis(250);
const MAX_SIMULATION_OUTPUT_BYTES: usize = 64 * 1024 * 1024;
const MAX_SIMULATION_EVENT_BYTES: usize = 1024 * 1024;
const SIMULATION_TAIL_CHUNK_BYTES: usize = 1024 * 1024;
pub const SIMULATION_PACKAGE_NAME: &str = "com.easytech.wc2.simulation";
pub const SIMULATION_ACTIVITY_NAME: &str = "com.easytech.wc2.SimulationActivity";

#[derive(Debug, Clone)]
pub struct MumuAcceptancePlan {
    cli_path: PathBuf,
    project_root: PathBuf,
    target: MumuDeviceDescriptor,
    package_name: String,
    report_path: PathBuf,
}

impl MumuAcceptancePlan {
    pub fn target(&self) -> &MumuDeviceDescriptor {
        &self.target
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MumuAcceptanceReceipt {
    pub target_id: String,
    pub target_name: String,
    pub report_path: PathBuf,
}

#[derive(Debug, Clone)]
pub struct MumuSimulationPlan {
    cli_path: PathBuf,
    project_root: PathBuf,
    targets: Vec<MumuDeviceDescriptor>,
    shutdown_target_ids: BTreeSet<String>,
}

impl MumuSimulationPlan {
    pub fn targets(&self) -> &[MumuDeviceDescriptor] {
        &self.targets
    }

    pub fn preserve_shutdown_targets(
        &mut self,
        target_ids: &[String],
    ) -> Result<(), CommandError> {
        for target_id in target_ids {
            if !self.targets.iter().any(|target| target.target_id == *target_id) {
                return Err(CommandError::new(
                    "MUMU_LIFECYCLE_TARGET_STALE",
                    format!("MuMu 生命周期记录中的实例 {target_id} 已不在当前计划中"),
                    true,
                ));
            }
            self.shutdown_target_ids.insert(target_id.clone());
        }
        Ok(())
    }

    pub fn shutdown_target_ids(&self) -> Vec<String> {
        self.shutdown_target_ids.iter().cloned().collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MumuSimulationProgress {
    pub worker_index: u16,
    pub target_id: String,
    pub name: String,
    pub state: String,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct MumuSimulationRunRequest {
    pub run_id: String,
    pub scenario_resource_id: String,
    pub scenario_asset_path: String,
    pub scenario_mode: String,
    pub seed: String,
    pub max_rounds: u32,
    pub choice_policy: String,
    pub timeout_seconds: u32,
    pub heartbeat_timeout_seconds: u32,
}

#[derive(Debug, Deserialize)]
struct CliInstance {
    index: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    android_version: String,
    #[serde(default)]
    created_timestamp: u64,
    #[serde(default)]
    error_code: i32,
    #[serde(default)]
    is_process_started: bool,
    #[serde(default)]
    is_android_started: bool,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum CliInfoResponse {
    Instances(BTreeMap<String, CliInstance>),
    Instance(CliInstance),
}

#[derive(Debug)]
struct CapturedOutput {
    status: ExitStatus,
    stdout: String,
    stdout_bytes: Vec<u8>,
    stderr: String,
}

#[derive(Debug)]
struct CapturedStream {
    bytes: Vec<u8>,
    overflowed: bool,
}

pub fn discover_mumu_devices(root: &Path) -> Result<MumuDeviceList, CommandError> {
    let project_root = canonical_project_root(root)?;
    let cli_path = discover_mumu_cli(&project_root)?;
    query_mumu_devices(&cli_path, "读取 MuMu 实例清单")
}

pub fn discover_mumu_devices_in_installation(
    root: &Path,
    installation_directory: &Path,
) -> Result<MumuDeviceList, CommandError> {
    canonical_project_root(root)?;
    inspect_mumu_installation(installation_directory)
}

pub fn inspect_mumu_installation(
    installation_directory: &Path,
) -> Result<MumuDeviceList, CommandError> {
    let cli_path = mumu_cli_from_installation_directory(installation_directory)?;
    query_mumu_devices(&cli_path, "读取指定 MuMu 安装目录的实例清单")
}

fn query_mumu_devices(
    cli_path: &Path,
    operation: &str,
) -> Result<MumuDeviceList, CommandError> {
    let output = run_process(
        cli_path,
        &["info", "-v", "all"],
        CLI_QUERY_TIMEOUT,
        &|| false,
    )?;
    ensure_cli_success(operation, &output)?;
    parse_device_list(&output.stdout)
}

pub fn create_mumu_acceptance_plan(
    root: &Path,
    target_id: &str,
    package_name: &str,
    operation_id: &str,
) -> Result<MumuAcceptancePlan, CommandError> {
    create_mumu_acceptance_plan_in_installation(root, None, target_id, package_name, operation_id)
}

pub fn create_mumu_acceptance_plan_in_installation(
    root: &Path,
    installation_directory: Option<&Path>,
    target_id: &str,
    package_name: &str,
    operation_id: &str,
) -> Result<MumuAcceptancePlan, CommandError> {
    validate_target_id(target_id)?;
    validate_package_name(package_name)?;
    validate_operation_id(operation_id)?;
    let project_root = canonical_project_root(root)?;
    let cli_path = match installation_directory {
        Some(directory) => mumu_cli_from_installation_directory(directory)?,
        None => discover_mumu_cli(&project_root)?,
    };
    let output = run_process(
        &cli_path,
        &["info", "-v", "all"],
        CLI_QUERY_TIMEOUT,
        &|| false,
    )?;
    ensure_cli_success("重新核对 MuMu 实例清单", &output)?;
    let devices = parse_device_list(&output.stdout)?.devices;
    let target = devices
        .into_iter()
        .find(|device| device.target_id == target_id)
        .ok_or_else(|| {
            CommandError::new(
                "MUMU_TARGET_STALE",
                "所选 MuMu 实例已不存在或实例身份已变化，请刷新设备清单后重新选择",
                true,
            )
            .field("mumuTargetId")
        })?;
    if target.state == MumuDeviceState::Unavailable {
        return Err(CommandError::new(
            "MUMU_TARGET_UNAVAILABLE",
            format!("MuMu 实例 {} 报告错误码 {}", target.name, target.error_code),
            true,
        )
        .field("mumuTargetId"));
    }
    let report_root = prepare_report_root(&project_root)?;
    Ok(MumuAcceptancePlan {
        cli_path,
        project_root,
        target,
        package_name: package_name.to_owned(),
        report_path: report_root.join(format!("{operation_id}-mumu-acceptance.json")),
    })
}

pub fn create_mumu_simulation_plan(
    root: &Path,
    target_ids: &[String],
) -> Result<MumuSimulationPlan, CommandError> {
    let project_root = canonical_project_root(root)?;
    let cli_path = discover_mumu_cli(&project_root)?;
    create_mumu_simulation_plan_with_cli(project_root, cli_path, target_ids)
}

pub fn create_mumu_simulation_plan_in_installation(
    root: &Path,
    installation_directory: &Path,
    target_ids: &[String],
) -> Result<MumuSimulationPlan, CommandError> {
    let project_root = canonical_project_root(root)?;
    let cli_path = mumu_cli_from_installation_directory(installation_directory)?;
    create_mumu_simulation_plan_with_cli(project_root, cli_path, target_ids)
}

fn create_mumu_simulation_plan_with_cli(
    project_root: PathBuf,
    cli_path: PathBuf,
    target_ids: &[String],
) -> Result<MumuSimulationPlan, CommandError> {
    if target_ids.is_empty() {
        return Err(CommandError::new(
            "MUMU_TARGET_REQUIRED",
            "MuMu 推演至少需要一个实例",
            false,
        ));
    }
    let output = run_process(
        &cli_path,
        &["info", "-v", "all"],
        CLI_QUERY_TIMEOUT,
        &|| false,
    )?;
    ensure_cli_success("核对 MuMu 推演实例", &output)?;
    let available = parse_device_list(&output.stdout)?.devices;
    let mut targets = Vec::with_capacity(target_ids.len());
    let mut selected = BTreeSet::new();
    for target_id in target_ids {
        validate_target_id(target_id)?;
        if !selected.insert(target_id.as_str()) {
            return Err(CommandError::new(
                "MUMU_TARGET_DUPLICATED",
                "MuMu 推演实例不能重复",
                false,
            ));
        }
        let target = available
            .iter()
            .find(|device| device.target_id == *target_id)
            .cloned()
            .ok_or_else(|| {
                CommandError::new(
                    "MUMU_TARGET_STALE",
                    format!("MuMu 实例 {target_id} 已不存在或身份已变化"),
                    true,
                )
            })?;
        if target.state == MumuDeviceState::Unavailable {
            return Err(CommandError::new(
                "MUMU_TARGET_UNAVAILABLE",
                format!("MuMu 实例 {} 报告错误码 {}", target.name, target.error_code),
                true,
            ));
        }
        targets.push(target);
    }
    let shutdown_target_ids = targets
        .iter()
        .filter(|target| target.state == MumuDeviceState::Stopped)
        .map(|target| target.target_id.clone())
        .collect();
    Ok(MumuSimulationPlan {
        cli_path,
        project_root,
        targets,
        shutdown_target_ids,
    })
}

pub fn prepare_mumu_simulation_devices<Cancel, Progress>(
    plan: &MumuSimulationPlan,
    artifact: &BuildArtifact,
    build_fingerprint: &str,
    is_canceled: &Cancel,
    mut on_progress: Progress,
) -> Result<(), CommandError>
where
    Cancel: Fn() -> bool,
    Progress: FnMut(MumuSimulationProgress),
{
    if build_fingerprint.len() != 64
        || !build_fingerprint.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(CommandError::new(
            "SIMULATION_BUILD_FINGERPRINT_INVALID",
            "推演构建指纹必须是 64 位十六进制 SHA-256",
            false,
        ));
    }
    for (worker_index, target) in plan.targets.iter().enumerate() {
        let target_plan = simulation_target_plan(plan, target);
        let index = target.instance_index.to_string();
        on_progress(simulation_progress(
            worker_index,
            target,
            "starting",
            "正在启动并连接 MuMu 实例",
        ));
        if target.state != MumuDeviceState::Ready {
            let output = run_process(
                &plan.cli_path,
                &["control", "-v", &index, "launch"],
                CLI_CONTROL_TIMEOUT,
                is_canceled,
            )?;
            ensure_cli_success("启动 MuMu 推演实例", &output)?;
        }
        wait_until_android_ready(&target_plan, &index, is_canceled)?;
        if plan.shutdown_target_ids.contains(&target.target_id) {
            match run_process(
                &plan.cli_path,
                &["control", "-v", &index, "hide_window"],
                CLI_CONTROL_TIMEOUT,
                is_canceled,
            ) {
                Ok(output) if output.status.success() => {}
                Ok(_) | Err(_) => on_progress(simulation_progress(
                    worker_index,
                    target,
                    "starting",
                    "MuMu 实例已启动，但窗口隐藏失败；推演仍会继续",
                )),
            }
        }
        let connected = run_process(
            &plan.cli_path,
            &["adb", "-v", &index, "-c", "connect"],
            CLI_CONTROL_TIMEOUT,
            is_canceled,
        )?;
        ensure_cli_success("连接 MuMu 推演 ADB", &connected)?;

        let package = run_adb_command(
            &target_plan,
            &index,
            &format!("dumpsys package {SIMULATION_PACKAGE_NAME}"),
            CLI_CONTROL_TIMEOUT,
            is_canceled,
        )?;
        let installed_matches = package.status.success()
            && package.stdout.lines().any(|line| {
                line.trim_start().starts_with("versionName=")
                    && line.contains(build_fingerprint)
            });
        if installed_matches {
            on_progress(simulation_progress(
                worker_index,
                target,
                "ready",
                "已复用内容指纹一致的推演 APK",
            ));
            continue;
        }

        on_progress(simulation_progress(
            worker_index,
            target,
            "installing",
            "正在安装最新推演 APK",
        ));
        let artifact_path = artifact.path.to_string_lossy().into_owned();
        let mut installed = run_process(
            &plan.cli_path,
            &[
                "control",
                "-v",
                &index,
                "app",
                "install",
                "--apk",
                &artifact_path,
            ],
            CLI_INSTALL_TIMEOUT,
            is_canceled,
        )?;
        if !installed.status.success() && is_update_signature_incompatible(&installed) {
            let removed = run_adb_command(
                &target_plan,
                &index,
                &format!("pm uninstall {SIMULATION_PACKAGE_NAME}"),
                CLI_CONTROL_TIMEOUT,
                is_canceled,
            )?;
            ensure_cli_success("清理签名不兼容的旧推演专用包", &removed)?;
            installed = run_process(
                &plan.cli_path,
                &[
                    "control",
                    "-v",
                    &index,
                    "app",
                    "install",
                    "--apk",
                    &artifact_path,
                ],
                CLI_INSTALL_TIMEOUT,
                is_canceled,
            )?;
        }
        ensure_cli_success("安装推演 APK", &installed)?;
        on_progress(simulation_progress(
            worker_index,
            target,
            "ready",
            "推演 APK 已安装并等待任务",
        ));
    }
    Ok(())
}

pub fn run_mumu_simulation_instance<Cancel, Event>(
    plan: &MumuSimulationPlan,
    worker_index: u16,
    request: &MumuSimulationRunRequest,
    is_canceled: &Cancel,
    mut on_event: Event,
) -> Result<(), CommandError>
where
    Cancel: Fn() -> bool,
    Event: FnMut(&str) -> Result<(), CommandError>,
{
    validate_simulation_run_request(request)?;
    let target = plan
        .targets
        .get(usize::from(worker_index))
        .ok_or_else(|| CommandError::new(
            "MUMU_TARGET_STALE",
            "推演工作槽对应的 MuMu 实例不存在",
            false,
        ))?;
    let target_plan = simulation_target_plan(plan, target);
    let index = target.instance_index.to_string();
    force_stop_package(&target_plan, &index, is_canceled)?;
    let relative_output = format!("files/simulation/{}.ndjson", request.run_id);
    let create_output_directory = run_adb_command(
        &target_plan,
        &index,
        &format!("run-as {SIMULATION_PACKAGE_NAME} mkdir -p files/simulation"),
        CLI_CONTROL_TIMEOUT,
        is_canceled,
    )?;
    if !create_output_directory.status.success() {
        return Err(CommandError::new(
            "MUMU_SIMULATION_OUTPUT_PREPARE_FAILED",
            format!(
                "无法准备 MuMu 推演输出目录：{}",
                create_output_directory.stderr.trim()
            ),
            true,
        ));
    }
    let remove_previous_output = run_adb_command(
        &target_plan,
        &index,
        &format!("run-as {SIMULATION_PACKAGE_NAME} rm -f {relative_output}"),
        CLI_CONTROL_TIMEOUT,
        is_canceled,
    )?;
    if !remove_previous_output.status.success() {
        return Err(CommandError::new(
            "MUMU_SIMULATION_OUTPUT_PREPARE_FAILED",
            format!(
                "无法清理上一轮 MuMu 推演输出：{}",
                remove_previous_output.stderr.trim()
            ),
            true,
        ));
    }
    let create_output = run_adb_command(
        &target_plan,
        &index,
        &format!("run-as {SIMULATION_PACKAGE_NAME} touch {relative_output}"),
        CLI_CONTROL_TIMEOUT,
        is_canceled,
    )?;
    if !create_output.status.success() {
        return Err(CommandError::new(
            "MUMU_SIMULATION_OUTPUT_PREPARE_FAILED",
            format!(
                "无法创建 MuMu 推演输出文件：{}",
                create_output.stderr.trim()
            ),
            true,
        ));
    }
    let component = format!("{SIMULATION_PACKAGE_NAME}/{SIMULATION_ACTIVITY_NAME}");
    let start_command = format!(
        "am start -W -n {component} --es runId {} --es scenarioResourceId {} --es scenario {} --es mode {} --es seed {} --ei maxRounds {} --es choicePolicy {}",
        android_shell_quote(&request.run_id),
        android_shell_quote(&request.scenario_resource_id),
        android_shell_quote(&request.scenario_asset_path),
        android_shell_quote(&request.scenario_mode),
        android_shell_quote(&request.seed),
        request.max_rounds,
        android_shell_quote(&request.choice_policy),
    );
    let started = run_adb_command(
        &target_plan,
        &index,
        &start_command,
        COLD_START_TIMEOUT,
        is_canceled,
    )?;
    ensure_cli_success("启动 MuMu 推演 Activity", &started)?;

    let started_at = Instant::now();
    let deadline = started_at + Duration::from_secs(u64::from(request.timeout_seconds));
    let heartbeat_limit = Duration::from_secs(u64::from(request.heartbeat_timeout_seconds));
    let mut last_event_at = Instant::now();
    let mut read_offset = 0_usize;
    let mut pending_line = Vec::new();
    let mut saw_terminal = false;
    let result = (|| -> Result<(), CommandError> {
        loop {
            if is_canceled() {
                break Err(operation_canceled());
            }
            if Instant::now() >= deadline {
                break Err(CommandError::new(
                    "SIMULATION_RUN_TIMEOUT",
                    format!("MuMu 实例超过 {} 秒运行上限", request.timeout_seconds),
                    true,
                ));
            }
            if last_event_at.elapsed() > heartbeat_limit {
                break Err(CommandError::new(
                    "SIMULATION_HEARTBEAT_TIMEOUT",
                    format!(
                        "MuMu 推演超过 {} 秒未输出引擎事件",
                        request.heartbeat_timeout_seconds
                    ),
                    true,
                ));
            }
            let output = run_adb_command(
                &target_plan,
                &index,
                &format!(
                    "run-as {SIMULATION_PACKAGE_NAME} tail -c +{} {relative_output} | head -c {SIMULATION_TAIL_CHUNK_BYTES} | base64",
                    read_offset.saturating_add(1),
                ),
                CLI_CONTROL_TIMEOUT,
                is_canceled,
            )?;
            if output.status.success() {
                let encoded = output
                    .stdout_bytes
                    .iter()
                    .copied()
                    .filter(|byte| !byte.is_ascii_whitespace())
                    .collect::<Vec<_>>();
                let chunk = BASE64_STANDARD.decode(encoded).map_err(|error| {
                    CommandError::new(
                        "SIMULATION_OUTPUT_DECODE_FAILED",
                        format!("无法解码 MuMu 推演输出分片：{error}"),
                        true,
                    )
                })?;
                read_offset = read_offset.checked_add(chunk.len()).ok_or_else(|| {
                    CommandError::new(
                        "SIMULATION_OUTPUT_TOO_LARGE",
                        "单轮 MuMu 推演输出大小溢出",
                        false,
                    )
                })?;
                if read_offset > MAX_SIMULATION_OUTPUT_BYTES {
                    break Err(CommandError::new(
                        "SIMULATION_OUTPUT_TOO_LARGE",
                        "单轮 MuMu 推演输出超过 64 MiB",
                        false,
                    ));
                }
                pending_line.extend_from_slice(&chunk);
                while let Some(newline) = pending_line.iter().position(|byte| *byte == b'\n') {
                    let mut line = pending_line.drain(..=newline).collect::<Vec<_>>();
                    line.pop();
                    if line.last() == Some(&b'\r') {
                        line.pop();
                    }
                    if line.is_empty() {
                        continue;
                    }
                    if line.len() > MAX_SIMULATION_EVENT_BYTES {
                        return Err(CommandError::new(
                            "SIMULATION_EVENT_TOO_LARGE",
                            "MuMu 推演单条事件超过 1 MiB",
                            false,
                        ));
                    }
                    let line = std::str::from_utf8(&line).map_err(|error| {
                        CommandError::new(
                            "SIMULATION_EVENT_INVALID",
                            format!("MuMu 推演输出不是有效 UTF-8：{error}"),
                            false,
                        )
                    })?;
                    on_event(line)?;
                    last_event_at = Instant::now();
                    let value: serde_json::Value = serde_json::from_str(line).map_err(|error| {
                        CommandError::new(
                            "SIMULATION_EVENT_INVALID",
                            format!("MuMu 推演输出不是有效 NDJSON：{error}"),
                            false,
                        )
                    })?;
                    if value.get("type").and_then(serde_json::Value::as_str)
                        == Some("runCompleted")
                    {
                        saw_terminal = true;
                    }
                }
                if pending_line.len() > MAX_SIMULATION_EVENT_BYTES {
                    break Err(CommandError::new(
                        "SIMULATION_EVENT_TOO_LARGE",
                        "MuMu 推演未换行事件超过 1 MiB",
                        false,
                    ));
                }
                if saw_terminal {
                    break Ok(());
                }
            } else {
                return Err(CommandError::new(
                    "SIMULATION_OUTPUT_READ_FAILED",
                    format!("无法读取 MuMu 推演输出：{}", output.stderr.trim()),
                    true,
                ));
            }
            if !saw_terminal
                && started_at.elapsed() > Duration::from_secs(2)
                && encoded_output_is_empty(&output.stdout_bytes)
                && package_pid(&target_plan, &index, is_canceled)?.is_none()
            {
                break Err(CommandError::new(
                    "SIMULATION_ENGINE_EXITED",
                    "MuMu 推演进程在输出终态事件前退出",
                    true,
                ));
            }
            cancellable_sleep(SIMULATION_POLL_INTERVAL, is_canceled)?;
        }
    })();
    let _ = force_stop_package(&target_plan, &index, &|| false);
    result
}

fn encoded_output_is_empty(bytes: &[u8]) -> bool {
    bytes.iter().all(|byte| byte.is_ascii_whitespace())
}

pub fn stop_mumu_simulation_devices(plan: &MumuSimulationPlan) {
    for target in &plan.targets {
        let target_plan = simulation_target_plan(plan, target);
        let index = target.instance_index.to_string();
        let _ = force_stop_package(
            &target_plan,
            &index,
            &|| false,
        );
        if plan.shutdown_target_ids.contains(&target.target_id) {
            let _ = run_process(
                &plan.cli_path,
                &["control", "-v", &index, "shutdown"],
                CLI_CONTROL_TIMEOUT,
                &|| false,
            );
        }
    }
}

pub fn run_mumu_acceptance_plan<Cancel, Progress>(
    plan: &MumuAcceptancePlan,
    artifact: &BuildArtifact,
    is_canceled: &Cancel,
    on_progress: &mut Progress,
) -> Result<MumuAcceptanceReceipt, CommandError>
where
    Cancel: Fn() -> bool,
    Progress: FnMut(BuildProgressUpdate),
{
    ensure_artifact_in_project(plan, artifact)?;
    let started_at_unix_ms = unix_time_ms()?;
    let index = plan.target.instance_index.to_string();

    emit_progress(
        on_progress,
        "mumu-starting",
        4,
        "正在启动并核对所选 MuMu 实例",
        "deployment.build.message.mumu-starting",
        [("target", plan.target.name.clone())],
    );
    if plan.target.state != MumuDeviceState::Ready {
        let output = run_process(
            &plan.cli_path,
            &["control", "-v", &index, "launch"],
            CLI_CONTROL_TIMEOUT,
            is_canceled,
        )?;
        ensure_cli_success("启动 MuMu 实例", &output)?;
    }

    emit_progress(
        on_progress,
        "mumu-booting",
        5,
        "正在等待 Android 运行环境就绪",
        "deployment.build.message.mumu-booting",
        [("target", plan.target.name.clone())],
    );
    wait_until_android_ready(plan, &index, is_canceled)?;
    let connected = run_process(
        &plan.cli_path,
        &["adb", "-v", &index, "-c", "connect"],
        CLI_CONTROL_TIMEOUT,
        is_canceled,
    )?;
    ensure_cli_success("连接 MuMu ADB", &connected)?;

    emit_progress(
        on_progress,
        "mumu-installing",
        6,
        "正在安装已复检的 debug APK",
        "deployment.build.message.mumu-installing",
        [("target", plan.target.name.clone())],
    );
    let artifact_path = artifact.path.to_string_lossy().into_owned();
    let installed = run_process(
        &plan.cli_path,
        &[
            "control",
            "-v",
            &index,
            "app",
            "install",
            "--apk",
            &artifact_path,
        ],
        CLI_INSTALL_TIMEOUT,
        is_canceled,
    )?;
    ensure_cli_success("安装 debug APK", &installed)?;
    let package_path = run_adb_command(
        plan,
        &index,
        &format!("pm path {}", plan.package_name),
        CLI_CONTROL_TIMEOUT,
        is_canceled,
    )?;
    ensure_cli_success("核对 APK 安装结果", &package_path)?;
    if !package_path.stdout.contains("package:") {
        return Err(CommandError::new(
            "MUMU_INSTALL_VERIFICATION_FAILED",
            "MuMu 安装命令完成，但目标实例未报告已安装 APK 路径",
            true,
        ));
    }
    let cleared = run_adb_command(plan, &index, "logcat -c", CLI_CONTROL_TIMEOUT, is_canceled)?;
    ensure_cli_success("清空 MuMu 日志缓冲区", &cleared)?;

    let mut launch_pids = Vec::with_capacity(1);
    let launch_result = (|| {
        emit_progress(
            on_progress,
            "mumu-cold-start-1",
            7,
            "正在执行一次冷启动验收",
            "deployment.build.message.mumu-cold-start-1",
            [("target", plan.target.name.clone())],
        );
        force_stop_package(plan, &index, is_canceled)?;
        let launched = run_process(
            &plan.cli_path,
            &[
                "control",
                "-v",
                &index,
                "app",
                "launch",
                "--package",
                &plan.package_name,
            ],
            CLI_CONTROL_TIMEOUT,
            is_canceled,
        )?;
        ensure_cli_success("启动 WC2 应用", &launched)?;
        launch_pids.push(wait_for_foreground(plan, &index, is_canceled)?);
        emit_progress(
            on_progress,
            "mumu-monitoring",
            8,
            "正在检查应用前台存活状态（5 秒）",
            "deployment.build.message.mumu-monitoring",
            [("seconds", MONITOR_DURATION.as_secs().to_string())],
        );
        monitor_foreground_for(plan, &index, MONITOR_DURATION, "5 秒验收窗口", is_canceled)
    })();
    if let Err(error) = launch_result {
        if error.code == "OPERATION_CANCELED" { return Err(error); }
        return Err(capture_acceptance_failure(plan, artifact, &index, &launch_pids, started_at_unix_ms, error, is_canceled));
    }

    emit_progress(
        on_progress,
        "mumu-log-verifying",
        9,
        "正在检查 ANR、Java Fatal 与 native crash 日志",
        "deployment.build.message.mumu-log-verifying",
        [("target", plan.target.name.clone())],
    );
    let logs = run_adb_command(
        plan,
        &index,
        "logcat -d -v brief -t 2000",
        CLI_CONTROL_TIMEOUT,
        is_canceled,
    )?;
    ensure_cli_success("读取 MuMu 日志", &logs)?;
    let fatal_patterns = fatal_log_patterns(&logs.stdout, &plan.package_name, &launch_pids);
    write_acceptance_report(
        plan,
        artifact,
        &launch_pids,
        &logs.stdout,
        &fatal_patterns,
        started_at_unix_ms,
        unix_time_ms()?,
        None,
    )?;
    if !fatal_patterns.is_empty() {
        return Err(CommandError::new(
            "MUMU_RUNTIME_LOG_REJECTED",
            format!("MuMu 运行日志命中阻断模式：{}", fatal_patterns.join(", ")),
            false,
        )
        .details(json!({
            "targetId": plan.target.target_id,
            "reportPath": plan.report_path.to_string_lossy(),
            "patterns": fatal_patterns,
            "logTail": tail_lines(&logs.stdout, MAX_REPORT_LOG_LINES),
        })));
    }

    Ok(MumuAcceptanceReceipt {
        target_id: plan.target.target_id.clone(),
        target_name: plan.target.name.clone(),
        report_path: plan.report_path.clone(),
    })
}

fn discover_mumu_cli(root: &Path) -> Result<PathBuf, CommandError> {
    let mut candidates = Vec::new();
    if let Some(configured) = env::var_os("MUMU_CLI_PATH") {
        return canonical_mumu_cli(PathBuf::from(configured));
    }
    for ancestor in root.ancestors().take(8) {
        candidates.push(ancestor.join("MuMuPlayer/nx_main/mumu-cli.exe"));
        candidates.push(ancestor.join("MuMuPlayer-12.0/shell/mumu-cli.exe"));
    }
    if let Some(program_files) = env::var_os("PROGRAMFILES") {
        let program_files = PathBuf::from(program_files);
        candidates.push(program_files.join("Netease/MuMuPlayerGlobal-12.0/shell/mumu-cli.exe"));
        candidates.push(program_files.join("MuMuPlayer-12.0/shell/mumu-cli.exe"));
    }

    let mut seen = BTreeSet::new();
    for candidate in candidates {
        if !seen.insert(candidate.clone()) || !candidate.is_file() {
            continue;
        }
        return canonical_mumu_cli(candidate);
    }
    Err(CommandError::new(
        "MUMU_CLI_NOT_FOUND",
        "未找到受支持的 MuMu CLI；请安装 MuMu 12/15，或通过 MUMU_CLI_PATH 配置本机 CLI",
        false,
    ))
}

fn mumu_cli_from_installation_directory(
    installation_directory: &Path,
) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(installation_directory).map_err(|error| {
        CommandError::new(
            "MUMU_INSTALL_DIRECTORY_INVALID",
            format!("无法检查 MuMu 安装目录：{error}"),
            false,
        )
        .field("mumuInstallDirectory")
    })?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(CommandError::new(
            "MUMU_INSTALL_DIRECTORY_INVALID",
            "MuMu 安装目录必须是普通非链接目录",
            false,
        )
        .field("mumuInstallDirectory"));
    }
    let installation_directory = fs::canonicalize(installation_directory).map_err(|error| {
        CommandError::new(
            "MUMU_INSTALL_DIRECTORY_INVALID",
            format!("无法规范化 MuMu 安装目录：{error}"),
            false,
        )
        .field("mumuInstallDirectory")
    })?;
    let candidates = [
        installation_directory.join("mumu-cli.exe"),
        installation_directory.join("nx_main/mumu-cli.exe"),
        installation_directory.join("shell/mumu-cli.exe"),
        installation_directory.join("MuMuPlayer/nx_main/mumu-cli.exe"),
        installation_directory.join("MuMuPlayer-12.0/shell/mumu-cli.exe"),
    ];
    for candidate in &candidates {
        if !candidate.is_file() {
            continue;
        }
        let cli_path = canonical_mumu_cli(candidate.clone())?;
        if cli_path.starts_with(&installation_directory) {
            return Ok(cli_path);
        }
    }
    Err(CommandError::new(
        "MUMU_CLI_NOT_FOUND_IN_DIRECTORY",
        format!(
            "所选目录中没有受支持的 mumu-cli.exe。已检查：{}",
            candidates
                .iter()
                .map(|path| path.to_string_lossy())
                .collect::<Vec<_>>()
                .join("；")
        ),
        false,
    )
    .field("mumuInstallDirectory"))
}

fn canonical_mumu_cli(path: PathBuf) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(&path).map_err(|error| {
        CommandError::new(
            "MUMU_CLI_INVALID",
            format!("无法检查 MuMu CLI：{error}"),
            false,
        )
    })?;
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(CommandError::new(
            "MUMU_CLI_INVALID",
            "MuMu CLI 必须是普通非符号链接文件",
            false,
        ));
    }
    fs::canonicalize(&path).map_err(|error| {
        CommandError::new(
            "MUMU_CLI_INVALID",
            format!("无法规范化 MuMu CLI：{error}"),
            false,
        )
    })
}

fn is_link_like(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;

        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn parse_device_list(value: &str) -> Result<MumuDeviceList, CommandError> {
    let response = serde_json::from_str::<CliInfoResponse>(value).map_err(|error| {
        CommandError::new(
            "MUMU_DEVICE_DISCOVERY_FAILED",
            format!("MuMu CLI 返回的实例清单不是有效 JSON：{error}"),
            true,
        )
    })?;
    let instances = match response {
        CliInfoResponse::Instances(instances) => instances,
        CliInfoResponse::Instance(instance) => {
            BTreeMap::from([(instance.index.clone(), instance)])
        }
    };
    let mut devices = Vec::with_capacity(instances.len());
    for (key, instance) in instances {
        if key != instance.index
            || instance.index.is_empty()
            || instance.index.len() > 5
            || !instance.index.bytes().all(|byte| byte.is_ascii_digit())
            || instance.created_timestamp == 0
        {
            return Err(CommandError::new(
                "MUMU_DEVICE_DISCOVERY_FAILED",
                "MuMu CLI 返回了无法建立稳定身份的实例",
                true,
            ));
        }
        let instance_index = instance.index.parse::<u32>().map_err(|_| {
            CommandError::new(
                "MUMU_DEVICE_DISCOVERY_FAILED",
                "MuMu 实例索引超出支持范围",
                true,
            )
        })?;
        let name = sanitized_label(&instance.name, "MuMu 实例名称", 120)?;
        let android_version = sanitized_label(&instance.android_version, "Android 版本", 32)?;
        let state = if instance.error_code != 0 {
            MumuDeviceState::Unavailable
        } else if instance.is_android_started {
            MumuDeviceState::Ready
        } else if instance.is_process_started {
            MumuDeviceState::Starting
        } else {
            MumuDeviceState::Stopped
        };
        devices.push(MumuDeviceDescriptor {
            target_id: format!("mumu:{instance_index}:{}", instance.created_timestamp),
            instance_index,
            name,
            android_version,
            state,
            error_code: instance.error_code,
        });
    }
    devices.sort_by_key(|device| device.instance_index);
    Ok(MumuDeviceList { devices })
}

fn wait_until_android_ready<Cancel>(
    plan: &MumuAcceptancePlan,
    index: &str,
    is_canceled: &Cancel,
) -> Result<(), CommandError>
where
    Cancel: Fn() -> bool,
{
    let deadline = Instant::now() + ANDROID_BOOT_TIMEOUT;
    loop {
        if is_canceled() {
            return Err(operation_canceled());
        }
        let output = run_process(
            &plan.cli_path,
            &["info", "-v", index],
            CLI_QUERY_TIMEOUT,
            is_canceled,
        )?;
        ensure_cli_success("读取 MuMu 启动状态", &output)?;
        let devices = parse_device_list(&output.stdout)?.devices;
        let current = devices
            .into_iter()
            .find(|device| device.target_id == plan.target.target_id)
            .ok_or_else(|| {
                CommandError::new("MUMU_TARGET_STALE", "MuMu 实例在启动期间被删除或替换", true)
            })?;
        match current.state {
            MumuDeviceState::Ready => return Ok(()),
            MumuDeviceState::Unavailable => {
                return Err(CommandError::new(
                    "MUMU_TARGET_UNAVAILABLE",
                    format!("MuMu 实例启动失败，错误码 {}", current.error_code),
                    true,
                ));
            }
            MumuDeviceState::Stopped | MumuDeviceState::Starting => {}
        }
        if Instant::now() >= deadline {
            return Err(CommandError::new(
                "MUMU_BOOT_TIMEOUT",
                "MuMu Android 运行环境未在 150 秒内就绪",
                true,
            ));
        }
        cancellable_sleep(POLL_INTERVAL, is_canceled)?;
    }
}

fn force_stop_package<Cancel>(
    plan: &MumuAcceptancePlan,
    index: &str,
    is_canceled: &Cancel,
) -> Result<(), CommandError>
where
    Cancel: Fn() -> bool,
{
    let output = run_adb_command(
        plan,
        index,
        &format!("am force-stop {}", plan.package_name),
        CLI_CONTROL_TIMEOUT,
        is_canceled,
    )?;
    ensure_cli_success("停止 WC2 应用", &output)?;
    cancellable_sleep(Duration::from_millis(500), is_canceled)
}

fn wait_for_foreground<Cancel>(
    plan: &MumuAcceptancePlan,
    index: &str,
    is_canceled: &Cancel,
) -> Result<String, CommandError>
where
    Cancel: Fn() -> bool,
{
    let deadline = Instant::now() + COLD_START_TIMEOUT;
    loop {
        let pid = package_pid(plan, index, is_canceled)?;
        let foreground = foreground_state(plan, index, is_canceled)?;
        if let Some(pid) = pid.filter(|_| is_package_foreground(&foreground, &plan.package_name)) {
            return Ok(pid);
        }
        if Instant::now() >= deadline {
            return Err(CommandError::new(
                "MUMU_COLD_START_FAILED",
                "WC2 未在 30 秒内进入前台运行状态",
                true,
            ));
        }
        cancellable_sleep(POLL_INTERVAL, is_canceled)?;
    }
}

fn monitor_foreground_for<Cancel>(
    plan: &MumuAcceptancePlan,
    index: &str,
    duration: Duration,
    label: &str,
    is_canceled: &Cancel,
) -> Result<(), CommandError>
where
    Cancel: Fn() -> bool,
{
    let started = Instant::now();
    loop {
        let pid = package_pid(plan, index, is_canceled)?;
        let foreground = foreground_state(plan, index, is_canceled)?;
        if pid.is_none() || !is_package_foreground(&foreground, &plan.package_name) {
            return Err(CommandError::new(
                "MUMU_FOREGROUND_MONITOR_FAILED",
                format!("WC2 在{label}内退出或离开前台"),
                true,
            ));
        }
        let elapsed = started.elapsed();
        if elapsed >= duration {
            return Ok(());
        }
        cancellable_sleep(
            POLL_INTERVAL.min(duration.saturating_sub(elapsed)),
            is_canceled,
        )?;
    }
}

fn package_pid<Cancel>(
    plan: &MumuAcceptancePlan,
    index: &str,
    is_canceled: &Cancel,
) -> Result<Option<String>, CommandError>
where
    Cancel: Fn() -> bool,
{
    let output = run_adb_command(
        plan,
        index,
        &format!("pidof {}", plan.package_name),
        CLI_CONTROL_TIMEOUT,
        is_canceled,
    )?;
    if !output.status.success() {
        return Ok(None);
    }
    let pid = output.stdout.trim();
    if pid.is_empty() {
        return Ok(None);
    }
    if !pid
        .bytes()
        .all(|byte| byte.is_ascii_digit() || byte.is_ascii_whitespace())
    {
        return Err(CommandError::new(
            "MUMU_RUNTIME_STATE_INVALID",
            "MuMu 返回了无效的应用进程 ID",
            true,
        ));
    }
    Ok(Some(
        pid.split_whitespace().next().unwrap_or_default().into(),
    ))
}

fn foreground_state<Cancel>(
    plan: &MumuAcceptancePlan,
    index: &str,
    is_canceled: &Cancel,
) -> Result<String, CommandError>
where
    Cancel: Fn() -> bool,
{
    let output = run_adb_command(
        plan,
        index,
        "dumpsys activity activities",
        CLI_CONTROL_TIMEOUT,
        is_canceled,
    )?;
    ensure_cli_success("读取 MuMu 前台 Activity", &output)?;
    Ok(output.stdout)
}

fn is_package_foreground(output: &str, package_name: &str) -> bool {
    output.lines().any(|line| {
        let lowercase = line.to_ascii_lowercase();
        (lowercase.contains("mresumedactivity")
            || lowercase.contains("topresumedactivity")
            || lowercase.contains("resumedactivity"))
            && line.contains(package_name)
    })
}

fn simulation_target_plan(
    plan: &MumuSimulationPlan,
    target: &MumuDeviceDescriptor,
) -> MumuAcceptancePlan {
    MumuAcceptancePlan {
        cli_path: plan.cli_path.clone(),
        project_root: plan.project_root.clone(),
        target: target.clone(),
        package_name: SIMULATION_PACKAGE_NAME.into(),
        report_path: plan.project_root.join("build/reports/simulation-unused.json"),
    }
}

fn simulation_progress(
    worker_index: usize,
    target: &MumuDeviceDescriptor,
    state: &str,
    message: &str,
) -> MumuSimulationProgress {
    MumuSimulationProgress {
        worker_index: worker_index.min(u16::MAX as usize) as u16,
        target_id: target.target_id.clone(),
        name: target.name.clone(),
        state: state.into(),
        message: message.into(),
    }
}

fn validate_simulation_run_request(
    request: &MumuSimulationRunRequest,
) -> Result<(), CommandError> {
    let safe_identity = |value: &str, maximum: usize| {
        !value.is_empty()
            && value.len() <= maximum
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    };
    if !safe_identity(&request.run_id, 96) {
        return Err(CommandError::new(
            "SIMULATION_RUN_ID_INVALID",
            "MuMu 推演 runId 含有不安全字符",
            false,
        ));
    }
    if !is_safe_extra_text(&request.scenario_resource_id, 512) {
        return Err(CommandError::new(
            "SIMULATION_SCENARIO_ID_INVALID",
            "MuMu 推演剧本资源身份无效",
            false,
        ));
    }
    if !is_safe_android_asset_path(&request.scenario_asset_path) {
        return Err(CommandError::new(
            "SIMULATION_SCENARIO_PATH_INVALID",
            "MuMu 推演场景资源路径不安全",
            false,
        ));
    }
    if !matches!(request.scenario_mode.as_str(), "conquest" | "battle")
        || !matches!(
            request.choice_policy.as_str(),
            "engineDefault" | "firstAvailable" | "seededRandom"
        )
        || request.seed.parse::<u64>().is_err()
        || request.max_rounds == 0
        || request.timeout_seconds < 5
        || request.heartbeat_timeout_seconds < 2
        || request.heartbeat_timeout_seconds > request.timeout_seconds
    {
        return Err(CommandError::new(
            "SIMULATION_REQUEST_INVALID",
            "MuMu 推演参数不符合协议限制",
            false,
        ));
    }
    Ok(())
}

fn is_safe_android_asset_path(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 512
        && !value.starts_with('/')
        && !value.contains('\\')
        && !value.chars().any(char::is_control)
        && value
            .split('/')
            .all(|component| !component.is_empty() && component != "." && component != "..")
}

fn is_safe_extra_text(value: &str, maximum: usize) -> bool {
    !value.trim().is_empty()
        && value.len() <= maximum
        && !value.chars().any(char::is_control)
}

fn android_shell_quote(value: &str) -> String {
    let mut quoted = String::with_capacity(value.len() + 2);
    quoted.push('\'');
    for character in value.chars() {
        if character == '\'' {
            quoted.push_str("'\\''");
        } else {
            quoted.push(character);
        }
    }
    quoted.push('\'');
    quoted
}

fn run_adb_command<Cancel>(
    plan: &MumuAcceptancePlan,
    index: &str,
    command: &str,
    timeout: Duration,
    is_canceled: &Cancel,
) -> Result<CapturedOutput, CommandError>
where
    Cancel: Fn() -> bool,
{
    let shell_command = adb_shell_command(command);
    run_process(
        &plan.cli_path,
        &["adb", "-v", index, "-c", &shell_command],
        timeout,
        is_canceled,
    )
}

fn adb_shell_command(command: &str) -> String {
    format!("shell {command}")
}

fn run_process<Cancel>(
    executable: &Path,
    arguments: &[&str],
    timeout: Duration,
    is_canceled: &Cancel,
) -> Result<CapturedOutput, CommandError>
where
    Cancel: Fn() -> bool,
{
    if is_canceled() {
        return Err(operation_canceled());
    }
    let mut command = Command::new(executable);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    configure_hidden_process(&mut command);
    let mut child = command.spawn().map_err(|error| {
        CommandError::new(
            "MUMU_PROCESS_SPAWN_FAILED",
            format!("无法启动 MuMu CLI：{error}"),
            true,
        )
    })?;
    let stdout_reader = child.stdout.take().map(spawn_capture_reader);
    let stderr_reader = child.stderr.take().map(spawn_capture_reader);
    let deadline = Instant::now() + timeout;
    let status = loop {
        if is_canceled() {
            terminate_process_tree(&mut child);
            join_capture_reader(stdout_reader)?;
            join_capture_reader(stderr_reader)?;
            return Err(operation_canceled());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(50));
            }
            Ok(None) => {
                terminate_process_tree(&mut child);
                join_capture_reader(stdout_reader)?;
                join_capture_reader(stderr_reader)?;
                return Err(CommandError::new(
                    "MUMU_PROCESS_TIMEOUT",
                    format!("MuMu CLI 操作超过 {} 秒时限", timeout.as_secs()),
                    true,
                ));
            }
            Err(error) => {
                terminate_process_tree(&mut child);
                join_capture_reader(stdout_reader)?;
                join_capture_reader(stderr_reader)?;
                return Err(CommandError::new(
                    "MUMU_PROCESS_WAIT_FAILED",
                    format!("无法读取 MuMu CLI 状态：{error}"),
                    true,
                ));
            }
        }
    };
    let stdout = join_capture_reader(stdout_reader)?;
    let stderr = join_capture_reader(stderr_reader)?;
    if stdout.overflowed || stderr.overflowed {
        return Err(CommandError::new(
            "MUMU_PROCESS_OUTPUT_TOO_LARGE",
            "MuMu CLI 单次输出超过 4 MiB 安全上限",
            false,
        ));
    }
    let stdout_text = sanitize_output(&stdout.bytes);
    let stderr_text = sanitize_output(&stderr.bytes);
    Ok(CapturedOutput {
        status,
        stdout: stdout_text,
        stdout_bytes: stdout.bytes,
        stderr: stderr_text,
    })
}

fn spawn_capture_reader<R: Read + Send + 'static>(
    mut stream: R,
) -> thread::JoinHandle<Result<CapturedStream, std::io::Error>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let mut buffer = [0_u8; 8 * 1024];
        let mut overflowed = false;
        loop {
            let read = stream.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            let remaining = MAX_CLI_OUTPUT_BYTES.saturating_sub(bytes.len());
            let retained = remaining.min(read);
            bytes.extend_from_slice(&buffer[..retained]);
            overflowed |= retained < read;
        }
        Ok(CapturedStream { bytes, overflowed })
    })
}

fn join_capture_reader(
    reader: Option<thread::JoinHandle<Result<CapturedStream, std::io::Error>>>,
) -> Result<CapturedStream, CommandError> {
    let Some(reader) = reader else {
        return Ok(CapturedStream {
            bytes: Vec::new(),
            overflowed: false,
        });
    };
    reader
        .join()
        .map_err(|_| CommandError::internal("MuMu CLI 输出读取线程异常终止"))?
        .map_err(|error| {
            CommandError::new(
                "MUMU_PROCESS_OUTPUT_FAILED",
                format!("无法读取 MuMu CLI 输出：{error}"),
                true,
            )
        })
}

fn ensure_cli_success(label: &str, output: &CapturedOutput) -> Result<(), CommandError> {
    if output.status.success() {
        return Ok(());
    }
    Err(CommandError::new(
        "MUMU_COMMAND_FAILED",
        match output.status.code() {
            Some(code) => format!("{label}失败，MuMu CLI 退出码 {code}"),
            None => format!("{label}被外部信号终止"),
        },
        true,
    )
    .details(json!({
        "stdoutTail": tail_lines(&output.stdout, 40),
        "stderrTail": tail_lines(&output.stderr, 40),
    })))
}

fn is_update_signature_incompatible(output: &CapturedOutput) -> bool {
    let combined = format!("{}\n{}", output.stdout, output.stderr).to_ascii_lowercase();
    combined.contains("install_failed_update_incompatible")
        || combined.contains("signatures do not match")
}

fn fatal_log_patterns(log: &str, package_name: &str, process_ids: &[String]) -> Vec<&'static str> {
    let lines = log.lines().collect::<Vec<_>>();
    [
        ("anr in ", "ANR"),
        ("fatal exception", "JAVA_FATAL"),
        ("fatal signal ", "NATIVE_FATAL_SIGNAL"),
    ]
    .into_iter()
    .filter_map(|(needle, code)| {
        lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.to_ascii_lowercase().contains(needle))
            .any(|(index, _)| {
                let start = index.saturating_sub(4);
                let end = (index + 5).min(lines.len());
                lines[start..end].iter().any(|line| {
                    line.contains(package_name) || process_ids.iter().any(|pid| line.contains(pid))
                })
            })
            .then_some(code)
    })
    .collect()
}

fn capture_acceptance_failure<Cancel: Fn() -> bool>(
    plan: &MumuAcceptancePlan,
    artifact: &BuildArtifact,
    index: &str,
    launch_pids: &[String],
    started_at_unix_ms: u128,
    mut error: CommandError,
    is_canceled: &Cancel,
) -> CommandError {
    let mut details = match error.details.take() {
        Some(serde_json::Value::Object(details)) => details,
        Some(value) => serde_json::Map::from_iter([("originalDetails".into(), value)]),
        None => serde_json::Map::new(),
    };
    details.insert("artifactPath".into(), json!(artifact.path.to_string_lossy()));
    let diagnostics = run_adb_command(plan, index, "logcat -d -v brief -t 2000", CLI_CONTROL_TIMEOUT, is_canceled)
        .and_then(|output| { ensure_cli_success("读取启动失败日志", &output)?; Ok(output) });
    match diagnostics {
        Ok(output) => {
            let patterns = fatal_log_patterns(&output.stdout, &plan.package_name, launch_pids);
            details.insert("logTail".into(), json!(tail_lines(&output.stdout, MAX_REPORT_LOG_LINES)));
            details.insert("patterns".into(), json!(patterns));
            let written = unix_time_ms().and_then(|completed| write_acceptance_report(plan, artifact,
                launch_pids, &output.stdout, &patterns, started_at_unix_ms, completed, Some(&error)));
            match written {
                Ok(()) => { details.insert("reportPath".into(), json!(plan.report_path.to_string_lossy())); },
                Err(issue) => { details.insert("reportIssue".into(), json!(issue.message)); },
            }
        },
        Err(issue) => { details.insert("logIssue".into(), json!(issue.message)); },
    }
    error.details = Some(serde_json::Value::Object(details));
    error
}

fn write_acceptance_report(
    plan: &MumuAcceptancePlan,
    artifact: &BuildArtifact,
    launch_pids: &[String],
    log: &str,
    fatal_patterns: &[&str],
    started_at_unix_ms: u128,
    completed_at_unix_ms: u128,
    failure: Option<&CommandError>,
) -> Result<(), CommandError> {
    if plan.report_path.exists() {
        return Err(CommandError::new(
            "MUMU_REPORT_EXISTS",
            "MuMu 验收报告已存在，拒绝覆盖同一操作的证据",
            false,
        ));
    }
    let report = json!({
        "protocol": "mumu-runtime-acceptance/v1",
        "target": {
            "targetId": plan.target.target_id,
            "instanceIndex": plan.target.instance_index,
            "name": plan.target.name,
            "androidVersion": plan.target.android_version,
        },
        "packageName": plan.package_name,
        "artifactPath": artifact.path.to_string_lossy(),
        "artifactBytes": artifact.bytes,
        "artifactSha256": artifact.sha256,
        "startedAtUnixMs": started_at_unix_ms,
        "completedAtUnixMs": completed_at_unix_ms,
        "coldStartPids": launch_pids,
        "coldStartStabilitySeconds": [MONITOR_DURATION.as_secs()],
        "foregroundMonitorSeconds": MONITOR_DURATION.as_secs(),
        "fatalPatterns": fatal_patterns,
        "passed": failure.is_none() && fatal_patterns.is_empty(),
        "failure": failure.map(|error| json!({ "code": error.code, "message": error.message })),
        "logTail": tail_lines(log, MAX_REPORT_LOG_LINES),
    });
    let bytes = serde_json::to_vec_pretty(&report)
        .map_err(|error| CommandError::internal(format!("无法编码 MuMu 验收报告：{error}")))?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&plan.report_path)
        .map_err(|error| {
            CommandError::new(
                "MUMU_REPORT_WRITE_FAILED",
                format!("无法创建 MuMu 验收报告：{error}"),
                true,
            )
        })?;
    file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(|error| {
            CommandError::new(
                "MUMU_REPORT_WRITE_FAILED",
                format!("无法持久化 MuMu 验收报告：{error}"),
                true,
            )
        })
}

fn unix_time_ms() -> Result<u128, CommandError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .map_err(|_| CommandError::internal("系统时间早于 Unix epoch，无法记录 MuMu 验收时间"))
}

fn prepare_report_root(project_root: &Path) -> Result<PathBuf, CommandError> {
    let report_root = project_root.join(".conquering-editor-reports");
    match fs::symlink_metadata(&report_root) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            return Err(CommandError::new(
                "UNSAFE_PATH",
                "MuMu 验收报告目录必须是工程内非符号链接目录",
                false,
            ));
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir(&report_root).map_err(|error| {
                CommandError::new(
                    "MUMU_REPORT_WRITE_FAILED",
                    format!("无法创建 MuMu 验收报告目录：{error}"),
                    true,
                )
            })?;
        }
        Err(error) => {
            return Err(CommandError::new(
                "MUMU_REPORT_WRITE_FAILED",
                format!("无法检查 MuMu 验收报告目录：{error}"),
                true,
            ));
        }
    }
    let canonical = fs::canonicalize(&report_root).map_err(|error| {
        CommandError::new(
            "MUMU_REPORT_WRITE_FAILED",
            format!("无法规范化 MuMu 验收报告目录：{error}"),
            true,
        )
    })?;
    if !canonical.starts_with(project_root) {
        return Err(CommandError::new(
            "UNSAFE_PATH",
            "MuMu 验收报告目录越过 WC2 工程根",
            false,
        ));
    }
    Ok(canonical)
}

fn ensure_artifact_in_project(
    plan: &MumuAcceptancePlan,
    artifact: &BuildArtifact,
) -> Result<(), CommandError> {
    if artifact.path.starts_with(&plan.project_root) && artifact.path.is_file() {
        return Ok(());
    }
    Err(CommandError::new(
        "UNSAFE_PATH",
        "待安装 APK 不在当前 WC2 工程内",
        false,
    ))
}

fn validate_package_name(value: &str) -> Result<(), CommandError> {
    let parts = value.split('.').collect::<Vec<_>>();
    if value.is_empty()
        || value.len() > 255
        || parts.len() < 2
        || parts.iter().any(|part| {
            part.is_empty()
                || !part.as_bytes()[0].is_ascii_alphabetic()
                || !part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        })
    {
        return Err(CommandError::new(
            "INVALID_BUILD_IDENTITY",
            "APK 包名不符合 Android applicationId 约束",
            false,
        ));
    }
    Ok(())
}

fn validate_target_id(value: &str) -> Result<(), CommandError> {
    let parts = value.split(':').collect::<Vec<_>>();
    if value.len() > 32
        || parts.len() != 3
        || parts[0] != "mumu"
        || parts[1].is_empty()
        || parts[1].len() > 5
        || !parts[1].bytes().all(|byte| byte.is_ascii_digit())
        || parts[2].is_empty()
        || parts[2].len() > 20
        || parts[2].starts_with('0')
        || !parts[2].bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(CommandError::new(
            "INVALID_COMMAND",
            "MuMu 目标 ID 不符合稳定实例身份约束",
            false,
        )
        .field("mumuTargetId"));
    }
    Ok(())
}

fn validate_operation_id(value: &str) -> Result<(), CommandError> {
    if value.is_empty()
        || value.len() > 96
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(CommandError::new(
            "INVALID_COMMAND",
            "MuMu 验收 operation ID 不符合安全文件名约束",
            false,
        ));
    }
    Ok(())
}

fn sanitized_label(value: &str, label: &str, max_chars: usize) -> Result<String, CommandError> {
    let trimmed = value.trim();
    if trimmed.is_empty()
        || trimmed.chars().count() > max_chars
        || trimmed.chars().any(char::is_control)
    {
        return Err(CommandError::new(
            "MUMU_DEVICE_DISCOVERY_FAILED",
            format!("MuMu CLI 返回了无效的{label}"),
            true,
        ));
    }
    Ok(trimmed.to_owned())
}

fn sanitize_output(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .chars()
        .filter(|character| !character.is_control() || matches!(character, '\n' | '\r' | '\t'))
        .collect()
}

fn tail_lines(value: &str, limit: usize) -> Vec<String> {
    let lines = value.lines().collect::<Vec<_>>();
    lines[lines.len().saturating_sub(limit)..]
        .iter()
        .map(|line| line.chars().take(4_000).collect())
        .collect()
}

fn emit_progress<Progress, const N: usize>(
    on_progress: &mut Progress,
    phase: &'static str,
    completed: u64,
    message: &str,
    message_key: &'static str,
    params: [(&str, String); N],
) where
    Progress: FnMut(BuildProgressUpdate),
{
    on_progress(BuildProgressUpdate {
        phase,
        completed,
        total: MUMU_ACCEPTANCE_TOTAL_STEPS,
        message: message.into(),
        message_key: Some(message_key),
        message_params: params
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    });
}

fn cancellable_sleep<Cancel>(duration: Duration, is_canceled: &Cancel) -> Result<(), CommandError>
where
    Cancel: Fn() -> bool,
{
    let deadline = Instant::now() + duration;
    while Instant::now() < deadline {
        if is_canceled() {
            return Err(operation_canceled());
        }
        thread::sleep(
            Duration::from_millis(50).min(deadline.saturating_duration_since(Instant::now())),
        );
    }
    Ok(())
}
