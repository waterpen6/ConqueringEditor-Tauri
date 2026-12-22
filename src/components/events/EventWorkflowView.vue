<script setup lang="ts">
import {
  AlertTriangle,
  ArrowRight,
  Check,
  CircleCheck,
  Focus,
  GitBranch,
  Grid3X3,
  LayoutGrid,
  List,
  Maximize2,
  Minimize2,
  Move,
  Pencil,
  Plus,
  X,
  ZoomIn,
  ZoomOut
} from "@lucide/vue";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { useEventWorkspaceViewContext } from "../../event-workspace-views";
import { isBoundedViewStateRecord } from "../../event-workspace-views/state";
import {
  analyzeWorkflow,
  type WorkflowIssue
} from "../../event-workspace-views/workflow-diagnostics";
import {
  cloneEventDefinition,
  createEventDefinition,
  createNode,
  eventNodeRegistry,
  nextEventId,
  normalizeEventRouting
} from "../../event-nodes";
import type {
  CanonicalEventDefinition,
  EventAssetSummary,
  EventAttributes
} from "../../types/contracts";
import EventSequenceThumbnail from "./EventSequenceThumbnail.vue";

interface Point {
  x: number;
  y: number;
}

const WORKFLOW_PORT_SIDES = ["top", "right", "bottom", "left"] as const;
type WorkflowPortSide = (typeof WORKFLOW_PORT_SIDES)[number];

interface WorkflowEdgePorts {
  readonly source: WorkflowPortSide;
  readonly target: WorkflowPortSide;
}

interface WorkflowNode {
  key: string;
  index: number;
  id: string;
  body: string;
  imageAsset: EventAssetSummary | null;
  parentId: string;
  extensionLocked: boolean;
  disabled: boolean;
  x: number;
  y: number;
  issues: readonly WorkflowIssue[];
}

interface WorkflowEdge {
  id: string;
  kind: "parent" | "next";
  source: WorkflowNode;
  target: WorkflowNode;
}

interface WorkflowViewState {
  readonly version: 1;
  readonly viewportInitialized: boolean;
  readonly zoom: number;
  readonly panX: number;
  readonly panY: number;
  readonly snapEnabled: boolean;
  readonly positions: Readonly<Record<string, Point>>;
  readonly collapsed: Readonly<Record<string, boolean>>;
  readonly connectionPorts?: Readonly<Record<string, WorkflowEdgePorts>>;
}

type DragState =
  | {
      kind: "node";
      pointerId: number;
      eventIndex: number;
      startClientX: number;
      startClientY: number;
      startPosition: Point;
      currentPosition: Point;
      element: HTMLElement;
      moved: boolean;
    }
  | {
      kind: "pan";
      pointerId: number;
      startClientX: number;
      startClientY: number;
      startPan: Point;
    }
  | {
      kind: "connection";
      pointerId: number;
      sourceKey: string;
      sourceSide: WorkflowPortSide;
      currentPoint: Point;
      captureElement: HTMLElement;
    };

interface PendingConnection {
  readonly sourceKey: string;
  readonly targetKey: string;
  readonly sourceSide: WorkflowPortSide;
  readonly targetSide: WorkflowPortSide;
}

interface ConnectionDragPreview {
  readonly sourceKey: string;
  readonly sourceSide: WorkflowPortSide;
  readonly currentPoint: Point;
  readonly targetKey: string;
  readonly targetSide: WorkflowPortSide | null;
}

interface WorkflowCanvasMenu {
  readonly x: number;
  readonly y: number;
  readonly point: Point;
}

const NODE_WIDTH = 304;
const NODE_HEIGHT = 160;
const NODE_COLUMN_GAP = 66;
const NODE_ROW_GAP = 112;
const MIN_ZOOM = 0.24;
const MAX_ZOOM = 1.6;

const context = useEventWorkspaceViewContext();
const viewport = ref<HTMLElement | null>(null);
const issuesDialog = ref<HTMLElement | null>(null);
const issuesCloseButton = ref<HTMLButtonElement | null>(null);
const issuesDialogOpen = ref(false);
const issueLevel = ref<"all" | "error" | "warning">("all");
const { trapFocus: trapIssuesFocus } = useDialogFocus(
  issuesDialog,
  () => issuesCloseButton.value
);
const connectionDialog = ref<HTMLElement | null>(null);
const connectionConfirmButton = ref<HTMLButtonElement | null>(null);
const pendingConnection = shallowRef<PendingConnection | null>(null);
const connectionError = ref("");
const { trapFocus: trapConnectionFocus } = useDialogFocus(
  connectionDialog,
  () => connectionConfirmButton.value
);
const initialState = context.readState<WorkflowViewState>(
  defaultWorkflowViewState(),
  isWorkflowViewState
);
const zoom = ref(clamp(initialState.zoom, MIN_ZOOM, MAX_ZOOM));
const panX = ref(initialState.panX);
const panY = ref(initialState.panY);
const snapEnabled = ref(initialState.snapEnabled);
const positions = ref<Record<string, Point>>({ ...initialState.positions });
const connectionPorts = ref<Record<string, WorkflowEdgePorts>>({
  ...initialState.connectionPorts
});
const selectedNodeKey = ref("");
const connectionDragPreview = shallowRef<ConnectionDragPreview | null>(null);
const canvasMenu = shallowRef<WorkflowCanvasMenu | null>(null);
const isFullscreen = ref(false);
let dragState: DragState | null = null;
let viewportWriteTimer: number | null = null;
let nodeDragFrame: number | null = null;

