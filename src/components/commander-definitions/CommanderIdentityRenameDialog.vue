<script setup lang="ts">
import { Network, PencilLine, ShieldUser, X } from "@lucide/vue";
import { computed, ref } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { isRuntimeCommanderName } from "../../features/commander-definitions/model";
import { useLocaleStore } from "../../stores/locale";

const props = defineProps<{
  currentName: string;
  knownNames: readonly string[];
  scenarioCount: number;
  tutorialReferenceCount: number;
  stringKeyCount: number;
  busy: boolean;
  errorMessage?: string;
}>();

const emit = defineEmits<{
  close: [];
  confirm: [newName: string];
}>();

const locale = useLocaleStore();
const dialogRef = ref<HTMLElement | null>(null);
const inputRef = ref<HTMLInputElement | null>(null);
const newName = ref(props.currentName);
const { trapFocus } = useDialogFocus(dialogRef, () => inputRef.value);
const duplicate = computed(() => props.knownNames.some(
  (name) => name !== props.currentName
    && name.toLocaleLowerCase() === newName.value.toLocaleLowerCase()
));
const invalidName = computed(() => !isRuntimeCommanderName(newName.value));
const valid = computed(() =>
  newName.value !== props.currentName && !invalidName.value && !duplicate.value
);
const localErrorKey = computed(() => {
  if (duplicate.value) return "general-portraits.commander-definitions.rename.error.duplicate";
  if (invalidName.value && newName.value.length > 0) {
    return "general-portraits.commander-definitions.rename.error.name";
  }
  return null;
});

function close(): void {
  if (!props.busy) emit("close");
}

function confirm(): void {
  if (!props.busy && valid.value) emit("confirm", newName.value);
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
        aria-labelledby="commander-identity-rename-title"
        aria-describedby="commander-identity-rename-description"
        :aria-busy="busy"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc="close"
      >
        <header class="commander-definition-add-header">
          <div>
            <p class="eyebrow">{{ locale.t("general-portraits.commander-definitions.rename.eyebrow") }}</p>
            <h2 id="commander-identity-rename-title">
              {{ locale.t("general-portraits.commander-definitions.rename.title") }}
            </h2>
            <p id="commander-identity-rename-description">
              {{ locale.t("general-portraits.commander-definitions.rename.description") }}
            </p>
          </div>
          <button
            class="icon-button"
            type="button"
            :disabled="busy"
            :aria-label="locale.t('general-portraits.commander-definitions.rename.close')"
            :title="locale.t('general-portraits.commander-definitions.rename.close')"
            @click="close"
          >
            <X :size="19" aria-hidden="true" />
          </button>
        </header>

        <form class="commander-definition-add-form" @submit.prevent="confirm">
          <label class="commander-definition-add-field">
            <span>
              <ShieldUser :size="17" aria-hidden="true" />
              {{ locale.t("general-portraits.commander-definitions.rename.current-name") }}
            </span>
            <input :value="currentName" type="text" disabled />
          </label>
          <label class="commander-definition-add-field">
            <span>
              <PencilLine :size="17" aria-hidden="true" />
              {{ locale.t("general-portraits.commander-definitions.rename.new-name") }}
            </span>
            <input
              ref="inputRef"
              v-model="newName"
              type="text"
              maxlength="64"
              autocomplete="off"
              required
              :disabled="busy"
              :aria-invalid="invalidName || duplicate ? 'true' : undefined"
              :aria-describedby="localErrorKey || errorMessage
                ? 'commander-identity-rename-error'
                : undefined"
            />
          </label>

          <section class="commander-reference-section" aria-labelledby="rename-impact-title">
            <header>
              <Network :size="18" aria-hidden="true" />
              <h3 id="rename-impact-title">
                {{ locale.t("general-portraits.commander-definitions.rename.impact") }}
              </h3>
            </header>
            <dl class="commander-reference-metrics">
              <div>
                <dt>{{ locale.t("general-portraits.commander-definitions.rename.scenarios") }}</dt>
                <dd>{{ scenarioCount }}</dd>
              </div>
              <div>
                <dt>{{ locale.t("general-portraits.commander-definitions.rename.tutorial") }}</dt>
                <dd>{{ tutorialReferenceCount }}</dd>
              </div>
              <div>
                <dt>{{ locale.t("general-portraits.commander-definitions.rename.string-keys") }}</dt>
                <dd>{{ stringKeyCount }}</dd>
              </div>
            </dl>
          </section>

          <p
            v-if="localErrorKey || errorMessage"
            id="commander-identity-rename-error"
            class="commander-definition-add-error"
            role="alert"
          >
            {{ localErrorKey ? locale.t(localErrorKey) : errorMessage }}
          </p>
        </form>

        <footer class="commander-definition-add-footer">
          <button class="button button--quiet" type="button" :disabled="busy" @click="close">
            {{ locale.t("general-portraits.commander-definitions.rename.cancel") }}
          </button>
          <button
            class="button button--primary"
            type="button"
            :disabled="!valid || busy"
            :aria-busy="busy"
            @click="confirm"
          >
            <PencilLine :size="17" aria-hidden="true" />
            {{ locale.t(busy
              ? "general-portraits.commander-definitions.rename.renaming"
              : "general-portraits.commander-definitions.rename.confirm") }}
          </button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>
