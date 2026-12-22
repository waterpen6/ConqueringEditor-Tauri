<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { Check, ChevronDown, ImagePlus, Plus, RotateCcw, Trash2, X } from "@lucide/vue";
import ToggleSwitch from "../ui/ToggleSwitch.vue";
import { scenarioCreationReady, scenarioLifecycleTargetReady } from '../../features/scenario-lifecycle';
import ManagedImageThumbnail from "../common/ManagedImageThumbnail.vue";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import { selectAssetSource } from "../../services/asset-source-picker";
import { listProjectMaps } from "../../services/tauri-client";
import { pendingImportedProjectMaps, projectMapCatalogCache } from "../../services/project-map-catalog-cache";
import { commandErrorMessage } from "../../i18n/command-error";
import type {
  CampaignCardAtlasImagePreviewPayload,
  CampaignCardSeries,
  ScenarioMode
} from "../../types/contracts";
import { CAMPAIGN_CARD_ATLASES_IMPORT_ID } from "../interface/resource-presenters";

const props = withDefaults(defineProps<{
  mode: ScenarioMode;
  variant?: "full" | "create-only";
}>(), {
  variant: "full"
});
const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const createDialog = ref<HTMLDialogElement | null>(null);
const seriesSelector = ref<HTMLDetailsElement | null>(null);
const deleteDialog = ref<HTMLDialogElement | null>(null);
const resetDialog = ref<HTMLDialogElement | null>(null);
const title = ref("");
const series = ref<CampaignCardSeries>("axis");
const mapId = ref(1);
const entryAssetImportId = ref("");
const conquestThumbnailSourcePath = ref("");
const deleteApproved = ref(false);
const loadingMaps = ref(false);
const mapLoadError = ref("");
const projectMapOptions = ref<{ id: number; name: string }[]>([]);
const battleScenarioSeries: readonly CampaignCardSeries[] = [
  "axis",
  "allies",
  "wto",
  "nato"
];
const dedicatedBattleEntryLevelLimit = 999;

