<script setup lang="ts">
import {
  AlertTriangle,
  Image as ImageIcon,
  ImagePlus,
  MapPinned,
  MousePointer2,
  PencilLine,
  Search,
  Wallpaper
} from "@lucide/vue";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { EditorModuleNavigationTarget } from "../../commands/contracts";
import { useCampaignSeriesAliases } from "../../composables/use-campaign-series-aliases";
import {
  BATTLE_ENTRY_ATLASES_IMPORT_ID,
  battleEntryIdentities,
  battleEntryIdentityKey,
  battleEntrySprite
} from "../../features/battle-entry-atlases/model";
import { BATTLE_PRESENTATION_IMPORT_ID } from "../../features/battle-presentation/model";
import { campaignSeriesDisplayName } from "../../features/campaign-series/model";
import {
  selectBattleEntryImageFile,
  selectBattlePanelCoverFile,
  selectCampaignCardFile
} from "../../services/native-dialog";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  BattleEntryAtlasImagePreviewPayload,
  BattleEntryTitleLocale,
  BattlePanelImagePreviewPayload,
  BattlePresentationIdentity,
  CampaignCardAtlasImagePreviewPayload,
  CampaignCardSeries,
  CanonicalBattlePresentation
} from "../../types/contracts";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";
import { CAMPAIGN_CARD_ATLASES_IMPORT_ID } from "../interface/resource-presenters";
import ScenarioRenameDialog from "../scenario/ScenarioRenameDialog.vue";
import BattlePanelDesigner from "./BattlePanelDesigner.vue";
import BattlePanelMapStage from "./BattlePanelMapStage.vue";

interface CampaignCardSlot {
  readonly id: CampaignCardSeries;
  readonly label: string;
}

const props = defineProps<{
  navigationTarget?: EditorModuleNavigationTarget | null;
}>();
const emit = defineEmits<{
  navigationConsumed: [];
}>();

const campaignCardDefinitions: readonly CampaignCardSlot[] = Object.freeze([
  { id: "axis", label: "轴心国" },
  { id: "allies", label: "同盟国" },
  { id: "wto", label: "华约" },
  { id: "nato", label: "北约" }
]);
const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const {
  aliases: campaignSeriesAliases,
  setAlias: setCampaignSeriesAlias
} = useCampaignSeriesAliases(() => workspace.summary?.rootPath);
const campaignCards = computed<readonly CampaignCardSlot[]>(() =>
  campaignCardDefinitions.map((slot) => ({
    ...slot,
    label: campaignSeriesDisplayName(slot.id, campaignSeriesAliases.value, slot.label)
  }))
);
const search = ref("");
const selectedIdentityKey = ref("");
const pendingAsset = ref("");
const localError = ref("");
const cardContextMenu = ref<{ series: CampaignCardSeries; x: number; y: number } | null>(null);
const renameSeries = ref<CampaignCardSeries | null>(null);
const imagePreviewRevision = ref<number>();
const panelDesignerOpen = ref(false);

