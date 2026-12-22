import type {
  CanonicalArmyDefinitionCatalog,
  CanonicalBattlePresentationProject,
  CanonicalCardDefinitionCatalog,
  CanonicalCommanderDefinitionProject,
  CanonicalGeneralPortraitProject,
  CanonicalStringTableProject
} from "../types/contracts";
import type { EditorModuleNavigationTarget } from "../commands/contracts";
import { entryValue } from "../features/string-tables/model";
import {
  LOCALE_MESSAGE_BUNDLE_API_VERSION,
  type LocaleMessageBundleContribution
} from "../i18n/contracts";
import { useWorkspaceStore } from "../stores/workspace";
import {
  GLOBAL_SEARCH_PROVIDER_API_VERSION,
  type GlobalSearchContext,
  type GlobalSearchProviderContribution,
  type GlobalSearchResult
} from "./contracts";

const MAX_STRING_TABLE_SCAN = 6000;

interface EntitySearchWorkspace {
  readonly armyDefinitions: CanonicalArmyDefinitionCatalog | null;
  readonly cardDefinitions: CanonicalCardDefinitionCatalog | null;
  readonly commanderDefinitions: CanonicalCommanderDefinitionProject | null;
  readonly generalPortraits: CanonicalGeneralPortraitProject | null;
  readonly stringTables: CanonicalStringTableProject | null;
  readonly battlePresentation: CanonicalBattlePresentationProject | null;
}

interface SearchCollector {
  add(result: GlobalSearchResult, searchable: readonly string[]): void;
  finish(): readonly GlobalSearchResult[];
}

export const armyEntitySearchProvider = defineProvider(
  "armies.entity-search",
  "兵种定义",
  "Army definitions",
  searchArmies
);

export const cardEntitySearchProvider = defineProvider(
  "cards.entity-search",
  "卡片定义",
  "Card definitions",
  searchCards
);

export const commanderEntitySearchProvider = defineProvider(
  "general-portraits.commander-definitions.entity-search",
  "将领",
  "Generals",
  searchCommanders
);

export const portraitEntitySearchProvider = defineProvider(
  "general-portraits.entity-search",
  "将领",
  "Generals",
  searchPortraits
);

export const stringTableEntitySearchProvider = defineProvider(
  "string-tables.entity-search",
  "本地化字符串",
  "Localized strings",
  searchStringTables
);

export const campaignEntitySearchProvider = defineProvider(
  "campaign.entity-search",
  "战役呈现",
  "Campaign presentation",
  searchCampaignPresentation
);

function defineProvider(
  id: string,
  zhLabel: string,
  enLabel: string,
  search: GlobalSearchProviderContribution["search"]
): GlobalSearchProviderContribution {
  return Object.freeze({
    apiVersion: GLOBAL_SEARCH_PROVIDER_API_VERSION,
    id,
    label: zhLabel,
    labelKey: `${id}.label`,
    order: 20,
    minimumQueryLength: 2,
    search,
    localeMessages: providerMessages(id, zhLabel, enLabel)
  });
}

async function searchArmies(context: GlobalSearchContext): Promise<readonly GlobalSearchResult[]> {
  const workspace = await workspaceStore();
  const collector = createCollector(context);
  for (const [groupIndex, group] of (workspace.armyDefinitions?.groups ?? []).entries()) {
    for (const [definitionIndex, definition] of group.definitions.entries()) {
      if (context.signal.aborted) return [];
      collector.add(
        entityResult({
          id: `army:${groupIndex}:${definitionIndex}`,
          title: definition.armyType,
          subtitle: localized(
            context.locale,
            `兵种 · ${group.countryId} · 攻击 ${definition.minAttack}-${definition.maxAttack}`,
            `Army · ${group.countryId} · Attack ${definition.minAttack}-${definition.maxAttack}`
          ),
          moduleId: "armies",
          target: {
            kind: "army-definition",
            params: { countryId: group.countryId, armyType: definition.armyType }
          },
          keywords: [group.countryId, definition.armyType, ...Object.keys(definition.attributes)],
          locale: context.locale,
          exists: () => workspace.armyDefinitions?.groups.some(
            (candidate) => candidate.countryId === group.countryId &&
              candidate.definitions.some((item) => item.armyType === definition.armyType)
          ) ?? false
        }),
        [group.countryId, definition.armyType, ...Object.keys(definition.attributes)]
      );
    }
  }
  return collector.finish();
}

