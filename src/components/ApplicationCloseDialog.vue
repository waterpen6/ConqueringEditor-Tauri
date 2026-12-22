<script setup lang="ts">
import { AlertTriangle, LogOut, Save, LoaderCircle } from "@lucide/vue";
import { computed, ref } from "vue";
import { applicationCloseController } from "../application-lifecycle";
import { useDialogFocus } from "../composables/use-dialog-focus";
import { useExclusiveBodyDialog } from "../composables/use-exclusive-body-dialog";
import { editorModuleRegistry } from "../modules";
import { useLocaleStore } from "../stores/locale";

const locale = useLocaleStore();
const dialogRef = ref<HTMLElement | null>(null);
const backdropRef = ref<HTMLElement | null>(null);
const cancelButtonRef = ref<HTMLButtonElement | null>(null);
const pending = computed(() => applicationCloseController.pending.value);
const closing = computed(() => applicationCloseController.closing.value);
const saving = computed(() => applicationCloseController.saving.value);
const discarding = computed(() => applicationCloseController.discarding.value);
const moduleRegistryRevision = computed(() => editorModuleRegistry.revision.value);
const { trapFocus } = useDialogFocus(dialogRef, () => cancelButtonRef.value);

useExclusiveBodyDialog(backdropRef);

function moduleLabel(moduleId: string): string {
  void moduleRegistryRevision.value;
  const module = editorModuleRegistry.get(moduleId);
  return module?.labelKey
    ? locale.t(module.labelKey, {}, module.label)
    : module?.label ?? moduleId;
}

function guardLabel(label: string, labelKey?: string): string {
  return labelKey ? locale.t(labelKey, {}, label) : label;
}

function guardDescription(description: string, descriptionKey?: string): string {
  return descriptionKey ? locale.t(descriptionKey, {}, description) : description;
}

function cancel(): void {
  applicationCloseController.cancel();
}

function confirm(): void {
  void applicationCloseController.confirm();
}

function discard(): void {
  void applicationCloseController.discard();
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="pending"
      ref="backdropRef"
      class="module-leave-backdrop application-close-backdrop"
      @click.self="cancel"
    >
      <section
        ref="dialogRef"
        class="module-leave-dialog application-close-dialog glass-modal"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="application-close-title"
        aria-describedby="application-close-description"
        :aria-busy="closing || saving || discarding"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc.prevent.stop="cancel"
      >
        <Save v-if="pending.saveBeforeClose && !pending.errors.length" :size="23" aria-hidden="true" />
        <AlertTriangle v-else :size="23" aria-hidden="true" />
        <div class="module-leave-copy">
          <h2 id="application-close-title">{{ locale.t(pending.failure === 'history' ? 'application.close.history-title'
            : pending.saveBeforeClose ? 'application.close.save-title' : 'application.close.title') }}</h2>
          <p id="application-close-description">
            {{ locale.t(discarding ? 'application.close.discarding-description' : saving ? 'application.close.saving-description'
              : pending.failure === 'history' ? 'application.close.history-description'
              : pending.saveBeforeClose ? 'application.close.save-description' : pending.guards.length
              ? "application.close.description"
              : "application.close.retry-description") }}
          </p>
        </div>

        <ul v-if="pending.guards.length" class="module-leave-guard-list">
          <li v-for="guard in pending.guards" :key="`${guard.ownerId}:${guard.id}`">
            <span class="module-leave-context">
              {{ locale.t("application.close.guard-module", {
                module: moduleLabel(guard.moduleId)
              }) }}
            </span>
            <strong>{{ guardLabel(guard.label, guard.labelKey) }}</strong>
            <span>{{ guardDescription(guard.description, guard.descriptionKey) }}</span>
            <small v-if="guard.error">{{ guard.error }}</small>
          </li>
        </ul>

        <p v-if="pending.errors.length" class="module-leave-error" role="alert">
          {{ locale.t(pending.failure === 'save' ? 'application.close.save-failed'
            : pending.failure === 'history' ? 'application.close.history-warning' : pending.failure === "destroy"
            ? "application.close.destroy-failed"
            : "application.close.failed", { count: pending.errors.length }) }}
        </p>
        <ul v-if="pending.errors.length" class="application-close-errors">
          <li v-for="(error, index) in pending.errors" :key="`${index}:${error}`">
            {{ error }}
          </li>
        </ul>
        <p v-else-if="pending.changedSincePrompt" class="module-leave-error" role="status">
          {{ locale.t("application.close.changed") }}
        </p>

        <div class="module-leave-actions">
          <button
            ref="cancelButtonRef"
            class="button button--quiet"
            type="button"
            :disabled="closing"
            @click="cancel"
          >
            {{ locale.t(saving || discarding ? "application.close.cancel-auto-exit" : "application.close.cancel") }}
          </button>
          <button
            v-if="pending.saveBeforeClose || pending.failure === 'history'"
            class="button button--danger"
            type="button"
            :disabled="closing || saving || discarding"
            @click="discard"
          >
            <LoaderCircle v-if="discarding" :size="17" aria-hidden="true" />
            <LogOut v-else :size="17" aria-hidden="true" />
            {{ locale.t(discarding ? 'application.close.discarding' : 'application.close.without-save') }}
          </button>
          <button
            class="button"
            :class="pending.saveBeforeClose ? 'button--primary' : 'button--danger'"
            type="button"
            :disabled="closing || saving || discarding"
            @click="confirm"
          >
            <LoaderCircle v-if="saving" :size="17" aria-hidden="true" />
            <LogOut v-else :size="17" aria-hidden="true" />
            <span>{{ locale.t(closing
              ? "application.close.closing"
              : saving ? "application.close.saving"
              : pending.saveBeforeClose ? "application.close.save-and-exit"
              : pending.failure === "history"
                ? "application.close.history-confirm"
              : pending.failure === "destroy"
                ? "application.close.retry"
                : "application.close.discard") }}</span>
          </button>
        </div>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.application-close-dialog .module-leave-actions { flex-wrap: wrap; }
</style>
