<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from "vue";
import { Download, Eye, FolderInput, FolderOpen, LoaderCircle, Map as MapIcon, Plus, RefreshCw, Search, Trash2, X } from "@lucide/vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { isTauriRuntime, listMapManagementBlockers, listProjectMaps } from "../../services/tauri-client";
import { selectLocalFile, selectLocalDirectory } from "../../services/native-dialog";
import { useWorkspaceStore } from "../../stores/workspace";
import { useShellStore } from "../../stores/shell";
import type { ManageProjectMapPayload, MapManagementBlocker, ProjectMapCatalog, ProjectMapCatalogEntry } from "../../types/contracts";
import ConfirmDialog from "../ui/ConfirmDialog.vue";
import MapResourceDialog from "../MapResourceDialog.vue";
import { workspaceLeaveGuardRegistry } from "../../workspace-leave-guards";
import { commandErrorMessage } from "../../i18n/command-error";
import { pendingImportedProjectMaps, projectMapCatalogCache } from "../../services/project-map-catalog-cache";

const workspace = useWorkspaceStore();
const shell = useShellStore();
const dialog = ref<HTMLElement | null>(null);
const searchInput = ref<HTMLInputElement | null>(null);
const { trapFocus } = useDialogFocus(dialog, () => searchInput.value);
const catalog = ref<ProjectMapCatalog | null>(projectMapCatalogCache.peek(workspace.summary));
let catalogSummary = catalog.value ? workspace.summary : null;
const pendingMaps = computed(() => pendingImportedProjectMaps(workspace.importedProjectArtifacts, workspace.summary?.rootPath ?? ""));
const search = ref("");
const loading = ref(false);
const applying = ref(false);
const error = ref("");
const receipt = ref("");
const editing = ref<ProjectMapCatalogEntry | null>(null);
const name = ref("");
const renameInput = ref<HTMLInputElement | null>(null);
const renamingMapId = ref<number | null>(null);
const adding = ref(false);
const sourceImportId = ref("");
const sourceMapId = ref(0);
const targetMapId = ref(1);
const pending = ref<ManageProjectMapPayload | null>(null);
const selectedMapIds = ref<number[]>([]);
const pendingCleanupMaps = ref<ProjectMapCatalogEntry[]>([]);
const deletionDescription = computed(() => {
  const maps = pendingCleanupMaps.value;
  const files = [...new Set(maps.flatMap(map => map.scenarioFiles))];
  return `同时删除 ${files.length} 个关联剧本及专属事件，清理地图资源与列表绑定。执行前自动备份，共享素材保留。`;
});
const pendingDeployment = ref(false);
const blockers = ref<MapManagementBlocker[]>([]);
const projectMapBlockers = computed(() => blockers.value.filter(item => item.kind === "project-map"));
const importedMapBlockers = computed(() => blockers.value.filter(item => item.kind === "imported-map"));
const resourceBlockers = computed(() => blockers.value.filter(item => ["scenario", "event", "resource"].includes(item.kind)));
const unsavedBlockers = computed(() => blockers.value.filter(item => item.kind === "unsaved"));

async function loadBlockers(): Promise<void> {
  if (!isTauriRuntime() || !workspace.summary) { blockers.value = []; return; }
  const session = workspace.projectSessionGeneration;
  try {
    const result = await listMapManagementBlockers();
    if (session === workspace.projectSessionGeneration) blockers.value = result;
  } catch { if (session === workspace.projectSessionGeneration) blockers.value = []; }
}

async function applyProjectMapEdits(): Promise<void> {
  if (busy.value) return;
  applying.value = true;
  error.value = "";
  receipt.value = "";
  try {
    for (const blocker of projectMapBlockers.value) {
      const artifact = workspace.importedProjectArtifacts.find(item => item.importId === blocker.importId);
      const mapIds = blocker.mapIds.length ? blocker.mapIds : artifact?.maps.map(map => map.mapId) ?? [];
      if (!await workspace.applyProjectMapEdits(blocker.importId, mapIds)) {
        error.value = workspace.errorMessage || "地图修改未能应用，原地图已保留，可重试。";
        return;
      }
    }
    receipt.value = "地图修改已应用到游戏工程。";
  } finally { applying.value = false; }
  await refresh(false);
}