const events = computed(
  () => context.scenario.value.events as readonly CanonicalEventDefinition[]
);
const scenarioName = computed(() =>
  context.scenarioLabel.value.trim()
  || context.scenario.value.attributes.name?.trim()
  || context.scenario.value.attributes.file?.trim()
  || context.translate("events.workspace.scenario-fallback", { index: 1 }, "未命名剧本")
);
const diagnostics = computed(() => analyzeWorkflow(events.value));
const visibleIssues = computed(() => diagnostics.value.issues.filter(
  (issue) => issueLevel.value === "all" || issue.level === issueLevel.value
));
const nodes = computed<readonly WorkflowNode[]>(() => events.value.map((event, index) => {
  const key = eventKey(event, index);
  const point = positions.value[key] ?? fallbackPosition(index);
  return {
    key,
    index,
    id: event.attributes.id?.trim() ?? "",
    body: eventBody(event),
    imageAsset: eventImageAsset(event),
    parentId: event.attributes.prerequisite?.trim()
      || event.attributes.prerequisiteId?.trim()
      || "",
    extensionLocked: event.extensionLocked,
    disabled: eventDisabled(event),
    x: point.x,
    y: point.y,
    issues: diagnostics.value.byEvent.get(index) ?? []
  };
}));
const nodesById = computed(() => {
  const result = new Map<string, WorkflowNode>();
  for (const node of nodes.value) {
    if (node.id && !result.has(node.id)) result.set(node.id, node);
  }
  return result;
});
const edges = computed<readonly WorkflowEdge[]>(() => {
  const result: WorkflowEdge[] = [];
  for (const node of nodes.value) {
    if (node.parentId) {
      const parent = nodesById.value.get(node.parentId);
      if (parent) result.push({ id: `parent:${parent.key}:${node.key}`, kind: "parent", source: parent, target: node });
    }
    const event = events.value[node.index];
    const nextId = event?.attributes.next?.trim() || event?.attributes.nextEventId?.trim() || "";
    const next = nextId ? nodesById.value.get(nextId) : undefined;
    if (next) result.push({ id: `next:${node.key}:${next.key}`, kind: "next", source: node, target: next });
  }
  return result;
});
const selectedNode = computed(() =>
  nodes.value.find((node) => node.key === selectedNodeKey.value)
  ?? nodes.value[context.selectedEventIndex.value]
  ?? null
);
const pendingConnectionSource = computed(() => nodes.value.find(
  (node) => node.key === pendingConnection.value?.sourceKey
) ?? null);
const pendingConnectionTarget = computed(() => nodes.value.find(
  (node) => node.key === pendingConnection.value?.targetKey
) ?? null);
const planeSize = computed(() => ({
  width: Math.max(1180, ...nodes.value.map((node) => node.x + NODE_WIDTH + 140)),
  height: Math.max(760, ...nodes.value.map((node) => node.y + NODE_HEIGHT + 140))
}));
const planeStyle = computed(() => ({
  width: `${planeSize.value.width}px`,
  height: `${planeSize.value.height}px`,
  transform: `translate(${panX.value}px, ${panY.value}px) scale(${zoom.value})`
}));
const zoomLabel = computed(() => `${Math.round(zoom.value * 100)}%`);
const connectionPreviewPath = computed(() => {
  const active = connectionDragPreview.value;
  if (!active) return "";
  const source = nodes.value.find((node) => node.key === active.sourceKey);
  if (!source) return "";
  const target = active.targetKey
    ? nodes.value.find((node) => node.key === active.targetKey) ?? null
    : null;
  const targetPoint = target && active.targetSide
    ? portAnchor(target, active.targetSide)
    : active.currentPoint;
  return connectionPath(source, active.sourceSide, targetPoint, active.targetSide);
});

watch(events, synchronizePositions, { immediate: true, deep: true });
watch(
  () => context.selectedEventIndex.value,
  (index) => {
    const node = nodes.value[index];
    if (node) selectedNodeKey.value = node.key;
  },
  { immediate: true }
);

onMounted(() => {
  window.addEventListener("pointermove", onPointerMove);
  window.addEventListener("pointerup", finishDrag);
  window.addEventListener("pointercancel", cancelDrag);
  window.addEventListener("pointerdown", closeCanvasMenu);
  window.addEventListener("keydown", onWindowKeydown);
  if (!hasStoredViewport(initialState)) void nextTick(fitAll);
});

onBeforeUnmount(() => {
  window.removeEventListener("pointermove", onPointerMove);
  window.removeEventListener("pointerup", finishDrag);
  window.removeEventListener("pointercancel", cancelDrag);
  window.removeEventListener("pointerdown", closeCanvasMenu);
  window.removeEventListener("keydown", onWindowKeydown);
  if (viewportWriteTimer !== null) window.clearTimeout(viewportWriteTimer);
  if (nodeDragFrame !== null) window.cancelAnimationFrame(nodeDragFrame);
});

function scheduleViewportWrite(): void {
  if (viewportWriteTimer !== null) window.clearTimeout(viewportWriteTimer);
  viewportWriteTimer = window.setTimeout(() => {
    viewportWriteTimer = null;
    persistViewState();
  }, 240);
}

function persistViewState(): void {
  if (context.disabled.value) return;
  context.writeState({
    version: 1,
    viewportInitialized: true,
    zoom: Math.round(zoom.value * 1000) / 1000,
    panX: Math.round(panX.value * 10) / 10,
    panY: Math.round(panY.value * 10) / 10,
    snapEnabled: snapEnabled.value,
    positions: positions.value,
    collapsed: initialState.collapsed,
    connectionPorts: connectionPorts.value
  } satisfies WorkflowViewState);
}

function toggleSnap(): void {
  if (context.disabled.value) return;
  snapEnabled.value = !snapEnabled.value;
  persistViewState();
}

function synchronizePositions(): void {
  const previous = positions.value;
  const next: Record<string, Point> = {};
  events.value.forEach((event, index) => {
    const key = eventKey(event, index);
    next[key] = previous[key] ?? fallbackPosition(index);
  });
  positions.value = next;
}

function fallbackPosition(index: number): Point {
  const columns = Math.max(1, Math.min(4, Math.ceil(Math.sqrt(Math.max(1, events.value.length)))));
  return {
    x: 70 + (index % columns) * (NODE_WIDTH + NODE_COLUMN_GAP),
    y: 70 + Math.floor(index / columns) * (NODE_HEIGHT + NODE_ROW_GAP)
  };
}

function eventKey(event: CanonicalEventDefinition, index: number): string {
  if (event.sourceIndex !== null) return `source:${event.sourceIndex}`;
  return `draft:${event.attributes.id || "event"}:${index}`;
}

function eventBody(event: CanonicalEventDefinition): string {
  return event.notice.attributes.body?.trim()
    || event.notice.attributes.text?.trim()
    || event.notice.attributes.title?.trim()
    || event.attributes.description?.trim()
    || context.translate("events.workspace.event-body-empty", {}, "暂无事件正文");
}

function eventImageAsset(event: CanonicalEventDefinition): EventAssetSummary | null {
  const path = event.notice.images[0]?.attributes.src?.trim() ?? "";
  const normalized = path.replace(/\\/gu, "/").toLocaleLowerCase();
  if (!normalized) return null;
  return context.assets.value.find((asset) =>
    asset.kind !== "media-audio"
    && asset.kind !== "popup-layout"
    && asset.relativePath.replace(/\\/gu, "/").toLocaleLowerCase() === normalized
  ) ?? null;
}

function eventDisabled(event: CanonicalEventDefinition): boolean {
  return ["0", "false"].includes((event.attributes.enabled ?? "1").trim().toLowerCase());
}

function edgePath(edge: WorkflowEdge): string {
  const ports = edgePortPair(edge);
  return workflowCurvePath(
    portAnchor(edge.source, ports.source),
    ports.source,
    portAnchor(edge.target, ports.target),
    ports.target
  );
}

function edgeLabelPoint(edge: WorkflowEdge): Point {
  const ports = edgePortPair(edge);
  const source = portAnchor(edge.source, ports.source);
  const target = portAnchor(edge.target, ports.target);
  return {
    x: (source.x + target.x) / 2,
    y: (source.y + target.y) / 2 - 9
  };
}

