import type { BattlePresentationIdentity, CanonicalBattlePresentation, CanonicalBattlePresentationMarkerList, CanonicalBattleVictoryConditionType } from "../../types/contracts";
import { isArmyInstanceIdentity } from "../scenario-army-identity";

export const BATTLE_PRESENTATION_IMPORT_ID = "project-battle-presentation";
export const BATTLE_PRESENTATION_FORMAT = "battle-presentation-v1";
export const MAX_BATTLE_MARKERS = 4096;

export type BattlePresentationEditableField =
  | "centerX"
  | "centerY"
  | "age"
  | "ageX"
  | "ageY"
  | "victory"
  | "greatVictory"
  | "title"
  | "panelMode";

export type BattlePresentationMarkerField =
  | "name"
  | "x"
  | "y"
  | "rotation"
  | "scale";

export interface BattlePresentationDraftIssue {
  readonly path: string;
  readonly code: "identity" | "read-only" | "structure" | "required" | "format" | "range" | "length";
  readonly messageKey: string;
  readonly messageParams?: Readonly<Record<string, string | number>>;
}

const CONTROL_CHARACTER = /[\u0000-\u0008\u000B\u000C\u000E-\u001F\u007F]/;
const INTEGER_TEXT = /^[+-]?\d+$/;
const SERIES_PATTERN = /^[a-z-]+$/;

export function cloneBattlePresentation(
  battle: CanonicalBattlePresentation
): CanonicalBattlePresentation {
  return structuredClone(battle);
}

export function battlePresentationEqual(
  left: CanonicalBattlePresentation | null,
  right: CanonicalBattlePresentation | null
): boolean {
  return JSON.stringify(left) === JSON.stringify(right);
}

export function battlePresentationIdentity(
  battle: Pick<CanonicalBattlePresentation, "series" | "level">
): BattlePresentationIdentity {
  return { series: battle.series, level: battle.level };
}

export function battlePresentationIdentityKey(
  identity: BattlePresentationIdentity
): string {
  return `${identity.series}:${identity.level}`;
}

export function updateBattlePresentationField(
  battle: CanonicalBattlePresentation,
  field: BattlePresentationEditableField,
  value: string | undefined
): CanonicalBattlePresentation {
  const next = cloneBattlePresentation(battle);
  if (value === undefined) delete next[field];
  else next[field] = value;
  return next;
}

export function updateBattlePresentationMarker(
  list: CanonicalBattlePresentationMarkerList,
  index: number,
  field: BattlePresentationMarkerField,
  value: string | undefined
): CanonicalBattlePresentationMarkerList {
  const markers = list.markers.map((marker, markerIndex) => {
    if (markerIndex !== index) return marker;
    const next = { ...marker };
    if (value === undefined) delete next[field];
    else next[field] = value;
    return next;
  });
  return { ...list, markers };
}

export function appendBattlePresentationMarker(
  list: CanonicalBattlePresentationMarkerList
): CanonicalBattlePresentationMarkerList {
  if (list.markers.length >= MAX_BATTLE_MARKERS) return list;
  return {
    ...list,
    sourcePresent: true,
    markers: [
      ...list.markers,
      {
        name: "",
        x: "",
        y: "",
        sourceExtensionsPresent: false
      }
    ]
  };
}

export function removeBattlePresentationMarker(
  list: CanonicalBattlePresentationMarkerList,
  index: number
): CanonicalBattlePresentationMarkerList {
  if (index < 0 || index >= list.markers.length) return list;
  return {
    ...list,
    markers: list.markers.filter((_, markerIndex) => markerIndex !== index)
  };
}

