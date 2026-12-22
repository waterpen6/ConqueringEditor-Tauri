import { Gauge } from "@lucide/vue";
import {
  SHELL_CONTRIBUTION_API_VERSION,
  type ShellContribution
} from "../shell-contributions";
import { usePerformanceTelemetryStore } from "../stores/performance-telemetry";

export const performanceShellContributions = Object.freeze([
  {
    apiVersion: SHELL_CONTRIBUTION_API_VERSION,
    id: "performance.service",
    kind: "background-service",
    label: "性能监测后台服务",
    labelKey: "performance.service.label",
    order: 15,
    component: () =>
      import("../components/performance/PerformanceTelemetryController.vue").then(
        (loaded) => loaded.default
      )
  },
  {
    apiVersion: SHELL_CONTRIBUTION_API_VERSION,
    id: "performance.status",
    kind: "status-item",
    label: "系统资源与帧耗时状态",
    labelKey: "performance.status.label",
    order: 17,
    placement: "trailing",
    component: () =>
      import("../components/performance/PerformanceStatusItem.vue").then(
        (loaded) => loaded.default
      )
  },
  {
    apiVersion: SHELL_CONTRIBUTION_API_VERSION,
    id: "performance.settings",
    kind: "settings-panel",
    label: "性能诊断",
    labelKey: "performance.settings.label",
    description: "系统资源、帧耗时与自动材质降级",
    descriptionKey: "performance.settings.description",
    order: 70,
    icon: Gauge,
    component: () =>
      import("../components/performance/PerformanceDiagnosticsPanel.vue").then(
        (loaded) => loaded.default
      ),
    componentProps: { idPrefix: "performance-settings" }
  },
  {
    apiVersion: SHELL_CONTRIBUTION_API_VERSION,
    id: "performance.overlay",
    kind: "global-overlay",
    label: "性能诊断",
    labelKey: "performance.overlay.title",
    order: 18,
    component: () =>
      import("../components/performance/PerformanceOverlay.vue").then(
        (loaded) => loaded.default
      ),
    isVisible: () => usePerformanceTelemetryStore().overlayOpen
  }
] as const satisfies readonly ShellContribution[]);
