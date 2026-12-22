<script setup lang="ts">
import { FilePenLine, X } from "@lucide/vue";
import { computed, nextTick, ref, watch } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { useEventLocalization } from "../../composables/use-event-localization";

const props = defineProps<{
  open: boolean;
  currentName: string;
  eventId: string;
  eventIds: readonly string[];
}>();
const emit = defineEmits<{
  close: [];
  save: [name: string, eventId: string];
}>();

const { t } = useEventLocalization();
const dialog = ref<HTMLDialogElement | null>(null);
const input = ref<HTMLInputElement | null>(null);
const draft = ref("");
const idDraft = ref("");
const idError = computed(() => {
  const id = idDraft.value.trim();
  if (!id) return "事件 ID 不能为空。";
  if (new TextEncoder().encode(id).length >= 64 || /\p{Cc}/u.test(id)) {
    return "事件 ID 必须少于 64 字节且不能包含控制字符。";
  }
  if (id !== props.eventId && props.eventIds.includes(id)) return `事件 ID ${id} 已存在。`;
  return "";
});
const { trapFocus } = useDialogFocus(dialog, () => input.value);

watch(
  () => props.open,
  (open) => {
    if (!open) {
      dialog.value?.close();
      return;
    }
    draft.value = props.currentName;
    idDraft.value = props.eventId;
    void nextTick(() => {
      dialog.value?.showModal();
      input.value?.select();
    });
  },
  { immediate: true }
);

function submit(): void {
  const name = draft.value.trim();
  const eventId = idDraft.value.trim();
  if (name && !idError.value) emit("save", name, eventId);
}
</script>

<template>
  <dialog
    ref="dialog"
    class="event-rename-dialog glass-modal"
    @cancel.prevent="emit('close')"
    @close="open && emit('close')"
    @keydown="trapFocus"
  >
    <form method="dialog" @submit.prevent="submit">
      <header>
        <FilePenLine :size="20" aria-hidden="true" />
        <div>
          <h2>{{ t("workspace.event-rename-title", {}, "重命名事件") }}</h2>
          <p>{{ t("workspace.event-rename-description", {}, "修改名称或内部 ID；编辑器会同步更新事件间引用。") }}</p>
        </div>
        <button class="icon-button" type="button" :aria-label="t('common.close', {}, '关闭')" :title="t('common.close', {}, '关闭')" @click="emit('close')">
          <X :size="18" aria-hidden="true" />
        </button>
      </header>
      <label>
        <span>{{ t("workspace.event-rename-field", {}, "事件名称") }}</span>
        <input ref="input" v-model="draft" maxlength="120" autocomplete="off" required />
      </label>
      <label>
        <span>事件 ID</span>
        <input v-model="idDraft" maxlength="63" autocomplete="off" required aria-describedby="event-rename-id-error" />
      </label>
      <p v-if="idError" id="event-rename-id-error" class="event-rename-error" role="alert">{{ idError }}</p>
      <footer>
        <button class="button button--quiet" type="button" @click="emit('close')">{{ t("common.cancel", {}, "取消") }}</button>
        <button class="button button--primary" type="submit" :disabled="!draft.trim() || Boolean(idError)">{{ t("workspace.event-rename-action", {}, "保存") }}</button>
      </footer>
    </form>
  </dialog>
</template>

<style scoped>
.event-rename-error { margin: -4px 0 0; color: var(--danger); font-size: 0.82rem; }
</style>
