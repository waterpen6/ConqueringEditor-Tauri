import type { InputBinding } from "./contracts";

const MODIFIER_ORDER = ["Mod", "Alt", "Shift"] as const;
const MODIFIER_LOOKUP = new Map(MODIFIER_ORDER.map((modifier) => [modifier.toLowerCase(), modifier]));
const NAMED_KEYS = new Map<string, string>([
  ["escape", "Escape"],
  ["esc", "Escape"],
  ["enter", "Enter"],
  ["space", "Space"],
  ["tab", "Tab"],
  ["backspace", "Backspace"],
  ["delete", "Delete"],
  ["home", "Home"],
  ["end", "End"],
  ["pageup", "PageUp"],
  ["pagedown", "PageDown"],
  ["arrowup", "ArrowUp"],
  ["arrowdown", "ArrowDown"],
  ["arrowleft", "ArrowLeft"],
  ["arrowright", "ArrowRight"],
  ["comma", "Comma"],
  [",", "Comma"],
  ["period", "Period"],
  [".", "Period"],
  ["minus", "Minus"],
  ["-", "Minus"],
  ["equal", "Equal"],
  ["=", "Equal"],
  ["bracketleft", "BracketLeft"],
  ["[", "BracketLeft"],
  ["bracketright", "BracketRight"],
  ["]", "BracketRight"],
  ["wheelup", "WheelUp"],
  ["wheeldown", "WheelDown"]
]);

export function canonicalizeInputBinding(source: string): InputBinding {
  const parts = source
    .split("+")
    .map((part) => part.trim())
    .filter(Boolean);
  if (parts.length === 0) throw new Error("输入绑定不能为空。");

  const modifiers = new Set<string>();
  let key = "";
  for (const part of parts) {
    const modifier = MODIFIER_LOOKUP.get(part.toLowerCase());
    if (modifier) {
      if (modifiers.has(modifier)) throw new Error(`输入绑定重复声明修饰键 ${modifier}。`);
      modifiers.add(modifier);
      continue;
    }
    if (key) throw new Error("输入绑定只能包含一个主按键或滚轮方向。");
    key = normalizeKey(part);
  }

  if (!key) throw new Error("输入绑定缺少主按键或滚轮方向。");
  if ((key === "WheelUp" || key === "WheelDown") && modifiers.size === 0) {
    throw new Error("滚轮绑定必须包含至少一个修饰键，避免劫持普通滚动。");
  }
  return [...MODIFIER_ORDER.filter((modifier) => modifiers.has(modifier)), key].join("+");
}

 
export function canonicalizeSearchBinding(source: string): InputBinding | null {
  const normalized = source
    .normalize("NFKC")
    .toLocaleLowerCase()
    .replace(/\b(control|ctrl|meta|cmd|command)\b/g, "mod")
    .replace(/\s*\+\s*/g, "+")
    .replace(/\s+/g, "");
  if (!normalized) return null;
  try {
    return canonicalizeInputBinding(normalized);
  } catch {
    return null;
  }
}

export type ShortcutSearchCaptureKind = "binding" | "modifier";

export interface ShortcutSearchKeyCaptureResult {
  readonly handled: boolean;
  readonly preventDefault: boolean;
  readonly binding?: InputBinding;
  readonly kind?: ShortcutSearchCaptureKind;
}

export interface ShortcutSearchKeyCapture {
  keydown(event: KeyboardEvent): ShortcutSearchKeyCaptureResult;
  keyup(event: KeyboardEvent): ShortcutSearchKeyCaptureResult;
  reset(): void;
}

const SEARCH_MODIFIER_KEYS = new Map<string, string>([
  ["Control", "Mod"],
  ["Meta", "Mod"],
  ["OS", "Mod"],
  ["Alt", "Alt"],
  ["AltGraph", "Alt"],
  ["Shift", "Shift"]
]);
const SEARCHABLE_NON_TEXT_KEYS = /^(Enter|F(?:[1-9]|1[0-9]|2[0-4]))$/i;
const SEARCH_MODIFIER_ORDER = ["Mod", "Alt", "Shift"] as const;

 
export function createShortcutSearchKeyCapture(): ShortcutSearchKeyCapture {
  let chordModifiers = new Set<string>();
  let releasedModifiers = new Set<string>();
  let chordConsumed = false;
  let textConsumed = false;

  function reset(): void {
    chordModifiers = new Set();
    releasedModifiers = new Set();
    chordConsumed = false;
    textConsumed = false;
  }

  function keydown(event: KeyboardEvent): ShortcutSearchKeyCaptureResult {
    if (event.isComposing || event.repeat) return unhandledSearchKey();
    const modifier = SEARCH_MODIFIER_KEYS.get(event.key);
    if (modifier) {
      if (chordModifiers.size === 0) {
        releasedModifiers = new Set();
        chordConsumed = false;
        textConsumed = false;
      }
      chordModifiers.add(modifier);
      const shouldPrevent = modifier !== "Shift";
      return {
        handled: shouldPrevent,
        preventDefault: shouldPrevent
      };
    }

    const binding = bindingFromKeyboardEvent(event);
    const hasCommandModifier = event.ctrlKey || event.metaKey || event.altKey;
    if (binding && (hasCommandModifier || SEARCHABLE_NON_TEXT_KEYS.test(event.key))) {
      chordConsumed = true;
      releasedModifiers = new Set();
      return handledSearchKey(binding, "binding");
    }

    if (chordModifiers.size > 0) {
      if (isPrintableSearchKey(event) && !hasCommandModifier) {
        
        textConsumed = true;
      } else {
        
        chordConsumed = true;
      }
      releasedModifiers = new Set(chordModifiers);
    }
    return unhandledSearchKey();
  }

  function keyup(event: KeyboardEvent): ShortcutSearchKeyCaptureResult {
    const modifier = SEARCH_MODIFIER_KEYS.get(event.key);
    if (!modifier || !chordModifiers.has(modifier)) return unhandledSearchKey();
    releasedModifiers.add(modifier);
    if (releasedModifiers.size < chordModifiers.size) return unhandledSearchKey();
    const shouldSearch = !chordConsumed && !textConsumed;
    const binding = shouldSearch
      ? SEARCH_MODIFIER_ORDER.filter((candidate) => chordModifiers.has(candidate)).join("+")
      : "";
    reset();
    return binding ? handledSearchKey(binding, "modifier", false) : unhandledSearchKey();
  }

  return { keydown, keyup, reset };
}

