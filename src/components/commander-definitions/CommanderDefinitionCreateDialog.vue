<script setup lang="ts">
import { FileImage, ImagePlus, Info, Plus, ShieldUser, SlidersHorizontal, X } from "@lucide/vue";
import { computed, reactive, ref } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import {
  isRuntimeCommanderName,
  NEW_GENERAL_PORTRAIT_HEIGHT,
  NEW_GENERAL_PORTRAIT_WIDTH,
  type CommanderCountryOption,
  type CommanderDefinitionCreateRequest
} from "../../features/commander-definitions/model";
import { generalPortraitNameIssue } from "../../features/general-portraits/model";
import { selectGeneralPortraitFile } from "../../services/native-dialog";
import { useLocaleStore } from "../../stores/locale";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";
import GeneralPortraitThumbnail from "../common/GeneralPortraitThumbnail.vue";
import VisualResourceSelect from "../ui/VisualResourceSelect.vue";
import type {
  CanonicalCommanderDefinition,
  CanonicalGeneralPortrait
} from "../../types/contracts";

const props = withDefaults(defineProps<{
  portraits: readonly CanonicalGeneralPortrait[];
  existingPortraitNames: readonly string[];
  usedPortraitNames?: readonly string[];
  countries: readonly CommanderCountryOption[];
  busy: boolean;
  errorMessage?: string;
  hostModuleId?: string;
}>(), {
  hostModuleId: "general-portraits",
  usedPortraitNames: () => []
});

const emit = defineEmits<{
  close: [];
  confirm: [request: CommanderDefinitionCreateRequest];
}>();

const rankOptions = Array.from({ length: 15 }, (_, index) => index);
const medalOptions = [0, 1, 2, 3] as const;
const medalFields = [
  ["infantry", "general-portraits.commander-definitions.editor.infantry"],
  ["airForce", "general-portraits.commander-definitions.editor.air-force"],
  ["artillery", "general-portraits.commander-definitions.editor.artillery"],
  ["armour", "general-portraits.commander-definitions.editor.armour"],
  ["navy", "general-portraits.commander-definitions.editor.navy"],
  ["honour", "general-portraits.commander-definitions.editor.honour"]
] as const;

const locale = useLocaleStore();
const dialogRef = ref<HTMLElement | null>(null);
const portraitSelectRef = ref<InstanceType<typeof VisualResourceSelect> | null>(null);
const uploadNameInputRef = ref<HTMLInputElement | null>(null);
const usedPortraitNamesAtOpen = new Set(
  props.usedPortraitNames.map((name) => name.toLocaleLowerCase())
);
const initialPortrait = props.portraits.find(
  (portrait) => !usedPortraitNamesAtOpen.has(portrait.name.toLocaleLowerCase())
) ?? props.portraits[0] ?? null;
const portraitMode = ref<"existing" | "upload">(props.portraits.length > 0 ? "existing" : "upload");
const existingPortraitName = ref(initialPortrait?.name ?? "");
const uploadName = ref("");
const portraitSourcePath = ref<string | null>(null);
const portraitNamesAtOpen = new Set(
  props.existingPortraitNames.map((name) => name.toLocaleLowerCase())
);
const draft = reactive<CanonicalCommanderDefinition>({
  name: "",
  country: props.countries[0]?.value ?? "",
  rank: 0,
  infantry: 0,
  airForce: 0,
  artillery: 0,
  armour: 0,
  navy: 0,
  honour: 0,
  extensionsPresent: false,
  sourceAttributes: {}
});
const initialDraftSignature = commanderDraftSignature();
const { trapFocus } = useDialogFocus(dialogRef, () => portraitMode.value === "existing"
  ? portraitSelectRef.value?.element() ?? null
  : uploadNameInputRef.value
);
const portraitOptions = computed(() => props.portraits.map((portrait) => ({
  value: portrait.name,
  label: portrait.name,
  description: usedPortraitNamesAtOpen.has(portrait.name.toLocaleLowerCase())
    ? locale.t("general-portraits.commander-definitions.add.portrait-already-used")
    : portrait.resolvedFileName || "将领立绘",
  disabled: usedPortraitNamesAtOpen.has(portrait.name.toLocaleLowerCase())
})));
const countryOptions = computed(() => props.countries.map((country) => ({
  value: country.value,
  label: country.label,
  description: `国家代码 · ${country.value}`
})));
const dirty = computed(() => commanderDraftSignature() !== initialDraftSignature);
useWorkspaceLeaveGuard({
  id: "general-portraits.commander-definitions.create-dialog-draft",
  moduleId: props.hostModuleId,
  label: "Commander definition dialog draft",
  labelKey: "workspace-leave.dialog-draft.title",
  description: "The commander definition in the dialog has not been added.",
  descriptionKey: "workspace-leave.dialog-draft.description",
  isBlocking: () => dirty.value,
  discard: () => emit("close")
});

