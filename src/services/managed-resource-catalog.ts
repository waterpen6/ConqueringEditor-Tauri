import { runWorkspaceCommand } from "./tauri-client";
import { appLogger } from "./app-logger";
import type { ManagedProjectResourceDescriptor } from "../types/contracts";

export async function recoverManagedResourceCatalog(
  rootPath: string,
  missingImportIds: readonly string[]
): Promise<ManagedProjectResourceDescriptor[]> {
  
  const result = await runWorkspaceCommand<string, ManagedProjectResourceDescriptor[]>(
    "get_managed_resource_catalog", undefined, rootPath
  );
  const available = new Set(result.value.map(resource => resource.importId));
  const unavailable = missingImportIds.filter(id => !available.has(id));
  if (unavailable.length) {
    throw new Error(`以下资源的工作副本登记无法恢复：${unavailable.join("、")}。现有内容已保留。`);
  }
  appLogger.audit("workspace.resources", "已读取当前工作副本资源目录", { resourceCount: result.value.length });
  return result.value;
}