const scenarios = computed(() =>
  workspace.importedScenarioArtifacts.filter(
    (artifact) => artifact.scenario?.mode === props.mode
  )
);
const scenarioOptions = computed(() => {
  const importedByPath = new Map(
    scenarios.value.map((artifact) => [normalizedPath(artifact.artifactPath), artifact] as const)
  );
  const catalogPaths = new Set<string>();
  const options = workspace.scenarioResources
    .filter((resource) => resource.mode === props.mode)
    .map((resource) => {
      const path = normalizedPath(resource.artifactPath);
      catalogPaths.add(path);
      const imported = importedByPath.get(path);
      return {
        key: resource.resourceId,
        value: imported?.importId ?? `catalog:${resource.resourceId}`,
        label: resource.fileName
      };
    });
  for (const artifact of scenarios.value) {
    if (catalogPaths.has(normalizedPath(artifact.artifactPath))) continue;
    options.push({
      key: artifact.importId,
      value: artifact.importId,
      label: artifact.scenario?.fileName ?? artifact.artifactPath
    });
  }
  return options;
});
const activeImportId = computed(() =>
  workspace.importedScenarioArtifact?.scenario?.mode === props.mode
    ? workspace.importedScenarioArtifact.importId
    : ""
);
const activeScenario = computed(() =>
  workspace.importedScenarioArtifact?.scenario?.mode === props.mode
    ? workspace.importedScenarioArtifact.scenario
    : null
);
const mapOptions = computed(() => projectMapOptions.value);
const pendingMaps = computed(() => pendingImportedProjectMaps(workspace.importedProjectArtifacts, workspace.summary?.rootPath ?? ""));
const entryAssetOptions = computed(() => workspace.importedBattleEntryCandidateArtifacts);
const battleNextLevelBySeries = computed<Record<CampaignCardSeries, number>>(() => {
  const maximum: Record<CampaignCardSeries, number> = {
    axis: 0,
    allies: 0,
    wto: 0,
    nato: 0
  };
  for (const entry of workspace.scenarioRuntimeIdentity?.entries ?? []) {
    const entrySeries = entry.series as CampaignCardSeries | undefined;
    if (
      entry.mode !== "battle"
      || !entrySeries
      || !battleScenarioSeries.includes(entrySeries)
      || !Number.isInteger(entry.level)
    ) continue;
    maximum[entrySeries] = Math.max(maximum[entrySeries], entry.level ?? 0);
  }
  return {
    axis: maximum.axis + 1,
    allies: maximum.allies + 1,
    wto: maximum.wto + 1,
    nato: maximum.nato + 1
  };
});
const nextBattleLevel = computed(() => battleNextLevelBySeries.value[series.value]);
const dedicatedEntryAssetsSupported = computed(() =>
  nextBattleLevel.value <= dedicatedBattleEntryLevelLimit
);
const creationReady = computed(() => scenarioCreationReady(workspace.scenarioRuntimeIdentity));
const activeLifecycleReady = computed(() => scenarioLifecycleTargetReady(workspace.scenarioRuntimeIdentity, activeScenario.value));
const busy = computed(() =>
  Boolean(workspace.busyAction)
  || loadingMaps.value
  || workspace.backgroundOperationActive
);
const deleteConfirmed = computed(() =>
  deleteApproved.value && Boolean(activeScenario.value)
);
const titleByteLength = computed(() => new TextEncoder().encode(title.value.trim()).byteLength);
const localValidationError = computed(() => {
  if (title.value.trim() && titleByteLength.value > 512) {
    return t("error.title-bytes", "场景标题不能超过 512 个 UTF-8 字节。");
  }
  return "";
});
const createDisabledReason = computed(() => {
  const identity = workspace.scenarioRuntimeIdentity;
  if (!creationReady.value) return (identity?.creationReady === undefined
    ? identity?.blockers : identity.creationBlockers)?.slice(0, 2).join("；")
    || t("unavailable", "场景运行身份尚未通过校验，请在地图管理中检查剧本列表");
  const capability = workspace.scenarioCreateCapability(props.mode);
  if (capability?.status !== "supported" && (capability || props.mode === "battle")) {
    return t(
      props.mode === "battle" ? "battle-create-unavailable" : "unavailable",
      capability?.message
        ?? "战役创建能力当前不可用"
    );
  }
  return "";
});
const canCreate = computed(() =>
  !createDisabledReason.value
  && !localValidationError.value
  && title.value.trim().length > 0
  && titleByteLength.value <= 512
  && mapOptions.value.some((map) => map.id === mapId.value)
  && (props.mode !== "battle" || battleScenarioSeries.includes(series.value))
  && (props.mode !== "conquest" || Boolean(conquestThumbnailSourcePath.value))
);
const lifecycleDescriptionId = computed(() => `scenario-${props.mode}-lifecycle-unavailable`);
const localizedError = computed(() =>
  workspace.scenarioEditMessage
    ? locale.localizeMessage(workspace.scenarioEditMessage)
    : ""
);

function campaignCardRequest(seriesId: CampaignCardSeries): CampaignCardAtlasImagePreviewPayload | null {
  if (!workspace.campaignCardAtlases?.cards.some((card) => card.series === seriesId)) return null;
  return {
    resourceId: CAMPAIGN_CARD_ATLASES_IMPORT_ID,
    selector: { series: seriesId, layer: "composition" }
  };
}

function seriesFileName(seriesId: CampaignCardSeries): string {
  return workspace.campaignCardAtlases?.cards.find((card) => card.series === seriesId)?.baseSpriteName
    ?? `${seriesId}.png`;
}

function selectSeries(seriesId: CampaignCardSeries): void {
  series.value = seriesId;
  seriesSelector.value?.removeAttribute("open");
}

function t(key: string, fallback: string): string {
  const module = props.mode === "conquest" ? "conquest" : "campaign";
  return locale.t(`${module}.scenario.workspace.lifecycle.${key}`, {}, fallback);
}

