<script setup lang="ts">
import { CircleHelp, X } from "@lucide/vue";
import { computed, ref } from "vue";
import { editorKeybindingRegistry } from "../commands";
import { useDialogFocus } from "../composables/use-dialog-focus";
import { useInputBindingLabel } from "../composables/use-input-binding-label";
import { useLocaleStore } from "../stores/locale";
import { useShellStore } from "../stores/shell";

const locale = useLocaleStore();
const shell = useShellStore();
const dialog = ref<HTMLElement | null>(null);
const closeButton = ref<HTMLButtonElement | null>(null);
const bindingLabel = useInputBindingLabel();
const { trapFocus } = useDialogFocus(dialog, () => closeButton.value);

const HELP_SHORTCUTS = [
  ["global.palette", "core-shell.help.shortcut.palette"],
  ["global.search", "core-shell.help.shortcut.search"],
  ["global.save", "core-shell.help.shortcut.save"],
  ["appearance.font-increase", "core-shell.help.shortcut.font-increase"],
  ["appearance.font-decrease", "core-shell.help.shortcut.font-decrease"],
  ["appearance.font-reset", "core-shell.help.shortcut.font-reset"]
] as const;

const shortcutRows = computed(() => {
  void editorKeybindingRegistry.revision.value;
  return HELP_SHORTCUTS.map(([commandId, labelKey]) => ({
    commandId,
    label: locale.t(labelKey),
    binding: editorKeybindingRegistry.get(commandId)?.effectiveBindings[0]
  }));
});

function close(): void {
  shell.closeHelp();
}
</script>

<template>
  <div class="modal-backdrop help-dialog-backdrop" role="presentation" @mousedown.self="close">
    <section
      ref="dialog"
      class="help-dialog glass-modal"
      role="dialog"
      aria-modal="true"
      aria-labelledby="help-dialog-title"
      tabindex="-1"
      @keydown="trapFocus"
      @keydown.esc.stop.prevent="close"
    >
      <header class="help-dialog__header">
        <div class="help-dialog__title">
          <CircleHelp :size="22" aria-hidden="true" />
          <div>
            <p class="eyebrow">{{ locale.t("core-shell.help.eyebrow") }}</p>
            <h2 id="help-dialog-title">{{ locale.t("core-shell.help.title") }}</h2>
          </div>
        </div>
        <button
          ref="closeButton"
          class="icon-button"
          type="button"
          :aria-label="locale.t('core-shell.help.close')"
          :title="locale.t('core-shell.help.close')"
          @click="close"
        >
          <X :size="18" aria-hidden="true" />
        </button>
      </header>

      <div class="help-dialog__body">
        <div class="help-dialog__sections">
          <section class="help-dialog__section help-dialog__section--shortcuts">
            <div class="help-dialog__section-heading">
              <h3>{{ locale.t("core-shell.help.shortcuts-title") }}</h3>
              <span>{{ locale.t("core-shell.help.shortcuts-live") }}</span>
            </div>
            <dl class="help-dialog__shortcuts">
              <template v-for="row in shortcutRows" :key="row.commandId">
                <dt>{{ row.label }}</dt>
                <dd>{{ row.binding ? bindingLabel(row.binding) : "-" }}</dd>
              </template>
            </dl>
          </section>
        </div>
      </div>

      <footer class="help-dialog__footer">
        <div class="help-dialog__actions">
          <button class="button button--quiet" type="button" @click="close">
            {{ locale.t("core-shell.help.close") }}
          </button>
        </div>
      </footer>
    </section>
  </div>
</template>
