<script setup lang="ts">
import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  reactive,
  ref,
  watch,
  type Component
} from "vue";
import { Command, Keyboard, RotateCcw, Search, Trash2, X } from "@lucide/vue";
import {
  bindingFromKeyboardEvent,
  bindingFromWheelEvent,
  appendShortcutSearchCondition,
  canonicalizeInputBinding,
  canonicalizeSearchBinding,
  createShortcutSearchKeyCapture,
  editorCommandRegistry,
  editorKeybindingRegistry,
  matchesShortcutSearchCondition,
  normalizeShortcutSearchPart,
  normalizeShortcutSearchParts,
  normalizeShortcutSearchText,
  removeShortcutSearchCondition,
  runShortcutMenuAction,
  searchShortcutRecords,
  shortcutBindingDisplayValues,
  shortcutSearchTerms,
  type EditorCommandId,
  type InputBinding,
  type ShortcutSearchCondition,
  type ShortcutSearchOptions
} from "../commands";
import { useDialogFocus } from "../composables/use-dialog-focus";
import { useEditorCommandRuntime } from "../composables/use-editor-command-runtime";
import { useInputBindingLabel } from "../composables/use-input-binding-label";
import { useKeybindingStore } from "../stores/keybindings";
import { useLocaleStore } from "../stores/locale";
import { useShellStore } from "../stores/shell";
import { useWorkspaceStore } from "../stores/workspace";

const workspace = useWorkspaceStore();
const shell = useShellStore();
const locale = useLocaleStore();
const runtime = useEditorCommandRuntime();
const bindingLabel = useInputBindingLabel();
const keybindings = useKeybindingStore();
const query = ref("");
const searchBindings = ref<PaletteSearchBinding[]>([]);
const recentSearchBindings = computed(() => [...searchBindings.value].reverse());
const searchKeyCapture = createShortcutSearchKeyCapture();
const shortcutSearchActive = computed(() => isShortcutSearchQuery());
const searchInput = ref<HTMLInputElement | null>(null);
const palette = ref<HTMLElement | null>(null);
const { trapFocus } = useDialogFocus(palette, () => searchInput.value);

interface PaletteAction {
  id: string;
  label: string;
  description: string;
  bindings: readonly InputBinding[];
  effectiveBindings: readonly InputBinding[];
  keywords: readonly string[];
  conflict?: string;
  icon: Component;
  disabled: boolean;
  run(): void | Promise<void>;
}

interface PaletteSearchBinding extends ShortcutSearchCondition {
  label: string;
}

interface BindingDisplayPart {
  canonical: string;
  label: string;
}

const shortcutMenu = ref<HTMLElement | null>(null);
const shortcutTarget = ref<PaletteAction | null>(null);
const shortcutPosition = reactive({ left: "8px", top: "8px" });
const shortcutError = ref("");
const recordingCommandId = ref<EditorCommandId | null>(null);
const recordingError = ref("");
const recordingCommandLabel = computed(() =>
  recordingCommandId.value ? commandLabel(recordingCommandId.value) : ""
);
let recordingListenersAttached = false;
let inputCaptureRegistration: { dispose(): boolean } | null = null;
let shortcutTrigger: HTMLButtonElement | null = null;
let shortcutMenuRequest = 0;
const pendingShortcutMenuActions = new Set<number>();
const staleShortcutMenuActions = new Set<number>();
const shortcutMenuActionRevisions = new Map<number, number>();
const ignoredShortcutMenuRevisions = new Set<number>();

keybindings.initializeKeybindings();