const identities = computed<BattlePresentationIdentity[]>(() => {
  const entries = new Map<string, BattlePresentationIdentity>();
  for (const identity of battleEntryIdentities(workspace.battleEntryAtlases)) {
    entries.set(battleEntryIdentityKey(identity), identity);
  }
  for (const battle of workspace.battlePresentation?.battles ?? []) {
    const identity = { series: battle.series, level: battle.level };
    entries.set(battleEntryIdentityKey(identity), identity);
  }
  return [...entries.values()].sort((left, right) =>
    seriesOrder(left.series) - seriesOrder(right.series)
    || left.series.localeCompare(right.series)
    || left.level - right.level
  );
});
const visibleIdentities = computed(() => {
  const query = search.value.trim().toLocaleLowerCase();
  if (!query) return identities.value;
  return identities.value.filter((identity) => {
    const battle = findBattle(identity);
    return `${identityLabel(identity)} ${battle?.name ?? ""} ${battle?.title ?? ""}`
      .toLocaleLowerCase()
      .includes(query);
  });
});
const selectedIdentity = computed(() =>
  identities.value.find(
    (identity) => battleEntryIdentityKey(identity) === selectedIdentityKey.value
  ) ?? null
);
const selectedBattle = computed(() =>
  selectedIdentity.value ? findBattle(selectedIdentity.value) : null
);
const titleVisible = computed(() => selectedBattle.value?.titleVisible !== false);
const titleLocale = computed<BattleEntryTitleLocale>(() => currentTitleLocale(locale.locale));
const buttonSprite = computed(() =>
  battleEntrySprite(workspace.battleEntryAtlases, selectedIdentity.value, "button")
);
const titleSprite = computed(() =>
  battleEntrySprite(
    workspace.battleEntryAtlases,
    selectedIdentity.value,
    "title",
    titleLocale.value
  )
);
const dirtyIds = computed(() => new Set(workspace.summary?.dirtyImportIds ?? []));
const cardDirty = computed(() => dirtyIds.value.has(CAMPAIGN_CARD_ATLASES_IMPORT_ID));
const entryDirty = computed(() => dirtyIds.value.has(BATTLE_ENTRY_ATLASES_IMPORT_ID));
const presentationDirty = computed(() => dirtyIds.value.has(BATTLE_PRESENTATION_IMPORT_ID));
const interactionBusy = computed(() =>
  Boolean(pendingAsset.value) || Boolean(workspace.busyAction)
);
const visibleError = computed(() => {
  if (localError.value) return localError.value;
  const message = workspace.interfaceEditMessage
    ?? workspace.battleEntryAtlasEditMessage
    ?? workspace.battlePresentationEditMessage;
  return message ? locale.localizeMessage(message) : "";
});
const backgroundReplacementBlocked = computed(() => {
  const asset = selectedBattle.value?.coverAsset;
  return Boolean(
    asset && (!asset.managed || asset.editingBlockedReason?.includes("SHARED_REFERENCE:"))
  );
});
const panelMode = computed<"original" | "image">(() =>
  selectedBattle.value?.panelMode === "image" ? "image" : "original"
);
const usableCover = computed(() => {
  const asset = selectedBattle.value?.coverAsset;
  return Boolean(
    asset?.managed
    && asset.available
    && asset.format === "webp"
    && asset.width === 2000
    && asset.height === 1000
  );
});

watch(
  [
    () => workspace.summary?.rootPath,
    () => workspace.battleEntryAtlases,
    () => workspace.campaignCardAtlases,
    () => workspace.battlePresentation
  ],
  () => {
    imagePreviewRevision.value = workspace.summary?.revision;
  },
  { immediate: true, flush: "post" }
);

onMounted(() => document.addEventListener("pointerdown", closeCardContextMenu));
onBeforeUnmount(() => document.removeEventListener("pointerdown", closeCardContextMenu));

watch(
  identities,
  (available) => {
    if (available.some(
      (identity) => battleEntryIdentityKey(identity) === selectedIdentityKey.value
    )) return;
    selectedIdentityKey.value = available[0] ? battleEntryIdentityKey(available[0]) : "";
  },
  { immediate: true }
);

watch(
  [() => props.navigationTarget, identities],
  ([target, available]) => {
    if (!target) return;
    const series = target.params.series;
    const level = target.params.level;
    if (
      target.kind !== "battle-presentation"
      || typeof series !== "string"
      || typeof level !== "number"
      || !Number.isInteger(level)
    ) {
      emit("navigationConsumed");
      return;
    }
    if (
      available.length === 0
      && !workspace.battlePresentation?.initialized
      && !workspace.battleEntryAtlases?.initialized
    ) return;
    const key = battleEntryIdentityKey({ series, level });
    if (available.some((identity) => battleEntryIdentityKey(identity) === key)) {
      search.value = "";
      selectedIdentityKey.value = key;
    }
    emit("navigationConsumed");
  },
  { immediate: true, flush: "post" }
);

function findBattle(identity: BattlePresentationIdentity): CanonicalBattlePresentation | null {
  return workspace.battlePresentation?.battles.find(
    (battle) => battle.series === identity.series && battle.level === identity.level
  ) ?? null;
}

function identityLabel(identity: BattlePresentationIdentity): string {
  return `${seriesLabel(identity.series)} ${identity.level}`;
}

function seriesLabel(series: string): string {
  const labels: Readonly<Record<string, string>> = {
    axis: "轴心国",
    allies: "同盟国",
    wto: "华约",
    nato: "北约",
    multiplay: "多人战役"
  };
  const fallback = labels[series] ?? series;
  return campaignSeriesDisplayName(series, campaignSeriesAliases.value, fallback);
}

