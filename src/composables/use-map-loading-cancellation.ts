import { watch } from "vue";
import { useLocaleStore } from "../stores/locale";
import { useProjectNavigationStore } from "../stores/project-navigation";
import { useShellStore } from "../stores/shell";
import { useWorkspaceStore } from "../stores/workspace";

const NAVIGATION_READY_TIMEOUT_MS = 12_000;

export function useMapLoadingCancellation() {
  const locale = useLocaleStore();
  const projectNavigation = useProjectNavigationStore();
  const shell = useShellStore();
  const workspace = useWorkspaceStore();

  async function cancelMapLoadingToParent(): Promise<boolean> {
    if (
      workspace.backgroundOperationActive
      && workspace.backgroundOperation?.cancelable
    ) {
      await workspace.cancelBackgroundOperation();
    }

    if (shell.returnToPreviousModule()) return true;
    if (!await waitForProjectNavigationReady(workspace)) {
      workspace.errorMessage = locale.t("loading.cancel-return-timeout");
      return false;
    }
    return projectNavigation.returnToLauncher();
  }

  return { cancelMapLoadingToParent };
}

async function waitForProjectNavigationReady(
  workspace: ReturnType<typeof useWorkspaceStore>
): Promise<boolean> {
  const ready = () => !workspace.busyAction && !workspace.backgroundOperationActive;
  if (ready()) return true;

  return new Promise<boolean>((resolve) => {
    let settled = false;
    let timeout = 0;
    let stop = (): void => {};
    const finish = (result: boolean): void => {
      if (settled) return;
      settled = true;
      window.clearTimeout(timeout);
      stop();
      resolve(result);
    };
    timeout = window.setTimeout(() => finish(false), NAVIGATION_READY_TIMEOUT_MS);
    stop = watch(
      [() => workspace.busyAction, () => workspace.backgroundOperationActive],
      () => {
        if (ready()) finish(true);
      },
      { flush: "sync" }
    );
    if (ready()) finish(true);
  });
}
