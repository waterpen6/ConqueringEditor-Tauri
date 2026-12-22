use std::fs::{self, File};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::io_util::{is_link_like, unix_time_ms, write_json_atomic};
use crate::protocol::{SimulationJobState, SIMULATION_PROTOCOL};
use crate::snapshot::PreparedJob;
use crate::SimulationError;

pub(crate) const ACTIVE_JOB_POINTER_FILE: &str = "active-job.json";
pub(crate) const EVENT_JOURNAL_FILE: &str = "events.ndjson";
const RUN_CHECKPOINT_FILE: &str = "checkpoint.json";

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ActiveJobPointer {
    protocol: String,
    job_id: String,
    updated_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RunCheckpoint {
    pub(crate) protocol: String,
    pub(crate) run_id: String,
    pub(crate) run_index: u32,
    pub(crate) worker_index: u16,
    pub(crate) state: SimulationJobState,
    pub(crate) elapsed_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) error_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) message: Option<String>,
}

pub(crate) fn write_active_job_pointer(
    jobs_root: &Path,
    job_id: &str,
) -> Result<(), SimulationError> {
    fs::create_dir_all(jobs_root)
        .map_err(|error| SimulationError::io("无法创建推演作业根目录", error))?;
    write_json_atomic(
        &jobs_root.join(ACTIVE_JOB_POINTER_FILE),
        &ActiveJobPointer {
            protocol: SIMULATION_PROTOCOL.into(),
            job_id: job_id.into(),
            updated_at_ms: unix_time_ms(),
        },
        "无法写入活动推演作业指针",
    )
}

pub(crate) fn read_active_job_pointer(
    jobs_root: &Path,
) -> Result<Option<String>, SimulationError> {
    let path = jobs_root.join(ACTIVE_JOB_POINTER_FILE);
    if !path.exists() {
        return Ok(None);
    }
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| SimulationError::io("无法读取活动推演作业指针", error))?;
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(SimulationError::new(
            "SIMULATION_RECOVERY_POINTER_INVALID",
            "活动推演作业指针必须是普通文件",
            false,
        ));
    }
    let pointer: ActiveJobPointer = serde_json::from_reader(
        File::open(&path)
            .map_err(|error| SimulationError::io("无法打开活动推演作业指针", error))?,
    )
    .map_err(|error| {
        SimulationError::new(
            "SIMULATION_RECOVERY_POINTER_INVALID",
            format!("活动推演作业指针无效：{error}"),
            false,
        )
    })?;
    if pointer.protocol != SIMULATION_PROTOCOL {
        return Err(SimulationError::new(
            "SIMULATION_RECOVERY_PROTOCOL_MISMATCH",
            "活动推演作业指针协议与当前编辑器不兼容",
            false,
        ));
    }
    Ok(Some(pointer.job_id))
}

pub(crate) fn clear_active_job_pointer(
    jobs_root: &Path,
    job_id: &str,
) -> Result<(), SimulationError> {
    let Some(active_job_id) = read_active_job_pointer(jobs_root)? else {
        return Ok(());
    };
    if active_job_id != job_id {
        return Ok(());
    }
    fs::remove_file(jobs_root.join(ACTIVE_JOB_POINTER_FILE))
        .map_err(|error| SimulationError::io("无法清除活动推演作业指针", error))
}

pub(crate) fn persist_run_checkpoint(
    run_directory: &Path,
    checkpoint: &RunCheckpoint,
) -> Result<(), SimulationError> {
    fs::create_dir_all(run_directory)
        .map_err(|error| SimulationError::io("无法创建单轮推演结果目录", error))?;
    write_json_atomic(
        &run_directory.join(RUN_CHECKPOINT_FILE),
        checkpoint,
        "无法写入单轮推演恢复检查点",
    )
}

pub(crate) fn load_run_checkpoints(
    prepared: &PreparedJob,
    job_id: &str,
) -> Result<Vec<Option<RunCheckpoint>>, SimulationError> {
    let mut checkpoints = vec![None; prepared.request.run_count as usize];
    for run_index in 0..prepared.request.run_count {
        let run_number = run_index + 1;
        let run_directory = prepared
            .job_directory
            .join("runs")
            .join(format!("{run_number:05}"));
        let path = run_directory.join(RUN_CHECKPOINT_FILE);
        if !path.exists() {
            continue;
        }
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| SimulationError::io("无法读取单轮推演恢复检查点", error))?;
        if is_link_like(&metadata) || !metadata.is_file() {
            return Err(SimulationError::new(
                "SIMULATION_CHECKPOINT_INVALID",
                format!("第 {run_number} 轮恢复检查点不是普通文件"),
                false,
            ));
        }
        let checkpoint: RunCheckpoint = serde_json::from_reader(
            File::open(&path)
                .map_err(|error| SimulationError::io("无法打开单轮推演恢复检查点", error))?,
        )
        .map_err(|error| {
            SimulationError::new(
                "SIMULATION_CHECKPOINT_INVALID",
                format!("第 {run_number} 轮恢复检查点无效：{error}"),
                false,
            )
        })?;
        let expected_run_id = format!("{job_id}-run-{run_number:05}");
        if checkpoint.protocol != SIMULATION_PROTOCOL
            || checkpoint.run_index != run_index
            || checkpoint.run_id != expected_run_id
            || checkpoint.worker_index >= prepared.request.concurrency
            || checkpoint.state == SimulationJobState::Partial
        {
            return Err(SimulationError::new(
                "SIMULATION_CHECKPOINT_INVALID",
                format!("第 {run_number} 轮恢复检查点身份或状态不一致"),
                false,
            ));
        }
        if checkpoint.state == SimulationJobState::Succeeded
            && !run_directory.join("events.ndjson").is_file()
        {
            return Err(SimulationError::new(
                "SIMULATION_CHECKPOINT_EVENTS_MISSING",
                format!("第 {run_number} 轮已完成但缺少引擎事件日志"),
                false,
            ));
        }
        checkpoints[run_index as usize] = Some(checkpoint);
    }
    Ok(checkpoints)
}