async function saveUnsavedEdits(): Promise<void> {
  if (busy.value) return;
  await workspace.flushPendingWrites();
  if (!await workspace.saveCheckpoint()) error.value = workspace.errorMessage || "保存未完成，请重试。";
  await loadBlockers();
}
const busy = computed(() => applying.value || Boolean(workspace.busyAction) || workspace.backgroundOperationActive);
const closeLocked = computed(() => busy.value
  || Boolean(pending.value) || pendingDeployment.value);
const rows = computed(() => (catalog.value?.maps ?? []).filter((map) =>
  `${map.mapId} ${map.name}`.toLocaleLowerCase().includes(search.value.trim().toLocaleLowerCase())));
const pendingMapSwitches = computed(() => {
  const normalize = (path: string) => path.replaceAll("\\", "/").replace(/\/+$/u, "").toLocaleLowerCase();
  const assets = `${normalize(workspace.summary?.rootPath ?? "")}/app/src/main/assets/`;
  return workspace.importedScenarioArtifacts.filter((artifact) => {
    if (!artifact.scenario || !workspace.summary?.pendingDeploymentImportIds.includes(artifact.importId)) return false;
    const path = normalize(artifact.artifactPath);
    if (!path.startsWith(assets) || path.slice(assets.length).includes("/")) return false;
    const file = path.slice(assets.length);
    return catalog.value?.maps.some((map) => map.mapId !== artifact.scenario!.mapId
      && map.scenarioFiles.some((name) => name.toLocaleLowerCase() === file));
  });
});

function currentScenarioFiles(map: ProjectMapCatalogEntry): string[] {
  const moved = new Set(pendingMapSwitches.value.map((artifact) => artifact.artifactPath.replaceAll("\\", "/").split("/").at(-1)!.toLocaleLowerCase()));
  return [...map.scenarioFiles.filter((file) => !moved.has(file.toLocaleLowerCase())),
    ...pendingMapSwitches.value.filter((artifact) => artifact.scenario?.mapId === map.mapId)
      .map((artifact) => artifact.artifactPath.replaceAll("\\", "/").split("/").at(-1)!)];
}

function pendingSwitchFrom(map: ProjectMapCatalogEntry): boolean {
  return map.scenarioFiles.length > 0 && currentScenarioFiles(map).length === 0;
}

async function preparePendingResources(): Promise<void> {
  if (busy.value || !await workspace.saveCheckpoint()) return;
  const plan = await workspace.planScenarioResourcesDeployment();
  if (!plan || plan.blocked) {
    error.value = plan?.reasons.join("；") || workspace.errorMessage || "无法应用换图，请检查待部署资源";
    workspace.clearDeploymentPlan();
    return;
  }
  pendingDeployment.value = true;
}

async function applyPendingResources(): Promise<void> {
  if (busy.value) return;
  if (!await workspace.applyDeployment()) {
    error.value = workspace.errorMessage || "应用资源失败，地图未删除";
    return;
  }
  pendingDeployment.value = false;
  await refresh();
}

function cancelPendingResources(): void {
  if (busy.value) return;
  pendingDeployment.value = false;
  workspace.clearDeploymentPlan();
}
const sources = computed(() => workspace.mapNavigationArtifacts.flatMap((artifact) => artifact.maps.map((map) => ({
  importId: artifact.importId, mapId: map.mapId, label: `${map.name} · #${map.mapId} · ${artifact.artifactPath.replaceAll("\\", "/").split("/").at(-1)}`
}))));
const sourceKey = computed({
  get: () => JSON.stringify([sourceImportId.value, sourceMapId.value]),
  set: (value: string) => { const [id, map] = JSON.parse(value) as [string, number]; sourceImportId.value = id; sourceMapId.value = map; }
});
const canAdd = computed(() => sourceImportId.value && sourceMapId.value > 0
  && Number.isInteger(targetMapId.value) && targetMapId.value > 0 && targetMapId.value <= 39999
  && !catalog.value?.maps.some((map) => map.mapId === targetMapId.value));

