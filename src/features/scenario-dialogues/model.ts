import type { CanonicalBattleDialogue } from "../../types/contracts";
import {
  dialogueCommanderResolution,
  type DialogueCommanderCatalog
} from "./commander-catalog";
import {
  resolveBattleDialogueLocalization,
  type BattleDialogueLocalizationCatalog
} from "./localization-catalog";

export const MAX_BATTLE_DIALOGUES = 1_000;
export const MAX_DIALOGUE_COMMANDER_BYTES = 64;
export const MAX_INLINE_DIALOGUE_BYTES = 127;
export const MAX_DIALOGUE_NUMBER = 1_000_000;

export interface BattleDialogueDraft extends CanonicalBattleDialogue {
  readonly key: string;
}

export interface BattleDialogueDraftIssue {
  readonly path: string;
  readonly code:
    | "required"
    | "format"
    | "range"
    | "length"
    | "duplicate"
    | "limit"
    | "reference";
  readonly messageKey: string;
  readonly messageParams?: Readonly<Record<string, string | number>>;
}

let nextDraftKey = 0;
const encoder = new TextEncoder();
const CONTROL_CHARACTER = /[\u0000-\u001F\u007F-\u009F]/;

export function createBattleDialogueDrafts(
  dialogues: readonly CanonicalBattleDialogue[]
): BattleDialogueDraft[] {
  return dialogues.map((dialogue) => ({ ...dialogue, key: createDraftKey() }));
}

export function appendBattleDialogueDraft(
  dialogues: readonly BattleDialogueDraft[],
  commander = "Guider",
  text: string | null = null
): BattleDialogueDraft[] {
  if (dialogues.length >= MAX_BATTLE_DIALOGUES) return [...dialogues];
  const occupied = new Set(
    dialogues
      .filter((dialogue) => dialogue.commander === commander)
      .map((dialogue) => dialogue.index)
  );
  let index = 1;
  while (occupied.has(index) && index < MAX_DIALOGUE_NUMBER) index += 1;
  return [
    ...dialogues,
    {
      key: createDraftKey(),
      commander,
      text,
      index,
      atRound: 1,
      left: false
    }
  ];
}

export function serializeBattleDialogueDrafts(
  dialogues: readonly BattleDialogueDraft[]
): CanonicalBattleDialogue[] {
  return dialogues.map(({ key: _key, ...dialogue }) => ({ ...dialogue }));
}

export function battleDialoguesEqual(
  drafts: readonly BattleDialogueDraft[],
  baseline: readonly CanonicalBattleDialogue[]
): boolean {
  return JSON.stringify(serializeBattleDialogueDrafts(drafts)) === JSON.stringify(baseline);
}

export function validateBattleDialogueDrafts(
  dialogues: readonly BattleDialogueDraft[],
  commanderCatalog?: DialogueCommanderCatalog,
  localizationCatalog?: BattleDialogueLocalizationCatalog
): readonly BattleDialogueDraftIssue[] {
  const issues: BattleDialogueDraftIssue[] = [];
  if (dialogues.length > MAX_BATTLE_DIALOGUES) {
    issues.push(issue("dialogues", "limit", "campaign.dialogues.validation.limit", {
      maximum: MAX_BATTLE_DIALOGUES
    }));
  }

  const identities = new Set<string>();
  dialogues.forEach((dialogue, position) => {
    const path = `dialogues[${position}]`;
    if (!dialogue.commander.trim()) {
      issues.push(issue(
        `${path}.commander`,
        "required",
        "campaign.dialogues.validation.commander-required"
      ));
    } else if (
      dialogue.commander !== dialogue.commander.trim()
      || CONTROL_CHARACTER.test(dialogue.commander)
    ) {
      issues.push(issue(
        `${path}.commander`,
        "format",
        "campaign.dialogues.validation.commander-format"
      ));
    } else if (byteLength(dialogue.commander) > MAX_DIALOGUE_COMMANDER_BYTES) {
      issues.push(issue(
        `${path}.commander`,
        "length",
        "campaign.dialogues.validation.commander-length",
        { maximum: MAX_DIALOGUE_COMMANDER_BYTES }
      ));
    } else {
      const resolution = dialogueCommanderResolution(commanderCatalog, dialogue.commander);
      if (resolution === "unresolved") {
        issues.push(issue(
          `${path}.commander`,
          "reference",
          "campaign.dialogues.validation.commander-unresolved"
        ));
      } else if (resolution === "missing-asset") {
        issues.push(issue(
          `${path}.commander`,
          "reference",
          "campaign.dialogues.validation.commander-asset-missing"
        ));
      }
    }

    if (
      dialogue.text !== null
      && (CONTROL_CHARACTER.test(dialogue.text)
        || byteLength(dialogue.text) > MAX_INLINE_DIALOGUE_BYTES)
    ) {
      issues.push(issue(
        `${path}.text`,
        "length",
        "campaign.dialogues.validation.text",
        { maximum: MAX_INLINE_DIALOGUE_BYTES }
      ));
    }
    if (dialogue.text === null && localizationCatalog) {
      const localization = resolveBattleDialogueLocalization(localizationCatalog, dialogue);
      if (localization.authoritative && localization.missingCount > 0) {
        issues.push(issue(
          `${path}.text`,
          "reference",
          "campaign.dialogues.validation.localization-missing",
          {
            key: localization.key ?? "",
            count: localization.missingCount
          }
        ));
      }
    }
    validateNumber(issues, `${path}.index`, dialogue.index, "index");
    validateNumber(issues, `${path}.atRound`, dialogue.atRound, "at-round");

    const identity = `${dialogue.commander}\u0000${dialogue.index}`;
    if (identities.has(identity)) {
      issues.push(issue(
        `${path}.index`,
        "duplicate",
        "campaign.dialogues.validation.duplicate"
      ));
    }
    identities.add(identity);
  });
  return issues;
}

export function dialogueByteLength(value: string): number {
  return byteLength(value);
}

function validateNumber(
  issues: BattleDialogueDraftIssue[],
  path: string,
  value: number,
  field: "index" | "at-round"
): void {
  if (!Number.isInteger(value) || value < 1 || value > MAX_DIALOGUE_NUMBER) {
    issues.push(issue(
      path,
      "range",
      `campaign.dialogues.validation.${field}`,
      { maximum: MAX_DIALOGUE_NUMBER }
    ));
  }
}

function byteLength(value: string): number {
  return encoder.encode(value).byteLength;
}

function createDraftKey(): string {
  nextDraftKey += 1;
  return `dialogue-draft-${nextDraftKey}`;
}

function issue(
  path: string,
  code: BattleDialogueDraftIssue["code"],
  messageKey: string,
  messageParams?: Readonly<Record<string, string | number>>
): BattleDialogueDraftIssue {
  return { path, code, messageKey, ...(messageParams ? { messageParams } : {}) };
}
