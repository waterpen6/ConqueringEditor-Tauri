import { computed, ref, shallowRef } from "vue";
import { defineStore } from "pinia";
import { commandErrorMessage } from "../i18n/command-error";
import { selectLocalDirectory } from "../services/native-dialog";
import { normalizeNativePath } from "../services/native-path";
import { flushMapEdits } from "../features/maps/map-edit-queue";
import { inspectProjectRoot, isTauriRuntime, migrateProjectData, type ProjectDataMigrationResult } from "../services/tauri-client";
import { useSimulationStore } from "../simulation/store";
import {
  freezeWorkspaceLeaveGuardModuleSnapshots,
  workspaceLeaveGuardRegistry,
  type WorkspaceLeaveGuardEvaluation,
  type WorkspaceLeaveGuardModuleSnapshot
} from "../workspace-leave-guards";
import { useLocaleStore } from "./locale";
import { useRecentProjectsStore } from "./recent-projects";
import { useShellStore } from "./shell";
import { useWorkspaceStore } from "./workspace";

export type ProjectNavigationTarget =
  | Readonly<{ kind: "launcher" }>
  | Readonly<{ kind: "project"; rootPath: string }>;

export interface PendingProjectNavigation {
  readonly sequence: number;
  readonly target: ProjectNavigationTarget;
  readonly guards: readonly WorkspaceLeaveGuardModuleSnapshot[];
  readonly errors: readonly string[];
  readonly changedSincePrompt: boolean;
}

