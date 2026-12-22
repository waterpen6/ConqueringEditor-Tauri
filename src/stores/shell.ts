import { computed, ref, shallowRef, watch } from "vue";
import { defineStore } from "pinia";
import { useWorkspaceStore } from "./workspace";
import type { EditorModuleNavigationTarget } from "../commands/contracts";
import { extensionRuntimeDiagnostics } from "../extension-diagnostics";
import { editorModuleRegistry, type ModuleId } from "../modules";
import { syncNativeWindowTheme } from "../services/native-window-theme";
import {
  freezeWorkspaceLeaveGuardSnapshots,
  sameWorkspaceLeaveGuardSnapshots,
  workspaceLeaveGuardRegistry,
  type WorkspaceLeaveGuardEvaluation,
  type WorkspaceLeaveGuardSnapshot
} from "../workspace-leave-guards";

type Theme = "light" | "dark";
export type ShellRegion = "navigation" | "inspector" | "toolbar" | "status";

interface ShellRegionSizeLimit {
  readonly initial: number;
  readonly min: number;
  readonly max: number;
  readonly storageKey: string;
}

export const SHELL_REGION_SIZE_LIMITS: Readonly<Record<ShellRegion, ShellRegionSizeLimit>> =
  Object.freeze({
    navigation: Object.freeze({
      initial: 184,
      min: 160,
      max: 320,
      storageKey: "conquering-editor.shell.navigation-width-compact"
    }),
    inspector: Object.freeze({
      initial: 320,
      min: 280,
      max: 640,
      storageKey: "conquering-editor.shell.inspector-width"
    }),
    toolbar: Object.freeze({
      initial: 64,
      min: 56,
      max: 168,
      storageKey: "conquering-editor.shell.toolbar-height"
    }),
    status: Object.freeze({
      initial: 48,
      min: 40,
      max: 180,
      storageKey: "conquering-editor.shell.status-height"
    })
  });

export interface ModuleNavigationRequest {
  readonly sequence: number;
  readonly moduleId: ModuleId;
  readonly target: EditorModuleNavigationTarget;
}

export type PendingModuleTransitionGuard = WorkspaceLeaveGuardSnapshot;

export interface PendingModuleTransition {
  readonly sequence: number;
  readonly sourceModuleId: ModuleId;
  readonly targetModuleId: ModuleId;
  readonly target: EditorModuleNavigationTarget | null;
  readonly guards: readonly PendingModuleTransitionGuard[];
  readonly errors: readonly string[];
  readonly changedSincePrompt: boolean;
}

const THEME_STORAGE_KEY = "conquering-editor.theme";
const STARTUP_NOTICE_ACCEPTED_AT_KEY = "conquering-editor.startup-notice.v1.accepted-at";
const STARTUP_NOTICE_SUPPRESSION_MS = 30 * 24 * 60 * 60 * 1000;
const TRANSPARENCY_STORAGE_KEY = "conquering-editor.reduce-transparency";
const FONT_SCALE_STORAGE_KEY = "conquering-editor.font-scale-percent";
const NAVIGATION_COLLAPSED_STORAGE_KEY = "conquering-editor.shell.navigation-collapsed";
const INSPECTOR_COLLAPSED_STORAGE_KEY = "conquering-editor.shell.inspector-collapsed";
const TOOLBAR_COLLAPSED_STORAGE_KEY = "conquering-editor.shell.toolbar-collapsed";
const STATUS_DOCK_COLLAPSED_STORAGE_KEY = "conquering-editor.shell.status-collapsed";
export const MIN_FONT_SCALE_PERCENT = 85;
export const MAX_FONT_SCALE_PERCENT = 130;
export const FONT_SCALE_STEP_PERCENT = 5;
const NAVIGATION_DRAWER_MAX_WIDTH = 720;
const INSPECTOR_DRAWER_MAX_WIDTH = 1100;
const NAVIGATION_COMPACT_WIDTH = 64;

