<script setup lang="ts">
import { FilePenLine, RotateCcw, X } from "@lucide/vue";
import { nextTick, ref, watch } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";

const props = defineProps<{
  open: boolean;
  currentName: string;
  xmlFileName: string;
  title?: string;
  description?: string;
  fieldLabel?: string;
  sourceLabel?: string;
  saveLabel?: string;
  persist: (name: string) => void | Promise<void>;
}>();
const emit = defineEmits<{
  close: [];
  save: [name: string];
}>();

const dialog = ref<HTMLDialogElement | null>(null);
const input = ref<HTMLInputElement | null>(null);
const draft = ref("");
const baseline = ref("");
useWorkspaceLeaveGuard({
  id: `interface.display-name-${crypto.randomUUID()}`, moduleId: "interface", label: "显示名称",
  description: "显示名称尚未保存。", isBlocking: () => props.open && draft.value.trim() !== baseline.value,
  save: submit, discard: () => { draft.value = baseline.value; }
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
    baseline.value = props.currentName.trim();
    void nextTick(() => {
      dialog.value?.showModal();
      input.value?.select();
    });
  },
  { immediate: true }
);

async function submit(): Promise<void> {
  const value = draft.value.trim();
  if (value === baseline.value) return;
  await props.persist(value);
  baseline.value = value;
}

async function close(): Promise<void> {
  await submit();
  emit("close");
}
</script>

<template>
  <dialog
    ref="dialog"
    class="scenario-rename-dialog glass-modal"
    @cancel.prevent="close"
    @close="open && emit('close')"
    @keydown="trapFocus"
  >
    <form method="dialog" @submit.prevent="submit">
      <header>
        <FilePenLine :size="20" aria-hidden="true" />
        <div>
          <h2>{{ title || '重命名展示名称' }}</h2>
          <p>{{ description || '仅改变编辑器中的显示，不修改原文件或游戏内容。' }}</p>
        </div>
        <button class="icon-button" type="button" aria-label="关闭" title="关闭" @click="close">
          <X :size="18" aria-hidden="true" />
        </button>
      </header>
      <label>
        <span>{{ fieldLabel || '展示名称' }}</span>
        <input ref="input" v-model="draft" maxlength="120" autocomplete="off" />
      </label>
      <p class="scenario-rename-xml"><span>{{ sourceLabel || '原文件' }}</span><code>{{ xmlFileName }}</code></p>
      <footer>
        <button class="button button--quiet" type="button" @click="draft = ''">
          <RotateCcw :size="16" aria-hidden="true" />恢复默认名称
        </button>
      </footer>
    </form>
  </dialog>
</template>