function edgeLabel(edge: WorkflowEdge): string {
  return edge.kind === "next" ? "旧后续引用" : "前置";
}

function edgePortPair(edge: WorkflowEdge): WorkflowEdgePorts {
  return automaticPortPair(edge.source, edge.target);
}

function automaticPortPair(source: WorkflowNode, target: WorkflowNode): WorkflowEdgePorts {
  const candidates: readonly WorkflowEdgePorts[] = [
    { source: "top", target: "bottom" },
    { source: "right", target: "left" },
    { source: "bottom", target: "top" },
    { source: "left", target: "right" }
  ];
  return candidates.reduce((best, candidate) =>
    portPairDistanceSquared(source, target, candidate)
      < portPairDistanceSquared(source, target, best)
      ? candidate
      : best
  );
}

function portPairDistanceSquared(
  source: WorkflowNode,
  target: WorkflowNode,
  ports: WorkflowEdgePorts
): number {
  const start = portAnchor(source, ports.source);
  const end = portAnchor(target, ports.target);
  return (end.x - start.x) ** 2 + (end.y - start.y) ** 2;
}

function portAnchor(node: WorkflowNode, side: WorkflowPortSide): Point {
  if (side === "top") return { x: node.x + NODE_WIDTH / 2, y: node.y };
  if (side === "right") return { x: node.x + NODE_WIDTH, y: node.y + NODE_HEIGHT / 2 };
  if (side === "bottom") return { x: node.x + NODE_WIDTH / 2, y: node.y + NODE_HEIGHT };
  return { x: node.x, y: node.y + NODE_HEIGHT / 2 };
}

function portVector(side: WorkflowPortSide): Point {
  if (side === "top") return { x: 0, y: -1 };
  if (side === "right") return { x: 1, y: 0 };
  if (side === "bottom") return { x: 0, y: 1 };
  return { x: -1, y: 0 };
}

function workflowCurvePath(
  source: Point,
  sourceSide: WorkflowPortSide,
  target: Point,
  targetSide: WorkflowPortSide
): string {
  const sourceVector = portVector(sourceSide);
  const targetVector = portVector(targetSide);
  const distance = Math.max(58, Math.min(220, Math.hypot(target.x - source.x, target.y - source.y) * 0.42));
  const sourceControl = {
    x: source.x + sourceVector.x * distance,
    y: source.y + sourceVector.y * distance
  };
  const targetControl = {
    x: target.x + targetVector.x * distance,
    y: target.y + targetVector.y * distance
  };
  return `M ${source.x} ${source.y} C ${sourceControl.x} ${sourceControl.y}, ${targetControl.x} ${targetControl.y}, ${target.x} ${target.y}`;
}

function connectionPath(
  source: WorkflowNode,
  sourceSide: WorkflowPortSide,
  target: Point,
  targetSide: WorkflowPortSide | null
): string {
  const resolvedTargetSide = targetSide ?? oppositePortSide(sourceSide);
  return workflowCurvePath(
    portAnchor(source, sourceSide),
    sourceSide,
    target,
    resolvedTargetSide
  );
}

function oppositePortSide(side: WorkflowPortSide): WorkflowPortSide {
  if (side === "top") return "bottom";
  if (side === "right") return "left";
  if (side === "bottom") return "top";
  return "right";
}

function portSideLabel(side: WorkflowPortSide): string {
  if (side === "top") return "上方";
  if (side === "right") return "右侧";
  if (side === "bottom") return "下方";
  return "左侧";
}

function selectNode(node: WorkflowNode): void {
  selectedNodeKey.value = node.key;
  context.selectEvent(node.index);
}

function editNode(node: WorkflowNode): void {
  selectNode(node);
  context.openEventEditor(node.index);
}

function openIssuesDialog(level: "all" | "error" | "warning" = "all"): void {
  if (!diagnostics.value.issues.length) return;
  issueLevel.value = level;
  issuesDialogOpen.value = true;
  void nextTick(() => issuesCloseButton.value?.focus());
}

function closeIssuesDialog(): void {
  issuesDialogOpen.value = false;
}

function selectIssue(issue: WorkflowIssue): void {
  const node = nodes.value[issue.eventIndex];
  if (!node) return;
  closeIssuesDialog();
  selectNode(node);
  focusNode(node);
}

function issueMessage(issue: WorkflowIssue): string {
  return context.translate(issue.messageKey, issue.params, issue.fallback);
}

function issueCount(node: WorkflowNode, level: WorkflowIssue["level"]): number {
  return node.issues.filter((issue) => issue.level === level).length;
}

function autoLayout(): void {
  if (context.disabled.value || events.value.length === 0) return;
  const layout = buildTreeLayout();
  persistAllPositions(layout);
  void nextTick(fitAll);
}

function buildTreeLayout(): Record<string, Point> {
  const idMap = new Map<string, number>();
  events.value.forEach((event, index) => {
    const id = event.attributes.id?.trim();
    if (id && !idMap.has(id)) idMap.set(id, index);
  });
  const children = new Map<number, number[]>();
  const roots: number[] = [];
  events.value.forEach((event, index) => {
    const parentId = event.attributes.prerequisite?.trim()
      || event.attributes.prerequisiteId?.trim()
      || "";
    const parent = parentId ? idMap.get(parentId) : undefined;
    if (parent === undefined || parent === index) {
      roots.push(index);
    } else {
      const rows = children.get(parent) ?? [];
      rows.push(index);
      children.set(parent, rows);
    }
  });
  const result: Record<string, Point> = {};
  const placed = new Set<number>();
  let cursor = 0;
  const place = (index: number, depth: number, active: Set<number>): number => {
    const event = events.value[index];
    if (!event) return cursor;
    const key = eventKey(event, index);
    if (result[key]) return result[key].x;
    if (active.has(index)) {
      const x = 72 + cursor++ * (NODE_WIDTH + NODE_COLUMN_GAP);
      result[key] = { x, y: 72 + depth * (NODE_HEIGHT + NODE_ROW_GAP) };
      placed.add(index);
      return x;
    }
    const nextActive = new Set(active).add(index);
    const descendants = (children.get(index) ?? []).filter((child) => !placed.has(child));
    const x = descendants.length === 0
      ? 72 + cursor++ * (NODE_WIDTH + NODE_COLUMN_GAP)
      : descendants
        .map((child) => place(child, depth + 1, nextActive))
        .reduce((sum, value) => sum + value, 0) / descendants.length;
    result[key] = { x: Math.round(x), y: 72 + depth * (NODE_HEIGHT + NODE_ROW_GAP) };
    placed.add(index);
    return x;
  };
  roots.forEach((index) => place(index, 0, new Set()));
  events.value.forEach((_, index) => {
    if (!placed.has(index)) place(index, 0, new Set());
  });
  return result;
}