async function activateScenario(event: Event): Promise<void> {
  const value = (event.target as HTMLSelectElement).value;
  if (!value || busy.value) return;
  if (value.startsWith("catalog:")) {
    await workspace.loadScenarioResource(value.slice("catalog:".length), true);
    return;
  }
  workspace.activateImportedScenario(value);
}

function normalizedPath(value: string): string {
  return value.replace(/\\/gu, "/").replace(/\/+$/gu, "").toLocaleLowerCase();
}

async function openCreate(): Promise<void> {
  if (createDisabledReason.value) return;
  workspace.clearScenarioEditError();
  title.value = "";
  series.value = "axis";
  const activeMapId = workspace.selectedImportedMap?.mapId;
  mapId.value = activeMapId !== undefined
    && mapOptions.value.some((map) => map.id === activeMapId)
    ? activeMapId
    : mapOptions.value[0]?.id ?? 1;
  entryAssetImportId.value = "";
  conquestThumbnailSourcePath.value = "";
  seriesSelector.value?.removeAttribute("open");
  createDialog.value?.showModal();
  await refreshProjectMaps(activeMapId);
}

async function refreshProjectMaps(preferredMapId = mapId.value): Promise<void> {
  const summary = workspace.summary;
  if (!summary || loadingMaps.value) return;
  const cached = projectMapCatalogCache.peek(summary);
  if (cached) {
    mapLoadError.value = cached.maps.length ? "" : "工程没有地图，请先通过地图管理追加地图。";
    projectMapOptions.value = cached.maps.map((map) => ({ id: map.mapId, name: map.name }));
    mapId.value = cached.maps.some((map) => map.mapId === preferredMapId) ? preferredMapId : cached.maps[0]?.mapId ?? 1;
    return;
  }
  loadingMaps.value = true;
  mapLoadError.value = "";
  projectMapOptions.value = [];
  try {
    const catalog = await projectMapCatalogCache.load(summary, listProjectMaps);
    if (workspace.summary !== summary) return;
    projectMapOptions.value = catalog.maps.map((map) => ({ id: map.mapId, name: map.name }));
    mapId.value = catalog.maps.some((map) => map.mapId === preferredMapId)
      ? preferredMapId : catalog.maps[0]?.mapId ?? 1;
    if (!catalog.maps.length) mapLoadError.value = "工程没有地图，请先通过地图管理追加地图。";
  } catch (error) {
    mapLoadError.value = commandErrorMessage(error).message;
  } finally {
    loadingMaps.value = false;
    if (workspace.summary !== summary && createDialog.value?.open) void refreshProjectMaps();
  }
}

watch([() => workspace.summary, () => workspace.busyAction, () => workspace.backgroundOperationActive], () => {
  if (createDialog.value?.open && !busy.value) void refreshProjectMaps();
});

function closeCreate(): void {
  if (!busy.value) createDialog.value?.close();
}

async function submitCreate(): Promise<void> {
  if (createDisabledReason.value || localValidationError.value) return;
  const created = await workspace.createScenario(
    props.mode,
    mapId.value,
    title.value.trim(),
    props.mode === "battle" ? series.value : null,
    props.mode === "battle" && dedicatedEntryAssetsSupported.value
      ? entryAssetImportId.value
      : null,
    props.mode === "conquest" ? conquestThumbnailSourcePath.value : null
  );
  if (created) createDialog.value?.close();
}

function sourceFileName(path: string): string {
  return path.replace(/\\/gu, "/").split("/").pop() || path;
}

async function selectConquestThumbnail(): Promise<void> {
  if (busy.value) return;
  const sourcePath = await selectAssetSource({
    title: "选择新征服剧本缩略图",
    filterName: "图片文件",
    extensions: ["png", "jpg", "jpeg", "webp"],
    libraryKinds: ["image"],
    importKind: "image"
  });
  if (sourcePath) conquestThumbnailSourcePath.value = sourcePath;
}

watch(dedicatedEntryAssetsSupported, (supported) => {
  if (!supported) entryAssetImportId.value = "";
});

function openDelete(): void {
  workspace.clearScenarioEditError();
  deleteApproved.value = false;
  deleteDialog.value?.showModal();
}

