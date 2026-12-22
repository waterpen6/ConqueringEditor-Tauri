import { COUNTRY_APPEARANCE_FIELDS, resolveCountryProfileProject, withSharedCountryAppearance, type CountryAppearance } from "../features/country-profiles/model";
import type { useWorkspaceStore } from "../stores/workspace";
import type { CanonicalScenario, ImportPreview } from "../types/contracts";

type Workspace = ReturnType<typeof useWorkspaceStore>;
const pathKey = (path: string) => path.replace(/\\/g, "/").toLocaleLowerCase("en-US");
const appearanceIntents = new WeakMap<Workspace, Map<string, symbol>>();


export async function syncCountryAppearance(workspace: Workspace, countryId: string, appearance: CountryAppearance): Promise<boolean> {
  if (workspace.busyAction || !workspace.summary) return false;
  const root = workspace.summary.rootPath;
  const session = workspace.projectSessionGeneration;
  const epoch = workspace.displayHistoryEpoch;
  let intents = appearanceIntents.get(workspace);
  if (!intents) { intents = new Map(); appearanceIntents.set(workspace, intents); }
  const key = `${session}\u0000${countryId}`;
  const intent = Symbol(countryId);
  intents.set(key, intent);
  const currentProject = () => workspace.summary?.rootPath === root && workspace.projectSessionGeneration === session
    && workspace.displayHistoryEpoch === epoch;
  const superseded = () => intents.get(key) !== intent;
  const color = Object.fromEntries(COUNTRY_APPEARANCE_FIELDS.map(field => [field, appearance[field]])) as CountryAppearance;
  const references = workspace.scenarioResources.filter(resource => resource.countries.some(entry => entry.country.id === countryId));
  for (const resource of references) {
    if (workspace.importedScenarioArtifacts.some(entry => pathKey(entry.artifactPath) === pathKey(resource.artifactPath))) continue;
    if (!await workspace.loadScenarioResource(resource.resourceId, false) || !currentProject()) return false;
    if (superseded()) return true;
  }
  const artifacts = workspace.importedScenarioArtifacts.filter(
    (entry): entry is ImportPreview & { scenario: CanonicalScenario } => Boolean(entry.scenario)
  );
  const project = resolveCountryProfileProject(workspace.countryProfiles, artifacts);
  if (!project.profiles.some(profile => profile.country.id === countryId)) return false;
  return await workspace.replaceCountryProfiles(withSharedCountryAppearance(project, countryId, color)) && currentProject();
}
