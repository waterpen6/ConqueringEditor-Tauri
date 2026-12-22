import { Channel, invoke } from "@tauri-apps/api/core";
import { appLogger } from "./app-logger";
import { normalizeNativeResponse } from "./native-path";
import type { AssetLibraryItemPayload, BuildEnvironmentInspection, BuildRequest, ChangeSet, CommandEnvelope, CommandResult, CountryVisualAtlasTexturePayload, CanonicalAssetLibraryItem, CommanderBundleInspectPayload, CommanderBundleImportResult, CommanderBundleInspection, DeployPlan, DeployPlanRequest, DeployResult, DeploymentRecoveryOverview, DeploymentRecoveryResult, EditorCommand, EventAssetKind, EventAssetPreviewPayload, EventRuntimePreviewPayload, ApplyProjectMapReplacementPayload, ExportAssetLibraryItemPayload, ExportManagedImagePreviewPayload, ExportImportedMapResourcesPayload, ExportProjectMapResourcesPayload, ExportRequest, ExportResult, ImportPreview, ManagedAudioPreviewPayload, ManagedImagePreviewPayload, MapAnnotationAssetPayload, MapVisualAreaMaskPayload, MapVisualAssetPayload, MapVisualManifest, MapVisualManifestPayload, MapEditorHandoffIngressErrorV1, PendingMapEditorHandoffV1, ModOrphanRemovalReceipt, ModOrphanResourceScan, ProjectImportFormatHint, PrepareProjectMapReplacementPayload, ProjectMapReplacementPlan, ProjectMapReplacementResult, OperationAccepted, OperationProgress, MumuDeviceList, ProjectMapResourceState, ProjectOpenResult, ProjectSessionOverview, ProjectSessionRestoreResult, ProjectSummary, RecoverDeploymentPayload, RemoveModOrphanResourcesRequest, ResolveWorkingCopyRecoveryPayload, RestoreProjectSessionPayload, ScanDeploymentRecoveryPayload, ScenarioTaxTablePage, ScenarioTaxTableQuery, SystemResourceSnapshot, ValidationIssue, ViewportQuery, WorkspaceHistorySnapshot, WorkingCopyRecoveryOverview } from "../types/contracts";

const activeOperationChannels = new Set<Channel<OperationProgress>>();
const terminalOperationStates = new Set<OperationProgress["state"]>([
  "succeeded",
  "failed",
  "canceled"
]);

