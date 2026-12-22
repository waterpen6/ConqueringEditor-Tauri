<script setup lang="ts">
import {
  AlertTriangle,
  CheckCheck,
  CircleOff,
  ImagePlus,
  Images,
  Info,
  PanelTop,
  RefreshCw,
  RotateCcw,
  Trash2,
  X
} from "@lucide/vue";
import { computed, onScopeDispose, ref, watch } from "vue";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import {
  FLOATING_OVERLAY_ASSET_ELEMENT_IDS,
  FLOATING_OVERLAY_LAYOUT_ELEMENT_IDS,
  MAIN_HUD_IMPORT_ID,
  mainHudElementLabelKey,
  validateMainHudLayoutDraft,
  type FloatingOverlayAssetElementId
} from "../../features/main-hud/model";
import {
  useNativeImageDropTargets,
  type NativeImageDropRejection
} from "../../composables/use-native-image-drop-targets";
import { selectMainHudAssetFile } from "../../services/native-dialog";
import { useLocaleStore } from "../../stores/locale";
import { useMainHudStore } from "../../stores/main-hud";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  CanonicalFloatingOverlaySettings,
  MainHudImagePreviewPayload
} from "../../types/contracts";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";
import InterfaceScreenDesigner from "../main-hud/InterfaceScreenDesigner.vue";
import { SITUATION_CLOSE_PREVIEW_STYLE } from "../../features/main-hud/situation-dialog-layout";

const emit = defineEmits<{ error: [message: string] }>();

type FloatingOverlayOption = keyof CanonicalFloatingOverlaySettings;

const optionDefinitions = [
  { key: "llmJournal", labelKey: "main-hud.floating-overlay.option.llm-journal", descriptionKey: "main-hud.floating-overlay.option.llm-journal-description" },
  {
    key: "autoPlay",
    labelKey: "main-hud.floating-overlay.option.auto-play",
    descriptionKey: "main-hud.floating-overlay.option.auto-play-description"
  },
  {
    key: "diplomacy",
    labelKey: "main-hud.floating-overlay.option.diplomacy",
    descriptionKey: "main-hud.floating-overlay.option.diplomacy-description"
  },
  {
    key: "warEvent",
    labelKey: "main-hud.floating-overlay.option.war-event",
    descriptionKey: "main-hud.floating-overlay.option.war-event-description"
  },
  {
    key: "situation",
    labelKey: "main-hud.floating-overlay.option.situation",
    descriptionKey: "main-hud.floating-overlay.option.situation-description"
  }
] as const satisfies readonly {
  key: FloatingOverlayOption;
  labelKey: string;
  descriptionKey: string;
}[];

const assetOptionByElement = {
  floatingOverlayLlmJournalButton: "llmJournal",
  floatingOverlayAutoPlayButton: "autoPlay",
  floatingOverlayDiplomacyButton: "diplomacy",
  floatingOverlayWarEventButton: "warEvent",
  floatingOverlaySituationButton: "situation"
} as const satisfies Partial<Record<FloatingOverlayAssetElementId, FloatingOverlayOption>>;

const workspace = useWorkspaceStore();
const mainHud = useMainHudStore();
const locale = useLocaleStore();
const detachHost = mainHud.attachHost();
const assetRoot = ref<HTMLElement | null>(null);
const pendingAsset = ref<FloatingOverlayAssetElementId | null>(null);
const assetError = ref("");
const project = computed(() => workspace.mainHud);
const layout = computed(() => mainHud.draft);
const settings = computed(() => layout.value?.floatingOverlay ?? null);
const busy = computed(() => Boolean(workspace.busyAction));
const settingsDisabled = computed(() => !editSupported.value
  || (busy.value && !(mainHud.saving && workspace.busyAction === "replace-main-hud-layout")));
const editSupported = computed(() => workspace.mainHudEditSupported);
const assetControlsDisabled = computed(
  () => busy.value || pendingAsset.value !== null || !editSupported.value
);
const previewRevision = computed(() => workspace.summary?.revision);
const enabledCount = computed(() =>
  optionDefinitions.reduce((count, option) => count + (isEnabled(option.key) ? 1 : 0), 0)
);
const allEnabled = computed(() => enabledCount.value === optionDefinitions.length);
const noneEnabled = computed(() => enabledCount.value === 0);
const quickAssetRows = FLOATING_OVERLAY_ASSET_ELEMENT_IDS
  .filter(
    (element) => !(FLOATING_OVERLAY_LAYOUT_ELEMENT_IDS as readonly FloatingOverlayAssetElementId[])
      .includes(element)
  )
  .map((element) => ({
    element,
    option: assetOptionByElement[element as keyof typeof assetOptionByElement] ?? null
  }));