export function validateBattlePresentationDraft(
  battle: CanonicalBattlePresentation,
  baseline?: CanonicalBattlePresentation
): readonly BattlePresentationDraftIssue[] {
  const issues: BattlePresentationDraftIssue[] = [];
  validateIdentity(issues, battle, baseline);
  validateDecimalText(
    issues,
    "battle.displayOrder",
    battle.displayOrder,
    -1_000_000_000,
    1_000_000_000
  );
  validateIntegerText(issues, "battle.centerX", battle.centerX, -100_000, 100_000, true);
  validateIntegerText(issues, "battle.centerY", battle.centerY, -100_000, 100_000, true);
  validateIntegerText(issues, "battle.ageX", battle.ageX, -100_000, 100_000, true);
  validateIntegerText(issues, "battle.ageY", battle.ageY, -100_000, 100_000, true);
  validateIntegerText(issues, "battle.victory", battle.victory, 1, 100_000, false);
  validateIntegerText(
    issues,
    "battle.greatVictory",
    battle.greatVictory,
    1,
    100_000,
    false
  );
  const victoryTurns = parseIntegerText(battle.victory);
  const greatVictoryTurns = parseIntegerText(battle.greatVictory);
  if (
    victoryTurns !== undefined
    && greatVictoryTurns !== undefined
    && greatVictoryTurns > victoryTurns
  ) {
    issues.push(issue(
      "battle.greatVictory",
      "range",
      "campaign.presentation.validation.great-victory-not-after-victory"
    ));
  }
  validateVictoryCondition(
    issues,
    "battle.victoryCondition",
    battle.victoryCondition,
    battle.victoryTarget,
    false
  );
  validateVictoryCondition(
    issues,
    "battle.greatVictoryCondition",
    battle.greatVictoryCondition,
    battle.greatVictoryTarget,
    true
  );
  validateText(issues, "battle.age", battle.age, 64);
  validateText(issues, "battle.title", battle.title, 512);
  validateText(issues, "battle.panelMode", battle.panelMode, 64);

  if (
    battle.panelMode !== undefined &&
    battle.panelMode !== "original" &&
    battle.panelMode !== "image"
  ) {
    issues.push(issue("battle.panelMode", "format", "campaign.presentation.validation.panel-mode"));
  }
  if (battle.panelMode === "image" && battle.background === undefined) {
    issues.push(issue(
      "battle.panelMode",
      "required",
      "campaign.presentation.validation.panel-background"
    ));
  }
  if (
    battle.panelMode === "image" &&
    (!battle.coverAsset?.managed ||
      !battle.coverAsset.available ||
      battle.coverAsset.format !== "webp" ||
      battle.coverAsset.width !== 2000 ||
      battle.coverAsset.height !== 1000)
  ) {
    issues.push(issue(
      "battle.coverAsset",
      "required",
      "campaign.presentation.validation.panel-cover-invalid"
    ));
  }

  validateMarkerList(issues, "flags", battle.flags, baseline?.flags);
  validateMarkerList(issues, "arrows", battle.arrows, baseline?.arrows);
  return issues;
}

function validateVictoryCondition(
  issues: BattlePresentationDraftIssue[],
  path: string,
  kind: CanonicalBattleVictoryConditionType,
  target: string | undefined,
  great: boolean
): void {
  const supported: readonly CanonicalBattleVictoryConditionType[] = [
    "eliminateEnemies",
    "occupyArea",
    "defeatArmy",
    "turnLimit"
  ];
  if (!supported.includes(kind) || (!great && kind === "turnLimit")) {
    issues.push(issue(path, "format", "campaign.presentation.validation.victory-condition"));
    return;
  }
  if (kind === "occupyArea") {
    if (target === undefined || !/^(?:0|[1-9]\d*)$/.test(target)) {
      issues.push(issue(`${path.replace("Condition", "Target")}`, "required", "campaign.presentation.validation.victory-area-target"));
    }
    return;
  }
  if (kind === "defeatArmy") {
    if (target === undefined || !isArmyInstanceIdentity(target)) {
      issues.push(issue(`${path.replace("Condition", "Target")}`, "required", "campaign.presentation.validation.victory-army-target"));
    }
    return;
  }
  if (target !== undefined) {
    issues.push(issue(`${path.replace("Condition", "Target")}`, "format", "campaign.presentation.validation.victory-target-unused"));
  }
}

