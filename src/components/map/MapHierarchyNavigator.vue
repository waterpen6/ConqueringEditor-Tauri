<script setup lang="ts">
import {
  BookOpenText,
  ChartNoAxesCombined,
  ChevronDown,
  CircleDollarSign,
  Map as MapIcon,
  Maximize2,
  Plus,
  Swords
} from "@lucide/vue";
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import {
  scenarioDisplayIdentity,
  type ScenarioDisplaySource
} from "../../features/scenario-display/model";
import { countryDisplayName } from "../../features/countries/model";
import type { MapInventoryOption } from "../../features/map-navigation/map-inventory";
import { useLocaleStore } from "../../stores/locale";
import type {
  CanonicalScenarioCountry,
  ScenarioMode,
  ScenarioRuntimeIdentityEntry
} from "../../types/contracts";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";
import ScenarioThumbnail from "../common/ScenarioThumbnail.vue";
import MapBackgroundThumbnail from "./MapBackgroundThumbnail.vue";

type MenuKind = "map" | "mode" | "scenario" | "country";

const props = defineProps<{
  mode: ScenarioMode;
  maps: readonly MapInventoryOption[];
  activeMapKey: string;
  scenarios: readonly ScenarioDisplaySource[];
  scenarioImportId: string;
  countries: readonly CanonicalScenarioCountry[];
  countryNames: Readonly<Record<string, string>>;
  countryId: string | null;
  aliases: Readonly<Record<string, string>>;
  runtimeEntries: readonly ScenarioRuntimeIdentityEntry[];
  revision?: number;
  situationOpen?: boolean;
  taxIncomeVisible?: boolean;
  scaleOpen?: boolean;
}>();
const emit = defineEmits<{
  "select-map": [key: string];
  "add-map": [];
  "select-mode": [mode: ScenarioMode];
  "select-scenario": [key: string];
  "select-country": [countryId: string];
  "rename-scenario": [key: string];
  "toggle-situation": [];
  "toggle-tax-income": [];
  "toggle-scale": [];
}>();

const locale = useLocaleStore();
const root = ref<HTMLElement | null>(null);
const openMenu = ref<MenuKind | null>(null);
const mapPreviewOpen = ref(false);
const modes: readonly ScenarioMode[] = ["battle", "conquest"];
const activeMap = computed(() => props.maps.find(
  (entry) => entry.key === props.activeMapKey
) ?? null);
const scenarioEntry = computed(() => props.scenarios.find(
  (entry) => scenarioEntryId(entry) === props.scenarioImportId
) ?? null);
const scenario = computed(() =>
  scenarioEntry.value && "scenario" in scenarioEntry.value
    ? scenarioEntry.value.scenario ?? null
    : null
);
const activeScenarioIdentity = computed(() =>
  scenarioEntry.value ? scenarioIdentity(scenarioEntry.value) : null
);
const country = computed(() => props.countries.find(
  (entry) => entry.id === props.countryId
) ?? null);
let closeTimer: ReturnType<typeof setTimeout> | null = null;

onMounted(() => document.addEventListener("pointerdown", onDocumentPointerDown));
onBeforeUnmount(() => {
  document.removeEventListener("pointerdown", onDocumentPointerDown);
  if (closeTimer) clearTimeout(closeTimer);
});

function modeLabel(mode: ScenarioMode): string {
  return locale.t(
    mode === "battle" ? "map.navigator.mode.campaign" : "map.navigator.mode.conquest"
  );
}

function scenarioEntryId(entry: ScenarioDisplaySource): string {
  return "importId" in entry ? entry.importId : `catalog:${entry.resourceId}`;
}

function scenarioLabel(entry: ScenarioDisplaySource): string {
  return scenarioIdentity(entry).displayName;
}

function scenarioIdentity(entry: ScenarioDisplaySource) {
  return scenarioDisplayIdentity(entry, props.runtimeEntries, props.aliases);
}

function countryLabel(entry: CanonicalScenarioCountry): string {
  return countryDisplayName(entry, entry.id, props.countryNames[entry.id] ?? "");
}

