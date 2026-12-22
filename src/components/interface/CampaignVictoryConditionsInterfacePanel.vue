<script setup lang="ts">
import { AlertTriangle, Clock3, Search, Target, Trophy } from "@lucide/vue";
import { computed, ref, watch } from "vue";
import { campaignBattleIntroCopy } from "../../features/campaign-victory-conditions/model";
import { effectiveVictoryGroups, victoryGroupSummary } from "../../features/gameplay/victory-display";
import { STRING_TABLES_IMPORT_ID } from "../../features/string-tables/model";
import {
  BATTLE_PRESENTATION_IMPORT_ID,
  battlePresentationIdentityKey
} from "../../features/battle-presentation/model";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type { CanonicalBattlePresentation, ImportPreview } from "../../types/contracts";
import CampaignVictoryConditionsForm from "../campaign/CampaignVictoryConditionsForm.vue";

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const search = ref("");
const selectedBattleKey = ref("");
const localError = ref("");
const loadingScenarioResourceId = ref("");

const battles = computed(() => workspace.battlePresentation?.battles ?? []);
const visibleBattles = computed(() => {
  const query = search.value.trim().toLocaleLowerCase();
  if (!query) return battles.value;
  return battles.value.filter((battle) =>
    [battle.name, battle.series, battleDisplayTitle(battle), battle.age ?? ""]
      .some((value) => value.toLocaleLowerCase().includes(query))
  );
});
const selectedBattle = computed(() =>
  battles.value.find((battle) => battlePresentationIdentityKey(battle) === selectedBattleKey.value) ?? null
);
const selectedRuntimeEntry = computed(() => {
  const battle = selectedBattle.value;
  if (!battle) return null;
  return (workspace.scenarioRuntimeIdentity?.entries ?? []).find((entry) =>
    entry.mode === "battle"
    && entry.series === battle.series
    && entry.level === battle.level
  ) ?? null;
});
const selectedScenarioArtifact = computed(() => {
  const runtime = selectedRuntimeEntry.value;
  if (!runtime) return null;
  const fileNames = new Set([
    runtime.scenarioFileName,
    ...(runtime.runtimeFileNames ?? [])
  ].map(normalizedFileName));
  return workspace.importedScenarioArtifacts.find((artifact): artifact is ImportPreview & {
    scenario: NonNullable<ImportPreview["scenario"]>;
  } => Boolean(
    artifact.scenario?.mode === "battle"
    && fileNames.has(normalizedFileName(artifact.scenario.fileName))
  )) ?? null;
});
const busy = computed(() => Boolean(workspace.busyAction));
const editDisabled = computed(() => busy.value || !workspace.battlePresentationEditSupported);
const errorMessage = computed(() => {
  if (localError.value) return localError.value;
  return workspace.battlePresentationEditMessage
    ? locale.localizeMessage(workspace.battlePresentationEditMessage)
    : "";
});
const dirty = computed(() =>
  workspace.summary?.dirtyImportIds.some((importId) =>
    importId === BATTLE_PRESENTATION_IMPORT_ID || importId === STRING_TABLES_IMPORT_ID
  ) ?? false
);

watch(
  battles,
  (available) => {
    if (available.some((battle) => battlePresentationIdentityKey(battle) === selectedBattleKey.value)) return;
    selectedBattleKey.value = available[0] ? battlePresentationIdentityKey(available[0]) : "";
  },
  { immediate: true }
);

watch(
  selectedRuntimeEntry,
  (entry) => {
    if (!entry || selectedScenarioArtifact.value || !entry.resourceId) return;
    void loadSelectedScenario(entry.resourceId);
  },
  { immediate: true }
);

function selectBattle(battle: CanonicalBattlePresentation): void {
  if (busy.value) return;
  selectedBattleKey.value = battlePresentationIdentityKey(battle);
  localError.value = "";
}

function battleGroups(battle: CanonicalBattlePresentation) {
  const entry = workspace.scenarioRuntimeIdentity?.entries.find(e => e.mode === 'battle' && e.series === battle.series && e.level === battle.level);
  return effectiveVictoryGroups(workspace.gameplayRules, entry?.scenarioFileName ?? '', battle);
}
const summaries = computed(() => {
  if (!selectedBattle.value) return { normal: '', great: '' };
  const groups = battleGroups(selectedBattle.value);
  return { normal: victoryGroupSummary(groups.victory, workspace.gameplayRules?.resources, selectedScenarioArtifact.value?.scenario),
    great: victoryGroupSummary(groups.greatVictory, workspace.gameplayRules?.resources, selectedScenarioArtifact.value?.scenario) };
});

