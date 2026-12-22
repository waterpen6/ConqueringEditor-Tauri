import { computed, ref, type DeepReadonly, type Ref } from "vue";
import type { LocalizableMessage } from "../../i18n/contracts";
import type { MapToolContext, MapToolController } from "../contracts";

export interface MapRulesToolController extends MapToolController {
  readonly wrapX: DeepReadonly<Ref<boolean | null>>;
  readonly supported: DeepReadonly<Ref<boolean>>;
  readonly busy: DeepReadonly<Ref<boolean>>;
  readonly feedback: DeepReadonly<Ref<string>>;
  readonly error: DeepReadonly<Ref<string>>;
  readonly stateLabel: DeepReadonly<Ref<string>>;
  setWrapX(value: boolean): Promise<boolean>;
}

export function createMapRulesToolController({
  workspace,
  translate,
  localizeMessage
}: MapToolContext): MapRulesToolController {
  const t = translate ?? ((key, _params, fallback) => fallback ?? key);
  const localize = localizeMessage ?? ((message: LocalizableMessage) => message.message);
  const selectedMap = computed(() => workspace.selectedImportedMap);
  const wrapX = computed(() => {
    const value = selectedMap.value?.wrapX;
    return typeof value === "boolean" ? value : null;
  });
  const available = computed(() => selectedMap.value !== null);
  const busy = computed(() => workspace.busyAction !== null);
  const disabled = computed(() => !available.value || busy.value);
  const supported = computed(() => workspace.mapWrapXEditSupported);
  const capability = computed(() =>
    workspace.selectedMapCapability("map-wrap-x")
  );
  const disabledReason = computed(() => {
    if (!available.value) {
      return t("map.tool.rules.disabled.no-map", {}, "请先选择一张地图");
    }
    if (busy.value) {
      return t(
        "map.tool.rules.disabled.busy",
        {},
        "当前操作完成后才能切换地图工具"
      );
    }
    return t("map.tool.rules.disabled.ready", {}, "打开地图运行规则");
  });
  const error = computed(() =>
    workspace.mapWrapXEditMessage
      ? localize(workspace.mapWrapXEditMessage)
      : workspace.mapWrapXEditError
  );
  const stateLabel = computed(() => {
    if (!supported.value) {
      return t("map.tool.rules.state.unavailable", {}, "不可用");
    }
    return wrapX.value
      ? t("map.tool.rules.state.enabled", {}, "已开启")
      : t("map.tool.rules.state.disabled", {}, "已关闭");
  });
  const feedback = computed(() => {
    if (error.value) return error.value;
    if (busy.value) {
      return t("map.tool.rules.feedback.submitting", {}, "正在写入编辑副本");
    }
    if (wrapX.value === null) {
      return t(
        "map.tool.rules.feedback.unknown",
        {},
        "当前来源协议没有声明地图横向循环，编辑保持阻断。"
      );
    }
    if (!supported.value) {
      return t(
        "map.tool.rules.feedback.unsupported",
        {},
        capability.value?.message ?? "当前地图工程不支持横向循环写回。"
      );
    }
    return wrapX.value
      ? t(
          "map.tool.rules.feedback.enabled",
          {},
          "地图左右边缘按 .wc2map 兼容语义相连。"
        )
      : t(
          "map.tool.rules.feedback.disabled",
          {},
          "地图左右边缘保持独立，不进行横向循环。"
        );
  });
  const interactionMode = computed(() => "navigate" as const);
  const interactionDisabled = computed(() => busy.value);
  const brushSize = ref<1>(1);

  async function setWrapX(value: boolean): Promise<boolean> {
    if (!supported.value || busy.value) return false;
    workspace.clearMapWrapXEditError();
    return workspace.setMapWrapX(value);
  }

  return {
    available,
    disabled,
    disabledReason,
    interactionMode,
    interactionDisabled,
    brushSize,
    wrapX,
    supported,
    busy,
    feedback,
    error,
    stateLabel,
    activate: () => {
      if (disabled.value) return false;
      workspace.clearMapWrapXEditError();
      return true;
    },
    deactivate: () => workspace.clearMapWrapXEditError(),
    onAreaActivate: () => {},
    onRasterStroke: () => {},
    setWrapX,
    dispose: () => {}
  };
}