export const useShellStore = defineStore("shell", () => {
  const activeModuleId = ref<ModuleId>(preferredNavigationModuleId());
  const previousModuleId = ref<ModuleId | null>(null);
  const theme = ref<Theme>(readTheme());
  const reduceTransparency = ref(readBooleanPreference(TRANSPARENCY_STORAGE_KEY));
  const fontScalePercent = ref(readFontScale());
  const navigationCollapsed = ref(readBooleanPreference(NAVIGATION_COLLAPSED_STORAGE_KEY));
  const inspectorCollapsed = ref(readBooleanPreference(INSPECTOR_COLLAPSED_STORAGE_KEY));
  const toolbarCollapsed = ref(readBooleanPreference(TOOLBAR_COLLAPSED_STORAGE_KEY));
  const statusDockCollapsed = ref(readBooleanPreference(STATUS_DOCK_COLLAPSED_STORAGE_KEY));
  const navigationSize = ref(readRegionSize("navigation"));
  const inspectorSize = ref(readRegionSize("inspector"));
  const toolbarSize = ref(readRegionSize("toolbar"));
  const statusSize = ref(readRegionSize("status"));
  const autoReduceTransparency = ref(false);
  const commandPaletteOpen = ref(false);
  const globalSearchOpen = ref(false);
  const startupNoticeOpen = ref(!hasRecentStartupAgreement());
  const helpOpen = ref(false);
  const navigationOpen = ref(false);
  const inspectorOpen = ref(false);
  const navigationIsDrawer = ref(false);
  const inspectorIsDrawer = ref(false);
  const moduleNavigationRequest = shallowRef<ModuleNavigationRequest | null>(null);
  const pendingModuleTransition = shallowRef<PendingModuleTransition | null>(null);
  let moduleNavigationSequence = 0;
  let responsiveCleanup: (() => void) | null = null;
  let responsiveObserver: ResizeObserver | null = null;
  let activeRegionResize: {
    readonly region: ShellRegion;
    readonly originPointer: number;
    readonly originSize: number;
  } | null = null;

  const registryRevision = computed(() => editorModuleRegistry.revision.value);
  const activeModuleGeneration = computed(() => {
    void registryRevision.value;
    return editorModuleRegistry.getGeneration(activeModuleId.value);
  });
  const modules = computed(() => {
    void registryRevision.value;
    return editorModuleRegistry
      .list()
      .filter((module) => module.navigation !== false && Boolean(module.workspace));
  });
  const activeModule = computed(() => {
    void activeModuleGeneration.value;
    return editorModuleRegistry.get(activeModuleId.value) ?? null;
  });
  const hasInspector = computed(() => Boolean(activeModule.value?.inspector));
  const effectiveReduceTransparency = computed(
    () => reduceTransparency.value || autoReduceTransparency.value
  );
  const navigationInLayout = computed(
    () => !navigationIsDrawer.value
  );
  const inspectorInLayout = computed(
    () => hasInspector.value && !inspectorIsDrawer.value && !inspectorCollapsed.value
  );
  const renderNavigation = computed(
    () => true
  );
  const renderInspector = computed(
    () => hasInspector.value && (inspectorIsDrawer.value || !inspectorCollapsed.value)
  );
  const navigationExpanded = computed(() =>
    navigationIsDrawer.value ? navigationOpen.value : !navigationCollapsed.value
  );
  const inspectorExpanded = computed(() =>
    inspectorIsDrawer.value ? inspectorOpen.value : !inspectorCollapsed.value
  );
  const toolbarExpanded = computed(() => !toolbarCollapsed.value);
  const statusDockExpanded = computed(() => !statusDockCollapsed.value);
  const allRegionsCollapsed = computed(() =>
    (navigationIsDrawer.value ? !navigationOpen.value : navigationCollapsed.value)
    && (
      !hasInspector.value
      || (inspectorIsDrawer.value ? !inspectorOpen.value : inspectorCollapsed.value)
    )
    && toolbarCollapsed.value
    && statusDockCollapsed.value
  );
  const shellLayoutStyle = computed<Record<string, string>>(() => ({
    "--shell-navigation-width": `${
      !navigationIsDrawer.value && navigationCollapsed.value
        ? NAVIGATION_COMPACT_WIDTH
        : navigationSize.value
    }px`,
    "--shell-inspector-width": `${inspectorSize.value}px`,
    "--shell-toolbar-height": `${toolbarSize.value}px`,
    "--shell-status-height": `${statusSize.value}px`
  }));

  watch(registryRevision, () => {
    const current = editorModuleRegistry.get(activeModuleId.value);
    if (!current?.workspace || current.navigation === false) {
      activeModuleId.value = preferredNavigationModuleId();
      inspectorOpen.value = false;
      moduleNavigationRequest.value = null;
      pendingModuleTransition.value = null;
      return;
    }
    const pending = pendingModuleTransition.value;
    if (!pending) return;
    const target = editorModuleRegistry.get(pending.targetModuleId);
    if (!target?.workspace || target.navigation === false) {
      pendingModuleTransition.value = null;
    }
  });

  function initializeAppearance(): void {
    applyAppearance();
  }

  function initializeResponsiveLayout(): void {
    if (typeof window === "undefined" || responsiveCleanup) return;
    const root = document.querySelector<HTMLElement>(".app-root");
    const update = (containerWidth?: number) => {
      const width =
        containerWidth && containerWidth > 0
          ? containerWidth
          : root?.clientWidth || document.documentElement.clientWidth || window.innerWidth;
      const nextNavigationIsDrawer = width <= NAVIGATION_DRAWER_MAX_WIDTH;
      const nextInspectorIsDrawer = width <= INSPECTOR_DRAWER_MAX_WIDTH;
      if (
        nextNavigationIsDrawer !== navigationIsDrawer.value ||
        nextInspectorIsDrawer !== inspectorIsDrawer.value
      ) {
        closeTransientPanels();
      }
      navigationIsDrawer.value = nextNavigationIsDrawer;
      inspectorIsDrawer.value = nextInspectorIsDrawer;
    };
    const onWindowResize = () => update();
    window.addEventListener("resize", onWindowResize, { passive: true });
    if (root && typeof ResizeObserver !== "undefined") {
      responsiveObserver = new ResizeObserver((entries) => {
        update(entries[0]?.contentRect.width);
      });
      responsiveObserver.observe(root);
    }
    responsiveCleanup = () => {
      responsiveObserver?.disconnect();
      responsiveObserver = null;
      window.removeEventListener("resize", onWindowResize);
    };
    update();
  }

  function disposeResponsiveLayout(): void {
    responsiveCleanup?.();
    responsiveCleanup = null;
    endRegionResize(false);
  }

  function setAutoReduceTransparency(value: boolean): void {
    if (autoReduceTransparency.value === value) return;
    autoReduceTransparency.value = value;
    applyAppearance();
  }

  function activateModule(moduleId: ModuleId): boolean {
    return requestModuleTransition(moduleId, null);
  }

  function navigateToModule(
    moduleId: ModuleId,
    source: EditorModuleNavigationTarget
  ): boolean {
    let target: EditorModuleNavigationTarget | null;
    try {
      target = freezeNavigationTarget(source);
    } catch {
      return false;
    }
    return Boolean(target && requestModuleTransition(moduleId, target));
  }

  function returnToPreviousModule(): boolean {
    const target = previousModuleId.value;
    if (!target || target === activeModuleId.value) return false;
    return requestModuleTransition(target, null);
  }

  function resetModuleNavigationHistory(): void {
    previousModuleId.value = null;
  }

  function cancelPendingModuleTransition(): void {
    pendingModuleTransition.value = null;
  }

  function confirmPendingModuleTransition(): boolean {
    const pending = pendingModuleTransition.value;
    if (!pending) return false;
    if (activeModuleId.value !== pending.sourceModuleId) {
      pendingModuleTransition.value = null;
      return false;
    }
    const currentBlockers = workspaceLeaveGuardRegistry.listBlocking(pending.sourceModuleId);
    if (!sameWorkspaceLeaveGuardSnapshots(pending.guards, currentBlockers)) {
      pendingModuleTransition.value = freezePendingModuleTransition(
        pending,
        currentBlockers,
        [],
        true
      );
      return false;
    }
    const issues = workspaceLeaveGuardRegistry.discardBlocking(pending.sourceModuleId);
    for (const issue of issues) {
      extensionRuntimeDiagnostics.report({
        ownerId: issue.ownerId,
        contributionId: issue.contributionId,
        phase: "workspace-leave",
        reason: "failure",
        message: issue.message
      });
    }
    const remaining = workspaceLeaveGuardRegistry.listBlocking(pending.sourceModuleId);
    if (issues.length || remaining.length) {
      pendingModuleTransition.value = freezePendingModuleTransition(
        pending,
        remaining,
        issues.map((issue) => issue.message),
        false
      );
      return false;
    }
    pendingModuleTransition.value = null;
    return commitModuleTransition(pending.targetModuleId, pending.target);
  }

  function consumeModuleNavigation(moduleId: ModuleId, sequence: number): boolean {
    const current = moduleNavigationRequest.value;
    if (!current || current.moduleId !== moduleId || current.sequence !== sequence) return false;
    moduleNavigationRequest.value = null;
    return true;
  }

  function toggleTheme(): void {
    theme.value = theme.value === "dark" ? "light" : "dark";
    writePreference(THEME_STORAGE_KEY, theme.value);
    applyAppearance();
  }

  function toggleTransparency(): void {
    reduceTransparency.value = !reduceTransparency.value;
    writePreference(TRANSPARENCY_STORAGE_KEY, String(reduceTransparency.value));
    applyAppearance();
  }

  function openCommandPalette(): void {
    closeTransientPanels();
    globalSearchOpen.value = false;
    helpOpen.value = false;
    commandPaletteOpen.value = true;
  }

  function closeCommandPalette(): void {
    commandPaletteOpen.value = false;
  }

  function openGlobalSearch(): void {
    closeTransientPanels();
    commandPaletteOpen.value = false;
    helpOpen.value = false;
    globalSearchOpen.value = true;
  }

  function closeGlobalSearch(): void {
    globalSearchOpen.value = false;
  }

  function acceptStartupNotice(rememberForThirtyDays = false): void {
    if (rememberForThirtyDays) {
      writePreference(STARTUP_NOTICE_ACCEPTED_AT_KEY, String(Date.now()));
    }
    startupNoticeOpen.value = false;
  }

  function openHelp(): void {
    closeTransientPanels();
    commandPaletteOpen.value = false;
    globalSearchOpen.value = false;
    helpOpen.value = true;
  }

  function closeHelp(): void {
    helpOpen.value = false;
  }

  function toggleNavigation(): void {
    if (navigationIsDrawer.value) {
      navigationOpen.value = !navigationOpen.value;
      if (navigationOpen.value) inspectorOpen.value = false;
      return;
    }
    navigationCollapsed.value = !navigationCollapsed.value;
    writePreference(NAVIGATION_COLLAPSED_STORAGE_KEY, String(navigationCollapsed.value));
  }

  function toggleInspector(): void {
    if (!hasInspector.value) return;
    if (inspectorIsDrawer.value) {
      inspectorOpen.value = !inspectorOpen.value;
      if (inspectorOpen.value) navigationOpen.value = false;
      return;
    }
    inspectorCollapsed.value = !inspectorCollapsed.value;
    writePreference(INSPECTOR_COLLAPSED_STORAGE_KEY, String(inspectorCollapsed.value));
  }

  function revealInspector(): void {
    if (!hasInspector.value) return;
    if (inspectorIsDrawer.value) {
      inspectorOpen.value = true;
      navigationOpen.value = false;
      return;
    }
    if (!inspectorCollapsed.value) return;
    inspectorCollapsed.value = false;
    writePreference(INSPECTOR_COLLAPSED_STORAGE_KEY, "false");
  }

  function toggleToolbar(): void {
    toolbarCollapsed.value = !toolbarCollapsed.value;
    writePreference(TOOLBAR_COLLAPSED_STORAGE_KEY, String(toolbarCollapsed.value));
  }

  function toggleStatusDock(): void {
    statusDockCollapsed.value = !statusDockCollapsed.value;
    writePreference(STATUS_DOCK_COLLAPSED_STORAGE_KEY, String(statusDockCollapsed.value));
  }

  function toggleAllRegions(): void {
    const expanded = allRegionsCollapsed.value;
    setRegionExpanded("navigation", expanded);
    setRegionExpanded("inspector", expanded);
    setRegionExpanded("toolbar", expanded);
    setRegionExpanded("status", expanded);
    navigationOpen.value = expanded && navigationIsDrawer.value;
    inspectorOpen.value = expanded && inspectorIsDrawer.value && hasInspector.value;
  }

  function setRegionExpanded(region: ShellRegion, expanded: boolean): void {
    const collapsed = !expanded;
    if (region === "navigation") {
      navigationCollapsed.value = collapsed;
      if (!expanded) navigationOpen.value = false;
      writePreference(NAVIGATION_COLLAPSED_STORAGE_KEY, String(collapsed));
    } else if (region === "inspector") {
      inspectorCollapsed.value = collapsed;
      if (!expanded) inspectorOpen.value = false;
      writePreference(INSPECTOR_COLLAPSED_STORAGE_KEY, String(collapsed));
    } else if (region === "toolbar") {
      toolbarCollapsed.value = collapsed;
      writePreference(TOOLBAR_COLLAPSED_STORAGE_KEY, String(collapsed));
    } else {
      statusDockCollapsed.value = collapsed;
      writePreference(STATUS_DOCK_COLLAPSED_STORAGE_KEY, String(collapsed));
    }
  }

  function regionSize(region: ShellRegion): number {
    if (region === "navigation") return navigationSize.value;
    if (region === "inspector") return inspectorSize.value;
    if (region === "toolbar") return toolbarSize.value;
    return statusSize.value;
  }

  function beginRegionResize(region: ShellRegion, event: PointerEvent): void {
    if (event.button !== 0 || typeof window === "undefined") return;
    event.preventDefault();
    endRegionResize(false);
    activeRegionResize = {
      region,
      originPointer: isHorizontalRegion(region) ? event.clientY : event.clientX,
      originSize: regionSize(region)
    };
    window.addEventListener("pointermove", updateRegionResize);
    window.addEventListener("pointerup", finishRegionResize, { once: true });
    window.addEventListener("pointercancel", cancelRegionResize, { once: true });
    document.documentElement.dataset.shellRegionResize = region;
  }

  function adjustRegionSize(region: ShellRegion, delta: number): void {
    setRegionSize(region, regionSize(region) + delta, true);
  }

  function resetRegionSize(region: ShellRegion): void {
    setRegionSize(region, SHELL_REGION_SIZE_LIMITS[region].initial, true);
  }

  function updateRegionResize(event: PointerEvent): void {
    const active = activeRegionResize;
    if (!active) return;
    const currentPointer = isHorizontalRegion(active.region) ? event.clientY : event.clientX;
    const direction = active.region === "inspector" || active.region === "status" ? -1 : 1;
    setRegionSize(
      active.region,
      active.originSize + (currentPointer - active.originPointer) * direction,
      false
    );
  }

  function finishRegionResize(): void {
    endRegionResize(true);
  }

  function cancelRegionResize(): void {
    endRegionResize(false);
  }

  function endRegionResize(persist: boolean): void {
    const active = activeRegionResize;
    if (typeof window !== "undefined") {
      window.removeEventListener("pointermove", updateRegionResize);
      window.removeEventListener("pointerup", finishRegionResize);
      window.removeEventListener("pointercancel", cancelRegionResize);
    }
    activeRegionResize = null;
    if (typeof document !== "undefined") {
      delete document.documentElement.dataset.shellRegionResize;
    }
    if (persist && active) persistRegionSize(active.region);
  }

  function setRegionSize(region: ShellRegion, value: number, persist: boolean): void {
    const limit = SHELL_REGION_SIZE_LIMITS[region];
    const normalized = Math.round(clamp(value, limit.min, limit.max));
    if (region === "navigation") navigationSize.value = normalized;
    else if (region === "inspector") inspectorSize.value = normalized;
    else if (region === "toolbar") toolbarSize.value = normalized;
    else statusSize.value = normalized;
    if (persist) persistRegionSize(region);
  }

  function persistRegionSize(region: ShellRegion): void {
    writePreference(SHELL_REGION_SIZE_LIMITS[region].storageKey, String(regionSize(region)));
  }

  function setFontScalePercent(value: number): void {
    const normalized = normalizeFontScale(value);
    if (fontScalePercent.value === normalized) return;
    fontScalePercent.value = normalized;
    writePreference(FONT_SCALE_STORAGE_KEY, String(normalized));
    applyAppearance();
  }

  function adjustFontScale(direction: -1 | 1): void {
    setFontScalePercent(fontScalePercent.value + direction * FONT_SCALE_STEP_PERCENT);
  }

  function resetFontScale(): void {
    setFontScalePercent(100);
  }

  function closeTransientPanels(): void {
    navigationOpen.value = false;
    inspectorOpen.value = false;
    globalSearchOpen.value = false;
    helpOpen.value = false;
  }

  function applyAppearance(): void {
    if (typeof document === "undefined") return;
    document.documentElement.dataset.theme = theme.value;
    const themeColor = document.defaultView
      ?.getComputedStyle(document.documentElement)
      .getPropertyValue("--surface-page")
      .trim();
    if (themeColor) {
      document.querySelector<HTMLMetaElement>('meta[name="theme-color"]')
        ?.setAttribute("content", themeColor);
    }
    document.documentElement.dataset.reduceTransparency = String(reduceTransparency.value);
    document.documentElement.dataset.autoReduceTransparency = String(
      autoReduceTransparency.value
    );
    document.documentElement.style.setProperty(
      "--ui-root-font-size",
      `${(16 * fontScalePercent.value) / 100}px`
    );
    syncNativeWindowTheme(theme.value, themeColor);
  }

  function requestModuleTransition(
    moduleId: ModuleId,
    target: EditorModuleNavigationTarget | null
  ): boolean {
    const module = editorModuleRegistry.get(moduleId);
    if (!module?.workspace || module.navigation === false || pendingModuleTransition.value) {
      return false;
    }
    if (moduleId === activeModuleId.value && target === null) {
      return commitModuleTransition(moduleId, target);
    }
    
    return commitModuleTransition(moduleId, target);
  }

  function commitModuleTransition(
    moduleId: ModuleId,
    target: EditorModuleNavigationTarget | null
  ): boolean {
    const module = editorModuleRegistry.get(moduleId);
    if (!module?.workspace || module.navigation === false) return false;
    if (moduleId !== activeModuleId.value) previousModuleId.value = activeModuleId.value;
    activeModuleId.value = moduleId;
    navigationOpen.value = false;
    inspectorOpen.value = false;
    if (!target) {
      moduleNavigationRequest.value = null;
      return true;
    }
    moduleNavigationSequence = moduleNavigationSequence >= Number.MAX_SAFE_INTEGER
      ? 1
      : moduleNavigationSequence + 1;
    moduleNavigationRequest.value = Object.freeze({
      sequence: moduleNavigationSequence,
      moduleId,
      target
    });
    return true;
  }

  return {
    activeModule,
    allRegionsCollapsed,
    activeModuleGeneration,
    activeModuleId,
    activateModule,
    acceptStartupNotice,
    consumeModuleNavigation,
    autoReduceTransparency,
    closeCommandPalette,
    closeGlobalSearch,
    closeHelp,
    closeTransientPanels,
    commandPaletteOpen,
    globalSearchOpen,
    helpOpen,
    disposeResponsiveLayout,
    effectiveReduceTransparency,
    fontScalePercent,
    hasInspector,
    initializeAppearance,
    initializeResponsiveLayout,
    inspectorOpen,
    inspectorCollapsed,
    inspectorExpanded,
    inspectorInLayout,
    inspectorIsDrawer,
    modules,
    moduleNavigationRequest,
    navigateToModule,
    pendingModuleTransition,
    cancelPendingModuleTransition,
    confirmPendingModuleTransition,
    navigationOpen,
    navigationCollapsed,
    navigationExpanded,
    navigationInLayout,
    navigationIsDrawer,
    openCommandPalette,
    openGlobalSearch,
    openHelp,
    reduceTransparency,
    resetModuleNavigationHistory,
    renderInspector,
    renderNavigation,
    returnToPreviousModule,
    shellLayoutStyle,
    registryRevision,
    theme,
    toolbarCollapsed,
    toolbarExpanded,
    statusDockCollapsed,
    statusDockExpanded,
    startupNoticeOpen,
    adjustFontScale,
    resetFontScale,
    revealInspector,
    setFontScalePercent,
    setAutoReduceTransparency,
    setRegionExpanded,
    regionSize,
    beginRegionResize,
    adjustRegionSize,
    resetRegionSize,
    toggleInspector,
    toggleNavigation,
    toggleStatusDock,
    toggleToolbar,
    toggleTheme,
    toggleTransparency,
    toggleAllRegions
  };
});

