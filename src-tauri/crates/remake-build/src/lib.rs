#![recursion_limit = "256"]

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
    env, fs,
    io::{self, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use domain::{BuildEnvironmentInspection, BuildSlimmingReport, CommandError};
use serde_json::json;
use sha2::{Digest, Sha256};

mod mumu;
mod card_availability;
mod runtime_feedback;
mod native_sources;
pub use runtime_feedback::{prepare_legacy_project_compatibility, is_known_runtime_compatibility_change};
pub use runtime_feedback::merge_known_runtime_source;
pub use runtime_feedback::prepare_map_layout_compatibility;
mod scenario_readiness;
mod simulation_gradle;
mod tool_paths;
use tool_paths::tool_path;
mod simulation_worker;
pub mod mod_release;

pub use simulation_worker::compute_simulation_worker_fingerprint;

pub use mumu::{
    create_mumu_acceptance_plan, create_mumu_acceptance_plan_in_installation,
    inspect_mumu_installation, create_mumu_simulation_plan,
    create_mumu_simulation_plan_in_installation, discover_mumu_devices,
    discover_mumu_devices_in_installation, prepare_mumu_simulation_devices,
    run_mumu_acceptance_plan, run_mumu_simulation_instance, stop_mumu_simulation_devices,
    MumuAcceptancePlan, MumuAcceptanceReceipt, MumuSimulationPlan, MumuSimulationProgress,
    MumuSimulationRunRequest, MUMU_ACCEPTANCE_TOTAL_STEPS, SIMULATION_ACTIVITY_NAME,
    SIMULATION_PACKAGE_NAME,
};

pub const BUILD_TOTAL_STEPS: u64 = 4;
const PROCESS_POLL_INTERVAL: Duration = Duration::from_millis(50);
const PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(180);
const MAX_LOG_TAIL_LINES: usize = 80;
const MAX_PROGRESS_MESSAGE_CHARS: usize = 600;
const MAX_APK_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const MAX_APK_ENTRIES: usize = 250_000;
const MAX_REPORTED_APK_ENTRY_DIFF: usize = 512;
const BUILD_VERIFICATION_STACK_BYTES: usize = 16 * 1024 * 1024;
const BUILD_CACHE_SCHEMA: &str = "tauri-coexist-v3-four-abi";
const MAX_RETAINED_COEXIST_CACHES: usize = 3;
const MAX_ANDROID_VERSION_CODE: u64 = 2_100_000_000;
const MAX_STABLE_IDS_BYTES: u64 = 4 * 1024 * 1024;
const MAX_STABLE_IDS_ENTRIES: usize = 50_000;

#[derive(Debug, Clone)]
pub struct BuildPlan {
    pub working_directory: PathBuf,
    pub executable: PathBuf,
    pub arguments: Vec<String>,
    pub artifact_path: PathBuf,
    pub baseline_artifact_path: Option<PathBuf>,
    pub variant: BuildVariant,
    pub target_abi: BuildTargetAbi,
    environment: BTreeMap<String, PathBuf>,
    coexist: Option<CoexistBuildContext>,
    gradle_bootstrap_notice: Option<String>,
}

#[derive(Debug, Clone)]
struct CoexistBuildContext {
    application_id: String,
    application_id_suffix: String,
    version_code: u32,
    cache_root: PathBuf,
    artifact_root: PathBuf,
    cache_reused: bool,
    init_script: PathBuf,
    release: mod_release::ReleaseBuild,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildVariant {
    Debug,
    SlimDebug,
    Coexist,
    SlimCoexist,
    Simulation,
}

impl BuildVariant {
    pub fn parse(value: &str) -> Result<Self, CommandError> {
        match value {
            "debug" => Ok(Self::Debug),
            "slimDebug" => Ok(Self::SlimDebug),
            "coexist" => Ok(Self::Coexist),
            "slimCoexist" => Ok(Self::SlimCoexist),
            "simulation" => Ok(Self::Simulation),
            _ => Err(CommandError::new(
                "UNSUPPORTED_BUILD_VARIANT",
                "构建变体必须是 debug、slimDebug、coexist、slimCoexist 或 simulation",
                false,
            )
            .field("variant")),
        }
    }

    pub fn request_name(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::SlimDebug => "slimDebug",
            Self::Coexist => "coexist",
            Self::SlimCoexist => "slimCoexist",
            Self::Simulation => "simulation",
        }
    }

    fn gradle_task(self) -> &'static str {
        match self {
            Self::Debug => ":app:assembleDebug",
            Self::SlimDebug => ":app:assembleSlimDebug",
            Self::Coexist => ":app:assembleCoexist",
            Self::SlimCoexist => ":app:assembleSlimCoexist",
            Self::Simulation => ":app:assembleSimulation",
        }
    }

    fn artifact_relative_path(self) -> &'static str {
        match self {
            Self::Debug => "app/build/outputs/apk/debug/app-debug.apk",
            Self::SlimDebug => "app/build/outputs/apk/slimDebug/app-slimDebug.apk",
            Self::Coexist => "app/build/outputs/apk/coexist/app-coexist.apk",
            Self::SlimCoexist => "app/build/outputs/apk/slimCoexist/app-slimCoexist.apk",
            Self::Simulation => "app/build/outputs/apk/simulation/app-simulation.apk",
        }
    }

    fn display_name(self) -> &'static str {
        match self {
            Self::Debug => "标准 debug APK",
            Self::SlimDebug => "瘦身 debug APK",
            Self::Coexist => "项目并存 debug APK",
            Self::SlimCoexist => "瘦身项目并存 APK",
            Self::Simulation => "无头推演 APK",
        }
    }

    pub fn uses_coexist_identity(self) -> bool {
        self != Self::Simulation
    }

    fn cached_artifact_relative_path(self) -> &'static str {
        match self {
            Self::Debug => "_app/outputs/apk/debug/app-debug.apk",
            Self::SlimDebug => "_app/outputs/apk/slimDebug/app-slimDebug.apk",
            Self::Coexist => "_app/outputs/apk/coexist/app-coexist.apk",
            Self::SlimCoexist => "_app/outputs/apk/slimCoexist/app-slimCoexist.apk",
            _ => self.artifact_relative_path(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildTargetAbi {
    Universal,
    ArmeabiV7a,
    X86,
}

impl BuildTargetAbi {
    pub fn parse(value: &str) -> Result<Self, CommandError> {
        match value {
            "" | "universal" => Ok(Self::Universal),
            "armeabi-v7a" => Ok(Self::ArmeabiV7a),
            "x86" => Ok(Self::X86),
            _ => Err(CommandError::new(
                "UNSUPPORTED_BUILD_TARGET_ABI",
                "目标 ABI 必须是 universal、armeabi-v7a 或 x86",
                false,
            )
            .field("targetAbi")),
        }
    }

    pub fn request_name(self) -> &'static str {
        match self {
            Self::Universal => "universal",
            Self::ArmeabiV7a => "armeabi-v7a",
            Self::X86 => "x86",
        }
    }

    fn gradle_property(self) -> Option<&'static str> {
        match self {
            Self::Universal => None,
            Self::ArmeabiV7a => Some("armeabi-v7a"),
            Self::X86 => Some("x86"),
        }
    }

    fn expected_abis(self) -> &'static [&'static str] {
        match self {
            Self::Universal => &["armeabi-v7a", "arm64-v8a", "x86", "x86_64"],
            Self::ArmeabiV7a => &["armeabi-v7a"],
            Self::X86 => &["x86"],
        }
    }
}

