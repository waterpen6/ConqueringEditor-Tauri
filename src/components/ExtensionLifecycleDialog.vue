<script setup lang="ts">
import { RefreshCw, Unplug } from "@lucide/vue";
import { computed, ref } from "vue";
import { useDialogFocus } from "../composables/use-dialog-focus";
import { useExclusiveBodyDialog } from "../composables/use-exclusive-body-dialog";
import { extensionLifecycleCoordinator } from "../extension-lifecycle";
import { editorModuleRegistry } from "../modules";
import { useLocaleStore } from "../stores/locale";

const locale = useLocaleStore();
const dialogRef = ref<HTMLElement | null>(null);
const backdropRef = ref<HTMLElement | null>(null);
const cancelButtonRef = ref<HTMLButtonElement | null>(null);
const pending = computed(() => extensionLifecycleCoordinator.pending.value);
const applying = computed(() => extensionLifecycleCoordinator.applying.value);
const registryRevision = computed(() => editorModuleRegistry.revision.value);
const isUnregister = computed(() => pending.value?.kind.startsWith("unregister") ?? false);
const hasTasks = computed(() => (pending.value?.tasks.length ?? 0) > 0);
const primaryActionLabelKey = computed(() => {
  if (applying.value) {
    return hasTasks.value
      ? "extension.lifecycle.applying.tasks"
      : "extension.lifecycle.applying";
  }
  if (pending.value?.failure) return "extension.lifecycle.retry";
  if (isUnregister.value) {
    return hasTasks.value
      ? "extension.lifecycle.confirm.tasks.unregister"
      : "extension.lifecycle.confirm.unregister";
  }
  return hasTasks.value
    ? "extension.lifecycle.confirm.tasks.replace"
    : "extension.lifecycle.confirm.replace";
});
const targetLabel = computed(() => {
  const current = pending.value;
  if (!current) return "";
  return current.targetLabelKey
    ? locale.t(current.targetLabelKey, {}, current.targetLabel)
    : current.targetLabel;
});
const { trapFocus } = useDialogFocus(dialogRef, () => cancelButtonRef.value);

useExclusiveBodyDialog(backdropRef);

function moduleLabel(moduleId: string): string {
  void registryRevision.value;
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
  extensionLifecycleCoordinator.cancel();
}

function confirm(): void {
  extensionLifecycleCoordinator.confirm();
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="pending"
      ref="backdropRef"
      class="module-leave-backdrop extension-lifecycle-backdrop"
      @click.self="cancel"
    >
      <section
        ref="dialogRef"
        class="module-leave-dialog extension-lifecycle-dialog glass-modal"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="extension-lifecycle-title"
        aria-describedby="extension-lifecycle-description"
        :aria-busy="applying"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc.prevent.stop="cancel"
      >
        <Unplug v-if="isUnregister" :size="23" aria-hidden="true" />
        <RefreshCw v-else :size="23" aria-hidden="true" />
        <div class="module-leave-copy">
          <h2 id="extension-lifecycle-title">
            {{ locale.t(`extension.lifecycle.title.${pending.kind}`, {
              target: targetLabel
            }) }}
          </h2>
          <p id="extension-lifecycle-description">
            {{ locale.t(pending.failure
              ? "extension.lifecycle.description.retry"
              : isUnregister
                ? "extension.lifecycle.description.unregister"
                : "extension.lifecycle.description.replace", {
              target: targetLabel
            }) }}
          </p>
        </div>

        <ul v-if="pending.guards.length" class="module-leave-guard-list">
          <li v-for="guard in pending.guards" :key="`${guard.ownerId}:${guard.id}`">
            <span class="module-leave-context">
              {{ locale.t("extension.lifecycle.guard-module", {
                module: moduleLabel(guard.moduleId)
              }) }}
            </span>
            <strong>{{ guardLabel(guard.label, guard.labelKey) }}</strong>
            <span>{{ guardDescription(guard.description, guard.descriptionKey) }}</span>
            <small v-if="guard.error">{{ guard.error }}</small>
          </li>
        </ul>

        <ul v-if="pending.tasks.length" class="module-leave-guard-list">
          <li v-for="task in pending.tasks" :key="`${task.moduleId}:${task.sequence}`">
            <span class="module-leave-context">
              {{ locale.t("extension.lifecycle.task-module", {
                module: moduleLabel(task.moduleId)
              }) }}
            </span>
            <strong>{{ guardLabel(task.label, task.labelKey) }}</strong>
            <small>{{ task.id }}</small>
          </li>
        </ul>

        <p v-if="pending.failure === 'stale'" class="module-leave-error" role="alert">
          {{ locale.t("extension.lifecycle.stale") }}
        </p>
        <p v-else-if="pending.errors.length" class="module-leave-error" role="alert">
          {{ locale.t("extension.lifecycle.failed", { count: pending.errors.length }) }}
        </p>
        <ul v-if="pending.errors.length" class="module-mutation-errors">
          <li v-for="(error, index) in pending.errors" :key="`${index}:${error}`">
            {{ error }}
          </li>
        </ul>
        <p v-else-if="pending.changedSincePrompt" class="module-leave-error" role="status">
          {{ locale.t("extension.lifecycle.changed") }}
        </p>

        <div class="module-leave-actions">
          <button
            ref="cancelButtonRef"
            class="button button--quiet"
            type="button"
            :disabled="applying"
            @click="cancel"
          >
            {{ locale.t("extension.lifecycle.cancel") }}
          </button>
          <button
            class="button button--danger"
            type="button"
            :disabled="applying || pending.failure === 'stale'"
            @click="confirm"
          >
            <component
              :is="isUnregister ? Unplug : RefreshCw"
              :size="17"
              aria-hidden="true"
            />
            <span>{{ locale.t(primaryActionLabelKey) }}</span>
          </button>
        </div>
      </section>
    </div>
  </Teleport>
</template>