async function searchCards(context: GlobalSearchContext): Promise<readonly GlobalSearchResult[]> {
  const workspace = await workspaceStore();
  const collector = createCollector(context);
  for (const [groupIndex, group] of (workspace.cardDefinitions?.groups ?? []).entries()) {
    for (const [definitionIndex, definition] of group.definitions.entries()) {
      if (context.signal.aborted) return [];
      const localizedTitle = gameText(workspace.stringTables, definition.title)
        || gameText(workspace.stringTables, definition.name)
        || chineseLiteral(definition.title)
        || chineseLiteral(definition.name)
        || `卡片 ${definition.id}`;
      collector.add(
        entityResult({
          id: `card:${groupIndex}:${definitionIndex}`,
          title: localizedTitle,
          subtitle: localized(
            context.locale,
            `卡片 · ${group.countryId} · ${definition.cardType || definition.relatedArmyId}`,
            `Card · ${group.countryId} · ${definition.cardType || definition.relatedArmyId}`
          ),
          moduleId: "cards",
          target: {
            kind: "card-definition",
            params: {
              countryId: group.countryId,
              id: definition.id,
              relatedArmyId: definition.relatedArmyId,
              name: definition.name
            }
          },
          keywords: [
            localizedTitle,
            group.countryId,
            definition.id,
            definition.name,
            definition.title,
            definition.relatedArmyId,
            definition.intro,
            ...Object.keys(definition.attributes)
          ],
          locale: context.locale,
          exists: () => workspace.cardDefinitions?.groups.some(
            (candidate) => candidate.countryId === group.countryId &&
              candidate.definitions.some((item) =>
                item.id === definition.id &&
                item.relatedArmyId === definition.relatedArmyId &&
                item.name === definition.name
              )
          ) ?? false
        }),
        [
          localizedTitle,
          group.countryId,
          definition.id,
          definition.name,
          definition.title,
          definition.relatedArmyId,
          definition.intro,
          ...Object.keys(definition.attributes)
        ]
      );
    }
  }
  return collector.finish();
}

async function searchCommanders(
  context: GlobalSearchContext
): Promise<readonly GlobalSearchResult[]> {
  const workspace = await workspaceStore();
  const collector = createCollector(context);
  for (const [index, commander] of (
    workspace.commanderDefinitions?.commanders ?? []
  ).entries()) {
    if (context.signal.aborted) return [];
    const localizedName = gameText(workspace.stringTables, commander.name) || commander.name;
    collector.add(
      entityResult({
        id: `commander:${index}`,
        title: localizedName,
        subtitle: localized(
          context.locale,
          `将领 · ${commander.country} · 军衔 ${commander.rank}`,
          `Commander · ${commander.country} · Rank ${commander.rank}`
        ),
        moduleId: "general-portraits",
        target: {
          kind: "commander-definition",
          params: { name: commander.name }
        },
        keywords: [localizedName, commander.name, commander.country, ...Object.keys(commander.sourceAttributes ?? {})],
        locale: context.locale,
        exists: () => workspace.commanderDefinitions?.commanders.some(
          (candidate) => candidate.name === commander.name
        ) ?? false
      }),
      [localizedName, commander.name, commander.country, ...Object.keys(commander.sourceAttributes ?? {})]
    );
  }
  return collector.finish();
}

async function searchPortraits(
  context: GlobalSearchContext
): Promise<readonly GlobalSearchResult[]> {
  const workspace = await workspaceStore();
  const collector = createCollector(context);
  for (const [index, portrait] of (workspace.generalPortraits?.portraits ?? []).entries()) {
    if (context.signal.aborted) return [];
    collector.add(
      entityResult({
        id: `portrait:${index}`,
        title: portrait.name,
        subtitle: localized(
          context.locale,
          `立绘 · ${portrait.resolvedFileName ?? portrait.logicalFileName}`,
          `Portrait · ${portrait.resolvedFileName ?? portrait.logicalFileName}`
        ),
        moduleId: "general-portraits",
        target: {
          kind: "general-portrait",
          params: { name: portrait.name }
        },
        keywords: [portrait.name, portrait.logicalFileName, portrait.resolvedFileName ?? ""],
        locale: context.locale,
        exists: () => workspace.generalPortraits?.portraits.some(
          (candidate) => candidate.name === portrait.name
        ) ?? false
      }),
      [portrait.name, portrait.logicalFileName, portrait.resolvedFileName ?? ""]
    );
  }
  return collector.finish();
}

async function searchStringTables(
  context: GlobalSearchContext
): Promise<readonly GlobalSearchResult[]> {
  const workspace = await workspaceStore();
  const collector = createCollector(context);
  let scanned = 0;
  for (const [documentIndex, document] of (
    workspace.stringTables?.documents ?? []
  ).entries()) {
    for (const [entryIndex, entry] of document.entries.entries()) {
      if (context.signal.aborted) return [];
      if (scanned++ >= MAX_STRING_TABLE_SCAN) return collector.finish();
      collector.add(
        entityResult({
          id: `string:${documentIndex}:${entryIndex}`,
          title: entry.key,
          subtitle: `${document.locale.toUpperCase()} · ${document.device} · ${entry.value}`,
        moduleId: "cards",
          target: {
            kind: "string-table-entry",
            params: {
              locale: document.locale,
              device: document.device,
              key: entry.key
            }
          },
          keywords: [entry.key, entry.value, document.fileName, document.locale, document.device],
          locale: context.locale,
          exists: () => workspace.stringTables?.documents.some(
            (candidate) => candidate.locale === document.locale &&
              candidate.device === document.device &&
              candidate.entries.some((item) => item.key === entry.key)
          ) ?? false
        }),
        [entry.key, entry.value, document.fileName, document.locale, document.device]
      );
    }
  }
  return collector.finish();
}

