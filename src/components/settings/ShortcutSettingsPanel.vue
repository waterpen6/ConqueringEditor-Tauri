<script setup lang="ts">
import { Download, Keyboard, RotateCcw, Search, Upload, X } from "@lucide/vue";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  bindingFromKeyboardEvent,
  bindingFromWheelEvent,
  appendShortcutSearchCondition,
  canonicalizeInputBinding,
  canonicalizeSearchBinding,
  createShortcutSearchKeyCapture,
  editorCommandRegistry,
  matchesShortcutSearchCondition,
  normalizeShortcutSearchPart,
  normalizeShortcutSearchParts,
  normalizeShortcutSearchText,
  removeShortcutSearchCondition,
  searchShortcutRecords,
  shortcutBindingDisplayValues,
  shortcutSearchTerms,
  type EditorCommandId,
  type InputBinding,
  type KeybindingDescriptor,
  type ShortcutSearchCondition
} from "../../commands";
import { useInputBindingLabel } from "../../composables/use-input-binding-label";
import { commandErrorMessage } from "../../i18n/command-error";
import { appLogger } from "../../services/app-logger";
import {
  chooseAndReadKeybindingProfile,
  chooseAndWriteKeybindingProfile
} from "../../services/keybinding-profile-io";
import { isTauriRuntime } from "../../services/tauri-client";
import { useKeybindingStore } from "../../stores/keybindings";
import { useLocaleStore } from "../../stores/locale";

interface ShortcutRow {
  id: EditorCommandId;
  label: string;
  description: string;
  keywords: readonly string[];
  descriptor: KeybindingDescriptor;
  effectiveBindings: readonly InputBinding[];
  contextLabel: string;
  effectiveLabel: string;
  defaultLabel: string;
}

interface SearchBindingCondition extends ShortcutSearchCondition {
  label: string;
}

interface BindingDisplayPart {
  canonical: string;
  label: string;
}

interface PresentedConflict {
  binding: InputBinding;
  commandIds: readonly EditorCommandId[];
  contexts: readonly string[];
  key: string;
}

const locale = useLocaleStore();
const keybindings = useKeybindingStore();
const bindingLabel = useInputBindingLabel();
const shortcutQuery = ref("");
const shortcutSearchInput = ref<HTMLInputElement | null>(null);
const searchBindings = ref<SearchBindingCondition[]>([]);
const recentSearchBindings = computed(() => [...searchBindings.value].reverse());
const searchKeyCapture = createShortcutSearchKeyCapture();
const shortcutSearchActive = computed(() => isShortcutSearchQuery());
const recordingCommandId = ref<EditorCommandId | null>(null);
const recordingError = ref("");
const profileBusy = ref(false);
const profileFeedback = ref("");
const profileFeedbackKind = ref<"error" | "success">("success");
const profileConflicts = ref<PresentedConflict[]>([]);
const nativeRuntime = isTauriRuntime();
let recordingListenersAttached = false;
let inputCaptureRegistration: { dispose(): boolean } | null = null;

keybindings.initializeKeybindings();

const shortcutRows = computed<ShortcutRow[]>(() => {
  void editorCommandRegistry.revision.value;
  void keybindings.registryRevision;
  void locale.registryRevision;
  const descriptors = new Map(keybindings.bindings.map((item) => [item.commandId, item]));
  const rows = editorCommandRegistry.list().flatMap((command) => {
    const descriptor = descriptors.get(command.id);
    if (!descriptor) return [];
    const effectiveBindings = descriptor.effectiveBindings;
    const contextLabel = localizedContext(descriptor.context);
    return [{
      id: command.id,
      label: command.labelKey ? locale.t(command.labelKey, {}, command.label) : command.label,
      description: command.descriptionKey
        ? locale.t(command.descriptionKey, {}, command.description ?? "")
        : (command.description ?? ""),
      keywords: [
        ...(command.keywords ?? []),
        contextLabel,
        ...(effectiveBindings.length === 0 ? [locale.t("settings.shortcuts.unassigned")] : [])
      ],
      descriptor,
      effectiveBindings,
      contextLabel,
      effectiveLabel:
        effectiveBindings.map(bindingLabel).join(", ") ||
        locale.t("settings.shortcuts.unassigned"),
      defaultLabel:
        descriptor.defaultBindings.map(bindingLabel).join(", ") ||
        locale.t("settings.shortcuts.unassigned")
    }];
  });
  return [...searchShortcutRecords(rows, shortcutQuery.value, searchBindings.value, {
    locale: locale.locale,
    modifierLabel: locale.t("input.mod"),
    bindingLabel,
    canonicalizeBinding: canonicalizeSearchBinding,
    canonicalizeInputBinding
  })];
});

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

