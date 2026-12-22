<script setup lang="ts">
import {
  AlertTriangle,
  ChevronRight,
  Combine,
  Download,
  FolderArchive,
  FolderInput,
  Image as ImageIcon,
  PencilLine,
  Plus,
  Save,
  Search,
  Scissors,
  Trash2,
  Upload,
  Volume2,
  ZoomIn,
  ZoomOut
} from "@lucide/vue";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  selectExportFile,
  selectLocalDirectory,
  selectLocalFiles
} from "../../services/native-dialog";
import {
  isTauriRuntime,
  queryAssetLibraryItem
} from "../../services/tauri-client";
import { useResizableSidebar } from "../../composables/use-resizable-sidebar";
import { useLocaleStore } from "../../stores/locale";
import { useGlobalAssetLibraryStore } from "../../stores/global-asset-library";
import type {
  AssetLibraryKind,
  CanonicalAssetLibraryItem
} from "../../types/contracts";
import AssetLibraryThumbnail from "./AssetLibraryThumbnail.vue";
import ImagePreviewDialog from "../common/ImagePreviewDialog.vue";
import ConfirmDialog from "../ui/ConfirmDialog.vue";

const ASSET_LIBRARY_IMPORT_ID = "global-asset-library";
const ALL_GROUPS = "__all__";
const UNGROUPED = "__ungrouped__";
type KindFilter = "all" | "image" | "audio";
type PreviewStatus = "idle" | "loading" | "ready" | "error" | "unavailable";
type AssetLibraryContextMenu = {
  kind: "group" | "asset";
  targetId: string;
  x: number;
  y: number;
  submenuSide: "left" | "right";
};
type PendingGroupMerge = { sourceId: string; targetId: string };

const library = useGlobalAssetLibraryStore();
void library.load();
const locale = useLocaleStore();
const nativeRuntime = isTauriRuntime();
const searchQuery = ref("");
const kindFilter = ref<KindFilter>("all");
const groupFilter = ref(ALL_GROUPS);
const selectedIds = ref(new Set<string>());
const selectedAssetId = ref<string | null>(null);
const assetNameDraft = ref("");
const newGroupName = ref("");
const groupNameDraft = ref("");
const groupNameInputRef = ref<HTMLInputElement | null>(null);
const assetNameInputRef = ref<HTMLInputElement | null>(null);
const contextMenuRef = ref<HTMLElement | null>(null);
const contextMenu = ref<AssetLibraryContextMenu | null>(null);
const contextSubmenu = ref<"move" | "merge" | null>(null);
const contextSubmenuStyle = ref({ left: "0px", top: "0px" });
const deleteAssetsPending = ref(false);
const deleteGroupPending = ref<string | null>(null);
const mergeGroupPending = ref<PendingGroupMerge | null>(null);
const operationStatusKey = ref<string | null>(null);
const localError = ref("");
const imageZoom = ref(100);
const trimStartMs = ref(0);
const trimEndMs = ref(0);
const trimNameDraft = ref("");
const previewStatus = ref<PreviewStatus>("idle");
const previewUrl = ref<string | null>(null);
const imagePreviewOpen = ref(false);
let previewSequence = 0;
const {
  adjust: adjustGroupsPane,
  beginResize: beginGroupsPaneResize,
  layoutStyle: groupsPaneLayoutStyle,
  reset: resetGroupsPane,
  width: groupsPaneWidth
} = useResizableSidebar({
  storageKey: "conquering-editor.asset-library.groups-width",
  initialWidth: 220,
  minWidth: 160,
  maxWidth: 420,
  cssVariable: "--asset-library-groups-width"
});
const {
  adjust: adjustInspectorPane,
  beginResize: beginInspectorPaneResize,
  layoutStyle: inspectorPaneLayoutStyle,
  reset: resetInspectorPane,
  width: inspectorPaneWidth
} = useResizableSidebar({
  storageKey: "conquering-editor.asset-library.inspector-width",
  initialWidth: 350,
  minWidth: 260,
  maxWidth: 560,
  cssVariable: "--asset-library-inspector-width",
  direction: -1
});
const assetLibraryBodyStyle = computed(() => ({
  ...groupsPaneLayoutStyle.value,
  ...inspectorPaneLayoutStyle.value
}));

const project = computed(() => library.project);
const dirty = computed(() => library.saving || Boolean(library.writeError));
const busy = computed(() => library.loading && !library.ready);
const localizedError = computed(() => localError.value || (
  library.errorMessage
    ? locale.localizeMessage(library.errorMessage)
    : ""
));
const groups = computed(() => [...(project.value?.groups ?? [])].sort(
  (left, right) => left.order - right.order || left.name.localeCompare(right.name, locale.locale)
));
const groupById = computed(() => new Map(groups.value.map((group) => [group.id, group])));
const selectedGroup = computed(() => groupById.value.get(groupFilter.value) ?? null);
const contextGroup = computed(() => contextMenu.value?.kind === "group"
  ? groupById.value.get(contextMenu.value.targetId) ?? null
  : null
);
const filteredItems = computed(() => {
  const query = searchQuery.value.trim().toLocaleLowerCase();
  return [...(project.value?.items ?? [])]
    .filter((item) => kindFilter.value === "all"
      || (kindFilter.value === "audio" ? isAudioKind(item.kind) : item.kind === kindFilter.value))
    .filter((item) => groupFilter.value === ALL_GROUPS
      || (groupFilter.value === UNGROUPED ? item.groupId === null : item.groupId === groupFilter.value))
    .filter((item) => !query
      || item.name.toLocaleLowerCase().includes(query)
      || item.mimeType.toLocaleLowerCase().includes(query))
    .sort((left, right) => left.name.localeCompare(right.name, locale.locale));
});
const selectedAsset = computed(() => project.value?.items.find(
  (item) => item.id === selectedAssetId.value
) ?? null);
const contextAsset = computed(() => contextMenu.value?.kind === "asset"
  ? project.value?.items.find((item) => item.id === contextMenu.value?.targetId) ?? null
  : null
);

function isAudioKind(kind: AssetLibraryKind): boolean {
  return kind === "sound" || kind === "music";
}

