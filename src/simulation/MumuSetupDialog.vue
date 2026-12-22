<script setup lang="ts">
import {
  CheckCircle2,
  FolderSearch,
  LoaderCircle,
  MonitorSmartphone,
  X
} from "@lucide/vue";
import { computed, onMounted, ref } from "vue";
import { useDialogFocus } from "../composables/use-dialog-focus";
import { useExclusiveBodyDialog } from "../composables/use-exclusive-body-dialog";
import { selectLocalDirectory } from "../services/native-dialog";
import { useLocaleStore } from "../stores/locale";
import { useSimulationStore } from "./store";

const props = withDefaults(defineProps<{
  configured: boolean;
  inline?: boolean;
}>(), {
  inline: false
});
const emit = defineEmits<{ close: [] }>();
const locale = useLocaleStore();
const simulation = useSimulationStore();
const backdropRef = ref<HTMLElement | null>(null);
const dialogRef = ref<HTMLElement | null>(null);
const pathInputRef = ref<HTMLInputElement | null>(null);
const draftPath = ref(simulation.mumuInstallDirectory);
const pickerError = ref("");
const displayedError = computed(
  () => pickerError.value || simulation.mumuConfigurationError
);
const canSubmit = computed(
  () => Boolean(draftPath.value.trim()) && !simulation.mumuConfiguring
);
const exclusiveBackdropRef = computed(() => props.inline ? null : backdropRef.value);
const { trapFocus } = useDialogFocus(dialogRef, () => pathInputRef.value);

useExclusiveBodyDialog(exclusiveBackdropRef);

onMounted(() => simulation.clearMumuConfigurationError());

async function browse(): Promise<void> {
  if (simulation.mumuConfiguring) return;
  pickerError.value = "";
  simulation.clearMumuConfigurationError();
  try {
    const selected = await selectLocalDirectory(locale.t("simulation.mumu-setup.browse-title"));
    if (selected) draftPath.value = selected;
  } catch (error) {
    pickerError.value = describeError(error);
  }
}

async function confirm(): Promise<void> {
  if (!canSubmit.value) return;
  pickerError.value = "";
  const configured = await simulation.configureMumuInstallDirectory(draftPath.value);
  if (configured) emit("close");
}

function close(): void {
  if (!props.inline && !simulation.mumuConfiguring) emit("close");
}

function onKeydown(event: KeyboardEvent): void {
  if (props.inline) return;
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    close();
    return;
  }
  trapFocus(event);
}

function clearError(): void {
  pickerError.value = "";
  simulation.clearMumuConfigurationError();
}

function describeError(error: unknown): string {
  if (error && typeof error === "object" && "message" in error) {
    const message = (error as { message?: unknown }).message;
    if (typeof message === "string") return message;
  }
  return String(error);
}
</script>

<template>
  <Teleport to="body" :disabled="inline">
    <div
      ref="backdropRef"
      :class="inline ? 'simulation-mumu-setup-inline' : 'modal-backdrop simulation-mumu-setup-backdrop'"
    >
      <section
        ref="dialogRef"
        class="simulation-mumu-setup"
        :class="inline ? 'simulation-mumu-setup--inline' : 'glass-modal'"
        :role="inline ? 'region' : 'dialog'"
        :aria-modal="inline ? undefined : 'true'"
        aria-labelledby="simulation-mumu-setup-title"
        :aria-busy="simulation.mumuConfiguring"
        tabindex="-1"
        @keydown="onKeydown"
      >
        <header>
          <span class="simulation-mumu-setup-icon" aria-hidden="true">
            <MonitorSmartphone :size="22" />
          </span>
          <div>
            <p class="eyebrow">MUMU RUNTIME</p>
            <h2 id="simulation-mumu-setup-title">
              {{ locale.t(inline
                ? "simulation.mumu-setup.waiting-title"
                : configured
                  ? "simulation.mumu-setup.change-title"
                  : "simulation.mumu-setup.title") }}
            </h2>
          </div>
          <button
            v-if="!inline"
            class="icon-button"
            type="button"
            :disabled="simulation.mumuConfiguring"
            :aria-label="locale.t('simulation.mumu-setup.close')"
            :title="locale.t('simulation.mumu-setup.close')"
            @click="close"
          >
            <X :size="18" aria-hidden="true" />
          </button>
        </header>

        <div class="simulation-mumu-setup-body">
          <label for="simulation-mumu-install-directory">
            <span>{{ locale.t("simulation.mumu-setup.path") }}</span>
            <div class="simulation-mumu-path-control">
              <input
                id="simulation-mumu-install-directory"
                ref="pathInputRef"
                v-model="draftPath"
                type="text"
                spellcheck="false"
                autocomplete="off"
                :disabled="simulation.mumuConfiguring"
                :placeholder="locale.t('simulation.mumu-setup.placeholder')"
                :aria-invalid="displayedError ? 'true' : undefined"
                :aria-describedby="displayedError ? 'simulation-mumu-setup-error' : undefined"
                @input="clearError"
                @keydown.enter.prevent="confirm"
              />
              <button
                class="icon-button"
                type="button"
                :disabled="simulation.mumuConfiguring"
                :aria-label="locale.t('simulation.mumu-setup.browse')"
                :title="locale.t('simulation.mumu-setup.browse')"
                @click="browse"
              >
                <FolderSearch :size="19" aria-hidden="true" />
              </button>
            </div>
          </label>
          <p
            v-if="displayedError"
            id="simulation-mumu-setup-error"
            class="simulation-mumu-setup-error"
            role="alert"
          >
            {{ displayedError }}
          </p>
        </div>

        <footer>
          <button
            v-if="!inline"
            class="button button--quiet"
            type="button"
            :disabled="simulation.mumuConfiguring"
            @click="close"
          >
            {{ locale.t(configured
              ? "simulation.mumu-setup.cancel"
              : "simulation.mumu-setup.skip") }}
          </button>
          <button
            class="button button--primary"
            type="button"
            :disabled="!canSubmit"
            :aria-busy="simulation.mumuConfiguring"
            @click="confirm"
          >
            <LoaderCircle
              v-if="simulation.mumuConfiguring"
              class="is-spinning"
              :size="18"
              aria-hidden="true"
            />
            <CheckCircle2 v-else :size="18" aria-hidden="true" />
            {{ locale.t(simulation.mumuConfiguring
              ? "simulation.mumu-setup.verifying"
              : "simulation.mumu-setup.confirm") }}
          </button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>
