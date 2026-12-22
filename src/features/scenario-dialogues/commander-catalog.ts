import type {
  CanonicalCommanderReferenceIndex,
  CanonicalGeneralPortraitProject
} from "../../types/contracts";

export type DialogueCommanderResolution =
  | "resolved"
  | "missing-asset"
  | "unresolved"
  | "unverified";

export interface DialogueCommanderOption {
  readonly name: string;
  readonly logicalFileName: string;
  readonly resolvedFileName?: string;
  readonly pixelWidth?: number;
  readonly pixelHeight?: number;
  readonly dialogueReferenceCount: number;
}

export interface DialogueCommanderCatalog {
  readonly authoritative: boolean;
  readonly complete: boolean;
  readonly options: readonly DialogueCommanderOption[];
}

export function createDialogueCommanderCatalog(
  portraits: CanonicalGeneralPortraitProject | null | undefined,
  referenceIndex: CanonicalCommanderReferenceIndex | null | undefined
): DialogueCommanderCatalog {
  const referenceCounts = new Map(
    (referenceIndex?.identities ?? []).map((identity) => [
      identity.name,
      identity.dialogueReferenceCount
    ])
  );
  return {
    authoritative: portraits?.initialized === true,
    complete: portraits?.complete === true,
    options: (portraits?.portraits ?? []).map((portrait) => ({
      name: portrait.name,
      logicalFileName: portrait.logicalFileName,
      ...(portrait.resolvedFileName
        ? { resolvedFileName: portrait.resolvedFileName }
        : {}),
      ...(portrait.pixelWidth === undefined ? {} : { pixelWidth: portrait.pixelWidth }),
      ...(portrait.pixelHeight === undefined ? {} : { pixelHeight: portrait.pixelHeight }),
      dialogueReferenceCount: referenceCounts.get(portrait.name) ?? 0
    }))
  };
}

export function dialogueCommanderResolution(
  catalog: DialogueCommanderCatalog | null | undefined,
  name: string
): DialogueCommanderResolution {
  if (!catalog?.authoritative) return "unverified";
  const option = catalog.options.find((candidate) => candidate.name === name);
  if (!option) return "unresolved";
  return option.resolvedFileName ? "resolved" : "missing-asset";
}

export function preferredDialogueCommander(
  catalog: DialogueCommanderCatalog | null | undefined
): string {
  const options = catalog?.options ?? [];
  return options.find((option) => option.name === "Guider" && option.resolvedFileName)?.name
    ?? options.find((option) => option.resolvedFileName)?.name
    ?? "Guider";
}