function persistAllPositions(layout: Readonly<Record<string, Point>>): void {
  const next = { ...positions.value };
  events.value.forEach((event, index) => {
    if (event.extensionLocked) return;
    const point = layout[eventKey(event, index)];
    if (point) next[eventKey(event, index)] = point;
  });
  positions.value = next;
  persistViewState();
}

function persistNodePosition(index: number, point: Point): void {
  const event = events.value[index];
  if (!event || event.extensionLocked || context.disabled.value) return;
  positions.value = { ...positions.value, [eventKey(event, index)]: point };
  persistViewState();
}

function startNodeDrag(event: PointerEvent, node: WorkflowNode): void {
  if (event.button !== 0 || context.disabled.value || node.extensionLocked) return;
  selectNode(node);
  const element = event.currentTarget as HTMLElement;
  dragState = {
    kind: "node",
    pointerId: event.pointerId,
    eventIndex: node.index,
    startClientX: event.clientX,
    startClientY: event.clientY,
    startPosition: { x: node.x, y: node.y },
    currentPosition: { x: node.x, y: node.y },
    element,
    moved: false
  };
  element.classList.add("is-dragging");
  event.preventDefault();
}

function startConnection(
  event: PointerEvent,
  node: WorkflowNode,
  side: WorkflowPortSide
): void {
  if (event.button !== 0 || context.disabled.value || node.extensionLocked || !node.id) return;
  selectNode(node);
  const currentPoint = worldPoint(event.clientX, event.clientY);
  const captureElement = event.currentTarget as HTMLElement;
  dragState = {
    kind: "connection",
    pointerId: event.pointerId,
    sourceKey: node.key,
    sourceSide: side,
    currentPoint,
    captureElement
  };
  captureElement.setPointerCapture(event.pointerId);
  connectionDragPreview.value = {
    sourceKey: node.key,
    sourceSide: side,
    currentPoint,
    targetKey: "",
    targetSide: null
  };
  event.preventDefault();
}

function startPan(event: PointerEvent): void {
  if (event.button !== 0 || isInsideNode(event.target)) return;
  dragState = {
    kind: "pan",
    pointerId: event.pointerId,
    startClientX: event.clientX,
    startClientY: event.clientY,
    startPan: { x: panX.value, y: panY.value }
  };
  event.preventDefault();
}

function onPointerMove(event: PointerEvent): void {
  const current = dragState;
  if (!current || current.pointerId !== event.pointerId) return;
  if (current.kind === "connection") {
    current.currentPoint = worldPoint(event.clientX, event.clientY);
    const target = workflowPortHit(event.clientX, event.clientY);
    const sourceNode = nodes.value.find((node) => node.key === current.sourceKey) ?? null;
    const targetNode = target
      ? nodes.value.find((node) => node.key === target.nodeKey) ?? null
      : null;
    const validTarget = target
      && target.nodeKey !== current.sourceKey
      && targetNode
      && !targetNode.extensionLocked
      ? target
      : null;
    const nearestPorts = sourceNode && targetNode && validTarget
      ? automaticPortPair(sourceNode, targetNode)
      : null;
    connectionDragPreview.value = {
      sourceKey: current.sourceKey,
      sourceSide: nearestPorts?.source ?? current.sourceSide,
      currentPoint: current.currentPoint,
      targetKey: validTarget?.nodeKey ?? "",
      targetSide: nearestPorts?.target ?? null
    };
    return;
  }
  if (current.kind === "pan") {
    panX.value = current.startPan.x + event.clientX - current.startClientX;
    panY.value = current.startPan.y + event.clientY - current.startClientY;
    return;
  }
  const dx = (event.clientX - current.startClientX) / zoom.value;
  const dy = (event.clientY - current.startClientY) / zoom.value;
  current.moved = current.moved || Math.abs(dx) > 2 || Math.abs(dy) > 2;
  const nextX = current.startPosition.x + dx;
  const nextY = current.startPosition.y + dy;
  current.currentPosition = {
    x: snapEnabled.value ? Math.round(nextX / 20) * 20 : Math.round(nextX),
    y: snapEnabled.value ? Math.round(nextY / 20) * 20 : Math.round(nextY)
  };
  scheduleNodeDragFrame(current);
}

function scheduleNodeDragFrame(current: Extract<DragState, { kind: "node" }>): void {
  if (nodeDragFrame !== null) return;
  nodeDragFrame = window.requestAnimationFrame(() => {
    nodeDragFrame = null;
    if (dragState !== current) return;
    const sourceEvent = events.value[current.eventIndex];
    if (!sourceEvent) return;
    positions.value = {
      ...positions.value,
      [eventKey(sourceEvent, current.eventIndex)]: current.currentPosition
    };
  });
}

function clearNodeDragPreview(current: Extract<DragState, { kind: "node" }>): void {
  if (nodeDragFrame !== null) {
    window.cancelAnimationFrame(nodeDragFrame);
    nodeDragFrame = null;
  }
  current.element.classList.remove("is-dragging");
}

function finishDrag(event: PointerEvent): void {
  const current = dragState;
  if (!current || current.pointerId !== event.pointerId) return;
  dragState = null;
  if (current.kind === "connection") {
    if (current.captureElement.hasPointerCapture(event.pointerId)) {
      current.captureElement.releasePointerCapture(event.pointerId);
    }
    const resolved = resolveConnectionTarget(current, event.clientX, event.clientY);
    connectionDragPreview.value = null;
    const targetKey = resolved?.targetKey ?? "";
    const sourceSide = resolved?.sourceSide ?? current.sourceSide;
    const targetSide = resolved?.targetSide ?? null;
    if (targetKey && targetSide && targetKey !== current.sourceKey) {
      openConnectionDialog(current.sourceKey, targetKey, sourceSide, targetSide);
    }
    return;
  }
  if (current.kind === "pan") {
    scheduleViewportWrite();
    return;
  }
  clearNodeDragPreview(current);
  if (!current.moved) return;
  persistNodePosition(current.eventIndex, current.currentPosition);
}

function cancelDrag(event: PointerEvent): void {
  const current = dragState;
  if (!current || current.pointerId !== event.pointerId) return;
  dragState = null;
  if (current.kind === "connection") {
    if (current.captureElement.hasPointerCapture(event.pointerId)) {
      current.captureElement.releasePointerCapture(event.pointerId);
    }
    connectionDragPreview.value = null;
    return;
  }
  if (current.kind === "node") {
    const sourceEvent = events.value[current.eventIndex];
    if (sourceEvent) {
      positions.value = {
        ...positions.value,
        [eventKey(sourceEvent, current.eventIndex)]: current.startPosition
      };
    }
    clearNodeDragPreview(current);
  } else {
    panX.value = current.startPan.x;
    panY.value = current.startPan.y;
  }
}

