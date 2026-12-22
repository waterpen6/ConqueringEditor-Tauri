import {
  STRING_TABLE_DEVICES,
  STRING_TABLE_LOCALES,
  documentFor,
  entryValue
} from "../string-tables/model";
import type {
  CanonicalBattleDialogue,
  CanonicalScenario,
  CanonicalStringTableProject,
  ScenarioRuntimeIdentityEntry,
  ScenarioRuntimeIdentityReport,
  StringTableDevice,
  StringTableLocale
} from "../../types/contracts";

export type BattleDialogueLocalizationAuthority =
  | "runtime-verified"
  | "file-name-derived"
  | "unresolved";

export type BattleDialogueLocalizationStatus =
  | "inline"
  | "resolved"
  | "missing"
  | "unverified";

export interface BattleDialogueLocalizationValue {
  readonly locale: StringTableLocale;
  readonly device: StringTableDevice;
  readonly fileName?: string;
  readonly value?: string;
}

export interface BattleDialogueLocalizationCatalog {
  readonly authority: BattleDialogueLocalizationAuthority;
  readonly series: string | null;
  readonly level: string | null;
  readonly authoritative: boolean;
  readonly projectComplete: boolean;
  readonly project: CanonicalStringTableProject | null;
}

export interface BattleDialogueLocalizationResolution {
  readonly source: "inline" | "string-table";
  readonly authority: BattleDialogueLocalizationAuthority;
  readonly status: BattleDialogueLocalizationStatus;
  readonly key: string | null;
  readonly values: readonly BattleDialogueLocalizationValue[];
  readonly missingCount: number;
  readonly authoritative: boolean;
}

interface RuntimeIdentity {
  readonly authority: BattleDialogueLocalizationAuthority;
  readonly series: string | null;
  readonly level: string | null;
}

const STRICT_BATTLE_FILE_NAME = /^battle_([a-z-]+)(\d+)\.xml$/;

export function createBattleDialogueLocalizationCatalog(
  scenario: CanonicalScenario | null | undefined,
  runtimeReport: ScenarioRuntimeIdentityReport | null | undefined,
  project: CanonicalStringTableProject | null | undefined
): BattleDialogueLocalizationCatalog {
  const identity = resolveRuntimeIdentity(scenario, runtimeReport);
  const normalizedProject = project ?? null;
  const projectComplete = normalizedProject?.complete === true
    && STRING_TABLE_LOCALES.every((locale) =>
      STRING_TABLE_DEVICES.every((device) =>
        documentFor(normalizedProject, locale, device) !== undefined
      )
    );
  return Object.freeze({
    ...identity,
    authoritative: identity.authority === "runtime-verified" && projectComplete,
    projectComplete,
    project: normalizedProject
  });
}

export function resolveBattleDialogueLocalization(
  catalog: BattleDialogueLocalizationCatalog,
  dialogue: CanonicalBattleDialogue
): BattleDialogueLocalizationResolution {
  if (dialogue.text !== null) {
    return Object.freeze({
      source: "inline",
      authority: catalog.authority,
      status: "inline",
      key: null,
      values: Object.freeze([]),
      missingCount: 0,
      authoritative: false
    });
  }

  const key = catalog.series && catalog.level
    ? `${catalog.series} battle ${catalog.level} ${dialogue.commander} ${dialogue.index}`
    : null;
  const values = Object.freeze(STRING_TABLE_LOCALES.flatMap((locale) =>
    STRING_TABLE_DEVICES.map((device): BattleDialogueLocalizationValue => {
      const document = documentFor(catalog.project, locale, device);
      const value = key ? entryValue(catalog.project, locale, device, key) : undefined;
      return Object.freeze({
        locale,
        device,
        ...(document ? { fileName: document.fileName } : {}),
        ...(value !== undefined ? { value } : {})
      });
    })
  ));
  const missingCount = values.filter((value) => value.value === undefined).length;
  const status: BattleDialogueLocalizationStatus = !key || !catalog.authoritative
    ? "unverified"
    : missingCount > 0
      ? "missing"
      : "resolved";
  return Object.freeze({
    source: "string-table",
    authority: catalog.authority,
    status,
    key,
    values,
    missingCount,
    authoritative: catalog.authoritative
  });
}

function resolveRuntimeIdentity(
  scenario: CanonicalScenario | null | undefined,
  runtimeReport: ScenarioRuntimeIdentityReport | null | undefined
): RuntimeIdentity {
  if (!scenario || scenario.mode !== "battle") return unresolvedIdentity();
  const verified = (runtimeReport?.entries ?? []).filter((entry) =>
    isVerifiedBattleIdentity(entry, scenario.fileName)
  );
  if (verified.length === 1) {
    const [entry] = verified;
    return Object.freeze({
      authority: "runtime-verified",
      series: entry!.series!,
      level: String(entry!.level!)
    });
  }

  const match = scenario.fileName.toLocaleLowerCase("en-US").match(STRICT_BATTLE_FILE_NAME);
  if (!match) return unresolvedIdentity();
  return Object.freeze({
    authority: "file-name-derived",
    series: match[1] ?? null,
    level: match[2] ?? null
  });
}

function isVerifiedBattleIdentity(
  entry: ScenarioRuntimeIdentityEntry,
  scenarioFileName: string
): boolean {
  return entry.mode === "battle"
    && entry.status === "verified"
    && entry.scenarioFileName === scenarioFileName
    && typeof entry.series === "string"
    && entry.series.length > 0
    && typeof entry.level === "number"
    && Number.isSafeInteger(entry.level)
    && entry.level >= 0;
}

function unresolvedIdentity(): RuntimeIdentity {
  return Object.freeze({
    authority: "unresolved",
    series: null,
    level: null
  });
}