const mergeSourceGroup = computed(() => mergeGroupPending.value
  ? groupById.value.get(mergeGroupPending.value.sourceId) ?? null
  : null
);
const mergeTargetGroup = computed(() => mergeGroupPending.value
  ? groupById.value.get(mergeGroupPending.value.targetId) ?? null
  : null
);
const allVisibleSelected = computed(() => filteredItems.value.length > 0
  && filteredItems.value.every((item) => selectedIds.value.has(item.id)));
const selectedCount = computed(() => selectedIds.value.size);
const statusKey = computed(() => operationStatusKey.value ?? (
  dirty.value ? "asset-library.status.dirty" : "asset-library.status.clean"
));
const trimmableAudio = computed(() => selectedAsset.value !== null
  && isAudioKind(selectedAsset.value.kind)
  && ["audio/mpeg", "audio/wav"].includes(selectedAsset.value.mimeType)
  && Boolean(selectedAsset.value.durationMs));
const trimStep = computed(() => (selectedAsset.value?.durationMs ?? 0) >= 1_000 ? 100 : 1);
const trimRangeValid = computed(() => trimmableAudio.value
  && trimStartMs.value >= 0
  && trimEndMs.value > trimStartMs.value
  && trimEndMs.value <= (selectedAsset.value?.durationMs ?? 0)
  && Boolean(trimNameDraft.value.trim()));

onMounted(() => {
  document.addEventListener("pointerdown", closeContextMenu);
  window.addEventListener("blur", closeContextMenu);
  window.addEventListener("resize", closeContextMenu);
});

watch(groups, (available) => {
  if (groupFilter.value !== ALL_GROUPS && groupFilter.value !== UNGROUPED
    && !available.some(group => group.id === groupFilter.value)) groupFilter.value = ALL_GROUPS;
});

watch(
  () => project.value?.items.map((item) => item.id).join("|") ?? "",
  () => {
    const available = new Set(project.value?.items.map((item) => item.id) ?? []);
    selectedIds.value = new Set([...selectedIds.value].filter((id) => available.has(id)));
    if (selectedAssetId.value && !available.has(selectedAssetId.value)) {
      selectedAssetId.value = null;
    }
  },
  { immediate: true }
);

watch(
  filteredItems,
  (items) => {
    if (selectedAssetId.value && items.some((item) => item.id === selectedAssetId.value)) return;
    selectedAssetId.value = items[0]?.id ?? null;
  },
  { immediate: true }
);

watch(selectedAsset, (item) => {
  imagePreviewOpen.value = false;
  assetNameDraft.value = item?.name ?? "";
  imageZoom.value = 100;
  trimStartMs.value = 0;
  trimEndMs.value = item?.durationMs ?? 0;
  const extension = item?.mimeType === "audio/wav" ? "wav" : "mp3";
  trimNameDraft.value = item && isAudioKind(item.kind)
    ? `${item.name.replace(/\.(mp3|wav)$/i, "")} - trimmed.${extension}`
    : "";
}, { immediate: true });

watch(selectedGroup, (group) => {
  groupNameDraft.value = group?.name ?? "";
  deleteGroupPending.value = null;
}, { immediate: true });

watch(
  [() => selectedAsset.value?.id, () => selectedAsset.value?.sha256],
  async ([id], previous) => {
    const item = selectedAsset.value;
    const revision = library.revision;
    const requestSequence = ++previewSequence;
    if (!item || id !== previous?.[0]) {
      replacePreviewUrl(null);
      previewStatus.value = item ? "loading" : "idle";
    }
    if (!item) return;
    if (!nativeRuntime || revision === undefined) {
      previewStatus.value = "unavailable";
      return;
    }
    try {
      const response = await queryAssetLibraryItem(
        revision,
        { importId: ASSET_LIBRARY_IMPORT_ID, assetId: item.id },
        item
      );
      const url = URL.createObjectURL(new Blob([response.buffer], { type: response.mimeType }));
      if (requestSequence !== previewSequence) {
        URL.revokeObjectURL(url);
        return;
      }
      replacePreviewUrl(url);
      previewStatus.value = "ready";
    } catch {
      if (requestSequence === previewSequence) previewStatus.value = "error";
    }
  },
  { immediate: true }
);

onBeforeUnmount(() => {
  previewSequence += 1;
  replacePreviewUrl(null);
  document.removeEventListener("pointerdown", closeContextMenu);
  window.removeEventListener("blur", closeContextMenu);
  window.removeEventListener("resize", closeContextMenu);
});

function replacePreviewUrl(next: string | null): void {
  if (previewUrl.value) URL.revokeObjectURL(previewUrl.value);
  previewUrl.value = next;
}

function clearOperationState(): void {
  operationStatusKey.value = null;
  localError.value = "";
}

function selectAsset(item: CanonicalAssetLibraryItem): void {
  selectedAssetId.value = item.id;
  clearOperationState();
}

function selectGroup(id: string): void {
  groupFilter.value = id;
  deleteGroupPending.value = null;
  clearOperationState();
}

function openGroupContextMenu(event: MouseEvent, groupId: string): void {
  selectGroup(groupId);
  openItemContextMenu(event, "group", groupId);
}

function openAssetContextMenu(event: MouseEvent, item: CanonicalAssetLibraryItem): void {
  selectAsset(item);
  openItemContextMenu(event, "asset", item.id);
}

function openItemContextMenu(
  event: MouseEvent,
  kind: AssetLibraryContextMenu["kind"],
  targetId: string
): void {
  const width = 220;
  const height = 144;
  contextSubmenu.value = null;
  contextMenu.value = {
    kind,
    targetId,
    x: Math.max(8, Math.min(event.clientX, window.innerWidth - width - 8)),
    y: Math.max(8, Math.min(event.clientY, window.innerHeight - height - 8)),
    submenuSide: "right"
  };
  void nextTick(() => contextMenuRef.value?.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus());
}

function closeContextMenu(): void {
  contextMenu.value = null;
  contextSubmenu.value = null;
}

