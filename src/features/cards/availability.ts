import type { CanonicalCardDefinition } from "../../types/contracts";

export const CARD_DISABLED = "editorDisabled";
export const CARD_DISABLED_COUNTRIES = "editorDisabledCountries";

export function cardDisabledCountries(definition: CanonicalCardDefinition): string[] {
  return (definition.attributes[CARD_DISABLED_COUNTRIES] ?? "").split(",").filter(Boolean);
}

export function cardAvailabilityLabel(definition: CanonicalCardDefinition): string {
  if (definition.attributes[CARD_DISABLED] === "1") return "全局禁用";
  const count = cardDisabledCountries(definition).length;
  return count ? `已对 ${count} 个国家禁用` : "";
}
