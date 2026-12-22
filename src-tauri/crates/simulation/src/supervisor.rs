use std::collections::{HashMap, VecDeque};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, Weak};
use std::thread;
use std::time::Instant;

use crate::engine::{
    engine_candidates, execute_engine_instance, probe_executable, validate_capabilities,
    validate_engine_event_line, REQUIRED_ENGINE_EVENTS,
};
use crate::io_util::{canonical_directory, canonical_file, unix_time_ms, write_json};
use crate::mumu_backend::{
    execute_mumu_instance, prepare_mumu_backend, PreparedMumuBackend,
};
use crate::process_tree::ProcessTree;
use crate::protocol::{
    EngineAvailability, EngineCapabilities, EngineProbeRequest, SimulationAccepted,
    SimulationAttachment, SimulationBackend, SimulationEngineDevice, SimulationEngineStatus,
    SimulationEvent, SimulationEventPayload, SimulationJobState, SimulationStartRequest,
    ENGINE_PROTOCOL, SIMULATION_PROTOCOL,
};
use crate::recovery::{
    clear_active_job_pointer, load_run_checkpoints, persist_run_checkpoint,
    read_active_job_pointer, write_active_job_pointer, RunCheckpoint, EVENT_JOURNAL_FILE,
};
use crate::snapshot::{
    load_prepared_job, prepare_job, validate_start_request, PreparedJob, MAX_CONCURRENCY,
};
use crate::SimulationError;
mod retention;

pub(crate) type EventSink = Arc<dyn Fn(SimulationEvent) + Send + Sync + 'static>;
const MAX_RESUME_REPLAY_EVENTS: usize = 2_048;
const MAX_RESUME_REPLAY_BYTES: usize = 16 * 1024 * 1024;
const MAX_RESUME_EVENT_BYTES: usize = 2 * 1024 * 1024;
const MAX_CHECKPOINT_REPLAY_RUNS: usize = 64;
const MAX_CHECKPOINT_REPLAY_EVENTS_PER_RUN: usize = 2_048;
const MAX_CHECKPOINT_REPLAY_BYTES_PER_RUN: u64 = 16 * 1024 * 1024;
const MAX_CHECKPOINT_REPLAY_EVENTS_TOTAL: usize = 2_048;
const MAX_CHECKPOINT_REPLAY_BYTES_TOTAL: u64 = 16 * 1024 * 1024;

#[derive(Clone)]
pub struct SimulationSupervisor {
    inner: Arc<SupervisorInner>,
}

struct SupervisorInner {
    jobs_root: PathBuf,
    cache_root: PathBuf,
    start_gate: Mutex<()>,
    build_gate: Mutex<()>,
    jobs: Mutex<HashMap<String, Arc<JobControl>>>,
}

pub(crate) struct JobControl {
    job_id: String,
    accepted: SimulationAccepted,
    recovered_after_restart: bool,
    canceled: AtomicBool,
    journal_failed: AtomicBool,
    sequence: AtomicU64,
    event_gate: Mutex<()>,
    event_journal: Mutex<File>,
    event_journal_path: PathBuf,
    subscribers: Mutex<Vec<EventSink>>,
    active_processes: Mutex<HashMap<u32, Arc<ProcessTree>>>,
    active_mumu_plan: Mutex<Option<Arc<remake_build::MumuSimulationPlan>>>,
}

struct RunOutcome {
    state: SimulationJobState,
}

#[derive(Clone)]
enum ExecutionBackend {
    WindowsSidecar(Arc<PathBuf>),
    Mumu(PreparedMumuBackend),
}

impl SimulationSupervisor {
    pub fn new(jobs_root: PathBuf) -> Self {
        let cache_root = jobs_root
            .parent()
            .map(|parent| parent.join("simulation-worker-cache"))
            .unwrap_or_else(|| jobs_root.join("worker-cache"));
        Self {
            inner: Arc::new(SupervisorInner {
                jobs_root,
                cache_root,
                start_gate: Mutex::new(()),
                build_gate: Mutex::new(()),
                jobs: Mutex::new(HashMap::new()),
            }),
        }
    }

    pub fn probe_engine(
        &self,
        request: EngineProbeRequest,
    ) -> Result<SimulationEngineStatus, SimulationError> {
        let project_root = canonical_directory(&request.project_root, "WC2 工程根目录")?;
        if request.backend == SimulationBackend::Mumu {
            return Ok(probe_mumu_engine(
                &project_root,
                request.mumu_install_directory.as_deref(),
            ));
        }
        let suggested_parallelism = suggested_parallelism();
        let candidates = engine_candidates(&project_root, request.executable_path.as_deref());
        let existing = candidates.iter().find(|candidate| candidate.is_file());
        let Some(executable) = existing else {
            return Ok(SimulationEngineStatus {
                protocol: SIMULATION_PROTOCOL.into(),
                expected_engine_protocol: ENGINE_PROTOCOL.into(),
                backend: SimulationBackend::WindowsSidecar,
                availability: EngineAvailability::Missing,
                executable_path: request.executable_path,
                capabilities: None,
                suggested_parallelism,
                devices: Vec::new(),
                diagnostics: vec![format!(
                    "未发现无头引擎。已检查：{}",
                    candidates
                        .iter()
                        .map(|path| path.to_string_lossy())
                        .collect::<Vec<_>>()
                        .join("；")
                )],
            });
        };

        let executable = canonical_file(
            &executable.to_string_lossy(),
            "无头引擎可执行文件",
        )?;
        match probe_executable(&executable, &project_root) {
            Ok(capabilities) => {
                let compatibility = validate_capabilities(&capabilities, 1);
                Ok(SimulationEngineStatus {
                    protocol: SIMULATION_PROTOCOL.into(),
                    expected_engine_protocol: ENGINE_PROTOCOL.into(),
                    backend: SimulationBackend::WindowsSidecar,
                    availability: if compatibility.is_ok() {
                        EngineAvailability::Ready
                    } else {
                        EngineAvailability::Incompatible
                    },
                    executable_path: Some(executable.to_string_lossy().into_owned()),
                    diagnostics: compatibility
                        .err()
                        .map(|error| vec![error.message])
                        .unwrap_or_default(),
                    capabilities: Some(capabilities),
                    suggested_parallelism,
                    devices: Vec::new(),
                })
            }
            Err(error) => Ok(SimulationEngineStatus {
                protocol: SIMULATION_PROTOCOL.into(),
                expected_engine_protocol: ENGINE_PROTOCOL.into(),
                backend: SimulationBackend::WindowsSidecar,
                availability: EngineAvailability::Failed,
                executable_path: Some(executable.to_string_lossy().into_owned()),
                capabilities: None,
                suggested_parallelism,
                devices: Vec::new(),
                diagnostics: vec![error.message],
            }),
        }
    }

