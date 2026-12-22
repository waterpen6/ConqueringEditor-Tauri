use std::path::PathBuf;

fn main() {
    if let Err(error) = run() {
        eprintln!("{}: {}", error.code, error.message);
        std::process::exit(1);
    }
}

fn run() -> Result<(), domain::CommandError> {
    let mut args = std::env::args().skip(1);
    let first = args.next().ok_or_else(|| {
        domain::CommandError::internal(
            "用法：workspace-maintenance [--development] <目录> [--apply]",
        )
    })?;
    let development = first == "--development";
    let root = PathBuf::from(if development {
        args.next()
            .ok_or_else(|| domain::CommandError::internal("缺少开发仓库路径"))?
    } else {
        first
    });
    let apply = match args.next().as_deref() {
        None => false,
        Some("--apply") => true,
        _ => return Err(domain::CommandError::internal("未知参数")),
    };
    if args.next().is_some() {
        return Err(domain::CommandError::internal("参数过多"));
    }
    if development {
        if apply {
            storage::remove_retired_working_copy_data(&root)?;
        }
        if let Some(plan) = storage::plan_development_retention(&root, None, &[])? {
            if apply {
                let receipt = plan.retire()?.remove()?;
                println!(
                    "{}",
                    serde_json::to_string(&receipt)
                        .map_err(|error| domain::CommandError::internal(error.to_string()))?
                );
            } else {
                println!("存在超过七天且无工程引用的历史验证目录；未写入数据");
            }
        } else {
            println!("没有可回收的历史验证目录");
        }
        return Ok(());
    }
    let _lock = storage::acquire_working_copy_root_lock(&root, "workspace-maintenance")?;
    if apply {
        storage::remove_retired_working_copy_data(&root)?;
    }
    for _ in 0..128 {
        let plan = storage::plan_working_copy_retention(&root, None, &[])?;
        if plan.is_empty() {
            println!("没有可回收的无引用副本");
            break;
        }
        if !apply {
            let (sessions, directories) = plan.planned_counts();
            println!("计划退役 {sessions} 个旧会话、回收 {directories} 个无引用目录；未写入数据");
            break;
        }
        let receipt = plan.retire()?.remove()?;
        println!(
            "{}",
            serde_json::to_string(&receipt)
                .map_err(|error| domain::CommandError::internal(error.to_string()))?
        );
    }
    Ok(())
}
