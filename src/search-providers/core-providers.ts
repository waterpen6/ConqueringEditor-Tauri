import {
  CARD_UI_INTERFACE_VIEW_ID,
  createInterfaceViewNavigationTarget,
  MAIN_HUD_INTERFACE_VIEW_ID
} from "../interface-panels";
import { useWorkspaceStore } from "../stores/workspace";
import type {
  CanonicalEventDefinition,
  ImportPreview,
  ImportedMapSummary
} from "../types/contracts";
import {
  GLOBAL_SEARCH_PROVIDER_API_VERSION,
  type GlobalSearchContext,
  type GlobalSearchProviderContribution,
  type GlobalSearchResult
} from "./contracts";

const CORE_PROVIDER_ID = "core-shell.project-content";
const DEFAULT_RESULT_LIMIT = 50;
const MAX_EVENT_SCAN = 1200;

interface SearchWorkspaceStore {
  readonly importedProjectArtifacts: readonly ImportPreview[];
  readonly importedScenarioArtifacts: readonly ImportPreview[];
  readonly importedEventArtifacts: readonly ImportPreview[];
  readonly managedResources: readonly {
    resourceId: string;
    importId: string;
    kind: string;
    format: string;
    fileNames: readonly string[];
  }[];
  activateImportedProjectArtifact(importId: string): boolean;
  activateImportedScenario(importId: string): boolean;
  activateImportedEventArtifact(importId: string): boolean;
  selectImportedMap(mapId: number): void;
}

export const coreSearchProviders: readonly GlobalSearchProviderContribution[] = Object.freeze([
  {
    apiVersion: GLOBAL_SEARCH_PROVIDER_API_VERSION,
    id: CORE_PROVIDER_ID,
    label: "工程内容",
    labelKey: `${CORE_PROVIDER_ID}.label`,
    order: 10,
    minimumQueryLength: 2,
    search: searchProjectContent
  }
]);

async function searchProjectContent(
  context: GlobalSearchContext
): Promise<readonly GlobalSearchResult[]> {
  const workspace = useWorkspaceStore();
  const results: GlobalSearchResult[] = [];
  const seen = new Set<string>();
  const limit = Math.max(1, Math.min(context.limit || DEFAULT_RESULT_LIMIT, DEFAULT_RESULT_LIMIT));
  const query = context.normalizedQuery;
  const add = (
    result: GlobalSearchResult,
    searchable: readonly string[]
  ): void => {
    if (context.signal.aborted || seen.has(result.id)) return;
    const haystack = searchable.map(normalizeSearchText).join(" ");
    if (!haystack.includes(query)) return;
    seen.add(result.id);
    results.push({
      ...result,
      score: result.score ?? scoreMatch(searchable, query)
    });
    trimToTopResults(results, limit, context.locale);
  };

  for (const artifact of workspace.importedProjectArtifacts) {
    if (context.signal.aborted) return [];
    add(
      artifactResult(artifact, workspace, "map", context.locale),
      [artifact.artifactPath, artifact.importId, ...artifact.maps.map((map) => map.name)]
    );
    for (const map of artifact.maps) {
      add(
        mapResult(artifact, map, workspace, context.locale),
        [map.name, String(map.mapId), artifact.artifactPath, artifact.importId]
      );
    }
  }

  for (const artifact of workspace.importedScenarioArtifacts) {
    if (context.signal.aborted) return [];
    const scenario = artifact.scenario;
    if (!scenario) continue;
    const scenarioKeywords = [
      scenario.id,
      scenario.fileName,
      artifact.artifactPath,
      ...scenario.countries.flatMap((country) => [country.id, country.name, country.label])
    ];
    add(scenarioResult(artifact, workspace, context.locale), scenarioKeywords);
    for (const country of scenario.countries) {
      add(
        countryResult(
          artifact,
          country.id,
          country.label || country.name,
          workspace,
          context.locale
        ),
        [country.id, country.name, country.label, scenario.id, scenario.fileName]
      );
    }
  }

  let scannedEvents = 0;
  for (const artifact of workspace.importedEventArtifacts) {
    if (context.signal.aborted) return [];
    const document = artifact.scenarioEvents;
    if (!document) continue;
    for (const [scenarioIndex, scenario] of document.scenarios.entries()) {
      const scenarioLabel = firstAttribute(scenario.attributes, ["id", "name"]) ?? "scenario";
      for (const [eventIndex, event] of scenario.events.entries()) {
        if (scannedEvents++ >= MAX_EVENT_SCAN) break;
        add(
          eventResult(
            artifact,
            scenarioLabel,
            event,
            workspace,
            context.locale,
            scenarioIndex,
            eventIndex
          ),
          eventSearchTerms(artifact, scenarioLabel, event)
        );
      }
      if (scannedEvents >= MAX_EVENT_SCAN) break;
    }
    if (scannedEvents >= MAX_EVENT_SCAN) break;
  }

  for (const resource of workspace.managedResources) {
    if (context.signal.aborted) return [];
    const moduleId = managedResourceModuleId(resource.importId, resource.kind);
    if (!moduleId) continue;
    add(
      managedResourceResult(resource, moduleId, workspace, context.locale),
      [
        resource.resourceId,
        resource.importId,
        resource.kind,
        resource.format,
        ...resource.fileNames
      ]
    );
  }

  return results
    .sort((left, right) =>
      (right.score ?? 0) - (left.score ?? 0) || left.title.localeCompare(right.title, context.locale)
    )
    .slice(0, limit);
}