const actions = computed<PaletteAction[]>(() => {
  void editorCommandRegistry.revision.value;
  void editorKeybindingRegistry.revision.value;
  void locale.registryRevision;
  const terms = shortcutSearchTerms(query.value, locale.locale);
  const hasQuery = terms.length > 0 || searchBindings.value.length > 0;
  const searchAllCommands = isShortcutSearchQuery();
  const conflictCommands = new Map<EditorCommandId, Set<EditorCommandId>>();
  for (const conflict of editorKeybindingRegistry.listConflicts()) {
    for (const commandId of conflict.commandIds) {
      const others = conflictCommands.get(commandId) ?? new Set<EditorCommandId>();
      conflict.commandIds
        .filter((candidate) => candidate !== commandId)
        .forEach((candidate) => others.add(candidate));
      conflictCommands.set(commandId, others);
    }
  }
  const conflictLabels = new Map<EditorCommandId, string>(
    [...conflictCommands.entries()].map(([commandId, commandIds]) => [
      commandId,
      locale.t("command-palette.shortcut.conflict", {
        commands: [...commandIds].sort().map(commandLabel).join(locale.locale === "en-US" ? ", " : "、")
      })
    ])
  );
  const items: PaletteAction[] = editorCommandRegistry
    .list()
    .filter((command) => searchAllCommands || command.isVisible?.(runtime) !== false)
    .map((command) => {
      const bindings = editorKeybindingRegistry.get(command.id)?.effectiveBindings ?? [];
      const visible = command.isVisible?.(runtime) !== false;
      return {
        id: command.id,
        label: command.labelKey ? locale.t(command.labelKey, {}, command.label) : command.label,
        description: command.descriptionKey
          ? locale.t(command.descriptionKey, {}, command.description ?? "")
          : (command.description ?? ""),
        bindings,
        effectiveBindings: bindings,
        keywords: command.keywords ?? [],
        conflict: conflictLabels.get(command.id),
        icon: command.icon ?? Command,
        disabled: !visible || command.isEnabled?.(runtime) === false,
        run: async () => {
          await editorCommandRegistry.execute(command.id, runtime);
        }
      };
    });

  return hasQuery
    ? [...searchShortcutRecords(items, query.value, searchBindings.value, shortcutSearchOptions())]
    : items;
});

const shortcutDescriptor = computed(() => {
  void keybindings.registryRevision;
  const commandId = shortcutTarget.value?.id;
  return commandId ? editorKeybindingRegistry.get(commandId) ?? null : null;
});

const shortcutBindingText = computed(() =>
  shortcutDescriptor.value?.effectiveBindings.map(bindingLabel).join(", ")
  || locale.t("command-palette.shortcut.unassigned")
);

async function execute(action: PaletteAction): Promise<void> {
  if (action.disabled) return;
  closeShortcutMenu(false, false);
  shell.closeCommandPalette();
  try {
    await action.run();
  } catch (error) {
    workspace.errorMessage = error instanceof Error ? error.message : String(error);
  }
}

function openShortcutMenu(event: MouseEvent, action: PaletteAction): void {
  cancelRecording();
  const request = ++shortcutMenuRequest;
  invalidateShortcutMenuActions();
  shortcutTrigger = event.currentTarget instanceof HTMLButtonElement
    ? event.currentTarget
    : null;
  shortcutTarget.value = action;
  shortcutError.value = "";
  const anchor = event.currentTarget instanceof HTMLElement
    ? event.currentTarget.getBoundingClientRect()
    : null;
  const clientX = event.clientX || anchor?.right || 8;
  const clientY = event.clientY || anchor?.bottom || 8;
  shortcutPosition.left = `${clientX}px`;
  shortcutPosition.top = `${clientY}px`;
  void nextTick(() => {
    if (request !== shortcutMenuRequest || shortcutTarget.value?.id !== action.id) return;
    const menu = shortcutMenu.value;
    if (!menu) return;
    const margin = 8;
    const maximumLeft = Math.max(margin, window.innerWidth - menu.offsetWidth - margin);
    const maximumTop = Math.max(margin, window.innerHeight - menu.offsetHeight - margin);
    shortcutPosition.left = `${Math.min(maximumLeft, Math.max(margin, clientX))}px`;
    shortcutPosition.top = `${Math.min(maximumTop, Math.max(margin, clientY))}px`;
    menu.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
  });
}

function closeShortcutMenu(preserveRecording = false, restoreFocus = true): void {
  const closeRequest = ++shortcutMenuRequest;
  invalidateShortcutMenuActions();
  const trigger = shortcutTrigger;
  if (!preserveRecording) cancelRecording();
  shortcutTarget.value = null;
  shortcutError.value = "";
  shortcutTrigger = null;
  if (restoreFocus && trigger?.isConnected) {
    void nextTick(() => {
      if (closeRequest !== shortcutMenuRequest || shortcutTarget.value) return;
      trigger.focus();
    });
  }
}

function invalidateShortcutMenuActions(): void {
  for (const request of pendingShortcutMenuActions) staleShortcutMenuActions.add(request);
  pendingShortcutMenuActions.clear();
}