async function openContextSubmenu(kind: "move" | "merge", focus = false): Promise<void> {
  const menu = contextMenu.value;
  const trigger = contextMenuRef.value?.querySelector<HTMLButtonElement>("[aria-haspopup='menu']");
  if (!menu || !trigger || trigger.disabled) return;
  contextSubmenu.value = kind;
  await nextTick();
  if (contextMenu.value !== menu || contextSubmenu.value !== kind) return;
  const submenu = contextMenuRef.value?.querySelector<HTMLElement>(".asset-library-context-submenu");
  if (!submenu) return;
  const anchor = trigger.getBoundingClientRect();
  const bounds = submenu.getBoundingClientRect();
  const right = anchor.right + 6;
  menu.submenuSide = right + bounds.width + 8 <= window.innerWidth ? "right" : "left";
  contextSubmenuStyle.value = {
    left: `${Math.max(8, Math.min(menu.submenuSide === "right" ? right : anchor.left - bounds.width - 6, window.innerWidth - bounds.width - 8))}px`,
    top: `${Math.max(8, Math.min(anchor.top - 5, window.innerHeight - bounds.height - 8))}px`
  };
  if (focus) submenu.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
}

function onContextMenuKeydown(event: KeyboardEvent): void {
  const active = document.activeElement as HTMLElement | null;
  const submenu = active?.closest<HTMLElement>(".asset-library-context-submenu");
  if (event.key === "ArrowLeft" || event.key === "Escape") {
    if (contextSubmenu.value) {
      event.preventDefault();
      contextSubmenu.value = null;
      contextMenuRef.value?.querySelector<HTMLButtonElement>("[aria-haspopup='menu']")?.focus();
      return;
    }
    if (event.key !== "Escape") return;
    event.preventDefault();
    closeContextMenu();
    return;
  }
  if (event.key === "Tab") {
    closeContextMenu();
    return;
  }
  if (event.key === "ArrowRight" && active?.matches("[aria-haspopup='menu']")) {
    event.preventDefault();
    void openContextSubmenu(contextMenu.value?.kind === "group" ? "merge" : "move", true);
    return;
  }
  if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) return;
  const items = [...((submenu ?? contextMenuRef.value)?.querySelectorAll<HTMLButtonElement>(
    "button:not(:disabled)"
  ) ?? [])].filter((item) => item.closest("[role='menu']") === (submenu ?? contextMenuRef.value));
  if (!items.length) return;
  const current = Math.max(0, items.indexOf(document.activeElement as HTMLButtonElement));
  const index = event.key === "Home"
    ? 0
    : event.key === "End"
      ? items.length - 1
      : (current + (event.key === "ArrowDown" ? 1 : -1) + items.length) % items.length;
  items[index]?.focus();
  event.preventDefault();
}

function focusGroupRename(groupId: string): void {
  selectGroup(groupId);
  closeContextMenu();
  void nextTick(() => {
    groupNameInputRef.value?.focus();
    groupNameInputRef.value?.select();
  });
}

function focusAssetRename(assetId: string): void {
  const item = project.value?.items.find((candidate) => candidate.id === assetId);
  if (!item) return;
  selectAsset(item);
  closeContextMenu();
  void nextTick(() => {
    assetNameInputRef.value?.focus();
    assetNameInputRef.value?.select();
  });
}

function requestContextGroupDelete(groupId: string): void {
  selectGroup(groupId);
  deleteGroupPending.value = groupId;
  closeContextMenu();
}

function requestContextAssetDelete(assetId: string): void {
  const item = project.value?.items.find((candidate) => candidate.id === assetId);
  if (!item) return;
  selectAsset(item);
  selectedIds.value = new Set([assetId]);
  deleteAssetsPending.value = true;
  closeContextMenu();
}

function requestGroupMerge(sourceId: string, targetId: string): void {
  if (sourceId === targetId) return;
  mergeGroupPending.value = { sourceId, targetId };
  closeContextMenu();
}

function toggleItem(id: string): void {
  const next = new Set(selectedIds.value);
  if (next.has(id)) next.delete(id);
  else next.add(id);
  selectedIds.value = next;
  deleteAssetsPending.value = false;
}

function toggleAllVisible(): void {
  const next = new Set(selectedIds.value);
  if (allVisibleSelected.value) filteredItems.value.forEach((item) => next.delete(item.id));
  else filteredItems.value.forEach((item) => next.add(item.id));
  selectedIds.value = next;
  deleteAssetsPending.value = false;
}

function importTargetGroup(): string | null {
  return selectedGroup.value?.id ?? null;
}

async function importFiles(kind: AssetLibraryKind): Promise<void> {
  if (busy.value || !library.ready || !nativeRuntime) return;
  clearOperationState();
  const groupId = importTargetGroup();
  try {
    const image = kind === "image";
    const sourcePaths = await selectLocalFiles(
      locale.t(image ? "asset-library.dialog.image-title" : "asset-library.dialog.audio-title"),
      [{
        name: locale.t(image
          ? "asset-library.dialog.image-filter"
          : "asset-library.dialog.audio-filter"),
        extensions: image ? ["png", "jpg", "jpeg", "webp"] : ["mp3", "wav"]
      }]
    );
    if (!sourcePaths.length) return;
    if (await library.mutate({
      type: "importFiles",
      sourcePaths,
      kind,
      groupId
    })) {
      kindFilter.value = kind === "image" ? "image" : "audio";
      operationStatusKey.value = "asset-library.status.imported";
    }
  } catch (error) {
    localError.value = error instanceof Error ? error.message : String(error);
  }
}

function importAudio(): void {
  void importFiles("sound");
}

async function mergeLibrary(): Promise<void> {
  if (busy.value || !library.ready || !nativeRuntime) return;
  clearOperationState();
  try {
    const sourcePath = await selectLocalDirectory(locale.t("asset-library.dialog.import-library"));
    if (!sourcePath) return;
    if (await library.mutate({ type: "mergeDirectory", sourcePath })) {
      operationStatusKey.value = "asset-library.status.library-imported";
    }
  } catch (error) {
    localError.value = error instanceof Error ? error.message : String(error);
  }
}

async function exportLibrary(): Promise<void> {
  if (busy.value || !project.value?.initialized || !nativeRuntime) return;
  clearOperationState();
  try {
    const targetPath = await selectLocalDirectory(locale.t("asset-library.dialog.export-library"));
    if (!targetPath) return;
    if (await library.exportLibrary(targetPath)) {
      operationStatusKey.value = "asset-library.status.library-exported";
    }
  } catch (error) {
    localError.value = error instanceof Error ? error.message : String(error);
  }
}