onMounted(() => { if (workspace.mapResourceDialogMode === "manage") void refresh(false); });
watch([() => workspace.summary, () => workspace.writeInProgress, () => workspace.backgroundOperationActive, loading], () => {
  if (workspace.mapResourceDialogMode === "manage" && !busy.value && !workspace.writeInProgress
    && workspace.summary?.revision !== catalogSummary?.revision) void refresh(false);
});
watch(() => workspace.mapResourceDialogMode, (mode) => {
  if (mode === "manage") {
    void refresh(false);
    void nextTick(() => searchInput.value?.focus());
  }
});
watch(catalog, value => {
  if (value) selectedMapIds.value = selectedMapIds.value.filter(id => value.maps.some(map => map.mapId === id));
});

async function refresh(force = true): Promise<void> {
  if (busy.value || loading.value) return;
  const summary = workspace.summary;
  if (!summary) return;
  void loadBlockers();
  catalogSummary = summary;
  const cached = projectMapCatalogCache.peek(summary);
  if (!force && cached) { catalog.value = cached; return; }
  const artifact = workspace.currentProjectMapArtifact;
  if (!force && artifact?.maps.length) {
    const resources = workspace.scenarioResources;
    catalog.value = { rootPath: summary.rootPath, fingerprint: "", missingScenarioLists: false,
      maps: artifact.maps.map(map => ({ mapId: map.mapId, name: map.name, width: map.width,
        height: map.height, areaCount: map.areaCount,
        scenarioFiles: resources.filter(resource => resource.catalogPreview?.scenario.mapId === map.mapId)
          .map(resource => resource.fileName) })) };
    projectMapCatalogCache.publish(summary, catalog.value);
  }
  loading.value = true;
  if (force) error.value = "";
  try {
    if (!isTauriRuntime()) throw new Error("浏览器预览不能读取本地工程地图，请在桌面应用中管理。");
    const result = await projectMapCatalogCache.load(summary, () => listProjectMaps(!force), true);
    if (workspace.summary === summary) catalog.value = result;
  } catch (cause) {
    if (workspace.summary === summary) {
      catalog.value = null;
      error.value = commandErrorMessage(cause).message;
    }
  }
  finally { loading.value = false; }
}

function close(): void { if (!closeLocked.value) workspace.closeMapResourceDialog(); }
async function startRename(map: ProjectMapCatalogEntry): Promise<void> {
  if (busy.value || renamingMapId.value !== null) return;
  editing.value = map;
  name.value = map.name;
  adding.value = false;
  error.value = "";
  await nextTick();
  renameInput.value?.focus();
  renameInput.value?.select();
}

async function saveName(): Promise<void> {
  const map = editing.value;
  const summary = workspace.summary;
  if (!map || !summary || renamingMapId.value !== null) return;
  const nextName = name.value.trim();
  if (!nextName || [...nextName].length > 200 || /[\u0000-\u001f\u007f-\u009f]/u.test(nextName)) {
    error.value = "地图名称须为 1 到 200 个字符，不能包含控制字符";
    return;
  }
  if (nextName === map.name) { editing.value = null; return; }
  const session = workspace.projectSessionGeneration;
  renamingMapId.value = map.mapId;
  error.value = "";
  try {
    const result = await workspace.manageProjectMap({ action: "rename", mapId: map.mapId,
      rootPath: summary.rootPath, fingerprint: "", expectedName: map.name, name: nextName, confirm: true });
    if (workspace.projectSessionGeneration !== session) return;
    if (!result) { error.value = workspace.errorMessage || "地图名称保存失败，请重试"; return; }
    editing.value = null;
    await refresh(false);
  } finally { renamingMapId.value = null; }
}
function startAdd(): void {
  editing.value = null;
  adding.value = true;
  targetMapId.value = 1;
  while (catalog.value?.maps.some((map) => map.mapId === targetMapId.value)) targetMapId.value++;
  const first = sources.value[0];
  sourceImportId.value = first?.importId ?? "";
  sourceMapId.value = first?.mapId ?? 0;
}

