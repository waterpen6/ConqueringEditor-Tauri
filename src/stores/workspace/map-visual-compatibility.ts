import { invoke } from '@tauri-apps/api/core';
import { watch } from 'vue';
import { isTauriRuntime } from '../../services/tauri-client';
import { appLogger } from '../../services/app-logger';
import { normalizeNativeResponse } from '../../services/native-path';
import type { ChangeSet, CommandResult, ImportPreview } from '../../types/contracts';
import type { WorkspaceCore } from './core';
import type { WorkspaceWriteQueue } from './write-queue';

export function createAutomaticMapCompatibility(core: WorkspaceCore, writes: WorkspaceWriteQueue) {
  const checked = new Set<string>();
  const failures = new Map<string, Error>();
  const reported = new Map<string, string>();
  const retries = new Map<string, number>();
  let running: Promise<void> | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const identity = (artifact: ImportPreview, mapId: number) =>
    `${core.projectSessionGeneration.value}:${artifact.importId}:${artifact.workingCopyPath}:${mapId}`;
  const candidates = () => core.importedProjectArtifacts.value.flatMap(artifact => artifact.maps.map(map =>
    ({ artifact, mapId: map.mapId, key: identity(artifact, map.mapId) })));
  const stale = () => Object.assign(new Error('地图已有新修改，自动兼容将基于最新内容重排。'), { code: 'MAP_VISUAL_COMPATIBILITY_STALE' });
  const adopt = writes.defer(async (token: string, session: number) => {
    if (core.projectSessionGeneration.value !== session) throw stale();
    const result = normalizeNativeResponse(await invoke<CommandResult<{ artifact: ImportPreview; changeSet: ChangeSet }>>('adopt_map_visual_compatibility', { token }));
    if (core.projectSessionGeneration.value !== session) throw stale();
    core.upsertProjectArtifact(result.value.artifact, false, undefined, []);
    core.applyChangeSet(result.value.changeSet);
    core.publishOperationWarnings(result.warnings);
    return true;
  }, false, { history: 'none', priority: 'idle' });

  function schedule() {
    clearTimeout(timer);
    if (!isTauriRuntime() || !core.summary.value) return;
    const current = new Set(candidates().map(item => item.key));
    for (const key of checked) if (!current.has(key)) checked.delete(key);
    for (const key of failures.keys()) if (!current.has(key)) failures.delete(key);
    for (const key of retries.keys()) if (!current.has(key)) retries.delete(key);
    timer = setTimeout(() => { timer = undefined; void run(); }, 800);
  }

  function run(): Promise<void> {
    if (running) return running;
    if (!isTauriRuntime() || !core.summary.value) return Promise.resolve();
    const session = core.projectSessionGeneration.value;
    running = (async () => {
      for (const { artifact, mapId, key } of candidates()) {
        if (core.projectSessionGeneration.value !== session) return;
        if (checked.has(key) || failures.has(key)) continue;
        const token = crypto.randomUUID();
        const assertCurrent = () => {
          if (core.projectSessionGeneration.value !== session
            || core.projectArtifactsById.value[artifact.importId]?.workingCopyPath !== artifact.workingCopyPath) throw stale();
        };
        try {
          assertCurrent();
          const input = await invoke<ArrayBuffer>('prepare_map_visual_compatibility', { request: {
            importId: artifact.importId, mapId, workingCopyPath: artifact.workingCopyPath, token
          } });
          if (!input.byteLength) { checked.add(key); continue; }
          const { convertLegacyMapVisuals } = await import('../../services/map-visual-compatibility');
          const receipt = await convertLegacyMapVisuals(token, input, artifact.artifactKind.startsWith('native-'), assertCurrent);
          assertCurrent();
          await invoke('verify_map_visual_compatibility', { token, receipt });
          assertCurrent();
          if (!await adopt(token, session)) throw stale();
          const current = core.projectArtifactsById.value[artifact.importId];
          if (current) checked.add(identity(current, mapId));
          appLogger.info('map.compatibility', '旧地图填充已自动升级，原件与回执已保留', { importId: artifact.importId, mapId, receipt });
          
          
          return;
        } catch (error) {
          if (core.projectSessionGeneration.value !== session) return;
          if ((error as { code?: string })?.code === 'MAP_VISUAL_COMPATIBILITY_STALE') {
            const current = core.projectArtifactsById.value[artifact.importId];
            if (!current || identity(current, mapId) !== key) return;
            const attempts = (retries.get(key) ?? 0) + 1;
            retries.set(key, attempts);
            if (attempts < 3) return;
          }
          const failure = error instanceof Error ? error : new Error((error as { message?: string })?.message ?? String(error));
          failures.set(key, failure);
          appLogger.error('map.compatibility', '旧地图自动兼容未完成，原件与草稿已保留', failure, { importId: artifact.importId, mapId });
          const reportKey = `${artifact.importId}:${mapId}`;
          if (reported.get(reportKey) !== failure.message) {
            reported.set(reportKey, failure.message);
            core.setGlobalError(failure.message);
          }
        } finally {
          await invoke('finish_map_visual_compatibility', { token }).catch(error => {
            appLogger.error('map.compatibility', '释放地图兼容事务失败', error);
          });
        }
      }
    })().finally(() => {
      running = undefined;
      if (candidates().some(item => !checked.has(item.key) && !failures.has(item.key))) schedule();
    });
    return running;
  }

  async function wait(): Promise<void> {
    
    
    for (let attempt = 0; attempt < Math.max(4, candidates().length * 2 + 2); attempt++) {
      clearTimeout(timer);
      await run();
      const pending = candidates().filter(item => !checked.has(item.key));
      const failure = pending.map(item => failures.get(item.key)).find(Boolean);
      if (failure) throw failure;
      if (!pending.length) return;
    }
    throw new Error('地图仍在变化，自动兼容暂未完成；请稍后保存。原件与草稿均已保留。');
  }

  watch(() => [core.projectSessionGeneration.value, Boolean(core.summary.value), core.importedProjectArtifacts.value.map(artifact =>
    `${artifact.importId}:${artifact.workingCopyPath}`).join('|')], schedule, { immediate: true });
  watch(core.projectSessionGeneration, () => { checked.clear(); failures.clear(); reported.clear(); retries.clear(); });
  return { wait };
}