function openCardContextMenu(slot: CampaignCardSlot, event: MouseEvent): void {
  const width = 188;
  const height = 46;
  cardContextMenu.value = {
    series: slot.id,
    x: Math.max(8, Math.min(event.clientX, window.innerWidth - width - 8)),
    y: Math.max(8, Math.min(event.clientY, window.innerHeight - height - 8))
  };
}

function closeCardContextMenu(): void {
  cardContextMenu.value = null;
}

function beginSeriesRename(): void {
  const series = cardContextMenu.value?.series;
  closeCardContextMenu();
  if (series) renameSeries.value = series;
}

function seriesCurrentName(series: CampaignCardSeries): string {
  return campaignCards.value.find((slot) => slot.id === series)?.label ?? series.toLocaleUpperCase();
}

function saveSeriesRename(name: string): void {
  const series = renameSeries.value;
  if (!series) return;
  setCampaignSeriesAlias(series, name);
}

function seriesOrder(series: string): number {
  const order = ["axis", "allies", "wto", "nato", "multiplay"];
  const index = order.indexOf(series);
  return index < 0 ? order.length : index;
}

function currentTitleLocale(value: string): BattleEntryTitleLocale {
  const normalized = value.toLocaleLowerCase();
  if (normalized.startsWith("zh-tw") || normalized.startsWith("zh-hk")) return "zhTw";
  if (normalized.startsWith("zh")) return "zhCn";
  if (normalized.startsWith("ja")) return "ja";
  if (normalized.startsWith("ko")) return "ko";
  if (normalized.startsWith("ru")) return "ru";
  return "default";
}

function titleLocaleLabel(value: BattleEntryTitleLocale): string {
  const labels: Readonly<Record<BattleEntryTitleLocale, string>> = {
    default: "默认语言",
    zhCn: "简体中文",
    zhTw: "繁体中文",
    ja: "日语",
    ko: "韩语",
    ru: "俄语"
  };
  return labels[value];
}

function campaignCardRequest(
  series: CampaignCardSeries
): CampaignCardAtlasImagePreviewPayload | null {
  if (!workspace.campaignCardAtlases?.cards.some((card) => card.series === series)) return null;
  return {
    resourceId: CAMPAIGN_CARD_ATLASES_IMPORT_ID,
    selector: { series, layer: "composition" }
  };
}

function battleEntryRequest(
  identity: BattlePresentationIdentity,
  kind: "button" | "title"
): BattleEntryAtlasImagePreviewPayload | null {
  const sprite = battleEntrySprite(
    workspace.battleEntryAtlases,
    identity,
    kind,
    kind === "title" ? titleLocale.value : undefined
  );
  if (!sprite) return null;
  return kind === "button"
    ? {
        resourceId: BATTLE_ENTRY_ATLASES_IMPORT_ID,
        selector: { kind, identity: { ...identity } }
      }
    : {
        resourceId: BATTLE_ENTRY_ATLASES_IMPORT_ID,
        selector: { kind, identity: { ...identity }, locale: titleLocale.value }
      };
}

function battlePanelCoverRequest(
  identity: BattlePresentationIdentity,
  battle: CanonicalBattlePresentation | null
): BattlePanelImagePreviewPayload | null {
  if (!battle?.coverAsset?.managed || !battle.coverAsset.available) return null;
  return {
    resourceId: BATTLE_PRESENTATION_IMPORT_ID,
    selector: { kind: "cover", identity: { ...identity } }
  };
}

function selectIdentity(identity: BattlePresentationIdentity): void {
  if (interactionBusy.value) return;
  panelDesignerOpen.value = false;
  selectedIdentityKey.value = battleEntryIdentityKey(identity);
  localError.value = "";
}

async function selectPanelMode(mode: "original" | "image"): Promise<void> {
  const battle = selectedBattle.value;
  if (!battle || interactionBusy.value || !workspace.battlePresentationEditSupported) return;
  if (mode === panelMode.value) {
    if (mode === "image" && !usableCover.value) await replaceBackground();
    return;
  }
  if (mode === "image" && !usableCover.value) {
    await replaceBackground();
    return;
  }
  pendingAsset.value = "battle-panel-mode";
  localError.value = "";
  try {
    await workspace.replaceBattlePresentation({ ...battle, panelMode: mode });
  } catch (error) {
    localError.value = error instanceof Error ? error.message : String(error);
  } finally {
    pendingAsset.value = "";
  }
}

