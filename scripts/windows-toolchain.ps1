param(
    [ValidateSet("check", "clippy", "build", "test", "map-bridge", "storage-maintenance", "apk-build")]
    [string]$Task = "check",
    [string]$ConfigPath = ""
)

$ErrorActionPreference = "Stop"

$repositoryRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$vswhere = "C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe"
if (-not (Test-Path -LiteralPath $vswhere)) {
    throw "Visual Studio Installer was not found. Install Visual Studio 2022 Build Tools."
}

$installationPath = (& $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath).Trim()
if (-not $installationPath) {
    throw "Visual Studio 2022 Build Tools with the x64 MSVC toolchain was not found."
}

$developerCommand = Join-Path $installationPath "Common7\Tools\VsDevCmd.bat"
$cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
$msvcToolsRoot = Join-Path $installationPath "VC\Tools\MSVC"
$msvcTools = Get-ChildItem -LiteralPath $msvcToolsRoot -Directory |
    Sort-Object { [version]$_.Name } -Descending |
    Select-Object -First 1
if (-not $msvcTools) {
    throw "Visual Studio 2022 x64 MSVC tools directory was not found."
}
$msvcLinker = Join-Path $msvcTools.FullName "bin\Hostx64\x64\link.exe"
if (-not (Test-Path -LiteralPath $msvcLinker -PathType Leaf)) {
    throw "Visual Studio 2022 x64 linker was not found: $msvcLinker"
}
$commands = @{
    check = "cargo check --workspace --all-targets"
    test = "cargo test --workspace"
    clippy = "cargo clippy --workspace --all-targets -- -D warnings"
    build = "npm run tauri -- build"
    "map-bridge" = "cargo build --release -p commands --bin wc2-map-bridge --bin wc2-image-preview"
    "storage-maintenance" = "cargo build --release -p storage --bin workspace-maintenance"
    "apk-build" = "cargo build --release -p remake-build --example build_apk"
}
$workingDirectory = if ($Task -eq "build") { $repositoryRoot } else { Join-Path $repositoryRoot "src-tauri" }
if ($ConfigPath) {
    if ($Task -ne "build") { throw "ConfigPath is only supported for builds." }
    $resolvedConfig = (Resolve-Path -LiteralPath $ConfigPath).Path
    $commands.build += " --config `"$resolvedConfig`""
}
$commandLine = "call `"$developerCommand`" -arch=x64 -host_arch=x64 >nul & chcp 65001 >nul & set `"VSLANG=1033`" & set `"PATH=$cargoBin;%PATH%`" & set `"CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=$msvcLinker`" & cd /d `"$workingDirectory`" & $($commands[$Task])"

& cmd.exe /d /s /c $commandLine
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}