function validateIdentity(
  issues: BattlePresentationDraftIssue[],
  battle: CanonicalBattlePresentation,
  baseline?: CanonicalBattlePresentation
): void {
  const parts = battle.name.trim().split(/\s+/);
  const parsedLevel = Number(parts[1]);
  const validName = parts.length === 2
    && /^[A-Za-z-]+$/.test(parts[0] ?? "")
    && /^\d+$/.test(parts[1] ?? "")
    && parsedLevel > 0
    && (parts[0] ?? "").toLocaleLowerCase("en-US") === battle.series
    && parsedLevel === battle.level;
  if (!validName || !SERIES_PATTERN.test(battle.series) || !Number.isInteger(battle.level) || battle.level < 1) {
    issues.push(issue("battle.name", "identity", "campaign.presentation.validation.identity"));
  }
  if (!baseline) return;
  if (
    battle.name !== baseline.name ||
    battle.series !== baseline.series ||
    battle.level !== baseline.level
  ) {
    issues.push(issue("battle.name", "read-only", "campaign.presentation.validation.read-only-identity"));
  }
  if (
    !recordEqual(battle.sourceAttributes, baseline.sourceAttributes) ||
    battle.sourceExtensionsPresent !== baseline.sourceExtensionsPresent
  ) {
    issues.push(issue("battle.sourceAttributes", "read-only", "campaign.presentation.validation.read-only-extension"));
  }
  if (
    battle.buttonImage !== baseline.buttonImage ||
    battle.titleImage !== baseline.titleImage ||
    battle.background !== baseline.background ||
    JSON.stringify(battle.coverAsset) !== JSON.stringify(baseline.coverAsset)
  ) {
    issues.push(issue("battle.buttonImage", "read-only", "campaign.presentation.validation.read-only-assets"));
  }
}

function validateMarkerList(
  issues: BattlePresentationDraftIssue[],
  kind: "flags" | "arrows",
  list: CanonicalBattlePresentationMarkerList,
  baseline?: CanonicalBattlePresentationMarkerList
): void {
  const path = `battle.${kind}`;
  if (list.markers.length > MAX_BATTLE_MARKERS) {
    issues.push(issue(`${path}.markers`, "structure", "campaign.presentation.validation.marker-limit", {
      maximum: MAX_BATTLE_MARKERS
    }));
  }
  if (!list.sourcePresent && list.markers.length > 0) {
    issues.push(issue(path, "structure", "campaign.presentation.validation.marker-list-required"));
  }

  if (baseline) {
    if (
      !recordEqual(list.sourceAttributes, baseline.sourceAttributes) ||
      list.sourceExtensionsPresent !== baseline.sourceExtensionsPresent ||
      list.editingBlockedReason !== baseline.editingBlockedReason ||
      (baseline.sourcePresent && !list.sourcePresent)
    ) {
      issues.push(issue(path, "read-only", "campaign.presentation.validation.read-only-marker-list"));
    }
    if (baseline.editingBlockedReason && !markerListEqual(list, baseline)) {
      issues.push(issue(path, "structure", "campaign.presentation.validation.marker-blocked"));
    }
  }

  let lastOrdinal = -1;
  let newMarkerSeen = false;
  const ordinals = new Set<number>();
  list.markers.forEach((marker, index) => {
    const markerPath = `${path}.markers.${index}`;
    validateText(issues, `${markerPath}.name`, marker.name, 128);
    validateDecimalText(issues, `${markerPath}.x`, marker.x, -100_000, 100_000);
    validateDecimalText(issues, `${markerPath}.y`, marker.y, -100_000, 100_000);
    validateDecimalText(issues, `${markerPath}.rotation`, marker.rotation, -10_000, 10_000);
    validateDecimalText(issues, `${markerPath}.scale`, marker.scale, -100, 100);

    if (marker.sourceOrdinal === undefined) {
      newMarkerSeen = true;
      if (!marker.name || !marker.x || !marker.y) {
        issues.push(issue(markerPath, "required", "campaign.presentation.validation.new-marker-required"));
      }
      if (marker.sourceExtensionsPresent || Object.keys(marker.sourceAttributes ?? {}).length > 0) {
        issues.push(issue(markerPath, "read-only", "campaign.presentation.validation.new-marker-extension"));
      }
      return;
    }

    if (
      !Number.isInteger(marker.sourceOrdinal) ||
      marker.sourceOrdinal < 0 ||
      newMarkerSeen ||
      marker.sourceOrdinal <= lastOrdinal ||
      ordinals.has(marker.sourceOrdinal)
    ) {
      issues.push(issue(markerPath, "structure", "campaign.presentation.validation.marker-order"));
    }
    ordinals.add(marker.sourceOrdinal);
    lastOrdinal = marker.sourceOrdinal;

    const source = baseline?.markers.find(
      (candidate) => candidate.sourceOrdinal === marker.sourceOrdinal
    );
    if (baseline && !source) {
      issues.push(issue(markerPath, "structure", "campaign.presentation.validation.marker-source"));
    } else if (
      source &&
      (!recordEqual(marker.sourceAttributes, source.sourceAttributes) ||
        marker.sourceExtensionsPresent !== source.sourceExtensionsPresent)
    ) {
      issues.push(issue(markerPath, "read-only", "campaign.presentation.validation.read-only-marker-extension"));
    }
  });
}

