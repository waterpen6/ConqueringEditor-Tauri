import type { OperationProgress } from '../../types/contracts';

export function buildErrorDetails(error: unknown): OperationProgress['errorDetails'] {
  if (!error || typeof error !== 'object' || !('details' in error)) return undefined;
  return error.details && typeof error.details === 'object' && !Array.isArray(error.details)
    ? error.details as OperationProgress['errorDetails'] : undefined;
}

function lines(value: unknown): string[] {
  if (typeof value === 'string') return value.split(/\r?\n/u);
  return Array.isArray(value) ? value.filter((line): line is string => typeof line === 'string') : [];
}

export function buildFailureLines(operation: OperationProgress | null, includePreviousAttempt = true): string[] {
  const details = operation?.errorDetails;
  const previous = includePreviousAttempt && details?.offlineAttempt
    && typeof details.offlineAttempt === 'object' && !Array.isArray(details.offlineAttempt)
    ? details.offlineAttempt as Record<string, unknown> : undefined;
  return [...new Set([
    ...lines(details?.gradleBootstrapNotice),
    ...lines(details?.diagnostics), ...lines(details?.logTail),
    ...lines(details?.stderrTail), ...lines(details?.stdoutTail),
    ...lines(details?.stderr), ...lines(details?.stdout), ...lines(details?.log),
    ...(previous ? ['Previous offline attempt:', ...lines(previous.logPath),
      ...lines(previous.diagnostics), ...lines(previous.logTail)] : []),
  ])].filter(line => line.trim());
}