function isPrintableSearchKey(event: KeyboardEvent): boolean {
  return event.key.length === 1 && !SEARCHABLE_NON_TEXT_KEYS.test(event.key);
}

function unhandledSearchKey(): ShortcutSearchKeyCaptureResult {
  return { handled: false, preventDefault: false };
}

function handledSearchKey(
  binding: InputBinding,
  kind: ShortcutSearchCaptureKind,
  preventDefault = true
): ShortcutSearchKeyCaptureResult {
  return { handled: true, preventDefault, binding, kind };
}

export function bindingFromKeyboardEvent(event: KeyboardEvent): InputBinding | null {
  if (isModifierKey(event.key)) return null;
  const key = keyFromKeyboardEvent(event);
  if (!key) return null;
  return joinEventBinding(event.ctrlKey || event.metaKey, event.altKey, event.shiftKey, key);
}

export function bindingFromWheelEvent(event: WheelEvent): InputBinding | null {
  if (event.deltaY === 0 || (!event.ctrlKey && !event.metaKey && !event.altKey && !event.shiftKey)) {
    return null;
  }
  return joinEventBinding(
    event.ctrlKey || event.metaKey,
    event.altKey,
    event.shiftKey,
    event.deltaY < 0 ? "WheelUp" : "WheelDown"
  );
}

export interface InputBindingDisplayLabels {
  mod: string;
  wheelUp: string;
  wheelDown: string;
  escape: string;
  space: string;
  comma: string;
}

export function displayInputBinding(
  binding: InputBinding,
  labels: Partial<InputBindingDisplayLabels> = {}
): string {
  return canonicalizeInputBinding(binding)
    .split("+")
    .map((part) => {
      if (part === "Mod") return labels.mod ?? "Ctrl";
      if (part === "WheelUp") return labels.wheelUp ?? "Wheel ↑";
      if (part === "WheelDown") return labels.wheelDown ?? "Wheel ↓";
      if (part === "Escape") return labels.escape ?? "Esc";
      if (part === "Space") return labels.space ?? "Space";
      if (part === "Comma") return labels.comma ?? ",";
      if (part === "Period") return ".";
      if (part === "Minus") return "-";
      if (part === "Equal") return "=";
      if (part === "BracketLeft") return "[";
      if (part === "BracketRight") return "]";
      return part;
    })
    .join(" + ");
}

function normalizeKey(source: string): string {
  const named = NAMED_KEYS.get(source.toLowerCase());
  if (named) return named;
  if (/^[a-z]$/i.test(source)) return source.toUpperCase();
  if (/^[0-9]$/.test(source)) return source;
  if (/^f(?:[1-9]|1[0-9]|2[0-4])$/i.test(source)) return source.toUpperCase();
  throw new Error(`不支持的主按键 ${source}。`);
}

function keyFromKeyboardEvent(event: KeyboardEvent): string | null {
  if (/^Key[A-Z]$/.test(event.code)) return event.code.slice(3);
  if (/^Digit[0-9]$/.test(event.code)) return event.code.slice(5);
  if (/^F(?:[1-9]|1[0-9]|2[0-4])$/.test(event.code)) return event.code;
  const fromCode = NAMED_KEYS.get(event.code.toLowerCase());
  if (fromCode) return fromCode;
  try {
    return normalizeKey(event.key);
  } catch {
    return null;
  }
}

function joinEventBinding(mod: boolean, alt: boolean, shift: boolean, key: string): InputBinding {
  return [mod ? "Mod" : "", alt ? "Alt" : "", shift ? "Shift" : "", key]
    .filter(Boolean)
    .join("+");
}

function isModifierKey(key: string): boolean {
  return ["Control", "Meta", "OS", "Alt", "Shift", "AltGraph"].includes(key);
}