async function appendImportedMaps(importId: string, mapIds: number[]): Promise<void> {
  const rootPath = workspace.summary?.rootPath;
  const session = workspace.projectSessionGeneration;
  if (!rootPath) return;
  const checked = await workspace.prepareMapImport(importId, mapIds);
  if (workspace.summary?.rootPath !== rootPath || workspace.projectSessionGeneration !== session) return;
  if (!checked) {
    error.value = workspace.errorMessage || "地图追加检查未完成，来源已保留，可重试。";
    void loadBlockers();
    return;
  }
  const result = await workspace.manageProjectMap({
    action: "import", mapId: 0, rootPath, fingerprint: checked.fingerprint,
    importId, sourceMapIds: mapIds, confirm: true
  });
  if (!result) {
    error.value = workspace.errorMessage || "地图追加未完成，来源已保留，可重试。";
    void loadBlockers();
    return;
  }
  adding.value = false;
  editing.value = null;
  selectedMapIds.value = [];
  receipt.value = `已自动追加 ${mapIds.length} 张地图。`;
  if (result.reloadError || workspace.errorMessage) {
    error.value = `地图已追加，但编辑副本载入未完成：${result.reloadError?.message ?? workspace.errorMessage}`;
  }
}

async function addImportedMap(importId: string, mapId: number): Promise<void> {
  if (busy.value) return;
  applying.value = true;
  error.value = "";
  receipt.value = "";
  try {
    await appendImportedMaps(importId, [mapId]);
  } catch (cause) {
    error.value = commandErrorMessage(cause).message;
  } finally {
    applying.value = false;
  }
  if (!error.value) await refresh(false);
}

async function chooseSource(kind: "package" | "project"): Promise<void> {
  if (busy.value || !workspace.summary) return;
  const rootPath = workspace.summary.rootPath;
  const session = workspace.projectSessionGeneration;
  const isCurrent = () => workspace.summary?.rootPath === rootPath
    && workspace.projectSessionGeneration === session;
  loading.value = true;
  error.value = "";
  receipt.value = "";
  try {
    const path = kind === "project"
      ? await selectLocalDirectory("选择来源游戏工程")
      : await selectLocalFile("选择地图包或 APK", [{ name: "地图资源", extensions: ["zip", "apk"] }]);
    if (!path || !isCurrent()) return;
    const imported = await workspace.importProjectArtifact(path, kind === "project" ? "native-source" : "auto", { activateMap: false });
    if (!isCurrent()) return;
    if (!imported?.maps.length) { error.value = workspace.errorMessage || "来源中没有可追加的地图"; return; }
    sourceImportId.value = imported.importId;
    sourceMapId.value = imported.maps[0]?.mapId ?? 0;
  } catch (cause) { error.value = commandErrorMessage(cause).message; }
  finally { loading.value = false; }
  if (!error.value) await refresh(false);
}

async function requestAction(action: ManageProjectMapPayload["action"], mapId: number, removeMapIds: number[] = [mapId]): Promise<void> {
  if (!catalog.value || busy.value) return;
  if (action === "rename") { await saveName(); return; }
  if (!catalog.value.fingerprint || catalogSummary !== workspace.summary) {
    await refresh();
    if (!catalog.value?.fingerprint || catalogSummary !== workspace.summary) return;
  }
  pendingCleanupMaps.value = action === "delete"
    ? catalog.value.maps.filter(map => removeMapIds.includes(map.mapId)).map(map => ({ ...map, scenarioFiles: [...map.scenarioFiles] }))
    : [];
  pending.value = { action, mapId, rootPath: catalog.value.rootPath, fingerprint: catalog.value.fingerprint, confirm: true,
    ...(action === "delete" ? { removeMapIds: [...removeMapIds], removeBindings: true } : {}),
    ...(action === "add" ? { importId: sourceImportId.value, sourceMapId: sourceMapId.value } : {}) };
}

