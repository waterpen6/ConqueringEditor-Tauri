use super::*;

const SDK_SHA256: &str = "20f5a8a250403a96e87d89149a63dade1a8707014ee952704922a7769939be13";
const VERIFIER: &[u8] = include_bytes!("../../../tools/apk-verifier/verifier.jar");

pub(super) fn configure(command: &mut Command, plan: &BuildPlan, sdk_jar: &Path) -> Result<bool, CommandError> {
    let Some(context) = &plan.coexist else { return Ok(false); };
    
    
    if sha256_file(sdk_jar)? != SDK_SHA256 { return Ok(false); }
    let directory = ensure_project_owned_directory(&context.cache_root,
        &context.cache_root.join("apk-verifier"), "APK 校验工具缓存")?;
    let jar = directory.join("verifier.jar");
    let digest = format!("{:x}", Sha256::digest(VERIFIER));
    let current = if jar.try_exists().map_err(io_error)? {
        regular(&jar)?;
        fs::metadata(&jar).map_err(io_error)?.len() == VERIFIER.len() as u64 && sha256_file(&jar)? == digest
    } else { false };
    if !current {
        storage::write_atomic(&jar, VERIFIER)?;
        if sha256_file(&jar)? != digest { return Err(error("APK 校验工具缓存回读失败")); }
    }
    let paths = [tool_path(&jar)?, tool_path(sdk_jar)?];
    let Ok(classpath) = env::join_paths(paths) else { return Ok(false); };
    command.args(["-Xmx256m", "-cp"]).arg(classpath).arg("FastApkVerifier");
    Ok(true)
}
