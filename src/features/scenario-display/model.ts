import type {
  BattleEntryAtlasImagePreviewPayload,
  CampaignCardAtlasImagePreviewPayload,
  ImportPreview,
  ScenarioResourceDescriptor,
  ScenarioRuntimeIdentityEntry
} from "../../types/contracts";

const STORAGE_PREFIX = "conquering-editor.scenario-display-aliases.v1";
const MAX_DISPLAY_NAME_LENGTH = 120;

export type ScenarioThumbnailRequest =
  | BattleEntryAtlasImagePreviewPayload
  | CampaignCardAtlasImagePreviewPayload;

export interface ScenarioDisplayIdentity {
  runtime: ScenarioRuntimeIdentityEntry | null;
  displayName: string;
  xmlFileName: string;
  thumbnailRequest: ScenarioThumbnailRequest | null;
}

export type ScenarioDisplaySource = ImportPreview | ScenarioResourceDescriptor;

export function scenarioDisplayIdentity(
  artifact: ScenarioDisplaySource,
  runtimeEntries: readonly ScenarioRuntimeIdentityEntry[],
  aliases: Readonly<Record<string, string>>
): ScenarioDisplayIdentity {
  const scenario = "scenario" in artifact ? artifact.scenario : undefined;
  const xmlFileName = scenario?.fileName
    || ("fileName" in artifact ? artifact.fileName : "")
    || ("importId" in artifact ? artifact.importId : artifact.resourceId);
  const mode = scenario?.mode ?? ("mode" in artifact ? artifact.mode : undefined);
  const runtime = runtimeEntries.find((entry) =>
    entry.mode === mode
    && normalizedFileName(entry.scenarioFileName) === normalizedFileName(xmlFileName)
  ) ?? null;
  const alias = aliases[scenarioAliasKey(xmlFileName)]?.trim();
  return {
    runtime,
    displayName: alias || runtime?.displayName || scenario?.id || xmlFileName,
    xmlFileName,
    thumbnailRequest: scenarioThumbnailRequest(runtime, mode, xmlFileName)
  };
}

export function scenarioAliasKey(fileName: string): string {
  return normalizedFileName(fileName);
}

export function readScenarioDisplayAliases(projectRoot: string | undefined): Record<string, string> {
  if (typeof localStorage === "undefined" || !projectRoot) return {};
  try {
    const parsed = JSON.parse(localStorage.getItem(storageKey(projectRoot)) ?? "{}") as unknown;
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    return Object.fromEntries(
      Object.entries(parsed)
        .filter((entry): entry is [string, string] =>
          typeof entry[1] === "string" && Boolean(entry[1].trim())
        )
        .map(([key, value]) => [normalizedFileName(key), value.trim().slice(0, MAX_DISPLAY_NAME_LENGTH)])
    );
  } catch {
    return {};
  }
}

export function writeScenarioDisplayAlias(
  projectRoot: string | undefined,
  fileName: string,
  displayName: string,
  current: Readonly<Record<string, string>>
): Record<string, string> {
  if (!projectRoot) return { ...current };
  const key = scenarioAliasKey(fileName);
  const value = displayName.trim().slice(0, MAX_DISPLAY_NAME_LENGTH);
  const next = { ...current };
  if (value) next[key] = value;
  else delete next[key];
  if (typeof localStorage !== "undefined") {
    localStorage.setItem(storageKey(projectRoot), JSON.stringify(next));
  }
  return next;
}

function scenarioThumbnailRequest(
  runtime: ScenarioRuntimeIdentityEntry | null,
  mode: "battle" | "conquest" | undefined,
  xmlFileName: string
): ScenarioThumbnailRequest | null {
  if (runtime?.mode === "battle" && runtime.series && runtime.level !== undefined) {
    const request: BattleEntryAtlasImagePreviewPayload = {
      resourceId: "project-battle-entry-atlases",
      selector: {
        kind: "button",
        identity: { series: runtime.series, level: runtime.level }
      }
    };
    return request;
  }
  if (runtime?.mode === "conquest" && runtime.displayIndex !== undefined) {
    const request: CampaignCardAtlasImagePreviewPayload = {
      resourceId: "project-campaign-card-atlases",
      selector: { conquestIndex: runtime.displayIndex }
    };
    return request;
  }
  
  const fileName = normalizedFileName(xmlFileName);
  if (mode === "battle") {
    const match = /^battle_(axis|allies|wto|nato)(\d+)\.xml$/iu.exec(fileName);
    if (match) {
      const request: BattleEntryAtlasImagePreviewPayload = {
        resourceId: "project-battle-entry-atlases",
        selector: {
          kind: "button",
          identity: { series: match[1]!.toLocaleLowerCase(), level: Number(match[2]) }
        }
      };
      return request;
    }
  }
  if (mode === "conquest") {
    const match = /^conquest_(\d+)\.xml$/iu.exec(fileName);
    if (match) {
      const request: CampaignCardAtlasImagePreviewPayload = {
        resourceId: "project-campaign-card-atlases",
        selector: { conquestIndex: Number(match[1]) }
      };
      return request;
    }
  }
  return null;
}

function normalizedFileName(value: string): string {
  const parts = value.trim().replace(/\\/gu, "/").split("/");
  return parts[parts.length - 1]?.toLocaleLowerCase() ?? "";
}

function storageKey(projectRoot: string): string {
  return `${STORAGE_PREFIX}:${projectRoot.replace(/\\/gu, "/").replace(/\/+$/gu, "").toLocaleLowerCase()}`;
}