    pub fn start<F>(
        &self,
        job_id: String,
        request: SimulationStartRequest,
        on_event: F,
    ) -> Result<SimulationAccepted, SimulationError>
    where
        F: Fn(SimulationEvent) + Send + Sync + 'static,
    {
        validate_job_id(&job_id)?;
        validate_start_request(&request)?;
        let _start_guard = lock(&self.inner.start_gate, "推演作业启动门禁")?;
        {
            let jobs = lock(&self.inner.jobs, "推演作业注册表")?;
            if jobs.contains_key(&job_id) {
                return Err(SimulationError::new(
                    "SIMULATION_JOB_EXISTS",
                    format!("推演作业 {job_id} 已存在"),
                    false,
                ));
            }
            if !jobs.is_empty() {
                return Err(SimulationError::new(
                    "SIMULATION_JOB_BUSY",
                    "当前已有推演批次运行；同一编辑器进程一次只允许一个批次占用 MuMu 或引擎资源",
                    true,
                ));
            }
        }
        if let Some(active_job_id) = read_active_job_pointer(&self.inner.jobs_root)? {
            return Err(SimulationError::new(
                "SIMULATION_JOB_RECOVERY_REQUIRED",
                format!("推演作业 {active_job_id} 尚未恢复，不能启动新批次"),
                true,
            ));
        }
        let prepared = prepare_job(&self.inner.jobs_root, &job_id, request)?;
        if prepared.request.backend == SimulationBackend::WindowsSidecar {
            let executable = prepared.executable.as_deref().ok_or_else(|| {
                SimulationError::new(
                    "SIMULATION_EXECUTABLE_REQUIRED",
                    "Windows Sidecar 后端缺少无头引擎路径",
                    false,
                )
            })?;
            let capabilities =
                probe_executable(executable, Path::new(&prepared.request.project_root))?;
            validate_capabilities(&capabilities, prepared.request.concurrency)?;
            write_json(
                &prepared.job_directory.join("capabilities.json"),
                &capabilities,
                "无法写入引擎能力快照",
            )?;
        }

        let accepted = SimulationAccepted {
            protocol: SIMULATION_PROTOCOL.into(),
            job_id: job_id.clone(),
            run_count: prepared.request.run_count,
            concurrency: prepared.request.concurrency,
            result_directory: prepared.job_directory.to_string_lossy().into_owned(),
            build_fingerprint: None,
        };
        let control = Arc::new(create_job_control(accepted.clone(), false)?);
        {
            let mut jobs = lock(&self.inner.jobs, "推演作业注册表")?;
            jobs.insert(job_id.clone(), Arc::clone(&control));
        }
        if let Err(error) = write_active_job_pointer(&self.inner.jobs_root, &job_id) {
            if let Ok(mut jobs) = self.inner.jobs.lock() {
                jobs.remove(&job_id);
            }
            return Err(error);
        }
        let sink: EventSink = Arc::new(on_event);
        control.emit(
            &sink,
            SimulationEventPayload::JobQueued {
                run_count: accepted.run_count,
                concurrency: accepted.concurrency,
            },
        );

        if let Err(error) = spawn_job_thread(
            Arc::downgrade(&self.inner),
            Arc::clone(&control),
            prepared,
            sink,
            vec![None; accepted.run_count as usize],
        ) {
            if let Ok(mut jobs) = self.inner.jobs.lock() {
                jobs.remove(&job_id);
            }
            let _ = clear_active_job_pointer(&self.inner.jobs_root, &job_id);
            return Err(error);
        }

        Ok(accepted)
    }

