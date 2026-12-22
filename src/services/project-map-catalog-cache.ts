import type { ImportPreview, ProjectMapCatalog, ProjectSummary } from "../types/contracts";

export function pendingImportedProjectMaps(artifacts: readonly ImportPreview[], rootPath: string) {
  const normalize = (path: string) => path.replaceAll("\\", "/").replace(/\/+$/u, "").toLocaleLowerCase();
  const root = normalize(rootPath);
  return artifacts.filter((artifact) => {
    const path = normalize(artifact.artifactPath);
    return path !== root && path !== `${root}/app/src/main/assets`;
  }).flatMap((artifact) => artifact.maps.map((map) => ({ ...map, importId: artifact.importId })));
}

export function createProjectMapCatalogCache() {
  
  
  const entries = new WeakMap<ProjectSummary, {
    value?: ProjectMapCatalog;
    pending?: Promise<ProjectMapCatalog>;
  }>();

  return {
    publish(summary: ProjectSummary, value: ProjectMapCatalog): void {
      entries.set(summary, { value });
    },
    peek(summary: ProjectSummary | null): ProjectMapCatalog | null {
      return summary ? entries.get(summary)?.value ?? null : null;
    },
    async load(summary: ProjectSummary, loader: () => Promise<ProjectMapCatalog>, force = false): Promise<ProjectMapCatalog> {
      const entry = (force ? undefined : entries.get(summary)) ?? {};
      if (entry.pending) return entry.pending;
      if (!force && entry.value) return entry.value;
      entries.set(summary, entry);
      entry.pending = loader();
      try {
        const value = await entry.pending;
        entry.value = value;
        return value;
      } finally {
        entry.pending = undefined;
      }
    }
  };
}

export const projectMapCatalogCache = createProjectMapCatalogCache();