function artifactResult(
  artifact: ImportPreview,
  workspace: SearchWorkspaceStore,
  moduleId: string,
  locale: string
): GlobalSearchResult {
  const title = fileName(artifact.artifactPath) || artifact.importId;
  return {
    id: `artifact:${artifact.importId}`,
    title,
    subtitle: localized(
      locale,
      `${artifact.mapCount} 张地图 · ${artifact.gridSizes.join("/")} 网格`,
      `${artifact.mapCount} maps · ${artifact.gridSizes.join("/")} grid`
    ),
    moduleId,
    keywords: [artifact.artifactKind, artifact.workingCopyPath],
    activate: (runtime) => {
      if (!runtime.activateModule(moduleId)) {
        throw new Error(localized(locale, `${moduleId} 工作区当前不可用。`, `${moduleId} workspace is unavailable.`));
      }
      if (!workspace.activateImportedProjectArtifact(artifact.importId)) {
        throw new Error(localized(locale, `无法激活工程资源 ${artifact.importId}。`, `Cannot activate project artifact ${artifact.importId}.`));
      }
    }
  };
}

function mapResult(
  artifact: ImportPreview,
  map: ImportedMapSummary,
  workspace: SearchWorkspaceStore,
  locale: string
): GlobalSearchResult {
  return {
    id: `map:${artifact.importId}:${map.mapId}`,
    title: map.name || `Map ${map.mapId}`,
    subtitle: localized(
      locale,
      `${map.width} × ${map.height} · ${map.gridSize} 网格 · ${fileName(artifact.artifactPath)}`,
      `${map.width} × ${map.height} · ${map.gridSize} grid · ${fileName(artifact.artifactPath)}`
    ),
    moduleId: "map",
    keywords: [String(map.mapId), artifact.importId],
    activate: (runtime) => {
      if (!runtime.activateModule("map")) {
        throw new Error(localized(locale, "地图工作区当前不可用。", "Map workspace is unavailable."));
      }
      if (!workspace.activateImportedProjectArtifact(artifact.importId)) {
        throw new Error(localized(locale, `无法激活工程资源 ${artifact.importId}。`, `Cannot activate project artifact ${artifact.importId}.`));
      }
      workspace.selectImportedMap(map.mapId);
    }
  };
}