function closeDelete(): void {
  if (!busy.value) deleteDialog.value?.close();
}

async function submitDelete(): Promise<void> {
  const importId = activeImportId.value;
  if (!importId || !deleteConfirmed.value) return;
  const deleted = await workspace.deleteScenario(importId);
  if (deleted) deleteDialog.value?.close();
}

function openReset(): void {
  workspace.clearScenarioEditError();
  resetDialog.value?.showModal();
}

function closeReset(): void {
  if (!busy.value) resetDialog.value?.close();
}

async function submitReset(): Promise<void> {
  const importId = activeImportId.value;
  if (!importId) return;
  const reset = await workspace.resetScenarioToImportedSnapshot(importId);
  if (reset) resetDialog.value?.close();
}
</script>

<template>
  <div class="scenario-lifecycle-controls" :aria-busy="busy">
    <label v-if="variant === 'full'" class="scenario-lifecycle-select">
      <span class="visually-hidden">{{ t("select", "切换场景") }}</span>
      <select
        :value="activeImportId"
        :disabled="busy || scenarioOptions.length === 0"
        :aria-label="t('select', '切换场景')"
        @change="activateScenario"
      >
        <option v-if="scenarioOptions.length === 0" value="">{{ t("empty", "没有可用场景") }}</option>
        <option v-else-if="!activeImportId" value="" disabled>{{ t("select-placeholder", "请选择场景") }}</option>
        <option
          v-for="option in scenarioOptions"
          :key="option.key"
          :value="option.value"
        >{{ option.label }}</option>
      </select>
    </label>
    <button
      class="button button--primary"
      type="button"
      :disabled="busy || createDisabledReason !== ''"
      :title="createDisabledReason || t('create', '新建场景')"
      :aria-describedby="createDisabledReason ? lifecycleDescriptionId : undefined"
      @click="openCreate"
    >
      <Plus :size="17" aria-hidden="true" />{{ t("create", "新建场景") }}
    </button>
    <span
      v-if="createDisabledReason"
      :id="lifecycleDescriptionId"
      class="scenario-lifecycle-unavailable"
    >{{ createDisabledReason }}</span>
    <button
      v-if="variant === 'full'"
      class="icon-button"
      type="button"
      :disabled="busy || !activeLifecycleReady || !activeScenario"
      :aria-label="t('reset', '恢复导入快照')"
      :title="t('reset', '恢复导入快照')"
      @click="openReset"
    >
      <RotateCcw :size="17" aria-hidden="true" />
    </button>
    <button
      v-if="variant === 'full'"
      class="icon-button scenario-lifecycle-delete"
      type="button"
      :disabled="busy || !activeLifecycleReady || !activeScenario"
      :aria-label="t('delete', '删除当前场景')"
      :title="t('delete', '删除当前场景')"
      @click="openDelete"
    >
      <Trash2 :size="17" aria-hidden="true" />
    </button>

    <dialog ref="createDialog" class="scenario-lifecycle-dialog" @cancel.prevent="closeCreate">
      <form class="scenario-lifecycle-form" @submit.prevent="submitCreate">
        <header>
          <div>
            <p class="eyebrow">{{ t("create-eyebrow", "编辑副本") }}</p>
            <h2>{{ t("create-title", "新建场景") }}</h2>
          </div>
          <button
            class="icon-button"
            type="button"
            :disabled="busy"
            :aria-label="t('close', '关闭')"
            :title="t('close', '关闭')"
            @click="closeCreate"
          ><X :size="18" aria-hidden="true" /></button>
        </header>
        <label>
          <span>{{ t("field-title", "场景标题") }}</span>
          <input v-model="title" required maxlength="512" autocomplete="off" />
        </label>
        <label>
          <span>{{ t("field-map", "场景地图") }}</span>
          <select v-model.number="mapId" required :disabled="busy">
            <option v-for="map in mapOptions" :key="map.id" :value="map.id">
              {{ map.name }} · #{{ map.id }}
            </option>
            <optgroup v-if="pendingMaps.length" label="已导入，待追加至工程">
              <option v-for="map in pendingMaps" :key="`${map.importId}:${map.mapId}`" :value="`pending:${map.importId}:${map.mapId}`" disabled>{{ map.name }} · #{{ map.mapId }}（待追加）</option>
            </optgroup>
          </select>
        </label>
        <div v-if="mode === 'battle'" class="scenario-lifecycle-field">
          <span>{{ t("field-series", "战役系列") }}</span>
          <details ref="seriesSelector" class="scenario-series-selector">
            <summary>
              <ManagedImageThumbnail
                :request="campaignCardRequest(series)"
                :revision="workspace.summary?.revision"
                :alt="`${seriesFileName(series)} 缩略图`"
                loading-label="正在读取系列缩略图"
                unavailable-label="系列缩略图不可用"
                error-label="系列缩略图读取失败"
                eager
                :interactive="false"
              />
              <strong>{{ seriesFileName(series) }}</strong>
              <ChevronDown :size="17" aria-hidden="true" />
            </summary>
            <div class="scenario-series-options" role="listbox" aria-label="选择战役系列">
              <button
                v-for="item in battleScenarioSeries"
                :key="item"
                type="button"
                role="option"
                :aria-selected="series === item"
                @click="selectSeries(item)"
              >
                <ManagedImageThumbnail
                  :request="campaignCardRequest(item)"
                  :revision="workspace.summary?.revision"
                  :alt="`${seriesFileName(item)} 缩略图`"
                  loading-label="正在读取系列缩略图"
                  unavailable-label="系列缩略图不可用"
                  error-label="系列缩略图读取失败"
                  :interactive="false"
                />
                <strong>{{ seriesFileName(item) }}</strong>
                <Check v-if="series === item" :size="17" aria-hidden="true" />
              </button>
            </div>
          </details>
        </div>
        <div v-if="mode === 'battle'" class="scenario-lifecycle-field">
          <label for="battle-entry-candidates">
            {{ t("field-entry-candidates", "专属入口素材（可选）") }}
          </label>
          <div class="scenario-lifecycle-field-control">
            <select
              id="battle-entry-candidates"
              v-model="entryAssetImportId"
              :disabled="!dedicatedEntryAssetsSupported"
              :aria-describedby="!dedicatedEntryAssetsSupported
                ? 'battle-entry-candidates-empty'
                : undefined"
            >
              <option value="">
                {{ dedicatedEntryAssetsSupported
                  ? t("entry-candidates-placeholder", "使用原游戏通用素材与动态标题")
                  : t("entry-candidates-generic-only", "第 1000 关起固定使用通用素材与动态标题") }}
              </option>
              <option
                v-for="artifact in entryAssetOptions"
                :key="artifact.importId"
                :value="artifact.importId"
              >{{ artifact.artifactPath }}</option>
            </select>
          </div>
          <p
            v-if="!dedicatedEntryAssetsSupported"
            id="battle-entry-candidates-empty"
            class="scenario-lifecycle-field-state"
            role="status"
          >{{ t("entry-candidates-generic-only-description", "三位关卡号的专属 Atlas 已到协议边界，本关将复用原游戏素材并动态显示标题。") }}</p>
        </div>
        <div v-if="mode === 'conquest'" class="scenario-lifecycle-field">
          <span>{{ t("field-thumbnail", "剧本缩略图") }}</span>
          <div class="scenario-lifecycle-field-control">
            <output
              class="scenario-lifecycle-source-path"
              :class="{ 'is-empty': !conquestThumbnailSourcePath }"
              :title="conquestThumbnailSourcePath || undefined"
            >{{ conquestThumbnailSourcePath
              ? sourceFileName(conquestThumbnailSourcePath)
              : t("thumbnail-placeholder", "尚未选择图片") }}</output>
            <button
              class="icon-button"
              type="button"
              :disabled="busy"
              :aria-label="t('select-thumbnail', '选择剧本缩略图')"
              :title="t('select-thumbnail', '选择剧本缩略图')"
              @click="selectConquestThumbnail"
            ><ImagePlus :size="18" aria-hidden="true" /></button>
          </div>
        </div>
        <p v-if="loadingMaps" role="status">正在读取工程地图…</p>
        <p v-if="mapLoadError || localValidationError || localizedError" class="form-error" role="alert">
          {{ mapLoadError || localValidationError || localizedError }}
        </p>
        <footer>
          <button class="button button--quiet" type="button" :disabled="busy" @click="closeCreate">
            {{ t("cancel", "取消") }}
          </button>
          <button class="button button--primary" type="submit" :disabled="busy || !canCreate">
            <Plus :size="17" aria-hidden="true" />{{ busy ? t("creating", "正在创建") : t("confirm-create", "创建") }}
          </button>
        </footer>
      </form>
    </dialog>

    <dialog ref="resetDialog" class="scenario-lifecycle-dialog" @cancel.prevent="closeReset">
      <form class="scenario-lifecycle-form" @submit.prevent="submitReset">
        <header>
          <div>
            <p class="eyebrow">{{ t("reset-eyebrow", "本次会话导入基线") }}</p>
            <h2>{{ t("reset-title", "恢复场景") }}</h2>
          </div>
          <button
            class="icon-button"
            type="button"
            :disabled="busy"
            :aria-label="t('close', '关闭')"
            :title="t('close', '关闭')"
            @click="closeReset"
          ><X :size="18" aria-hidden="true" /></button>
        </header>
        <p class="scenario-lifecycle-warning">{{ activeScenario?.fileName }}</p>
        <p>
          {{ t("reset-description", "场景内容及其关联标题、入口图、战役条目和事件绑定将恢复到本次载入时的状态。") }}
        </p>
        <p v-if="localizedError" class="form-error" role="alert">
          {{ localizedError }}
        </p>
        <footer>
          <button class="button button--quiet" type="button" :disabled="busy" @click="closeReset">
            {{ t("cancel", "取消") }}
          </button>
          <button class="button button--primary" type="submit" :disabled="busy || !activeScenario">
            <RotateCcw :size="17" aria-hidden="true" />{{ busy ? t("resetting", "正在恢复") : t("confirm-reset", "确认恢复") }}
          </button>
        </footer>
      </form>
    </dialog>

    <dialog ref="deleteDialog" class="scenario-lifecycle-dialog" @cancel.prevent="closeDelete">
      <form class="scenario-lifecycle-form" @submit.prevent="submitDelete">
        <header>
          <div>
            <p class="eyebrow">{{ t("delete-eyebrow", "不可静默撤销") }}</p>
            <h2>{{ t("delete-title", "删除场景") }}</h2>
          </div>
          <button
            class="icon-button"
            type="button"
            :disabled="busy"
            :aria-label="t('close', '关闭')"
            :title="t('close', '关闭')"
            @click="closeDelete"
          ><X :size="18" aria-hidden="true" /></button>
        </header>
        <p class="scenario-lifecycle-warning">{{ activeScenario?.fileName }}</p>
        <label>
          <ToggleSwitch :model-value="deleteApproved" label="我确认删除当前剧本" :disabled="busy" @update="deleteApproved = $event" />
        </label>
        <p v-if="localizedError" class="form-error" role="alert">
          {{ localizedError }}
        </p>
        <footer>
          <button class="button button--quiet" type="button" :disabled="busy" @click="closeDelete">
            {{ t("cancel", "取消") }}
          </button>
          <button
            class="button button--danger"
            type="submit"
            :disabled="busy || !deleteConfirmed"
          >
            <Trash2 :size="17" aria-hidden="true" />{{ busy ? t("deleting", "正在删除") : t("confirm-delete", "确认删除") }}
          </button>
        </footer>
      </form>
    </dialog>
  </div>
</template>

<style scoped>
.scenario-lifecycle-unavailable { max-width: 32rem; font-size: 12px; line-height: 1.5; white-space: normal; overflow-wrap: anywhere; color: var(--danger-text, #ae3244); }
</style>