function validateIntegerText(
  issues: BattlePresentationDraftIssue[],
  path: string,
  value: string | undefined,
  minimum: number,
  maximum: number,
  allowEmpty: boolean
): void {
  if (value === undefined) return;
  const text = value.trim();
  if (!text && allowEmpty) return;
  if (!INTEGER_TEXT.test(text)) {
    issues.push(issue(path, "format", "campaign.presentation.validation.integer", { minimum, maximum }));
    return;
  }
  const parsed = Number(text);
  if (!Number.isSafeInteger(parsed) || parsed < minimum || parsed > maximum) {
    issues.push(issue(path, "range", "campaign.presentation.validation.range", { minimum, maximum }));
  }
}

function parseIntegerText(value: string | undefined): number | undefined {
  if (value === undefined || value.trim() === "" || !INTEGER_TEXT.test(value.trim())) {
    return undefined;
  }
  const parsed = Number(value.trim());
  return Number.isSafeInteger(parsed) ? parsed : undefined;
}

function validateDecimalText(
  issues: BattlePresentationDraftIssue[],
  path: string,
  value: string | undefined,
  minimum: number,
  maximum: number
): void {
  if (value === undefined || value.trim() === "") return;
  const parsed = Number(value.trim());
  if (!Number.isFinite(parsed)) {
    issues.push(issue(path, "format", "campaign.presentation.validation.decimal"));
    return;
  }
  if (parsed < minimum || parsed > maximum) {
    issues.push(issue(path, "range", "campaign.presentation.validation.range", { minimum, maximum }));
  }
}

function validateText(
  issues: BattlePresentationDraftIssue[],
  path: string,
  value: string | undefined,
  maximum: number
): void {
  if (value === undefined) return;
  if (new TextEncoder().encode(value).length > maximum || CONTROL_CHARACTER.test(value)) {
    issues.push(issue(path, "length", "campaign.presentation.validation.text", { maximum }));
  }
}

function issue(
  path: string,
  code: BattlePresentationDraftIssue["code"],
  messageKey: string,
  messageParams?: Readonly<Record<string, string | number>>
): BattlePresentationDraftIssue {
  return { path, code, messageKey, ...(messageParams ? { messageParams } : {}) };
}

function recordEqual(
  left: Readonly<Record<string, string>> | undefined,
  right: Readonly<Record<string, string>> | undefined
): boolean {
  const leftEntries = Object.entries(left ?? {}).sort(([a], [b]) => a.localeCompare(b));
  const rightEntries = Object.entries(right ?? {}).sort(([a], [b]) => a.localeCompare(b));
  return JSON.stringify(leftEntries) === JSON.stringify(rightEntries);
}

function markerListEqual(
  left: CanonicalBattlePresentationMarkerList,
  right: CanonicalBattlePresentationMarkerList
): boolean {
  return JSON.stringify(left) === JSON.stringify(right);
}
