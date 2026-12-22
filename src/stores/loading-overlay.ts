import { defineStore } from "pinia";
import { computed, readonly, ref, shallowRef } from "vue";

export interface LoadingOverlayTask {
  readonly id: string;
  readonly titleKey: string;
  readonly titleFallback: string;
  readonly descriptionKey: string;
  readonly descriptionFallback: string;
  readonly startedAt: number;
  readonly onCancel?: () => boolean | void | Promise<boolean | void>;
}

export type LoadingOverlayTaskInput = Omit<LoadingOverlayTask, "id" | "startedAt">;

export const useLoadingOverlayStore = defineStore("loading-overlay", () => {
  const tasks = shallowRef<readonly LoadingOverlayTask[]>([]);
  const presentationActive = ref(false);
  const cancelPending = ref(false);
  let sequence = 0;

  const activeTask = computed(() => tasks.value.at(-1) ?? null);

  function begin(input: LoadingOverlayTaskInput): string {
    sequence = sequence >= Number.MAX_SAFE_INTEGER ? 1 : sequence + 1;
    const id = `loading-${sequence}`;
    tasks.value = [
      ...tasks.value,
      Object.freeze({
        ...input,
        id,
        startedAt: Date.now()
      })
    ];
    return id;
  }

  function end(id: string): boolean {
    const next = tasks.value.filter((task) => task.id !== id);
    if (next.length === tasks.value.length) return false;
    tasks.value = next;
    return true;
  }

  async function cancelActive(): Promise<boolean> {
    const task = activeTask.value;
    if (!task?.onCancel || cancelPending.value) return false;
    cancelPending.value = true;
    try {
      const result = await task.onCancel();
      if (result === false) return false;
      end(task.id);
      return true;
    } finally {
      cancelPending.value = false;
    }
  }

  function setPresentationActive(active: boolean): void {
    presentationActive.value = active;
  }

  return {
    activeTask,
    cancelPending: readonly(cancelPending),
    presentationActive: readonly(presentationActive),
    begin,
    cancelActive,
    end,
    setPresentationActive
  };
});
