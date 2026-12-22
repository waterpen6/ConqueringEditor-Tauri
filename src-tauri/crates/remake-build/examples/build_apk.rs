use std::path::Path;

use remake_build::{
    create_build_plan_with_options, run_build_plan_with_output, BuildTargetAbi,
    BuildVariant,
};
use remake_build::mod_release::{manage, ReleaseAction, ReleaseRequest};

fn main() {
    if let Some(code) = remake_build::run_asset_optimizer_cli() {
        std::process::exit(code);
    }
    std::thread::Builder::new()
        .name("apk-build".into())
        .stack_size(16 * 1024 * 1024)
        .spawn(build)
        .expect("cannot start APK build worker")
        .join()
        .expect("APK build worker panicked");
}

fn build() {
    let started = std::time::Instant::now();
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if !(4..=5).contains(&args.len()) {
        eprintln!("Usage: build_apk PROJECT_ROOT ENVIRONMENT_ROOT VARIANT OUTPUT_DIRECTORY [MIN_VERSION_CODE]");
        std::process::exit(2);
    }
    let result = (|| {
        let variant = BuildVariant::parse(&args[2])?;
        if let Some(value) = args.get(4) {
            let minimum: u32 = value.parse().map_err(|_| domain::CommandError::new(
                "INVALID_VERSION_CODE", "MIN_VERSION_CODE must be a positive integer", false))?;
            if minimum == 0 {
                return Err(domain::CommandError::new("INVALID_VERSION_CODE", "MIN_VERSION_CODE must be positive", false));
            }
            let root = Path::new(&args[0]);
            let current = manage(root, ReleaseRequest {
                root_path: args[0].clone(), expected_etag: String::new(),
                environment_root: Some(args[1].clone()), change: ReleaseAction::Inspect,
            })?;
            if current.next_version_code < minimum {
                manage(root, ReleaseRequest {
                    root_path: args[0].clone(), expected_etag: current.etag,
                    environment_root: Some(args[1].clone()),
                    change: ReleaseAction::Update {
                        version_name: current.version_name, next_version_code: minimum,
                        reviewed_content: None,
                    },
                })?;
            }
        }
        let mut plan = create_build_plan_with_options(
            Path::new(&args[0]),
            variant,
            BuildTargetAbi::Universal,
            Some(Path::new(&args[1])),
        )?;
        if std::env::var_os("CONQUERING_PROFILE_GRADLE_INFO").is_some() {
            plan.arguments.push("--info".into());
        }
        if let Some(path) = std::env::var_os("CONQUERING_PROFILE_EXTRA_INIT") {
            plan.arguments.extend(["--init-script".into(), path.to_string_lossy().into_owned()]);
        }
        println!("TIMING plan_ms={}", started.elapsed().as_millis());
        let build_started = std::time::Instant::now();
        let outputs = run_build_plan_with_output(&plan, Some(Path::new(&args[3])), || false, |progress| {
            println!("[{} ms][{}] {}", started.elapsed().as_millis(), progress.phase, progress.message);
        })?;
        println!("TIMING build_and_export_ms={} total_ms={}", build_started.elapsed().as_millis(), started.elapsed().as_millis());
        Ok::<_, domain::CommandError>(outputs.artifact)
    })();
    match result {
        Ok(artifact) => println!("APK: {}\nSHA-256: {}", artifact.path.display(), artifact.sha256),
        Err(error) => {
            eprintln!("{}: {}", error.code, error.message);
            std::process::exit(1);
        }
    }
}