export const useProjectNavigationStore = defineStore("project-navigation", () => {
  const workspace = useWorkspaceStore();
  const shell = useShellStore();
  const locale = useLocaleStore();
  const recentProjects = useRecentProjectsStore();
  const simulation = useSimulationStore();
  const pending = shallowRef<PendingProjectNavigation | null>(null);
  const selectingProject = ref(false);
  const committing = ref(false);
  const migrationResult = shallowRef<ProjectDataMigrationResult | null>(null);
  let sequence = 0;

  const navigationBusy = computed(() =>
    selectingProject.value
    || committing.value
    || Boolean(pending.value)
    || Boolean(workspace.busyAction)
    || workspace.backgroundOperationActive
    || simulation.running
  );
  const canSwitchProject = computed(() => isTauriRuntime() && !navigationBusy.value);
  const canReturnToLauncher = computed(() => !navigationBusy.value);

  async function chooseProject(): Promise<boolean> {
    if (!canSwitchProject.value) return false;
    selectingProject.value = true;
    let targetRootPath = "";
    try {
      let selected: string | null;
      try {
        selected = await selectLocalDirectory(
          locale.t("core-shell.project-navigation.picker")
        );
      } catch {
        workspace.errorMessage = locale.t("core-shell.project-navigation.picker-failed");
        return false;
      }
      if (!selected) return false;
      try {
        targetRootPath = await inspectProjectRoot(selected);
      } catch (error) {
        workspace.errorMessage = locale.localizeMessage(commandErrorMessage(error));
        return false;
      }
    } finally {
      selectingProject.value = false;
    }

    if (sameProjectPath(targetRootPath, workspace.summary?.rootPath ?? "")) return true;
    return requestNavigation({ kind: "project", rootPath: targetRootPath });
  }

  function returnToLauncher(): Promise<boolean> {
    if (!canReturnToLauncher.value) return Promise.resolve(false);
    return requestNavigation({ kind: "launcher" });
  }

  function cancel(): void {
    if (committing.value) return;
    pending.value = null;
  }

  async function confirm(mode: "open" | "migrate" | "upgrade" = "open"): Promise<boolean> {
    const request = pending.value;
    if (!request || committing.value) return false;
    const sourceRoot = workspace.summary?.rootPath;
    committing.value = true;
    migrationResult.value = null;
    let completedMigration: ProjectDataMigrationResult | null = null;
    try {
      if (!await flushMapEdits(workspace)) throw new Error("地图修改未能保存，请处理保存错误后重试。");
      await workspace.flushPendingWrites();
      if (!await workspace.saveCheckpoint({ background: true, requireComplete: true, allowIncompleteHistory: true })) {
        throw new Error(workspace.checkpointError || "当前编辑尚未保存，请处理未完成的输入后重试。");
      }
      if (!sourceRoot || !sameProjectPath(sourceRoot, workspace.summary?.rootPath ?? "")) {
        throw new Error("当前工程已变化，请重新选择目标工程。");
      }
      if (mode !== "open" && request.target.kind === "project") {
        if (mode === "migrate" && !await workspace.syncPendingResources(true)) {
          throw new Error(workspace.resourceSyncError || "资源同步尚未完成，当前数据已保留，请重试。");
        }
        const project = workspace.summary;
        if (!project || !sameProjectPath(sourceRoot, project.rootPath)) throw new Error("迁移来源工程已变化。");
        workspace.busyAction = "migrate-project-data";
        try {
          completedMigration = (await migrateProjectData(project.revision, request.target.rootPath, mode)).value;
        } finally {
          workspace.busyAction = null;
        }
      }
    } catch (error) {
      pending.value = freezePending(request.target, workspaceLeaveGuardRegistry.listAllBlocking(),
        [locale.localizeMessage(commandErrorMessage(error))], false, request.sequence);
      return false;
    } finally {
      committing.value = false;
    }
    pending.value = null;
    if (mode === "upgrade" && completedMigration?.fileCount === 0) {
      migrationResult.value = completedMigration;
      return true;
    }
    const destination = mode === "upgrade" && completedMigration
      ? { kind: "project" as const, rootPath: completedMigration.targetRoot }
      : request.target;
    const completed = await commit(destination, mode === "migrate", mode === "upgrade" ? completedMigration?.resumeSessionId : undefined);
    if (completed) migrationResult.value = completedMigration;
    else if (completedMigration) workspace.errorMessage = `${workspace.errorMessage || "工程重新打开失败，原检查点已保留。"}${completedMigration.backupPath ? ` 原文件备份：${completedMigration.backupPath}` : ""}`;
    return completed;
  }

  async function requestNavigation(target: ProjectNavigationTarget): Promise<boolean> {
    if (
      pending.value
      || committing.value
      || workspace.busyAction
      || workspace.backgroundOperationActive
      || simulation.running
    ) return false;
    shell.closeTransientPanels();
    const attempt = ++sequence;
    if (target.kind === "project" && workspace.summary) {
      pending.value = freezePending(target, workspaceLeaveGuardRegistry.listAllBlocking(), [], false, attempt);
      return false;
    }
    if (workspace.summary) {
      committing.value = true;
      try {
        if (!await flushMapEdits(workspace)) return false;
        await workspace.flushPendingWrites();
        if (!await workspace.saveCheckpoint()) return false;
      } finally { committing.value = false; }
    }
    if (attempt !== sequence) return false;
    return commit(target);
  }

  async function commit(target: ProjectNavigationTarget, fresh = false, resumeSessionId?: string): Promise<boolean> {
    if (committing.value) return false;
    committing.value = true;
    try {
      if (target.kind === "launcher") {
        workspace.clearProjectSession();
        return true;
      }
      if (!await workspace.openProject(target.rootPath, fresh)) return false;
      const openedRootPath = workspace.summary?.rootPath ?? "";
      if (!sameProjectPath(openedRootPath, target.rootPath)) return false;
      if (resumeSessionId) {
        workspace.busyAction = "migrate-project-data";
        try {
          await workspace.refreshProjectSessions();
        } finally {
          workspace.busyAction = null;
        }
        if (!await workspace.restoreProjectSession(resumeSessionId, true)) {
          workspace.errorMessage = workspace.sessionError || "代码已升级，但原编辑会话尚未恢复；原检查点、修改和撤销历史已保留，请在历史会话中恢复后继续。";
          return false;
        }
      }
      shell.resetModuleNavigationHistory();
      recentProjects.recordProject(openedRootPath);
      return true;
    } finally {
      committing.value = false;
    }
  }

  return {
    pending,
    selectingProject,
    committing,
    migrationResult,
    dismissMigrationResult: () => { migrationResult.value = null; },
    navigationBusy,
    canSwitchProject,
    canReturnToLauncher,
    chooseProject,
    returnToLauncher,
    cancel,
    confirm
  };
});

function freezePending(
  target: ProjectNavigationTarget,
  guards: readonly WorkspaceLeaveGuardEvaluation[],
  errors: readonly string[],
  changedSincePrompt: boolean,
  sequence: number
): PendingProjectNavigation {
  return Object.freeze({
    sequence,
    target: Object.freeze({ ...target }),
    guards: freezeWorkspaceLeaveGuardModuleSnapshots(guards),
    errors: Object.freeze([...errors]),
    changedSincePrompt
  });
}

function sameProjectPath(left: string, right: string): boolean {
  const identity = (value: string) =>
    normalizeNativePath(value).replaceAll("/", "\\").toLocaleLowerCase("en-US");
  return Boolean(left.trim()) && identity(left) === identity(right);
}
