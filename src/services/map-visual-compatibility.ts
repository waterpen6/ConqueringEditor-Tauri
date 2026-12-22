import { invoke } from '@tauri-apps/api/core';
import { createNativeArtworkCompatibility, NativeArtworkWorkerClient } from '@wc2/compatibility';
import { readNativeCompatibilityArchive } from '@wc2/native-import';
import { readProjectArchive, releaseProjectAssetUrls } from '@wc2/project';
import { appLogger } from './app-logger';

 
export async function convertLegacyMapVisuals(token: string, input: ArrayBuffer, native: boolean,
  assertCurrent: () => void): Promise<string> {
  const project = native ? (await readNativeCompatibilityArchive(input)).project : await readProjectArchive(input);
  try {
  assertCurrent();
  if (project.maps.length !== 1 || !project.maps[0]?.nativeVisuals) throw new Error('旧地图未能读取完整原生视觉源，原工程已保留。');
  const compatibility = createNativeArtworkCompatibility({
    createRenderer() {
      const client = new NativeArtworkWorkerClient();
      return {
        render: (map, index, edge, signal, geometry) => client.render(map, index, edge, null,
          signal ?? new AbortController().signal, geometry),
        setMemoryBudget: (cache, working) => client.setMemoryBudget(cache, working),
        dispose: () => client.dispose()
      };
    },
    async saveBackup(_projectId, _kind, blob) {
      assertCurrent();
      return invoke<string>('write_map_visual_compatibility_blob', await blob.arrayBuffer(),
        { headers: { 'x-map-compatibility-token': token } });
    },
    async readBackup(hash) {
      const bytes = await invoke<ArrayBuffer>('read_map_visual_compatibility_blob', { token, hash });
      return new Blob([bytes]);
    },
    log(level, code, message, details) {
      if (level === 'error') appLogger.error(code, message, undefined, details);
      else appLogger.info(code, message, details);
    }
  });
  for (const replacement of await compatibility.prepareNativeArtworkUpgrade(project, assertCurrent)) {
    project.maps.find(map => map.uid === replacement.mapUid)!.nativeVisuals = replacement.nativeVisuals;
  }
  let lastPhase = '';
  const replacements = await compatibility.prepareNativeBoundaryUpgrade(project, assertCurrent, (phase, completed, total) => {
    if (phase !== lastPhase || completed === total) {
      appLogger.info('map.compatibility.progress', '地图填充兼容转换', { token, phase, completed, total });
      lastPhase = phase;
    }
  }, true);
  assertCurrent();
  if (replacements.length !== 1) throw new Error('旧地图转换缺少完整填充回执，原工程已保留。');
  return replacements[0]!.receipt;
  } finally { releaseProjectAssetUrls(project); }
}