function addSearchBinding(binding: string, kind: SearchBindingCondition["kind"]): void {
  const canonical = kind === "modifier"
    ? binding
    : canonicalizeSearchBinding(binding);
  if (!canonical) return;
  searchBindings.value = [...appendShortcutSearchCondition(
    searchBindings.value,
    canonical,
    kind,
    kind === "binding" ? bindingLabel(canonical) : modifierLabel(canonical)
  )] as SearchBindingCondition[];
}

function modifierLabel(binding: string): string {
  return binding
    .split("+")
    .map((part) => part === "Mod" ? locale.t("input.mod") : part)
    .join(" + ");
}

function removeSearchBinding(key: string): void {
  searchBindings.value = [...removeShortcutSearchCondition(searchBindings.value, key)] as SearchBindingCondition[];
}

function clearSearchBindings(): void {
  searchBindings.value = [];
  resetSearchCapture();
}

function isShortcutSearchQuery(): boolean {
  if (searchBindings.value.length > 0) return true;
  const normalized = normalizeShortcutSearchText(shortcutQuery.value, locale.locale);
  if (normalized.includes("+")) return true;
  return shortcutSearchTerms(shortcutQuery.value, locale.locale).some((term) =>
    normalizeShortcutSearchPart(term, {
      locale: locale.locale,
      modifierLabel: locale.t("input.mod"),
      canonicalizeBinding: canonicalizeSearchBinding,
      canonicalizeInputBinding
    }) !== null
  );
}

function onSearchInput(event: Event): void {
  if (event.target instanceof HTMLInputElement && event.target.value === "") {
    clearSearchBindings();
  }
}

function onSearchWindowBlur(): void {
  resetSearchCapture();
}