function seriesLabel(series: string): string {
  const labels: Readonly<Record<string, string>> = {
    axis: "轴心国",
    allies: "同盟国",
    wto: "华约",
    nato: "北约",
    multiplay: "多人战役"
  };
  return labels[series] ?? series.toLocaleUpperCase();
}

function battleDisplayTitle(battle: CanonicalBattlePresentation): string {
  return campaignBattleIntroCopy(workspace.stringTables, battle).title;
}

async function loadSelectedScenario(resourceId: string): Promise<void> {
  if (loadingScenarioResourceId.value === resourceId) return;
  loadingScenarioResourceId.value = resourceId;
  try {
    await workspace.loadScenarioResource(resourceId, false);
  } finally {
    if (loadingScenarioResourceId.value === resourceId) loadingScenarioResourceId.value = "";
  }
}

function normalizedFileName(value: string): string {
  return value.replaceAll("\\", "/").split("/").pop()?.toLocaleLowerCase() ?? "";
}
</script>

<template>
  <section
    class="campaign-victory-interface-panel"
    :aria-busy="busy"
    aria-labelledby="campaign-victory-interface-title"
  >
    <header class="campaign-victory-interface-panel__header">
      <div>
        <span class="eyebrow"><Target :size="15" aria-hidden="true" />战役页面 · 第一弹窗</span>
        <h2 id="campaign-victory-interface-title">战役胜利条件</h2>
        <p>预览并调整战役文案、胜利目标和重大胜利目标。</p>
      </div>
      <span v-if="dirty" class="campaign-victory-interface-panel__dirty">未保存</span>
    </header>

    <p v-if="errorMessage" class="campaign-victory-interface-panel__alert" role="alert">
      <AlertTriangle :size="17" aria-hidden="true" />{{ errorMessage }}
    </p>

    <div v-if="battles.length" class="campaign-victory-interface-panel__body">
      <aside class="campaign-victory-interface-panel__catalog" aria-label="选择战役剧本">
        <label class="campaign-victory-interface-panel__search">
          <Search :size="16" aria-hidden="true" />
          <span class="visually-hidden">搜索战役剧本</span>
          <input v-model="search" type="search" placeholder="搜索剧本、系列或年代" />
        </label>
        <div class="campaign-victory-interface-panel__list">
          <button
            v-for="battle in visibleBattles"
            :key="battlePresentationIdentityKey(battle)"
            type="button"
            :class="{ 'is-active': battlePresentationIdentityKey(battle) === selectedBattleKey }"
            :aria-pressed="battlePresentationIdentityKey(battle) === selectedBattleKey"
            :disabled="busy"
            @click="selectBattle(battle)"
          >
            <span class="campaign-victory-interface-panel__list-icon"><Target :size="15" aria-hidden="true" /></span>
            <span>
              <strong>{{ battleDisplayTitle(battle) }}</strong>
              <small>{{ seriesLabel(battle.series) }} · 第 {{ battle.level }} 关</small>
            </span>
            <em>{{ battleGroups(battle).victory.turnLimit || '不限' }}</em>
          </button>
          <p v-if="!visibleBattles.length">没有匹配的剧本</p>
        </div>
      </aside>

      <div v-if="selectedBattle" class="campaign-victory-interface-panel__editor">
        <div class="campaign-victory-interface-panel__editor-heading">
          <div>
            <span>{{ seriesLabel(selectedBattle.series) }} · 第 {{ selectedBattle.level }} 关</span>
            <strong>{{ battleDisplayTitle(selectedBattle) }}</strong>
          </div>
          <dl>
            <div><dt><Clock3 :size="13" aria-hidden="true" />胜利</dt><dd :title="summaries.normal">{{ summaries.normal }}</dd></div>
            <div><dt><Trophy :size="13" aria-hidden="true" />重大</dt><dd :title="summaries.great">{{ summaries.great }}</dd></div>
          </dl>
        </div>
        <CampaignVictoryConditionsForm
          :battle="selectedBattle"
          :scenario="selectedScenarioArtifact?.scenario ?? null"
          :area-enable-state="selectedScenarioArtifact?.scenarioAreaEnableState ?? null"
          :busy="editDisabled"
          compact
        />
      </div>
      <div v-else class="campaign-victory-interface-panel__empty">从左侧选择一个剧本。</div>
    </div>

    <div v-else class="campaign-victory-interface-panel__empty campaign-victory-interface-panel__empty--large">
      <Target :size="30" aria-hidden="true" />
      <strong>尚未载入战役呈现数据</strong>
      <span>先载入游戏工程的战役数据，即可调整胜利条件。</span>
    </div>
  </section>