function worldPoint(clientX: number, clientY: number): Point {
  const rect = viewport.value?.getBoundingClientRect();
  if (!rect) return { x: 0, y: 0 };
  return {
    x: (clientX - rect.left - panX.value) / zoom.value,
    y: (clientY - rect.top - panY.value) / zoom.value
  };
}

function openCanvasMenu(event: MouseEvent): void {
  const width = 210;
  const height = 56;
  canvasMenu.value = {
    x: Math.max(8, Math.min(event.clientX, window.innerWidth - width - 8)),
    y: Math.max(8, Math.min(event.clientY, window.innerHeight - height - 8)),
    point: worldPoint(event.clientX, event.clientY)
  };
}

function closeCanvasMenu(): void {
  canvasMenu.value = null;
}

function onWindowKeydown(event: KeyboardEvent): void {
  if (event.key !== "Escape") return;
  if (isFullscreen.value) {
    event.preventDefault();
    setFullscreen(false);
    return;
  }
  closeCanvasMenu();
}

function setFullscreen(active: boolean): void {
  if (isFullscreen.value === active) return;
  isFullscreen.value = active;
  closeCanvasMenu();
  void nextTick(() => viewport.value?.focus({ preventScroll: true }));
}

function addWorkflowEvent(): void {
  const menu = canvasMenu.value;
  if (!menu || context.disabled.value) return;
  const event = createEventDefinition(nextEventId(events.value), {
    name: context.translate("events.workspace.new-event-name", {}, "新事件"),
    noticeTitle: context.translate("events.workspace.new-event-notice-title", {}, "战报")
  });
  const action = createNode(eventNodeRegistry, "action", "money");
  action.attributes.country = "de";
  event.actions = [action];
  const index = events.value.length;
  const point = {
    x: Math.max(20, Math.round(menu.point.x - NODE_WIDTH / 2)),
    y: Math.max(20, Math.round(menu.point.y - NODE_HEIGHT / 2))
  };
  positions.value = {
    ...positions.value,
    [eventKey(event, index)]: point
  };
  closeCanvasMenu();
  persistViewState();
  context.updateScenario({
    ...context.scenario.value,
    events: [...events.value, event]
  });
  context.selectEvent(index);
  selectedNodeKey.value = eventKey(event, index);
}

function workflowPortHit(
  clientX: number,
  clientY: number
): { nodeKey: string; side: WorkflowPortSide } | null {
  const element = document.elementFromPoint(clientX, clientY);
  const port = element?.closest<HTMLElement>("[data-workflow-port-side]");
  const portSide = port?.dataset.workflowPortSide;
  const portNodeKey = port?.closest<HTMLElement>("[data-workflow-node-key]")
    ?.dataset.workflowNodeKey;
  if (portNodeKey && isWorkflowPortSide(portSide)) {
    return { nodeKey: portNodeKey, side: portSide };
  }
  const directNode = element?.closest<HTMLElement>("[data-workflow-node-key]") ?? null;
  const node = directNode ?? [...(viewport.value?.querySelectorAll<HTMLElement>(
    "[data-workflow-node-key]"
  ) ?? [])]
    .map((candidate) => {
      const bounds = candidate.getBoundingClientRect();
      const horizontalDistance = clientX < bounds.left
        ? bounds.left - clientX
        : clientX > bounds.right
          ? clientX - bounds.right
          : 0;
      const verticalDistance = clientY < bounds.top
        ? bounds.top - clientY
        : clientY > bounds.bottom
          ? clientY - bounds.bottom
          : 0;
      return {
        candidate,
        distance: Math.hypot(horizontalDistance, verticalDistance)
      };
    })
    .filter((candidate) => candidate.distance <= 22)
    .sort((left, right) => left.distance - right.distance)[0]?.candidate
    ?? null;
  const nodeKey = node?.dataset.workflowNodeKey;
  if (!node || !nodeKey) return null;
  const bounds = node.getBoundingClientRect();
  const distances: readonly [WorkflowPortSide, number][] = [
    ["top", Math.abs(clientY - bounds.top)],
    ["right", Math.abs(clientX - bounds.right)],
    ["bottom", Math.abs(clientY - bounds.bottom)],
    ["left", Math.abs(clientX - bounds.left)]
  ];
  const side = [...distances].sort((left, right) => left[1] - right[1])[0]?.[0] ?? "left";
  return { nodeKey, side };
}

function resolveConnectionTarget(
  current: Extract<DragState, { kind: "connection" }>,
  clientX: number,
  clientY: number
): { targetKey: string; sourceSide: WorkflowPortSide; targetSide: WorkflowPortSide } | null {
  const hit = workflowPortHit(clientX, clientY);
  if (!hit || hit.nodeKey === current.sourceKey) return null;
  const source = nodes.value.find((node) => node.key === current.sourceKey);
  const target = nodes.value.find((node) => node.key === hit.nodeKey);
  if (!source || !target || target.extensionLocked) return null;
  const ports = automaticPortPair(source, target);
  return {
    targetKey: target.key,
    sourceSide: ports.source,
    targetSide: ports.target
  };
}

function isWorkflowPortSide(value: string | undefined): value is WorkflowPortSide {
  return WORKFLOW_PORT_SIDES.includes(value as WorkflowPortSide);
}

function openConnectionDialog(
  sourceKey: string,
  targetKey: string,
  sourceSide: WorkflowPortSide,
  targetSide: WorkflowPortSide
): void {
  const source = nodes.value.find((node) => node.key === sourceKey);
  const target = nodes.value.find((node) => node.key === targetKey);
  if (!source || !target || !source.id || target.extensionLocked) return;
  pendingConnection.value = { sourceKey, targetKey, sourceSide, targetSide };
  connectionError.value = createsPrerequisiteCycle(source.index, target.index)
    ? context.translate(
      "events.view.workflow.connection-cycle",
      {},
      "该连接会形成事件循环，已阻止修改。"
    )
    : "";
  void nextTick(() => connectionConfirmButton.value?.focus());
}

function closeConnectionDialog(): void {
  pendingConnection.value = null;
  connectionError.value = "";
}

function createsPrerequisiteCycle(sourceIndex: number, targetIndex: number): boolean {
  if (sourceIndex === targetIndex) return true;
  const byId = new Map<string, number>();
  events.value.forEach((event, index) => {
    const id = event.attributes.id?.trim();
    if (id && !byId.has(id)) byId.set(id, index);
  });
  let current: number | undefined = sourceIndex;
  const visited = new Set<number>();
  while (current !== undefined && !visited.has(current)) {
    if (current === targetIndex) return true;
    visited.add(current);
    const currentEvent: CanonicalEventDefinition | undefined = events.value[current];
    const parentId: string = currentEvent?.attributes.prerequisite?.trim()
      || currentEvent?.attributes.prerequisiteId?.trim()
      || "";
    current = parentId ? byId.get(parentId) : undefined;
  }
  return false;
}