function startRecording(): void {
  const commandId = shortcutTarget.value?.id;
  if (!commandId) {
    closeShortcutMenu();
    return;
  }
  shortcutError.value = "";
  recordingError.value = "";
  recordingCommandId.value = commandId;
  closeShortcutMenu(true);
}

function cancelRecording(): void {
  recordingCommandId.value = null;
  shortcutError.value = "";
  recordingError.value = "";
}

function clearShortcut(): void {
  const commandId = shortcutTarget.value?.id ?? recordingCommandId.value;
  if (!commandId) {
    closeShortcutMenu();
    return;
  }
  const request = shortcutMenuRequest;
  runCurrentShortcutMenuAction(request,
    () => {
      const result = keybindings.setBinding(commandId, null);
      if (!result.accepted) {
        throw new Error(result.reason ?? locale.t("settings.shortcuts.invalid"));
      }
    },
    (error) => {
      workspace.errorMessage = errorMessage(error);
    }
  );
}

function resetShortcut(): void {
  const commandId = shortcutTarget.value?.id;
  if (!commandId) {
    closeShortcutMenu();
    return;
  }
  const request = shortcutMenuRequest;
  runCurrentShortcutMenuAction(request,
    () => { keybindings.resetBinding(commandId); },
    (error) => {
      workspace.errorMessage = errorMessage(error);
    }
  );
}

function onRecordingKeydown(event: KeyboardEvent): void {
  if (!recordingCommandId.value || isShortcutSearchTarget(event.target)) return;
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopImmediatePropagation();
    closeShortcutMenu();
    return;
  }
  if ((event.key === "Backspace" || event.key === "Delete") && !hasModifier(event)) {
    event.preventDefault();
    event.stopImmediatePropagation();
    clearShortcut();
    return;
  }
  const binding = bindingFromKeyboardEvent(event);
  if (!binding) return;
  event.preventDefault();
  event.stopImmediatePropagation();
  commitShortcut(binding);
}

function onRecordingWheel(event: WheelEvent): void {
  if (!recordingCommandId.value || isShortcutSearchTarget(event.target)) return;
  const binding = bindingFromWheelEvent(event);
  if (!binding) return;
  event.preventDefault();
  event.stopImmediatePropagation();
  commitShortcut(binding);
}

function commitShortcut(binding: InputBinding): void {
  const commandId = recordingCommandId.value;
  if (!commandId) return;
  const request = shortcutMenuRequest;
  runCurrentShortcutMenuAction(request,
    () => {
      const result = keybindings.setBinding(commandId, binding);
      if (!result.accepted) {
        const message = result.conflictWith?.length
          ? locale.t("command-palette.shortcut.conflict", {
              commands: result.conflictWith.map(commandLabel).join("、")
            })
            : (result.reason ?? locale.t("settings.shortcuts.invalid"));
        throw new Error(message);
      }
      cancelRecording();
    },
    (error) => {
      const message = errorMessage(error);
      recordingError.value = message;
      workspace.errorMessage = message;
    },
    true
  );
}

function runCurrentShortcutMenuAction(
  request: number,
  action: () => void | Promise<void>,
  reportError: (error: unknown) => void,
  preserveRecording = false
): void {
  pendingShortcutMenuActions.add(request);
  shortcutMenuActionRevisions.set(request, keybindings.registryRevision);
  runShortcutMenuAction(
    action,
    () => {
      const startRevision = shortcutMenuActionRevisions.get(request);
      const endRevision = keybindings.registryRevision;
      if (startRevision !== undefined && startRevision !== endRevision) {
        ignoredShortcutMenuRevisions.add(endRevision);
      }
      shortcutMenuActionRevisions.delete(request);
      pendingShortcutMenuActions.delete(request);
      staleShortcutMenuActions.delete(request);
      closeShortcutMenuIfCurrent(request, preserveRecording);
    },
    reportError
  );
}