function freezePendingModuleTransition(
  source: PendingModuleTransition,
  guards: readonly WorkspaceLeaveGuardEvaluation[],
  errors: readonly string[],
  changedSincePrompt: boolean
): PendingModuleTransition {
  return Object.freeze({
    ...source,
    guards: freezeWorkspaceLeaveGuardSnapshots(guards),
    errors: Object.freeze([...errors]),
    changedSincePrompt
  });
}

function freezeNavigationTarget(
  source: EditorModuleNavigationTarget
): EditorModuleNavigationTarget | null {
  if (!source || !/^[a-z][a-z0-9-]{0,63}$/.test(source.kind)) return null;
  const entries = Object.entries(source.params ?? {});
  if (entries.length > 16) return null;
  const params: Record<string, string | number | boolean> = {};
  for (const [key, value] of entries) {
    if (!/^[a-z][a-zA-Z0-9]{0,47}$/.test(key)) return null;
    if (typeof value === "string") {
      if (value.length > 512) return null;
    } else if (typeof value === "number") {
      if (!Number.isFinite(value)) return null;
    } else if (typeof value !== "boolean") {
      return null;
    }
    params[key] = value;
  }
  return Object.freeze({
    kind: source.kind,
    params: Object.freeze(params)
  });
}

function preferredNavigationModuleId(): ModuleId {
  const modules = editorModuleRegistry
    .list()
    .filter((module) => module.navigation !== false && Boolean(module.workspace));
  return modules.find((module) => module.defaultWorkspace)?.id ?? modules[0]?.id ?? "";
}

