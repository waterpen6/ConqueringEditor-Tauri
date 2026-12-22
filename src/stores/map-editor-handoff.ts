import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { computed, ref, watch } from "vue";
import { defineStore } from "pinia";
import { commandErrorText } from "../i18n/command-error";
import {
  isTauriRuntime,
  listPendingMapEditorHandoffs,
  rejectMapEditorHandoff,
  takeMapEditorHandoffIngressErrors
} from "../services/tauri-client";
import type {
  MapEditorHandoffIngressErrorV1,
  PendingMapEditorHandoffV1
} from "../types/contracts";
import { useWorkspaceStore } from "./workspace";

const PENDING_EVENT = "map-editor-handoff-pending";
const ERROR_EVENT = "map-editor-handoff-error";

export const useMapEditorHandoffStore = defineStore("map-editor-handoff", () => {
  const workspace = useWorkspaceStore();
  const pending = ref<PendingMapEditorHandoffV1[]>([]);
  const deferredRequestIds = ref(new Set<string>());
  const processingRequestId = ref<string | null>(null);
  const processingAction = ref<"accept" | "reject" | null>(null);
  const ingressError = ref("");
  const initialized = ref(false);
  let unlistenPending: UnlistenFn | null = null;
  let unlistenError: UnlistenFn | null = null;

  const currentHandoff = computed(() =>
    pending.value.find((entry) => !deferredRequestIds.value.has(entry.requestId)) ?? null
  );

  watch(
    () => workspace.ready,
    (ready, wasReady) => {
      if (ready && !wasReady) deferredRequestIds.value.clear();
    }
  );
  watch(
    () => workspace.backgroundOperationActive,
    (active, wasActive) => {
      if (!active && wasActive) deferredRequestIds.value.clear();
    }
  );

  async function initialize(): Promise<void> {
    if (initialized.value || !isTauriRuntime()) return;
    initialized.value = true;
    try {
      unlistenPending = await listen<PendingMapEditorHandoffV1>(
        PENDING_EVENT,
        ({ payload }) => upsert(payload)
      );
      unlistenError = await listen<MapEditorHandoffIngressErrorV1>(
        ERROR_EVENT,
        ({ payload }) => {
          ingressError.value = payload.message;
        }
      );
      await refresh();
      const bufferedErrors = await takeMapEditorHandoffIngressErrors();
      if (bufferedErrors.length) ingressError.value = bufferedErrors.at(-1)?.message ?? "";
    } catch (error) {
      ingressError.value = commandErrorText(error);
      dispose();
    }
  }

  async function refresh(): Promise<void> {
    if (!isTauriRuntime()) return;
    try {
      pending.value = sortPending(await listPendingMapEditorHandoffs());
    } catch (error) {
      ingressError.value = commandErrorText(error);
    }
  }

  async function accept(requestId: string): Promise<boolean> {
    if (processingRequestId.value || !workspace.ready) return false;
    processingRequestId.value = requestId;
    processingAction.value = "accept";
    ingressError.value = "";
    try {
      const accepted = await workspace.acceptMapEditorHandoff(requestId);
      if (accepted) remove(requestId);
      else await refresh();
      return accepted;
    } finally {
      processingRequestId.value = null;
      processingAction.value = null;
    }
  }

  async function reject(requestId: string): Promise<void> {
    if (processingRequestId.value) return;
    processingRequestId.value = requestId;
    processingAction.value = "reject";
    ingressError.value = "";
    try {
      if (await rejectMapEditorHandoff(requestId)) remove(requestId);
      else await refresh();
    } catch (error) {
      ingressError.value = commandErrorText(error);
    } finally {
      processingRequestId.value = null;
      processingAction.value = null;
    }
  }

  function defer(requestId: string): void {
    deferredRequestIds.value.add(requestId);
  }

  function clearIngressError(): void {
    ingressError.value = "";
  }

  function upsert(entry: PendingMapEditorHandoffV1): void {
    const entries = pending.value.filter((candidate) => candidate.requestId !== entry.requestId);
    pending.value = sortPending([...entries, entry]);
    deferredRequestIds.value.delete(entry.requestId);
    ingressError.value = "";
  }

  function remove(requestId: string): void {
    pending.value = pending.value.filter((entry) => entry.requestId !== requestId);
    deferredRequestIds.value.delete(requestId);
  }

  function dispose(): void {
    unlistenPending?.();
    unlistenError?.();
    unlistenPending = null;
    unlistenError = null;
    initialized.value = false;
  }

  return {
    accept,
    clearIngressError,
    currentHandoff,
    defer,
    dispose,
    ingressError,
    initialize,
    pending,
    processingAction,
    processingRequestId,
    refresh,
    reject
  };
});

function sortPending(entries: PendingMapEditorHandoffV1[]): PendingMapEditorHandoffV1[] {
  return entries.slice().sort((left, right) => left.receivedAt.localeCompare(right.receivedAt));
}