async function apply(): Promise<void> {
  if (!pending.value || busy.value) return;
  const operation = pending.value;
  const session = workspace.projectSessionGeneration;
  applying.value = true;
  try {
    await workspace.flushPendingWrites();
    if (session !== workspace.projectSessionGeneration) return;
    const result = await workspace.manageProjectMap(operation);
    if (!result) { error.value = workspace.errorMessage || "地图操作未完成"; pending.value = null; void loadBlockers(); return; }
    pending.value = null;
    selectedMapIds.value = [];
    adding.value = false;
    editing.value = null;
    receipt.value = "";
  } finally { applying.value = false; }
  await refresh(false);
}

async function view(map: ProjectMapCatalogEntry): Promise<void> {
  if (busy.value) return;
  const session = workspace.projectSessionGeneration;
  void workspace.saveCheckpoint({ background: true });
  let artifact = workspace.currentProjectMapArtifact ?? undefined;
  if (!artifact?.maps.some((candidate) => candidate.mapId === map.mapId)) artifact = undefined;
  if (!artifact && workspace.summary) {
    artifact = await workspace.importProjectArtifact(workspace.summary.rootPath, "native-source") ?? undefined;
  }
  if (session !== workspace.projectSessionGeneration) return;
  if (!artifact) { error.value = workspace.errorMessage || "当前工程地图编辑副本载入失败。"; return; }
  if (!workspace.previewImportedMap(artifact.importId, map.mapId)) {
    error.value = "地图编辑副本已失效，请刷新工程。";
    return;
  }
  shell.activateModule("map");
  workspace.closeMapResourceDialog();
}

</script>