function hasRecentStartupAgreement(): boolean {
  if (typeof localStorage === "undefined") return false;
  try {
    const acceptedAt = Number(localStorage.getItem(STARTUP_NOTICE_ACCEPTED_AT_KEY));
    const elapsed = Date.now() - acceptedAt;
    return Number.isFinite(acceptedAt) && acceptedAt > 0
      && elapsed >= 0 && elapsed < STARTUP_NOTICE_SUPPRESSION_MS;
  } catch {
    return false;
  }
}

function readTheme(): Theme {
  if (typeof localStorage === "undefined") return "dark";
  try {
    return localStorage.getItem(THEME_STORAGE_KEY) === "light" ? "light" : "dark";
  } catch {
    return "dark";
  }
}

function readBooleanPreference(key: string): boolean {
  if (typeof localStorage === "undefined") return false;
  try {
    return localStorage.getItem(key) === "true";
  } catch {
    return false;
  }
}

function writePreference(key: string, value: string): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(key, value);
  } catch {
    
  }
}

function readFontScale(): number {
  if (typeof localStorage === "undefined") return 100;
  try {
    return normalizeFontScale(Number(localStorage.getItem(FONT_SCALE_STORAGE_KEY) ?? 100));
  } catch {
    return 100;
  }
}

function normalizeFontScale(value: number): number {
  if (!Number.isFinite(value)) return 100;
  const stepped = Math.round(value / FONT_SCALE_STEP_PERCENT) * FONT_SCALE_STEP_PERCENT;
  return Math.min(MAX_FONT_SCALE_PERCENT, Math.max(MIN_FONT_SCALE_PERCENT, stepped));
}

function readRegionSize(region: ShellRegion): number {
  const limit = SHELL_REGION_SIZE_LIMITS[region];
  if (typeof localStorage === "undefined") return limit.initial;
  try {
    const stored = localStorage.getItem(limit.storageKey);
    return stored === null
      ? limit.initial
      : clamp(Number(stored), limit.min, limit.max, limit.initial);
  } catch {
    return limit.initial;
  }
}

function isHorizontalRegion(region: ShellRegion): boolean {
  return region === "toolbar" || region === "status";
}

function clamp(value: number, min: number, max: number, fallback = min): number {
  const normalized = Number.isFinite(value) ? value : fallback;
  return Math.min(max, Math.max(min, normalized));
}