const selectedName = computed(() => portraitMode.value === "existing"
  ? existingPortraitName.value
  : uploadName.value
);
const countryInvalid = computed(() =>
  draft.country.trim() !== draft.country
    || !/^[A-Za-z0-9_-]{1,32}$/u.test(draft.country)
    || !props.countries.some((country) => country.value === draft.country)
);
const uploadedPortraitAddedDuringDialog = computed(() => {
  const normalized = uploadName.value.toLocaleLowerCase();
  return Boolean(normalized)
    && !portraitNamesAtOpen.has(normalized)
    && props.existingPortraitNames.some((name) => name.toLocaleLowerCase() === normalized);
});
const uploadNameIssue = computed(() => {
  const issue = generalPortraitNameIssue(uploadName.value, props.existingPortraitNames);
  if (issue === "duplicate" && uploadedPortraitAddedDuringDialog.value) return null;
  return issue;
});
const uploadNameInvalid = computed(() =>
  uploadNameIssue.value !== null || !isRuntimeCommanderName(uploadName.value)
);
const valid = computed(() =>
  !countryInvalid.value && (
    portraitMode.value === "existing"
      ? props.portraits.some((portrait) => portrait.name === existingPortraitName.value)
        && !usedPortraitNamesAtOpen.has(existingPortraitName.value.toLocaleLowerCase())
      : Boolean(portraitSourcePath.value) && !uploadNameInvalid.value
  )
);
const localError = computed(() => {
  if (countryInvalid.value && draft.country.length > 0) {
    return locale.t("general-portraits.commander-definitions.add.error.country");
  }
  if (portraitMode.value !== "upload" || !uploadName.value) return "";
  if (uploadNameIssue.value === "duplicate") {
    return locale.t("general-portraits.commander-definitions.add.error.duplicate");
  }
  if (uploadNameInvalid.value) {
    return locale.t("general-portraits.commander-definitions.add.error.name");
  }
  return "";
});
const sourceLabel = computed(() => {
  const normalized = portraitSourcePath.value?.replaceAll("\\", "/") ?? "";
  return normalized.slice(normalized.lastIndexOf("/") + 1) || normalized;
});

function selectPortraitMode(mode: "existing" | "upload"): void {
  if (props.busy || portraitMode.value === mode) return;
  portraitMode.value = mode;
}

async function choosePortraitFile(): Promise<void> {
  if (props.busy) return;
  const sourcePath = await selectGeneralPortraitFile(
    locale.t("general-portraits.commander-definitions.add.upload.file-title"),
    locale.t("general-portraits.dialog.filter")
  );
  if (sourcePath) portraitSourcePath.value = sourcePath;
}

function confirm(): void {
  if (props.busy || !valid.value) return;
  emit("confirm", {
    definition: {
      ...draft,
      name: selectedName.value,
      extensionsPresent: false,
      sourceAttributes: {}
    },
    ...(portraitMode.value === "upload" && portraitSourcePath.value
      ? { portraitSourcePath: portraitSourcePath.value }
      : {})
  });
}

