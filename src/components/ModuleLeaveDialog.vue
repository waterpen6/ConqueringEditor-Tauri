<script setup lang="ts">
import { AlertTriangle } from "@lucide/vue";
import { computed, ref } from "vue";
import { useDialogFocus } from "../composables/use-dialog-focus";
import { editorModuleRegistry } from "../modules";
import { useLocaleStore } from "../stores/locale";
import { useShellStore } from "../stores/shell";

const shell = useShellStore();
const locale = useLocaleStore();
const dialogRef = ref<HTMLElement | null>(null);
const stayButtonRef = ref<HTMLButtonElement | null>(null);
const { trapFocus } = useDialogFocus(dialogRef, () => stayButtonRef.value);
const pending = computed(() => shell.pendingModuleTransition);
const targetLabel = computed(() => {
  const target = pending.value
    ? editorModuleRegistry.get(pending.value.targetModuleId)
    : undefined;
  return target?.labelKey
    ? locale.t(target.labelKey, {}, target.label)
    : target?.label ?? pending.value?.targetModuleId ?? "";
});

function guardLabel(label: string, labelKey?: string): string {
  return labelKey ? locale.t(labelKey, {}, label) : label;
}

function guardDescription(description: string, descriptionKey?: string): string {
  return descriptionKey ? locale.t(descriptionKey, {}, description) : description;
}
</script>

<template>
  <Teleport to="body">
    <div v-if="pending" class="module-leave-backdrop">
      <section
        ref="dialogRef"
        class="module-leave-dialog glass-modal"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="module-leave-title"
        aria-describedby="module-leave-description"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc="shell.cancelPendingModuleTransition"
      >
        <AlertTriangle :size="23" aria-hidden="true" />
        <div class="module-leave-copy">
          <h2 id="module-leave-title">{{ locale.t("navigation.leave.title") }}</h2>
          <p id="module-leave-description">
            {{ locale.t("navigation.leave.description", { target: targetLabel }) }}
          </p>
        </div>

        <ul class="module-leave-guard-list">
          <li v-for="guard in pending.guards" :key="`${guard.ownerId}:${guard.id}`">
            <strong>{{ guardLabel(guard.label, guard.labelKey) }}</strong>
            <span>{{ guardDescription(guard.description, guard.descriptionKey) }}</span>
            <small v-if="guard.error">{{ guard.error }}</small>
          </li>
        </ul>

        <p v-if="pending.errors.length" class="module-leave-error" role="alert">
          {{ locale.t("navigation.leave.failed", { count: pending.errors.length }) }}
        </p>
        <p v-else-if="pending.changedSincePrompt" class="module-leave-error" role="status">
          {{ locale.t("navigation.leave.changed") }}
        </p>

        <div class="module-leave-actions">
          <button
            ref="stayButtonRef"
            class="button button--quiet"
            type="button"
            @click="shell.cancelPendingModuleTransition"
          >
            {{ locale.t("navigation.leave.stay") }}
          </button>
          <button
            class="button button--danger"
            type="button"
            @click="shell.confirmPendingModuleTransition"
          >
            {{ locale.t("navigation.leave.discard") }}
          </button>
        </div>
      </section>
    </div>
  </Teleport>
</template>