    pub fn resume<F>(
        &self,
        after_sequence: u64,
        on_event: F,
    ) -> Result<Option<SimulationAttachment>, SimulationError>
    where
        F: Fn(SimulationEvent) + Send + Sync + 'static,
    {
        let _start_guard = lock(&self.inner.start_gate, "推演作业恢复门禁")?;
        let sink: EventSink = Arc::new(on_event);
        let active = {
            let jobs = lock(&self.inner.jobs, "推演作业注册表")?;
            jobs.values().next().cloned()
        };
        if let Some(control) = active {
            control.attach(after_sequence, sink)?;
            return Ok(Some(SimulationAttachment {
                accepted: control.accepted.clone(),
                recovered_after_restart: control.recovered_after_restart,
            }));
        }

        let Some(job_id) = read_active_job_pointer(&self.inner.jobs_root)? else {
            return Ok(None);
        };
        validate_job_id(&job_id)?;
        let prepared = load_prepared_job(&self.inner.jobs_root, &job_id)?;
        let checkpoints = load_run_checkpoints(&prepared, &job_id)?;
        let accepted = SimulationAccepted {
            protocol: SIMULATION_PROTOCOL.into(),
            job_id: job_id.clone(),
            run_count: prepared.request.run_count,
            concurrency: prepared.request.concurrency,
            result_directory: prepared.job_directory.to_string_lossy().into_owned(),
            build_fingerprint: None,
        };
        let control = Arc::new(create_job_control(accepted.clone(), true)?);
        {
            let mut jobs = lock(&self.inner.jobs, "推演作业注册表")?;
            jobs.insert(job_id.clone(), Arc::clone(&control));
        }
        control.emit(
            &sink,
            SimulationEventPayload::JobQueued {
                run_count: accepted.run_count,
                concurrency: accepted.concurrency,
            },
        );
        control.emit(
            &sink,
            SimulationEventPayload::PipelineProgress {
                stage: "jobRecovered".into(),
                completed: 0,
                total: 4,
                message: "已恢复上次中断的推演批次".into(),
                build_fingerprint: None,
                apk_sha256: None,
                cache_hit: None,
            },
        );
        if let Err(error) = replay_checkpoints(&control, &sink, &prepared, &checkpoints) {
            if let Ok(mut jobs) = self.inner.jobs.lock() {
                jobs.remove(&job_id);
            }
            return Err(error);
        }
        if let Err(error) = spawn_job_thread(
            Arc::downgrade(&self.inner),
            Arc::clone(&control),
            prepared,
            sink,
            checkpoints,
        ) {
            if let Ok(mut jobs) = self.inner.jobs.lock() {
                jobs.remove(&job_id);
            }
            return Err(error);
        }
        Ok(Some(SimulationAttachment {
            accepted,
            recovered_after_restart: true,
        }))
    }

    pub fn cancel(&self, job_id: &str) -> Result<bool, SimulationError> {
        let control = {
            let jobs = lock(&self.inner.jobs, "推演作业注册表")?;
            jobs.get(job_id).cloned()
        };
        let Some(control) = control else {
            return Ok(false);
        };
        control.cancel();
        clear_active_job_pointer(&self.inner.jobs_root, job_id)?;
        Ok(true)
    }

    pub fn is_running(&self, job_id: &str) -> bool {
        self.inner
            .jobs
            .lock()
            .is_ok_and(|jobs| jobs.contains_key(job_id))
    }
}

fn create_job_control(
    accepted: SimulationAccepted,
    recovered_after_restart: bool,
) -> Result<JobControl, SimulationError> {
    let event_journal_path = PathBuf::from(&accepted.result_directory).join(EVENT_JOURNAL_FILE);
    let event_journal = File::create(&event_journal_path)
        .map_err(|error| SimulationError::io("无法创建推演事件日志", error))?;
    Ok(JobControl {
        job_id: accepted.job_id.clone(),
        accepted,
        recovered_after_restart,
        canceled: AtomicBool::new(false),
        journal_failed: AtomicBool::new(false),
        sequence: AtomicU64::new(0),
        event_gate: Mutex::new(()),
        event_journal: Mutex::new(event_journal),
        event_journal_path,
        subscribers: Mutex::new(Vec::new()),
        active_processes: Mutex::new(HashMap::new()),
        active_mumu_plan: Mutex::new(None),
    })
}

fn spawn_job_thread(
    owner: Weak<SupervisorInner>,
    control: Arc<JobControl>,
    prepared: PreparedJob,
    sink: EventSink,
    checkpoints: Vec<Option<RunCheckpoint>>,
) -> Result<(), SimulationError> {
    let cleanup_control = Arc::clone(&control);
    let cleanup_sink = Arc::clone(&sink);
    let cleanup_owner = owner.clone();
    let cleanup_run_count = control.accepted.run_count;
    let cleanup_result_directory = control.accepted.result_directory.clone();
    let job_id = control.job_id.clone();
    thread::Builder::new()
        .name(format!("simulation-{}", short_job_id(&job_id)))
        .spawn(move || {
            if catch_unwind(AssertUnwindSafe(|| {
                run_job(owner, control, prepared, sink, checkpoints)
            }))
            .is_err()
            {
                cleanup_control.cancel();
                cleanup_control.emit(
                    &cleanup_sink,
                    SimulationEventPayload::JobFinished {
                        state: SimulationJobState::Failed,
                        completed_runs: 0,
                        failed_runs: cleanup_run_count,
                        canceled_runs: 0,
                        result_directory: cleanup_result_directory,
                    },
                );
                if let Some(owner) = cleanup_owner.upgrade() {
                    let _ = clear_active_job_pointer(&owner.jobs_root, &cleanup_control.job_id);
                    if let Ok(mut jobs) = owner.jobs.lock() {
                        jobs.remove(&cleanup_control.job_id);
                    }
                }
            }
        })
        .map(|_| ())
        .map_err(|error| SimulationError::io("无法启动推演调度线程", error))
}

