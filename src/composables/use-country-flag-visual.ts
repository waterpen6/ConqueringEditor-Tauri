import { computed } from "vue";
import { resolveCountryFlagVisual } from "../features/country-visuals/model";
import { useWorkspaceStore } from "../stores/workspace";

export function useCountryFlagVisual(countryId: () => string, resourceName?: () => string | undefined) {
  const workspace = useWorkspaceStore();
  const resourceKey = computed(() => {
    const id = countryId();
    const explicit = resourceName?.()?.trim();
    if (explicit) return explicit;
    const country = workspace.importedScenarioArtifact?.scenario?.countries.find(item => item.id === id);
    if (country?.name) return country.name;
    const profile = workspace.countryProfiles?.profiles.find(item => item.country.id === id);
    return profile?.country.name || id;
  });
  const target = computed(() =>
    resolveCountryFlagVisual(workspace.countryVisuals?.atlases, resourceKey.value)
      ?? resolveCountryFlagVisual(workspace.countryVisuals?.atlases, countryId())
  );
  return { resourceKey, target };
}
