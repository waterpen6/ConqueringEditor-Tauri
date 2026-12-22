import { computed, ref, shallowRef, type DeepReadonly, type Ref } from "vue";
import {
  compressRasterCellIndices,
  MAX_RASTER_STROKE_CELLS,
  MAX_RASTER_STROKE_RUNS,
  type RasterBrushSize
} from "../../features/map-raster/model";
import type { LocalizableMessage } from "../../i18n/contracts";
import type { ViewportArea } from "../../services/viewport-patch";
import type { MapToolContext, MapToolController } from "../contracts";

export interface RasterToolController extends MapToolController {
  readonly feedback: DeepReadonly<Ref<string>>;
  readonly error: DeepReadonly<Ref<string>>;
  readonly busy: DeepReadonly<Ref<boolean>>;
}

export function createRasterToolController({
  workspace,
  translate,
  localizeMessage
}: MapToolContext): RasterToolController {
  const t = translate ?? ((key, _params, fallback) => fallback ?? key);
  const localize = localizeMessage ?? ((message: LocalizableMessage) => message.message);
  const targetArea = shallowRef<ViewportArea | null>(null);
  const notice = shallowRef<LocalizableMessage | null>(null);
  const submittingCellCount = ref(0);
  const brushSize = ref<RasterBrushSize>(1);
  const capability = computed(() =>
    workspace.selectedMapCapability("raster-cell-edit")
  );
  const available = computed(
    () =>
      workspace.rasterEditSupported &&
      (targetArea.value !== null || workspace.selectedMapArea !== null)
  );
  const busy = computed(() => workspace.busyAction !== null);
  const disabled = computed(() => !available.value || busy.value);
  const disabledReason = computed(() => {
    if (!workspace.rasterEditSupported) {
      const native = workspace.importedArtifact?.artifactKind.startsWith("native-package-");
      return t(
        native
          ? "map.tool.paint.disabled.unsupported-native"
          : "map.tool.paint.disabled.unsupported",
        {},
        capability.value?.message ?? "当前工程不支持栅格归属编辑"
      );
    }
    if (!targetArea.value && !workspace.selectedMapArea) {
      return t("map.tool.paint.disabled.select-target", {}, "请先点选一个目标地块");
    }
    if (busy.value) {
      return t(
        "map.tool.paint.disabled.busy",
        {},
        "当前操作完成后才能切换地图工具"
      );
    }
    return t("map.tool.paint.disabled.ready", {}, "绘制地块栅格归属");
  });
  const interactionMode = computed(() => "raster" as const);
  const interactionDisabled = computed(() => busy.value);
  const error = computed(() =>
    workspace.rasterEditMessage
      ? localize(workspace.rasterEditMessage)
      : workspace.rasterEditError
  );
  const feedback = computed(() => {
    if (error.value) return error.value;
    if (submittingCellCount.value > 0) {
      return t(
        "map.tool.paint.feedback.submitting",
        { count: submittingCellCount.value },
        `正在提交 ${submittingCellCount.value} 个地图单元`
      );
    }
    if (notice.value) return localize(notice.value);
    const target = targetArea.value;
    return target
      ? t(
          "map.tool.paint.feedback.target",
          { id: target.id, name: target.name },
          `目标地块 #${target.id} ${target.name}，按住空格拖动可平移`
        )
      : t(
          "map.tool.paint.feedback.select-target",
          {},
          "先使用点选工具选择目标地块"
        );
  });
  let lifecycle = 0;

  function resetLocal(): void {
    targetArea.value = null;
    notice.value = null;
    submittingCellCount.value = 0;
  }

  async function onRasterStroke(indices: number[]): Promise<void> {
    const target = targetArea.value;
    if (disabled.value || !target) return;
    workspace.clearRasterEditError();
    notice.value = null;
    const normalized = [...new Set(indices)]
      .filter((index) => Number.isSafeInteger(index) && index >= 0)
      .sort((left, right) => left - right);
    if (normalized.length > MAX_RASTER_STROKE_CELLS) {
      workspace.reportRasterEditError({
        message: `单次笔划最多包含 ${MAX_RASTER_STROKE_CELLS.toLocaleString()} 个地图单元。`,
        messageKey: "map.tool.paint.feedback.max-cells",
        messageParams: { count: MAX_RASTER_STROKE_CELLS }
      });
      return;
    }
    const runs = compressRasterCellIndices(normalized);
    if (runs.length === 0) {
      workspace.reportRasterEditError({
        message: "笔划没有覆盖可编辑的地图单元。",
        messageKey: "map.tool.paint.feedback.empty"
      });
      return;
    }
    if (runs.length > MAX_RASTER_STROKE_RUNS) {
      workspace.reportRasterEditError({
        message: `单次笔划最多包含 ${MAX_RASTER_STROKE_RUNS.toLocaleString()} 个连续区间。`,
        messageKey: "map.tool.paint.feedback.max-runs",
        messageParams: { count: MAX_RASTER_STROKE_RUNS }
      });
      return;
    }

    const requestLifecycle = lifecycle;
    submittingCellCount.value = normalized.length;
    try {
      const applied = await workspace.reassignAreaCells(target.id, runs);
      if (requestLifecycle === lifecycle && applied) {
        notice.value = {
          message: `已将 ${normalized.length} 个地图单元归属到地块 #${target.id}`,
          messageKey: "map.tool.paint.feedback.success",
          messageParams: { count: normalized.length, id: target.id }
        };
      }
    } finally {
      if (requestLifecycle === lifecycle) submittingCellCount.value = 0;
    }
  }

  return {
    available,
    disabled,
    disabledReason,
    interactionMode,
    interactionDisabled,
    brushSize,
    feedback,
    error,
    busy,
    activate: () => {
      if (disabled.value) return false;
      const selected = workspace.selectedMapArea;
      if (!selected) return false;
      lifecycle += 1;
      targetArea.value = selected;
      notice.value = null;
      submittingCellCount.value = 0;
      workspace.clearRasterEditError();
      return true;
    },
    deactivate: () => {
      lifecycle += 1;
      resetLocal();
      workspace.clearRasterEditError();
    },
    onAreaActivate: () => {},
    onRasterStroke,
    dispose: () => {
      lifecycle += 1;
      resetLocal();
    }
  };
}
