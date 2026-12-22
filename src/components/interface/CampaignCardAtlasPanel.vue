<script setup lang="ts">
import {
  AlertTriangle,
  CalendarClock,
  Check,
  Images,
  Layers3,
  Link2,
  RefreshCw,
  Save,
  ShieldCheck,
  Type as TypeIcon,
  Unlink
} from "@lucide/vue";
import { computed, ref, watch } from "vue";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import { rasterizeCampaignCardText } from "../../features/campaign-card-composition/rasterizer";
import { selectCampaignCardFile } from "../../services/native-dialog";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  CampaignCardAtlasImagePreviewPayload,
  CampaignCardSeries,
  CampaignCardTextMode
} from "../../types/contracts";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";
import DiscardChangesDialog from "../ui/DiscardChangesDialog.vue";
import {
  CAMPAIGN_CARD_ATLASES_IMPORT_ID,
  errorText,
  projectStatusKey
} from "./resource-presenters";

interface CampaignCardSlot {
  readonly id: CampaignCardSeries;
  readonly labelKey: string;
}

const emit = defineEmits<{ error: [message: string] }>();
const defaultCardSlot: CampaignCardSlot = {
  id: "axis",
  labelKey: "interface.workspace.campaign-cards.series.axis"
};
const cardSlots: readonly CampaignCardSlot[] = [
  defaultCardSlot,
  { id: "allies", labelKey: "interface.workspace.campaign-cards.series.allies" },
  { id: "wto", labelKey: "interface.workspace.campaign-cards.series.wto" },
  { id: "nato", labelKey: "interface.workspace.campaign-cards.series.nato" }
];
const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const selectedSeries = ref<CampaignCardSeries>("axis");
const pendingSeries = ref<CampaignCardSeries | null>(null);
const draftTitle = ref("");
const draftTime = ref("");
const replacementConfirmed = ref(false);
const modeConfirmed = ref(false);
const savingText = ref(false);
const project = computed(() => workspace.campaignCardAtlases);
const anyBusy = computed(() => Boolean(workspace.busyAction) || savingText.value);
const textDisabled = computed(() => !workspace.campaignCardManagedTextEditSupported
  || (anyBusy.value && !savingText.value));
const saveBusy = computed(
  () => workspace.busyAction === "save-campaign-card-composition"
);
const dirty = computed(() => {
  const dirtyIds = workspace.summary?.dirtyImportIds ?? [];
  return dirtyIds.includes(CAMPAIGN_CARD_ATLASES_IMPORT_ID)
    || dirtyIds.includes("project-string-tables");
});
const statusKey = computed(() =>
  projectStatusKey(project.value ?? { initialized: false, complete: false })
);
const selectedCard = computed(() =>
  project.value?.cards.find((card) => card.series === selectedSeries.value) ?? null
);
const selectedSlot = computed(() =>
  cardSlots.find((slot) => slot.id === selectedSeries.value) ?? defaultCardSlot
);
const previewRevision = computed(() => workspace.summary?.revision);
const titleLength = computed(() => Array.from(draftTitle.value.trim()).length);
const timeLength = computed(() => Array.from(draftTime.value.trim()).length);
const draftValid = computed(
  () =>
    draftTitle.value.trim() === draftTitle.value
    && draftTime.value.trim() === draftTime.value
    && titleLength.value <= 8
    && timeLength.value <= 16
);
const draftChanged = computed(
  () =>
    selectedCard.value !== null
    && (draftTitle.value !== selectedCard.value.title
      || draftTime.value !== selectedCard.value.timeText)
);
useWorkspaceLeaveGuard({
  id: "interface.campaign-card-text-draft",
  moduleId: "interface",
  label: "Campaign card title draft",
  labelKey: "interface.workspace.campaign-cards.unsaved.title",
  description: "Campaign card title and date changes have not been written to the controlled working copy.",
  descriptionKey: "interface.workspace.campaign-cards.unsaved.description",
  isBlocking: () => draftChanged.value,
  save: applyManagedText,
  saveWhileEditing: true,
  isSaving: () => savingText.value,
  canSave: () => draftValid.value && !anyBusy.value && !savingText.value
    && selectedCard.value?.textMode === "managedOverlay" && workspace.campaignCardManagedTextEditSupported,
  discard: resetTextDraft
});
const managedBusy = computed(
  () => workspace.busyAction === `set-campaign-card-${selectedSeries.value}`
);
const replaceBusy = computed(
  () => workspace.busyAction === `replace-campaign-card-${selectedSeries.value}`
);
const basePreviewRequest = computed<CampaignCardAtlasImagePreviewPayload | null>(() =>
  selectedCard.value
    ? {
        resourceId: CAMPAIGN_CARD_ATLASES_IMPORT_ID,
        selector: { series: selectedSeries.value, layer: "base" }
      }
    : null
);
const titlePreviewRequest = computed<CampaignCardAtlasImagePreviewPayload | null>(() =>
  selectedCard.value?.textMode === "managedOverlay"
    ? {
        resourceId: CAMPAIGN_CARD_ATLASES_IMPORT_ID,
        selector: { series: selectedSeries.value, layer: "title" }
      }
    : null
);
const compositionPreviewRequest = computed<CampaignCardAtlasImagePreviewPayload | null>(() =>
  selectedCard.value
    ? {
        resourceId: CAMPAIGN_CARD_ATLASES_IMPORT_ID,
        selector: { series: selectedSeries.value, layer: "composition" }
      }
    : null
);