function onSearchVisibilityChange(): void {
  if (document.hidden) resetSearchCapture();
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
  const normalizedQuery = normalizeShortcutSearchText(shortcutQuery.value, locale.locale).trim();
  const textBinding = canonicalizeSearchBinding(shortcutQuery.value);
  if (textBinding && normalizeShortcutSearchText(textBinding, locale.locale) === normalizedBinding) return true;
  if (shortcutBindingDisplayValues(binding, {
    locale: locale.locale,
    modifierLabel: locale.t("input.mod"),
    bindingLabel,
    canonicalizeBinding: canonicalizeSearchBinding,
    canonicalizeInputBinding
  }).slice(0, 2).includes(normalizedQuery)) return true;
  if (searchBindings.value.some((condition) => condition.kind === "binding"
    && matchesShortcutSearchCondition(binding, condition, locale.locale))) return true;
  if (searchBindings.value.some((condition) => condition.kind === "modifier"
    && normalizeShortcutSearchText(condition.binding, locale.locale)
      .split("+")
      .includes(normalizedPart))) return true;
  const terms = shortcutSearchTerms(shortcutQuery.value, locale.locale);
  return terms.some((term) => normalizeShortcutSearchParts(term, {
    locale: locale.locale,
    modifierLabel: locale.t("input.mod"),
    canonicalizeBinding: canonicalizeSearchBinding,
    canonicalizeInputBinding
  }).includes(normalizedPart) || displayBindingPartMatches(part, term));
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

function highlightText(value: string): string {
  const terms = shortcutSearchTerms(shortcutQuery.value, locale.locale);
  if (terms.length === 0) return escapeHtml(value);
  const pattern = [...terms]
    .sort((left, right) => right.length - left.length)
    .map(escapeRegExp)
    .join("|");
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

watch(recordingCommandId, (commandId) => {
  if (commandId) attachRecordingListeners();
  else detachRecordingListeners();
});
watch(shortcutQuery, (value) => {
  if (value === "" && searchBindings.value.length > 0) clearSearchBindings();
});

onBeforeUnmount(detachRecordingListeners);

onMounted(() => {
  window.addEventListener("blur", onSearchWindowBlur);
  document.addEventListener("visibilitychange", onSearchVisibilityChange);
});

onBeforeUnmount(() => {
  window.removeEventListener("blur", onSearchWindowBlur);
  document.removeEventListener("visibilitychange", onSearchVisibilityChange);
});

function startRecording(commandId: EditorCommandId): void {
  recordingError.value = "";
  recordingCommandId.value = commandId;
}

function cancelRecording(): void {
  recordingCommandId.value = null;
  recordingError.value = "";
}

function clearBinding(commandId: EditorCommandId): void {
  recordingError.value = "";
  keybindings.setBinding(commandId, null);
  if (recordingCommandId.value === commandId) cancelRecording();
}

function resetBinding(commandId: EditorCommandId): void {
  recordingError.value = "";
  keybindings.resetBinding(commandId);
  if (recordingCommandId.value === commandId) cancelRecording();
}

function resetAllBindings(): void {
  recordingError.value = "";
  keybindings.resetAllBindings();
  cancelRecording();
}

function onRecordingKeydown(event: KeyboardEvent): void {
  if (!recordingCommandId.value || isShortcutSearchTarget(event.target)) return;
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopImmediatePropagation();
    cancelRecording();
    return;
  }
  if ((event.key === "Backspace" || event.key === "Delete") && !hasModifier(event)) {
    event.preventDefault();
    event.stopImmediatePropagation();
    clearBinding(recordingCommandId.value);
    return;
  }
  const binding = bindingFromKeyboardEvent(event);
  if (!binding) return;
  event.preventDefault();
  event.stopImmediatePropagation();
  commitBinding(binding);
}

function onRecordingWheel(event: WheelEvent): void {
  if (!recordingCommandId.value || isShortcutSearchTarget(event.target)) return;
  const binding = bindingFromWheelEvent(event);
  if (!binding) return;
  event.preventDefault();
  event.stopImmediatePropagation();
  commitBinding(binding);
}

function commitBinding(binding: InputBinding): void {
  const commandId = recordingCommandId.value;
  if (!commandId) return;
  const result = keybindings.setBinding(commandId, binding);
  if (result.accepted) {
    cancelRecording();
    return;
  }
  if (result.conflictWith?.length) {
    recordingError.value = result.conflictWith
      .map((conflictId) => describeRecordingConflict(conflictId))
      .join("；");
  } else {
    recordingError.value = result.reason ?? locale.t("settings.shortcuts.invalid");
  }
}

function describeRecordingConflict(commandId: EditorCommandId): string {
  const command = editorCommandRegistry.get(commandId);
  const label = command?.labelKey
    ? locale.t(command.labelKey, {}, command.label)
    : (command?.label ?? commandId);
  return locale.t("settings.shortcuts.conflict", {
    command: label,
    context: localizedContext(contextForCommand(commandId))
  });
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

function conflictFor(descriptor: KeybindingDescriptor): string {
  const conflicts = keybindings.conflicts.filter((item) =>
    item.commandIds.includes(descriptor.commandId)
  );
  if (conflicts.length === 0) return "";
  const commandIds = new Set<EditorCommandId>();
  for (const conflict of conflicts) {
    for (const commandId of conflict.commandIds) {
      if (commandId !== descriptor.commandId) commandIds.add(commandId);
    }
  }
  return locale.t("settings.shortcuts.conflict-many", {
    commands: [...commandIds].sort().map(describeCommand).join("; ")
  });
}

function describeCommand(commandId: EditorCommandId): string {
  const command = editorCommandRegistry.get(commandId);
  const label = command?.labelKey
    ? locale.t(command.labelKey, {}, command.label)
    : (command?.label ?? commandId);
  return `${label} (${localizedContext(contextForCommand(commandId))})`;
}

function presentConflicts(
  conflicts: readonly { binding: InputBinding; context: string; commandIds: readonly EditorCommandId[] }[]
): PresentedConflict[] {
  const groups = new Map<string, {
    binding: InputBinding;
    commandIds: readonly EditorCommandId[];
    contexts: Set<string>;
  }>();
  for (const conflict of conflicts) {
    const commandIds = [...conflict.commandIds].sort();
    const key = `${conflict.binding}\u0000${commandIds.join("\u0000")}`;
    const current = groups.get(key);
    if (current) current.contexts.add(conflict.context);
    else groups.set(key, {
      binding: conflict.binding,
      commandIds,
      contexts: new Set([conflict.context])
    });
  }
  return [...groups.entries()].map(([key, conflict]) => ({
    binding: conflict.binding,
    commandIds: conflict.commandIds,
    contexts: [...conflict.contexts].sort(),
    key
  }));
}

async function exportProfile(): Promise<void> {
  if (!nativeRuntime || profileBusy.value) return;
  profileBusy.value = true;
  profileFeedback.value = "";
  profileConflicts.value = [];
  try {
    const path = await chooseAndWriteKeybindingProfile(keybindings.exportProfile());
    if (!path) return;
    profileFeedbackKind.value = "success";
    profileFeedback.value = locale.t("settings.shortcuts.export-success", { path });
    appLogger.audit("keybindings", "快捷键配置已导出", { path });
  } catch (error) {
    profileFeedbackKind.value = "error";
    profileFeedback.value = locale.t("settings.shortcuts.profile-failed", {
      message: locale.localizeMessage(commandErrorMessage(error))
    });
    appLogger.error("keybindings", "快捷键配置导出失败", error);
  } finally {
    profileBusy.value = false;
  }
}

async function importProfile(): Promise<void> {
  if (!nativeRuntime || profileBusy.value) return;
  profileBusy.value = true;
  profileFeedback.value = "";
  profileConflicts.value = [];
  try {
    const profile = await chooseAndReadKeybindingProfile();
    if (!profile) return;
    const result = keybindings.importProfile(profile.contents);
    if (!result.accepted) {
      profileFeedbackKind.value = "error";
      profileConflicts.value = presentConflicts(result.conflicts);
      profileFeedback.value = result.conflicts.length > 0
        ? locale.t("settings.shortcuts.import-conflicts", {
            count: profileConflicts.value.length
          })
        : (result.reason ?? locale.t("settings.shortcuts.invalid"));
      appLogger.warn("keybindings", "快捷键配置导入被拒绝", {
        conflicts: result.conflicts,
        path: profile.path,
        reason: result.reason
      });
      return;
    }
    profileFeedbackKind.value = "success";
    profileFeedback.value = result.unknownCommandIds.length > 0
      ? locale.t("settings.shortcuts.import-success-pending", {
          count: result.importedOverrideCount,
          pending: result.unknownCommandIds.join(", ")
        })
      : locale.t("settings.shortcuts.import-success", {
          count: result.importedOverrideCount
        });
    appLogger.audit("keybindings", "快捷键配置已导入", {
      importedOverrideCount: result.importedOverrideCount,
      path: profile.path,
      unknownCommandIds: result.unknownCommandIds
    });
  } catch (error) {
    profileFeedbackKind.value = "error";
    profileFeedback.value = locale.t("settings.shortcuts.profile-failed", {
      message: locale.localizeMessage(commandErrorMessage(error))
    });
    appLogger.error("keybindings", "快捷键配置导入失败", error);
  } finally {
    profileBusy.value = false;
  }
}

function contextForCommand(commandId: EditorCommandId): string {
  return keybindings.bindings.find((binding) => binding.commandId === commandId)?.context
    ?? "global";
}

function localizedContext(context: string): string {
  if (context === "global") return locale.t("settings.shortcuts.context.global");
  if (context === "map:context-menu") return locale.t("settings.shortcuts.context.map-menu");
  if (context.startsWith("module:")) {
    return locale.t("settings.shortcuts.context.module", { module: context.slice(7) });
  }
  return context;
}
</script>

<template>
  <div class="settings-panel-content settings-panel-content--shortcuts">
    <div class="shortcut-toolbar">
      <label>
        <Search :size="18" aria-hidden="true" />
        <span class="visually-hidden">{{ locale.t("settings.shortcuts.search") }}</span>
        <input
          ref="shortcutSearchInput"
          v-model="shortcutQuery"
          type="search"
          data-shortcut-search="true"
          :placeholder="locale.t('settings.shortcuts.search')"
          @keydown="onSearchKeydown"
          @keyup="onSearchKeyup"
          @wheel="onSearchWheel"
          @blur="resetSearchCapture"
          @search="onSearchInput"
        />
      </label>
      <div v-if="searchBindings.length > 0 || shortcutQuery" class="shortcut-search-conditions">
        <button
          v-for="condition in recentSearchBindings"
          :key="condition.key"
          class="shortcut-search-condition"
          type="button"
          :aria-label="`${locale.t('settings.shortcuts.remove-search')}: ${condition.label}`"
          @click="removeSearchBinding(condition.key)"
        >
          <kbd>{{ condition.label }}</kbd>
          <X :size="14" aria-hidden="true" />
        </button>
        <button
          v-if="searchBindings.length > 0 || shortcutQuery"
          class="settings-icon-button shortcut-search-clear"
          type="button"
          :aria-label="locale.t('settings.shortcuts.clear-search')"
          :title="locale.t('settings.shortcuts.clear-search')"
          @click="shortcutQuery = ''; clearSearchBindings()"
        >
          <X :size="16" aria-hidden="true" />
        </button>
      </div>
      <div class="shortcut-profile-actions">
        <button
          class="button button--quiet"
          type="button"
          :disabled="profileBusy || !nativeRuntime"
          @click="importProfile"
        >
          <Upload :size="17" aria-hidden="true" />
          <span>{{ locale.t("settings.shortcuts.import") }}</span>
        </button>
        <button
          class="button button--quiet"
          type="button"
          :disabled="profileBusy || !nativeRuntime"
          @click="exportProfile"
        >
          <Download :size="17" aria-hidden="true" />
          <span>{{ locale.t("settings.shortcuts.export") }}</span>
        </button>
        <button
          class="button button--quiet shortcut-reset-all"
          type="button"
          :disabled="!keybindings.hasOverrides || profileBusy"
          :aria-label="locale.t('settings.shortcuts.reset-all')"
          :title="locale.t('settings.shortcuts.reset-all.description')"
          @click="resetAllBindings"
        >
          <RotateCcw :size="17" aria-hidden="true" />
          <span>{{ locale.t("settings.shortcuts.reset-all") }}</span>
        </button>
      </div>
    </div>

    <p class="shortcut-help">{{ locale.t("settings.shortcuts.help") }}</p>

    <p
      v-if="profileFeedback"
      class="shortcut-profile-feedback"
      :class="{ 'is-error': profileFeedbackKind === 'error' }"
      :role="profileFeedbackKind === 'error' ? 'alert' : 'status'"
    >
      {{ profileFeedback }}
    </p>
    <ul v-if="profileConflicts.length > 0" class="shortcut-import-conflicts" role="alert">
      <li v-for="conflict in profileConflicts" :key="conflict.key">
        <kbd>{{ bindingLabel(conflict.binding) }}</kbd>
        <span>
          {{ conflict.commandIds.map(describeCommand).join("; ") }}
        </span>
        <small>
          {{ conflict.contexts.map(localizedContext).join(" / ") }}
        </small>
      </li>
    </ul>

    <p v-if="recordingError" class="shortcut-error" role="alert">{{ recordingError }}</p>
    <ul class="shortcut-table" :aria-label="locale.t('settings.shortcuts')">
      <li v-for="row in shortcutRows" :key="row.id" class="shortcut-row">
        <div class="shortcut-command-copy">
          <strong v-html="highlightText(row.label)"></strong>
          <code>{{ row.id }}</code>
          <small v-if="row.description" v-html="highlightText(row.description)"></small>
          <small>{{ locale.t("settings.shortcuts.context", { context: row.contextLabel }) }}</small>
          <small>{{ locale.t("settings.shortcuts.default") }}: {{ row.defaultLabel }}</small>
        </div>
        <div class="shortcut-binding" :class="{ 'has-conflict': conflictFor(row.descriptor) }">
          <template v-if="row.descriptor.effectiveBindings.length > 0">
            <span v-for="binding in row.descriptor.effectiveBindings" :key="binding" class="shortcut-binding__item">
              <template v-for="(part, partIndex) in formatBinding(binding)" :key="`${binding}-${partIndex}`">
                <kbd :class="{ 'is-match': isBindingPartHighlighted(binding, part) }">{{ part.label }}</kbd>
                <span v-if="partIndex < formatBinding(binding).length - 1" class="shortcut-binding__separator">+</span>
              </template>
            </span>
          </template>
          <kbd v-else>{{ row.effectiveLabel }}</kbd>
          <span v-if="conflictFor(row.descriptor)" role="alert">{{ conflictFor(row.descriptor) }}</span>
        </div>
        <div class="shortcut-actions">
          <button
            class="button button--quiet shortcut-record-button"
            type="button"
            :aria-pressed="recordingCommandId === row.id"
            :aria-label="`${locale.t('settings.shortcuts.record')}: ${row.label}. ${locale.t('settings.shortcuts.binding', { binding: row.effectiveLabel })}`"
            @click="recordingCommandId === row.id ? cancelRecording() : startRecording(row.id)"
          >
            <Keyboard :size="17" aria-hidden="true" />
            <span>{{ recordingCommandId === row.id ? locale.t("settings.shortcuts.recording") : locale.t("settings.shortcuts.record") }}</span>
          </button>
          <button
            class="settings-icon-button"
            type="button"
            :aria-label="locale.t('settings.shortcuts.clear')"
            :title="locale.t('settings.shortcuts.clear')"
            @click="clearBinding(row.id)"
          >
            <X :size="17" aria-hidden="true" />
          </button>
          <button
            class="settings-icon-button"
            type="button"
            :disabled="row.descriptor.override === undefined"
            :aria-label="locale.t('settings.shortcuts.reset')"
            :title="locale.t('settings.shortcuts.reset')"
            @click="resetBinding(row.id)"
          >
            <RotateCcw :size="17" aria-hidden="true" />
          </button>
        </div>
      </li>
      <li v-if="shortcutRows.length === 0" class="empty-state">
        {{ shortcutSearchActive
          ? locale.t(
              "settings.shortcuts.unbound",
              {},
              locale.locale === "en-US" ? "No command is bound to this shortcut" : "没有命令绑定此快捷键"
            )
          : locale.t("settings.shortcuts.empty") }}
      </li>
    </ul>
  </div>
</template>