export function buildFailureDiagnosis(operation: OperationProgress | null, english = false) {
  if (operation?.state !== 'failed') return null;
  const text = (zh: string, en: string) => english ? en : zh;
  const evidence = buildFailureLines(operation, false);
  const source = `${operation.errorCode ?? ''}\n${operation.message}\n${evidence.join('\n')}`;
  const cause = evidence.find(line => /fatal exception|fatal signal|error:|undefined reference|cannot find symbol|INSTALL_FAILED_|no cached version|sdk location not found|java_home/i.test(line))
    ?? evidence.find(line => /caused by:|could not resolve/i.test(line))
    ?? operation.message;
  const result = (title: string, steps: string[]) => ({ title, cause, steps });
  const environment = operation.errorDetails?.environment;
  const gradleUserHome = environment && typeof environment === 'object'
    && 'GRADLE_USER_HOME' in environment && typeof environment.GRADLE_USER_HOME === 'string'
    ? environment.GRADLE_USER_HOME : undefined;
  const wrapperDownload = /org\.gradle\.wrapper\.(?:Download|Install)|Downloading\s+https?:\/\/\S*gradle-[^\s/]+\.zip/i.test(source);
  if (/DEPLOYMENT_RECOVERY_REQUIRED|DEPLOY_PREPARATION_REPAIR_FAILED/u.test(source)) return result(
    text('部署事务自动恢复未完成', 'Automatic deployment recovery could not finish'),
    [text('编辑器已尝试后台保存和安全恢复。下方列出无法恢复的事务路径与具体原因；原文件、工作副本和备份均保留，请勿删除事务目录或覆盖工程。', 'The editor attempted background saving and safe recovery. The transaction paths and exact reasons are listed below. Original files, working copies and backups are retained; do not delete transaction directories or overwrite the project.')]);
  if (/(?:BUILD|SIMULATION)_GRADLE_(?:CACHE|DISTRIBUTION|CONFIGURATION)/u.test(source)) return result(
    text('本地 Gradle 环境不完整或不匹配', 'Local Gradle environment is incomplete or mismatched'),
    [text('将完整离线环境包解压到独立的短路径，在构建设置选择同时包含 JDK、Android SDK 和 Gradle 缓存的目录。根据下方路径检查发行包、安装完成标记和启动器；损坏或校验不符的文件不会被静默覆盖。', 'Extract the complete offline environment to a separate short path and select the folder containing the JDK, Android SDK and Gradle cache. Check the reported distribution, completion marker and launcher paths. Corrupt or mismatched files are not silently overwritten.')]);
  if (/SocketTimeoutException|(?:read|connect(?:ion)?) timed out|timeout (?:of .* reached|waiting to connect)/i.test(source)) return {
    ...result(wrapperDownload
      ? text('Gradle 构建工具下载超时，尚未编译游戏', 'Gradle tool download timed out before game compilation')
      : text('Gradle 下载或网络连接超时', 'Gradle download or network connection timed out'), [
      text('展开原始错误详情，查看 Downloading、Could not GET/HEAD 附近的下载地址。首次启动时，即使选择离线构建，缺少 Gradle 本体仍会触发下载。', 'Expand the original error details and find the URL near Downloading or Could not GET/HEAD. A missing Gradle distribution may trigger a first-launch download even during an offline build.'),
      text('在构建设置重新选择完整环境目录，确认其中包含当前工程所需版本的 Gradle 发行包与依赖缓存。新版编辑器会优先复用完整的本地发行包。', 'Reselect the complete build environment containing the Gradle version and dependency cache required by this project. The editor prefers a complete local distribution.'),
      text('本地缺失后，联网下载也未完成。检查错误中的下载地址、网络或代理，或者直接使用经校验的完整离线环境包。保留工程和已有缓存。', 'The online download after a local cache miss did not complete. Check the download URL, network or proxy, or use a verified complete offline environment. Keep the project and existing caches.'),
      ...(gradleUserHome ? [text(`本次构建使用的 Gradle 缓存目录：${gradleUserHome}`, `Gradle cache used by this build: ${gradleUserHome}`)] : []),
    ]),
    cause: evidence.find(line => /SocketTimeoutException|(?:read|connect(?:ion)?) timed out|timeout (?:of .* reached|waiting to connect)/i.test(line)) ?? cause,
  };
  if (operation.errorCode === 'SCENARIO_START_UNAVAILABLE') return result(
    text('剧本尚未配置为可游玩状态', 'Scenario is not ready to play'),
    [text('打开错误中标出的战役，在地图的国家属性中检查「控制方」、阵营和地块归属。战役至少需要一个拥有地块的非中立玩家国家。修正后重新构建，编辑器会自动保存和同步。', 'Open the reported campaign and check Controller, faction and territory ownership in its country properties. At least one non-neutral player country must own territory. Rebuild after correcting it; saving and synchronization are automatic.')]);
  if (operation.errorCode === 'BUILD_WORKER_FAILED') return result(text('编辑器后台构建任务异常退出', 'Editor build worker stopped unexpectedly'),
    [text('在设置的日志页导出最近一小时日志，保留异常堆栈；修复任务错误后再重试。已有工程和 APK 不会因此被删除。', 'Export the last hour of application logs to preserve the stack trace, then fix the worker error before retrying. Existing project data and APKs are retained.')]);
  if (/INSTALL_FAILED_UPDATE_INCOMPATIBLE|signatures? do not match|签名不一致|签名不匹配/i.test(source)) return result(
    text('安装包签名与已安装版本不一致', 'Installed app uses a different signing key'),
    [text('使用原工程的签名重新构建；需要同时保留两个版本时选择“并存包”。请保留原应用数据。', 'Rebuild with the original signing key, or use a coexist build to retain both apps and their data.')]);
  if (/INSTALL_FAILED_NO_MATCHING_ABIS|NO_MATCHING_ABIS|wrong ELF class|unexpected e_machine/i.test(source)) return result(
    text('APK 架构与设备不匹配', 'APK architecture does not match the device'),
    [text('在构建设置中选择目标 MuMu 支持的架构，或选择通用包后重新构建。', 'Select the architecture supported by the MuMu instance, or build a universal APK.')]);
  if (/MUMU_(RUNTIME_LOG_REJECTED|FOREGROUND_MONITOR_FAILED|COLD_START_FAILED)|fatal exception|fatal signal|ANR in/i.test(source)) return result(
    text('APK 已构建，游戏启动或运行检查未通过', 'APK built, but the game did not pass the runtime check'),
    [text('查看下方运行日志中的首条 Fatal、崩溃堆栈或缺失资源路径；修复对应游戏代码或素材后重新构建。', 'Check the first fatal error, stack trace or missing asset path below; fix the matching game code or asset and rebuild.'),
      text('如果仅提示离开前台，检查是否切换了应用；保持目标 MuMu 游戏在前台后再执行验收。', 'If the app only lost foreground focus, keep the target game in the foreground before retrying acceptance.')]);
  if (/MUMU_/u.test(source)) return result(text('MuMu 连接、启动或安装未完成', 'MuMu connection, startup or installation failed'),
    [text('打开所选 MuMu 实例，等待 Android 启动完成，在构建设置刷新设备并重新选择实例。依据下方 CLI 错误检查安装路径和磁盘空间。', 'Start the selected MuMu instance, wait for Android, then refresh and reselect it. Check the CLI error below for installation-path or disk-space issues.')]);
  if (/OutOfMemoryError|Java heap space|GC overhead|could not reserve enough space|not enough memory|memory allocation|内存不足/i.test(source)) return result(
    text('构建进程内存不足', 'Build process ran out of memory'),
    [text('关闭占用较高的其它程序，选择单一目标架构后重试；若是 Java heap space，请检查工程 Gradle JVM 内存设置。', 'Close memory-heavy programs and retry with one target architecture. For Java heap errors, check the project Gradle JVM memory setting.')]);
  if (/no space left|disk full|磁盘空间不足|磁盘已满|not enough space/i.test(source)) return result(text('磁盘空间不足', 'Not enough disk space'),
    [text('检查游戏工程、APK 输出目录和系统临时目录所在磁盘，清理可重新生成的构建缓存后重试。', 'Free space on the game-project, APK-output and system-temp drives; remove only regenerable build caches.')]);
  if (/BUILD_PATH_ALIAS_FAILED|non-ascii|ASCII characters|非 ASCII/i.test(source)) return result(text('构建路径兼容处理未完成', 'Build path compatibility setup failed'),
    [text('中文路径会由编辑器自动适配。请重试构建；仍失败时打开详细日志查看目录访问或工具链错误。', 'The editor adapts Unicode paths automatically. Retry the build; if it still fails, open the detailed log for directory access or toolchain errors.')]);
  if (/no cached version|no cached resource|offline mode|OFFLINE_DEPENDENCIES_MISSING/i.test(source)) return result(
    text('所选环境缺少离线依赖缓存', 'Selected environment is missing offline dependencies'),
    [text('查看错误中缺失的依赖名称，在构建设置选择经校验、包含该依赖的完整离线环境包。普通 APK 构建会在本地缺失时尝试联网补齐一次；沙盘继续保持离线。不要删除现有缓存。', 'Find the missing dependency and select a verified complete offline environment containing it. APK builds try online resolution once after a local cache miss; simulation remains offline. Keep existing caches.')]);
  if (/PKIX|SSLHandshake|certificate|unable to find valid certification path/i.test(source)) return result(
    text('Gradle HTTPS 证书校验失败', 'Gradle HTTPS certificate validation failed'),
    [text('核对系统时间、所选 JDK 的证书信任以及代理证书配置。保留 HTTPS 校验，不要改用不安全下载或删除缓存。', 'Check the system clock, selected JDK trust store and proxy certificate configuration. Keep HTTPS verification enabled and retain existing caches.')]);
  if (/could not resolve|could not GET|could not HEAD|UnknownHost|connection refused|connection reset|依赖.*缺失/i.test(source)) return result(
    text('Gradle 依赖下载或缓存不可用', 'Gradle dependency download or cache unavailable'),
    [text('检查网络、代理和报错仓库地址，确认所选构建环境包含对应依赖。不要删除仍可用的离线缓存。', 'Check the network, proxy and reported repository URL, and confirm the selected environment contains the required dependencies. Keep usable offline caches.')]);
  if (/JAVA_HOME|SDK location|NDK.*(not found|missing)|BUILD_ENVIRONMENT|JDK|Android SDK|未找到.*工具/i.test(source)) return result(
    text('构建环境配置不完整', 'Build environment is incomplete'),
    [text('在构建设置重新选择完整环境目录，核对 JDK、Android SDK、NDK 和 CMake 的检查结果，再重新构建。', 'Reselect a complete build environment and check JDK, Android SDK, NDK and CMake before rebuilding.')]);
  if (/NATIVE_SOURCE_MISSING|Cannot find source file/i.test(source)) return result(
    text('游戏编译清单引用的源码文件缺失', 'A source file listed by the native build is missing'),
    [text('下方列出了缺失的源码路径。新版编辑器构建时会自动补齐已知运行文件；仍缺失时，使用新版模板的逻辑升级补齐，或从 CMakeLists.txt 中移除不再使用的自定义源码。原工程不会被修改。', 'The missing source paths are listed below. New editor builds restore known runtime files automatically; otherwise use the new template logic upgrade, or remove obsolete custom sources from CMakeLists.txt. The project is not modified.')]);
  if (/undefined reference|cannot find symbol|fatal error:|\berror:|CMake Error|compilation failed/i.test(source)) return result(
    text('游戏源码或构建配置编译失败', 'Game source or build configuration failed to compile'),
    [text('根据下方首个错误的文件和行号修复源码；未定义符号需核对当前游戏工程是否同步了相关声明、实现和 CMake 文件。', 'Fix the file and line reported by the first error. For missing symbols, check declarations, implementations and CMake sources in the current game project.')]);
  if (/PERMISSION|access denied|being used by another process|拒绝访问|占用|Permission denied/i.test(source)) return result(
    text('文件无法访问或正在被占用', 'File access denied or file is in use'),
    [text('关闭占用报错文件的程序，确认工程和输出目录可写，再重试。', 'Close the program holding the reported file and ensure the project and output folders are writable.')]);
  if (/BUILD_ASSET_OPTIMIZATION_FAILED|BUILD_SETTINGS_MISMATCH/u.test(source)) return result(
    text('APK 资源校验未通过', 'APK asset verification failed'),
    [text('使用最新资源重新构建。若仍失败，请保留具体文件名和构建日志；原工程与草稿会保留。', 'Rebuild with the latest resources. If it still fails, keep the reported filename and build log; the original project and drafts are retained.')]);
  if (/BUILD_PREPARATION|PENDING_DEPLOYMENT|DEPLOYMENT_|WORKING_COPY|INVALID_GAMEPLAY|REVISION|资源|草稿|保存|同步/u.test(source)) return result(
    text('构建前的保存或资源校验未完成', 'Pre-build save or resource validation failed'),
    [text('按具体原因修正对应输入、缺失素材或资源引用后重新构建；编辑器会自动保存并同步资源，无需手动保存。已有工程与草稿会保留。', 'Correct the reported input, missing asset or resource reference, then rebuild. The editor saves and synchronizes resources automatically; existing project data and drafts are retained.')]);
  return result(text('构建未完成', 'Build did not complete'),
    [text('查看下方具体错误和详细日志。若没有定位到具体原因，请保留错误码、日志及失败阶段，避免直接清空工程或重装覆盖。', 'Inspect the exact error and detailed log below. Keep the error code, log and failed phase if the cause remains unclear; do not clear the project or overwrite it by reinstalling.')]);
}