function commitConnection(): void {
  const pending = pendingConnection.value;
  if (!pending || connectionError.value || context.disabled.value) return;
  const source = nodes.value.find((node) => node.key === pending.sourceKey);
  const target = nodes.value.find((node) => node.key === pending.targetKey);
  if (!source?.id || !target || target.extensionLocked) return;
  const nextEvents = events.value.map(cloneEventDefinition);
  const targetEvent = nextEvents[target.index];
  if (!targetEvent) return;
  const attributes: EventAttributes = {
    ...targetEvent.attributes,
    prerequisite: source.id,
    once: "1",
    cooldown: "0"
  };
  delete attributes.prerequisiteId;
  nextEvents[target.index] = normalizeEventRouting({ ...targetEvent, attributes });
  const edgeId = `parent:${source.key}:${target.key}`;
  connectionPorts.value = {
    ...connectionPorts.value,
    [edgeId]: { source: pending.sourceSide, target: pending.targetSide }
  };
  persistViewState();
  context.updateScenario({ ...context.scenario.value, events: nextEvents });
  context.selectEvent(target.index);
  closeConnectionDialog();
}

function onWheel(event: WheelEvent): void {
  if (event.ctrlKey) return;
  event.preventDefault();
  const rect = viewport.value?.getBoundingClientRect();
  if (!rect) return;
  const anchorX = event.clientX - rect.left;
  const anchorY = event.clientY - rect.top;
  const worldX = (anchorX - panX.value) / zoom.value;
  const worldY = (anchorY - panY.value) / zoom.value;
  const next = clamp(zoom.value * Math.exp(-event.deltaY * 0.0014), MIN_ZOOM, MAX_ZOOM);
  zoom.value = next;
  panX.value = anchorX - worldX * next;
  panY.value = anchorY - worldY * next;
  scheduleViewportWrite();
}

function zoomBy(factor: number): void {
  const rect = viewport.value?.getBoundingClientRect();
  if (!rect) return;
  const centerX = rect.width / 2;
  const centerY = rect.height / 2;
  const worldX = (centerX - panX.value) / zoom.value;
  const worldY = (centerY - panY.value) / zoom.value;
  const next = clamp(zoom.value * factor, MIN_ZOOM, MAX_ZOOM);
  zoom.value = next;
  panX.value = centerX - worldX * next;
  panY.value = centerY - worldY * next;
  scheduleViewportWrite();
}

function fitAll(): void {
  const rect = viewport.value?.getBoundingClientRect();
  if (!rect || nodes.value.length === 0) return;
  const bounds = graphBounds();
  const next = clamp(
    Math.min((rect.width - 72) / bounds.width, (rect.height - 72) / bounds.height),
    MIN_ZOOM,
    1.05
  );
  zoom.value = next;
  panX.value = (rect.width - bounds.width * next) / 2 - bounds.x * next;
  panY.value = (rect.height - bounds.height * next) / 2 - bounds.y * next;
  scheduleViewportWrite();
}

function focusNode(node: WorkflowNode): void {
  const rect = viewport.value?.getBoundingClientRect();
  if (!rect) return;
  panX.value = rect.width / 2 - (node.x + NODE_WIDTH / 2) * zoom.value;
  panY.value = rect.height / 2 - (node.y + NODE_HEIGHT / 2) * zoom.value;
  scheduleViewportWrite();
}

function graphBounds(): { x: number; y: number; width: number; height: number } {
  const minX = Math.min(...nodes.value.map((node) => node.x));
  const minY = Math.min(...nodes.value.map((node) => node.y));
  const maxX = Math.max(...nodes.value.map((node) => node.x + NODE_WIDTH));
  const maxY = Math.max(...nodes.value.map((node) => node.y + NODE_HEIGHT));
  return { x: minX, y: minY, width: Math.max(1, maxX - minX), height: Math.max(1, maxY - minY) };
}

function onCanvasKeydown(event: KeyboardEvent): void {
  const node = selectedNode.value;
  if (!node || node.extensionLocked || context.disabled.value) return;
  if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(event.key)) return;
  const amount = event.shiftKey || snapEnabled.value ? 20 : 4;
  const point = { x: node.x, y: node.y };
  if (event.key === "ArrowLeft") point.x -= amount;
  if (event.key === "ArrowRight") point.x += amount;
  if (event.key === "ArrowUp") point.y -= amount;
  if (event.key === "ArrowDown") point.y += amount;
  positions.value = { ...positions.value, [node.key]: point };
  persistNodePosition(node.index, point);
  event.preventDefault();
}

function isInsideNode(target: EventTarget | null): boolean {
  return target instanceof Element && Boolean(target.closest(".event-workflow-node"));
}

function clamp(value: number, minimum: number, maximum: number): number {
  return Math.max(minimum, Math.min(maximum, value));
}

function defaultWorkflowViewState(): WorkflowViewState {
  return {
    version: 1,
    viewportInitialized: false,
    zoom: 0.78,
    panX: 56,
    panY: 56,
    snapEnabled: true,
    positions: {},
    collapsed: {},
    connectionPorts: {}
  };
}

function hasStoredViewport(state: WorkflowViewState): boolean {
  return state.viewportInitialized;
}

function isWorkflowViewState(value: unknown): value is WorkflowViewState {
  if (!value || typeof value !== "object") return false;
  const candidate = value as Partial<WorkflowViewState>;
  return candidate.version === 1
    && typeof candidate.viewportInitialized === "boolean"
    && finiteNumber(candidate.zoom)
    && finiteNumber(candidate.panX)
    && finiteNumber(candidate.panY)
    && typeof candidate.snapEnabled === "boolean"
    && isPointRecord(candidate.positions)
    && isBooleanRecord(candidate.collapsed)
    && (candidate.connectionPorts === undefined || isWorkflowEdgePortsRecord(candidate.connectionPorts));
}

