import { computed, ref, shallowRef } from "vue";
import { defineStore } from "pinia";
import type { CanonicalDiplomacyRules } from "../../types/contracts";
import {
  createDiplomacyDraft,
  diplomacyDraftEqual,
  diplomacyFingerprint,
  serializeDiplomacyDraft,
  withDiplomacyRelation,
  type DiplomacyCellState,
  type DiplomacyDraft
} from "./model";

interface DiplomacyDraftSession {
  readonly baseline: CanonicalDiplomacyRules | null;
  readonly draft: DiplomacyDraft;
  readonly conflict: boolean;
}

export const useDiplomacyEditorStore = defineStore("diplomacy-editor", () => {
  const selectedImportId = ref("");
  const sessions = shallowRef<Readonly<Record<string, DiplomacyDraftSession>>>({});
  const activeSession = computed(() => sessions.value[selectedImportId.value] ?? null);
  const draft = computed(() => activeSession.value?.draft ?? createDiplomacyDraft(null));
  const localDirty = computed(() => {
    const session = activeSession.value;
    return session ? !diplomacyDraftEqual(session.draft, session.baseline) : false;
  });
  const conflict = computed(() => activeSession.value?.conflict ?? false);
  const dirtySessions = computed(() => Object.entries(sessions.value)
    .filter(([, session]) => !diplomacyDraftEqual(session.draft, session.baseline)));

  function selectImport(importId: string): void {
    selectedImportId.value = importId;
  }

  function retainFailedDraft(importId: string, value: DiplomacyDraft, baseline: CanonicalDiplomacyRules | null | undefined): void {
    writeSession(importId, { baseline: cloneRules(baseline), draft: value, conflict: false });
  }

  function syncAuthoritative(
    importId: string,
    rules: CanonicalDiplomacyRules | null | undefined,
    force = false
  ): void {
    const authoritative = cloneRules(rules);
    const current = sessions.value[importId];
    if (!current || force) {
      writeSession(importId, {
        baseline: authoritative,
        draft: createDiplomacyDraft(authoritative),
        conflict: false
      });
      return;
    }
    if (diplomacyFingerprint(current.baseline) === diplomacyFingerprint(authoritative)) return;
    if (
      diplomacyFingerprint(serializeDiplomacyDraft(current.draft))
      === diplomacyFingerprint(authoritative)
    ) {
      writeSession(importId, {
        baseline: authoritative,
        draft: createDiplomacyDraft(authoritative),
        conflict: false
      });
      return;
    }
    if (!diplomacyDraftEqual(current.draft, current.baseline)) {
      writeSession(importId, {
        baseline: authoritative,
        draft: current.draft,
        conflict: true
      });
      return;
    }
    writeSession(importId, {
      baseline: authoritative,
      draft: createDiplomacyDraft(authoritative),
      conflict: false
    });
  }

  function updateDraft(patch: Partial<Omit<DiplomacyDraft, "relations">>): void {
    mutateActive((session) => ({
      ...session,
      draft: { ...session.draft, ...patch }
    }));
  }

  function updateRelation(first: string, second: string, state: DiplomacyCellState): void {
    mutateActive((session) => ({
      ...session,
      draft: withDiplomacyRelation(session.draft, first, second, state)
    }));
  }

  function reloadAuthoritative(): void {
    const session = activeSession.value;
    if (!session) return;
    writeSession(selectedImportId.value, {
      baseline: cloneRules(session.baseline),
      draft: createDiplomacyDraft(session.baseline),
      conflict: false
    });
  }

  function writeSession(importId: string, session: DiplomacyDraftSession): void {
    sessions.value = { ...sessions.value, [importId]: session };
  }

  function mutateActive(
    transform: (session: DiplomacyDraftSession) => DiplomacyDraftSession
  ): void {
    const importId = selectedImportId.value;
    const session = sessions.value[importId];
    if (!importId || !session) return;
    writeSession(importId, transform(session));
  }

  return {
    activeSession,
    conflict,
    draft,
    dirtySessions,
    localDirty,
    reloadAuthoritative,
    retainFailedDraft,
    selectImport,
    selectedImportId,
    syncAuthoritative,
    updateDraft,
    updateRelation
  };
});

function cloneRules(
  rules: CanonicalDiplomacyRules | null | undefined
): CanonicalDiplomacyRules | null {
  return rules
    ? { ...rules, relations: rules.relations.map((relation) => ({ ...relation })) }
    : null;
}
