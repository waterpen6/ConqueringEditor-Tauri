import type { EditorCommandId, InputBinding } from "../commands";

export const KEYBINDING_PROFILE_FORMAT = "conquering-editor.keybindings" as const;
export const KEYBINDING_PROFILE_VERSION = 1 as const;

const MAX_PROFILE_OVERRIDES = 2_000;
const MAX_BINDING_LENGTH = 256;
const MAX_PROFILE_BYTES = 512 * 1024;
const encoder = new TextEncoder();
const COMMAND_ID_PATTERN = /^[a-z][a-z0-9-]*(?:\.[a-z][a-z0-9-]*)+$/;

export interface KeybindingProfile {
  format: typeof KEYBINDING_PROFILE_FORMAT;
  version: typeof KEYBINDING_PROFILE_VERSION;
  exportedAt: string;
  overrides: Readonly<Record<EditorCommandId, InputBinding | null>>;
}

export function serializeKeybindingProfile(
  overrides: Readonly<Record<EditorCommandId, InputBinding | null>>
): string {
  const sortedOverrides = Object.fromEntries(
    Object.entries(overrides).sort(([left], [right]) => left.localeCompare(right))
  );
  const profile: KeybindingProfile = {
    format: KEYBINDING_PROFILE_FORMAT,
    version: KEYBINDING_PROFILE_VERSION,
    exportedAt: new Date().toISOString(),
    overrides: sortedOverrides
  };
  const formatted = `${JSON.stringify(profile, null, 2)}\n`;
  if (encoder.encode(formatted).byteLength <= MAX_PROFILE_BYTES) return formatted;
  
  const compact = `${JSON.stringify(profile)}\n`;
  if (encoder.encode(compact).byteLength > MAX_PROFILE_BYTES) {
    throw new Error("快捷键配置规范化后不能超过 512 KiB。");
  }
  return compact;
}

export function parseKeybindingProfile(contents: string): KeybindingProfile {
  let parsed: unknown;
  try {
    parsed = JSON.parse(contents);
  } catch (error) {
    throw new Error(`快捷键配置不是有效的 JSON：${error instanceof Error ? error.message : String(error)}`);
  }
  if (!isRecord(parsed)) throw new Error("快捷键配置根节点必须是对象。");
  if (parsed.format !== KEYBINDING_PROFILE_FORMAT) {
    throw new Error("文件不是 ConqueringEditor 快捷键配置。");
  }
  if (parsed.version !== KEYBINDING_PROFILE_VERSION) {
    throw new Error(`不支持快捷键配置版本 ${String(parsed.version)}。`);
  }
  if (typeof parsed.exportedAt !== "string" || !Number.isFinite(Date.parse(parsed.exportedAt))) {
    throw new Error("快捷键配置缺少有效的导出时间。");
  }
  if (!isRecord(parsed.overrides)) throw new Error("快捷键配置缺少 overrides 对象。");

  const entries = Object.entries(parsed.overrides);
  if (entries.length > MAX_PROFILE_OVERRIDES) {
    throw new Error(`快捷键配置不能超过 ${MAX_PROFILE_OVERRIDES} 项。`);
  }
  const overrides: Record<EditorCommandId, InputBinding | null> = {};
  for (const [commandId, binding] of entries) {
    if (!COMMAND_ID_PATTERN.test(commandId)) {
      throw new Error(`快捷键配置包含无效命令标识：${commandId || "<empty>"}。`);
    }
    if (binding !== null && typeof binding !== "string") {
      throw new Error(`命令 ${commandId} 的快捷键必须是字符串或 null。`);
    }
    if (typeof binding === "string" && binding.length > MAX_BINDING_LENGTH) {
      throw new Error(`命令 ${commandId} 的快捷键超过 ${MAX_BINDING_LENGTH} 字符限制。`);
    }
    overrides[commandId] = binding;
  }
  
  serializeKeybindingProfile(overrides);
  return Object.freeze({
    format: KEYBINDING_PROFILE_FORMAT,
    version: KEYBINDING_PROFILE_VERSION,
    exportedAt: parsed.exportedAt,
    overrides: Object.freeze(overrides)
  });
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