function createOperationId(prefix: string): string {
  return `${prefix}-${crypto.randomUUID()}`;
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function inspectBuildEnvironment(
  environmentRoot: string,
  projectRoot?: string
): Promise<BuildEnvironmentInspection> {
  return invoke<BuildEnvironmentInspection>("inspect_build_environment", { environmentRoot, projectRoot })
    .then(normalizeNativeResponse);
}

export function inspectProjectRoot(rootPath: string): Promise<string> {
  return invoke<string>("inspect_project_root", { rootPath }).then(normalizeNativeResponse);
}

export interface ProjectDataMigrationResult {
  targetRoot: string;
  backupPath: string;
  fileCount: number;
  runtimeVersion?: string;
  resumeSessionId?: string;
}

export function migrateProjectData(revision: number, targetRoot: string, mode: "migrate" | "upgrade" = "migrate"): Promise<CommandResult<ProjectDataMigrationResult>> {
  return runWorkspaceCommand("migrate_project_data", revision, { targetRoot, mode });
}

export function inspectProjectMapResources(
  rootPath: string
): Promise<ProjectMapResourceState> {
  return invoke<ProjectMapResourceState>("inspect_project_map_resources", { rootPath })
    .then(normalizeNativeResponse);
}

export interface RefreshProjectMapsResult {
  artifacts: ImportPreview[];
  geometryMapIds: number[];
  visualMapIds: number[];
  changeSet: ChangeSet;
  resourceState: ProjectMapResourceState;
}

export function refreshProjectMaps(revision: number, rootPath: string, fingerprint: string, protectedImportIds: string[]): Promise<CommandResult<RefreshProjectMapsResult>> {
  return runWorkspaceCommand("refresh_project_maps", revision, { rootPath, fingerprint, protectedImportIds });
}

export function validateProjectMapResources(
  rootPath: string,
  expectedFingerprint: string
): Promise<ProjectMapResourceState> {
  return invoke<ProjectMapResourceState>("validate_project_map_resources", {
    rootPath,
    expectedFingerprint
  }).then(normalizeNativeResponse);
}

export function revealNativePath(path: string): Promise<void> {
  return invoke<void>("reveal_native_path", { path });
}

export interface ProjectCacheCleanupReceipt {
  groups: { id: string; directory: string; bytes: number }[];
  removedFiles: number;
  releasedBytes: number;
  skippedFiles: number;
  warnings: string[];
}

export function cleanProjectCaches(revision: number, groups: string[], preview = false): Promise<CommandResult<ProjectCacheCleanupReceipt>> {
  return runWorkspaceCommand("clean_project_caches", revision, { groups, preview });
}


export interface AppStorageStatus {
  dataLayoutVersion: number;
  installDirectory: string;
  dataRoot: string;
  workingCopiesDirectory: string;
  simulationJobsDirectory: string;
  handoffDirectory: string;
  logDirectory: string;
  webviewDirectory: string;
  migratedSources: readonly string[];
  migrationKeepsSourceData: boolean;
}

export function getAppStorageStatus(): Promise<AppStorageStatus> {
  return invoke<AppStorageStatus>("get_app_storage_status").then(normalizeNativeResponse);
}

export interface EditorStorageUsage {
  physicalBytes: number;
  skippedEntries: number;
  directory: string;
  capturedAtUnixMs: number;
}

export interface EditorCleanupReceipt {
  removedFiles: number;
  removedLogicalBytes: number;
  moreWork: boolean;
  warnings: string[];
}

export function getEditorStorageUsage(refresh = false): Promise<EditorStorageUsage> {
  return invoke<EditorStorageUsage>("get_editor_storage_usage", { refresh }).then(normalizeNativeResponse);
}

export function cleanEditorStorage(): Promise<EditorCleanupReceipt> {
  return invoke<EditorCleanupReceipt>("clean_editor_storage").then(normalizeNativeResponse);
}

export function getSystemResourceSnapshot(
  rootPath: string | null = null
): Promise<SystemResourceSnapshot> {
  return invoke<SystemResourceSnapshot>("get_system_resource_snapshot", { rootPath })
    .then(normalizeNativeResponse);
}

export function openProject(
  rootPath: string,
  onProgress: (progress: OperationProgress) => void = () => {},
  fresh = false
): ProgressInvokeStart<ProjectOpenResult> {
  return startProgressInvoke<{ rootPath: string; fresh: boolean }, ProjectOpenResult>(
    "open_project",
    "open",
    undefined,
    { rootPath, fresh },
    onProgress
  );
}

export async function getProjectSummary(revision: number): Promise<ProjectSummary> {
  const result = await runWorkspaceCommand<Record<string, never>, ProjectSummary>(
    "get_project_summary",
    revision,
    {}
  );
  return result.value;
}

export async function getWorkspaceHistory(
  revision: number
): Promise<WorkspaceHistorySnapshot> {
  const result = await runWorkspaceCommand<Record<string, never>, WorkspaceHistorySnapshot>(
    "get_workspace_history",
    revision,
    {}
  );
  return result.value;
}

export async function getWorkingCopyRecovery(
  revision: number
): Promise<CommandResult<WorkingCopyRecoveryOverview>> {
  return runWorkspaceCommand<Record<string, never>, WorkingCopyRecoveryOverview>(
    "get_working_copy_recovery",
    revision,
    {}
  );
}

export async function resolveWorkingCopyRecovery(
  revision: number,
  payload: ResolveWorkingCopyRecoveryPayload
): Promise<CommandResult<WorkingCopyRecoveryOverview>> {
  return runWorkspaceCommand<ResolveWorkingCopyRecoveryPayload, WorkingCopyRecoveryOverview>(
    "resolve_working_copy_recovery",
    revision,
    payload
  );
}

export async function scanDeploymentRecovery(
  rootPath: string,
  revision: number
): Promise<CommandResult<DeploymentRecoveryOverview>> {
  return runWorkspaceCommand<ScanDeploymentRecoveryPayload, DeploymentRecoveryOverview>(
    "scan_deployment_recovery",
    revision,
    { rootPath }
  );
}

export async function recoverDeployment(
  revision: number,
  payload: RecoverDeploymentPayload
): Promise<CommandResult<DeploymentRecoveryResult>> {
  return runWorkspaceCommand<RecoverDeploymentPayload, DeploymentRecoveryResult>(
    "recover_deployment",
    revision,
    payload
  );
}

export async function getProjectSessions(
  revision: number
): Promise<CommandResult<ProjectSessionOverview>> {
  return runWorkspaceCommand<Record<string, never>, ProjectSessionOverview>(
    "get_project_sessions",
    revision,
    {}
  );
}

export function restoreProjectSession(
  revision: number,
  payload: RestoreProjectSessionPayload,
  onProgress: (progress: OperationProgress) => void = () => {}
): ProgressOperationStart<ProjectSessionRestoreResult> {
  return startProgressOperation<RestoreProjectSessionPayload, ProjectSessionRestoreResult>(
    "restore_project_session",
    "restore-project-session",
    revision,
    payload,
    onProgress
  );
}

export function importArtifact(
  artifactPath: string,
  formatHint: ProjectImportFormatHint = "auto",
  expectedRevision?: number,
  onProgress: (progress: OperationProgress) => void = () => {}
): ProgressOperationStart<ImportPreview> {
  return startProgressOperation<{ artifactPath: string; formatHint: string }, ImportPreview>(
    "import_artifact",
    "import",
    expectedRevision,
    { artifactPath, formatHint },
    onProgress
  );
}

export function listPendingMapEditorHandoffs(): Promise<PendingMapEditorHandoffV1[]> {
  return invoke<PendingMapEditorHandoffV1[]>("list_pending_map_editor_handoffs")
    .then(normalizeNativeResponse);
}

export function rejectMapEditorHandoff(requestId: string): Promise<boolean> {
  return invoke<boolean>("reject_map_editor_handoff", { requestId });
}

export function takeMapEditorHandoffIngressErrors(): Promise<MapEditorHandoffIngressErrorV1[]> {
  return invoke<MapEditorHandoffIngressErrorV1[]>("take_map_editor_handoff_ingress_errors")
    .then(normalizeNativeResponse);
}

export function acceptMapEditorHandoff(
  requestId: string,
  expectedRevision: number,
  onProgress: (progress: OperationProgress) => void = () => {}
): ProgressOperationStart<ImportPreview> {
  return startProgressOperation<{ requestId: string }, ImportPreview>(
    "accept_map_editor_handoff",
    "handoff-import",
    expectedRevision,
    { requestId },
    onProgress
  );
}

export async function executeEditorCommand(
  revision: number,
  command: EditorCommand
): Promise<CommandResult<ChangeSet>> {
  const { beginOptimisticImageReplacement } = await import("./optimistic-image-preview");
  const preview = beginOptimisticImageReplacement(command);
  try {
    const result = await runWorkspaceCommand<EditorCommand, ChangeSet>("execute_command", revision, command);
    preview?.commit(result.revision);
    return result;
  } catch (error) {
    preview?.rollback();
    throw error;
  }
}

export async function queryScenarioTaxTable(
  revision: number,
  query: ScenarioTaxTableQuery
): Promise<CommandResult<ScenarioTaxTablePage>> {
  return runWorkspaceCommand<ScenarioTaxTableQuery, ScenarioTaxTablePage>(
    "query_scenario_tax_table",
    revision,
    query
  );
}

export async function planDeploy(
  revision: number,
  payload: DeployPlanRequest
): Promise<CommandResult<DeployPlan>> {
  return runWorkspaceCommand<DeployPlanRequest, DeployPlan>("plan_deploy", revision, payload);
}

export async function prepareProjectMapReplacement(
  revision: number,
  payload: PrepareProjectMapReplacementPayload
): Promise<CommandResult<ProjectMapReplacementPlan>> {
  return runWorkspaceCommand<PrepareProjectMapReplacementPayload, ProjectMapReplacementPlan>(
    "prepare_project_map_replacement",
    revision,
    payload
  );
}

export async function listProjectMaps(summaryOnly = false): Promise<import("../types/contracts").ProjectMapCatalog> {
  return invoke<import("../types/contracts").ProjectMapCatalog>("list_project_maps", { summaryOnly }).then(normalizeNativeResponse);
}

export async function listMapManagementBlockers(): Promise<import("../types/contracts").MapManagementBlocker[]> {
  return invoke<import("../types/contracts").MapManagementBlocker[]>("list_map_management_blockers").then(normalizeNativeResponse);
}

export async function checkMapImportPrerequisites(
  revision: number,
  importId?: string,
  sourceMapIds: number[] = []
): Promise<import("../types/contracts").ProjectMapCatalog> {
  return invoke<import("../types/contracts").ProjectMapCatalog>("check_map_import_prerequisites", {
    revision, importId: importId ?? null, sourceMapIds
  }).then(normalizeNativeResponse);
}

export async function manageProjectMap(
  revision: number,
  payload: import("../types/contracts").ManageProjectMapPayload
): Promise<CommandResult<ProjectMapReplacementResult>> {
  return runWorkspaceCommand("manage_project_map", revision, payload);
}

export interface ProgressInvokeStart<TResult> {
  operationId: string;
  result: Promise<TResult>;
}

export type ProgressOperationStart<TValue> = ProgressInvokeStart<CommandResult<TValue>>;

export function applyDeploy(
  revision: number,
  planId: string,
  onProgress: (progress: OperationProgress) => void
): ProgressOperationStart<DeployResult> {
  return startProgressOperation<{ planId: string }, DeployResult>(
    "apply_deploy",
    "apply-deploy",
    revision,
    { planId },
    onProgress
  );
}

export function applyProjectMapReplacement(
  revision: number,
  payload: ApplyProjectMapReplacementPayload,
  onProgress: (progress: OperationProgress) => void
): ProgressOperationStart<ProjectMapReplacementResult> {
  return startProgressOperation<ApplyProjectMapReplacementPayload, ProjectMapReplacementResult>(
    "apply_project_map_replacement",
    "replace-project-map",
    revision,
    payload,
    onProgress
  );
}

export function exportArtifact(
  revision: number,
  payload: ExportRequest,
  onProgress: (progress: OperationProgress) => void = () => {}
): ProgressOperationStart<ExportResult> {
  return startProgressOperation<ExportRequest, ExportResult>(
    "export_artifact",
    "export",
    revision,
    payload,
    onProgress
  );
}

export function exportGameProject(
  revision: number,
  payload: { targetPath: string },
  onProgress: (progress: OperationProgress) => void = () => {}
): ProgressOperationStart<ExportResult> {
  return startProgressOperation<{ targetPath: string }, ExportResult>(
    "export_game_project", "export-game-project", revision, payload, onProgress
  );
}

export function exportProjectMapResources(
  revision: number,
  payload: ExportProjectMapResourcesPayload,
  onProgress: (progress: OperationProgress) => void = () => {}
): ProgressOperationStart<ExportResult> {
  return startProgressOperation<ExportProjectMapResourcesPayload, ExportResult>(
    "export_project_map_resources",
    "export-project-map",
    revision,
    payload,
    onProgress
  );
}

export function exportImportedMapResources(
  revision: number,
  payload: ExportImportedMapResourcesPayload,
  onProgress: (progress: OperationProgress) => void = () => {}
): ProgressOperationStart<ExportResult> {
  return startProgressOperation<ExportImportedMapResourcesPayload, ExportResult>(
    "export_imported_map_resources",
    "export-imported-map",
    revision,
    payload,
    onProgress
  );
}

export async function exportAssetLibraryItem(
  revision: number,
  payload: ExportAssetLibraryItemPayload
): Promise<CommandResult<ExportResult>> {
  return runWorkspaceCommand<ExportAssetLibraryItemPayload, ExportResult>(
    "export_asset_library_item",
    revision,
    payload
  );
}

export async function inspectMumuInstallation(installationDirectory: string): Promise<MumuDeviceList> {
  return invoke<MumuDeviceList>("inspect_mumu_installation", { installationDirectory });
}

export async function listMumuDevices(mumuInstallDirectory?: string): Promise<CommandResult<MumuDeviceList>> {
  return runWorkspaceCommand<{ mumuInstallDirectory?: string }, MumuDeviceList>(
    "list_mumu_devices",
    undefined,
    { mumuInstallDirectory }
  );
}

export async function scanModOrphanResources(
  revision: number
): Promise<CommandResult<ModOrphanResourceScan>> {
  return runWorkspaceCommand<Record<string, never>, ModOrphanResourceScan>(
    "scan_mod_orphan_resources",
    revision,
    {}
  );
}

export async function removeModOrphanResources(
  revision: number,
  payload: RemoveModOrphanResourcesRequest
): Promise<CommandResult<ModOrphanRemovalReceipt>> {
  return runWorkspaceCommand<RemoveModOrphanResourcesRequest, ModOrphanRemovalReceipt>(
    "remove_mod_orphan_resources",
    revision,
    payload
  );
}

export interface BackgroundOperationStart {
  operationId: string;
  accepted: Promise<CommandResult<OperationAccepted>>;
}

export function buildRemakeApk(
  revision: number,
  payload: BuildRequest,
  onProgress: (progress: OperationProgress) => void
): BackgroundOperationStart {
  const started = startProgressOperation<BuildRequest, OperationAccepted>(
    "build_remake_apk",
    "build-remake-apk",
    revision,
    payload,
    onProgress
  );
  return { operationId: started.operationId, accepted: started.result };
}

function startProgressOperation<TPayload, TValue>(
  command: string,
  operationPrefix: string,
  revision: number | undefined,
  payload: TPayload,
  onProgress: (progress: OperationProgress) => void
): ProgressOperationStart<TValue> {
  return startProgressInvoke<TPayload, CommandResult<TValue>>(
    command,
    operationPrefix,
    revision,
    payload,
    onProgress
  );
}

function startProgressInvoke<TPayload, TResult>(
  command: string,
  operationPrefix: string,
  revision: number | undefined,
  payload: TPayload,
  onProgress: (progress: OperationProgress) => void
): ProgressInvokeStart<TResult> {
  const operationId = createOperationId(operationPrefix);
  const progressChannel = new Channel<OperationProgress>((rawProgress) => {
    const progress = normalizeNativeResponse(rawProgress);
    onProgress(progress);
    if (terminalOperationStates.has(progress.state)) {
      activeOperationChannels.delete(progressChannel);
      const details = {
        command,
        operationId: progress.operationId,
        phase: progress.phase,
        state: progress.state,
        errorCode: progress.errorCode,
        errorDetails: progress.errorDetails
      };
      if (progress.state === "failed") {
        appLogger.error("native.operation", `原生操作失败：${command}`, progress.message, details);
      } else if (progress.state === "canceled") {
        appLogger.warn("native.operation", `原生操作已取消：${command}`, details);
      } else {
        appLogger.audit("native.operation", `原生操作完成：${command}`, details);
      }
    }
  });
  activeOperationChannels.add(progressChannel);
  const request: CommandEnvelope<TPayload> = {
    apiVersion: 1,
    operationId,
    ...(revision === undefined ? {} : { expectedRevision: revision }),
    payload
  };
  appLogger.audit("native.operation", `提交原生操作：${command}`, {
    command,
    operationId,
    expectedRevision: revision ?? null
  });
  const result = invoke<TResult>(command, {
    request,
    onProgress: progressChannel
  }).then(normalizeNativeResponse).catch((error: unknown) => {
    activeOperationChannels.delete(progressChannel);
    appLogger.error("native.operation", `原生操作调用失败：${command}`, error, {
      command,
      operationId,
      expectedRevision: revision ?? null
    });
    throw error;
  });
  return { operationId, result };
}

export async function cancelOperation(
  revision: number,
  targetOperationId: string
): Promise<CommandResult<boolean>> {
  return runWorkspaceCommand<{ targetOperationId: string }, boolean>(
    "cancel_operation",
    revision,
    { targetOperationId }
  );
}

export async function runWorkspaceCommand<TPayload, TValue>(
  command: string,
  revision: number | undefined,
  payload: TPayload
): Promise<CommandResult<TValue>> {
  const request: CommandEnvelope<TPayload> = {
    apiVersion: 1,
    operationId: createOperationId(command),
    expectedRevision: revision,
    payload
  };
  appLogger.audit("workspace.command", `提交工作区命令：${command}`, {
    command,
    operationId: request.operationId,
    expectedRevision: revision
  });
  try {
    const result = normalizeNativeResponse(
      await invoke<CommandResult<TValue>>(command, { request })
    );
    appLogger.audit("workspace.command", `工作区命令完成：${command}`, {
      command,
      operationId: result.operationId,
      revision: result.revision,
      warningCount: result.warnings.length
    });
    return result;
  } catch (error) {
    appLogger.error("workspace.command", `工作区命令失败：${command}`, error, {
      command,
      operationId: request.operationId,
      expectedRevision: revision
    });
    throw error;
  }
}

export function validateProject(
  revision: number,
  onProgress: (progress: OperationProgress) => void
): ProgressOperationStart<ValidationIssue[]> {
  return startProgressOperation<Record<string, never>, ValidationIssue[]>(
    "validate_project",
    "validate-project",
    revision,
    {},
    onProgress
  );
}

export interface ViewportResponse {
  operationId: string;
  buffer: ArrayBuffer;
}

export interface ManagedImagePreviewResponse {
  operationId: string;
  revision: number;
  buffer: ArrayBuffer;
}

const PNG_SIGNATURE = Object.freeze([137, 80, 78, 71, 13, 10, 26, 10]);

export async function queryManagedImagePreview<TSelector extends object>(
  revision: number,
  payload: ManagedImagePreviewPayload<TSelector>
): Promise<ManagedImagePreviewResponse> {
  const operationId = createOperationId("managed-image-preview");
  const request: CommandEnvelope<ManagedImagePreviewPayload<TSelector>> = {
    apiVersion: 1,
    operationId,
    expectedRevision: revision,
    payload
  };
  const buffer = await invoke<ArrayBuffer>(payload.resourceId === "global-asset-library"
    ? "query_global_asset_library_thumbnail" : "query_managed_image_preview", { request });
  const bytes = new Uint8Array(buffer);
  if (
    bytes.byteLength < PNG_SIGNATURE.length
    || PNG_SIGNATURE.some((byte, index) => bytes[index] !== byte)
  ) {
    throw new Error("受管图片预览响应不是有效的 PNG 数据");
  }
  return { operationId, revision, buffer };
}

export async function exportManagedImagePreview<TSelector extends object>(
  revision: number,
  payload: ExportManagedImagePreviewPayload<TSelector>
): Promise<CommandResult<ExportResult>> {
  return runWorkspaceCommand<ExportManagedImagePreviewPayload<TSelector>, ExportResult>(
    "export_managed_image_preview",
    revision,
    payload
  );
}

export function exportCommanderBundle(
  revision: number,
  targetPath: string
): Promise<CommandResult<ExportResult>> {
  return runWorkspaceCommand<ExportRequest, ExportResult>(
    "export_commander_bundle",
    revision,
    {
      importId: "project-commander-bundle",
      format: "commander-bundle-v1",
      targetPath
    }
  );
}

export function inspectCommanderBundle(
  revision: number,
  payload: CommanderBundleInspectPayload
): Promise<CommandResult<CommanderBundleInspection>> {
  return runWorkspaceCommand<CommanderBundleInspectPayload, CommanderBundleInspection>(
    "inspect_commander_bundle",
    revision,
    payload
  );
}

export function importCommanderBundle(
  revision: number,
  payload: CommanderBundleInspectPayload
): Promise<CommandResult<CommanderBundleImportResult>> {
  return runWorkspaceCommand<CommanderBundleInspectPayload, CommanderBundleImportResult>(
    "import_commander_bundle",
    revision,
    payload
  );
}

export interface ManagedAudioPreviewResponse {
  operationId: string;
  revision: number;
  buffer: ArrayBuffer;
  mimeType: string;
}

const MAX_MANAGED_AUDIO_PREVIEW_BYTES = 40 * 1024 * 1024;

export async function queryManagedAudioPreview<TSelector extends object>(
  revision: number,
  payload: ManagedAudioPreviewPayload<TSelector>
): Promise<ManagedAudioPreviewResponse> {
  const operationId = createOperationId("managed-audio-preview");
  const request: CommandEnvelope<ManagedAudioPreviewPayload<TSelector>> = {
    apiVersion: 1,
    operationId,
    expectedRevision: revision,
    payload
  };
  const buffer = await invoke<ArrayBuffer>("query_managed_audio_preview", { request });
  const bytes = new Uint8Array(buffer);
  if (bytes.byteLength === 0 || bytes.byteLength > MAX_MANAGED_AUDIO_PREVIEW_BYTES) {
    throw new Error("受管音频预览响应超过 40 MiB 或为空");
  }
  const hasId3 = bytes.byteLength >= 3
    && bytes[0] === 0x49
    && bytes[1] === 0x44
    && bytes[2] === 0x33;
  const hasFrameSync = bytes.byteLength >= 2
    && bytes[0] === 0xff
    && (bytes[1]! & 0xe0) === 0xe0;
  const isFlac = bytes.byteLength >= 42 && bytes[0] === 0x66 && bytes[1] === 0x4c && bytes[2] === 0x61 && bytes[3] === 0x43;
  const isWav = bytes.byteLength >= 44
    && bytes[0] === 0x52 && bytes[1] === 0x49 && bytes[2] === 0x46 && bytes[3] === 0x46
    && bytes[8] === 0x57 && bytes[9] === 0x41 && bytes[10] === 0x56 && bytes[11] === 0x45;
  if (!hasId3 && !hasFrameSync && !isFlac && !isWav) {
    throw new Error("受管音频预览响应不是有效的 MP3、FLAC 或 WAV 数据");
  }
  return { operationId, revision, buffer, mimeType: isWav ? "audio/wav" : isFlac ? "audio/flac" : "audio/mpeg" };
}

export interface EventAssetPreviewResponse {
  operationId: string;
  revision: number;
  buffer: ArrayBuffer;
  mimeType: string;
}

export interface AssetLibraryItemResponse {
  operationId: string;
  revision: number;
  buffer: ArrayBuffer;
  mimeType: CanonicalAssetLibraryItem["mimeType"];
}

const MAX_EVENT_ASSET_PREVIEW_BYTES = 40 * 1024 * 1024;

function eventAssetMimeType(kind: EventAssetKind, relativePath: string): string {
  const extension = relativePath.slice(relativePath.lastIndexOf(".")).toLowerCase();
  const imageMimeTypes: Readonly<Record<string, string>> = Object.freeze({
    ".png": "image/png",
    ".jpg": "image/jpeg",
    ".jpeg": "image/jpeg",
    ".webp": "image/webp"
  });
  const audioMimeTypes: Readonly<Record<string, string>> = Object.freeze({
    ".mp3": "audio/mpeg",
    ".ogg": "audio/ogg",
    ".wav": "audio/wav"
  });
  if (kind === "media-audio" && extension in audioMimeTypes) {
    return audioMimeTypes[extension]!;
  }
  if (
    (kind === "event-image" || kind === "media-image" || kind === "popup-image")
    && extension in imageMimeTypes
  ) {
    return imageMimeTypes[extension]!;
  }
  throw new Error("事件媒体类型与冻结资源路径不匹配");
}

function hasAscii(bytes: Uint8Array, offset: number, value: string): boolean {
  return value.split("").every((character, index) => bytes[offset + index] === character.charCodeAt(0));
}

function hasEventAssetSignature(bytes: Uint8Array, mimeType: string): boolean {
  switch (mimeType) {
    case "image/png":
      return bytes.byteLength >= PNG_SIGNATURE.length
        && PNG_SIGNATURE.every((byte, index) => bytes[index] === byte);
    case "image/jpeg":
      return bytes.byteLength >= 4
        && bytes[0] === 0xff
        && bytes[1] === 0xd8
        && bytes.some((byte, index) => index > 0 && bytes[index - 1] === 0xff && byte === 0xd9);
    case "image/webp":
      return bytes.byteLength >= 12
        && hasAscii(bytes, 0, "RIFF")
        && hasAscii(bytes, 8, "WEBP");
    case "audio/mpeg":
      return bytes.byteLength >= 3
        && (hasAscii(bytes, 0, "ID3")
          || (bytes[0] === 0xff && (bytes[1]! & 0xe0) === 0xe0));
    case "audio/ogg":
      return bytes.byteLength >= 4 && hasAscii(bytes, 0, "OggS");
    case "audio/wav":
      return bytes.byteLength >= 12
        && hasAscii(bytes, 0, "RIFF")
        && hasAscii(bytes, 8, "WAVE");
    default:
      return false;
  }
}

export async function queryEventAssetPreview(
  revision: number,
  payload: EventAssetPreviewPayload,
  kind: EventAssetKind
): Promise<EventAssetPreviewResponse> {
  const operationId = createOperationId("event-asset-preview");
  const request: CommandEnvelope<EventAssetPreviewPayload> = {
    apiVersion: 1,
    operationId,
    expectedRevision: revision,
    payload
  };
  const mimeType = eventAssetMimeType(kind, payload.relativePath);
  const buffer = await invoke<ArrayBuffer>("query_event_asset_preview", { request });
  const bytes = new Uint8Array(buffer);
  if (bytes.byteLength === 0 || bytes.byteLength > MAX_EVENT_ASSET_PREVIEW_BYTES) {
    throw new Error("事件媒体预览响应超过 40 MiB 或为空");
  }
  if (!hasEventAssetSignature(bytes, mimeType)) {
    throw new Error("事件媒体预览响应与声明的资源格式不匹配");
  }
  return { operationId, revision, buffer, mimeType };
}

export async function queryEventRuntimePreview(
  revision: number,
  payload: EventRuntimePreviewPayload
): Promise<EventAssetPreviewResponse> {
  const operationId = createOperationId("event-runtime-preview");
  const request: CommandEnvelope<EventRuntimePreviewPayload> = {
    apiVersion: 1,
    operationId,
    expectedRevision: revision,
    payload
  };
  const buffer = await invoke<ArrayBuffer>("query_event_runtime_preview", { request });
  const bytes = new Uint8Array(buffer);
  if (bytes.byteLength === 0 || bytes.byteLength > MAX_EVENT_ASSET_PREVIEW_BYTES) {
    throw new Error("事件运行时预览响应超过 40 MiB 或为空");
  }
  if (!hasEventAssetSignature(bytes, "image/png")) {
    throw new Error("事件运行时预览响应不是有效的 PNG 数据");
  }
  return { operationId, revision, buffer, mimeType: "image/png" };
}

export async function queryAssetLibraryItem(
  revision: number,
  payload: AssetLibraryItemPayload,
  item: CanonicalAssetLibraryItem
): Promise<AssetLibraryItemResponse> {
  if (item.id !== payload.assetId) {
    throw new Error("素材预览请求与当前素材身份不一致");
  }
  const operationId = createOperationId("asset-library-item");
  const request: CommandEnvelope<AssetLibraryItemPayload> = {
    apiVersion: 1,
    operationId,
    expectedRevision: revision,
    payload
  };
  const buffer = await invoke<ArrayBuffer>(payload.importId === "global-asset-library"
    ? "query_global_asset_library_item" : "query_asset_library_item", { request });
  const bytes = new Uint8Array(buffer);
  if (bytes.byteLength === 0 || bytes.byteLength > 128 * 1024 * 1024) {
    throw new Error("素材预览响应为空或超过 128 MiB 安全上限");
  }
  if (bytes.byteLength !== item.byteLength || !hasEventAssetSignature(bytes, item.mimeType)) {
    throw new Error("素材预览响应与冻结媒体身份不匹配");
  }
  return { operationId, revision, buffer, mimeType: item.mimeType };
}

export async function resolveAssetLibraryItemSource(
  revision: number,
  payload: AssetLibraryItemPayload
): Promise<string> {
  const request: CommandEnvelope<AssetLibraryItemPayload> = {
    apiVersion: 1,
    operationId: createOperationId("resolve-asset-library-item-source"),
    expectedRevision: revision,
    payload
  };
  const value = normalizeNativeResponse(
    await invoke<string>(payload.importId === "global-asset-library"
      ? "resolve_global_asset_library_item_source" : "resolve_asset_library_item_source", { request })
  );
  if (!value || value !== value.trim() || value.includes("\0")) {
    throw new Error("素材库返回了无效的复用源文件路径");
  }
  return value;
}

export async function queryViewport(
  query: Omit<ViewportQuery, "operationId">
): Promise<ViewportResponse> {
  const operationId = createOperationId("viewport");
  const buffer = await invoke<ArrayBuffer>("query_viewport", {
    query: { ...query, operationId }
  });
  return { operationId, buffer };
}

export async function queryMapObjectLayout(query: Omit<ViewportQuery, 'operationId'>): Promise<ViewportResponse> {
  const operationId = createOperationId('map-object-layout');
  const buffer = await invoke<ArrayBuffer>('query_map_object_layout', { query: { ...query, operationId } });
  return { operationId, buffer };
}

export async function queryMapVisualManifest(
  revision: number,
  payload: MapVisualManifestPayload
): Promise<MapVisualManifest> {
  const request: CommandEnvelope<MapVisualManifestPayload> = {
    apiVersion: 1,
    operationId: createOperationId("map-visual-manifest"),
    expectedRevision: revision,
    payload
  };
  const manifest = normalizeNativeResponse(
    await invoke<MapVisualManifest>("query_map_visual_manifest", { request })
  );
  validateMapVisualManifest(manifest, payload.mapId);
  return manifest;
}

export async function queryMapAreaAnchor(revision: number, payload: { importId: string; mapId: number; areaId: number }): Promise<{ x: number; y: number }> {
  const point = await invoke<{ x: number; y: number }>("query_map_area_anchor", { request: {
    apiVersion: 1, operationId: createOperationId("map-area-anchor"), expectedRevision: revision, payload
  } });
  if (!Number.isFinite(point?.x) || !Number.isFinite(point?.y)) throw new Error("目标地块位置无效");
  return point;
}

export async function queryMapVisualAsset(
  revision: number,
  payload: MapVisualAssetPayload
): Promise<ArrayBuffer> {
  const request: CommandEnvelope<MapVisualAssetPayload> = {
    apiVersion: 1,
    operationId: createOperationId("map-visual-asset"),
    expectedRevision: revision,
    payload
  };
  const buffer = await invoke<ArrayBuffer>("query_map_visual_asset", { request });
  validateWebpBuffer(buffer, 16 * 1024 * 1024, 32 * 1024 * 1024, "地图视觉纹理");
  return buffer;
}

export async function queryMapAnnotationAsset(
  revision: number,
  payload: MapAnnotationAssetPayload,
  mimeType: "image/png" | "image/jpeg" | "image/webp"
): Promise<ArrayBuffer> {
  const request: CommandEnvelope<MapAnnotationAssetPayload> = {
    apiVersion: 1,
    operationId: createOperationId("map-annotation-asset"),
    expectedRevision: revision,
    payload
  };
  const buffer = await invoke<ArrayBuffer>("query_map_annotation_asset", { request });
  const bytes = new Uint8Array(buffer);
  if (
    bytes.byteLength === 0
    || bytes.byteLength > 16 * 1024 * 1024
    || !hasEventAssetSignature(bytes, mimeType)
  ) {
    throw new Error("地图图标素材响应为空、超过 16 MiB 或格式不匹配");
  }
  return buffer;
}

export async function queryMapVisualAreaMask(
  revision: number,
  payload: MapVisualAreaMaskPayload
): Promise<ArrayBuffer> {
  const request: CommandEnvelope<MapVisualAreaMaskPayload> = {
    apiVersion: 1,
    operationId: createOperationId("map-visual-area-mask"),
    expectedRevision: revision,
    payload
  };
  const buffer = await invoke<ArrayBuffer>("query_map_visual_area_mask", { request });
  const expectedBytes = Math.ceil(payload.region.width / payload.region.sampleStep)
    * Math.ceil(payload.region.height / payload.region.sampleStep)
    * 2;
  if (
    !(buffer instanceof ArrayBuffer)
    || !Number.isSafeInteger(expectedBytes)
    || expectedBytes <= 0
    || expectedBytes > 16 * 1024 * 1024
    || buffer.byteLength !== expectedBytes
  ) {
    throw new Error("地图真实地块蒙版响应与请求区域不一致或超过 16 MiB 安全上限");
  }
  return buffer;
}


export const COUNTRY_ATLAS_MAX_DECODED_BYTES = 64 * 1024 * 1024 * 4;

export async function queryCountryVisualAtlasTexture(
  revision: number,
  payload: CountryVisualAtlasTexturePayload
): Promise<ArrayBuffer> {
  const request: CommandEnvelope<CountryVisualAtlasTexturePayload> = {
    apiVersion: 1,
    operationId: createOperationId("country-visual-atlas-texture"),
    expectedRevision: revision,
    payload
  };
  const buffer = await invoke<ArrayBuffer>("query_country_visual_atlas_texture", { request });
  validateRasterBuffer(
    buffer,
    64 * 1024 * 1024,
    COUNTRY_ATLAS_MAX_DECODED_BYTES,
    `${payload.descriptorFile} Atlas 纹理`
  );
  return buffer;
}


const MAX_MAP_VISUAL_RESOURCE_FILES = 50_000;
const NATIVE_BACKGROUND_TILE_SIZE = 500;

function validateMapVisualManifest(manifest: MapVisualManifest, expectedMapId: number): void {
  if (
    !manifest
    || manifest.mapId !== expectedMapId
    || !Number.isSafeInteger(manifest.width)
    || !Number.isSafeInteger(manifest.height)
    || manifest.width <= 0
    || manifest.height <= 0
    || !Array.isArray(manifest.backgroundTiles)
    || !Array.isArray(manifest.areaAtlases)
  ) {
    throw new Error("地图视觉清单头部无效");
  }
  const backgroundCapacity = Math.ceil(manifest.width / NATIVE_BACKGROUND_TILE_SIZE)
    * Math.ceil(manifest.height / NATIVE_BACKGROUND_TILE_SIZE);
  if (!Number.isSafeInteger(backgroundCapacity)
    || manifest.backgroundTiles.length > backgroundCapacity
    || manifest.backgroundTiles.length + manifest.areaAtlases.length + Number(manifest.overview !== undefined)
      > MAX_MAP_VISUAL_RESOURCE_FILES
  ) {
    throw new Error("地图视觉资源数量与地图尺寸或地图包容量不一致");
  }
  const assetKeys = new Set<string>();
  if (manifest.retainedBackground !== undefined) {
    const retained = manifest.retainedBackground;
    if (!retained || typeof retained.sourceIdentity !== "string"
      || retained.sourceIdentity.trim().length === 0
      || manifest.backgroundTiles.length === 0
      || manifest.areaAtlases.length !== 0
    ) {
      throw new Error("地图保留背景合成合同无效");
    }
    for (const ids of [retained.bakedLabelIds, retained.bakedAnnotationIds]) {
      if (!Array.isArray(ids) || ids.some((id) => typeof id !== "string" || id.length === 0)
        || new Set(ids).size !== ids.length) {
        throw new Error("地图保留背景包含无效或重复的烘焙对象标识");
      }
    }
  }
  if (manifest.overview !== undefined) {
    const overview = manifest.overview;
    const expectedAssetKey = `maps/${expectedMapId}/assets/minimap-overview.webp`;
    if (
      !overview
      || overview.assetKey !== expectedAssetKey
      || !Number.isSafeInteger(overview.pixelWidth)
      || !Number.isSafeInteger(overview.pixelHeight)
      || overview.pixelWidth <= 0
      || overview.pixelHeight <= 0
      || overview.pixelWidth > 3_072
      || overview.pixelHeight > 3_072
      || overview.pixelWidth * overview.pixelHeight > 6_291_456
      || Math.abs(
        overview.pixelWidth * manifest.height - overview.pixelHeight * manifest.width
      ) > manifest.width + manifest.height
      || assetKeys.has(overview.assetKey)
    ) {
      throw new Error("地图视觉清单包含无效概览资源");
    }
    assetKeys.add(overview.assetKey);
  }
  for (const tile of manifest.backgroundTiles) {
    validateMapVisualAssetKey(tile.assetKey, assetKeys);
    if (![tile.x, tile.y, tile.width, tile.height, tile.textureX, tile.textureY]
      .every((value) => Number.isSafeInteger(value) && value >= 0)
      || tile.width <= 0
      || tile.height <= 0
      || tile.x + tile.width > manifest.width
      || tile.y + tile.height > manifest.height
    ) {
      throw new Error("地图视觉清单包含无效背景瓦片");
    }
  }
  const areaIds = new Set<number>();
  for (const atlas of manifest.areaAtlases) {
    validateMapVisualAssetKey(atlas.assetKey, assetKeys);
    if (!Array.isArray(atlas.frames) || atlas.frames.length > 100_000) {
      throw new Error("地图视觉清单包含无效地块图集");
    }
    for (const frame of atlas.frames) {
      if (
        !Number.isSafeInteger(frame.areaId)
        || frame.areaId < 0
        || areaIds.has(frame.areaId)
        || ![frame.x, frame.y, frame.width, frame.height]
          .every((value) => Number.isSafeInteger(value) && value >= 0)
        || frame.width <= 0
        || frame.height <= 0
        || frame.x + frame.width > 8_192
        || frame.y + frame.height > 8_192
        || ![frame.referenceX, frame.referenceY].every(Number.isSafeInteger)
      ) {
        throw new Error("地图视觉清单包含无效或重复的地块帧");
      }
      areaIds.add(frame.areaId);
    }
  }
}

function validateMapVisualAssetKey(assetKey: string, seen: Set<string>): void {
  if (
    typeof assetKey !== "string"
    || !/^(?:[A-Za-z0-9_]+|map[1-9][0-9]*_[1-9][0-9]*@2x)\.webp$/.test(assetKey)
    || assetKey.length > 128
    || seen.has(assetKey)
  ) {
    throw new Error("地图视觉清单包含无效或重复的资源键");
  }
  seen.add(assetKey);
}

export interface WebpDimensions {
  readonly width: number;
  readonly height: number;
  readonly decodedBytes: number;
}

export interface RasterImageInfo extends WebpDimensions {
  readonly mimeType: "image/png" | "image/webp";
}

function validateRasterBuffer(
  buffer: ArrayBuffer,
  maximumBytes: number,
  maximumDecodedBytes: number,
  label: string
): void {
  if (buffer.byteLength > maximumBytes) {
    throw new Error(`${label}超过 ${(maximumBytes / (1024 * 1024)).toFixed(0)} MiB 文件上限`);
  }
  const dimensions = inspectRasterImage(buffer, label);
  if (dimensions.decodedBytes > maximumDecodedBytes) {
    throw new Error(
      `${label}解码后超过 ${(maximumDecodedBytes / (1024 * 1024)).toFixed(0)} MiB 内存上限`
    );
  }
}

export function inspectRasterImage(buffer: ArrayBuffer, label = "图片"): RasterImageInfo {
  const bytes = new Uint8Array(buffer);
  if (PNG_SIGNATURE.every((byte, index) => bytes[index] === byte)) {
    const view = new DataView(buffer);
    if (
      bytes.byteLength < 33
      || view.getUint32(8, false) !== 13
      || ascii(bytes, 12, 16) !== "IHDR"
      || bytes[26] !== 0
      || bytes[27] !== 0
      || bytes[28]! > 1
    ) {
      throw new Error(`${label}的 PNG 头部无效或不完整`);
    }
    return {
      ...validateImageDimensions(view.getUint32(16, false), view.getUint32(20, false), label),
      mimeType: "image/png"
    };
  }
  return { ...inspectWebpDimensions(buffer, label), mimeType: "image/webp" };
}

function validateWebpBuffer(
  buffer: ArrayBuffer,
  maximumBytes: number,
  maximumDecodedBytes: number,
  label: string
): void {
  if (buffer.byteLength > maximumBytes) {
    throw new Error(`${label}超过 ${(maximumBytes / (1024 * 1024)).toFixed(0)} MiB 文件上限`);
  }
  const dimensions = inspectWebpDimensions(buffer, label);
  if (dimensions.decodedBytes > maximumDecodedBytes) {
    throw new Error(
      `${label}解码后超过 ${(maximumDecodedBytes / (1024 * 1024)).toFixed(0)} MiB 内存上限`
    );
  }
}

export function inspectWebpDimensions(buffer: ArrayBuffer, label = "WebP"): WebpDimensions {
  const bytes = new Uint8Array(buffer);
  if (bytes.byteLength < 20) throw new Error(`${label}的 WebP 头部不完整`);
  const view = new DataView(buffer);
  if (ascii(bytes, 0, 4) !== "RIFF" || ascii(bytes, 8, 12) !== "WEBP") {
    throw new Error(`${label}不是有效的 WebP 数据`);
  }
  if (view.getUint32(4, true) + 8 !== bytes.byteLength) {
    throw new Error(`${label}声明长度与实际响应不一致`);
  }
  const chunkSize = view.getUint32(16, true);
  if (chunkSize > bytes.byteLength - 20) {
    throw new Error(`${label}的 WebP 图像块长度无效`);
  }
  const chunkType = ascii(bytes, 12, 16);
  let width = 0;
  let height = 0;
  if (chunkType === "VP8X") {
    if (chunkSize < 10 || bytes.byteLength < 30 || (bytes[20]! & 0x02) !== 0) {
      throw new Error(`${label}的 VP8X 头部无效或包含不支持的动画`);
    }
    width = 1 + readUint24(bytes, 24);
    height = 1 + readUint24(bytes, 27);
  } else if (chunkType === "VP8L") {
    if (chunkSize < 5 || bytes.byteLength < 25 || bytes[20] !== 0x2f) {
      throw new Error(`${label}的 VP8L 头部无效`);
    }
    const bits = view.getUint32(21, true);
    width = 1 + (bits & 0x3fff);
    height = 1 + ((bits >>> 14) & 0x3fff);
  } else if (chunkType === "VP8 ") {
    if (
      chunkSize < 10
      || bytes.byteLength < 30
      || bytes[23] !== 0x9d
      || bytes[24] !== 0x01
      || bytes[25] !== 0x2a
    ) {
      throw new Error(`${label}的 VP8 头部无效`);
    }
    width = view.getUint16(26, true) & 0x3fff;
    height = view.getUint16(28, true) & 0x3fff;
  } else {
    throw new Error(`${label}不包含受支持的 WebP 图像块`);
  }
  return validateImageDimensions(width, height, label);
}

function validateImageDimensions(width: number, height: number, label: string): WebpDimensions {
  const decodedBytes = width * height * 4;
  if (
    !Number.isSafeInteger(width)
    || !Number.isSafeInteger(height)
    || width <= 0
    || height <= 0
    || width > 8_192
    || height > 8_192
    || !Number.isSafeInteger(decodedBytes)
  ) {
    throw new Error(`${label}的解码尺寸无效或超过 8192px 边长上限`);
  }
  return { width, height, decodedBytes };
}

function readUint24(bytes: Uint8Array, offset: number): number {
  return bytes[offset]! | (bytes[offset + 1]! << 8) | (bytes[offset + 2]! << 16);
}

function ascii(bytes: Uint8Array, start: number, end: number): string {
  return String.fromCharCode(...bytes.subarray(start, end));
}
