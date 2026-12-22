import { computed, ref, shallowRef, type DeepReadonly, type Ref } from "vue";
import type { LocalizableMessage } from "../../i18n/contracts";
import type { ViewportArea } from "../../services/viewport-patch";
import type { MapToolContext, MapToolController } from "../contracts";

interface TopologyEdgeSelection {
  leftAreaId: number;
  rightAreaId: number;
  action: TopologyToolAction;
}

export type TopologyToolAction = "connect" | "disconnect" | "block" | "restore";

export interface TopologyToolController extends MapToolController {
  readonly feedback: DeepReadonly<Ref<string>>;
  readonly error: DeepReadonly<Ref<string>>;
  readonly busy: DeepReadonly<Ref<boolean>>;
}

export function createTopologyToolController(
  { workspace, translate, localizeMessage }: MapToolContext,
  action: TopologyToolAction
): TopologyToolController {
  const t = translate ?? ((key, _params, fallback) => fallback ?? key);
  const localize = localizeMessage ?? ((message: LocalizableMessage) => message.message);
  const messagePrefix = `map.tool.${action}`;
  const physicalEdit = action === "connect" || action === "disconnect";
  const capabilityId = physicalEdit ? "topology-physical-edit" : "topology-block-edit";
  const desiredState = action === "connect" || action === "block";
  const fallbackVerb = {
    connect: "连接",
    disconnect: "断开",
    block: "阻断",
    restore: "恢复"
  }[action];
  const pendingArea = shallowRef<ViewportArea | null>(null);
  const submittingEdge = shallowRef<TopologyEdgeSelection | null>(null);
  const notice = shallowRef<LocalizableMessage | null>(null);
  const available = computed(() =>
    physicalEdit ? workspace.physicalTopologyEditSupported : workspace.topologyEditSupported
  );
  const busy = computed(() => workspace.busyAction !== null);
  const disabled = computed(() => !available.value || busy.value);
  const capability = computed(() =>
    workspace.selectedMapCapability(capabilityId)
  );
  const disabledReason = computed(() => {
    if (!available.value) {
      return t(
        `${messagePrefix}.disabled.unsupported`,
        {},
        capability.value?.message ??
          (physicalEdit ? "当前工程不支持物理邻接编辑" : "当前工程不支持邻接通行编辑")
      );
    }
    if (busy.value) {
      return t(
        `${messagePrefix}.disabled.busy`,
        {},
        "当前操作完成后才能切换地图工具"
      );
    }
    return t(
      `${messagePrefix}.disabled.ready`,
      {},
      `${fallbackVerb}${physicalEdit ? "物理邻接" : "既有物理邻接的通行"}`
    );
  });
  const interactionMode = computed(() => "navigate" as const);
  const interactionDisabled = computed(() => busy.value);
  const brushSize = ref<1>(1);
  const error = computed(() =>
    workspace.topologyEditMessage
      ? localize(workspace.topologyEditMessage)
      : workspace.topologyEditError
  );
  const feedback = computed(() => {
    if (error.value) return error.value;
    const submitting = submittingEdge.value;
    if (submitting) {
      return t(
        `${messagePrefix}.feedback.submitting`,
        { left: submitting.leftAreaId, right: submitting.rightAreaId },
        `正在${fallbackVerb}地块 #${submitting.leftAreaId} 与 #${submitting.rightAreaId}${physicalEdit ? "的物理邻接" : "的通行"}`
      );
    }
    if (notice.value) return localize(notice.value);
    const first = pendingArea.value;
    return first
      ? t(
          `${messagePrefix}.feedback.selected-first`,
          { id: first.id },
          physicalEdit && action === "connect"
            ? `已选择地块 #${first.id}，请选择另一个地块建立物理邻接`
            : `已选择地块 #${first.id}，请选择一个物理相邻地块`
        )
      : t(
          `${messagePrefix}.feedback.prompt`,
          {},
          `${fallbackVerb}模式：选择第一块地块`
        );
  });
  let lifecycle = 0;

  function resetLocal(): void {
    pendingArea.value = null;
    submittingEdge.value = null;
    notice.value = null;
  }

  async function onAreaActivate(area: ViewportArea | null): Promise<void> {
    if (disabled.value) return;
    notice.value = null;
    workspace.clearTopologyEditError();
    if (!area) {
      pendingArea.value = null;
      return;
    }
    const first = pendingArea.value;
    if (!first) {
      pendingArea.value = area;
      return;
    }
    if (first.id === area.id) {
      workspace.reportTopologyEditError({
        message: `地块 #${area.id} 已被选择，请选择另一个物理相邻地块。`,
        messageKey: `${messagePrefix}.feedback.same-area`,
        messageParams: { id: area.id }
      });
      return;
    }

    const edge = {
      leftAreaId: Math.min(first.id, area.id),
      rightAreaId: Math.max(first.id, area.id),
      action
    };
    const requestLifecycle = lifecycle;
    pendingArea.value = null;
    submittingEdge.value = edge;
    const applied = physicalEdit
      ? await workspace.setAreaPhysicalEdge(edge.leftAreaId, edge.rightAreaId, desiredState)
      : await workspace.setAreaEdgeBlocked(edge.leftAreaId, edge.rightAreaId, desiredState);
    if (requestLifecycle !== lifecycle) return;
    submittingEdge.value = null;
    if (applied) {
      notice.value = {
        message: `已${fallbackVerb}地块 #${edge.leftAreaId} 与 #${edge.rightAreaId}${physicalEdit ? "的物理邻接" : "的通行"}`,
        messageKey: `${messagePrefix}.feedback.success`,
        messageParams: { left: edge.leftAreaId, right: edge.rightAreaId }
      };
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
      lifecycle += 1;
      resetLocal();
      workspace.clearTopologyEditError();
      return true;
    },
    deactivate: () => {
      lifecycle += 1;
      resetLocal();
      workspace.clearTopologyEditError();
    },
    onAreaActivate,
    onRasterStroke: () => {},
    dispose: () => {
      lifecycle += 1;
      resetLocal();
    }
  };
}