async function createGroup(): Promise<void> {
  const name = newGroupName.value.trim();
  if (!name || busy.value) return;
  clearOperationState();
  const priorIds = new Set(groups.value.map((group) => group.id));
  if (await library.mutate({ type: "createGroup", name })) {
    newGroupName.value = "";
    const created = library.project?.groups.find((group) => !priorIds.has(group.id));
    if (created) groupFilter.value = created.id;
    operationStatusKey.value = "asset-library.status.group-created";
  }
}

async function renameGroup(): Promise<void> {
  const group = selectedGroup.value;
  const name = groupNameDraft.value.trim();
  if (!group || !name || name === group.name || busy.value) return;
  clearOperationState();
  if (await library.mutate({ type: "renameGroup", groupId: group.id, name })) {
    operationStatusKey.value = "asset-library.status.group-renamed";
  }
}

async function deleteGroup(): Promise<void> {
  const group = selectedGroup.value;
  if (!group || deleteGroupPending.value !== group.id || busy.value) return;
  clearOperationState();
  if (await library.mutate({
    type: "removeGroup",
    groupId: group.id,
    moveAssetsTo: null
  })) {
    groupFilter.value = UNGROUPED;
    deleteGroupPending.value = null;
    operationStatusKey.value = "asset-library.status.group-deleted";
  }
}

async function mergeGroup(): Promise<void> {
  const pending = mergeGroupPending.value;
  if (!pending || busy.value || !mergeSourceGroup.value || !mergeTargetGroup.value) return;
  clearOperationState();
  if (await library.mutate({
    type: "removeGroup",
    groupId: pending.sourceId,
    moveAssetsTo: pending.targetId
  })) {
    groupFilter.value = pending.targetId;
    mergeGroupPending.value = null;
    operationStatusKey.value = "asset-library.status.group-merged";
  }
}

async function renameAsset(): Promise<void> {
  const item = selectedAsset.value;
  const name = assetNameDraft.value.trim();
  if (!item || !name || name === item.name || busy.value) return;
  clearOperationState();
  if (await library.mutate({ type: "renameAsset", assetId: item.id, name })) {
    operationStatusKey.value = "asset-library.status.asset-renamed";
  }
}

async function moveAsset(event: Event): Promise<void> {
  const item = selectedAsset.value;
  if (!item || busy.value) return;
  const groupId = (event.target as HTMLSelectElement).value || null;
  await moveAssetTo(item.id, groupId);
}

async function moveAssetTo(assetId: string, groupId: string | null): Promise<void> {
  const item = project.value?.items.find((candidate) => candidate.id === assetId);
  if (!item || busy.value || groupId === item.groupId) return;
  closeContextMenu();
  clearOperationState();
  if (await library.mutate({ type: "moveAsset", assetId: item.id, groupId })) {
    operationStatusKey.value = "asset-library.status.asset-moved";
  }
}

function updateTrimStart(value: number): void {
  const maximum = Math.max(0, trimEndMs.value - trimStep.value);
  trimStartMs.value = Math.min(maximum, Math.max(0, value));
}

function updateTrimEnd(value: number): void {
  const duration = selectedAsset.value?.durationMs ?? 0;
  const minimum = Math.min(duration, trimStartMs.value + trimStep.value);
  trimEndMs.value = Math.max(minimum, Math.min(duration, value));
}

async function trimMusic(): Promise<void> {
  const item = selectedAsset.value;
  if (!item || !trimRangeValid.value || busy.value) return;
  clearOperationState();
  const priorIds = new Set(project.value?.items.map((candidate) => candidate.id) ?? []);
  if (await library.mutate({
    type: "trimMusic",
    assetId: item.id,
    startMs: Math.round(trimStartMs.value),
    endMs: Math.round(trimEndMs.value),
    name: trimNameDraft.value.trim()
  })) {
    const created = library.project?.items.find((candidate) => !priorIds.has(candidate.id));
    if (created) selectedAssetId.value = created.id;
    operationStatusKey.value = "asset-library.status.music-trimmed";
  }
}

async function deleteSelectedAssets(): Promise<void> {
  if (!selectedIds.value.size || !deleteAssetsPending.value || busy.value) return;
  const assetIds = [...selectedIds.value];
  clearOperationState();
  if (await library.mutate({ type: "removeAssets", assetIds })) {
    selectedIds.value = new Set();
    deleteAssetsPending.value = false;
    operationStatusKey.value = "asset-library.status.assets-deleted";
  }
}

async function exportSelectedAsset(): Promise<void> {
  const item = selectedAsset.value;
  if (!item || busy.value || !nativeRuntime) return;
  clearOperationState();
  try {
    const extension = item.path.slice(item.path.lastIndexOf(".") + 1).toLocaleLowerCase();
    const targetPath = await selectExportFile(
      locale.t("asset-library.dialog.save-as", { name: item.name }),
      `${item.name.replace(/\.[^.]+$/u, "")}.${extension}`,
      [{ name: item.mimeType, extensions: [extension] }]
    );
    if (!targetPath) return;
    if (await library.exportItem(item.id, targetPath)) {
      operationStatusKey.value = "asset-library.status.item-exported";
    }
  } catch (error) {
    localError.value = error instanceof Error ? error.message : String(error);
  }
}

async function createCheckpoint(): Promise<void> {
  if (busy.value) return;
  clearOperationState();
  if (library.writeError ? await library.retry() : await library.flush()) {
    operationStatusKey.value = "asset-library.status.saved";
  }
}

function groupCount(groupId: string | null): number {
  return project.value?.items.filter((item) => item.groupId === groupId).length ?? 0;
}