function scenarioResult(
  artifact: ImportPreview,
  workspace: SearchWorkspaceStore,
  locale: string
): GlobalSearchResult {
  const scenario = artifact.scenario!;
  const moduleId = scenario.mode === "battle" ? "campaign" : "conquest";
  return {
    id: `scenario:${artifact.importId}:${scenario.id}`,
    title: scenario.fileName || scenario.id,
    subtitle: localized(
      locale,
      `${scenario.id} · ${scenario.countries.length} 个国家`,
      `${scenario.id} · ${scenario.countries.length} countries`
    ),
    moduleId,
    keywords: [artifact.artifactPath, scenario.mode, String(scenario.mapId)],
    activate: (runtime) => {
      if (!runtime.activateModule(moduleId)) {
        throw new Error(localized(locale, `${moduleId} 工作区当前不可用。`, `${moduleId} workspace is unavailable.`));
      }
      if (!workspace.activateImportedScenario(artifact.importId)) {
        throw new Error(localized(locale, `无法激活场景 ${artifact.importId}。`, `Cannot activate scenario ${artifact.importId}.`));
      }
    }
  };
}

function countryResult(
  artifact: ImportPreview,
  countryId: string,
  label: string,
  workspace: SearchWorkspaceStore,
  locale: string
): GlobalSearchResult {
  return {
    id: `country:${artifact.importId}:${countryId}`,
    title: label || countryId,
    subtitle: localized(
      locale,
      `国家 ${countryId} · ${artifact.scenario?.fileName ?? artifact.importId}`,
      `Country ${countryId} · ${artifact.scenario?.fileName ?? artifact.importId}`
    ),
    moduleId: "countries",
    keywords: [countryId],
    activate: (runtime) => {
      if (!workspace.activateImportedScenario(artifact.importId)) {
        throw new Error(localized(locale, `无法激活场景 ${artifact.importId}。`, `Cannot activate scenario ${artifact.importId}.`));
      }
      if (!runtime.navigateToModule("countries", {
        kind: "scenario-country",
        params: { importId: artifact.importId, countryId }
      })) {
        throw new Error(localized(locale, "国家工作区当前不可用。", "Countries workspace is unavailable."));
      }
    }
  };
}

function eventResult(
  artifact: ImportPreview,
  scenarioLabel: string,
  event: CanonicalEventDefinition,
  workspace: SearchWorkspaceStore,
  locale: string,
  scenarioIndex: number,
  eventIndex: number
): GlobalSearchResult {
  const eventKey = firstAttribute(event.attributes, ["id", "name", "key"]) ?? "";
  const eventId = eventKey || `event-${event.sourceIndex ?? "unknown"}`;
  const title =
    firstAttribute(event.notice.attributes, ["title", "name", "text"]) ?? eventId;
  return {
    id: `event:${artifact.importId}:${scenarioIndex}:${eventIndex}`,
    title,
    subtitle: localized(
      locale,
      `事件 ${eventId} · ${scenarioLabel} · ${fileName(artifact.artifactPath)}`,
      `Event ${eventId} · ${scenarioLabel} · ${fileName(artifact.artifactPath)}`
    ),
    moduleId: "events",
    keywords: [scenarioLabel, eventId, ...eventSearchTerms(artifact, scenarioLabel, event)],
    activate: (runtime) => {
      if (!workspace.activateImportedEventArtifact(artifact.importId)) {
        throw new Error(localized(locale, `无法激活事件文档 ${artifact.importId}。`, `Cannot activate event document ${artifact.importId}.`));
      }
      if (!runtime.navigateToModule("events", {
        kind: "scenario-event",
        params: {
          importId: artifact.importId,
          scenarioIndex,
          eventIndex,
          eventKey,
          ...(event.sourceIndex === null ? {} : { eventSourceIndex: event.sourceIndex })
        }
      })) {
        throw new Error(localized(locale, "事件工作区当前不可用。", "Events workspace is unavailable."));
      }
    }
  };
}

function eventSearchTerms(
  artifact: ImportPreview,
  scenarioLabel: string,
  event: CanonicalEventDefinition
): string[] {
  const values = [
    artifact.artifactPath,
    artifact.importId,
    scenarioLabel,
    ...Object.values(event.attributes),
    ...Object.values(event.notice.attributes),
    ...Object.values(event.triggerAttributes)
  ];
  return values.filter((value): value is string => Boolean(value?.trim()));
}