<template>
  <Teleport to="body">
    <div v-show="workspace.mapResourceDialogMode === 'manage'" class="map-manager-backdrop" @click.self="close">
      <section ref="dialog" class="map-manager glass-modal" role="dialog" aria-modal="true" aria-labelledby="map-manager-title" tabindex="-1" :aria-busy="busy" @keydown="!pending && !pendingDeployment && trapFocus($event)" @keydown.esc.stop.prevent="close">
        <header class="map-manager-header">
          <MapIcon :size="23" aria-hidden="true" /><h2 id="map-manager-title">地图管理</h2>
          <button class="icon-button" type="button" :disabled="closeLocked" aria-label="关闭地图管理" title="关闭" @click="close"><X :size="19" /></button>
        </header>
        <div class="map-manager-toolbar">
          <label class="workspace-search"><Search :size="17" /><input ref="searchInput" v-model="search" type="search" aria-label="搜索地图" placeholder="名称或地图编号" /></label>
          <button class="button button--primary" type="button" :disabled="busy || !catalog" @click="startAdd"><Plus :size="17" />追加地图</button>
          <button v-if="selectedMapIds.length" class="button button--quiet" type="button" :disabled="busy || selectedMapIds.length >= (catalog?.maps.length ?? 0)" @click="requestAction('delete', selectedMapIds[0]!, selectedMapIds)"><Trash2 :size="17" />删除已选 {{ selectedMapIds.length }} 张</button>
          <button class="icon-button" type="button" :disabled="busy" aria-label="刷新地图" title="刷新" @click="refresh()"><RefreshCw :size="17" /></button>
          <button class="icon-button" type="button" :disabled="busy" aria-label="导入地图资源" title="导入地图资源" @click="workspace.openMapResourceDialog('import')"><FolderInput :size="17" /></button>
          <button class="icon-button" type="button" :disabled="busy" aria-label="导出地图资源" title="导出地图资源" @click="workspace.openMapResourceDialog('export')"><Download :size="17" /></button>
        </div>
        <p v-if="loading && !catalog" class="map-manager-status" role="status"><LoaderCircle class="operation-spinner" :size="18" />正在读取工程地图…</p>
        <p v-if="error" class="form-error" role="alert">{{ error }}</p>
        <p v-if="receipt" class="map-manager-status" role="status">{{ receipt }}</p>
        <div v-if="projectMapBlockers.length" class="map-manager-repair">
          <span>工程地图 {{ projectMapBlockers.map(item => item.label).join("、") }} 有已保存但尚未应用到游戏工程的修改。应用后才能删除、追加或替换地图。</span>
          <button class="button button--quiet" type="button" :disabled="busy" @click="applyProjectMapEdits">应用地图修改</button>
        </div>
        <div v-if="importedMapBlockers.length" class="map-manager-repair">
          <span>已导入的地图 {{ importedMapBlockers.map(item => item.label).join("、") }} 有尚未追加到工程的修改。请在下方“追加至工程”，或通过导出保存后再删除其它地图。</span>
        </div>
        <div v-if="unsavedBlockers.length" class="map-manager-repair">
          <span>{{ unsavedBlockers.map(item => item.label).join("、") }} 还有未保存的编辑。</span>
          <button class="button button--quiet" type="button" :disabled="busy" @click="saveUnsavedEdits">立即保存</button>
        </div>
        <div v-if="resourceBlockers.length && !pendingMapSwitches.length" class="map-manager-repair">
          <span>{{ resourceBlockers.map(item => item.label).slice(0, 3).join("、") }}{{ resourceBlockers.length > 3 ? ` 等 ${resourceBlockers.length} 项` : "" }} 有尚未应用到游戏工程的修改。</span>
          <button class="button button--quiet" type="button" :disabled="busy" @click="preparePendingResources">应用待部署资源</button>
        </div>
        <div v-if="pendingMapSwitches.length" class="map-manager-repair">
          <span>{{ pendingMapSwitches.length }} 个剧本已换图，但游戏工程仍使用旧地图。应用待部署资源后可删除不再引用的地图。</span>
          <button class="button button--quiet" type="button" :disabled="busy" @click="preparePendingResources">应用待部署资源</button>
        </div>
        <div v-if="catalog?.missingScenarioLists" class="map-manager-repair">
          <span>剧本列表缺失，无法新建战役或剧本。</span>
          <button class="button button--quiet" type="button" :disabled="busy" @click="requestAction('initialize', 0)">初始化空剧本列表</button>
        </div>
        <form v-if="adding" class="map-manager-edit" @submit.prevent="canAdd && requestAction('add', targetMapId)">
          <label>来源地图<select v-model="sourceKey" :disabled="busy"><option :value="JSON.stringify(['', 0])" disabled>选择已导入地图</option><option v-for="source in sources" :key="JSON.stringify([source.importId, source.mapId])" :value="JSON.stringify([source.importId, source.mapId])">{{ source.label }}</option></select></label>
          <button class="icon-button" type="button" :disabled="busy" title="选择地图包或 APK" aria-label="选择地图包或 APK" @click="chooseSource('package')"><FolderInput :size="18" /></button>
          <button class="icon-button" type="button" :disabled="busy" title="从其它游戏工程提取" aria-label="从其它游戏工程提取" @click="chooseSource('project')"><FolderOpen :size="18" /></button>
          <label>新地图编号<input v-model.number="targetMapId" type="number" min="1" max="39999" required :disabled="busy" /></label>
          <button class="button button--primary" type="submit" :disabled="busy || !canAdd">追加</button>
          <button class="icon-button" type="button" :disabled="busy" aria-label="取消追加" title="取消" @click="adding = false"><X :size="17" /></button>
        </form>
        <div class="map-manager-table-wrap">
          <table class="map-manager-table"><thead><tr><th scope="col">选择 / 编号</th><th scope="col">地图</th><th scope="col">尺寸 / 地块</th><th scope="col">关联剧本</th><th scope="col">操作</th></tr></thead><tbody>
            <tr v-for="map in rows" :key="map.mapId">
              <td><label class="map-manager-selection"><input v-model="selectedMapIds" type="checkbox" :value="map.mapId" :disabled="busy" :aria-label="`选择地图 ${map.name}`" />#{{ map.mapId }}</label></td>
              <td>
                <form v-if="editing?.mapId === map.mapId" class="map-manager-name-form" @submit.prevent="saveName">
                  <input :ref="element => renameInput = element as HTMLInputElement | null" v-model="name" :aria-label="`地图 #${map.mapId} 名称`" maxlength="200" required :readonly="renamingMapId === map.mapId" @blur="saveName" @keydown.esc.stop.prevent="editing = null" />
                </form>
                <button v-else class="map-manager-name" type="button" :disabled="busy || renamingMapId !== null" :aria-label="`修改地图 ${map.name} 名称`" title="点击修改名称" @click="startRename(map)">{{ map.name }}</button>
              </td><td>{{ map.width }} × {{ map.height }}<small>{{ map.areaCount }} 个地块</small></td>
              <td :title="currentScenarioFiles(map).join('\n')">{{ currentScenarioFiles(map).length }} 个<small v-if="pendingSwitchFrom(map)">换图尚未应用到游戏工程</small></td>
              <td><div class="map-manager-row-actions">
                <button class="icon-button" type="button" :disabled="busy" :aria-label="`无遮罩预览地图 ${map.name}`" title="无遮罩展示全图" @click="view(map)"><Eye :size="17" /></button>
                <button class="icon-button" type="button" :disabled="busy || catalog?.maps.length === 1" :aria-label="`删除地图 ${map.name}及关联剧本`" :title="catalog?.maps.length === 1 ? '须保留一张地图；导入新地图时可清理全部旧地图' : '删除地图、关联剧本及专属事件'" @click="requestAction('delete', map.mapId)"><Trash2 :size="17" /></button>
              </div></td>
            </tr>
            <tr v-if="!loading && !rows.length"><td colspan="5">{{ search ? '没有匹配的地图' : '没有可用地图' }}</td></tr>
          </tbody></table>
        </div>
        <div v-if="pendingMaps.length" class="map-manager-table-wrap">
          <table class="map-manager-table"><thead><tr><th>已导入，待追加至工程</th><th>尺寸 / 地块</th><th>操作</th></tr></thead><tbody>
            <tr v-for="map in pendingMaps" :key="`${map.importId}:${map.mapId}`">
              <td>{{ map.name }} · #{{ map.mapId }}</td><td>{{ map.width }} × {{ map.height }}<small>{{ map.areaCount }} 个地块</small></td>
              <td><button class="button button--quiet" :disabled="busy || !catalog" @click="addImportedMap(map.importId, map.mapId)"><Plus :size="16" />追加至工程</button></td>
            </tr>
          </tbody></table>
        </div>
        <footer class="map-manager-footer"><span>{{ catalog?.maps.length ?? 0 }} 张地图</span><button class="button button--quiet" type="button" :disabled="closeLocked" @click="close">关闭</button></footer>
      </section>
    </div>
  </Teleport>
  <MapResourceDialog v-if="workspace.mapResourceDialogMode === 'import' || workspace.mapResourceDialogMode === 'export'" />
  <ConfirmDialog v-if="pendingDeployment" title="应用待部署资源" description="将应用当前工程所有待部署的剧本、事件及共享资源（不含地图），包括尚未应用的其他编辑。完成后刷新地图关联信息，不会自动删除地图。" :busy="busy" :z-index="320" @close="cancelPendingResources" @confirm="applyPendingResources" />
  <ConfirmDialog v-if="pending" :title="pending.action === 'delete' ? `删除 ${pendingCleanupMaps.length} 张地图及关联资源` : pending.action === 'add' ? `追加地图 #${pending.mapId}` : pending.action === 'rename' ? '保存地图名称' : '初始化剧本列表'" :description="pending.action === 'delete' ? deletionDescription : pending.action === 'rename' ? '仅更新地图名称，当前画布、选区和其它编辑保持不变。' : pending.action === 'initialize' ? '仅补建缺失的空列表，不覆盖现有列表；存在剧本文件时会拒绝推测修复。' : '将写入当前工程。现有国家资源、其它地图和剧本保持不变。'" :danger="pending.action === 'delete'" :busy="busy" :z-index="320" @close="pending = null" @confirm="apply">
    <div v-if="pending.action === 'delete'" class="map-manager-cleanup-list" aria-label="待删除地图与剧本">
      <details v-for="map in pendingCleanupMaps" :key="map.mapId">
        <summary>{{ map.name }} · #{{ map.mapId }}<small>{{ map.scenarioFiles.length }} 个剧本</small></summary>
        <ul v-if="map.scenarioFiles.length"><li v-for="file in map.scenarioFiles" :key="file">{{ file }}</li></ul>
        <p v-else>没有关联剧本</p>
      </details>
    </div>
  </ConfirmDialog>
