import type { LocalizableMessage, TranslationParams, TranslationValue } from "./contracts";

const MESSAGE_KEY_PATTERN = /^[a-z][a-z0-9-]*(?:\.[a-z][a-z0-9-]*)+$/;
const MESSAGE_PARAM_NAME_PATTERN = /^[A-Za-z][A-Za-z0-9]*$/;
const MAX_MESSAGE_PARAMS = 32;
const MAX_MESSAGE_PARAM_STRING_LENGTH = 4_000;

function isRecord(value: unknown): value is Readonly<Record<string, unknown>> {
  return typeof value === "object" && value !== null;
}

function messageParams(
  value: unknown
): Readonly<{ valid: boolean; value?: TranslationParams }> {
  if (value === undefined) return { valid: true };
  if (!isRecord(value) || Array.isArray(value)) return { valid: false };
  const entries = Object.entries(value);
  if (entries.length > MAX_MESSAGE_PARAMS) return { valid: false };
  const result: Record<string, TranslationValue> = {};
  for (const [name, entry] of entries) {
    if (!MESSAGE_PARAM_NAME_PATTERN.test(name)) return { valid: false };
    if (typeof entry === "string") {
      if (entry.length > MAX_MESSAGE_PARAM_STRING_LENGTH) return { valid: false };
      result[name] = entry;
      continue;
    }
    if (typeof entry === "number" && Number.isFinite(entry)) {
      result[name] = entry;
      continue;
    }
    return { valid: false };
  }
  return entries.length > 0 ? { valid: true, value: result } : { valid: true };
}

export function commandErrorMessage(error: unknown): LocalizableMessage {
  if (isRecord(error) && typeof error.message === "string") {
    const rawKey = error.messageKey;
    const params = messageParams(error.messageParams);
    const messageKey = typeof rawKey === "string" && MESSAGE_KEY_PATTERN.test(rawKey)
      ? rawKey
      : undefined;
    return {
      message: error.message,
      ...(messageKey && params.valid ? { messageKey } : {}),
      ...(messageKey && params.valid && params.value
        ? { messageParams: params.value }
        : {})
    };
  }
  return { message: String(error) };
}

export function commandErrorText(error: unknown): string {
  return commandErrorMessage(error).message;
}