function openPanelDesigner(): void {
  if (!selectedBattle.value || interactionBusy.value || !workspace.battlePresentationEditSupported) {
    return;
  }
  panelDesignerOpen.value = true;
}

async function savePanelDesign(battle: CanonicalBattlePresentation): Promise<void> {
  if (interactionBusy.value || !workspace.battlePresentationEditSupported) return;
  pendingAsset.value = "battle-panel-design";
  localError.value = "";
  try {
    if (await workspace.replaceBattlePresentation(battle)) panelDesignerOpen.value = false;
  } catch (error) {
    localError.value = error instanceof Error ? error.message : String(error);
  } finally {
    pendingAsset.value = "";
  }
}

async function updateTitleVisibility(event: Event): Promise<void> {
  const battle = selectedBattle.value;
  if (!battle || interactionBusy.value || !workspace.battlePresentationEditSupported) return;
  const input = event.currentTarget as HTMLInputElement;
  localError.value = "";
  const changed = await workspace.replaceBattlePresentation({
    ...battle,
    titleVisible: input.checked
  });
  if (!changed) input.checked = titleVisible.value;
}

async function replaceCampaignCard(slot: CampaignCardSlot): Promise<void> {
  if (
    interactionBusy.value
    || !workspace.campaignCardAtlasEditSupported
    || !campaignCardRequest(slot.id)
  ) return;
  await runReplacement(
    `campaign-card:${slot.id}`,
    () => selectCampaignCardFile(slot.label),
    (sourcePath) => workspace.replaceCampaignCardCompleteImage(slot.id, sourcePath)
  );
}

async function replaceButton(): Promise<void> {
  const identity = selectedIdentity.value;
  if (!identity || (!buttonSprite.value && !selectedBattle.value) || !workspace.battleEntryAtlasEditSupported) return;
  await runReplacement(
    "battle-button",
    () => selectBattleEntryImageFile(
      `替换${identityLabel(identity)}入口按钮`,
      "PNG、JPEG 或 WebP 图片"
    ),
    (sourcePath) => workspace.replaceBattleEntryButton(identity, sourcePath)
  );
}

async function replaceTitle(): Promise<void> {
  const identity = selectedIdentity.value;
  const selectedLocale = titleLocale.value;
  if (!identity || (!titleSprite.value && !selectedBattle.value) || !workspace.battleEntryAtlasEditSupported) return;
  await runReplacement(
    "battle-title",
    () => selectBattleEntryImageFile(
      `替换${identityLabel(identity)}${titleLocaleLabel(selectedLocale)}标题`,
      "PNG、JPEG 或 WebP 图片"
    ),
    (sourcePath) => workspace.replaceBattleEntryTitle(identity, selectedLocale, sourcePath)
  );
}

async function replaceBackground(): Promise<void> {
  const battle = selectedBattle.value;
  const identity = selectedIdentity.value;
  if (
    !battle
    || !identity
    || backgroundReplacementBlocked.value
    || !workspace.battlePresentationEditSupported
  ) return;
  await runReplacement(
    "battle-background",
    () => selectBattlePanelCoverFile(
      `替换${battle.title || battle.name}背景图`,
      "2000 x 1000 PNG、JPEG 或 WebP 图片"
    ),
    (sourcePath) => workspace.replaceBattlePanelCover(identity, sourcePath)
  );
}

async function runReplacement(
  key: string,
  selectSource: () => Promise<string | null>,
  apply: (sourcePath: string) => Promise<boolean>
): Promise<void> {
  if (interactionBusy.value) return;
  const session = workspace.projectSessionGeneration;
  pendingAsset.value = key;
  localError.value = "";
  try {
    const sourcePath = await selectSource();
    if (sourcePath && session === workspace.projectSessionGeneration) await apply(sourcePath);
  } catch (error) {
    localError.value = error instanceof Error ? error.message : String(error);
  } finally {
    pendingAsset.value = "";
  }
}

