import { computed, toValue, type MaybeRefOrGetter } from 'vue';
import { buildArmyDefinitionIndex, resolveIndexedArmyDefinition } from '../features/armies/model';
import { countryRuntimeResourceKey } from '../features/countries/model';
import { useWorkspaceStore } from '../stores/workspace';

export function useArmyVisualDefinition(countryId: MaybeRefOrGetter<string>, armyType: MaybeRefOrGetter<string>) {
  const workspace = useWorkspaceStore();
  const country = computed(() => {
    const id = toValue(countryId);
    const active = workspace.importedScenarioArtifact?.scenario?.countries.find(country => country.id === id);
    if (active) return active;
    for (const artifact of workspace.importedScenarioArtifacts) {
      const match = artifact.scenario?.countries.find(country => country.id === id);
      if (match) return match;
    }
    return workspace.countryProfiles?.profiles.find(profile => profile.country.id === id)?.country;
  });
  const resourceKey = computed(() => country.value ? countryRuntimeResourceKey(country.value) : toValue(countryId));
  const definition = computed(() => resolveIndexedArmyDefinition(
    buildArmyDefinitionIndex(workspace.armyDefinitions),
    [toValue(countryId), resourceKey.value], toValue(armyType)
  ));
  return { definition, resourceKey };
}