watch(
  selectedCard,
  () => { if (!savingText.value) resetTextDraft(); },
  { immediate: true }
);

function resetTextDraft(): void {
  draftTitle.value = selectedCard.value?.title ?? "";
  draftTime.value = selectedCard.value?.timeText ?? "";
  replacementConfirmed.value = false;
  modeConfirmed.value = false;
}

function textModeKey(mode: CampaignCardTextMode): string {
  return mode === "embedded"
    ? "interface.workspace.campaign-cards.mode.embedded"
    : "interface.workspace.campaign-cards.mode.managed-overlay";
}

async function selectSeries(series: CampaignCardSeries): Promise<void> {
  if (series === selectedSeries.value || anyBusy.value || savingText.value) return;
  if (draftChanged.value) {
    if (!await workspace.captureDrafts()) return;
  }
  selectedSeries.value = series;
}

function discardAndSelectSeries(): void {
  const series = pendingSeries.value;
  pendingSeries.value = null;
  if (!series) return;
  resetTextDraft();
  selectedSeries.value = series;
}

async function applyManagedText(): Promise<boolean> {
  const card = selectedCard.value;
  if (
    !card
    || !workspace.campaignCardManagedTextEditSupported
    || !draftValid.value
    || anyBusy.value
    || savingText.value
  ) return false;
  const snapshot = { title: draftTitle.value, time: draftTime.value, series: selectedSeries.value };
  savingText.value = true;
  emit("error", "");
  try {
    let cleanBasePath: string | undefined;
    if (card.textMode === "embedded") {
      if (!modeConfirmed.value) return false;
      cleanBasePath = await selectCampaignCardFile(
        locale.t("interface.workspace.campaign-cards.clean-base-dialog", {
          series: locale.t(selectedSlot.value.labelKey)
        })
      ) ?? undefined;
      if (!cleanBasePath) return false;
    }
    const rasters = await rasterizeCampaignCardText(snapshot.title, snapshot.time);
    if (await workspace.setCampaignCardComposition(
      snapshot.series,
      snapshot.title,
      snapshot.time,
      "managedOverlay",
      rasters.titlePngBytes,
      rasters.timePngBytes,
      cleanBasePath
    )) {
      modeConfirmed.value = false;
      return true;
    }
    return false;
  } catch (error) {
    emit("error", errorText(error));
    return false;
  } finally { savingText.value = false; }
}

async function embedManagedText(): Promise<void> {
  const card = selectedCard.value;
  if (
    !card
    || card.textMode !== "managedOverlay"
    || !workspace.campaignCardManagedTextEditSupported
    || !modeConfirmed.value
    || anyBusy.value
  ) return;
  emit("error", "");
  try {
    if (await workspace.setCampaignCardComposition(
      selectedSeries.value,
      card.title,
      card.timeText,
      "embedded"
    )) {
      modeConfirmed.value = false;
    }
  } catch (error) {
    emit("error", errorText(error));
  }
}