function assetFileName(value: string | undefined): string {
  if (!value) return "尚未设置";
  return value.split(/[\\/]/u).at(-1) || value;
}

function formatBytes(value: number | undefined): string {
  if (value === undefined) return "未知大小";
  return `${new Intl.NumberFormat(locale.locale).format(value)} B`;
}
</script>

<template>
  <section
    class="campaign-interface-workspace"
    :aria-busy="interactionBusy"
    aria-label="战役界面资源"
  >
    <p v-if="visibleError" class="campaign-interface-alert" role="alert">
      <AlertTriangle :size="17" aria-hidden="true" />
      <span>{{ visibleError }}</span>
    </p>

    <section class="campaign-interface-section" aria-labelledby="campaign-cards-title">
      <header>
        <div>
          <h3 id="campaign-cards-title">大战役缩略图</h3>
          <span>4 个固定入口</span>
        </div>
        <span v-if="cardDirty" class="campaign-interface-dirty-badge">未保存</span>
      </header>
      <div class="campaign-interface-card-grid">
        <article
          v-for="slot in campaignCards"
          :key="slot.id"
          @contextmenu.prevent.stop="openCardContextMenu(slot, $event)"
        >
          <div class="campaign-interface-preview campaign-interface-preview--card">
            <ManagedImagePreviewSource
              :request="campaignCardRequest(slot.id)"
              :revision="imagePreviewRevision"
              :alt="`${slot.label}大战役缩略图`"
              loading-label="正在读取缩略图"
              unavailable-label="缩略图不可用"
              error-label="缩略图读取失败"
              :interactive="false"
            />
          </div>
          <footer>
            <strong>{{ slot.label }}</strong>
            <button
              class="button button--quiet"
              type="button"
              :disabled="interactionBusy || !workspace.campaignCardAtlasEditSupported || !campaignCardRequest(slot.id)"
              :aria-busy="pendingAsset === `campaign-card:${slot.id}`"
              @click="replaceCampaignCard(slot)"
            >
              <ImagePlus :size="16" aria-hidden="true" />替换
            </button>
          </footer>
        </article>
      </div>
    </section>

    <section class="campaign-interface-section campaign-interface-battles" aria-labelledby="battle-interface-title">
      <header>
        <div>
          <h3 id="battle-interface-title">小战役界面</h3>
          <span>{{ titleLocaleLabel(titleLocale) }}标题</span>
        </div>
        <label class="campaign-interface-search">
          <Search :size="16" aria-hidden="true" />
          <span class="visually-hidden">搜索小战役</span>
          <input v-model="search" type="search" placeholder="搜索小战役" />
        </label>
      </header>

      <div v-if="identities.length" class="campaign-interface-battle-body">
        <nav aria-label="选择小战役">
          <button
            v-for="identity in visibleIdentities"
            :key="battleEntryIdentityKey(identity)"
            type="button"
            :class="{ 'is-active': battleEntryIdentityKey(identity) === selectedIdentityKey }"
            :aria-current="battleEntryIdentityKey(identity) === selectedIdentityKey ? 'page' : undefined"
            :disabled="interactionBusy"
            @click="selectIdentity(identity)"
          >
            <ManagedImagePreviewSource
              :request="battleEntryRequest(identity, 'button')"
              :revision="imagePreviewRevision"
              :alt="`${identityLabel(identity)}入口按钮`"
              loading-label="正在读取入口"
              unavailable-label="入口不可用"
              error-label="入口读取失败"
              compact
              :interactive="false"
            />
            <span>
              <strong>{{ findBattle(identity)?.title || findBattle(identity)?.name || identityLabel(identity) }}</strong>
              <small>{{ identityLabel(identity) }}</small>
            </span>
          </button>
          <p v-if="!visibleIdentities.length">没有匹配的小战役</p>
        </nav>

        <div v-if="selectedIdentity" class="campaign-interface-editor">
          <header>
            <div>
              <strong>{{ selectedBattle?.title || selectedBattle?.name || identityLabel(selectedIdentity) }}</strong>
              <span>{{ identityLabel(selectedIdentity) }}</span>
            </div>
            <span v-if="entryDirty || presentationDirty" class="campaign-interface-dirty-badge">未保存</span>
          </header>

          <div class="campaign-interface-asset-grid">
            <article>
              <header>
                <strong>入口按钮</strong>
                <span>{{ buttonSprite ? `${buttonSprite.width} x ${buttonSprite.height}` : "选择图片后添加" }}</span>
              </header>
              <div class="campaign-interface-preview campaign-interface-preview--entry">
                <ManagedImagePreviewSource
                  :request="battleEntryRequest(selectedIdentity, 'button')"
                  :revision="imagePreviewRevision"
                  alt="小战役入口按钮"
                  loading-label="正在读取入口按钮"
                  unavailable-label="入口按钮不可用"
                  error-label="入口按钮读取失败"
                  :interactive="false"
                />
              </div>
              <button
                class="button button--quiet"
                type="button"
                :disabled="interactionBusy || (!buttonSprite && !selectedBattle) || !workspace.battleEntryAtlasEditSupported"
                :aria-busy="pendingAsset === 'battle-button'"
                @click="replaceButton"
              >
                <ImagePlus :size="16" aria-hidden="true" />替换入口按钮
              </button>
            </article>

            <article :class="{ 'is-title-hidden': !titleVisible }">
              <header>
                <strong>标题</strong>
                <label class="campaign-interface-title-visibility">
                  <input
                    type="checkbox"
                    :checked="titleVisible"
                    :disabled="interactionBusy || !selectedBattle || !workspace.battlePresentationEditSupported"
                    @change="updateTitleVisibility"
                  />
                  <span>显示标题</span>
                </label>
              </header>
              <div class="campaign-interface-preview campaign-interface-preview--entry">
                <ManagedImagePreviewSource
                  :request="battleEntryRequest(selectedIdentity, 'title')"
                  :revision="imagePreviewRevision"
                  :alt="`${titleLocaleLabel(titleLocale)}小战役标题`"
                  loading-label="正在读取标题"
                  unavailable-label="当前语言标题不可用"
                  error-label="标题读取失败"
                  :interactive="false"
                />
              </div>
              <button
                class="button button--quiet"
                type="button"
                :disabled="interactionBusy || (!titleSprite && !selectedBattle) || !workspace.battleEntryAtlasEditSupported"
                :aria-busy="pendingAsset === 'battle-title'"
                @click="replaceTitle"
              >
                <ImagePlus :size="16" aria-hidden="true" />替换标题
              </button>
            </article>

            <article class="campaign-interface-background-asset campaign-interface-panel-asset">
              <header>
                <strong>战役剧本左侧地图</strong>
                <span>{{ panelMode === "image" ? "单图覆盖" : "原版合成" }}</span>
              </header>
              <div class="campaign-interface-panel-mode" role="radiogroup" aria-label="战役面板显示方式">
                <label>
                  <input
                    type="radio"
                    name="campaignBattlePanelMode"
                    value="original"
                    :checked="panelMode === 'original'"
                    :disabled="interactionBusy || !selectedBattle || !workspace.battlePresentationEditSupported"
                    @change="selectPanelMode('original')"
                  />
                  <span>
                    <MapPinned :size="19" aria-hidden="true" />
                    <b>原版合成</b>
                    <small>保留年份、旗帜和箭头</small>
                  </span>
                </label>
                <label>
                  <input
                    type="radio"
                    name="campaignBattlePanelMode"
                    value="image"
                    :checked="panelMode === 'image'"
                    :disabled="interactionBusy || !selectedBattle || backgroundReplacementBlocked || !workspace.battlePresentationEditSupported"
                    @change="selectPanelMode('image')"
                  />
                  <span>
                    <ImageIcon :size="19" aria-hidden="true" />
                    <b>单图覆盖</b>
                    <small>一张图片铺满整个面板</small>
                  </span>
                </label>
              </div>

              <button
                class="campaign-interface-panel-preview"
                type="button"
                :disabled="interactionBusy || !selectedBattle || !workspace.battlePresentationEditSupported"
                :aria-label="panelMode === 'image' ? '选择或更换单图封面' : '打开原版战役面板设计'"
                @click="panelMode === 'image' ? replaceBackground() : openPanelDesigner()"
              >
                <ManagedImagePreviewSource
                  v-if="panelMode === 'image' && selectedIdentity"
                  :request="battlePanelCoverRequest(selectedIdentity, selectedBattle)"
                  :revision="imagePreviewRevision"
                  :alt="`${selectedBattle?.title || selectedBattle?.name || identityLabel(selectedIdentity)}单图封面`"
                  loading-label="正在读取单图封面"
                  unavailable-label="点击选择单图封面"
                  error-label="单图封面读取失败"
                  :interactive="false"
                  compact
                />
                <BattlePanelMapStage
                  v-else-if="selectedBattle"
                  :battle="selectedBattle"
                  :revision="imagePreviewRevision"
                />
              </button>

              <div class="campaign-interface-panel-caption">
                <ImageIcon v-if="panelMode === 'image'" :size="15" aria-hidden="true" />
                <MousePointer2 v-else :size="15" aria-hidden="true" />
                <span>{{ panelMode === "image"
                  ? "点击图片可选择或更换单图封面"
                  : "点击图片可编辑原版年份、旗帜和箭头" }}</span>
              </div>

              <div v-if="panelMode === 'image'" class="campaign-interface-background-summary">
                <Wallpaper :size="24" aria-hidden="true" />
                <div>
                  <strong>{{ assetFileName(selectedBattle?.background) }}</strong>
                  <span v-if="selectedBattle?.coverAsset">
                    {{ selectedBattle.coverAsset.width ?? "—" }} x {{ selectedBattle.coverAsset.height ?? "—" }}
                    · {{ formatBytes(selectedBattle.coverAsset.byteLength) }}
                  </span>
                  <span v-else>上传后自动生成 2000 x 1000 WebP 封面</span>
                </div>
              </div>
              <p v-if="backgroundReplacementBlocked" class="campaign-interface-asset-blocker">
                当前背景是非托管或共享资源，不能原地替换。
              </p>
              <div class="campaign-interface-panel-actions">
                <button
                  v-if="panelMode === 'image'"
                  class="button button--quiet"
                  type="button"
                  :disabled="interactionBusy || !selectedBattle || backgroundReplacementBlocked || !workspace.battlePresentationEditSupported"
                  :aria-busy="pendingAsset === 'battle-background'"
                  @click="replaceBackground"
                >
                  <ImagePlus :size="16" aria-hidden="true" />选择单图封面
                </button>
                <button
                  v-else
                  class="button button--quiet"
                  type="button"
                  :disabled="interactionBusy || !selectedBattle || !workspace.battlePresentationEditSupported"
                  @click="openPanelDesigner"
                >
                  <MousePointer2 :size="16" aria-hidden="true" />进入可视化设计
                </button>
              </div>
            </article>
          </div>
        </div>
      </div>

      <div v-else class="campaign-interface-empty">
        <Wallpaper :size="28" aria-hidden="true" />
        <strong>没有可编辑的小战役界面资源</strong>
      </div>
    </section>
    <BattlePanelDesigner
      v-if="panelDesignerOpen && selectedBattle"
      :key="`${selectedBattle.series}:${selectedBattle.level}`"
      :battle="selectedBattle"
      :revision="imagePreviewRevision"
      :disabled="interactionBusy"
      @close="panelDesignerOpen = false"
      @save="savePanelDesign"
    />
    <ScenarioRenameDialog
      v-if="renameSeries"
      :open="true"
      :current-name="seriesCurrentName(renameSeries)"
      :xml-file-name="renameSeries"
      title="重命名大战役"
      description="新的显示名称会同步到界面页与战役总览；系列资源代号保持不变。"
      field-label="大战役名称"
      source-label="系列代号"
      save-label="应用大战役名称"
      @close="renameSeries = null"
      @save="saveSeriesRename"
      :persist="saveSeriesRename"
    />
    <Teleport to="body">
      <div
        v-if="cardContextMenu"
        class="campaign-interface-context-menu solid-surface"
        role="menu"
        :aria-label="`${seriesCurrentName(cardContextMenu.series)} 大战役操作`"
        :style="{ left: `${cardContextMenu.x}px`, top: `${cardContextMenu.y}px` }"
        @pointerdown.stop
      >
        <button type="button" role="menuitem" @click="beginSeriesRename">
          <PencilLine :size="16" aria-hidden="true" />重命名大战役
        </button>
      </div>
    </Teleport>
  </section>
</template>