function hoverMenu(kind: MenuKind, available = true): void {
  if (available) openOnHover(kind);
}

function toggleMenu(kind: MenuKind): void {
  closeSituationPopup();
  cancelClose();
  openMenu.value = kind;
  void nextTick(() => {
    const menu = root.value?.querySelector<HTMLElement>(`[data-map-menu="${kind}"]`);
    const selected = menu?.querySelector<HTMLElement>("[aria-checked='true']");
    (selected ?? menu?.querySelector<HTMLElement>("[role='menuitemradio'], [role='menuitem']"))?.focus();
  });
}

function openOnHover(kind: MenuKind): void {
  closeSituationPopup();
  cancelClose();
  openMenu.value = kind;
}

function scheduleClose(): void {
  cancelClose();
  if (mapPreviewOpen.value) return;
  closeTimer = setTimeout(() => {
    openMenu.value = null;
    closeTimer = null;
  }, 140);
}

function cancelClose(): void {
  if (!closeTimer) return;
  clearTimeout(closeTimer);
  closeTimer = null;
}

function selectMode(mode: ScenarioMode): void {
  openMenu.value = null;
  emit("select-mode", mode);
}

function selectMap(key: string): void {
  openMenu.value = null;
  emit("select-map", key);
}

function onMapPreviewOpen(): void {
  cancelClose();
  mapPreviewOpen.value = true;
}

function onMapPreviewClose(): void {
  mapPreviewOpen.value = false;
  openMenu.value = null;
  void nextTick(() => {
    root.value?.querySelector<HTMLButtonElement>("[data-map-trigger='map']")?.focus();
  });
}

function addMap(): void {
  openMenu.value = null;
  emit("add-map");
}

function selectScenario(key: string): void {
  openMenu.value = null;
  emit("select-scenario", key);
}

function selectCountry(countryId: string): void {
  openMenu.value = null;
  emit("select-country", countryId);
}

function toggleSituation(): void {
  openMenu.value = null;
  emit("toggle-situation");
}

function toggleTaxIncome(): void {
  openMenu.value = null;
  emit("toggle-tax-income");
}

function toggleScale(): void {
  openMenu.value = null;
  emit("toggle-scale");
}

function closeSituationPopup(): void {
  if (props.situationOpen) emit("toggle-situation");
}

function onDocumentPointerDown(event: PointerEvent): void {
  if (mapPreviewOpen.value) return;
  if (!root.value?.contains(event.target as Node)) openMenu.value = null;
}

function onMenuKeydown(event: KeyboardEvent, kind: MenuKind): void {
  const menu = root.value?.querySelector<HTMLElement>(`[data-map-menu="${kind}"]`);
  if (!menu) return;
  const items = [...menu.querySelectorAll<HTMLButtonElement>(
    "[role='menuitemradio']:not(:disabled), [role='menuitem']:not(:disabled)"
  )];
  if (!items.length) return;
  const current = Math.max(0, items.indexOf(document.activeElement as HTMLButtonElement));
  let next = current;
  if (event.key === "ArrowDown") next = (current + 1) % items.length;
  else if (event.key === "ArrowUp") next = (current - 1 + items.length) % items.length;
  else if (event.key === "Home") next = 0;
  else if (event.key === "End") next = items.length - 1;
  else if (event.key === "Escape") {
    openMenu.value = null;
    root.value?.querySelector<HTMLButtonElement>(`[data-map-trigger="${kind}"]`)?.focus();
    event.preventDefault();
    return;
  } else {
    return;
  }
  items[next]?.focus();
  event.preventDefault();
}
</script>