const { activeKey: dropTarget } = useNativeImageDropTargets<FloatingOverlayAssetElementId>({
  root: assetRoot,
  disabled: () => assetControlsDisabled.value,
  onDrop: replaceDroppedAsset,
  onRejected: handleDropRejection,
  onError: (error) => {
    assetError.value = error instanceof Error ? error.message : String(error);
  }
});

watch([project, () => workspace.displayHistoryEpoch], ([value]) => mainHud.synchronize(value, workspace.displayHistoryEpoch), { immediate: true });
onScopeDispose(detachHost);
useWorkspaceLeaveGuard({
  id: "interface.floating-overlay-draft", moduleId: "interface", label: "悬浮面板设置",
  description: "悬浮面板设置尚未保存。", isBlocking: () => mainHud.dirty,
  save, discard: reset, saveWhileEditing: true,
  canSave: () => Boolean(layout.value) && !validateMainHudLayoutDraft(layout.value!).length
});

function isEnabled(option: FloatingOverlayOption): boolean {
  return option === 'llmJournal' ? settings.value?.llmJournal !== false : settings.value?.[option] === true;
}

function optionLabel(option: FloatingOverlayOption): string {
  const definition = optionDefinitions.find((candidate) => candidate.key === option);
  return definition ? locale.t(definition.labelKey) : "";
}

function setOption(option: FloatingOverlayOption, event: Event): void {
  const target = event.currentTarget;
  if (!(target instanceof HTMLInputElement) || settingsDisabled.value) return;
  mainHud.setFloatingOverlayOption(option, target.checked);
}

function setAll(enabled: boolean): void {
  if (settingsDisabled.value) return;
  mainHud.setAllFloatingOverlayOptions(enabled);
}

async function save(): Promise<boolean> {
  const draft = layout.value;
  if (!draft || busy.value || !editSupported.value) return false;
  if (!mainHud.dirty) return true;
  emit("error", "");
  const issues = validateMainHudLayoutDraft(draft);
  if (issues.length) {
    emit("error", locale.t("main-hud.workspace.error.invalid-layout", {
      count: issues.length,
      field: issues[0]?.field ?? "floatingOverlay"
    }));
    return false;
  }
  return mainHud.saveDraft(workspace.replaceMainHudLayout);
}

function reset(): void {
  if (busy.value || !mainHud.dirty) return;
  emit("error", "");
  mainHud.resetDraft();
}

function assetLabel(element: FloatingOverlayAssetElementId): string {
  return locale.t(mainHudElementLabelKey(element));
}

function assetReference(element: FloatingOverlayAssetElementId): string {
  const value = project.value;
  return value?.layout.interfaceScreens[element]?.asset ?? "";
}

function assetMetadata(element: FloatingOverlayAssetElementId): string {
  const value = project.value;
  if (!value) return locale.t("main-hud.assets.original");
  const path = assetReference(element);
  const asset = path ? value.assets.find((entry) => entry.path === path) : null;
  return asset ? `${asset.width} × ${asset.height}` : locale.t("main-hud.assets.original");
}

function previewRequest(element: FloatingOverlayAssetElementId): MainHudImagePreviewPayload {
  return {
    resourceId: MAIN_HUD_IMPORT_ID,
    selector: { element }
  };
}

async function chooseAsset(element: FloatingOverlayAssetElementId): Promise<void> {
  if (assetControlsDisabled.value) return;
  const session = workspace.projectSessionGeneration;
  pendingAsset.value = element;
  assetError.value = "";
  try {
    const sourcePath = await selectMainHudAssetFile(assetLabel(element));
    if (!sourcePath || session !== workspace.projectSessionGeneration || !await save()
      || session !== workspace.projectSessionGeneration) return;
    if (!await workspace.putMainHudAsset(element, sourcePath)) {
      assetError.value = workspace.mainHudEditError;
    }
  } catch (error) {
    assetError.value = error instanceof Error ? error.message : String(error);
  } finally {
    pendingAsset.value = null;
  }
}

async function replaceDroppedAsset(
  element: FloatingOverlayAssetElementId,
  sourcePath: string
): Promise<void> {
  if (assetControlsDisabled.value) return;
  const session = workspace.projectSessionGeneration;
  pendingAsset.value = element;
  assetError.value = "";
  try {
    if (!await save() || session !== workspace.projectSessionGeneration) return;
    if (!await workspace.putMainHudAsset(element, sourcePath)) {
      assetError.value = workspace.mainHudEditError;
    }
  } catch (error) {
    assetError.value = error instanceof Error ? error.message : String(error);
  } finally {
    pendingAsset.value = null;
  }
}