function close(): void {
  if (!props.busy) emit("close");
}

function commanderDraftSignature(): string {
  return JSON.stringify([
    portraitMode.value,
    existingPortraitName.value,
    uploadName.value,
    portraitSourcePath.value,
    draft.country,
    draft.rank,
    draft.infantry,
    draft.airForce,
    draft.artillery,
    draft.armour,
    draft.navy,
    draft.honour
  ]);
}
</script>

<template>
  <Teleport to="body">
    <div class="commander-definition-add-backdrop" @click.self="close">
      <section
        ref="dialogRef"
        class="commander-definition-add-dialog glass-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="commander-definition-add-title"
        aria-describedby="commander-definition-add-description"
        :aria-busy="busy"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc="close"
      >
        <header class="commander-definition-add-header">
          <div>
            <p class="eyebrow">{{ locale.t("general-portraits.commander-definitions.add.eyebrow") }}</p>
            <h2 id="commander-definition-add-title">
              {{ locale.t("general-portraits.commander-definitions.add.title") }}
            </h2>
            <p id="commander-definition-add-description">
              {{ locale.t("general-portraits.commander-definitions.add.description") }}
            </p>
          </div>
          <button
            class="icon-button"
            type="button"
            :disabled="busy"
            :aria-label="locale.t('general-portraits.commander-definitions.add.close')"
            :title="locale.t('general-portraits.commander-definitions.add.close')"
            @click="close"
          >
            <X :size="19" aria-hidden="true" />
          </button>
        </header>

        <form class="commander-definition-add-form" @submit.prevent="confirm">
          <div class="commander-definition-add-portrait">
            <span class="commander-definition-add-portrait-label">
              <ShieldUser :size="17" aria-hidden="true" />
              {{ locale.t("general-portraits.commander-definitions.add.portrait") }}
            </span>
            <div
              class="commander-definition-add-portrait-modes"
              role="tablist"
              :aria-label="locale.t('general-portraits.commander-definitions.add.portrait-mode')"
            >
              <button
                id="commander-definition-existing-portrait-tab"
                type="button"
                role="tab"
                :aria-selected="portraitMode === 'existing'"
                aria-controls="commander-definition-existing-portrait-panel"
                :disabled="busy || portraits.length === 0"
                @click="selectPortraitMode('existing')"
              >
                {{ locale.t("general-portraits.commander-definitions.add.use-existing") }}
              </button>
              <button
                id="commander-definition-upload-portrait-tab"
                type="button"
                role="tab"
                :aria-selected="portraitMode === 'upload'"
                aria-controls="commander-definition-upload-portrait-panel"
                :disabled="busy"
                @click="selectPortraitMode('upload')"
              >
                {{ locale.t("general-portraits.commander-definitions.add.upload-new") }}
              </button>
            </div>

            <div
              v-if="portraitMode === 'existing'"
              id="commander-definition-existing-portrait-panel"
              role="tabpanel"
              aria-labelledby="commander-definition-existing-portrait-tab"
            >
              <VisualResourceSelect
                ref="portraitSelectRef"
                v-model="existingPortraitName"
                :options="portraitOptions"
                :ariaLabel="locale.t('general-portraits.commander-definitions.add.portrait')"
                :disabled="busy"
              >
                <template #visual="{ option }">
                  <GeneralPortraitThumbnail v-if="option" :name="option.value" :alt="`${option.label} 立绘`" />
                  <ShieldUser v-else :size="18" aria-hidden="true" />
                </template>
              </VisualResourceSelect>
            </div>

            <div
              v-else
              id="commander-definition-upload-portrait-panel"
              class="commander-definition-add-upload-panel"
              role="tabpanel"
              aria-labelledby="commander-definition-upload-portrait-tab"
            >
              <p class="commander-definition-add-size-notice" role="note">
                <Info :size="17" aria-hidden="true" />
                <span>{{ locale.t("general-portraits.commander-definitions.add.upload.recommendation", {
                  width: NEW_GENERAL_PORTRAIT_WIDTH,
                  height: NEW_GENERAL_PORTRAIT_HEIGHT
                }) }}</span>
              </p>
              <label class="commander-definition-add-field">
                <span>{{ locale.t("general-portraits.commander-definitions.add.upload.name") }}</span>
                <input
                  ref="uploadNameInputRef"
                  v-model="uploadName"
                  type="text"
                  maxlength="19"
                  autocomplete="off"
                  required
                  :disabled="busy"
                  :aria-invalid="uploadName && uploadNameInvalid ? 'true' : undefined"
                  :aria-describedby="localError ? 'commander-definition-add-error' : undefined"
                />
              </label>
              <button
                class="button button--quiet commander-definition-add-file-action"
                type="button"
                :disabled="busy"
                @click="choosePortraitFile"
              >
                <ImagePlus :size="17" aria-hidden="true" />
                {{ locale.t(portraitSourcePath
                  ? "general-portraits.commander-definitions.add.upload.change-file"
                  : "general-portraits.commander-definitions.add.upload.choose-file") }}
              </button>
              <div v-if="portraitSourcePath" class="commander-definition-add-source">
                <FileImage :size="18" aria-hidden="true" />
                <span>
                  <small>{{ locale.t("general-portraits.commander-definitions.add.upload.selected") }}</small>
                  <strong :title="portraitSourcePath">{{ sourceLabel }}</strong>
                </span>
              </div>
            </div>
          </div>

          <div class="commander-definition-add-field">
            <span id="commander-definition-add-country-label">
              {{ locale.t("general-portraits.commander-definitions.add.country") }}
            </span>
            <VisualResourceSelect
              v-model="draft.country"
              :options="countryOptions"
              :ariaLabel="locale.t('general-portraits.commander-definitions.add.country')"
              :disabled="busy"
              :invalid="countryInvalid"
              :described-by="localError || errorMessage
                ? 'commander-definition-add-error'
                : undefined"
            >
              <template #visual="{ option }">
                <CountryFlagThumbnail
                  v-if="option"
                  :country-id="option.value"
                  :alt="`${option.label} 国旗`"
                  :interactive="false"
                />
                <ShieldUser v-else :size="18" aria-hidden="true" />
              </template>
            </VisualResourceSelect>
          </div>

          <fieldset class="commander-definition-add-rank" :disabled="busy">
            <legend>
              <SlidersHorizontal :size="17" aria-hidden="true" />
              {{ locale.t("general-portraits.commander-definitions.editor.rank") }}
            </legend>
            <select v-model.number="draft.rank">
              <option v-for="rank in rankOptions" :key="rank" :value="rank">{{ rank }}</option>
            </select>
          </fieldset>

          <fieldset class="commander-definition-add-medals" :disabled="busy">
            <legend>{{ locale.t("general-portraits.commander-definitions.editor.medals") }}</legend>
            <label v-for="([field, labelKey]) in medalFields" :key="field">
              <span>{{ locale.t(labelKey) }}</span>
              <select v-model.number="draft[field]">
                <option v-for="level in medalOptions" :key="level" :value="level">
                  {{ level }}
                </option>
              </select>
            </label>
          </fieldset>

          <p
            v-if="errorMessage || localError"
            id="commander-definition-add-error"
            class="commander-definition-add-error"
            role="alert"
          >
            {{ errorMessage || localError }}
          </p>
        </form>

        <footer class="commander-definition-add-footer">
          <button class="button button--quiet" type="button" :disabled="busy" @click="close">
            {{ locale.t("general-portraits.commander-definitions.add.cancel") }}
          </button>
          <button
            class="button button--primary"
            type="button"
            :disabled="!valid || busy"
            :aria-busy="busy"
            @click="confirm"
          >
            <Plus :size="17" aria-hidden="true" />
            {{ locale.t(busy
              ? "general-portraits.commander-definitions.add.adding"
              : "general-portraits.commander-definitions.add.confirm") }}
          </button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>