impl JobControl {
    pub(crate) fn emit(&self, sink: &EventSink, payload: SimulationEventPayload) {
        let _event_guard = self
            .event_gate
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let event = SimulationEvent {
            protocol: SIMULATION_PROTOCOL.into(),
            job_id: self.job_id.clone(),
            sequence: self.sequence.fetch_add(1, Ordering::Relaxed) + 1,
            emitted_at_ms: unix_time_ms(),
            payload,
        };
        let journal_result = self
            .event_journal
            .lock()
            .map_err(|_| "事件日志锁已损坏".to_owned())
            .and_then(|mut journal| {
                serde_json::to_writer(&mut *journal, &event)
                    .map_err(|error| error.to_string())
                    .and_then(|_| journal.write_all(b"\n").map_err(|error| error.to_string()))
                    .and_then(|_| journal.flush().map_err(|error| error.to_string()))
            });
        if let Err(error) = journal_result {
            self.journal_failed.store(true, Ordering::Release);
            eprintln!("推演事件日志写入失败：{error}");
        }
        sink(event.clone());
        if let Ok(subscribers) = self.subscribers.lock() {
            for subscriber in subscribers.iter() {
                subscriber(event.clone());
            }
        }
    }

    fn attach(&self, after_sequence: u64, sink: EventSink) -> Result<(), SimulationError> {
        let _event_guard = lock(&self.event_gate, "推演事件订阅门禁")?;
        let first_job_event = read_first_job_event(&self.event_journal_path)?;
        let mut journal = File::open(&self.event_journal_path)
            .map_err(|error| SimulationError::io("无法读取推演事件日志", error))?;
        let journal_length = journal
            .metadata()
            .map_err(|error| SimulationError::io("无法读取推演事件日志大小", error))?
            .len();
        let tail_offset = journal_length.saturating_sub(MAX_RESUME_REPLAY_BYTES as u64);
        if tail_offset > 0 {
            journal
                .seek(SeekFrom::Start(tail_offset))
                .map_err(|error| SimulationError::io("无法定位推演事件日志尾部", error))?;
        }
        let mut reader = BufReader::new(journal);
        if tail_offset > 0 {
            let _ = read_bounded_event_line(&mut reader)?;
        }
        let mut recent_events = VecDeque::with_capacity(MAX_RESUME_REPLAY_EVENTS);
        let mut recent_bytes = 0usize;
        while let Some(line) = read_bounded_event_line(&mut reader)? {
            let event: SimulationEvent = serde_json::from_slice(&line).map_err(|error| {
                SimulationError::new(
                    "SIMULATION_EVENT_JOURNAL_INVALID",
                    format!("推演事件日志损坏：{error}"),
                    false,
                )
            })?;
            if event.sequence <= after_sequence {
                continue;
            }
            recent_bytes = recent_bytes.saturating_add(line.len());
            recent_events.push_back((event, line.len()));
            while recent_events.len() > MAX_RESUME_REPLAY_EVENTS
                || recent_bytes > MAX_RESUME_REPLAY_BYTES
            {
                let Some((_, bytes)) = recent_events.pop_front() else {
                    break;
                };
                recent_bytes = recent_bytes.saturating_sub(bytes);
            }
        }
        let first_sequence = first_job_event
            .as_ref()
            .map(|event| event.sequence)
            .filter(|sequence| *sequence > after_sequence);
        if let Some(event) = first_job_event.filter(|event| Some(event.sequence) == first_sequence) {
            sink(event);
        }
        for (event, _) in recent_events {
            if Some(event.sequence) != first_sequence {
                sink(event);
            }
        }
        lock(&self.subscribers, "推演事件订阅表")?.push(sink);
        Ok(())
    }

    fn cancel(&self) {
        self.canceled.store(true, Ordering::Release);
        if let Ok(processes) = self.active_processes.lock() {
            for process in processes.values() {
                process.terminate();
            }
        }
        let mumu_plan = self
            .active_mumu_plan
            .lock()
            .ok()
            .and_then(|plan| plan.clone());
        if let Some(plan) = mumu_plan {
            remake_build::stop_mumu_simulation_devices(&plan);
        }
    }

    pub(crate) fn is_canceled(&self) -> bool {
        self.canceled.load(Ordering::Acquire) || self.journal_failed.load(Ordering::Acquire)
    }

    fn was_canceled(&self) -> bool {
        self.canceled.load(Ordering::Acquire)
    }

    fn journal_failed(&self) -> bool {
        self.journal_failed.load(Ordering::Acquire)
    }

    pub(crate) fn register_process(
        &self,
        run_index: u32,
        process: Arc<ProcessTree>,
    ) -> Result<(), SimulationError> {
        lock(&self.active_processes, "推演子进程注册表")?.insert(run_index, process);
        Ok(())
    }

    pub(crate) fn unregister_process(&self, run_index: u32) {
        if let Ok(mut processes) = self.active_processes.lock() {
            processes.remove(&run_index);
        }
    }

    pub(crate) fn register_mumu_plan(&self, plan: Arc<remake_build::MumuSimulationPlan>) {
        if let Ok(mut active) = self.active_mumu_plan.lock() {
            *active = Some(plan);
        }
    }

    pub(crate) fn unregister_mumu_plan(&self) {
        if let Ok(mut active) = self.active_mumu_plan.lock() {
            *active = None;
        }
    }
}

