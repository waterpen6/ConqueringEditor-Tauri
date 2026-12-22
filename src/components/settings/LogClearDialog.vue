<script setup lang="ts">
import { Trash2, TriangleAlert } from "@lucide/vue";
import { ref } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { useExclusiveBodyDialog } from "../../composables/use-exclusive-body-dialog";
import { useLocaleStore } from "../../stores/locale";

defineProps<{ busy: boolean; error: string }>();
const emit = defineEmits<{ cancel: []; confirm: [] }>();
const locale = useLocaleStore();
const backdropRef = ref<HTMLElement | null>(null);
const dialogRef = ref<HTMLElement | null>(null);
const cancelButtonRef = ref<HTMLButtonElement | null>(null);
const { trapFocus } = useDialogFocus(dialogRef, () => cancelButtonRef.value);

useExclusiveBodyDialog(backdropRef);
</script>

<template>
  <Teleport to="body">
    <div
      ref="backdropRef"
      class="module-leave-backdrop"
      @click.self="!busy && emit('cancel')"
    >
      <section
        ref="dialogRef"
        class="module-leave-dialog log-clear-dialog glass-modal"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="log-clear-title"
        aria-describedby="log-clear-description"
        :aria-busy="busy"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc.prevent.stop="!busy && emit('cancel')"
      >
        <TriangleAlert :size="23" aria-hidden="true" />
        <div class="module-leave-copy">
          <h2 id="log-clear-title">{{ locale.t("settings.logs.clear-title", {}, "清理全部应用日志") }}</h2>
          <p id="log-clear-description">
            {{ locale.t("settings.logs.clear-description", {}, "当前轮转目录中的日志将被删除，并立即创建新的空日志文件。此操作不能撤销。") }}
          </p>
        </div>
        <p v-if="error" class="module-leave-error" role="alert">{{ error }}</p>
        <div class="module-leave-actions">
          <button
            ref="cancelButtonRef"
            class="button button--quiet"
            type="button"
            :disabled="busy"
            @click="emit('cancel')"
          >
            {{ locale.t("settings.logs.cancel", {}, "取消") }}
          </button>
          <button
            class="button button--danger"
            type="button"
            :disabled="busy"
            @click="emit('confirm')"
          >
            <Trash2 :size="17" aria-hidden="true" />
            <span>{{ busy
              ? locale.t("settings.logs.clearing", {}, "正在清理…")
              : locale.t("settings.logs.clear-confirm", {}, "确认清理") }}</span>
          </button>
        </div>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.log-clear-dialog {
  width: min(560px, calc(100vw - 32px));
}
</style>