function closeShortcutMenuIfCurrent(request: number, preserveRecording = false): void {
  if (request !== shortcutMenuRequest) return;
  closeShortcutMenu(preserveRecording);
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function commandLabel(commandId: EditorCommandId): string {
  const command = editorCommandRegistry.get(commandId);
  return command?.labelKey
    ? locale.t(command.labelKey, {}, command.label)
    : (command?.label ?? commandId);
}

function attachRecordingListeners(): void {
  if (recordingListenersAttached) return;
  inputCaptureRegistration = keybindings.beginInputCapture();
  window.addEventListener("keydown", onRecordingKeydown, true);
  window.addEventListener("wheel", onRecordingWheel, { capture: true, passive: false });
  recordingListenersAttached = true;
}

function detachRecordingListeners(): void {
  if (!recordingListenersAttached) return;
  window.removeEventListener("keydown", onRecordingKeydown, true);
  window.removeEventListener("wheel", onRecordingWheel, true);
  inputCaptureRegistration?.dispose();
  inputCaptureRegistration = null;
  recordingListenersAttached = false;
}

function hasModifier(event: KeyboardEvent): boolean {
  return event.ctrlKey || event.metaKey || event.altKey || event.shiftKey;
}

function isShortcutSearchTarget(target: EventTarget | null): boolean {
  return target instanceof Element && Boolean(target.closest("[data-shortcut-search]"));
}

function onDocumentPointerDown(event: PointerEvent): void {
  if (shortcutMenu.value?.contains(event.target as Node)) return;
  closeShortcutMenu(false, false);
}

function onDocumentFocusIn(event: FocusEvent): void {
  if (!shortcutTarget.value) return;
  const target = event.target as Node | null;
  if (target && (shortcutMenu.value?.contains(target) || palette.value?.contains(target))) return;
  closeShortcutMenu(false, false);
}

function onWindowMenuClose(): void {
  resetSearchCapture();
  closeShortcutMenu(false, false);
}

function onDocumentVisibilityChange(): void {
  if (!document.hidden) return;
  resetSearchCapture();
  closeShortcutMenu(false, false);
}

function onEscape(): void {
  if (shortcutTarget.value) closeShortcutMenu();
  else shell.closeCommandPalette();
}

function focusAction(index: number): void {
  const buttons = actionButtons();
  if (buttons.length === 0) return;
  buttons[Math.max(0, Math.min(index, buttons.length - 1))]?.focus();
}

function onListKeydown(event: KeyboardEvent): void {
  const buttons = actionButtons();
  if (buttons.length === 0) return;
  const row = (event.target as HTMLElement).closest(".command-row");
  const currentButton = row?.querySelector<HTMLButtonElement>(".command-row__execute") ?? null;
  const current = currentButton ? buttons.indexOf(currentButton) : -1;
  if (event.key === "ArrowDown") {
    event.preventDefault();
    buttons[(current + 1 + buttons.length) % buttons.length]?.focus();
  } else if (event.key === "ArrowUp") {
    event.preventDefault();
    buttons[(current - 1 + buttons.length) % buttons.length]?.focus();
  } else if (event.key === "Home") {
    event.preventDefault();
    buttons[0]?.focus();
  } else if (event.key === "End") {
    event.preventDefault();
    buttons.at(-1)?.focus();
  }
}

function actionButtons(): HTMLButtonElement[] {
  return [...(
    palette.value?.querySelectorAll<HTMLButtonElement>(".command-row__execute") ?? []
  )];
}

function onSearchKeydown(event: KeyboardEvent): void {
  const result = searchKeyCapture.keydown(event);
  if (!result.handled && !result.binding) return;
  if (result.preventDefault) event.preventDefault();
  event.stopPropagation();
  event.stopImmediatePropagation();
  if (result.binding && result.kind) addSearchBinding(result.binding, result.kind);
}

function onSearchKeyup(event: KeyboardEvent): void {
  const result = searchKeyCapture.keyup(event);
  if (!result.handled && !result.binding) return;
  if (result.preventDefault) event.preventDefault();
  event.stopPropagation();
  event.stopImmediatePropagation();
  if (result.binding && result.kind) addSearchBinding(result.binding, result.kind);
}

function onSearchWheel(event: WheelEvent): void {
  const binding = bindingFromWheelEvent(event);
  if (!binding) return;
  event.preventDefault();
  event.stopPropagation();
  event.stopImmediatePropagation();
  searchKeyCapture.reset();
  addSearchBinding(binding, "binding");
}

function resetSearchCapture(): void {
  searchKeyCapture.reset();
}

function addSearchBinding(binding: string, kind: PaletteSearchBinding["kind"]): void {
  const canonical = kind === "modifier"
    ? binding
    : canonicalizeSearchBinding(binding);
  if (!canonical) return;
  searchBindings.value = [...appendShortcutSearchCondition(
    searchBindings.value,
    canonical,
    kind,
    kind === "binding" ? bindingLabel(canonical) : modifierLabel(canonical)
  )] as PaletteSearchBinding[];
}

function removeSearchBinding(key: string): void {
  searchBindings.value = [...removeShortcutSearchCondition(searchBindings.value, key)] as PaletteSearchBinding[];
}

function clearSearchBindings(): void {
  searchBindings.value = [];
  resetSearchCapture();
}

function onSearchInput(event: Event): void {
  if (event.target instanceof HTMLInputElement && event.target.value === "") {
    clearSearchBindings();
  }
}

function isShortcutSearchQuery(): boolean {
  if (searchBindings.value.length > 0) return true;
  const normalized = normalizeShortcutSearchText(query.value, locale.locale);
  if (normalized.includes("+")) return true;
  return shortcutSearchTerms(query.value, locale.locale).some((term) =>
    normalizeShortcutSearchPart(term, shortcutSearchOptions()) !== null
  );
}

function modifierLabel(binding: string): string {
  return binding
    .split("+")
    .map((part) => part === "Mod" ? locale.t("input.mod") : part)
    .join(" + ");
}

function formatBinding(binding: InputBinding): BindingDisplayPart[] {
  const canonicalParts = canonicalizeInputBinding(binding).split("+");
  const displayParts = bindingLabel(binding).split(/\s+\+\s+/);
  return canonicalParts.map((canonical, index) => ({
    canonical,
    label: displayParts[index] ?? canonical
  }));
}

function isBindingPartHighlighted(binding: InputBinding, part: BindingDisplayPart): boolean {
  const normalizedPart = normalizeShortcutSearchText(part.canonical, locale.locale);
  const normalizedBinding = normalizeShortcutSearchText(binding, locale.locale);
  const normalizedQuery = normalizeShortcutSearchText(query.value, locale.locale).trim();
  const textBinding = canonicalizeSearchBinding(query.value);
  if (textBinding && normalizeShortcutSearchText(textBinding, locale.locale) === normalizedBinding) {
    return true;
  }
  if (shortcutBindingDisplayValues(binding, shortcutSearchOptions())
    .slice(0, 2)
    .includes(normalizedQuery)) return true;
  if (searchBindings.value.some((condition) => condition.kind === "binding"
    && matchesShortcutSearchCondition(binding, condition, locale.locale))) {
    return true;
  }
  if (searchBindings.value.some((condition) => condition.kind === "modifier"
    && normalizeShortcutSearchText(condition.binding, locale.locale)
      .split("+")
      .includes(normalizedPart))) {
    return true;
  }
  return shortcutSearchTerms(query.value, locale.locale).some((term) =>
    normalizeShortcutSearchParts(term, shortcutSearchOptions()).includes(normalizedPart)
    || displayBindingPartMatches(part, term)
  );
}

function displayBindingPartMatches(part: BindingDisplayPart, term: string): boolean {
  const normalizedTerm = normalizeShortcutSearchText(term, locale.locale).trim();
  if (!normalizedTerm || normalizedTerm.includes("+")) return false;
  const display = part.canonical === "Mod"
    ? locale.t("input.mod")
    : part.canonical === "Alt" || part.canonical === "Shift"
      ? part.canonical
      : part.label;
  const normalizedCanonical = normalizeShortcutSearchText(part.canonical, locale.locale).trim();
  const normalizedDisplay = normalizeShortcutSearchText(display, locale.locale).trim();
  return normalizedCanonical === normalizedTerm
    || normalizedDisplay === normalizedTerm
    || normalizedDisplay.replace(/\s+/g, "") === normalizedTerm;
}

function shortcutSearchOptions(): ShortcutSearchOptions {
  return {
    locale: locale.locale,
    modifierLabel: locale.t("input.mod"),
    bindingLabel,
    canonicalizeBinding: canonicalizeSearchBinding,
    canonicalizeInputBinding
  };
}

function highlightText(value: string): string {
  const terms = shortcutSearchTerms(query.value, locale.locale);
  if (terms.length === 0) return escapeHtml(value);
  const pattern = [...terms].sort((left, right) => right.length - left.length).map(escapeRegExp).join("|");
  return value
    .split(new RegExp(`(${pattern})`, "ig"))
    .map((part, index) => index % 2 === 1
      ? `<mark>${escapeHtml(part)}</mark>`
      : escapeHtml(part))
    .join("");
}

function escapeHtml(value: string): string {
  return value.replace(/[&<>\"']/g, (character) => ({
    "&": "&amp;",
    "<": "&lt;",
    ">": "&gt;",
    '\"': "&quot;",
    "'": "&#39;"
  }[character] ?? character));
}