async function chooseCompleteCard(): Promise<void> {
  if (!replacementConfirmed.value || anyBusy.value || !selectedCard.value) return;
  emit("error", "");
  try {
    const sourcePath = await selectCampaignCardFile(locale.t(selectedSlot.value.labelKey));
    if (
      sourcePath
      && await workspace.replaceCampaignCardCompleteImage(selectedSeries.value, sourcePath)
    ) {
      replacementConfirmed.value = false;
    }
  } catch (error) {
    emit("error", errorText(error));
  }
}

async function save(): Promise<void> {
  if (!dirty.value || anyBusy.value) return;
  await workspace.saveCampaignCardComposition();
}
</script>

<template>
  <section
    v-if="project"
    class="interface-resource-pane interface-campaign-card-pane"
    :aria-busy="anyBusy"
  >
    <header class="interface-pane-header">
      <span class="interface-pane-icon" aria-hidden="true"><Images :size="20" /></span>
      <div>
        <h2>{{ locale.t("interface.workspace.campaign-cards.title") }}</h2>
        <p>{{ locale.t("interface.workspace.campaign-cards.description") }}</p>
      </div>
      <span
        class="interface-state-badge"
        :class="{ 'is-complete': project.complete, 'is-partial': project.initialized && !project.complete }"
      >
        <Check v-if="project.complete" :size="14" aria-hidden="true" />
        <AlertTriangle v-else-if="project.initialized" :size="14" aria-hidden="true" />
        {{ locale.t(statusKey) }}
      </span>
    </header>

    <div class="interface-pane-meta">
      <span><ShieldCheck :size="16" aria-hidden="true" />{{ locale.t("interface.workspace.campaign-cards.atomic") }}</span>
      <span :class="{ 'is-dirty': dirty }">{{ locale.t(dirty ? "interface.workspace.status.dirty" : "interface.workspace.status.saved") }}</span>
    </div>

    <div class="interface-campaign-card-body">
      <p
        v-if="project.metadataDocuments.length && !project.metadataSynchronized"
        class="interface-field-warning"
        role="status"
      >
        <AlertTriangle :size="15" aria-hidden="true" />
        {{ locale.t("interface.workspace.campaign-cards.metadata-drift") }}
      </p>

      <template v-if="project.cards.length">
        <div
          class="interface-campaign-series-tabs"
          role="tablist"
          :aria-label="locale.t('interface.workspace.campaign-cards.inventory')"
        >
          <button
            v-for="slot in cardSlots"
            :id="`campaign-card-tab-${slot.id}`"
            :key="slot.id"
            class="interface-campaign-series-tab"
            :class="{ 'is-active': selectedSeries === slot.id }"
            type="button"
            role="tab"
            :aria-selected="selectedSeries === slot.id"
            :aria-controls="`campaign-card-panel-${slot.id}`"
            @click="selectSeries(slot.id)"
          >
            <span>{{ cardSlots.indexOf(slot) + 1 }}</span>
            <strong>{{ locale.t(slot.labelKey) }}</strong>
            <time>{{ project.cards.find((card) => card.series === slot.id)?.timeText }}</time>
          </button>
        </div>

        <div
          v-if="selectedCard"
          :id="`campaign-card-panel-${selectedSeries}`"
          class="interface-campaign-composer"
          role="tabpanel"
          :aria-labelledby="`campaign-card-tab-${selectedSeries}`"
        >
          <section class="interface-campaign-final-preview" aria-labelledby="campaign-final-preview-title">
            <header>
              <span><Layers3 :size="17" aria-hidden="true" /></span>
              <div>
                <h3 id="campaign-final-preview-title">
                  {{ locale.t("interface.workspace.campaign-cards.preview.final") }}
                </h3>
                <p>{{ locale.t(textModeKey(selectedCard.textMode)) }}</p>
              </div>
            </header>
            <div class="interface-campaign-final-frame">
              <ManagedImagePreviewSource
                :request="compositionPreviewRequest"
                :revision="previewRevision"
                :alt="locale.t('interface.workspace.campaign-cards.preview.final-alt', {
                  series: locale.t(selectedSlot.labelKey)
                })"
                :loading-label="locale.t('interface.workspace.campaign-cards.preview.loading')"
                :unavailable-label="locale.t('interface.workspace.campaign-cards.preview.unavailable')"
                :error-label="locale.t('interface.workspace.campaign-cards.preview.failed')"
              />
            </div>
          </section>

          <section class="interface-campaign-text-editor" aria-labelledby="campaign-text-editor-title">
            <header>
              <span><TypeIcon :size="17" aria-hidden="true" /></span>
              <div>
                <h3 id="campaign-text-editor-title">
                  {{ locale.t("interface.workspace.campaign-cards.editor.title") }}
                </h3>
                <p>{{ locale.t("interface.workspace.campaign-cards.editor.metadata", {
                  count: project.metadataDocuments.length
                }) }}</p>
              </div>
            </header>

            <div class="interface-campaign-fields">
              <label>
                <span><TypeIcon :size="15" aria-hidden="true" />{{ locale.t("interface.workspace.campaign-cards.editor.heading") }}</span>
                <input
                  v-model="draftTitle"
                  type="text"
                  :disabled="textDisabled || selectedCard.textMode === 'embedded'"
                  :aria-invalid="titleLength > 8"
                />
                <small :class="{ 'is-invalid': titleLength > 8 }">{{ titleLength }} / 8</small>
              </label>
              <label>
                <span><CalendarClock :size="15" aria-hidden="true" />{{ locale.t("interface.workspace.campaign-cards.editor.time") }}</span>
                <input
                  v-model="draftTime"
                  type="text"
                  :disabled="textDisabled || selectedCard.textMode === 'embedded'"
                  :aria-invalid="timeLength > 16"
                />
                <small :class="{ 'is-invalid': timeLength > 16 }">{{ timeLength }} / 16</small>
              </label>
            </div>

            <p v-if="!workspace.campaignCardManagedTextEditSupported" class="interface-field-warning" role="status">
              <AlertTriangle :size="15" aria-hidden="true" />
              {{ locale.t("interface.workspace.campaign-cards.editor.unavailable") }}
            </p>

            <div v-else class="interface-campaign-mode-actions">
              <template v-if="selectedCard.textMode === 'managedOverlay'">
                <label class="interface-overwrite-confirmation">
                  <input v-model="modeConfirmed" type="checkbox" :disabled="anyBusy" />
                  <span>{{ locale.t("interface.workspace.campaign-cards.editor.embed-confirm") }}</span>
                </label>
                <button
                  class="button button--quiet"
                  type="button"
                  :disabled="anyBusy || !modeConfirmed || draftChanged"
                  :aria-busy="managedBusy"
                  @click="embedManagedText"
                >
                  <Unlink :size="17" aria-hidden="true" />
                  {{ locale.t("interface.workspace.campaign-cards.editor.embed") }}
                </button>
              </template>
              <template v-else>
                <label class="interface-overwrite-confirmation">
                  <input v-model="modeConfirmed" type="checkbox" :disabled="anyBusy" />
                  <span>{{ locale.t("interface.workspace.campaign-cards.editor.restore-confirm") }}</span>
                </label>
                <button
                  class="button button--primary"
                  type="button"
                  :disabled="anyBusy || !modeConfirmed || !draftValid"
                  :aria-busy="managedBusy"
                  @click="applyManagedText"
                >
                  <Link2 :size="17" aria-hidden="true" />
                  {{ locale.t("interface.workspace.campaign-cards.editor.restore") }}
                </button>
              </template>
            </div>
          </section>

          <section class="interface-campaign-raw-layers" aria-labelledby="campaign-raw-layers-title">
            <header>
              <h3 id="campaign-raw-layers-title">
                {{ locale.t("interface.workspace.campaign-cards.preview.heading") }}
              </h3>
            </header>
            <div class="interface-campaign-preview-pair">
              <figure class="interface-campaign-preview-item">
                <div class="interface-campaign-layer-preview">
                  <ManagedImagePreviewSource
                    :request="basePreviewRequest"
                    :revision="previewRevision"
                    :alt="locale.t('interface.workspace.campaign-cards.preview.base-alt', {
                      series: locale.t(selectedSlot.labelKey)
                    })"
                    :loading-label="locale.t('interface.workspace.campaign-cards.preview.loading')"
                    :unavailable-label="locale.t('interface.workspace.campaign-cards.preview.unavailable')"
                    :error-label="locale.t('interface.workspace.campaign-cards.preview.failed')"
                    compact
                  />
                </div>
                <figcaption>{{ locale.t("interface.workspace.campaign-cards.preview.base") }}</figcaption>
              </figure>
              <figure class="interface-campaign-preview-item">
                <div class="interface-campaign-layer-preview">
                  <ManagedImagePreviewSource
                    :request="titlePreviewRequest"
                    :revision="previewRevision"
                    :alt="locale.t('interface.workspace.campaign-cards.preview.title-alt', {
                      series: locale.t(selectedSlot.labelKey)
                    })"
                    :loading-label="locale.t('interface.workspace.campaign-cards.preview.loading')"
                    :unavailable-label="locale.t(selectedCard.textMode === 'embedded'
                      ? 'interface.workspace.campaign-cards.preview.embedded'
                      : 'interface.workspace.campaign-cards.preview.unavailable')"
                    :error-label="locale.t('interface.workspace.campaign-cards.preview.failed')"
                    compact
                  />
                </div>
                <figcaption>{{ locale.t("interface.workspace.campaign-cards.preview.title-layer") }}</figcaption>
              </figure>
            </div>
          </section>

          <section class="interface-campaign-replacement" aria-labelledby="campaign-replacement-title">
            <header>
              <h3 id="campaign-replacement-title">
                {{ locale.t("interface.workspace.campaign-cards.replace-heading") }}
              </h3>
              <span class="interface-text-mode" :class="`is-${selectedCard.textMode}`">
                {{ locale.t(textModeKey(selectedCard.textMode)) }}
              </span>
            </header>
            <label class="interface-overwrite-confirmation">
              <input
                v-model="replacementConfirmed"
                type="checkbox"
                :disabled="anyBusy || !workspace.campaignCardAtlasEditSupported"
              />
              <span>{{ locale.t("interface.workspace.campaign-cards.confirm-complete-image", {
                series: locale.t(selectedSlot.labelKey),
                time: selectedCard.timeText
              }) }}</span>
            </label>
            <button
              class="button button--quiet"
              type="button"
              :disabled="anyBusy || !replacementConfirmed || !workspace.campaignCardAtlasEditSupported"
              :aria-busy="replaceBusy"
              @click="chooseCompleteCard"
            >
              <RefreshCw :size="17" aria-hidden="true" />
              {{ locale.t(replaceBusy
                ? "interface.workspace.campaign-cards.running"
                : "interface.workspace.campaign-cards.replace", {
                    series: locale.t(selectedSlot.labelKey)
                  }) }}
            </button>
          </section>
        </div>
      </template>

      <p v-else class="interface-field-warning" role="alert">
        <AlertTriangle :size="15" aria-hidden="true" />
        {{ locale.t("interface.workspace.campaign-cards.incomplete") }}
      </p>
    </div>

    <p class="interface-safety-note">
      {{ locale.t("interface.workspace.campaign-cards.preservation") }}
    </p>
    <footer class="interface-pane-actions is-end">
    </footer>
  </section>
  <DiscardChangesDialog
    v-if="pendingSeries"
    :title="locale.t('interface.workspace.campaign-cards.unsaved.title')"
    :description="locale.t('interface.workspace.campaign-cards.unsaved.description')"
    :keep-label="locale.t('interface.workspace.campaign-cards.unsaved.keep')"
    :discard-label="locale.t('interface.workspace.campaign-cards.unsaved.discard')"
    @keep="pendingSeries = null"
    @discard="discardAndSelectSeries"
  />
</template>