fn run_job(
    owner: Weak<SupervisorInner>,
    control: Arc<JobControl>,
    prepared: PreparedJob,
    sink: EventSink,
    checkpoints: Vec<Option<RunCheckpoint>>,
) {
    let mut completed_runs = 0;
    let mut failed_runs = 0;
    let mut canceled_runs = 0;
    for checkpoint in checkpoints.iter().flatten() {
        match checkpoint.state {
            SimulationJobState::Succeeded => completed_runs += 1,
            SimulationJobState::Canceled => canceled_runs += 1,
            SimulationJobState::Failed | SimulationJobState::Partial => failed_runs += 1,
        }
    }
    let settled_runs = completed_runs + failed_runs + canceled_runs;
    if settled_runs == prepared.request.run_count {
        finish_job(
            &owner,
            &control,
            &sink,
            &prepared.job_directory,
            prepared.request.run_count,
            completed_runs,
            failed_runs,
            canceled_runs,
        );
        return;
    }
    let execution_backend = match prepare_execution_backend(&owner, &prepared, &control, &sink) {
        Ok(backend) => backend,
        Err(error) => {
            finish_preparation_failure(&owner, &control, &prepared, &sink, error);
            return;
        }
    };
    let request = Arc::new(prepared.request);
    let job_directory = Arc::new(prepared.job_directory);
    let next_run = Arc::new(AtomicU32::new(0));
    let settled = Arc::new(
        checkpoints
            .iter()
            .map(Option::is_some)
            .collect::<Vec<_>>(),
    );
    let (outcome_sender, outcome_receiver) = mpsc::channel::<RunOutcome>();
    let mut workers = Vec::with_capacity(request.concurrency as usize);

    for worker_index in 0..request.concurrency {
        let request = Arc::clone(&request);
        let execution_backend = execution_backend.clone();
        let job_directory = Arc::clone(&job_directory);
        let next_run = Arc::clone(&next_run);
        let outcome_sender = outcome_sender.clone();
        let settled = Arc::clone(&settled);
        let control = Arc::clone(&control);
        let sink = Arc::clone(&sink);
        let root_seed = prepared.root_seed;
        workers.push(thread::spawn(move || loop {
            let run_index = next_run.fetch_add(1, Ordering::Relaxed);
            if run_index >= request.run_count {
                break;
            }
            if settled[run_index as usize] {
                continue;
            }
            let outcome = if control.is_canceled() {
                emit_unstarted_canceled(&control, &sink, run_index)
            } else {
                run_prepared_instance(
                    &control,
                    &sink,
                    &request,
                    &execution_backend,
                    &job_directory,
                    root_seed,
                    run_index,
                    worker_index,
                )
            };
            if outcome_sender.send(outcome).is_err() {
                break;
            }
        }));
    }
    drop(outcome_sender);

    let pending_runs = request.run_count.saturating_sub(settled_runs);
    for outcome in outcome_receiver.iter().take(pending_runs as usize) {
        match outcome.state {
            SimulationJobState::Succeeded => completed_runs += 1,
            SimulationJobState::Canceled => canceled_runs += 1,
            SimulationJobState::Failed | SimulationJobState::Partial => failed_runs += 1,
        }
    }
    for worker in workers {
        let _ = worker.join();
    }
    if let ExecutionBackend::Mumu(backend) = &execution_backend {
        remake_build::stop_mumu_simulation_devices(&backend.plan);
        control.unregister_mumu_plan();
    }
    finish_job(
        &owner,
        &control,
        &sink,
        &job_directory,
        request.run_count,
        completed_runs,
        failed_runs,
        canceled_runs,
    );
}