</template>

<style scoped>
.map-manager-selection { display: flex; align-items: center; gap: 8px; white-space: nowrap; }
.map-manager-cleanup-list { max-height: min(38dvh, 300px); overflow: auto; border: 1px solid var(--border-subtle); border-radius: 8px; font-size: 0.8rem; }
.map-manager-cleanup-list details + details { border-top: 1px solid var(--border-subtle); }
.map-manager-cleanup-list summary { padding: 10px 12px; cursor: pointer; overflow-wrap: anywhere; }
.map-manager-cleanup-list small { margin-left: 8px; color: var(--text-muted); }
.map-manager-cleanup-list ul, .map-manager-cleanup-list p { margin: 0 12px 12px; color: var(--text-secondary); overflow-wrap: anywhere; }
.map-manager-backdrop { position: fixed; inset: 0; z-index: 280; display: grid; place-items: center; padding: 20px; background: var(--overlay-backdrop); }
.map-manager { width: min(980px, 100%); max-height: calc(100dvh - 40px); display: flex; flex-direction: column; border-radius: 8px; overflow: auto; }
.map-manager-header, .map-manager-toolbar, .map-manager-footer, .map-manager-repair { display: flex; align-items: center; gap: 12px; padding: 16px 20px; }
.map-manager-header h2 { flex: 1; margin: 0; font-size: 19px; }
.map-manager-toolbar { flex-wrap: wrap; border-block: 1px solid var(--border-color, #d9e2e6); }
.workspace-search { flex: 1; min-width: 180px; }
.map-manager-status, .form-error { margin: 10px 20px; display: flex; gap: 8px; overflow-wrap: anywhere; }
.map-manager-repair { background: var(--warning-surface, #fff5d7); color: var(--text-primary); flex-wrap: wrap; }
.map-manager-edit { display: flex; align-items: end; gap: 10px; padding: 16px 20px; flex-wrap: wrap; }
.map-manager-edit label { display: grid; gap: 6px; flex: 1; min-width: 120px; }
.map-manager-edit input, .map-manager-edit select { width: 100%; min-width: 0; }
.map-manager-table-wrap { overflow: auto; flex: 1; min-height: 140px; }
.map-manager-table { border-collapse: collapse; width: 100%; font-size: 13px; }
.map-manager-table th, .map-manager-table td { padding: 12px 16px; text-align: left; border-bottom: 1px solid var(--border-color, #d9e2e6); }
.map-manager-table th { position: sticky; top: 0; background: var(--surface-solid, #f1f5f6); }
.map-manager-table td:nth-child(2) { overflow-wrap: anywhere; max-width: 260px; }
.map-manager-table small { display: block; opacity: .7; margin-top: 4px; }
.map-manager-row-actions { display: flex; gap: 4px; }
.map-manager-name { padding: 4px 0; border: 0; background: transparent; color: inherit; font: inherit; text-align: left; cursor: text; overflow-wrap: anywhere; }
.map-manager-name:hover { text-decoration: underline; text-underline-offset: 3px; }
.map-manager-name:focus-visible { outline: 2px solid var(--accent-color, #69a8b8); outline-offset: 4px; }
.map-manager-name-form input { width: 100%; min-width: 100px; font: inherit; }
.map-manager-footer { justify-content: space-between; }
@media (max-width: 640px) { .map-manager-backdrop { padding: 8px; } .map-manager { max-height: calc(100dvh - 16px); } .map-manager-table { min-width: 580px; } }
</style>
