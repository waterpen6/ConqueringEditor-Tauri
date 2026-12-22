import { watch } from "vue";
import { appLogger } from "./app-logger";
import type { useWorkspaceStore } from "../stores/workspace";
import type { useShellStore } from "../stores/shell";
import type { ImportedMapSummary } from "../types/contracts";

declare global {
  interface Window {
    __CE_MAP_LOAD_BENCHMARK__?: { rootPath: string; mapId: number; startedAtUnixMs: number; switches?: boolean };
    __CE_RUN_MAP_SWITCH_BENCHMARK__?: () => Promise<void>;
  }
}

let started = false;
let completed = false;
let measured: { id: number; mapId: number; scenarioFile?: string; startedAt: number; resolve: () => void } | null = null;
let sequence = 0;
const stages = new Set<string>();

async function measureSwitch(mapId: number, scenarioFile: string | undefined, action: () => unknown): Promise<void> {
  const id = ++sequence;
  const frame = new Promise<void>((resolve, reject) => {
    const timeout = window.setTimeout(() => { measured = null; reject(new Error(`切换 ${id} 超过 120 秒`)); }, 120_000);
    measured = { id, mapId, scenarioFile, startedAt: performance.now(), resolve: () => { clearTimeout(timeout); resolve(); } };
  });
  appLogger.audit("map.switch.start", "开始切换计时", { id, mapId, scenarioFile });
  await action();
  await frame;
}

export async function runSwitches(workspace: ReturnType<typeof useWorkspaceStore>): Promise<void> {
  const artifact = workspace.importedArtifact!;
  const maps = artifact.maps;
  const selected = workspace.selectedImportedMap?.mapId;
  const ordered = [...maps.filter(map => map.mapId !== selected), ...maps.filter(map => map.mapId === selected)];
  for (const map of [...ordered, ...ordered]) {
    await measureSwitch(map.mapId, undefined, () => workspace.previewImportedMap(artifact.importId, map.mapId));
  }
  const resources = workspace.scenarioResources;
  appLogger.audit("map.switch.catalog", "剧本切换测试目录", resources.map(r => ({ resourceId: r.resourceId, fileName: r.fileName, mode: r.mode })));
  const groups = new Map<string, Array<(typeof resources)[number]>>();
  for (const resource of resources) {
    const key = `${resource.mode}:${resource.catalogPreview?.scenario.mapId ?? "unknown"}`;
    const group = groups.get(key) ?? [];
    group.push(resource);
    groups.set(key, group);
  }
  const targets = [...groups.values()].flatMap(group =>
    [...group].sort((a, b) => (b.catalogPreview?.scenario.areaCount ?? 0) - (a.catalogPreview?.scenario.areaCount ?? 0)).slice(0, 2)
  );
  for (const resource of [...targets, ...targets]) {
    if (workspace.importedScenarioArtifact?.scenario?.fileName === resource.fileName && !workspace.mapPreviewRequest) {
      await measureSwitch(maps[0]!.mapId, undefined, () => workspace.previewImportedMap(artifact.importId, maps[0]!.mapId));
    }
    await measureSwitch(-1, resource.fileName, async () => {
      if (!await workspace.loadScenarioResource(resource.resourceId)) throw new Error(workspace.errorMessage || "剧本切换失败");
    });
    appLogger.audit("map.switch.scene", "剧本显示资源盘点", {
      fileName: resource.fileName, countries: workspace.importedScenarioArtifact?.scenario?.countries.length,
      atlases: workspace.countryVisuals?.atlases.map(a => ({ descriptor: a.descriptorFile, sprites: a.sprites.length })),
      buildings: workspace.gameplayRules?.scenarios?.find(s => s.file === resource.fileName)?.buildings?.length ?? 0
    });
  }
  appLogger.audit("map.switch.complete", "地图与剧本切换测试完成", { count: sequence });
}