#[allow(clippy::too_many_arguments)]
fn finish_job(
    owner: &Weak<SupervisorInner>,
    control: &JobControl,
    sink: &EventSink,
    job_directory: &Path,
    run_count: u32,
    completed_runs: u32,
    mut failed_runs: u32,
    canceled_runs: u32,
) {
    let reported_runs = completed_runs + failed_runs + canceled_runs;
    failed_runs += run_count.saturating_sub(reported_runs);
    let state = if control.was_canceled() {
        SimulationJobState::Canceled
    } else if control.journal_failed() {
        SimulationJobState::Failed
    } else if completed_runs == run_count {
        SimulationJobState::Succeeded
    } else if completed_runs > 0 {
        SimulationJobState::Partial
    } else {
        SimulationJobState::Failed
    };
    control.emit(
        sink,
        SimulationEventPayload::JobFinished {
            state,
            completed_runs,
            failed_runs,
            canceled_runs,
            result_directory: job_directory.to_string_lossy().into_owned(),
        },
    );
    if let Some(owner) = owner.upgrade() {
        let _ = clear_active_job_pointer(&owner.jobs_root, &control.job_id);
        if let Ok(mut jobs) = owner.jobs.lock() {
            jobs.remove(&control.job_id);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_prepared_instance(
    control: &Arc<JobControl>,
    sink: &EventSink,
    request: &SimulationStartRequest,
    backend: &ExecutionBackend,
    job_directory: &Path,
    root_seed: u64,
    run_index: u32,
    worker_index: u16,
) -> RunOutcome {
    let started_at = Instant::now();
    let run_number = run_index + 1;
    let run_id = format!("{}-run-{run_number:05}", control.job_id);
    let seed = splitmix64(root_seed.wrapping_add(run_index as u64));
    let seed_string = seed.to_string();
    let run_directory = job_directory.join("runs").join(format!("{run_number:05}"));
    let result = match backend {
        ExecutionBackend::WindowsSidecar(executable) => execute_engine_instance(
            control,
            sink,
            request,
            executable,
            &run_directory,
            &run_id,
            run_index,
            worker_index,
            &seed_string,
        ),
        ExecutionBackend::Mumu(backend) => execute_mumu_instance(
            backend,
            control,
            sink,
            request,
            &run_directory,
            &run_id,
            run_index,
            worker_index,
            &seed_string,
        ),
    };
    let elapsed_ms = started_at.elapsed().as_millis().min(u64::MAX as u128) as u64;

    let (mut state, mut error_code, mut message) = if control.journal_failed() {
        (
            SimulationJobState::Failed,
            Some("SIMULATION_EVENT_JOURNAL_FAILED".into()),
            Some("推演事件日志写入失败，批次不能安全恢复".into()),
        )
    } else if control.was_canceled() {
        (
            SimulationJobState::Canceled,
            Some("SIMULATION_CANCELED".into()),
            Some("推演作业已由用户取消".into()),
        )
    } else {
        match result {
        Ok(()) => (SimulationJobState::Succeeded, None, None),
        Err(error) if error.code == "SIMULATION_CANCELED" => (
            SimulationJobState::Canceled,
            Some(error.code),
            Some(error.message),
        ),
        Err(error) => (
            SimulationJobState::Failed,
            Some(error.code),
            Some(error.message),
        ),
        }
    };
    let checkpoint = RunCheckpoint {
        protocol: SIMULATION_PROTOCOL.into(),
        run_id: run_id.clone(),
        run_index,
        worker_index,
        state,
        elapsed_ms,
        error_code: error_code.clone(),
        message: message.clone(),
    };
    if let Err(error) = persist_run_checkpoint(&run_directory, &checkpoint) {
        state = SimulationJobState::Failed;
        error_code = Some("SIMULATION_CHECKPOINT_WRITE_FAILED".into());
        message = Some(format!("无法持久化单轮恢复检查点：{}", error.message));
    }
    control.emit(
        sink,
        SimulationEventPayload::RunFinished {
            run_id,
            run_index,
            state,
            elapsed_ms,
            error_code,
            message,
        },
    );
    RunOutcome { state }
}

fn prepare_execution_backend(
    owner: &Weak<SupervisorInner>,
    prepared: &PreparedJob,
    control: &Arc<JobControl>,
    sink: &EventSink,
) -> Result<ExecutionBackend, SimulationError> {
    match prepared.request.backend {
        SimulationBackend::WindowsSidecar => prepared
            .executable
            .as_ref()
            .cloned()
            .map(|path| ExecutionBackend::WindowsSidecar(Arc::new(path)))
            .ok_or_else(|| {
                SimulationError::new(
                    "SIMULATION_EXECUTABLE_REQUIRED",
                    "Windows Sidecar 后端缺少无头引擎路径",
                    false,
                )
            }),
        SimulationBackend::Mumu => {
            let owner = owner.upgrade().ok_or_else(|| {
                SimulationError::new(
                    "SIMULATION_SUPERVISOR_STOPPED",
                    "推演监督器已停止",
                    true,
                )
            })?;
            let backend = prepare_mumu_backend(
                prepared,
                &owner.cache_root,
                &owner.build_gate,
                control,
                sink,
            )?;
            Ok(ExecutionBackend::Mumu(backend))
        }
    }
}

fn finish_preparation_failure(
    owner: &Weak<SupervisorInner>,
    control: &Arc<JobControl>,
    prepared: &PreparedJob,
    sink: &EventSink,
    error: SimulationError,
) {
    let canceled = control.was_canceled();
    let state = if canceled {
        SimulationJobState::Canceled
    } else {
        SimulationJobState::Failed
    };
    for run_index in 0..prepared.request.run_count {
        control.emit(
            sink,
            SimulationEventPayload::RunFinished {
                run_id: format!("{}-run-{:05}", control.job_id, run_index + 1),
                run_index,
                state,
                elapsed_ms: 0,
                error_code: Some(error.code.clone()),
                message: Some(error.message.clone()),
            },
        );
    }
    control.emit(
        sink,
        SimulationEventPayload::JobFinished {
            state,
            completed_runs: 0,
            failed_runs: if canceled { 0 } else { prepared.request.run_count },
            canceled_runs: if canceled { prepared.request.run_count } else { 0 },
            result_directory: prepared.job_directory.to_string_lossy().into_owned(),
        },
    );
    if let Some(owner) = owner.upgrade() {
        let _ = clear_active_job_pointer(&owner.jobs_root, &control.job_id);
        if let Ok(mut jobs) = owner.jobs.lock() {
            jobs.remove(&control.job_id);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_unstarted_canceled(
    control: &JobControl,
    sink: &EventSink,
    run_index: u32,
) -> RunOutcome {
    control.emit(
        sink,
        SimulationEventPayload::RunFinished {
            run_id: format!("{}-run-{:05}", control.job_id, run_index + 1),
            run_index,
            state: SimulationJobState::Canceled,
            elapsed_ms: 0,
            error_code: Some("SIMULATION_CANCELED".into()),
            message: Some("推演作业在该实例启动前已取消".into()),
        },
    );
    RunOutcome {
        state: SimulationJobState::Canceled,
    }
}

fn replay_checkpoints(
    control: &JobControl,
    sink: &EventSink,
    prepared: &PreparedJob,
    checkpoints: &[Option<RunCheckpoint>],
) -> Result<(), SimulationError> {
    let mut scanned_events = 0usize;
    let mut scanned_bytes = 0u64;
    let mut limited_event_logs = 0usize;
    let settled_run_count = checkpoints.iter().filter(|checkpoint| checkpoint.is_some()).count();
    let mut completed_runs = 0u32;
    let mut failed_runs = 0u32;
    let mut canceled_runs = 0u32;
    for checkpoint in checkpoints.iter().flatten() {
        match checkpoint.state {
            SimulationJobState::Succeeded => completed_runs += 1,
            SimulationJobState::Canceled => canceled_runs += 1,
            SimulationJobState::Failed | SimulationJobState::Partial => failed_runs += 1,
        }
    }
    let skipped_run_count = settled_run_count.saturating_sub(MAX_CHECKPOINT_REPLAY_RUNS);
    if skipped_run_count > 0 {
        control.emit(
            sink,
            SimulationEventPayload::PipelineProgress {
                stage: "checkpointReplayLimited".into(),
                completed: MAX_CHECKPOINT_REPLAY_RUNS as u64,
                total: settled_run_count as u64,
                message: format!(
                    "恢复历史包含 {settled_run_count} 个已结束实例，仅回放最近 {MAX_CHECKPOINT_REPLAY_RUNS} 个实例的界面明细"
                ),
                build_fingerprint: None,
                apk_sha256: None,
                cache_hit: None,
            },
        );
    }
    for checkpoint in checkpoints.iter().flatten().skip(skipped_run_count) {
        let seed = splitmix64(prepared.root_seed.wrapping_add(checkpoint.run_index as u64));
        control.emit(
            sink,
            SimulationEventPayload::RunStarted {
                run_id: checkpoint.run_id.clone(),
                run_index: checkpoint.run_index,
                seed: seed.to_string(),
                worker_index: checkpoint.worker_index,
            },
        );
        let event_path = prepared
            .job_directory
            .join("runs")
            .join(format!("{:05}", checkpoint.run_index + 1))
            .join("events.ndjson");
        let mut last_sequence = 0_u64;
        let mut event_count = 0_u64;
        let mut terminal = None;
        let metadata = match fs::symlink_metadata(&event_path) {
            Ok(metadata) => Some(metadata),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => {
                return Err(SimulationError::io(
                    "无法读取已完成单轮引擎事件元数据",
                    error,
                ))
            }
        };
        if let Some(metadata) = metadata.as_ref() {
            if crate::io_util::is_link_like(metadata) || !metadata.is_file() {
                return Err(SimulationError::new(
                    "SIMULATION_CHECKPOINT_EVENTS_INVALID",
                    "已完成单轮引擎事件日志必须是普通文件",
                    false,
                ));
            }
        }
        let remaining_events = MAX_CHECKPOINT_REPLAY_EVENTS_TOTAL.saturating_sub(scanned_events);
        let remaining_bytes = MAX_CHECKPOINT_REPLAY_BYTES_TOTAL.saturating_sub(scanned_bytes);
        let replay_budget = metadata.as_ref().filter(|metadata| {
            metadata.len() <= MAX_CHECKPOINT_REPLAY_BYTES_PER_RUN
                && metadata.len() <= remaining_bytes
                && remaining_events > 0
        });
        if let Some(metadata) = replay_budget {
            
            
            
            scanned_bytes = scanned_bytes.saturating_add(metadata.len());
            let file = File::open(&event_path)
                .map_err(|error| SimulationError::io("无法读取已完成单轮引擎事件", error))?;
            let mut reader = BufReader::new(file);
            let event_limit = MAX_CHECKPOINT_REPLAY_EVENTS_PER_RUN.min(remaining_events);
            let mut buffered_events = Vec::new();
            let mut reached_eof = false;
            for _ in 0..event_limit {
                let Some(line) = read_bounded_event_line(&mut reader)? else {
                    reached_eof = true;
                    break;
                };
                let (event, next_terminal) = validate_engine_event_line(
                    &line,
                    &checkpoint.run_id,
                    last_sequence,
                    event_count,
                    terminal.is_some(),
                )?;
                last_sequence = event.sequence;
                event_count += 1;
                terminal = next_terminal;
                scanned_events += 1;
                if event.event_type != "heartbeat" {
                    buffered_events.push(event);
                }
            }
            if !reached_eof {
                reached_eof = reader
                    .fill_buf()
                    .map_err(|error| {
                        SimulationError::io("无法检查已完成单轮引擎事件结尾", error)
                    })?
                    .is_empty();
            }
            if reached_eof {
                if checkpoint.state == SimulationJobState::Succeeded && terminal.is_none() {
                    return Err(SimulationError::new(
                        "SIMULATION_CHECKPOINT_EVENTS_INVALID",
                        format!(
                            "第 {} 轮检查点缺少 runCompleted 终态事件",
                            checkpoint.run_index + 1
                        ),
                        false,
                    ));
                }
                for event in buffered_events {
                    control.emit(
                        sink,
                        SimulationEventPayload::EngineEvent {
                            run_index: checkpoint.run_index,
                            event,
                        },
                    );
                }
            } else {
                limited_event_logs += 1;
            }
        } else if checkpoint.state == SimulationJobState::Succeeded && metadata.is_none() {
            return Err(SimulationError::new(
                "SIMULATION_CHECKPOINT_EVENTS_MISSING",
                format!(
                    "第 {} 轮检查点缺少引擎事件日志",
                    checkpoint.run_index + 1
                ),
                false,
            ));
        } else if metadata.is_some() {
            limited_event_logs += 1;
        }
        control.emit(
            sink,
            SimulationEventPayload::RunFinished {
                run_id: checkpoint.run_id.clone(),
                run_index: checkpoint.run_index,
                state: checkpoint.state,
                elapsed_ms: checkpoint.elapsed_ms,
                error_code: checkpoint.error_code.clone(),
                message: checkpoint.message.clone(),
            },
        );
    }
    if limited_event_logs > 0 {
        control.emit(
            sink,
            SimulationEventPayload::PipelineProgress {
                stage: "checkpointEventReplayLimited".into(),
                completed: 0,
                total: limited_event_logs as u64,
                message: format!(
                    "{limited_event_logs} 个已结束实例的引擎事件日志超过恢复预算，已跳过其历史分析明细"
                ),
                build_fingerprint: None,
                apk_sha256: None,
                cache_hit: None,
            },
        );
    }
    if settled_run_count > 0 {
        control.emit(
            sink,
            SimulationEventPayload::RecoverySnapshot {
                completed_runs,
                failed_runs,
                canceled_runs,
            },
        );
    }
    Ok(())
}

fn read_first_job_event(path: &Path) -> Result<Option<SimulationEvent>, SimulationError> {
    let file = File::open(path)
        .map_err(|error| SimulationError::io("无法读取推演事件日志首事件", error))?;
    let mut reader = BufReader::new(file);
    let Some(line) = read_bounded_event_line(&mut reader)? else {
        return Ok(None);
    };
    let event: SimulationEvent = serde_json::from_slice(&line).map_err(|error| {
        SimulationError::new(
            "SIMULATION_EVENT_JOURNAL_INVALID",
            format!("推演事件日志首事件损坏：{error}"),
            false,
        )
    })?;
    if !matches!(&event.payload, SimulationEventPayload::JobQueued { .. }) {
        return Err(SimulationError::new(
            "SIMULATION_EVENT_JOURNAL_INVALID",
            "推演事件日志首事件不是 jobQueued",
            false,
        ));
    }
    Ok(Some(event))
}

fn read_bounded_event_line(
    reader: &mut impl BufRead,
) -> Result<Option<Vec<u8>>, SimulationError> {
    let mut line = Vec::with_capacity(4096);
    let mut saw_bytes = false;
    loop {
        let buffer = reader
            .fill_buf()
            .map_err(|error| SimulationError::io("无法读取推演事件日志", error))?;
        if buffer.is_empty() {
            if !saw_bytes {
                return Ok(None);
            }
            break;
        }
        saw_bytes = true;
        let newline = buffer.iter().position(|byte| *byte == b'\n');
        let content_length = newline.unwrap_or(buffer.len());
        let remaining = MAX_RESUME_EVENT_BYTES
            .saturating_add(1)
            .saturating_sub(line.len());
        let copy_length = content_length.min(remaining);
        line.extend_from_slice(&buffer[..copy_length]);
        if line.len() > MAX_RESUME_EVENT_BYTES {
            return Err(SimulationError::new(
                "SIMULATION_EVENT_TOO_LARGE",
                "推演事件日志单条事件超过恢复读取上限",
                false,
            ));
        }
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

fn validate_job_id(job_id: &str) -> Result<(), SimulationError> {
    if job_id.is_empty()
        || job_id.len() > 72
        || !job_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err(SimulationError::new(
            "SIMULATION_JOB_ID_INVALID",
            "jobId 必须为 1 到 72 位 ASCII 字母、数字、短横线或下划线",
            false,
        ));
    }
    Ok(())
}

fn lock<'a, T>(
    mutex: &'a Mutex<T>,
    label: &str,
) -> Result<std::sync::MutexGuard<'a, T>, SimulationError> {
    mutex.lock().map_err(|_| {
        SimulationError::new(
            "SIMULATION_STATE_POISONED",
            format!("{label}已损坏，必须重启编辑器"),
            false,
        )
    })
}

fn splitmix64(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut mixed = value;
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    mixed ^ (mixed >> 31)
}

fn suggested_parallelism() -> u16 {
    std::thread::available_parallelism()
        .map(|value| value.get().saturating_sub(1).max(1).min(MAX_CONCURRENCY as usize) as u16)
        .unwrap_or(1)
}

fn probe_mumu_engine(
    project_root: &Path,
    installation_directory: Option<&str>,
) -> SimulationEngineStatus {
    let base = |availability, capabilities, suggested_parallelism, devices, diagnostics| {
        SimulationEngineStatus {
            protocol: SIMULATION_PROTOCOL.into(),
            expected_engine_protocol: ENGINE_PROTOCOL.into(),
            backend: SimulationBackend::Mumu,
            availability,
            executable_path: None,
            capabilities,
            suggested_parallelism,
            devices,
            diagnostics,
        }
    };
    let Some(installation_directory) = installation_directory
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return base(
            EngineAvailability::Failed,
            None,
            1,
            Vec::new(),
            vec!["请先在推演模块中配置 MuMu 安装目录".into()],
        );
    };
    match remake_build::discover_mumu_devices_in_installation(
        project_root,
        Path::new(installation_directory),
    ) {
        Ok(list) => {
            let devices = list
                .devices
                .into_iter()
                .map(|device| SimulationEngineDevice {
                    target_id: device.target_id,
                    name: device.name,
                    state: match device.state {
                        domain::MumuDeviceState::Stopped => "stopped",
                        domain::MumuDeviceState::Starting => "starting",
                        domain::MumuDeviceState::Ready => "ready",
                        domain::MumuDeviceState::Unavailable => "unavailable",
                    }
                    .into(),
                    instance_index: device.instance_index,
                })
                .collect::<Vec<_>>();
            let available = devices
                .iter()
                .filter(|device| device.state != "unavailable")
                .count()
                .min(u16::MAX as usize) as u16;
            let capabilities = (available > 0).then(|| EngineCapabilities {
                protocol: ENGINE_PROTOCOL.into(),
                engine_version: "WC2 Android".into(),
                build_id: "on-demand-simulation-apk".into(),
                headless: true,
                deterministic_seeds: true,
                supported_events: REQUIRED_ENGINE_EVENTS
                    .iter()
                    .map(|event| (*event).into())
                    .collect(),
                max_parallelism: Some(available),
            });
            base(
                if available > 0 {
                    EngineAvailability::Ready
                } else {
                    EngineAvailability::Missing
                },
                capabilities,
                available.max(1),
                devices,
                if available > 0 {
                    Vec::new()
                } else {
                    vec!["未发现可用于推演的 MuMu 实例".into()]
                },
            )
        }
        Err(error) => base(
            EngineAvailability::Failed,
            None,
            1,
            Vec::new(),
            vec![error.message],
        ),
    }
}

fn short_job_id(job_id: &str) -> &str {
    let start = job_id.len().saturating_sub(12);
    &job_id[start..]
}