impl BuildPlan {
    pub fn application_id(&self) -> Option<&str> {
        self.coexist.as_ref().map(|context| context.application_id.as_str())
    }

    pub fn application_id_suffix(&self) -> Option<&str> {
        self.coexist
            .as_ref()
            .map(|context| context.application_id_suffix.as_str())
    }

    pub fn version_code(&self) -> Option<u32> {
        self.coexist.as_ref().map(|context| context.version_code)
    }

    pub fn cache_reused(&self) -> bool {
        self.coexist
            .as_ref()
            .is_some_and(|context| context.cache_reused)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildProgressUpdate {
    pub phase: &'static str,
    pub completed: u64,
    pub total: u64,
    pub message: String,
    pub message_key: Option<&'static str>,
    pub message_params: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildArtifact {
    pub path: PathBuf,
    pub bytes: u64,
    pub sha256: String,
    pub abis: Vec<String>,
    pub slimming_report: Option<BuildSlimmingReport>,
    pub mumu_acceptance: Option<MumuAcceptanceReceipt>,
}

pub fn create_debug_build_plan(root: &Path) -> Result<BuildPlan, CommandError> {
    create_build_plan(root, BuildVariant::Debug)
}

pub fn create_build_plan(root: &Path, variant: BuildVariant) -> Result<BuildPlan, CommandError> {
    create_build_plan_with_environment(root, variant, None)
}

pub fn create_build_plan_with_environment(
    root: &Path,
    variant: BuildVariant,
    environment_root: Option<&Path>,
) -> Result<BuildPlan, CommandError> {
    create_build_plan_with_options(root, variant, BuildTargetAbi::Universal, environment_root)
}

pub fn create_build_plan_with_options(
    root: &Path,
    variant: BuildVariant,
    target_abi: BuildTargetAbi,
    environment_root: Option<&Path>,
) -> Result<BuildPlan, CommandError> {
    let working_directory = canonical_project_root(root)?;
    let executable = canonical_project_file(&working_directory, "gradlew.bat", "Gradle Wrapper")?;
    canonical_project_file(&working_directory, "settings.gradle", "Gradle settings")?;
    canonical_project_file(
        &working_directory,
        "app/build.gradle",
        "Android app build script",
    )?;
    let mut environment = discover_build_environment(&working_directory, environment_root)?;
    let coexist = variant
        .uses_coexist_identity()
        .then(|| prepare_coexist_build(&working_directory, &mut environment, target_abi))
        .transpose()?;
    let toolchain_init_script = coexist
        .is_none()
        .then(|| prepare_toolchain_init_script(&working_directory, &environment, variant))
        .transpose()?;

    let mut arguments = match variant {
        BuildVariant::Simulation => {
            let init_script = toolchain_init_script
                .as_ref()
                .ok_or_else(|| CommandError::internal("Android 工具链初始化脚本未生成"))?;
            let mut arguments = Vec::new();
            if let Some(java_home) = environment.get("JAVA_HOME") {
                arguments.push(format!(
                    "-Dorg.gradle.java.home={}",
                    tool_path(java_home)?
                ));
            }
            arguments.extend([
                "--init-script".into(),
                tool_path(init_script)?,
            ]);
            arguments.extend([
                variant.gradle_task().into(),
                "--no-daemon".into(),
                "--offline".into(),
            ]);
            arguments
        }
        BuildVariant::Debug | BuildVariant::SlimDebug | BuildVariant::Coexist | BuildVariant::SlimCoexist => {
            let context = coexist
                .as_ref()
                .ok_or_else(|| CommandError::internal("并存构建上下文未初始化"))?;
            let mut arguments = Vec::new();
            if let Some(java_home) = environment.get("JAVA_HOME") {
                arguments.push(format!(
                    "-Dorg.gradle.java.home={}",
                    tool_path(java_home)?
                ));
            }
            arguments.extend([
                "--init-script".into(),
                tool_path(&context.init_script)?,
                format!("-PconqueringVersionCode={}", context.version_code),
            ]);
            if variant == BuildVariant::SlimCoexist {
                arguments.push(BuildVariant::Coexist.gradle_task().into());
            }
            if variant == BuildVariant::SlimDebug {
                arguments.push(BuildVariant::Debug.gradle_task().into());
            }
            arguments.extend([
                variant.gradle_task().into(),
                "--daemon".into(),
                "--offline".into(),
                "--build-cache".into(),
            ]);
            arguments
        }
    };
    if let Some(abi) = target_abi.gradle_property() {
        arguments.insert(0, format!("-PtargetAbi={abi}"));
    }
    arguments.extend([
        "--stacktrace".into(), "--console=plain".into(),
        "-Pandroid.builder.sdkDownload=false".into(),
        "-Pandroid.overridePathCheck=true".into(),
        "--project-dir".into(), tool_path(&working_directory)?,
    ]);

    let artifact_path = coexist.as_ref().map_or_else(
        || working_directory.join(variant.artifact_relative_path()),
        |context| context.artifact_root.join(variant.cached_artifact_relative_path()),
    );

    let baseline_artifact_path = match variant {
        BuildVariant::SlimDebug => Some(
            coexist.as_ref().ok_or_else(|| CommandError::internal("发布构建上下文未初始化"))?
                .artifact_root.join(BuildVariant::Debug.cached_artifact_relative_path()),
        ),
        BuildVariant::SlimCoexist => Some(
            coexist
                .as_ref()
                .ok_or_else(|| CommandError::internal("并存构建上下文未初始化"))?
                .artifact_root
                .join(BuildVariant::Coexist.cached_artifact_relative_path()),
        ),
        _ => None,
    };

    let mut plan = BuildPlan {
        artifact_path,
        baseline_artifact_path,
        working_directory,
        executable,
        variant,
        target_abi,
        arguments,
        environment,
        coexist,
        gradle_bootstrap_notice: None,
    };
    if let Err(mut error) = simulation_gradle::use_cached_gradle(&mut plan) {
        if variant != BuildVariant::Simulation && matches!(error.code.as_str(),
            "SIMULATION_GRADLE_DISTRIBUTION_MISSING" | "SIMULATION_GRADLE_CACHE_AMBIGUOUS") {
            plan.gradle_bootstrap_notice = Some(format!("{}；将由工程 Gradle Wrapper 按原发行地址检查本地缓存，缺失时尝试联网下载，保留现有缓存。", error.message));
        } else {
            if variant != BuildVariant::Simulation {
                if let Some(suffix) = error.code.strip_prefix("SIMULATION_") {
                    error.code = format!("BUILD_{suffix}");
                }
            }
            return Err(error);
        }
    }
    Ok(plan)
}


mod coexist;
mod execution;
mod build_log;
mod environment;
mod process_output;
mod apk_verification;
mod apk_settings;
mod apk_export;
mod apk_assets;
pub use apk_assets::run_asset_optimizer_cli;

use coexist::*;
use execution::*;
use environment::*;
use process_output::*;
use apk_verification::*;

pub fn inspect_build_environment(root: &Path) -> Result<BuildEnvironmentInspection, CommandError> {
    let selected = inspect_selected_build_environment(root)?;
    Ok(BuildEnvironmentInspection {
        root_path: native_path_string(&selected.root),
        java_home: native_path_string(&selected.java_home),
        android_sdk_root: native_path_string(&selected.android_sdk),
        android_ndk_root: native_path_string(&selected.android_ndk),
    })
}

pub fn resolve_build_environment(
    requested: Option<&Path>,
    project: Option<&Path>,
) -> Result<BuildEnvironmentInspection, CommandError> {
    let mut candidates = Vec::new();
    if let Some(requested) = requested { candidates.push(requested.to_path_buf()); }
    if let Some(project) = project {
        let project = canonical_project_root(project)?;
        for directory in project.ancestors().take(4) {
            for name in ["env_base_offline", "env_base", "env", "_offline"] {
                let candidate = directory.join(name);
                if candidate.is_dir() && !candidates.contains(&candidate) { candidates.push(candidate); }
            }
            if let Some(name) = requested.and_then(Path::file_name) {
                let candidate = directory.join(name);
                if candidate.is_dir() && !candidates.contains(&candidate) { candidates.push(candidate); }
            }
        }
    }
    let mut diagnostics = Vec::new();
    for candidate in candidates {
        match inspect_build_environment(&candidate) {
            Ok(inspection) => return Ok(inspection),
            Err(error) => diagnostics.push(format!("{}：{}", candidate.display(), error.message)),
        }
    }
    Err(CommandError::new("BUILD_ENVIRONMENT_REQUIRED",
        format!("未找到可用的本地构建环境；已检查所选目录和工程附近的环境包。{}", diagnostics.join("；")), false)
        .details(json!({ "diagnostics": diagnostics })))
}

fn native_path_string(path: &Path) -> String {
    let serialized = path.to_string_lossy();
    #[cfg(windows)]
    {
        if let Some(unc) = serialized.strip_prefix(r"\\?\UNC\") {
            return format!(r"\\{unc}");
        }
        if let Some(local) = serialized.strip_prefix(r"\\?\") {
            return local.to_owned();
        }
    }
    serialized.into_owned()
}

pub fn resolve_build_output_directory(root: &Path) -> Result<PathBuf, CommandError> {
    if root.as_os_str().is_empty() {
        return Err(
            CommandError::new("INVALID_BUILD_OUTPUT", "安装包输出目录不能为空", false)
                .field("outputDirectory"),
        );
    }
    fs::create_dir_all(root).map_err(|error| {
        CommandError::new(
            "INVALID_BUILD_OUTPUT",
            format!("无法创建安装包输出目录：{error}"),
            false,
        )
        .field("outputDirectory")
    })?;
    let metadata = fs::symlink_metadata(root).map_err(|error| {
        CommandError::new(
            "INVALID_BUILD_OUTPUT",
            format!("无法读取安装包输出目录：{error}"),
            false,
        )
        .field("outputDirectory")
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(CommandError::new(
            "INVALID_BUILD_OUTPUT",
            "安装包输出位置必须是非符号链接目录",
            false,
        )
        .field("outputDirectory"));
    }
    fs::canonicalize(root).map_err(|error| {
        CommandError::new(
            "INVALID_BUILD_OUTPUT",
            format!("无法规范化安装包输出目录：{error}"),
            false,
        )
        .field("outputDirectory")
    })
}

pub fn export_build_artifact(
    artifact: BuildArtifact,
    output_directory: &Path,
    variant: BuildVariant,
) -> Result<BuildArtifact, CommandError> {
    apk_export::StagedApkExport::prepare(&artifact.path, output_directory)?.finish(artifact, variant)
}

fn unique_build_output_path(root: &Path, stem: &str) -> Result<PathBuf, CommandError> {
    for suffix in 0..1_000_u16 {
        let file_name = if suffix == 0 {
            format!("{stem}.apk")
        } else {
            format!("{stem}-{suffix}.apk")
        };
        let candidate = root.join(file_name);
        match candidate.try_exists() {
            Ok(false) => return Ok(candidate),
            Ok(true) => continue,
            Err(error) => {
                return Err(CommandError::new(
                    "BUILD_OUTPUT_EXPORT_FAILED",
                    format!("无法检查 APK 输出文件名：{error}"),
                    true,
                )
                .field("outputDirectory"));
            }
        }
    }
    Err(CommandError::new(
        "BUILD_OUTPUT_NAME_EXHAUSTED",
        "输出目录中同一构建时间的安装包文件名已达到上限",
        false,
    )
    .field("outputDirectory"))
}

pub fn create_simulation_build_plan(
    root: &Path,
    frozen_assets_root: &Path,
    build_fingerprint: &str,
    environment_root: &Path,
) -> Result<BuildPlan, CommandError> {
    if build_fingerprint.len() != 64
        || !build_fingerprint.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(CommandError::new(
            "SIMULATION_BUILD_FINGERPRINT_INVALID",
            "推演构建指纹必须是 64 位十六进制 SHA-256",
            false,
        ));
    }
    let assets = fs::canonicalize(frozen_assets_root).map_err(|error| {
        CommandError::new(
            "SIMULATION_ASSETS_INVALID",
            format!("无法解析冻结的推演资源目录：{error}"),
            false,
        )
    })?;
    if !assets.is_dir() {
        return Err(CommandError::new(
            "SIMULATION_ASSETS_INVALID",
            "冻结的推演资源路径必须是目录",
            false,
        ));
    }
    let mut plan = create_build_plan_with_environment(
        root,
        BuildVariant::Simulation,
        Some(environment_root),
    )?;
    plan.arguments.insert(
        0,
        format!("-PsimulationBuildFingerprint={build_fingerprint}"),
    );
    plan.arguments.insert(
        0,
        format!("-PsimulationAssetsDir={}", tool_path(&assets)?),
    );
    Ok(plan)
}

pub fn run_debug_build_plan<Cancel, Progress>(
    plan: &BuildPlan,
    is_canceled: Cancel,
    on_progress: Progress,
) -> Result<BuildArtifact, CommandError>
where
    Cancel: Fn() -> bool,
    Progress: FnMut(BuildProgressUpdate),
{
    run_build_plan(plan, is_canceled, on_progress)
}

pub fn run_build_plan<Cancel, Progress>(
    plan: &BuildPlan,
    is_canceled: Cancel,
    on_progress: Progress,
) -> Result<BuildArtifact, CommandError>
where
    Cancel: Fn() -> bool,
    Progress: FnMut(BuildProgressUpdate),
{
    run_build_plan_with_output(plan, None, is_canceled, on_progress).map(|result| result.artifact)
}

pub struct BuildOutputs {
    pub artifact: BuildArtifact,
    installation_artifact: BuildArtifact,
    _source_guards: Vec<fs::File>,
}

impl BuildOutputs {
    
    
    pub fn installation_artifact(&self) -> &BuildArtifact { &self.installation_artifact }
}

pub fn run_build_plan_with_output<Cancel, Progress>(
    plan: &BuildPlan,
    output_directory: Option<&Path>,
    is_canceled: Cancel,
    mut on_progress: Progress,
) -> Result<BuildOutputs, CommandError>
where
    Cancel: Fn() -> bool,
    Progress: FnMut(BuildProgressUpdate),
{
    let output_directory = output_directory.map(resolve_build_output_directory).transpose()?;
    let mut retries = 0_u32;
    loop {
        match run_build_attempt(plan, output_directory.as_deref(), &is_canceled, &mut on_progress) {
            Err(error) if plan.variant != BuildVariant::Simulation
                && matches!(error.code.as_str(), "BUILD_INPUT_CHANGED" | "CARD_RUNTIME_SOURCE_CHANGED") => {
                retries = retries.saturating_add(1);
                on_progress(BuildProgressUpdate {
                    phase: "waiting-for-resources", completed: 1, total: BUILD_TOTAL_STEPS,
                    message: "正在后台接续最新资源并继续构建".into(),
                    message_key: None, message_params: BTreeMap::new(),
                });
                
                
                for _ in 0..retries.min(10) * 2 {
                    if is_canceled() { return Err(operation_canceled()); }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
            }
            result => return result,
        }
    }
}

fn run_build_attempt<Cancel, Progress>(
    plan: &BuildPlan,
    output_directory: Option<&Path>,
    is_canceled: &Cancel,
    on_progress: &mut Progress,
) -> Result<BuildOutputs, CommandError>
where
    Cancel: Fn() -> bool,
    Progress: FnMut(BuildProgressUpdate),
{
    let mut profile = build_log::BuildProfile::new();
    if is_canceled() {
        return Err(operation_canceled());
    }

    let preparing_message = plan.coexist.as_ref().map_or_else(
        || {
            if plan.variant == BuildVariant::Simulation {
                format!("正在复用本地 Gradle（离线构建）：{}", plan.executable.display())
            } else {
                "正在校验 Gradle Wrapper 与 Android 工程".to_owned()
            }
        },
        |context| {
            format!(
                "正在校验并存包 {}（versionCode {}，{}增量缓存）",
                context.application_id,
                context.version_code,
                if context.cache_reused { "复用" } else { "新建" }
            )
        },
    );
    on_progress(BuildProgressUpdate {
        phase: "preparing",
        completed: 1,
        total: BUILD_TOTAL_STEPS,
        message: preparing_message,
        message_key: (plan.coexist.is_none() && plan.variant != BuildVariant::Simulation)
            .then_some("deployment.build.message.preparing"),
        message_params: BTreeMap::new(),
    });

    prepare_local_toolchain_properties(&plan.working_directory, &plan.environment)?;
    if plan.variant != BuildVariant::Simulation {
        mod_release::ensure_resource_commit_finished(&plan.working_directory)?;
        scenario_readiness::validate(&plan.working_directory.join("app/src/main/assets"))?;
    }
    profile.mark("scenario-readiness");

    let card_assets = plan.arguments.iter()
        .find_map(|argument| argument.strip_prefix("-PsimulationAssetsDir="))
        .map(PathBuf::from)
        .unwrap_or_else(|| plan.working_directory.join("app/src/main/assets"));
    card_availability::prepare(&plan.working_directory, &card_assets)?;
    profile.mark("card-runtime");
    let runtime_feedback = runtime_feedback::prepare(&plan.working_directory, &card_assets)?;
    profile.mark("legacy-runtime");
    for message in &runtime_feedback {
        on_progress(BuildProgressUpdate {
            phase: "preparing", completed: 1, total: BUILD_TOTAL_STEPS,
            message: message.clone(), message_key: None, message_params: BTreeMap::new(),
        });
    }
    native_sources::verify_listed_sources(&plan.working_directory)?;
    
    let (content, settings) = thread::scope(|scope| {
        let content = plan.coexist.as_ref().map(|_| {
            thread::Builder::new().name("remake-build-inputs".into())
                .stack_size(BUILD_VERIFICATION_STACK_BYTES)
                .spawn_scoped(scope, || mod_release::capture_build_content(&plan.working_directory))
                .map_err(|error| CommandError::internal(format!("无法启动构建输入校验：{error}")))
        }).transpose()?;
        let settings = apk_settings::ApkSettingsSnapshot::capture(&card_assets, is_canceled);
        let content = content.map(|worker| worker.join()
            .map_err(|_| CommandError::internal("构建输入校验线程异常终止"))
            .and_then(|result| result)).transpose()?;
        Ok::<_, CommandError>((content, settings?))
    })?;
    profile.mark("input-snapshot");
    on_progress(BuildProgressUpdate {
        phase: "gradle",
        completed: 2,
        total: BUILD_TOTAL_STEPS,
        message: format!("Gradle 正在构建 {}", plan.variant.display_name()),
        message_key: Some("deployment.build.message.gradle"),
        message_params: BTreeMap::from([
            (
                "variant".into(),
                plan.variant.request_name().into(),
            ),
            (
                "targetAbi".into(),
                plan.target_abi.request_name().into(),
            ),
        ]),
    });

    let mut execution = execute_gradle_process(
        plan,
        &plan.arguments,
        &is_canceled,
        on_progress,
    )?;
    if is_canceled() {
        return Err(operation_canceled());
    }
    let mut offline_attempt = None;
    if plan.variant != BuildVariant::Simulation
        && plan.arguments.iter().any(|argument| argument == "--offline")
        && !execution.status.success()
        && (is_offline_dependency_cache_miss(&execution.log_tail)
            || is_offline_dependency_cache_miss(&execution.diagnostics.lines)
            || is_missing_sdk_component(&execution.log_tail)
            || is_missing_sdk_component(&execution.diagnostics.lines))
    {
        offline_attempt = Some(json!({ "logPath": execution.log_path, "logIssue": execution.log_issue,
            "diagnostics": execution.diagnostics.lines, "logTail": execution.log_tail }));
        let online_arguments = plan.arguments.iter().filter(|argument| *argument != "--offline")
            .map(|argument| if argument == "-Pandroid.builder.sdkDownload=false" {
                "-Pandroid.builder.sdkDownload=true".to_owned()
            } else { argument.clone() }).collect::<Vec<_>>();
        if is_canceled() { return Err(operation_canceled()); }
        execution = execute_gradle_process(plan, &online_arguments, &is_canceled, on_progress)
            .map_err(|mut error| {
                if let Some(details) = error.details.as_mut().and_then(serde_json::Value::as_object_mut) {
                    details.insert("offlineAttempt".into(), json!(offline_attempt));
                    details.insert("onlineFallbackAttempted".into(), json!(true));
                }
                error
            })?;
        if is_canceled() { return Err(operation_canceled()); }
    }
    if plan.variant == BuildVariant::Simulation
        && plan.arguments.iter().any(|argument| argument == "--offline")
        && !execution.status.success()
        && (is_offline_dependency_cache_miss(&execution.log_tail)
            || is_offline_dependency_cache_miss(&execution.diagnostics.lines))
    {
        let mut error = CommandError::new(
            "SIMULATION_OFFLINE_DEPENDENCIES_MISSING",
            format!(
                "所选构建环境的 Gradle 依赖缓存不完整；沙盘不会自动联网。请先在同一环境中补齐依赖后重试。\n{}",
                execution.log_tail.iter().cloned().collect::<Vec<_>>().join("\n"),
            ),
            false,
        );
        error.details = Some(json!({
            "logPath": execution.log_path,
            "logIssue": execution.log_issue,
            "logTail": execution.log_tail,
            "diagnostics": execution.diagnostics.lines,
            "workingDirectory": native_path_string(&plan.working_directory),
            "environment": plan.environment,
        }));
        return Err(error);
    }
    if !execution.status.success() {
        if let Some(content) = &content {
            mod_release::verify_build_content(&plan.working_directory, content)?;
        }
    }
    ensure_success(execution.status, &execution.log_tail, &execution.diagnostics).map_err(|mut error| {
        if let Some(details) = error.details.as_mut().and_then(serde_json::Value::as_object_mut) {
            details.insert("workingDirectory".into(), json!(native_path_string(&plan.working_directory)));
            details.insert("variant".into(), json!(plan.variant.request_name()));
            details.insert("environment".into(), json!(plan.environment));
            details.insert("gradleExecutable".into(), json!(native_path_string(&plan.executable)));
            details.insert("logPath".into(), json!(execution.log_path));
            details.insert("logIssue".into(), json!(execution.log_issue));
            details.insert("targetAbi".into(), json!(plan.target_abi.request_name()));
            let wrapper_downloaded = execution.diagnostics.lines.iter()
                .any(|line| line.to_ascii_lowercase().starts_with("downloading http"));
            details.insert("onlineFallbackAttempted".into(), json!(offline_attempt.is_some() || wrapper_downloaded));
            details.insert("gradleBootstrapNotice".into(), json!(plan.gradle_bootstrap_notice));
            if let Some(attempt) = offline_attempt {
                details.insert("offlineAttempt".into(), attempt);
            }
        }
        error
    })?;
    if is_canceled() {
        return Err(operation_canceled());
    }

    on_progress(BuildProgressUpdate {
        phase: "verifying",
        completed: 3,
        total: BUILD_TOTAL_STEPS,
        message: "Gradle 已完成，正在复检 APK 输出".into(),
        message_key: Some("deployment.build.message.verifying"),
        message_params: BTreeMap::new(),
    });
    profile.mark("gradle");
    let (verification_plan, source_guards) = prepare_verification_source(plan, output_directory.is_some(), is_canceled)?;
    profile.mark("apk-snapshot");
    let (artifact, staged_export) = verify_build_artifact_on_dedicated_stack(&verification_plan, settings, output_directory)?;
    profile.mark("apk-checks");
    if let (Some(context), Some(content)) = (&plan.coexist, &content) {
        context.release.finish(plan, content)?;
    }
    profile.mark("release-checks");
    if let Some(context) = &plan.coexist {
        let cleanup = prune_obsolete_build_outputs(&plan.working_directory, &context.cache_root, &context.artifact_root);
        if !cleanup.removed.is_empty() || !cleanup.warnings.is_empty() {
            
            let _ = fs::OpenOptions::new().append(true).open(&execution.log_path)
                .and_then(|mut log| writeln!(log, "Cache cleanup: removed={:?}; retained={:?}",
                    cleanup.removed, cleanup.warnings));
        }
    }
    if is_canceled() {
        return Err(operation_canceled());
    }
    profile.mark("cache-cleanup");
    let mut installation_artifact = artifact.clone();
    installation_artifact.path = verification_plan.artifact_path.clone();
    let artifact = if let Some(staged) = staged_export {
        on_progress(BuildProgressUpdate {
            phase: "exporting", completed: BUILD_TOTAL_STEPS, total: BUILD_TOTAL_STEPS,
            message: "正在无覆盖导出已复检的 APK".into(),
            message_key: Some("deployment.build.message.exporting"),
            message_params: BTreeMap::new(),
        });
        if is_canceled() { return Err(operation_canceled()); }
        staged.finish(artifact, plan.variant)?
    } else { artifact };
    profile.mark("export-commit");
    Ok(BuildOutputs { artifact, installation_artifact, _source_guards: source_guards })
}
