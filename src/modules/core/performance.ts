import { Activity } from "@lucide/vue";
import { performanceLocaleMessages } from "../../i18n/bundles/performance";
import { performanceShellContributions } from "../../performance";
import { usePerformanceTelemetryStore } from "../../stores/performance-telemetry";
import {
  EDITOR_MODULE_API_VERSION,
  type EditorModuleContribution
} from "../contracts";

export const performanceModule: EditorModuleContribution = {
  apiVersion: EDITOR_MODULE_API_VERSION,
  id: "performance",
  label: "性能诊断",
  labelKey: "performance.module.label",
  description: "帧压力保护与可审计性能采样",
  descriptionKey: "performance.module.description",
  order: -80,
  icon: Activity,
  navigation: false,
  commands: [
    {
      id: "performance.toggle-overlay",
      label: "打开性能诊断",
      labelKey: "performance.command.toggle-overlay",
      keywords: ["性能", "帧率", "P95", "FPS", "performance"],
      icon: Activity,
      isEnabled: (runtime) => !(runtime.mapResourceDialogMode
        && (runtime.workspaceBusy || runtime.backgroundOperationActive)),
      run: (runtime) => {
        if (
          runtime.mapResourceDialogMode
          && (runtime.workspaceBusy || runtime.backgroundOperationActive)
        ) return;
        runtime.closeCommandPalette();
        runtime.closeGlobalSearch();
        runtime.closeMapResourceDialog();
        usePerformanceTelemetryStore().toggleOverlay();
      }
    }
  ],
  localeMessages: performanceLocaleMessages,
  shellContributions: performanceShellContributions,
  capabilities: ["performance.telemetry.v1"],
  requires: ["shell.contributions.v1"]
};
