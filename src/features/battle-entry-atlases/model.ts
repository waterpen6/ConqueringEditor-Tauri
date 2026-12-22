import type {
  BattleEntryTitleLocale,
  BattlePresentationIdentity,
  CanonicalBattleEntryAtlasProject,
  CanonicalBattleEntrySprite
} from "../../types/contracts";

export const BATTLE_ENTRY_ATLASES_IMPORT_ID = "project-battle-entry-atlases";

export const BATTLE_ENTRY_TITLE_LOCALES: readonly BattleEntryTitleLocale[] = Object.freeze([
  "zhCn",
  "default",
  "zhTw",
  "ja",
  "ko",
  "ru"
]);

export function battleEntryIdentityKey(identity: BattlePresentationIdentity): string {
  return `${identity.series}:${identity.level}`;
}

export function battleEntryIdentities(
  project: CanonicalBattleEntryAtlasProject | null
): BattlePresentationIdentity[] {
  const identities = new Map<string, BattlePresentationIdentity>();
  for (const sprite of project?.sprites ?? []) {
    const key = battleEntryIdentityKey(sprite.identity);
    if (!identities.has(key)) identities.set(key, { ...sprite.identity });
  }
  return [...identities.values()];
}

export function battleEntrySprite(
  project: CanonicalBattleEntryAtlasProject | null,
  identity: BattlePresentationIdentity | null,
  kind: "button" | "title",
  locale?: BattleEntryTitleLocale
): CanonicalBattleEntrySprite | null {
  if (!project || !identity) return null;
  return project.sprites.find((sprite) =>
    sprite.kind === kind
      && sprite.locale === locale
      && sprite.identity.series === identity.series
      && sprite.identity.level === identity.level
  ) ?? null;
}

export function battleEntryTitleTemplate(
  project: CanonicalBattleEntryAtlasProject | null,
  locale: BattleEntryTitleLocale
): CanonicalBattleEntrySprite | null {
  return battleEntrySprite(project, { series: "axis", level: 1 }, "title", locale);
}
