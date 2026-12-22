import { computed, ref } from "vue";
import { shouldBlockWorkspaceInteraction } from "../../services/loading-policy";
import type { MapToolContext, MapToolController } from "../contracts";

export function createSelectToolController({
  workspace,
  translate
}: MapToolContext): MapToolController {
  const t = translate ?? ((key, _params, fallback) => fallback ?? key);
  const available = computed(() => true);
  const disabled = computed(() => shouldBlockWorkspaceInteraction(workspace.busyAction));
  const disabledReason = computed(() =>
    disabled.value
      ? t(
          "map.tool.select.disabled.busy",
          {},
          "当前操作完成后才能切换地图工具"
        )
      : t("map.tool.select.disabled.ready", {}, "点选地块")
  );
  const interactionMode = computed(() => "navigate" as const);
  const interactionDisabled = computed(() => false);
  const brushSize = ref<1>(1);

  return {
    available,
    disabled,
    disabledReason,
    interactionMode,
    interactionDisabled,
    brushSize,
    activate: () => !disabled.value,
    deactivate: () => {},
    onAreaActivate: () => {},
    onRasterStroke: () => {},
    dispose: () => {}
  };
}
