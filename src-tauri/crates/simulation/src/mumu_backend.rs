use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};

use domain::CommandError;
use remake_build::{
    compute_simulation_worker_fingerprint, create_mumu_simulation_plan_in_installation,
    create_simulation_build_plan, prepare_mumu_simulation_devices, run_build_plan,
    run_mumu_simulation_instance, BuildArtifact, MumuSimulationPlan, MumuSimulationRunRequest,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::engine::validate_engine_event_line;
use crate::io_util::{unix_time_ms, write_json, write_json_atomic};
use crate::protocol::{
    EngineChoicePolicy, EngineRunResult, SimulationEventPayload, SimulationStartRequest,
    SIMULATION_PROTOCOL,
};
use crate::snapshot::PreparedJob;
use crate::supervisor::{EventSink, JobControl};
use crate::SimulationError;

#[derive(Clone)]
pub(crate) struct PreparedMumuBackend {
    pub(crate) plan: Arc<MumuSimulationPlan>,
    scenario_asset_path: Arc<str>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkerCacheManifest {
    protocol: String,
    build_fingerprint: String,
    apk_sha256: String,
    apk_bytes: u64,
    generated_at_ms: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MumuLifecycleManifest {
    protocol: String,
    shutdown_target_ids: Vec<String>,
}

pub(crate) fn prepare_mumu_backend(
    prepared: &PreparedJob,
    cache_root: &Path,
    build_gate: &Mutex<()>,
    control: &Arc<JobControl>,
    sink: &EventSink,
) -> Result<PreparedMumuBackend, SimulationError> {
    let build_fingerprint = compute_simulation_worker_fingerprint(
        Path::new(&prepared.request.project_root),
        &prepared.asset_fingerprint,
    )
    .map_err(command_error)?;
    control.emit(
        sink,
        SimulationEventPayload::PipelineProgress {
            stage: "snapshotReady".into(),
            completed: 1,
            total: 4,
            message: "当前 MOD 已冻结并生成内容指纹".into(),
            build_fingerprint: Some(build_fingerprint.clone()),
            apk_sha256: None,
            cache_hit: None,
        },
    );
    let installation_directory = prepared
        .request
        .mumu_install_directory
        .as_deref()
        .ok_or_else(|| {
            SimulationError::new(
                "SIMULATION_MUMU_INSTALL_DIRECTORY_REQUIRED",
                "MuMu 推演缺少用户配置的安装目录",
                false,
            )
        })?;
    let mut plan = create_mumu_simulation_plan_in_installation(
        Path::new(&prepared.request.project_root),
        Path::new(installation_directory),
        &prepared.request.mumu_target_ids[..usize::from(prepared.request.concurrency)],
    )
    .map_err(command_error)?;
    preserve_mumu_lifecycle(prepared, &mut plan)?;
    let plan = Arc::new(plan);
    let artifact = prepare_cached_worker(
        prepared,
        cache_root,
        build_gate,
        &build_fingerprint,
        control,
        sink,
    )?;
    control.register_mumu_plan(Arc::clone(&plan));
    let device_preparation = prepare_mumu_simulation_devices(
        &plan,
        &artifact,
        &build_fingerprint,
        &|| control.is_canceled(),
        |progress| {
            control.emit(
                sink,
                SimulationEventPayload::DeviceState {
                    worker_index: progress.worker_index,
                    target_id: progress.target_id,
                    name: progress.name,
                    state: progress.state,
                    message: progress.message,
                },
            );
        },
    )
    .map_err(command_error);
    if let Err(error) = device_preparation {
        remake_build::stop_mumu_simulation_devices(&plan);
        control.unregister_mumu_plan();
        return Err(error);
    }
    control.emit(
        sink,
        SimulationEventPayload::PipelineProgress {
            stage: "devicesReady".into(),
            completed: 4,
            total: 4,
            message: "推演 APK 与 MuMu 实例已就绪".into(),
            build_fingerprint: Some(build_fingerprint.clone()),
            apk_sha256: Some(artifact.sha256.clone()),
            cache_hit: None,
        },
    );
    Ok(PreparedMumuBackend {
        plan,
        scenario_asset_path: Arc::from(prepared.scenario_asset_relative.as_str()),
    })
}

fn preserve_mumu_lifecycle(
    prepared: &PreparedJob,
    plan: &mut MumuSimulationPlan,
) -> Result<(), SimulationError> {
    let path = prepared.job_directory.join("mumu-lifecycle.json");
    let shutdown_target_ids = if path.is_file() {
        let manifest: MumuLifecycleManifest = serde_json::from_reader(
            File::open(&path)
                .map_err(|error| SimulationError::io("无法读取 MuMu 生命周期清单", error))?,
        )
        .map_err(|error| {
            SimulationError::new(
                "SIMULATION_MUMU_LIFECYCLE_INVALID",
                format!("MuMu 生命周期清单无效：{error}"),
                false,
            )
        })?;
        if manifest.protocol != SIMULATION_PROTOCOL {
            return Err(SimulationError::new(
                "SIMULATION_RECOVERY_PROTOCOL_MISMATCH",
                "MuMu 生命周期清单协议与当前编辑器不兼容",
                false,
            ));
        }
        manifest.shutdown_target_ids
    } else {
        let shutdown_target_ids = plan.shutdown_target_ids();
        write_json_atomic(
            &path,
            &MumuLifecycleManifest {
                protocol: SIMULATION_PROTOCOL.into(),
                shutdown_target_ids: shutdown_target_ids.clone(),
            },
            "无法写入 MuMu 生命周期清单",
        )?;
        shutdown_target_ids
    };
    plan.preserve_shutdown_targets(&shutdown_target_ids)
        .map_err(command_error)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn execute_mumu_instance(
    backend: &PreparedMumuBackend,
    control: &Arc<JobControl>,
    sink: &EventSink,
    request: &SimulationStartRequest,
    run_directory: &Path,
    run_id: &str,
    run_index: u32,
    worker_index: u16,
    seed: &str,
) -> Result<(), SimulationError> {
    fs::create_dir_all(run_directory)
        .map_err(|error| SimulationError::io("无法创建 MuMu 单轮结果目录", error))?;
    let mut event_file = File::create(run_directory.join("events.ndjson"))
        .map_err(|error| SimulationError::io("无法创建 MuMu 引擎事件日志", error))?;
    control.emit(
        sink,
        SimulationEventPayload::RunStarted {
            run_id: run_id.into(),
            run_index,
            seed: seed.into(),
            worker_index,
        },
    );
    let run_request = MumuSimulationRunRequest {
        run_id: run_id.into(),
        scenario_resource_id: request.scenario.resource_id.clone(),
        scenario_asset_path: backend.scenario_asset_path.to_string(),
        scenario_mode: request.scenario.mode.clone(),
        seed: seed.into(),
        max_rounds: request.max_rounds,
        choice_policy: choice_policy_name(request.choice_policy).into(),
        timeout_seconds: request.run_timeout_seconds,
        heartbeat_timeout_seconds: request.heartbeat_timeout_seconds,
    };
    let mut last_sequence = 0_u64;
    let mut event_count = 0_u64;
    let mut terminal_result = None;
    run_mumu_simulation_instance(
        &backend.plan,
        worker_index,
        &run_request,
        &|| control.is_canceled(),
        |line| {
            let (event, terminal) = validate_engine_event_line(
                line.as_bytes(),
                run_id,
                last_sequence,
                event_count,
                terminal_result.is_some(),
            )
            .map_err(simulation_command_error)?;
            event_file
                .write_all(line.as_bytes())
                .and_then(|_| event_file.write_all(b"\n"))
                .and_then(|_| event_file.flush())
                .map_err(|error| {
                    CommandError::new(
                        "SIMULATION_OUTPUT_WRITE_FAILED",
                        format!("无法持久化 MuMu 引擎事件：{error}"),
                        true,
                    )
                })?;
            last_sequence = event.sequence;
            event_count += 1;
            terminal_result = terminal;
            if event.event_type != "heartbeat" {
                control.emit(
                    sink,
                    SimulationEventPayload::EngineEvent { run_index, event },
                );
            }
            Ok(())
        },
    )
    .map_err(command_error)?;
    if event_count == 0 {
        return Err(SimulationError::new(
            "SIMULATION_EMPTY_OUTPUT",
            "MuMu 引擎未输出任何事件",
            false,
        ));
    }
    match terminal_result {
        Some(EngineRunResult::Completed | EngineRunResult::MaximumRoundsReached) => Ok(()),
        Some(EngineRunResult::Canceled) => Err(SimulationError::new(
            "SIMULATION_CANCELED",
            "MuMu 引擎报告本轮已取消",
            false,
        )),
        Some(EngineRunResult::LoadFailed) => Err(SimulationError::new(
            "SIMULATION_ENGINE_LOAD_FAILED",
            "MuMu 引擎无法载入场景或资源",
            false,
        )),
        Some(EngineRunResult::EngineFailed) => Err(SimulationError::new(
            "SIMULATION_ENGINE_FAILED",
            "MuMu 引擎报告内部运行失败",
            true,
        )),
        None => Err(SimulationError::new(
            "SIMULATION_TERMINAL_EVENT_MISSING",
            "MuMu 引擎未输出 runCompleted 终态事件",
            false,
        )),
    }
}

fn prepare_cached_worker(
    prepared: &PreparedJob,
    cache_root: &Path,
    build_gate: &Mutex<()>,
    build_fingerprint: &str,
    control: &Arc<JobControl>,
    sink: &EventSink,
) -> Result<BuildArtifact, SimulationError> {
    fs::create_dir_all(cache_root)
        .map_err(|error| SimulationError::io("无法创建推演 APK 缓存目录", error))?;
    let cache_directory = cache_root.join(build_fingerprint);
    let apk_path = cache_directory.join("remake-simulation.apk");
    let manifest_path = cache_directory.join("manifest.json");
    if let Some(artifact) = read_cached_artifact(&apk_path, &manifest_path, build_fingerprint)? {
        emit_cache_result(control, sink, build_fingerprint, &artifact, true);
        return Ok(artifact);
    }

    let _build_guard = build_gate.lock().map_err(|_| {
        SimulationError::new(
            "SIMULATION_BUILD_STATE_POISONED",
            "推演 APK 构建锁已损坏，必须重启编辑器",
            false,
        )
    })?;
    if let Some(artifact) = read_cached_artifact(&apk_path, &manifest_path, build_fingerprint)? {
        emit_cache_result(control, sink, build_fingerprint, &artifact, true);
        return Ok(artifact);
    }
    if control.is_canceled() {
        return Err(SimulationError::new(
            "SIMULATION_CANCELED",
            "推演在 APK 构建前已取消",
            false,
        ));
    }
    let environment_root = prepared.request.environment_root.as_deref().ok_or_else(|| {
        SimulationError::new(
            "SIMULATION_BUILD_ENVIRONMENT_REQUIRED",
            "推演 APK 需要构建，但作业未保存编辑器构建环境；请配置本地构建环境后重新开始推演",
            false,
        )
    })?;
    let plan = create_simulation_build_plan(
        Path::new(&prepared.request.project_root),
        Path::new(&prepared.request.asset_root),
        build_fingerprint,
        Path::new(environment_root),
    )
    .map_err(command_error)?;
    let built = run_build_plan(&plan, || control.is_canceled(), |progress| {
        control.emit(
            sink,
            SimulationEventPayload::PipelineProgress {
                stage: progress.phase.into(),
                completed: progress.completed.min(3),
                total: 4,
                message: progress.message,
                build_fingerprint: Some(build_fingerprint.into()),
                apk_sha256: None,
                cache_hit: Some(false),
            },
        );
    })
    .map_err(command_error)?;
    let verified_fingerprint = compute_simulation_worker_fingerprint(
        Path::new(&prepared.request.project_root),
        &prepared.asset_fingerprint,
    )
    .map_err(command_error)?;
    if verified_fingerprint != build_fingerprint {
        return Err(SimulationError::new(
            "SIMULATION_BUILD_INPUT_CHANGED",
            "WC2 Worker 源码在推演 APK 构建期间发生变化，请重试",
            true,
        ));
    }
    fs::create_dir_all(&cache_directory)
        .map_err(|error| SimulationError::io("无法创建内容寻址 APK 缓存", error))?;
    let temporary = cache_directory.join("remake-simulation.apk.partial");
    fs::copy(&built.path, &temporary)
        .map_err(|error| SimulationError::io("无法写入推演 APK 缓存", error))?;
    let copied_hash = sha256_file(&temporary)?;
    if copied_hash != built.sha256 {
        return Err(SimulationError::new(
            "SIMULATION_APK_CACHE_MISMATCH",
            "推演 APK 复制到缓存后哈希不一致",
            true,
        ));
    }
    if apk_path.exists() {
        fs::remove_file(&apk_path)
            .map_err(|error| SimulationError::io("无法替换失效的推演 APK 缓存", error))?;
    }
    fs::rename(&temporary, &apk_path)
        .map_err(|error| SimulationError::io("无法提交推演 APK 缓存", error))?;
    let bytes = fs::metadata(&apk_path)
        .map_err(|error| SimulationError::io("无法读取推演 APK 缓存大小", error))?
        .len();
    write_json(
        &manifest_path,
        &WorkerCacheManifest {
            protocol: SIMULATION_PROTOCOL.into(),
            build_fingerprint: build_fingerprint.into(),
            apk_sha256: copied_hash.clone(),
            apk_bytes: bytes,
            generated_at_ms: unix_time_ms(),
        },
        "无法写入推演 APK 缓存清单",
    )?;
    let artifact = BuildArtifact {
        path: apk_path,
        bytes,
        sha256: copied_hash,
        abis: vec!["armeabi-v7a".into(), "x86".into()],
        slimming_report: None,
        mumu_acceptance: None,
    };
    emit_cache_result(control, sink, build_fingerprint, &artifact, false);
    Ok(artifact)
}

fn read_cached_artifact(
    apk_path: &Path,
    manifest_path: &Path,
    fingerprint: &str,
) -> Result<Option<BuildArtifact>, SimulationError> {
    if !apk_path.is_file() || !manifest_path.is_file() {
        return Ok(None);
    }
    let manifest_file = File::open(manifest_path)
        .map_err(|error| SimulationError::io("无法读取推演 APK 缓存清单", error))?;
    let manifest: WorkerCacheManifest = match serde_json::from_reader(manifest_file) {
        Ok(manifest) => manifest,
        Err(_) => return Ok(None),
    };
    if manifest.protocol != SIMULATION_PROTOCOL || manifest.build_fingerprint != fingerprint {
        return Ok(None);
    }
    let metadata = fs::metadata(apk_path)
        .map_err(|error| SimulationError::io("无法读取推演 APK 缓存", error))?;
    if metadata.len() != manifest.apk_bytes || sha256_file(apk_path)? != manifest.apk_sha256 {
        return Ok(None);
    }
    Ok(Some(BuildArtifact {
        path: apk_path.to_path_buf(),
        bytes: manifest.apk_bytes,
        sha256: manifest.apk_sha256,
        abis: vec!["armeabi-v7a".into(), "x86".into()],
        slimming_report: None,
        mumu_acceptance: None,
    }))
}

fn emit_cache_result(
    control: &JobControl,
    sink: &EventSink,
    fingerprint: &str,
    artifact: &BuildArtifact,
    cache_hit: bool,
) {
    control.emit(
        sink,
        SimulationEventPayload::PipelineProgress {
            stage: if cache_hit { "cacheHit" } else { "apkBuilt" }.into(),
            completed: 3,
            total: 4,
            message: if cache_hit {
                "已复用内容完全一致的推演 APK"
            } else {
                "最新推演 APK 已生成并写入缓存"
            }
            .into(),
            build_fingerprint: Some(fingerprint.into()),
            apk_sha256: Some(artifact.sha256.clone()),
            cache_hit: Some(cache_hit),
        },
    );
}

fn choice_policy_name(policy: EngineChoicePolicy) -> &'static str {
    match policy {
        EngineChoicePolicy::EngineDefault => "engineDefault",
        EngineChoicePolicy::FirstAvailable => "firstAvailable",
        EngineChoicePolicy::SeededRandom => "seededRandom",
    }
}

fn sha256_file(path: &Path) -> Result<String, SimulationError> {
    let mut file = File::open(path)
        .map_err(|error| SimulationError::io("无法读取推演 APK 哈希", error))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|error| SimulationError::io("无法计算推演 APK 哈希", error))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    let bytes = hasher.finalize();
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    Ok(output)
}

fn command_error(error: CommandError) -> SimulationError {
    SimulationError::new(error.code, error.message, error.retryable)
}

fn simulation_command_error(error: SimulationError) -> CommandError {
    CommandError::new(error.code, error.message, error.retryable)
}
