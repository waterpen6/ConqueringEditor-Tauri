import { computed } from "vue";
import { buildArmyDefinitionIndex, resolveIndexedArmyDefinition } from "../features/armies/model";
import { displayArmyName as formatArmyName } from "../features/display-names/model";
import { useWorkspaceStore } from "../stores/workspace";
import type { CanonicalArmyDefinition } from "../types/contracts";

export function useArmyDisplayNames() {
  const workspace = useWorkspaceStore();
  const index = computed(() => buildArmyDefinitionIndex(workspace.armyDefinitions));
  function displayArmyName(source: string | CanonicalArmyDefinition, countryId?: string | null): string {
    const definition = typeof source === "string"
      ? resolveIndexedArmyDefinition(index.value, [countryId], source)
      : source;
    return formatArmyName(typeof source === "string" ? source : source.armyType,
      definition?.attributes.name, workspace.stringTables);
  }
  function displayArmyInstanceName(type: string, name: string | null | undefined, countryId?: string | null): string {
    return name?.trim() || displayArmyName(type, countryId);
  }
  return { displayArmyName, displayArmyInstanceName };
}
