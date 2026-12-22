export type GeneralPortraitNameIssue =
  | "required"
  | "format"
  | "duplicate";

const XML_RESERVED = /[<>&"']/u;
const NON_CANONICAL_WHITESPACE = /\s/u;
const CONTROL_CHARACTER = /[\u0000-\u001f\u007f]/u;

export function generalPortraitNameIssue(
  value: string,
  existingNames: readonly string[]
): GeneralPortraitNameIssue | null {
  if (!value) return "required";
  if (
    value !== value.trim()
    || value.includes("  ")
    || [...value].some((character) => character !== " " && NON_CANONICAL_WHITESPACE.test(character))
    || XML_RESERVED.test(value)
    || CONTROL_CHARACTER.test(value)
    || new TextEncoder().encode(value).byteLength > 64
  ) {
    return "format";
  }
  const normalized = value.toLocaleLowerCase("en-US");
  return existingNames.some(
    (name) => name.toLocaleLowerCase("en-US") === normalized
  )
    ? "duplicate"
    : null;
}