function managedResourceResult(
  resource: SearchWorkspaceStore["managedResources"][number],
  moduleId: string,
  workspace: SearchWorkspaceStore,
  locale: string
): GlobalSearchResult {
  const title = resource.fileNames[0] || resource.resourceId || resource.importId;
  return {
    id: `resource:${resource.resourceId}`,
    title,
    subtitle: localized(
      locale,
      `受管资源 · ${resource.kind} · ${resource.format}`,
      `Managed resource · ${resource.kind} · ${resource.format}`
    ),
    moduleId,
    keywords: [resource.resourceId, resource.importId, ...resource.fileNames],
    activate: (runtime) => {
      const interfaceViewId = managedResourceInterfaceViewId(resource.importId, resource.kind);
      const activated = interfaceViewId
        ? runtime.navigateToModule(
            moduleId,
            createInterfaceViewNavigationTarget(interfaceViewId)
          )
        : runtime.activateModule(moduleId);
      if (!activated) {
        throw new Error(localized(locale, `${moduleId} 工作区当前不可用。`, `${moduleId} workspace is unavailable.`));
      }
      if (!workspace.managedResources.some((candidate) => candidate.resourceId === resource.resourceId)) {
        throw new Error(localized(locale, `受管资源 ${resource.resourceId} 已不在当前工程中。`, `Managed resource ${resource.resourceId} is no longer in the project.`));
      }
    }
  };
}

function managedResourceModuleId(importId: string, kind: string): string | undefined {
  if (importId === "project-card-ui" || kind === "card-ui") return "interface";
  if (importId === "project-main-hud" || kind === "main-hud") return "interface";
  if (importId === "project-medal-rules" || kind === "medal-rules") return "medals";
  if (importId === "project-string-tables" || kind === "string-tables") return undefined;
  if (importId === "project-general-portraits" || kind === "general-portraits") return "general-portraits";
  if (importId === "project-commander-definitions" || kind === "commander-definitions") return "general-portraits";
  if (
    importId === "project-campaign-card-atlases" ||
    importId === "project-battle-entry-atlases" ||
    importId === "project-battle-presentation" ||
    importId === "project-battle-music" ||
    kind.startsWith("campaign-") ||
    kind.startsWith("battle-")
  ) return "campaign";
  if (
    importId === "project-country-definitions" ||
    importId === "project-country-visuals" ||
    kind.startsWith("country-")
  ) return "countries";
  if (
    importId === "project-app-icons" ||
    importId === "project-app-names" ||
    importId === "project-app-build-identity" ||
    importId === "project-main-menu-backgrounds" ||
    importId === "project-main-menu-title-atlases" ||
    kind.startsWith("app-") ||
    kind.startsWith("interface-")
  ) return "interface";
  return undefined;
}

function managedResourceInterfaceViewId(importId: string, kind: string): string | null {
  if (importId === "project-card-ui" || kind === "card-ui") {
    return CARD_UI_INTERFACE_VIEW_ID;
  }
  if (importId === "project-main-hud" || kind === "main-hud") {
    return MAIN_HUD_INTERFACE_VIEW_ID;
  }
  return null;
}

function trimToTopResults(
  results: GlobalSearchResult[],
  limit: number,
  locale: string
): void {
  if (results.length <= limit) return;
  results.sort((left, right) =>
    (right.score ?? 0) - (left.score ?? 0) || left.title.localeCompare(right.title, locale)
  );
  results.length = limit;
}

function firstAttribute(
  attributes: Readonly<Record<string, string>>,
  keys: readonly string[]
): string | undefined {
  for (const key of keys) {
    const value = attributes[key]?.trim();
    if (value) return value;
  }
  return undefined;
}

function scoreMatch(values: readonly string[], query: string): number {
  let score = 0;
  for (const value of values) {
    const normalized = normalizeSearchText(value);
    if (normalized === query) score = Math.max(score, 100);
    else if (normalized.startsWith(query)) score = Math.max(score, 80);
    else if (normalized.includes(query)) score = Math.max(score, 50);
  }
  return score;
}

function normalizeSearchText(value: string): string {
  return value.normalize("NFKC").trim().toLocaleLowerCase();
}

function fileName(path: string): string {
  return path.split(/[\\/]/).at(-1) ?? path;
}

function localized(locale: string, zhCN: string, enUS: string): string {
  return locale.toLowerCase().startsWith("en") ? enUS : zhCN;
}