function handleDropRejection(reason: NativeImageDropRejection): void {
  assetError.value = locale.t(`common.image-drop.${reason}`);
}

async function removeAsset(element: FloatingOverlayAssetElementId): Promise<void> {
  if (assetControlsDisabled.value || !assetReference(element)) return;
  const session = workspace.projectSessionGeneration;
  pendingAsset.value = element;
  assetError.value = "";
  try {
    if (!await save() || session !== workspace.projectSessionGeneration) return;
    if (!await workspace.removeMainHudAsset(element)) {
      assetError.value = workspace.mainHudEditError;
    }
  } catch (error) {
    assetError.value = error instanceof Error ? error.message : String(error);
  } finally {
    pendingAsset.value = null;
  }
}
</script>

<template>
  <section
    v-if="project && settings"
    ref="assetRoot"
    class="interface-resource-pane floating-overlay-settings-pane"
    :aria-busy="busy"
  >
    <header class="interface-pane-header">
      <span class="interface-pane-icon" aria-hidden="true"><PanelTop :size="20" /></span>
      <div>
        <h2>{{ locale.t("main-hud.floating-overlay.title") }}</h2>
        <p>{{ locale.t("main-hud.floating-overlay.description") }}</p>
      </div>
      <span class="interface-state-badge" :class="{ 'is-complete': allEnabled }">
        {{ locale.t("main-hud.floating-overlay.enabled-count", { count: enabledCount }) }}
      </span>
    </header>

    <div class="floating-overlay-settings-body">
      <div class="floating-overlay-settings-toolbar">
        <span class="floating-overlay-settings-summary">
          <CheckCheck v-if="allEnabled" :size="16" aria-hidden="true" />
          <CircleOff v-else-if="noneEnabled" :size="16" aria-hidden="true" />
          <Info v-else :size="16" aria-hidden="true" />
          {{ locale.t(allEnabled
            ? "main-hud.floating-overlay.status.all"
            : noneEnabled
              ? "main-hud.floating-overlay.status.none"
              : "main-hud.floating-overlay.status.partial") }}
        </span>
        <div class="floating-overlay-settings-actions">
          <button
            class="button button--quiet"
            type="button"
            :disabled="settingsDisabled || allEnabled"
            @click="setAll(true)"
          >
            <CheckCheck :size="16" aria-hidden="true" />
            {{ locale.t("main-hud.floating-overlay.enable-all") }}
          </button>
          <button
            class="button button--quiet"
            type="button"
            :disabled="settingsDisabled || noneEnabled"
            @click="setAll(false)"
          >
            <CircleOff :size="16" aria-hidden="true" />
            {{ locale.t("main-hud.floating-overlay.disable-all") }}
          </button>
        </div>
      </div>

      <section class="floating-overlay-assets" aria-labelledby="floating-overlay-assets-title">
        <header class="floating-overlay-assets-header">
          <Images :size="18" aria-hidden="true" />
          <h3 id="floating-overlay-assets-title">
            {{ locale.t("main-hud.floating-overlay.assets-title") }}
          </h3>
        </header>
        <div class="floating-overlay-asset-list">
          <article
            v-for="row in quickAssetRows"
            :key="row.element"
            class="floating-overlay-asset-row"
            :class="{ 'is-background': row.element.endsWith('Background') }"
          >
            <button
              class="floating-overlay-asset-thumb"
              :class="{ 'is-drop-target': dropTarget === row.element }"
              type="button"
              :data-native-image-drop-key="row.element"
              :disabled="assetControlsDisabled"
              :aria-busy="pendingAsset === row.element"
              :aria-label="locale.t(assetReference(row.element)
                ? 'main-hud.assets.replace-aria'
                : 'main-hud.assets.choose-aria', { element: assetLabel(row.element) })"
              :title="locale.t(assetReference(row.element)
                ? 'main-hud.assets.replace-aria'
                : 'main-hud.assets.choose-aria', { element: assetLabel(row.element) })"
              @click="chooseAsset(row.element)"
            >
              <span
                class="floating-overlay-asset-artwork"
                :class="{ 'is-situation': row.element === 'floatingOverlaySituationBackground' }"
              >
                <ManagedImagePreviewSource
                  v-if="assetReference(row.element) || !row.element.endsWith('CloseButton')"
                  :request="previewRequest(row.element)"
                  :revision="previewRevision"
                  :alt="locale.t('main-hud.preview.element-alt', { element: assetLabel(row.element) })"
                  :loading-label="locale.t('main-hud.preview.loading')"
                  :unavailable-label="locale.t('main-hud.preview.unavailable')"
                  :error-label="locale.t('main-hud.preview.failed')"
                  :interactive="false"
                  compact
                />
                <X v-else :size="24" aria-hidden="true" />
                <span
                  v-if="row.element === 'floatingOverlaySituationBackground'"
                  class="floating-situation-close-preview"
                  :style="SITUATION_CLOSE_PREVIEW_STYLE"
                  aria-hidden="true"
                >
                  <ManagedImagePreviewSource
                    v-if="assetReference('floatingOverlaySituationCloseButton')"
                    :request="previewRequest('floatingOverlaySituationCloseButton')"
                    :revision="previewRevision"
                    alt=""
                    :loading-label="locale.t('main-hud.preview.loading')"
                    :unavailable-label="locale.t('main-hud.preview.unavailable')"
                    :error-label="locale.t('main-hud.preview.failed')"
                    :interactive="false"
                    compact
                  />
                  <X v-else aria-hidden="true" />
                </span>
              </span>
            </button>
            <div class="floating-overlay-asset-copy">
              <strong>{{ assetLabel(row.element) }}</strong>
              <span>{{ assetMetadata(row.element) }}</span>
            </div>
            <div class="floating-overlay-asset-actions">
              <button
                class="icon-button"
                type="button"
                :disabled="assetControlsDisabled"
                :aria-busy="pendingAsset === row.element"
                :aria-label="locale.t(assetReference(row.element)
                  ? 'main-hud.assets.replace-aria'
                  : 'main-hud.assets.choose-aria', { element: assetLabel(row.element) })"
                :title="locale.t(assetReference(row.element)
                  ? 'main-hud.assets.replace-aria'
                  : 'main-hud.assets.choose-aria', { element: assetLabel(row.element) })"
                @click="chooseAsset(row.element)"
              >
                <RefreshCw v-if="assetReference(row.element)" :size="16" aria-hidden="true" />
                <ImagePlus v-else :size="16" aria-hidden="true" />
              </button>
              <button
                class="icon-button floating-overlay-asset-remove"
                type="button"
                :disabled="assetControlsDisabled || !assetReference(row.element)"
                :aria-label="locale.t('main-hud.assets.remove-aria', { element: assetLabel(row.element) })"
                :title="locale.t('main-hud.assets.remove-aria', { element: assetLabel(row.element) })"
                @click="removeAsset(row.element)"
              >
                <Trash2 :size="16" aria-hidden="true" />
              </button>
              <label v-if="row.option" class="floating-overlay-asset-toggle">
                <input
                  type="checkbox"
                  :disabled="settingsDisabled"
                  :checked="isEnabled(row.option)"
                  :aria-label="optionLabel(row.option)"
                  @change="setOption(row.option, $event)"
                />
                <span class="floating-overlay-toggle" aria-hidden="true"><span /></span>
              </label>
            </div>
          </article>
        </div>
        <p v-if="assetError" class="inspector-form-error" role="alert">{{ assetError }}</p>
      </section>

      <section class="floating-overlay-layout" aria-labelledby="floating-overlay-layout-title">
        <header class="floating-overlay-assets-header">
          <PanelTop :size="18" aria-hidden="true" />
          <div>
            <h3 id="floating-overlay-layout-title">
              {{ locale.t("main-hud.floating-overlay.layout-title") }}
            </h3>
            <p>{{ locale.t("main-hud.floating-overlay.layout-description") }}</p>
          </div>
        </header>
        <div class="floating-overlay-layout-designer">
          <InterfaceScreenDesigner screen-id="floatingOverlay" />
        </div>
      </section>

      <p class="floating-overlay-settings-note">
        <Info :size="16" aria-hidden="true" />
        {{ locale.t("main-hud.floating-overlay.note") }}
      </p>
    </div>

    <footer class="floating-overlay-settings-footer">
      <span aria-live="polite">
        {{ locale.t(mainHud.saveSucceeded
          ? "main-hud.floating-overlay.status.saved"
          : mainHud.dirty
            ? "main-hud.floating-overlay.status.dirty"
            : "main-hud.floating-overlay.status.clean") }}
      </span>
      <div>
        <button
          class="button button--quiet"
          type="button"
          :disabled="busy || !mainHud.dirty"
          @click="reset"
        >
          <RotateCcw :size="17" aria-hidden="true" />
          {{ locale.t("main-hud.floating-overlay.reset") }}
        </button>
      </div>
    </footer>
  </section>

  <section v-else class="interface-resource-pane interface-panel-load-state floating-overlay-settings-empty">
    <AlertTriangle :size="30" aria-hidden="true" />
    <strong>{{ locale.t("main-hud.workspace.empty-title") }}</strong>
    <span>{{ locale.t("main-hud.floating-overlay.empty-description") }}</span>
  </section>
</template>
