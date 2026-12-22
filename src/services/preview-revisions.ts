import { shallowReactive, shallowRef } from "vue";
import type { ChangeSet, ManagedProjectResourceDescriptor } from "../types/contracts";

const session = shallowRef(0);
const latestRevision = shallowRef(0);
const versions = shallowReactive(new Map<string, number>());
const resourcesByImport = new Map<string, string>();

export function resetPreviewSession(resources: readonly ManagedProjectResourceDescriptor[] = [], revision = 0): void {
  versions.clear();
  resourcesByImport.clear();
  for (const resource of resources) {
    resourcesByImport.set(resource.importId, resource.resourceId);
    versions.set(resource.resourceId, 0);
  }
  session.value += 1;
  latestRevision.value = revision;
}

export function currentPreviewRevision(fallback: number | undefined): number | undefined {
  return fallback === undefined ? undefined : Math.max(fallback, latestRevision.value);
}

export function observePreviewRevision(revision: number): void {
  latestRevision.value = Math.max(latestRevision.value, revision);
}

export function previewSessionIdentity(): number {
  return session.value;
}

export function resourcePreviewVersion(resourceId: string, revision: number): string {
  return `${session.value}:${versions.get(resourceId) ?? revision}`;
}

export function invalidateChangedPreviews(change: ChangeSet): void {
  for (const resource of change.managedResources ?? []) {
    if (!resourcesByImport.has(resource.importId)) versions.set(resource.resourceId, change.revision);
    resourcesByImport.set(resource.importId, resource.resourceId);
  }
  
  for (const [name, updates] of Object.entries(change)) {
    if (!name.endsWith("Updates") || !Array.isArray(updates)) continue;
    for (const update of updates) {
      if (!update || typeof update !== "object" || !("importId" in update)) continue;
      const resourceId = resourcesByImport.get(String(update.importId));
      if (resourceId) versions.set(resourceId, change.revision);
    }
  }
  latestRevision.value = change.revision;
}

export function stablePreviewJson(value: unknown): string {
  if (value === null || typeof value !== "object") return JSON.stringify(value) ?? "undefined";
  if (Array.isArray(value)) return `[${value.map(stablePreviewJson).join(",")}]`;
  const record = value as Record<string, unknown>;
  return `{${Object.keys(record).sort().map((key) => `${JSON.stringify(key)}:${stablePreviewJson(record[key])}`).join(",")}}`;
}