export async function runMapLoadBenchmark(
  workspace: ReturnType<typeof useWorkspaceStore>, shell: ReturnType<typeof useShellStore>
): Promise<void> {
  const request = window.__CE_MAP_LOAD_BENCHMARK__;
  if (!request || started) return;
  started = true;
  benchmarkWorkspace = workspace;
  window.__CE_RUN_MAP_SWITCH_BENCHMARK__ = () => runSwitches(workspace);
  appLogger.audit("map.benchmark.start", "开始地图完整加载计时", request);
  try {
    if (!await workspace.openProject(request.rootPath)) throw new Error(workspace.errorMessage);
    const idle = () => !workspace.busyAction && !workspace.backgroundOperationActive;
    if (!idle()) await new Promise<void>(resolve => {
      const stop = watch(idle, value => { if (value) { stop(); resolve(); } });
    });
    if (!await workspace.ensureModuleResources("map")) throw new Error(workspace.errorMessage || "地图资源未载入");
    if (!workspace.importedArtifact?.maps.some(map => map.mapId === request.mapId)) throw new Error("计时目标地图不存在");
    workspace.previewImportedMap(workspace.importedArtifact.importId, request.mapId);
    if (!shell.activateModule("map")) throw new Error("地图模块切换被阻断");
    appLogger.audit("map.benchmark.data", "全部地图数据载入完成", {
      elapsedMs: Date.now() - request.startedAtUnixMs,
      maps: workspace.importedArtifact.maps.map(map => ({ mapId: map.mapId, width: map.width, height: map.height, areaCount: map.areaCount }))
    });
  } catch (error) {
    appLogger.error("map.benchmark.failed", "地图加载计时失败", error);
  }
}

export function recordMapLoadBenchmarkStage(map: Pick<ImportedMapSummary, "mapId">, stage: string, details?: unknown): void {
  const request = window.__CE_MAP_LOAD_BENCHMARK__;
  const key = `${sequence}:${map.mapId}:${stage}`;
  if (!started || !request || stages.has(key)) return;
  stages.add(key);
  appLogger.audit(measured ? "map.switch.stage" : "map.benchmark.stage", stage, {
    id: measured?.id, mapId: map.mapId,
    elapsedMs: measured ? Math.round(performance.now() - measured.startedAt) : Date.now() - request.startedAtUnixMs, details
  });
}

export function recordMapLoadBenchmarkFrame(map: ImportedMapSummary, scenarioFile?: string): void {
  if (measured && (measured.mapId === -1 || measured.mapId === map.mapId) && measured.scenarioFile === scenarioFile) {
    const elapsedMs = Math.round(performance.now() - measured.startedAt);
    appLogger.audit("map.switch.ready", "目标地图及剧本资源已完成实际绘制", {
      id: measured.id, elapsedMs, limitMs: scenarioFile ? 3_000 : 1_000,
      withinLimit: elapsedMs <= (scenarioFile ? 3_000 : 1_000), mapId: map.mapId, scenarioFile
    });
    const finished = measured;
    measured = null;
    
    window.setTimeout(finished.resolve, 500);
  }
  recordMapLoadBenchmarkStage(map, "frame-ready");
  const request = window.__CE_MAP_LOAD_BENCHMARK__;
  if (!started || completed || !request || request.mapId !== map.mapId) return;
  completed = true;
  const elapsedMs = Date.now() - request.startedAtUnixMs;
  appLogger.audit("map.benchmark.ready", "地图数据、可交互视口及所需纹理已完成绘制", {
    elapsedMs, withinFiveSeconds: elapsedMs <= 5_000,
    mapId: map.mapId, width: map.width, height: map.height, areaCount: map.areaCount
  });
  if (request.switches) {
    const workspace = benchmarkWorkspace!;
    window.setTimeout(() => void runSwitches(workspace).catch(error => appLogger.error("map.switch.failed", "切换测试失败", error)), 500);
  }
}

let benchmarkWorkspace: ReturnType<typeof useWorkspaceStore> | null = null;