function kindLabel(kind: AssetLibraryKind): string {
  return locale.t(kind === "image" ? "asset-library.kind.image" : "asset-library.kind.audio");
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GiB`;
}

function formatDuration(durationMs?: number): string {
  if (durationMs === undefined) return "—";
  const totalSeconds = Math.round(durationMs / 1000);
  const minutes = Math.floor(totalSeconds / 60);
  const seconds = totalSeconds % 60;
  return `${minutes}:${seconds.toString().padStart(2, "0")}`;
}

function formatTimelineMicros(micros: number): string {
  const safe = Math.max(0, Math.trunc(micros));
  const wholeSeconds = Math.floor(safe / 1_000_000);
  const minutes = Math.floor(wholeSeconds / 60);
  const seconds = wholeSeconds % 60;
  const fraction = (safe % 1_000_000).toString().padStart(6, "0");
  return `${minutes}:${seconds.toString().padStart(2, "0")}.${fraction}`;
}

function setZoom(value: number): void {
  imageZoom.value = Math.min(400, Math.max(25, value));
}

function onPaneResizeKeydown(pane: "groups" | "inspector", event: KeyboardEvent): void {
  if (event.key === "Home") {
    event.preventDefault();
    pane === "groups" ? resetGroupsPane() : resetInspectorPane();
    return;
  }
  const direction = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
  if (!direction) return;
  event.preventDefault();
  const delta = direction * (event.shiftKey ? 32 : 8);
  pane === "groups" ? adjustGroupsPane(delta) : adjustInspectorPane(-delta);
}
</script>

<template>
  <section class="asset-library-workspace solid-surface" :aria-busy="busy" aria-labelledby="asset-library-title">
    <header class="asset-library-header">
      <div>
        <p class="eyebrow">{{ locale.t("asset-library.workspace.eyebrow") }}</p>
        <h1 id="asset-library-title">{{ locale.t("asset-library.workspace.title") }}</h1>
      </div>
      <p class="asset-library-inventory">
        {{ locale.t("asset-library.workspace.inventory", {
          groups: project?.groups.length ?? 0,
          items: project?.items.length ?? 0,
          size: formatBytes(project?.totalBytes ?? 0)
        }) }}
      </p>
    </header>

    <div v-if="!project" class="asset-library-empty" role="alert">
      <AlertTriangle :size="30" aria-hidden="true" />
      <span>{{ localizedError || (library.loading ? '正在读取共享素材库' : '共享素材库暂不可用，原有内容已保留') }}</span>
      <button v-if="!library.loading" class="button button--quiet" type="button" @click="library.load()">重新读取</button>
    </div>

    <template v-else>
      <div class="asset-library-toolbar glass-panel">
        <label class="asset-library-search">
          <span class="visually-hidden">{{ locale.t("asset-library.search.label") }}</span>
          <Search :size="17" aria-hidden="true" />
          <input v-model="searchQuery" type="search" :placeholder="locale.t('asset-library.search.placeholder')" />
        </label>
        <div class="asset-library-kind-filter" role="group" :aria-label="locale.t('asset-library.table.kind')">
          <button
            v-for="kind in (['all', 'image', 'audio'] as const)"
            :key="kind"
            class="segmented-button"
            :class="{ 'is-active': kindFilter === kind }"
            type="button"
            :aria-pressed="kindFilter === kind"
            @click="kindFilter = kind"
          >{{ locale.t(`asset-library.filter.${kind}`) }}</button>
        </div>
        <div class="asset-library-import-actions">
          <button class="button button--quiet" type="button" :disabled="busy || !nativeRuntime" @click="importFiles('image')">
            <ImageIcon :size="17" aria-hidden="true" />{{ locale.t("asset-library.action.import-image") }}
          </button>
          <button class="button button--quiet" type="button" :disabled="busy || !nativeRuntime" @click="importAudio">
            <Volume2 :size="17" aria-hidden="true" />{{ locale.t("asset-library.action.import-audio") }}
          </button>
        </div>
      </div>

      <div class="asset-library-body" :style="assetLibraryBodyStyle">
        <aside class="asset-library-groups" :aria-label="locale.t('asset-library.group.title')">
          <header><strong>{{ locale.t("asset-library.group.title") }}</strong></header>
          <nav>
            <button type="button" :class="{ 'is-active': groupFilter === ALL_GROUPS }" @click="selectGroup(ALL_GROUPS)">
              <FolderArchive :size="17" aria-hidden="true" />
              <span>{{ locale.t("asset-library.group.all") }}</span><small>{{ project.items.length }}</small>
            </button>
            <button type="button" :class="{ 'is-active': groupFilter === UNGROUPED }" @click="selectGroup(UNGROUPED)">
              <FolderArchive :size="17" aria-hidden="true" />
              <span>{{ locale.t("asset-library.group.ungrouped") }}</span><small>{{ groupCount(null) }}</small>
            </button>
            <button
              v-for="group in groups"
              :key="group.id"
              type="button"
              :class="{ 'is-active': groupFilter === group.id }"
              @click="selectGroup(group.id)"
              @contextmenu.prevent.stop="openGroupContextMenu($event, group.id)"
            >
              <FolderArchive :size="17" aria-hidden="true" />
              <span>{{ group.name }}</span><small>{{ groupCount(group.id) }}</small>
            </button>
          </nav>
          <form class="asset-library-group-create" @submit.prevent="createGroup">
            <label>
              <span class="visually-hidden">{{ locale.t("asset-library.group.new-placeholder") }}</span>
              <input v-model="newGroupName" maxlength="128" :placeholder="locale.t('asset-library.group.new-placeholder')" />
            </label>
            <button class="icon-button" type="submit" :disabled="!newGroupName.trim() || busy" :title="locale.t('asset-library.group.create')" :aria-label="locale.t('asset-library.group.create')">
              <Plus :size="18" aria-hidden="true" />
            </button>
          </form>
          <div v-if="selectedGroup" class="asset-library-group-editor">
            <label>
              <span>{{ locale.t("asset-library.group.rename") }}</span>
              <input ref="groupNameInputRef" v-model="groupNameDraft" maxlength="128" @keydown.enter.prevent="renameGroup" />
            </label>
            <div>
              <button class="icon-button" type="button" :disabled="!groupNameDraft.trim() || groupNameDraft.trim() === selectedGroup.name || busy" :title="locale.t('asset-library.group.rename')" :aria-label="locale.t('asset-library.group.rename')" @click="renameGroup">
                <PencilLine :size="17" aria-hidden="true" />
              </button>
              <button class="icon-button asset-library-danger-action" type="button" :disabled="busy" :title="locale.t('asset-library.group.delete')" :aria-label="locale.t('asset-library.group.delete')" @click="deleteGroupPending = selectedGroup.id">
                <Trash2 :size="17" aria-hidden="true" />
              </button>
            </div>
          </div>
        </aside>

        <button
          class="asset-library-pane-resizer asset-library-pane-resizer--groups"
          type="button"
          role="separator"
          aria-orientation="vertical"
          aria-label="调整素材分组区域宽度"
          title="左右拖动调整宽度；双击复位"
          :aria-valuemin="160"
          :aria-valuemax="420"
          :aria-valuenow="groupsPaneWidth"
          @pointerdown="beginGroupsPaneResize"
          @dblclick="resetGroupsPane"
          @keydown="onPaneResizeKeydown('groups', $event)"
        />

        <section class="asset-library-catalog" aria-labelledby="asset-library-catalog-title">
          <h2 id="asset-library-catalog-title" class="visually-hidden">{{ locale.t("asset-library.workspace.title") }}</h2>
          <div class="asset-library-table-scroll">
            <table>
              <thead>
                <tr>
                  <th class="asset-library-check-cell">
                    <input type="checkbox" :checked="allVisibleSelected" :aria-label="locale.t('asset-library.table.select-all')" @change="toggleAllVisible" />
                  </th>
                  <th>{{ locale.t("asset-library.table.name") }}</th>
                  <th>{{ locale.t("asset-library.table.kind") }}</th>
                  <th>{{ locale.t("asset-library.table.group") }}</th>
                  <th>{{ locale.t("asset-library.table.size") }}</th>
                  <th>{{ locale.t("asset-library.table.duration") }}</th>
                </tr>
              </thead>
              <tbody>
                <tr v-if="filteredItems.length === 0"><td colspan="6" class="asset-library-table-empty">{{ locale.t("asset-library.table.empty") }}</td></tr>
                <tr
                  v-for="item in filteredItems"
                  v-else
                  :key="item.id"
                  :class="{ 'is-selected': selectedAssetId === item.id }"
                  tabindex="0"
                  :aria-selected="selectedAssetId === item.id"
                  @click="selectAsset(item)"
                  @keydown.enter.prevent="selectAsset(item)"
                  @contextmenu.prevent.stop="openAssetContextMenu($event, item)"
                >
                  <td class="asset-library-check-cell" @click.stop>
                    <input type="checkbox" :checked="selectedIds.has(item.id)" :aria-label="locale.t('asset-library.table.select-item', { name: item.name })" @change="toggleItem(item.id)" />
                  </td>
                  <td><span class="asset-library-item-name"><AssetLibraryThumbnail v-if="item.kind === 'image'" :item="item" :revision="library.revision" /><Volume2 v-else :size="17" aria-hidden="true" /><strong>{{ item.name }}</strong></span></td>
                  <td>{{ kindLabel(item.kind) }}</td>
                  <td>{{ item.groupId ? groupById.get(item.groupId)?.name ?? "—" : locale.t("asset-library.group.ungrouped") }}</td>
                  <td>{{ formatBytes(item.byteLength) }}</td>
                  <td>{{ formatDuration(item.durationMs) }}</td>
                </tr>
              </tbody>
            </table>
          </div>
          <div class="asset-library-bulk-bar">
            <span>{{ selectedCount }}</span>
            <button class="button button--quiet" type="button" :disabled="selectedCount === 0 || busy" @click="deleteAssetsPending = true"><Trash2 :size="17" aria-hidden="true" />{{ locale.t("asset-library.action.delete-selected") }}</button>
          </div>
        </section>

        <button
          class="asset-library-pane-resizer asset-library-pane-resizer--inspector"
          type="button"
          role="separator"
          aria-orientation="vertical"
          aria-label="调整素材详情区域宽度"
          title="左右拖动调整宽度；双击复位"
          :aria-valuemin="260"
          :aria-valuemax="560"
          :aria-valuenow="inspectorPaneWidth"
          @pointerdown="beginInspectorPaneResize"
          @dblclick="resetInspectorPane"
          @keydown="onPaneResizeKeydown('inspector', $event)"
        />

        <section class="asset-library-inspector" aria-live="polite">
          <div v-if="!selectedAsset" class="asset-library-no-selection">{{ locale.t("asset-library.editor.no-selection") }}</div>
          <template v-else>
            <header class="asset-library-inspector-header">
              <div><p class="eyebrow">{{ kindLabel(selectedAsset.kind) }}</p><h2>{{ selectedAsset.name }}</h2></div>
              <button class="icon-button" type="button" :disabled="busy || !nativeRuntime" :title="locale.t('asset-library.editor.save-as')" :aria-label="locale.t('asset-library.editor.save-as')" @click="exportSelectedAsset"><Download :size="19" aria-hidden="true" /></button>
            </header>

            <div class="asset-library-preview">
              <span v-if="previewStatus === 'loading'">{{ locale.t("asset-library.preview.loading") }}</span>
              <span v-else-if="previewStatus === 'error'">{{ locale.t("asset-library.preview.failed") }}</span>
              <span v-else-if="previewStatus === 'unavailable'">{{ locale.t("asset-library.preview.unavailable") }}</span>
              <template v-else-if="previewStatus === 'ready' && previewUrl">
                <div v-if="selectedAsset.kind === 'image'" class="asset-library-image-stage" :class="{ 'is-zoomed': imageZoom > 100 }">
                  <img
                    :src="previewUrl"
                    :alt="locale.t('asset-library.preview.image-alt', { name: selectedAsset.name })"
                    :style="imageZoom > 100 ? { width: `${imageZoom}%`, maxWidth: 'none', maxHeight: 'none' } : undefined"
                    role="button"
                    tabindex="0"
                    :aria-label="locale.t('image-preview.open', { name: selectedAsset.name })"
                    @click.stop="imagePreviewOpen = true"
                    @keydown.enter.prevent.stop="imagePreviewOpen = true"
                    @keydown.space.prevent.stop="imagePreviewOpen = true"
                  />
                </div>
                <audio v-else :src="previewUrl" controls preload="metadata" />
              </template>
              <span v-else>{{ locale.t("asset-library.preview.none") }}</span>
            </div>

            <div v-if="selectedAsset.kind === 'image'" class="asset-library-zoom-controls">
              <button class="icon-button" type="button" :disabled="imageZoom <= 25" :aria-label="locale.t('asset-library.preview.zoom-out')" :title="locale.t('asset-library.preview.zoom-out')" @click="setZoom(imageZoom - 25)"><ZoomOut :size="18" aria-hidden="true" /></button>
              <label><span class="visually-hidden">{{ locale.t("asset-library.preview.zoom") }}</span><input v-model.number="imageZoom" type="range" min="25" max="400" step="25" /></label>
              <button class="asset-library-zoom-value" type="button" :title="locale.t('asset-library.preview.reset-zoom')" @click="setZoom(100)">{{ imageZoom }}%</button>
              <button class="icon-button" type="button" :disabled="imageZoom >= 400" :aria-label="locale.t('asset-library.preview.zoom-in')" :title="locale.t('asset-library.preview.zoom-in')" @click="setZoom(imageZoom + 25)"><ZoomIn :size="18" aria-hidden="true" /></button>
            </div>

            <form v-if="trimmableAudio" class="asset-library-trim" @submit.prevent="trimMusic">
              <header>
                <div><strong>{{ locale.t("asset-library.trim.title") }}</strong><small>{{ locale.t("asset-library.trim.frame-note") }}</small></div>
                <span>{{ formatDuration(trimStartMs) }} - {{ formatDuration(trimEndMs) }}</span>
              </header>
              <div class="asset-library-trim-ranges">
                <label>
                  <span>{{ locale.t("asset-library.trim.start") }}</span>
                  <input :value="trimStartMs" type="range" min="0" :max="selectedAsset.durationMs" :step="trimStep" @input="updateTrimStart(Number(($event.target as HTMLInputElement).value))" />
                </label>
                <label>
                  <span>{{ locale.t("asset-library.trim.end") }}</span>
                  <input :value="trimEndMs" type="range" min="0" :max="selectedAsset.durationMs" :step="trimStep" @input="updateTrimEnd(Number(($event.target as HTMLInputElement).value))" />
                </label>
              </div>
              <div class="asset-library-trim-output">
                <label><span>{{ locale.t("asset-library.trim.output-name") }}</span><input v-model="trimNameDraft" maxlength="128" /></label>
                <button class="button button--quiet" type="submit" :disabled="!trimRangeValid || busy"><Scissors :size="17" aria-hidden="true" />{{ locale.t("asset-library.trim.create") }}</button>
              </div>
            </form>

            <div class="asset-library-editor-fields">
              <form @submit.prevent="renameAsset">
                <label><span>{{ locale.t("asset-library.editor.name") }}</span><input ref="assetNameInputRef" v-model="assetNameDraft" maxlength="128" /></label>
                <button class="icon-button" type="submit" :disabled="!assetNameDraft.trim() || assetNameDraft.trim() === selectedAsset.name || busy" :title="locale.t('asset-library.editor.rename')" :aria-label="locale.t('asset-library.editor.rename')"><PencilLine :size="17" aria-hidden="true" /></button>
              </form>
              <label><span>{{ locale.t("asset-library.editor.group") }}</span><select :value="selectedAsset.groupId ?? ''" :disabled="busy" @change="moveAsset"><option value="">{{ locale.t("asset-library.group.ungrouped") }}</option><option v-for="group in groups" :key="group.id" :value="group.id">{{ group.name }}</option></select></label>
            </div>

            <dl class="asset-library-details">
              <div><dt>{{ locale.t("asset-library.editor.path") }}</dt><dd>{{ selectedAsset.path }}</dd></div>
              <div><dt>{{ locale.t("asset-library.editor.mime") }}</dt><dd>{{ selectedAsset.mimeType }}</dd></div>
              <div><dt>{{ locale.t("asset-library.table.size") }}</dt><dd>{{ formatBytes(selectedAsset.byteLength) }}</dd></div>
              <div><dt>{{ locale.t("asset-library.editor.dimensions") }}</dt><dd>{{ selectedAsset.width && selectedAsset.height ? `${selectedAsset.width} × ${selectedAsset.height}` : "—" }}</dd></div>
              <div v-if="selectedAsset.trim" class="asset-library-details-wide"><dt>{{ locale.t("asset-library.editor.trim-requested") }}</dt><dd>{{ formatTimelineMicros(selectedAsset.trim.requestedStartMs * 1000) }} - {{ formatTimelineMicros(selectedAsset.trim.requestedEndMs * 1000) }}</dd></div>
              <div v-if="selectedAsset.trim" class="asset-library-details-wide"><dt>{{ locale.t("asset-library.editor.trim-actual") }}</dt><dd>{{ formatTimelineMicros(selectedAsset.trim.actualStartMicros) }} - {{ formatTimelineMicros(selectedAsset.trim.actualEndMicros) }}</dd></div>
              <div class="asset-library-details-wide"><dt>{{ locale.t("asset-library.editor.sha") }}</dt><dd><code>{{ selectedAsset.sha256 }}</code></dd></div>
            </dl>
          </template>
        </section>
      </div>

      <footer class="asset-library-footer">
        <p :class="{ 'asset-library-error': localizedError }" :role="localizedError ? 'alert' : undefined">{{ localizedError || locale.t(statusKey) }}</p>
        <div>
          <button class="button button--quiet" type="button" :disabled="busy || !nativeRuntime" @click="mergeLibrary"><FolderInput :size="17" aria-hidden="true" />{{ locale.t("asset-library.action.import-library") }}</button>
          <button class="button button--quiet" type="button" :disabled="busy || !nativeRuntime || !project.initialized" @click="exportLibrary"><Upload :size="17" aria-hidden="true" />{{ locale.t("asset-library.action.export-library") }}</button>
          <button class="button button--primary" type="button" :disabled="!dirty || busy" @click="createCheckpoint"><Save :size="17" aria-hidden="true" />{{ locale.t(library.saving ? "asset-library.action.saving" : library.writeError ? "asset-library.action.retry-save" : "asset-library.action.save") }}</button>
        </div>
      </footer>
    </template>
  </section>
  <Teleport to="body">
    <div
      v-if="contextMenu && (contextGroup || contextAsset)"
      ref="contextMenuRef"
      class="asset-library-context-menu"
      :data-submenu-side="contextMenu.submenuSide"
      :style="{ left: `${contextMenu.x}px`, top: `${contextMenu.y}px` }"
      role="menu"
      @pointerdown.stop
      @contextmenu.prevent
      @keydown="onContextMenuKeydown"
    >
      <template v-if="contextGroup">
        <button type="button" role="menuitem" :disabled="busy" @click="focusGroupRename(contextGroup.id)">
          <PencilLine :size="16" aria-hidden="true" />
          <span>{{ locale.t("asset-library.context.rename-group") }}</span>
        </button>
        <div
          class="asset-library-context-submenu-host"
          @pointerenter="openContextSubmenu('merge')"
          @pointerleave="contextSubmenu = null"
        >
          <button
            type="button"
            role="menuitem"
            aria-haspopup="menu"
            :aria-expanded="contextSubmenu === 'merge'"
            :disabled="busy || groups.length < 2"
            @click="openContextSubmenu('merge', true)"
          >
            <Combine :size="16" aria-hidden="true" />
            <span>{{ locale.t("asset-library.context.merge-group") }}</span>
            <ChevronRight :size="15" aria-hidden="true" />
          </button>
          <div v-if="contextSubmenu === 'merge'" class="asset-library-context-submenu" :style="contextSubmenuStyle" role="menu" :aria-label="locale.t('asset-library.context.merge-group')">
            <template v-for="target in groups" :key="target.id">
              <button v-if="target.id !== contextGroup.id" type="button" role="menuitem" @click="requestGroupMerge(contextGroup.id, target.id)">
                <FolderArchive :size="16" aria-hidden="true" /><span>{{ target.name }}</span>
              </button>
            </template>
          </div>
        </div>
        <button class="is-danger" type="button" role="menuitem" :disabled="busy" @click="requestContextGroupDelete(contextGroup.id)">
          <Trash2 :size="16" aria-hidden="true" />
          <span>{{ locale.t("asset-library.context.delete-group") }}</span>
        </button>
      </template>

      <template v-else-if="contextAsset">
        <button type="button" role="menuitem" :disabled="busy" @click="focusAssetRename(contextAsset.id)">
          <PencilLine :size="16" aria-hidden="true" />
          <span>{{ locale.t("asset-library.context.rename-asset") }}</span>
        </button>
        <div
          class="asset-library-context-submenu-host"
          @pointerenter="openContextSubmenu('move')"
          @pointerleave="contextSubmenu = null"
        >
          <button
            type="button"
            role="menuitem"
            aria-haspopup="menu"
            :aria-expanded="contextSubmenu === 'move'"
            :disabled="busy || (contextAsset.groupId === null && groups.length === 0)"
            @click="openContextSubmenu('move', true)"
          >
            <FolderInput :size="16" aria-hidden="true" />
            <span>{{ locale.t("asset-library.context.move-asset") }}</span>
            <ChevronRight :size="15" aria-hidden="true" />
          </button>
          <div v-if="contextSubmenu === 'move'" class="asset-library-context-submenu" :style="contextSubmenuStyle" role="menu" :aria-label="locale.t('asset-library.context.move-asset')">
            <button v-if="contextAsset.groupId !== null" type="button" role="menuitem" @click="moveAssetTo(contextAsset.id, null)">
              <FolderArchive :size="16" aria-hidden="true" /><span>{{ locale.t("asset-library.group.ungrouped") }}</span>
            </button>
            <template v-for="target in groups" :key="target.id">
              <button v-if="target.id !== contextAsset.groupId" type="button" role="menuitem" @click="moveAssetTo(contextAsset.id, target.id)">
                <FolderArchive :size="16" aria-hidden="true" /><span>{{ target.name }}</span>
              </button>
            </template>
          </div>
        </div>
        <button class="is-danger" type="button" role="menuitem" :disabled="busy" @click="requestContextAssetDelete(contextAsset.id)">
          <Trash2 :size="16" aria-hidden="true" />
          <span>{{ locale.t("asset-library.context.delete-asset") }}</span>
        </button>
      </template>
    </div>
  </Teleport>
  <ImagePreviewDialog
    v-if="imagePreviewOpen && previewUrl && selectedAsset?.kind === 'image'"
    :src="previewUrl"
    :alt="locale.t('asset-library.preview.image-alt', { name: selectedAsset.name })"
    @close="imagePreviewOpen = false"
  />
  <ConfirmDialog
    v-if="deleteGroupPending && selectedGroup"
    :title="locale.t('asset-library.group.confirm-delete-title', {}, '删除分组')"
    :description="locale.t('asset-library.group.delete-confirm', { name: selectedGroup.name })"
    :confirm-label="locale.t('asset-library.group.confirm-delete', {}, '删除')"
    :cancel-label="locale.t('asset-library.group.cancel-delete', {}, '取消')"
    :busy="busy"
    @close="deleteGroupPending = null"
    @confirm="deleteGroup"
  />
  <ConfirmDialog
    v-if="mergeGroupPending && mergeSourceGroup && mergeTargetGroup"
    :title="locale.t('asset-library.group.merge-confirm-title')"
    :description="locale.t('asset-library.group.merge-confirm', {
      source: mergeSourceGroup.name,
      target: mergeTargetGroup.name,
      count: groupCount(mergeSourceGroup.id)
    })"
    :confirm-label="locale.t('asset-library.group.confirm-merge')"
    :cancel-label="locale.t('asset-library.action.cancel')"
    :busy="busy"
    @close="mergeGroupPending = null"
    @confirm="mergeGroup"
  />
  <ConfirmDialog
    v-if="deleteAssetsPending"
    :title="locale.t('asset-library.action.confirm-delete-title', {}, '删除所选素材')"
    :description="locale.t('asset-library.confirm.delete-items', { count: selectedCount })"
    :confirm-label="locale.t('asset-library.action.confirm-delete', {}, '删除')"
    :cancel-label="locale.t('asset-library.action.cancel', {}, '取消')"
    :busy="busy"
    @close="deleteAssetsPending = false"
    @confirm="deleteSelectedAssets"
  />
</template>