<template>
  <nav
    ref="root"
    class="map-hierarchy-navigator"
    :aria-label="locale.t('map.navigator.label')"
  >
    <div class="map-hierarchy-segment map-hierarchy-segment--map" @pointerenter="openOnHover('map')" @pointerleave="scheduleClose">
      <button
        type="button"
        data-map-trigger="map"
        aria-haspopup="menu"
        :aria-expanded="openMenu === 'map'"
        :aria-label="locale.t('map.navigator.map.switch')"
        @click="toggleMenu('map')"
      >
        <MapIcon :size="16" aria-hidden="true" />
        <span>
          <small>{{ locale.t("map.navigator.map") }}</small>
          <strong>{{ activeMap?.name ?? locale.t("map.navigator.unavailable") }}</strong>
        </span>
        <ChevronDown :size="14" aria-hidden="true" />
      </button>
      <div
        v-if="openMenu === 'map'"
        class="map-hierarchy-menu glass-panel"
        data-map-menu="map"
        role="menu"
        @keydown="onMenuKeydown($event, 'map')"
      >
        <button
          v-for="entry in maps"
          :key="entry.key"
          class="map-hierarchy-menu__map-option"
          type="button"
          role="menuitemradio"
          :aria-checked="activeMapKey === entry.key"
          @click="selectMap(entry.key)"
        >
          <MapBackgroundThumbnail
            :import-id="entry.importId"
            :map-id="entry.mapId"
            :revision="revision"
            :alt="locale.t('map.navigator.map-thumbnail', { map: entry.name })"
            @preview-open="onMapPreviewOpen"
            @preview-close="onMapPreviewClose"
          />
          <span>
            <strong>{{ entry.name }}</strong>
            <small>{{ entry.source }} · Map #{{ entry.mapId }}</small>
          </span>
        </button>
        <button
          class="map-hierarchy-menu__add"
          type="button"
          role="menuitem"
          @click="addMap"
        >
          <Plus :size="17" aria-hidden="true" />
          <span>
            <strong>{{ locale.t("map.navigator.map.add") }}</strong>
            <small>{{ locale.t("map.navigator.map.add-description") }}</small>
          </span>
        </button>
      </div>
    </div>

    <div class="map-hierarchy-segment map-hierarchy-segment--mode" @pointerenter="openOnHover('mode')" @pointerleave="scheduleClose">
      <button
        type="button"
        data-map-trigger="mode"
        aria-haspopup="menu"
        :aria-expanded="openMenu === 'mode'"
        @click="toggleMenu('mode')"
      >
        <BookOpenText v-if="mode === 'battle'" :size="15" aria-hidden="true" />
        <Swords v-else :size="15" aria-hidden="true" />
        <span><small>{{ locale.t("map.navigator.mode") }}</small><strong>{{ modeLabel(mode) }}</strong></span>
        <ChevronDown :size="14" aria-hidden="true" />
      </button>
      <div
        v-if="openMenu === 'mode'"
        class="map-hierarchy-menu glass-panel"
        data-map-menu="mode"
        role="menu"
        @keydown="onMenuKeydown($event, 'mode')"
      >
        <button
          v-for="entry in modes"
          :key="entry"
          type="button"
          role="menuitemradio"
          :aria-checked="mode === entry"
          @click="selectMode(entry)"
        >
          <BookOpenText v-if="entry === 'battle'" :size="16" aria-hidden="true" />
          <Swords v-else :size="16" aria-hidden="true" />
          <span><strong>{{ modeLabel(entry) }}</strong></span>
        </button>
      </div>
    </div>

    <div class="map-hierarchy-segment map-hierarchy-segment--scenario" @pointerenter="hoverMenu('scenario', scenarios.length > 0)" @pointerleave="scheduleClose">
      <button
        type="button"
        data-map-trigger="scenario"
        aria-haspopup="menu"
        :aria-expanded="openMenu === 'scenario'"
        :disabled="!scenarios.length"
        @click="toggleMenu('scenario')"
      >
        <ScenarioThumbnail
          v-if="scenario && activeScenarioIdentity"
          :request="activeScenarioIdentity.thumbnailRequest"
          :revision="revision"
          :alt="locale.t('map.navigator.scenario-thumbnail', { scenario: scenario.id || scenario.fileName })"
          eager
        />
        <BookOpenText v-else :size="15" aria-hidden="true" />
        <span><small>{{ locale.t("map.navigator.scenario") }}</small><strong>{{ activeScenarioIdentity?.displayName ?? locale.t("map.navigator.unavailable") }}</strong></span>
        <ChevronDown :size="14" aria-hidden="true" />
      </button>
      <div
        v-if="openMenu === 'scenario'"
        class="map-hierarchy-menu glass-panel"
        data-map-menu="scenario"
        role="menu"
        @keydown="onMenuKeydown($event, 'scenario')"
      >
        <button
          v-for="entry in scenarios"
          :key="scenarioEntryId(entry)"
          type="button"
          role="menuitemradio"
          :aria-checked="scenarioImportId === scenarioEntryId(entry)"
          @click="selectScenario(scenarioEntryId(entry))"
          @contextmenu.prevent="emit('rename-scenario', scenarioEntryId(entry))"
        >
          <ScenarioThumbnail
            :request="scenarioIdentity(entry).thumbnailRequest"
            :revision="revision"
            :alt="locale.t('map.navigator.scenario-thumbnail', { scenario: scenarioLabel(entry) })"
          />
          <span>
            <strong>{{ scenarioLabel(entry) }}</strong>
            <small>{{ scenarioIdentity(entry).xmlFileName }}</small>
          </span>
        </button>
      </div>
    </div>

    <div class="map-hierarchy-segment map-hierarchy-segment--country" @pointerenter="hoverMenu('country', countries.length > 0)" @pointerleave="scheduleClose">
      <button
        type="button"
        data-map-trigger="country"
        aria-haspopup="menu"
        :aria-expanded="openMenu === 'country'"
        :disabled="!countries.length"
        @click="toggleMenu('country')"
      >
        <CountryFlagThumbnail v-if="country" :country-id="country.id" :alt="countryLabel(country)" />
        <span><small>{{ locale.t("map.navigator.country") }}</small><strong>{{ country ? countryLabel(country) : locale.t("map.navigator.unavailable") }}</strong></span>
        <ChevronDown :size="14" aria-hidden="true" />
      </button>
      <div
        v-if="openMenu === 'country'"
        class="map-hierarchy-menu map-hierarchy-menu--end glass-panel"
        data-map-menu="country"
        role="menu"
        @keydown="onMenuKeydown($event, 'country')"
      >
        <button
          v-for="entry in countries"
          :key="entry.id"
          type="button"
          role="menuitemradio"
          :aria-checked="countryId === entry.id"
          @click="selectCountry(entry.id)"
        >
          <CountryFlagThumbnail :country-id="entry.id" />
          <span><strong>{{ countryLabel(entry) }}</strong><small>{{ entry.id }}</small></span>
        </button>
      </div>
    </div>

    <div class="map-hierarchy-segment map-hierarchy-segment--situation">
      <button
        type="button"
        aria-haspopup="dialog"
        aria-controls="map-situation-popover"
        :aria-expanded="situationOpen"
        :aria-label="locale.t('map.navigator.situation.toggle')"
        :disabled="!scenarioImportId"
        @click="toggleSituation"
      >
        <ChartNoAxesCombined :size="17" aria-hidden="true" />
        <span><strong>{{ locale.t("map.navigator.situation") }}</strong></span>
      </button>
    </div>

    <div class="map-hierarchy-segment map-hierarchy-segment--tax-income">
      <button
        type="button"
        :aria-pressed="taxIncomeVisible === true"
        :disabled="!scenarioImportId"
        :aria-label="locale.t('map.navigator.tax-income.toggle')"
        :title="locale.t('map.navigator.tax-income.toggle')"
        @click="toggleTaxIncome"
      >
        <CircleDollarSign :size="17" aria-hidden="true" />
        <span><strong>{{ locale.t("map.navigator.tax-income") }}</strong></span>
      </button>
    </div>

    <div class="map-hierarchy-segment map-hierarchy-segment--scale">
      <button
        type="button"
        data-map-scale-trigger
        aria-haspopup="dialog"
        aria-controls="map-scale-panel"
        :aria-expanded="scaleOpen === true"
        :aria-label="locale.t('map.navigator.scale.toggle')"
        @click="toggleScale"
      >
        <Maximize2 :size="17" aria-hidden="true" />
        <span><strong>{{ locale.t("map.navigator.scale") }}</strong></span>
      </button>
    </div>

  </nav>
</template>