</template>

<style scoped>
.campaign-victory-interface-panel {
  width: 100%;
  min-width: 0;
  min-height: 100%;
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 14px;
  color: var(--text-primary);
  background: var(--surface-solid);
}

.campaign-victory-interface-panel__header,
.campaign-victory-interface-panel__header > div,
.campaign-victory-interface-panel__editor-heading,
.campaign-victory-interface-panel__editor-heading > div,
.campaign-victory-interface-panel__editor-heading dl,
.campaign-victory-interface-panel__editor-heading dl > div,
.campaign-victory-interface-panel__editor-heading dt,
.campaign-victory-interface-panel__alert,
.campaign-victory-interface-panel__list button,
.campaign-victory-interface-panel__list button > span:nth-child(2) {
  display: flex;
  align-items: center;
}

.campaign-victory-interface-panel__header {
  justify-content: space-between;
  gap: 14px;
  padding-bottom: 11px;
  border-bottom: 1px solid var(--border-subtle);
}

.campaign-victory-interface-panel__header > div {
  min-width: 0;
  display: grid;
  align-items: start;
  gap: 3px;
}

.campaign-victory-interface-panel__header .eyebrow {
  display: flex;
  align-items: center;
  gap: 5px;
  margin: 0;
  color: var(--accent);
  font-size: 0.64rem;
}

.campaign-victory-interface-panel__header h2,
.campaign-victory-interface-panel__header p {
  margin: 0;
}

.campaign-victory-interface-panel__header h2 {
  font-size: 1rem;
}

.campaign-victory-interface-panel__header p {
  color: var(--text-muted);
  font-size: 0.7rem;
}

.campaign-victory-interface-panel__dirty {
  flex: 0 0 auto;
  padding: 4px 8px;
  border: 1px solid color-mix(in srgb, var(--warning) 42%, var(--border-subtle));
  border-radius: 4px;
  color: var(--warning);
  font-size: 0.65rem;
  font-weight: 750;
}

.campaign-victory-interface-panel__alert {
  gap: 7px;
  margin: 0;
  padding: 8px 10px;
  border: 1px solid color-mix(in srgb, var(--danger) 44%, var(--border-subtle));
  color: var(--danger);
  background: color-mix(in srgb, var(--danger) 7%, var(--surface-solid));
  font-size: 0.7rem;
}

.campaign-victory-interface-panel__body {
  min-width: 0;
  min-height: 0;
  flex: 1 1 0;
  display: grid;
  grid-template-columns: minmax(190px, 248px) minmax(0, 1fr);
  overflow: hidden;
  border: 1px solid var(--border-subtle);
  border-radius: 5px;
}

.campaign-victory-interface-panel__catalog {
  min-width: 0;
  min-height: 0;
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  gap: 8px;
  padding: 8px;
  border-right: 1px solid var(--border-subtle);
  background: var(--surface-raised);
}

.campaign-victory-interface-panel__search {
  min-width: 0;
  height: 34px;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 0 8px;
  border: 1px solid var(--border-subtle);
  border-radius: 4px;
  color: var(--text-muted);
  background: var(--surface-solid);
}

.campaign-victory-interface-panel__search:focus-within {
  border-color: var(--accent);
}

.campaign-victory-interface-panel__search input {
  width: 100%;
  min-width: 0;
  border: 0;
  outline: 0;
  color: var(--text-primary);
  background: transparent;
  font: inherit;
  font-size: 0.7rem;
}

.campaign-victory-interface-panel__list {
  min-height: 0;
  display: grid;
  align-content: start;
  gap: 3px;
  overflow: auto;
}