async function searchCampaignPresentation(
  context: GlobalSearchContext
): Promise<readonly GlobalSearchResult[]> {
  const workspace = await workspaceStore();
  const collector = createCollector(context);
  for (const [index, battle] of (workspace.battlePresentation?.battles ?? []).entries()) {
    if (context.signal.aborted) return [];
    const identity = `${battle.series}:${battle.level}`;
    collector.add(
      entityResult({
        id: `battle:${index}`,
        title: battle.title || battle.name || identity,
        subtitle: localized(
          context.locale,
          `战役 · ${battle.series} · 关卡 ${battle.level}`,
          `Campaign · ${battle.series} · Level ${battle.level}`
        ),
        moduleId: "campaign",
        target: {
          kind: "battle-presentation",
          params: { series: battle.series, level: battle.level }
        },
        keywords: [
          battle.name,
          battle.title ?? "",
          battle.series,
          String(battle.level),
          battle.age ?? ""
        ],
        locale: context.locale,
        exists: () => workspace.battlePresentation?.battles.some(
          (candidate) => candidate.series === battle.series && candidate.level === battle.level
        ) ?? false
      }),
      [
        battle.name,
        battle.title ?? "",
        battle.series,
        String(battle.level),
        battle.age ?? ""
      ]
    );
  }
  return collector.finish();
}

async function workspaceStore(): Promise<EntitySearchWorkspace> {
  return useWorkspaceStore();
}

function createCollector(context: GlobalSearchContext): SearchCollector {
  const results: GlobalSearchResult[] = [];
  const ids = new Set<string>();
  const limit = Math.max(1, Math.min(context.limit, 50));
  return {
    add(result, searchable) {
      if (context.signal.aborted || ids.has(result.id)) return;
      const normalized = searchable.map(normalizeSearchText).join(" ");
      if (!normalized.includes(context.normalizedQuery)) return;
      ids.add(result.id);
      results.push(Object.freeze({
        ...result,
        score: result.score ?? scoreMatch(searchable, context.normalizedQuery)
      }));
      trimToTopResults(results, limit, context.locale);
    },
    finish() {
      return Object.freeze(results.sort((left, right) =>
        (right.score ?? 0) - (left.score ?? 0) ||
        left.title.localeCompare(right.title, context.locale)
      ));
    }
  };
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

function entityResult(input: {
  id: string;
  title: string;
  subtitle: string;
  moduleId: string;
  target: EditorModuleNavigationTarget;
  keywords: readonly string[];
  locale: string;
  exists(): boolean;
}): GlobalSearchResult {
  return {
    id: input.id,
    title: input.title,
    subtitle: input.subtitle,
    moduleId: input.moduleId,
    keywords: input.keywords,
    activate: (runtime) => {
      if (!input.exists()) {
        throw new Error(localized(
          input.locale,
          `搜索结果 ${input.title} 已不在当前工程中。`,
          `Search result ${input.title} is no longer in the project.`
        ));
      }
      if (!runtime.navigateToModule(input.moduleId, input.target)) {
        throw new Error(localized(
          input.locale,
          `${input.moduleId} 工作区当前不可用。`,
          `${input.moduleId} workspace is unavailable.`
        ));
      }
    }
  };
}

function providerMessages(
  id: string,
  zhLabel: string,
  enLabel: string
): readonly LocaleMessageBundleContribution[] {
  return Object.freeze([
    Object.freeze({
      apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
      id: `${id}.zh-cn`,
      locale: "zh-CN",
      namespace: id,
      messages: Object.freeze({ [`${id}.label`]: zhLabel })
    }),
    Object.freeze({
      apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
      id: `${id}.en-us`,
      locale: "en-US",
      namespace: id,
      messages: Object.freeze({ [`${id}.label`]: enLabel })
    })
  ]);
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

function gameText(project: CanonicalStringTableProject | null, key: string): string {
  if (!key) return "";
  return entryValue(project, "cn", "desktop", key) ?? "";
}

function chineseLiteral(value: string): string {
  return /[\u3400-\u9fff]/u.test(value) ? value : "";
}

function localized(locale: string, zhCN: string, enUS: string): string {
  return locale.toLowerCase().startsWith("en") ? enUS : zhCN;
}