function escapeRegExp(value: string): string {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

watch(query, () => {
  closeShortcutMenu(false, false);
  if (query.value === "" && searchBindings.value.length > 0) clearSearchBindings();
  void nextTick(() => searchInput.value?.focus());
});
watch(() => shell.activeModuleId, () => {
  closeShortcutMenu(false, false);
});
watch(() => keybindings.registryRevision, (revision) => {
  if (ignoredShortcutMenuRevisions.delete(revision)) return;
  if (!shortcutTarget.value && !recordingCommandId.value) return;
  if (pendingShortcutMenuActions.size > 0 || staleShortcutMenuActions.size > 0) return;
  closeShortcutMenu(false, false);
});
watch(recordingCommandId, (commandId) => {
  if (commandId) attachRecordingListeners();
  else detachRecordingListeners();
});

onMounted(() => {
  document.addEventListener("pointerdown", onDocumentPointerDown, true);
  document.addEventListener("focusin", onDocumentFocusIn, true);
  document.addEventListener("visibilitychange", onDocumentVisibilityChange);
  window.addEventListener("blur", onWindowMenuClose);
  window.addEventListener("resize", onWindowMenuClose);
  void nextTick(() => searchInput.value?.focus());
});

onBeforeUnmount(() => {
  document.removeEventListener("pointerdown", onDocumentPointerDown, true);
  document.removeEventListener("focusin", onDocumentFocusIn, true);
  document.removeEventListener("visibilitychange", onDocumentVisibilityChange);
  window.removeEventListener("blur", onWindowMenuClose);
  window.removeEventListener("resize", onWindowMenuClose);
  detachRecordingListeners();
});
</script>

<template>
  <div class="modal-backdrop" role="presentation" @mousedown.self="shell.closeCommandPalette">
    <section
      ref="palette"
      class="command-palette glass-modal"
      role="dialog"
      aria-modal="true"
      aria-labelledby="command-title"
      tabindex="-1"
      @keydown="trapFocus"
      @keydown.esc.stop.prevent="onEscape"
    >
      <header>
        <Command :size="20" aria-hidden="true" />
        <h2 id="command-title">{{ locale.t("command-palette.title") }}</h2>
        <kbd>Esc</kbd>
      </header>
      <label class="command-search">
        <Search :size="18" aria-hidden="true" />
        <span class="visually-hidden">{{ locale.t("command-palette.search") }}</span>
        <input
          ref="searchInput"
          v-model="query"
          type="search"
          data-shortcut-search="true"
          :placeholder="locale.t('command-palette.placeholder')"
          @keydown.down.prevent="focusAction(0)"
          @keydown="onSearchKeydown"
          @keyup="onSearchKeyup"
          @wheel="onSearchWheel"
          @blur="resetSearchCapture"
          @search="onSearchInput"
        />
      </label>
      <div v-if="searchBindings.length > 0 || query" class="command-search-conditions">
        <button
          v-for="condition in recentSearchBindings"
          :key="condition.key"
          type="button"
          :aria-label="`${locale.t('settings.shortcuts.remove-search')}: ${condition.label}`"
          @click="removeSearchBinding(condition.key)"
        >
          <kbd>{{ condition.label }}</kbd>
          <X :size="14" aria-hidden="true" />
        </button>
        <button
          v-if="searchBindings.length > 0 || query"
          type="button"
          :aria-label="locale.t('settings.shortcuts.clear-search')"
          :title="locale.t('settings.shortcuts.clear-search')"
          @click="query = ''; clearSearchBindings()"
        >
          <X :size="15" aria-hidden="true" />
        </button>
      </div>
      <div v-if="recordingCommandId" class="command-shortcut-recording" role="status" aria-live="polite">
        <Keyboard :size="16" aria-hidden="true" />
        <span>
          <strong>{{ recordingCommandLabel }}</strong>
          {{ locale.t("command-palette.shortcut.recording") }}
          <small v-if="recordingError" role="alert">{{ recordingError }}</small>
        </span>
        <button
          type="button"
          :aria-label="locale.t('settings.shortcuts.cancel')"
          :title="locale.t('settings.shortcuts.cancel')"
          @click="cancelRecording"
        >
          <X :size="15" aria-hidden="true" />
        </button>
      </div>
      <div class="command-list" :aria-label="locale.t('command-palette.available')" @keydown="onListKeydown">
        <div
          v-for="action in actions"
          :key="action.id"
          class="command-row"
        >
          <button
            class="command-row__execute"
            type="button"
            :aria-disabled="action.disabled ? 'true' : undefined"
            @click="execute(action)"
            @contextmenu.prevent.stop="openShortcutMenu($event, action)"
          >
            <component :is="action.icon" :size="18" aria-hidden="true" />
            <span class="command-row__copy">
              <strong v-html="highlightText(action.label)"></strong>
              <small v-if="action.description" v-html="highlightText(action.description)"></small>
              <small v-if="action.conflict" class="command-row__conflict" role="alert">{{ action.conflict }}</small>
            </span>
            <span v-if="action.bindings.length > 0" class="command-row__shortcuts">
              <span
                v-for="binding in action.bindings"
                :key="binding"
                class="command-row__shortcut-binding"
              >
                <template v-for="(part, partIndex) in formatBinding(binding)" :key="`${binding}-${partIndex}`">
                  <kbd :class="{ 'is-match': isBindingPartHighlighted(binding, part) }">{{ part.label }}</kbd>
                  <span v-if="partIndex < formatBinding(binding).length - 1" class="command-row__shortcut-separator">+</span>
                </template>
              </span>
            </span>
          </button>
          <button
            class="command-row__shortcut"
            type="button"
            :aria-label="locale.t('command-palette.shortcut.menu', { command: action.label })"
            :title="locale.t('command-palette.shortcut.menu', { command: action.label })"
            @click.stop="openShortcutMenu($event, action)"
            @contextmenu.prevent.stop="openShortcutMenu($event, action)"
          >
            <Keyboard :size="17" aria-hidden="true" />
          </button>
        </div>
        <p v-if="!actions.length" class="empty-state">
          {{ shortcutSearchActive
            ? locale.t(
                "command-palette.shortcut.unbound",
                {},
                locale.locale === "en-US" ? "No command is bound to this shortcut" : "没有命令绑定此快捷键"
              )
            : locale.t("command-palette.empty") }}
        </p>
      </div>
    </section>
    <Teleport to="body">
      <div
        v-if="shortcutTarget"
        ref="shortcutMenu"
        class="command-shortcut-menu glass-modal"
        role="menu"
        :aria-label="locale.t('command-palette.shortcut.menu', { command: shortcutTarget.label })"
        :style="shortcutPosition"
        @contextmenu.prevent
        @keydown.esc.stop.prevent="onEscape"
      >
        <header>
          <strong>{{ shortcutTarget.label }}</strong>
          <span>
            {{ locale.t("command-palette.shortcut.current") }}
            <kbd>{{ shortcutBindingText }}</kbd>
          </span>
        </header>
        <button
          type="button"
          role="menuitem"
          :class="{ 'is-recording': recordingCommandId === shortcutTarget.id }"
          @click="startRecording"
        >
          <Keyboard :size="17" aria-hidden="true" />
          <span>
            {{ locale.t(recordingCommandId === shortcutTarget.id
              ? "command-palette.shortcut.recording"
              : "command-palette.shortcut.record") }}
          </span>
        </button>
        <button
          type="button"
          role="menuitem"
          :disabled="!shortcutDescriptor?.effectiveBindings.length"
          @click="clearShortcut"
        >
          <Trash2 :size="17" aria-hidden="true" />
          <span>{{ locale.t("command-palette.shortcut.clear") }}</span>
        </button>
        <button
          type="button"
          role="menuitem"
          :disabled="shortcutDescriptor?.override === undefined"
          @click="resetShortcut"
        >
          <RotateCcw :size="17" aria-hidden="true" />
          <span>{{ locale.t("command-palette.shortcut.reset") }}</span>
        </button>
        <p v-if="shortcutError" role="alert">{{ shortcutError }}</p>
      </div>
    </Teleport>
  </div>
</template>