function finiteNumber(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

function isPointRecord(value: unknown): value is Readonly<Record<string, Point>> {
  if (!isBoundedViewStateRecord(value)) return false;
  return Object.values(value).every((point) =>
    Boolean(point)
    && typeof point === "object"
    && finiteNumber((point as Point).x)
    && finiteNumber((point as Point).y)
    && Math.abs((point as Point).x) <= 10_000_000
    && Math.abs((point as Point).y) <= 10_000_000
  );
}

function isBooleanRecord(value: unknown): value is Readonly<Record<string, boolean>> {
  if (!isBoundedViewStateRecord(value)) return false;
  return Object.values(value).every((entry) => typeof entry === "boolean");
}

function isWorkflowEdgePortsRecord(
  value: unknown
): value is Readonly<Record<string, WorkflowEdgePorts>> {
  if (!isBoundedViewStateRecord(value)) return false;
  return Object.values(value).every((entry) => {
    if (!entry || typeof entry !== "object") return false;
    const ports = entry as Partial<WorkflowEdgePorts>;
    return isWorkflowPortSide(ports.source) && isWorkflowPortSide(ports.target);
  });
}
</script>

<template>
  <section class="event-workflow-view" :class="{ 'is-fullscreen': isFullscreen }">
    <header class="event-workflow-toolbar">
      <div class="event-workflow-toolbar__title">
        <GitBranch :size="18" aria-hidden="true" />
        <div>
          <strong>{{ context.translate("events.view.workflow.title", {}, "事件工作流") }}</strong>
          <span>{{ context.translate("events.view.workflow.summary", { count: events.length }, `${events.length} 个事件`) }}</span>
        </div>
      </div>
      <div class="event-workflow-toolbar__controls">
        <button class="icon-button" type="button" :disabled="!events.length" :aria-label="context.translate('events.view.workflow.fit', {}, '适应画布')" :title="context.translate('events.view.workflow.fit', {}, '适应画布')" @click="fitAll"><Focus :size="17" /></button>
        <button class="icon-button" type="button" :disabled="context.disabled.value || !events.length" :aria-label="context.translate('events.view.workflow.auto-layout', {}, '自动布局')" :title="context.translate('events.view.workflow.auto-layout', {}, '自动布局')" @click="autoLayout"><LayoutGrid :size="17" /></button>
        <button class="icon-button" type="button" :disabled="context.disabled.value" :class="{ 'is-active': snapEnabled }" :aria-pressed="snapEnabled" :aria-label="context.translate('events.view.workflow.snap', {}, '吸附网格')" :title="context.translate('events.view.workflow.snap', {}, '吸附网格')" @click="toggleSnap"><Grid3X3 :size="17" /></button>
        <button class="icon-button" type="button" :disabled="zoom <= MIN_ZOOM" :aria-label="context.translate('events.view.workflow.zoom-out', {}, '缩小')" :title="context.translate('events.view.workflow.zoom-out', {}, '缩小')" @click="zoomBy(0.82)"><ZoomOut :size="17" /></button>
        <output class="event-workflow-zoom" aria-live="off">{{ zoomLabel }}</output>
        <button class="icon-button" type="button" :disabled="zoom >= MAX_ZOOM" :aria-label="context.translate('events.view.workflow.zoom-in', {}, '放大')" :title="context.translate('events.view.workflow.zoom-in', {}, '放大')" @click="zoomBy(1.22)"><ZoomIn :size="17" /></button>
        <button
          class="icon-button"
          type="button"
          :aria-pressed="isFullscreen"
          :aria-label="isFullscreen
            ? context.translate('events.view.workflow.exit-fullscreen', {}, '退出全屏工作流')
            : context.translate('events.view.workflow.fullscreen', {}, '全屏显示工作流')"
          :title="isFullscreen
            ? context.translate('events.view.workflow.exit-fullscreen-hint', {}, '退出全屏（Esc）')
            : context.translate('events.view.workflow.fullscreen', {}, '全屏显示工作流')"
          @click="setFullscreen(!isFullscreen)"
        >
          <Minimize2 v-if="isFullscreen" :size="17" aria-hidden="true" />
          <Maximize2 v-else :size="17" aria-hidden="true" />
        </button>
        <button class="button button--quiet" type="button" @click="context.activateView('list')"><List :size="16" />{{ context.translate("events.view.workflow.back-to-list", {}, "返回列表") }}</button>
      </div>
    </header>

    <div class="event-workflow-body">
      <div
        ref="viewport"
        class="event-workflow-canvas"
        tabindex="0"
        :aria-label="context.translate('events.view.workflow.canvas', {}, '事件工作流画布')"
        @pointerdown="startPan"
        @contextmenu.prevent.stop="openCanvasMenu"
        @wheel="onWheel"
        @keydown="onCanvasKeydown"
      >
        <div class="event-workflow-plane" :style="planeStyle">
          <svg class="event-workflow-edges" :viewBox="`0 0 ${planeSize.width} ${planeSize.height}`" aria-hidden="true">
            <defs>
              <marker id="event-workflow-arrow-parent" markerWidth="10" markerHeight="10" refX="8" refY="5" orient="auto" markerUnits="strokeWidth"><path d="M 0 0 L 10 5 L 0 10 z" /></marker>
              <marker id="event-workflow-arrow-next" markerWidth="10" markerHeight="10" refX="8" refY="5" orient="auto" markerUnits="strokeWidth"><path d="M 0 0 L 10 5 L 0 10 z" /></marker>
            </defs>
            <path
              v-for="edge in edges"
              :key="edge.id"
              :class="`is-${edge.kind}`"
              :d="edgePath(edge)"
              :marker-end="edge.kind === 'parent' ? 'url(#event-workflow-arrow-parent)' : 'url(#event-workflow-arrow-next)'"
            />
            <text
              v-for="edge in edges"
              :key="`label:${edge.id}`"
              class="event-workflow-edge-label"
              :x="edgeLabelPoint(edge).x"
              :y="edgeLabelPoint(edge).y"
              text-anchor="middle"
              dominant-baseline="middle"
            >{{ edgeLabel(edge) }}</text>
            <path
              v-if="connectionPreviewPath"
              class="is-preview"
              :d="connectionPreviewPath"
              marker-end="url(#event-workflow-arrow-parent)"
            />
          </svg>

          <article
            v-for="node in nodes"
            :key="node.key"
            class="event-workflow-node"
            :class="{
              'is-selected': selectedNode?.key === node.key,
              'is-disabled': node.disabled,
              'is-connection-target': connectionDragPreview?.targetKey === node.key,
              'has-error': issueCount(node, 'error') > 0,
              'has-warning': issueCount(node, 'warning') > 0
            }"
            :style="{ left: `${node.x}px`, top: `${node.y}px` }"
            :data-workflow-node-key="node.key"
            :aria-label="`${scenarioName}：${node.body}`"
            role="group"
            tabindex="0"
            @focus="selectNode(node)"
            @pointerdown.stop="startNodeDrag($event, node)"
            @contextmenu.prevent.stop="openCanvasMenu"
            @dblclick.stop.prevent="editNode(node)"
            @keydown.enter.self.stop.prevent="editNode(node)"
          >
            <button
              v-for="side in WORKFLOW_PORT_SIDES"
              :key="side"
              class="event-workflow-node__port"
              :class="[
                `is-${side}`,
                {
                  'is-target': connectionDragPreview?.targetKey === node.key
                    && connectionDragPreview?.targetSide === side,
                  'is-source': connectionDragPreview?.sourceKey === node.key
                    && connectionDragPreview?.sourceSide === side
                }
              ]"
              type="button"
              :data-workflow-port-side="side"
              :disabled="context.disabled.value || node.extensionLocked || !node.id"
              :aria-label="`从事件${portSideLabel(side)}拖出前置关系`"
              :title="`从${portSideLabel(side)}拖动，将此事件设为目标事件的前置事件`"
              @pointerdown.stop="startConnection($event, node, side)"
              @click.stop.prevent
            />
            <header>
              <Move :size="15" aria-hidden="true" />
              <strong>{{ scenarioName }}</strong>
              <button
                type="button"
                class="event-workflow-node__edit"
                :aria-label="context.translate('events.view.workflow.edit-details', {}, '编辑详情')"
                :title="context.translate('events.view.workflow.edit-details', {}, '编辑详情')"
                @pointerdown.stop
                @click.stop="editNode(node)"
              >
                <Pencil :size="14" aria-hidden="true" />
              </button>
            </header>
            <div class="event-workflow-node__content" :class="{ 'has-image': node.imageAsset }">
              <EventSequenceThumbnail
                v-if="node.imageAsset"
                :asset="node.imageAsset"
                :import-id="context.importId.value"
                :revision="context.revision.value"
                :alt="node.body"
              />
              <p>{{ node.body }}</p>
            </div>
          </article>

          <div v-if="!nodes.length" class="event-workflow-empty">
            <GitBranch :size="25" aria-hidden="true" />
            <span>{{ context.translate("events.view.workflow.empty", {}, "当前剧本还没有事件。") }}</span>
          </div>
        </div>
      </div>
    </div>

    <div class="event-workflow-facts" role="status">
      <span v-if="!diagnostics.issues.length" class="event-workflow-valid">
        <CircleCheck :size="15" aria-hidden="true" />
        {{ context.translate("events.view.workflow.valid", {}, "依赖校验通过") }}
      </span>
      <div class="event-workflow-issue-actions">
        <button
          type="button"
          class="event-workflow-issue-summary is-error"
          :disabled="diagnostics.errors === 0"
          aria-haspopup="dialog"
          @click="openIssuesDialog('error')"
        >
          <AlertTriangle :size="15" aria-hidden="true" />
          {{ context.translate("events.view.workflow.error-count", { count: diagnostics.errors }, `${diagnostics.errors} 个错误`) }}
        </button>
        <button
          type="button"
          class="event-workflow-issue-summary is-warning"
          :disabled="diagnostics.warnings === 0"
          aria-haspopup="dialog"
          @click="openIssuesDialog('warning')"
        >
          <AlertTriangle :size="15" aria-hidden="true" />
          {{ context.translate("events.view.workflow.warning-count", { count: diagnostics.warnings }, `${diagnostics.warnings} 个提醒`) }}
        </button>
      </div>
    </div>
  </section>

  <Teleport to="body">
    <div
      v-if="canvasMenu"
      class="event-workflow-context-menu"
      :style="{ left: `${canvasMenu.x}px`, top: `${canvasMenu.y}px` }"
      role="menu"
      @pointerdown.stop
      @contextmenu.prevent
    >
      <button type="button" role="menuitem" :disabled="context.disabled.value" @click="addWorkflowEvent">
        <Plus :size="16" aria-hidden="true" />
        新增事件
      </button>
    </div>
  </Teleport>

  <Teleport to="body">
    <div v-if="issuesDialogOpen" class="event-workflow-issues-backdrop" @mousedown.self="closeIssuesDialog">
      <section
        ref="issuesDialog"
        class="event-workflow-issues-dialog glass-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="event-workflow-issues-title"
        @keydown="trapIssuesFocus"
        @keydown.esc.prevent.stop="closeIssuesDialog"
      >
        <header>
          <div>
            <p class="eyebrow">{{ scenarioName }}</p>
            <h2 id="event-workflow-issues-title">{{ context.translate("events.view.workflow.issues-dialog-title", {}, "工作流错误与提醒") }}</h2>
          </div>
          <button ref="issuesCloseButton" class="icon-button" type="button" :aria-label="context.translate('events.common.close', {}, '关闭')" :title="context.translate('events.common.close', {}, '关闭')" @click="closeIssuesDialog"><X :size="18" /></button>
        </header>
        <div class="event-workflow-filter" role="group" :aria-label="context.translate('events.view.workflow.issue-filter', {}, '诊断筛选')">
          <button type="button" :class="{ 'is-active': issueLevel === 'all' }" @click="issueLevel = 'all'">{{ context.translate("events.view.workflow.filter-all", {}, "全部") }}</button>
          <button type="button" :class="{ 'is-active': issueLevel === 'error' }" @click="issueLevel = 'error'">{{ context.translate("events.view.workflow.filter-errors", {}, "错误") }}</button>
          <button type="button" :class="{ 'is-active': issueLevel === 'warning' }" @click="issueLevel = 'warning'">{{ context.translate("events.view.workflow.filter-warnings", {}, "提醒") }}</button>
        </div>
        <div class="event-workflow-issue-list">
          <button
            v-for="(issue, index) in visibleIssues"
            :key="`${issue.eventIndex}:${issue.code}:${index}`"
            type="button"
            :class="`is-${issue.level}`"
            @click="selectIssue(issue)"
          >
            <span>{{ String(issue.eventIndex + 1).padStart(2, "0") }}</span>
            <div><strong>{{ issueMessage(issue) }}</strong><small>{{ nodes[issue.eventIndex]?.body }}</small></div>
          </button>
          <p v-if="!visibleIssues.length" class="event-workflow-issues-empty">
            {{ context.translate("events.view.workflow.no-issues", {}, "没有匹配的诊断") }}
          </p>
        </div>
      </section>
    </div>
  </Teleport>

  <Teleport to="body">
    <div v-if="pendingConnection" class="event-workflow-connection-backdrop" @mousedown.self="closeConnectionDialog">
      <section
        ref="connectionDialog"
        class="event-workflow-connection-dialog glass-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="event-workflow-connection-title"
        @keydown="trapConnectionFocus"
        @keydown.esc.prevent.stop="closeConnectionDialog"
      >
        <header>
          <div>
            <p class="eyebrow">{{ scenarioName }}</p>
            <h2 id="event-workflow-connection-title">设置前置事件</h2>
          </div>
          <button class="icon-button" type="button" aria-label="关闭" title="关闭" @click="closeConnectionDialog"><X :size="18" /></button>
        </header>
        <div class="event-workflow-connection-route" aria-label="前置事件连接方向">
          <strong>{{ pendingConnectionSource?.body }}</strong>
          <ArrowRight :size="18" aria-hidden="true" />
          <strong>{{ pendingConnectionTarget?.body }}</strong>
        </div>
        <p v-if="connectionError" class="event-workflow-connection-error" role="alert">{{ connectionError }}</p>
        <p v-else>箭尾事件将作为箭头所指事件的前置事件。</p>
        <footer>
          <button class="button button--quiet" type="button" @click="closeConnectionDialog">取消</button>
          <button ref="connectionConfirmButton" class="button button--primary" type="button" :disabled="Boolean(connectionError)" @click="commitConnection"><Check :size="16" />设为前置事件</button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>