.campaign-victory-interface-panel__list button {
  width: 100%;
  min-width: 0;
  gap: 7px;
  padding: 7px;
  border: 1px solid transparent;
  border-radius: 4px;
  color: var(--text-primary);
  background: transparent;
  text-align: left;
  cursor: pointer;
}

.campaign-victory-interface-panel__list button:hover:not(:disabled),
.campaign-victory-interface-panel__list button.is-active {
  border-color: var(--accent);
  background: var(--accent-soft);
}

.campaign-victory-interface-panel__list-icon {
  flex: 0 0 auto;
  width: 27px;
  height: 27px;
  display: grid;
  place-items: center;
  border: 1px solid var(--border-subtle);
  color: var(--accent);
  background: var(--surface-inset);
}

.campaign-victory-interface-panel__list button > span:nth-child(2) {
  min-width: 0;
  display: grid;
  align-items: start;
  gap: 2px;
}

.campaign-victory-interface-panel__list strong,
.campaign-victory-interface-panel__list small {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.campaign-victory-interface-panel__list strong {
  font-size: 0.68rem;
}

.campaign-victory-interface-panel__list small {
  color: var(--text-muted);
  font-size: 0.59rem;
}

.campaign-victory-interface-panel__list em {
  margin-left: auto;
  color: var(--text-muted);
  font: 0.65rem ui-monospace, SFMono-Regular, Consolas, monospace;
  font-style: normal;
}

.campaign-victory-interface-panel__list > p {
  margin: 12px 4px;
  color: var(--text-muted);
  font-size: 0.68rem;
  text-align: center;
}

.campaign-victory-interface-panel__editor {
  min-width: 0;
  min-height: 0;
  overflow: auto;
  background: var(--surface-solid);
}

.campaign-victory-interface-panel__editor-heading {
  justify-content: space-between;
  gap: 12px;
  padding: 12px 16px 0;
}

.campaign-victory-interface-panel__editor-heading > div {
  min-width: 0;
  display: grid;
  align-items: start;
  gap: 3px;
}

.campaign-victory-interface-panel__editor-heading > div > span {
  color: var(--text-muted);
  font-size: 0.65rem;
}

.campaign-victory-interface-panel__editor-heading strong {
  overflow: hidden;
  font-size: 0.85rem;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.campaign-victory-interface-panel__editor-heading dl {
  flex: 0 0 auto;
  gap: 8px;
  margin: 0;
}

.campaign-victory-interface-panel__editor-heading dl > div {
  display: grid;
  gap: 2px;
}

.campaign-victory-interface-panel__editor-heading dt {
  gap: 4px;
  color: var(--text-muted);
  font-size: 0.6rem;
}

.campaign-victory-interface-panel__editor-heading dd {
  max-width: 180px;
  margin: 0;
  overflow: hidden;
  color: var(--text-primary);
  font: 700 0.68rem ui-monospace, SFMono-Regular, Consolas, monospace;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.campaign-victory-interface-panel__empty {
  min-width: 0;
  display: grid;
  place-items: center;
  align-content: center;
  gap: 8px;
  color: var(--text-muted);
  font-size: 0.72rem;
  text-align: center;
}

.campaign-victory-interface-panel__empty--large {
  flex: 1 1 0;
  min-height: 300px;
  border: 1px dashed var(--border-strong);
}

.campaign-victory-interface-panel__empty--large strong {
  color: var(--text-primary);
}

.campaign-victory-interface-panel__empty--large span {
  max-width: 420px;
}

@media (max-width: 760px) {
  .campaign-victory-interface-panel__body {
    grid-template-columns: minmax(0, 1fr);
  }

  .campaign-victory-interface-panel__catalog {
    max-height: 220px;
    border-right: 0;
    border-bottom: 1px solid var(--border-subtle);
  }

  .campaign-victory-interface-panel__list {
    display: flex;
    overflow-x: auto;
  }

  .campaign-victory-interface-panel__list button {
    flex: 0 0 190px;
  }
}

@media (max-width: 520px) {
  .campaign-victory-interface-panel {
    padding: 10px;
  }

  .campaign-victory-interface-panel__header {
    align-items: start;
    flex-direction: column;
  }

  .campaign-victory-interface-panel__editor-heading {
    align-items: start;
    flex-direction: column;
  }
}
</style>
