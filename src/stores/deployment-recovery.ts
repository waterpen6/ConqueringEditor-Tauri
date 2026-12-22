import { computed, ref, shallowRef } from "vue";
import { defineStore } from "pinia";
import {
  isTauriRuntime,
  recoverDeployment as invokeRecoverDeployment,
  scanDeploymentRecovery as invokeScanDeploymentRecovery
} from "../services/tauri-client";
import type {
  DeploymentRecoveryItem,
  DeploymentRecoveryOverview,
  DeploymentRecoveryReceipt,
  DeploymentRecoveryResult
} from "../types/contracts";

const emptyOverview = (): DeploymentRecoveryOverview => ({
  rootPath: "",
  entries: [],
  requiresAttention: false
});

export const useDeploymentRecoveryStore = defineStore("deployment-recovery", () => {
  const overview = shallowRef<DeploymentRecoveryOverview>(emptyOverview());
  const scanning = ref(false);
  const recoveringTransactionKey = ref<string | null>(null);
  const errorMessage = ref("");
  const errorMessageKey = ref("");
  const lastReceipt = shallowRef<DeploymentRecoveryReceipt | null>(null);
  let requestGeneration = 0;

  const attentionEntries = computed(() =>
    overview.value.entries.filter((entry) => entry.requiresAttention)
  );

  function publishOverview(
    next: DeploymentRecoveryOverview,
    options: Readonly<{ preserveReceipt?: boolean }> = {}
  ): void {
    requestGeneration += 1;
    overview.value = cloneOverview(next);
    errorMessage.value = "";
    errorMessageKey.value = "";
    if (!options.preserveReceipt) lastReceipt.value = null;
  }

  function invalidatePending(): void {
    requestGeneration += 1;
    scanning.value = false;
    recoveringTransactionKey.value = null;
  }

  function clear(): void {
    requestGeneration += 1;
    overview.value = emptyOverview();
    scanning.value = false;
    recoveringTransactionKey.value = null;
    errorMessage.value = "";
    errorMessageKey.value = "";
    lastReceipt.value = null;
  }

  async function scan(
    rootPath: string,
    revision: number
  ): Promise<DeploymentRecoveryOverview | null> {
    const normalizedRoot = rootPath.trim();
    if (!normalizedRoot || scanning.value || recoveringTransactionKey.value) return null;
    if (!isTauriRuntime()) {
      errorMessage.value = "浏览器预览不能扫描 WC2 部署事务。";
      errorMessageKey.value = "core-shell.deployment-recovery.preview-unavailable";
      return null;
    }

    const generation = ++requestGeneration;
    scanning.value = true;
    errorMessage.value = "";
    errorMessageKey.value = "";
    try {
      const result = await invokeScanDeploymentRecovery(normalizedRoot, revision);
      if (generation !== requestGeneration || result.revision !== revision) return null;
      const next = cloneOverview(result.value);
      overview.value = next;
      return next;
    } catch (error) {
      if (generation === requestGeneration) {
        errorMessage.value = errorText(error);
        errorMessageKey.value = "";
      }
      return null;
    } finally {
      if (generation === requestGeneration) scanning.value = false;
    }
  }

  async function recover(
    rootPath: string,
    revision: number,
    item: DeploymentRecoveryItem
  ): Promise<DeploymentRecoveryResult | null> {
    const normalizedRoot = rootPath.trim();
    if (
      !normalizedRoot ||
      scanning.value ||
      recoveringTransactionKey.value ||
      !item.recoverable ||
      !item.manifestSha256
    ) {
      return null;
    }
    if (!isTauriRuntime()) {
      errorMessage.value = "浏览器预览不能恢复 WC2 部署事务。";
      errorMessageKey.value = "core-shell.deployment-recovery.preview-unavailable";
      return null;
    }

    const generation = ++requestGeneration;
    const transactionKey = recoveryItemKey(item);
    recoveringTransactionKey.value = transactionKey;
    errorMessage.value = "";
    errorMessageKey.value = "";
    lastReceipt.value = null;
    try {
      const result = await invokeRecoverDeployment(revision, {
        rootPath: normalizedRoot,
        transactionOperationId: item.operationId,
        transactionKind: item.transactionKind,
        targetScope: item.targetScope,
        manifestSha256: item.manifestSha256,
        confirmRecovery: true
      });
      if (generation !== requestGeneration) return null;
      overview.value = cloneOverview(result.value.overview);
      lastReceipt.value = { ...result.value.receipt };
      if (result.value.reloadError) {
        errorMessage.value = `${result.value.reloadError.code}: ${result.value.reloadError.message}`;
        errorMessageKey.value = "";
      }
      return result.value;
    } catch (error) {
      if (generation === requestGeneration) {
        errorMessage.value = errorText(error);
        errorMessageKey.value = "";
      }
      return null;
    } finally {
      if (generation === requestGeneration) recoveringTransactionKey.value = null;
    }
  }

  return {
    attentionEntries,
    clear,
    errorMessage,
    errorMessageKey,
    invalidatePending,
    lastReceipt,
    overview,
    publishOverview,
    recover,
    recoveringTransactionKey,
    scan,
    scanning
  };
});

function cloneOverview(source: DeploymentRecoveryOverview): DeploymentRecoveryOverview {
  return {
    ...source,
    entries: source.entries.map((entry) => ({ ...entry }))
  };
}

export function recoveryItemKey(item: DeploymentRecoveryItem): string {
  return `${item.transactionKind}:${item.targetScope}:${item.operationId}`;
}

function errorText(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (
    typeof error === "object" &&
    error !== null &&
    "message" in error &&
    typeof error.message === "string"
  ) {
    return error.message;
  }
  return String(error);
}
