import { ref } from "vue";
import { defineStore } from "pinia";
import { normalizeNativePath } from "../services/native-path";

const RECENT_PROJECTS_STORAGE_KEY = "conquering-editor.recent-projects";
const RECENT_PROJECTS_STORAGE_VERSION = 1;
const MAX_RECENT_PROJECTS = 8;
const MAX_DATE_UNIX_MS = 8_640_000_000_000_000;

export interface RecentProject {
  rootPath: string;
  openedAtUnixMs: number;
}

export const useRecentProjectsStore = defineStore("recent-projects", () => {
  const projects = ref<RecentProject[]>(readRecentProjects());

  function recordProject(rootPath: string, openedAtUnixMs = Date.now()): void {
    const normalizedPath = normalizeRootPath(rootPath);
    if (!normalizedPath) return;
    const identity = projectIdentity(normalizedPath);
    projects.value = [
      { rootPath: normalizedPath, openedAtUnixMs },
      ...projects.value.filter((project) => projectIdentity(project.rootPath) !== identity)
    ].slice(0, MAX_RECENT_PROJECTS);
    persistRecentProjects(projects.value);
  }

  function removeProject(rootPath: string): void {
    const identity = projectIdentity(rootPath);
    const next = projects.value.filter((project) => projectIdentity(project.rootPath) !== identity);
    if (next.length === projects.value.length) return;
    projects.value = next;
    persistRecentProjects(next);
  }

  return {
    projects,
    recordProject,
    removeProject
  };
});

function readRecentProjects(): RecentProject[] {
  if (typeof localStorage === "undefined") return [];
  try {
    const raw = localStorage.getItem(RECENT_PROJECTS_STORAGE_KEY);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (
      !isRecord(parsed)
      || parsed.version !== RECENT_PROJECTS_STORAGE_VERSION
      || !Array.isArray(parsed.projects)
    ) {
      return [];
    }
    const projects: RecentProject[] = [];
    const identities = new Set<string>();
    for (const candidate of parsed.projects) {
      if (!isRecord(candidate) || typeof candidate.rootPath !== "string") continue;
      const rootPath = normalizeRootPath(candidate.rootPath);
      const openedAtUnixMs = candidate.openedAtUnixMs;
      if (
        !rootPath
        || typeof openedAtUnixMs !== "number"
        || !Number.isFinite(openedAtUnixMs)
        || openedAtUnixMs < 0
        || openedAtUnixMs > MAX_DATE_UNIX_MS
      ) {
        continue;
      }
      const identity = projectIdentity(rootPath);
      if (identities.has(identity)) continue;
      identities.add(identity);
      projects.push({ rootPath, openedAtUnixMs });
    }
    return projects
      .sort((left, right) => right.openedAtUnixMs - left.openedAtUnixMs)
      .slice(0, MAX_RECENT_PROJECTS);
  } catch {
    return [];
  }
}

function persistRecentProjects(projects: readonly RecentProject[]): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(
      RECENT_PROJECTS_STORAGE_KEY,
      JSON.stringify({
        version: RECENT_PROJECTS_STORAGE_VERSION,
        projects
      })
    );
  } catch {
    
  }
}

function normalizeRootPath(rootPath: string): string {
  return normalizeNativePath(rootPath);
}

function projectIdentity(rootPath: string): string {
  return normalizeRootPath(rootPath).replaceAll("/", "\\").toLocaleLowerCase("en-US");
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
