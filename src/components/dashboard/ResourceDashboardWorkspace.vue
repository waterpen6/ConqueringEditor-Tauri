<script setup lang="ts">
import {
  ArrowDown,
  ArrowUp,
  ArrowUpDown,
  ChartNoAxesCombined,
  Landmark,
  Shield,
  Swords,
  UsersRound
} from "@lucide/vue";
import { computed, onBeforeUnmount, reactive, ref, watch } from "vue";
import type { EChartsOption } from "echarts";
import {
  buildArmyDefinitionIndex,
  resolveIndexedArmyDefinition,
  type ArmyDefinitionIndex
} from "../../features/armies/model";
import { useArmyDisplayNames } from "../../composables/use-army-display-names";
import {
  countryDisplayName,
  countryRuntimeResourceKey
} from "../../features/countries/model";
import { scenarioAreaIncomeBreakdown } from "../../features/scenario-economy/model";
import { activeResourceBuilding } from '../../features/gameplay/scenario-buildings';
import { normalizeDiplomacyAlliance } from "../../features/scenario-diplomacy/model";
import {
  useUiThemePalette,
  type UiThemePalette
} from "../../composables/use-ui-theme-palette";
import { scenarioArmyBaseHex } from "../../rendering/scenario-visuals";
import EChartPanel from "../../simulation/EChartPanel.vue";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  AreaType,
  CanonicalArmyDefinitionCatalog,
  CanonicalScenario,
  CanonicalScenarioArmy,
  ImportPreview,
  ScenarioTaxTableRow
} from "../../types/contracts";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";
import MapBackgroundThumbnail from "../map/MapBackgroundThumbnail.vue";
import CountryChartFlagAsset from "./CountryChartFlagAsset.vue";

type DashboardView = "countries" | "alliances";
type DashboardTableView = "overview" | "units";
type SortDirection = "asc" | "desc";
type OverviewSortKey = "label" | "money" | "industry" | "tech" | "strength" | "units" | "areas";

interface SortState<TKey extends string> {
  key: TKey;
  direction: SortDirection;
}

interface OverviewColumn {
  readonly key: OverviewSortKey;
  readonly label: string;
}

interface UnitColumn {
  readonly key: string;
  readonly label: string;
  readonly total: number;
}

type DashboardTableKind = "overview" | "units";

interface ColumnResizeState {
  table: DashboardTableKind;
  key: string;
  pointerId: number;
  startX: number;
  startWidth: number;
}

interface ChartRichStyle {
  color?: string;
  fontSize?: number;
  lineHeight?: number;
  width?: number;
  height?: number;
  borderRadius?: number;
  backgroundColor?: string | { image: string };
}

interface AreaEconomyValue {
  areaType: AreaType;
  tax: number;
  industry: number;
}

interface ResourceRow {
  key: string;
  label: string;
  countryId?: string;
  alliance: string;
  color: string;
  money: number;
  industry: number;
  tech: number;
  strength: number;
  units: number;
  areas: number;
  unitCounts: Readonly<Record<string, number>>;
}

const props = withDefaults(defineProps<{
  embedded?: boolean;
  scenarioImportId?: string;
  view?: DashboardView;
  chartsExpanded?: boolean;
}>(), {
  embedded: false,
  scenarioImportId: "",
  view: undefined,
  chartsExpanded: false
});
const emit = defineEmits<{
  "update:view": [view: DashboardView];
}>();
const workspace = useWorkspaceStore();
const { displayArmyName } = useArmyDisplayNames();
const locale = useLocaleStore();
const uiTheme = useUiThemePalette();
const selectedImportId = ref("");
const internalView = ref<DashboardView>("countries");
const tableView = ref<DashboardTableView>("overview");
const overviewSort = ref<SortState<OverviewSortKey>>({ key: "units", direction: "desc" });
const unitSort = ref<SortState<string>>({ key: "total", direction: "desc" });
const countryFlagUrls = ref<Readonly<Record<string, string>>>({});
const areaEconomy = ref<Readonly<Record<number, AreaEconomyValue>>>({});
const overviewColumnWidths = reactive<Record<string, number>>({
  rank: 58,
  label: 260,
  money: 92,
  industry: 92,
  tech: 92,
  strength: 92,
  units: 92,
  areas: 92
});
const unitColumnWidths = reactive<Record<string, number>>({
  rank: 58,
  label: 260,
  total: 110
});
const resizingColumn = ref<ColumnResizeState | null>(null);
let economyQueryGeneration = 0;
const activeView = computed<DashboardView>(() => props.view ?? internalView.value);

const scenarioArtifacts = computed(() => workspace.importedScenarioArtifacts.filter(
  (artifact): artifact is ImportPreview & { scenario: CanonicalScenario } => Boolean(artifact.scenario)
));
const selectedArtifact = computed(() =>
  scenarioArtifacts.value.find((artifact) => artifact.importId === props.scenarioImportId)
  ?? scenarioArtifacts.value.find((artifact) => artifact.importId === selectedImportId.value)
  ?? workspace.importedScenarioArtifact
  ?? scenarioArtifacts.value[0]
  ?? null
);
const scenario = computed(() => selectedArtifact.value?.scenario ?? null);
const countryRows = computed<readonly ResourceRow[]>(() =>
  scenario.value
    ? buildCountryRows(
        scenario.value,
        workspace.armyDefinitions,
        areaEconomy.value,
        selectedArtifact.value?.scenarioAreaEnableState?.enabledAreas
      )
    : []
);
const allianceRows = computed<readonly ResourceRow[]>(() => buildAllianceRows(
  countryRows.value,
  scenario.value,
  uiTheme.value.series[7]
));
const visibleRows = computed(() => activeView.value === "countries" ? countryRows.value : allianceRows.value);
const economyRows = computed(() => [...visibleRows.value].sort(compareEconomyRows));
const forceRows = computed(() => [...visibleRows.value].sort(compareForceRows));
const economyOption = computed<EChartsOption>(() => buildEconomyOption(
  economyRows.value,
  countryFlagUrls.value,
  props.chartsExpanded,
  uiTheme.value
));
const forceOption = computed<EChartsOption>(() => buildForceOption(
  forceRows.value,
  countryFlagUrls.value,
  props.chartsExpanded,
  uiTheme.value
));
const sortedOverviewRows = computed(() => sortOverviewRows(visibleRows.value, overviewSort.value));
const unitColumns = computed<readonly UnitColumn[]>(() => buildUnitColumns(countryRows.value));
const sortedUnitRows = computed(() => sortUnitRows(countryRows.value, unitSort.value));
const chartHeight = computed(() => props.embedded
  ? Math.max(260, Math.min(360, visibleRows.value.length * 24 + 150))
  : Math.max(320, Math.min(520, visibleRows.value.length * 32 + 180))
);

const OVERVIEW_COLUMNS: readonly OverviewColumn[] = Object.freeze([
  { key: "label", label: "国家" },
  { key: "money", label: "经济" },
  { key: "industry", label: "工业" },
  { key: "tech", label: "科技" },
  { key: "units", label: "兵力" },
  { key: "areas", label: "地块" }
]);
const overviewTableWidth = computed(() =>
  columnWidth("overview", "rank")
  + OVERVIEW_COLUMNS.reduce((total, column) => total + columnWidth("overview", column.key), 0)
);
const unitTableWidth = computed(() =>
  columnWidth("units", "rank")
  + columnWidth("units", "label")
  + columnWidth("units", "total")
  + unitColumns.value.reduce((total, column) => total + columnWidth("units", column.key), 0)
);

watch(
  [scenarioArtifacts, () => props.scenarioImportId] as const,
  ([artifacts, requestedImportId]) => {
    if (requestedImportId && artifacts.some((artifact) => artifact.importId === requestedImportId)) {
      selectedImportId.value = requestedImportId;
      return;
    }
    const current = selectedArtifact.value;
    if (current && artifacts.some((artifact) => artifact.importId === current.importId)) {
      selectedImportId.value = current.importId;
      return;
    }
    selectedImportId.value = artifacts[0]?.importId ?? "";
  },
  { immediate: true }
);

watch(
  countryRows,
  (rows) => {
    const activeIds = new Set(rows.flatMap((row) => row.countryId ? [row.countryId] : []));
    const retained = Object.fromEntries(
      Object.entries(countryFlagUrls.value).filter(([countryId]) => activeIds.has(countryId))
    );
    if (Object.keys(retained).length !== Object.keys(countryFlagUrls.value).length) {
      countryFlagUrls.value = retained;
    }
  }
);

watch(
  [selectedArtifact, () => workspace.summary?.revision] as const,
  ([artifact]) => {
    const generation = ++economyQueryGeneration;
    areaEconomy.value = {};
    if (!artifact?.scenario) return;
    void loadAreaEconomy(artifact, generation);
  },
  { immediate: true }
);

async function loadAreaEconomy(
  artifact: ImportPreview,
  generation: number
): Promise<void> {
  const scenario = artifact.scenario;
  if (!scenario) return;
  const mapArtifact = workspace.projectArtifactForScenario(artifact);
  if (!mapArtifact) return;
  const rows: ScenarioTaxTableRow[] = [];
  let offset = 0;
  try {
    while (true) {
      const page = await workspace.queryScenarioTaxTable({
        scenarioImportId: artifact.importId,
        scenarioId: scenario.id,
        mapImportId: mapArtifact.importId,
        mapId: scenario.mapId,
        offset,
        limit: 200,
        overrideFilter: "all"
      });
      if (generation !== economyQueryGeneration) return;
      rows.push(...page.rows);
      if (page.nextOffset === null) break;
      offset = page.nextOffset;
    }
    areaEconomy.value = Object.freeze(Object.fromEntries(rows.map((row) => [
      row.areaId,
      Object.freeze({
        areaType: row.effectiveAreaType,
        tax: row.effectiveTax,
        industry: row.effectiveIndustry
      })
    ])));
  } catch {
    
  }
}

function columnWidth(table: DashboardTableKind, key: string): number {
  const widths = table === "overview" ? overviewColumnWidths : unitColumnWidths;
  const fallback = key === "rank" ? 58 : key === "label" ? 260 : 96;
  return widths[key] ?? fallback;
}

function beginColumnResize(
  event: PointerEvent,
  table: DashboardTableKind,
  key: string
): void {
  if (event.button !== 0) return;
  event.preventDefault();
  event.stopPropagation();
  resizingColumn.value = {
    table,
    key,
    pointerId: event.pointerId,
    startX: event.clientX,
    startWidth: columnWidth(table, key)
  };
  window.addEventListener("pointermove", onColumnResize);
  window.addEventListener("pointerup", endColumnResize, { once: true });
  window.addEventListener("pointercancel", endColumnResize, { once: true });
  document.documentElement.classList.add("is-resizing-dashboard-column");
}

function onColumnResize(event: PointerEvent): void {
  const active = resizingColumn.value;
  if (!active || active.pointerId !== event.pointerId) return;
  event.preventDefault();
  setColumnWidth(active.table, active.key, active.startWidth + event.clientX - active.startX);
}

function endColumnResize(): void {
  resizingColumn.value = null;
  window.removeEventListener("pointermove", onColumnResize);
  window.removeEventListener("pointerup", endColumnResize);
  window.removeEventListener("pointercancel", endColumnResize);
  document.documentElement.classList.remove("is-resizing-dashboard-column");
}

function adjustColumnWidth(
  event: KeyboardEvent,
  table: DashboardTableKind,
  key: string
): void {
  if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
  setColumnWidth(table, key, columnWidth(table, key) + (event.key === "ArrowRight" ? 12 : -12));
  event.preventDefault();
}

function setColumnWidth(table: DashboardTableKind, key: string, value: number): void {
  const minimum = key === "rank" ? 46 : key === "label" ? 140 : 68;
  const widths = table === "overview" ? overviewColumnWidths : unitColumnWidths;
  widths[key] = Math.round(Math.min(720, Math.max(minimum, value)));
}

onBeforeUnmount(endColumnResize);

function selectScenario(importId: string): void {
  selectedImportId.value = importId;
  workspace.activateImportedScenario(importId);
}

function selectView(view: DashboardView): void {
  internalView.value = view;
  emit("update:view", view);
}

function setCountryFlagUrl(countryId: string, url: string | null): void {
  if (url && countryFlagUrls.value[countryId] === url) return;
  if (!url && !(countryId in countryFlagUrls.value)) return;
  const next = { ...countryFlagUrls.value };
  if (url) next[countryId] = url;
  else delete next[countryId];
  countryFlagUrls.value = next;
}

function buildCountryRows(
  current: CanonicalScenario,
  armyDefinitions: CanonicalArmyDefinitionCatalog | null,
  economyByArea: Readonly<Record<number, AreaEconomyValue>>,
  enabledAreas: readonly boolean[] | undefined
): ResourceRow[] {
  const areas = new Map<string, number>();
  const tax = new Map<string, number>();
  const industry = new Map<string, number>();
  const strength = new Map<string, number>();
  const units = new Map<string, number>();
  const unitCounts = new Map<string, Map<string, number>>();
  const countryIds = new Set(current.countries.map((country) => country.id));
  const countryResourceKeys = new Map(current.countries.map(
    (country) => [country.id, countryRuntimeResourceKey(country)] as const
  ));
  const armyDefinitionIndex = buildArmyDefinitionIndex(armyDefinitions);
  for (const area of Object.values(current.areas)) {
    if (enabledAreas?.[area.id] === false || !countryIds.has(area.countryId)) continue;
    const ownerKey = area.countryId;
    areas.set(ownerKey, (areas.get(ownerKey) ?? 0) + 1);
    const economy = economyByArea[area.id];
    if (economy) {
      const construction = activeResourceBuilding(workspace.gameplayRules,
        workspace.gameplayRules?.scenarios?.find(scenario => scenario.file === current.fileName), area.id) ? null : area.construction;
      tax.set(
        ownerKey,
        (tax.get(ownerKey) ?? 0)
          + scenarioAreaIncomeBreakdown("money", economy.areaType, economy.tax, construction, workspace.gameplayRules?.constructionRules).total
      );
      industry.set(
        ownerKey,
        (industry.get(ownerKey) ?? 0)
          + scenarioAreaIncomeBreakdown("industry", economy.areaType, economy.industry, construction, workspace.gameplayRules?.constructionRules).total
      );
    }
    for (const army of area.armies) {
      strength.set(
        ownerKey,
        (strength.get(ownerKey) ?? 0) + openingArmyStrength(
          army,
          armyDefinitionIndex,
          area.countryId,
          countryResourceKeys.get(area.countryId)
        )
      );
      units.set(ownerKey, (units.get(ownerKey) ?? 0) + 1);
      const type = normalizeUnitType(army.unitType);
      const countryUnits = unitCounts.get(ownerKey) ?? new Map<string, number>();
      countryUnits.set(type, (countryUnits.get(type) ?? 0) + 1);
      unitCounts.set(ownerKey, countryUnits);
    }
  }

  return current.countries.map((country) => {
    const alliance = normalizeDiplomacyAlliance(country.alliance) || "n";
    return {
      key: country.id,
      label: countryDisplayName(country, country.id),
      countryId: country.id,
      alliance,
      color: allianceBaseColor(alliance),
      money: tax.has(country.id)
        ? Math.trunc((tax.get(country.id) ?? 0) * numericFactor(country.taxFactor))
        : numeric(country.money),
      industry: industry.get(country.id) ?? numeric(country.industry),
      tech: numeric(country.techLevel),
      strength: strength.get(country.id) ?? 0,
      units: units.get(country.id) ?? 0,
      areas: areas.get(country.id) ?? 0,
      unitCounts: Object.fromEntries(unitCounts.get(country.id) ?? [])
    };
  }).sort((left, right) => right.units - left.units || right.money - left.money);
}

function openingArmyStrength(
  army: CanonicalScenarioArmy,
  index: ArmyDefinitionIndex,
  countryId: string,
  countryResourceKey: string | undefined
): number {
  const scenarioStrength = nonNegativeNumber(army.strength);
  if (scenarioStrength !== null) return scenarioStrength;
  const currentHp = nonNegativeNumber(army.hp);
  if (currentHp !== null) return currentHp;

  const definition = resolveIndexedArmyDefinition(
    index,
    [countryId, countryResourceKey],
    army.unitType
  );
  return nonNegativeNumber(definition?.strength) ?? 0;
}

function nonNegativeNumber(value: number | null | undefined): number | null {
  return typeof value === "number" && Number.isFinite(value) ? Math.max(0, value) : null;
}

function buildAllianceRows(
  rows: readonly ResourceRow[],
  current: CanonicalScenario | null,
  totalColor: string
): ResourceRow[] {
  if (!current) return [];
  const countries = new Map(current.countries.map((country) => [country.id, country] as const));
  const groups = new Map<string, ResourceRow[]>();
  const neutralCountries: ResourceRow[] = [];
  for (const row of rows) {
    const country = row.countryId ? countries.get(row.countryId) : undefined;
    const alliance = normalizeDiplomacyAlliance(country?.alliance ?? "") || "n";
    if (alliance === "n") {
      neutralCountries.push(row);
      continue;
    }
    const values = groups.get(alliance) ?? [];
    values.push(row);
    groups.set(alliance, values);
  }
  const alliances = [...groups.entries()]
    .map(([alliance, values]) => ({
      ...sumRows(values, totalColor),
      key: alliance,
      label: `阵营 ${alliance.toUpperCase()}`,
      alliance,
      color: allianceBaseColor(alliance)
    }));
  return [...alliances, ...neutralCountries]
    .sort((left, right) => right.strength - left.strength || right.units - left.units);
}

function sumRows(rows: readonly ResourceRow[], totalColor: string): ResourceRow {
  return rows.reduce<ResourceRow>((result, row) => ({
    ...result,
    money: result.money + row.money,
    industry: result.industry + row.industry,
    tech: result.tech + row.tech,
    strength: result.strength + row.strength,
    units: result.units + row.units,
    areas: result.areas + row.areas,
    unitCounts: mergeUnitCounts(result.unitCounts, row.unitCounts)
  }), {
    key: "total",
    label: "总计",
    alliance: "n",
    color: totalColor,
    money: 0,
    industry: 0,
    tech: 0,
    strength: 0,
    units: 0,
    areas: 0,
    unitCounts: {}
  });
}

function mergeUnitCounts(
  left: Readonly<Record<string, number>>,
  right: Readonly<Record<string, number>>
): Readonly<Record<string, number>> {
  const result: Record<string, number> = { ...left };
  for (const [type, count] of Object.entries(right)) {
    result[type] = (result[type] ?? 0) + count;
  }
  return result;
}

function normalizeUnitType(value: string): string {
  return value.trim().toLocaleLowerCase("en-US") || "unknown";
}

function buildEconomyOption(
  rows: readonly ResourceRow[],
  flagUrls: Readonly<Record<string, string>>,
  expanded: boolean,
  theme: UiThemePalette
): EChartsOption {
  return baseChartOption(rows, [
    barSeries("经济", rows.map((row) => row.money), theme.series[0], theme.text),
    barSeries("工业", rows.map((row) => row.industry), theme.series[2], theme.text)
  ], flagUrls, expanded, theme);
}

function compareEconomyRows(left: ResourceRow, right: ResourceRow): number {
  return right.money - left.money
    || right.industry - left.industry
    || right.strength - left.strength
    || left.key.localeCompare(right.key, "en-US");
}

function compareForceRows(left: ResourceRow, right: ResourceRow): number {
  return right.units - left.units
    || right.areas - left.areas
    || right.tech - left.tech
    || left.key.localeCompare(right.key, "en-US");
}

function buildForceOption(
  rows: readonly ResourceRow[],
  flagUrls: Readonly<Record<string, string>>,
  expanded: boolean,
  theme: UiThemePalette
): EChartsOption {
  return baseChartOption(rows, [
    lineSeries("兵力", rows.map((row) => row.units), theme.series[1]),
    lineSeries("地块", rows.map((row) => row.areas), theme.series[3]),
    lineSeries("科技", rows.map((row) => row.tech), theme.series[4])
  ], flagUrls, expanded, theme);
}

function baseChartOption(
  rows: readonly ResourceRow[],
  series: EChartsOption["series"],
  flagUrls: Readonly<Record<string, string>>,
  expanded: boolean,
  theme: UiThemePalette
): EChartsOption {
  const labels = chartLabels(rows);
  const rich: Record<string, ChartRichStyle> = {
    name: { color: theme.text, fontSize: 11, lineHeight: 16 },
    code: { color: theme.text, fontSize: 9, lineHeight: 14 }
  };
  rows.forEach((row, index) => {
    const url = row.countryId ? flagUrls[row.countryId] : undefined;
    if (url) {
      rich[`flag${index}`] = {
        width: 20,
        height: 13,
        borderRadius: 2,
        backgroundColor: { image: url }
      };
    } else {
      rich[`swatch${index}`] = {
        width: 12,
        height: 12,
        borderRadius: 2,
        backgroundColor: row.color
      };
    }
  });
  const visibleCategories = expanded ? 16 : 10;
  return {
    animationDuration: 280,
    color: [...theme.series],
    textStyle: { fontFamily: "Inter, system-ui, sans-serif" },
    tooltip: {
      trigger: "axis",
      axisPointer: { type: "shadow" },
      backgroundColor: theme.surface,
      borderColor: theme.border,
      textStyle: { color: theme.text }
    },
    legend: { top: 0, textStyle: { color: theme.text } },
    grid: {
      left: 24,
      right: 22,
      top: 46,
      bottom: labels.length > 8 || rows.some((row) => row.countryId) ? 94 : 42,
      containLabel: true
    },
    xAxis: {
      type: "category",
      data: labels,
      axisLabel: {
        color: theme.text,
        interval: 0,
        rotate: rows.some((row) => row.countryId) ? 0 : labels.length > 7 ? 34 : 0,
        width: expanded ? 128 : 104,
        overflow: "break",
        formatter: (value: string, index: number) => {
          const row = rows[index];
          const label = value.replace(/[{}]/gu, "");
          const marker = row?.countryId && flagUrls[row.countryId]
            ? `{flag${index}| }`
            : `{swatch${index}| }`;
          return row?.countryId
            ? `${marker} {name|${label}}\n{code|${row.countryId.replace(/[{}]/gu, "")}}`
            : `${marker} {name|${label}}`;
        },
        rich
      },
      axisLine: { lineStyle: { color: theme.axis } },
      axisTick: { show: false }
    },
    yAxis: {
      type: "value",
      minInterval: 1,
      axisLabel: { color: theme.text },
      splitLine: { lineStyle: { color: theme.grid } }
    },
    dataZoom: labels.length > visibleCategories ? [
      {
        type: "inside",
        start: 0,
        end: Math.min(100, (visibleCategories / labels.length) * 100)
      },
      {
        type: "slider",
        height: 18,
        bottom: 4,
        borderColor: theme.axis,
        backgroundColor: theme.grid,
        fillerColor: theme.accentShadow,
        handleStyle: { color: theme.accent, borderColor: theme.accent }
      }
    ] : undefined,
    series
  };
}

function buildUnitColumns(rows: readonly ResourceRow[]): UnitColumn[] {
  const totals = new Map<string, number>();
  for (const row of rows) {
    for (const [type, count] of Object.entries(row.unitCounts)) {
      totals.set(type, (totals.get(type) ?? 0) + count);
    }
  }
  return [...totals.entries()]
    .map(([key, total]) => ({
      key,
      total,
      label: key === "unknown" ? "未知兵种" : displayArmyName(key)
    }))
    .sort((left, right) => right.total - left.total || left.label.localeCompare(right.label, locale.locale));
}

function sortOverviewRows(
  rows: readonly ResourceRow[],
  sort: SortState<OverviewSortKey>
): ResourceRow[] {
  return [...rows].sort((left, right) => compareValues(
    left[sort.key],
    right[sort.key],
    sort.direction
  ) || left.label.localeCompare(right.label, locale.locale));
}

function sortUnitRows(rows: readonly ResourceRow[], sort: SortState<string>): ResourceRow[] {
  return [...rows].sort((left, right) => compareValues(
    unitSortValue(left, sort.key),
    unitSortValue(right, sort.key),
    sort.direction
  ) || left.label.localeCompare(right.label, locale.locale));
}

function unitSortValue(row: ResourceRow, key: string): string | number {
  if (key === "label") return row.label;
  if (key === "total") return row.units;
  return row.unitCounts[key] ?? 0;
}

function compareValues(
  left: string | number,
  right: string | number,
  direction: SortDirection
): number {
  const result = typeof left === "number" && typeof right === "number"
    ? left - right
    : String(left).localeCompare(String(right), locale.locale, { numeric: true });
  return direction === "asc" ? result : -result;
}

function setOverviewSort(key: OverviewSortKey): void {
  overviewSort.value = nextSort(overviewSort.value, key);
}

function setUnitSort(key: string): void {
  unitSort.value = nextSort(unitSort.value, key);
}

function nextSort<TKey extends string>(current: SortState<TKey>, key: TKey): SortState<TKey> {
  return {
    key,
    direction: current.key === key && current.direction === "desc" ? "asc" : "desc"
  };
}

function ariaSort<TKey extends string>(state: SortState<TKey>, key: TKey): "ascending" | "descending" | "none" {
  if (state.key !== key) return "none";
  return state.direction === "asc" ? "ascending" : "descending";
}

function overviewColumnLabel(column: OverviewColumn): string {
  if (column.key !== "label") return column.label;
  return activeView.value === "countries" ? "国家" : "阵营 / 中立国家";
}

function overviewCellValue(row: ResourceRow, key: OverviewSortKey): string {
  const value = row[key];
  return typeof value === "number" ? formatNumber(value) : value;
}

function allianceBaseColor(alliance: string): string {
  const color = scenarioArmyBaseHex({ alliance });
  return `#${color.toString(16).padStart(6, "0")}`;
}

function allianceDisplayName(alliance: string): string {
  return alliance === "n" ? "中立" : `阵营 ${alliance.toUpperCase()}`;
}

function chartLabels(rows: readonly ResourceRow[]): string[] {
  return rows.map((row) => row.label);
}

function barSeries(name: string, data: readonly number[], color: string, labelColor: string) {
  return {
    name,
    type: "bar" as const,
    data: data.map((value) => value === 0
      ? {
          value,
          label: {
            show: true,
            position: "top" as const,
            formatter: "0",
            color: labelColor,
            fontSize: 10
          }
        }
      : value),
    barMaxWidth: 26,
    itemStyle: {
      borderRadius: [4, 4, 0, 0],
      color
    }
  };
}

function lineSeries(name: string, data: readonly number[], color: string) {
  return {
    name,
    type: "line" as const,
    data: [...data],
    smooth: 0.25,
    symbolSize: 7,
    lineStyle: { width: 2, color },
    itemStyle: { color },
    areaStyle: { color, opacity: 0.08 }
  };
}

function numeric(value: string): number {
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : 0;
}

function numericFactor(value: string): number {
  const parsed = Number(value);
  return Number.isFinite(parsed) && parsed >= 0 ? parsed : 1;
}

function formatNumber(value: number): string {
  return new Intl.NumberFormat(locale.locale, { maximumFractionDigits: 1 }).format(value);
}

function modeLabel(mode: CanonicalScenario["mode"]): string {
  return mode === "battle" ? "战役" : "征服";
}

</script>

<template>
  <section
    class="resource-dashboard solid-surface"
    :class="{
      'resource-dashboard--embedded': embedded,
      'resource-dashboard--charts-expanded': chartsExpanded
    }"
    :aria-labelledby="embedded ? undefined : 'resource-dashboard-title'"
    :aria-label="embedded ? locale.t('resource-dashboard.embedded-label') : undefined"
  >
    <header v-if="!embedded" class="resource-dashboard-header">
      <div>
        <p class="eyebrow">剧本资源态势</p>
        <h1 id="resource-dashboard-title">开局态势</h1>
        <p>对比国家与阵营在开局时的经济、工业、兵力与版图。</p>
      </div>
      <div class="resource-dashboard-view-switch" role="group" aria-label="统计层级">
        <button type="button" :class="{ 'is-active': activeView === 'countries' }" :aria-pressed="activeView === 'countries'" @click="selectView('countries')">
          <UsersRound :size="17" aria-hidden="true" />国家
        </button>
        <button type="button" :class="{ 'is-active': activeView === 'alliances' }" :aria-pressed="activeView === 'alliances'" @click="selectView('alliances')">
          <Shield :size="17" aria-hidden="true" />阵营
        </button>
      </div>
    </header>

    <div class="resource-dashboard-content">
      <nav v-if="!embedded && scenarioArtifacts.length" class="resource-dashboard-scenarios" aria-label="选择剧本">
        <button
          v-for="artifact in scenarioArtifacts"
          :key="artifact.importId"
          type="button"
          :class="{ 'is-selected': selectedArtifact?.importId === artifact.importId }"
          :aria-pressed="selectedArtifact?.importId === artifact.importId"
          @click="selectScenario(artifact.importId)"
        >
          <MapBackgroundThumbnail
            :import-id="artifact.importId"
            :map-id="artifact.scenario.mapId"
            :revision="workspace.summary?.revision"
            :alt="`${artifact.scenario.fileName} 地图封面`"
          />
          <span>
            <strong>{{ artifact.scenario.fileName }}</strong>
            <small>{{ modeLabel(artifact.scenario.mode) }} · 地图 {{ artifact.scenario.mapId }}</small>
          </span>
        </button>
      </nav>

      <div v-if="!scenario" class="resource-dashboard-empty">
        <ChartNoAxesCombined :size="34" aria-hidden="true" />
        <strong>还没有可统计的剧本</strong>
        <span>导入一个战役或征服剧本后，这里会自动生成开局态势。</span>
      </div>

      <template v-else>
        <CountryChartFlagAsset
          v-for="row in countryRows"
          :key="`chart-flag:${row.key}`"
          :country-id="row.countryId ?? row.key"
          @resolved="setCountryFlagUrl"
        />

        <div class="resource-dashboard-charts">
          <article class="resource-dashboard-chart">
            <header><div><strong>经济与工业</strong><span>{{ activeView === "countries" ? "国家地块税收与工业产出" : "阵营总量与各中立国家产出" }}</span></div><Landmark :size="19" aria-hidden="true" /></header>
            <EChartPanel :option="economyOption" :features="['bar', 'line']" :height="chartHeight" :fill="chartsExpanded" :accessible-label="`${scenario.fileName} 经济与工业对比图`" />
          </article>
          <article class="resource-dashboard-chart">
            <header><div><strong>军力与版图</strong><span>实际兵模数量、地块与科技对比</span></div><Swords :size="19" aria-hidden="true" /></header>
            <EChartPanel :option="forceOption" :features="['bar', 'line']" :height="chartHeight" :fill="chartsExpanded" :accessible-label="`${scenario.fileName} 军力与版图对比图`" />
          </article>
        </div>

        <section v-if="!chartsExpanded" class="resource-dashboard-table-section" aria-label="态势数据">
          <header class="resource-dashboard-table-toolbar">
            <div class="resource-dashboard-table-tabs" role="tablist" aria-label="数据类别">
              <button type="button" role="tab" :aria-selected="tableView === 'overview'" :class="{ 'is-active': tableView === 'overview' }" @click="tableView = 'overview'">总览</button>
              <button type="button" role="tab" :aria-selected="tableView === 'units'" :class="{ 'is-active': tableView === 'units' }" @click="tableView = 'units'">兵种</button>
            </div>
            <span>
              {{ tableView === "overview" ? visibleRows.length : countryRows.length }} 个{{
                tableView === "overview" && activeView === "alliances" ? "阵营 / 中立国家" : "国家"
              }}
            </span>
          </header>

          <div v-if="tableView === 'overview'" class="resource-dashboard-table-scroll" role="tabpanel" aria-label="总览数据">
            <table
              class="resource-dashboard-data-table"
              :style="{
                width: `${overviewTableWidth}px`,
                minWidth: '100%',
                '--resource-dashboard-rank-width': `${columnWidth('overview', 'rank')}px`
              }"
            >
              <colgroup>
                <col :style="{ width: `${columnWidth('overview', 'rank')}px` }" />
                <col
                  v-for="column in OVERVIEW_COLUMNS"
                  :key="`overview-col:${column.key}`"
                  :style="{ width: `${columnWidth('overview', column.key)}px` }"
                />
              </colgroup>
              <thead>
                <tr>
                  <th class="resource-dashboard-rank-column" scope="col">
                    序号
                    <span
                      class="resource-dashboard-column-resizer"
                      role="separator"
                      tabindex="0"
                      aria-orientation="vertical"
                      aria-label="调整序号列宽"
                      aria-valuemin="46"
                      aria-valuemax="720"
                      :aria-valuenow="columnWidth('overview', 'rank')"
                      @pointerdown="beginColumnResize($event, 'overview', 'rank')"
                      @keydown="adjustColumnWidth($event, 'overview', 'rank')"
                    />
                  </th>
                  <th
                    v-for="column in OVERVIEW_COLUMNS"
                    :key="column.key"
                    :class="{ 'resource-dashboard-identity-column': column.key === 'label' }"
                    scope="col"
                    :aria-sort="ariaSort(overviewSort, column.key)"
                  >
                    <button type="button" @click="setOverviewSort(column.key)">
                      <span>{{ overviewColumnLabel(column) }}</span>
                      <ArrowUp v-if="overviewSort.key === column.key && overviewSort.direction === 'asc'" :size="13" aria-hidden="true" />
                      <ArrowDown v-else-if="overviewSort.key === column.key" :size="13" aria-hidden="true" />
                      <ArrowUpDown v-else :size="13" aria-hidden="true" />
                    </button>
                    <span
                      class="resource-dashboard-column-resizer"
                      role="separator"
                      tabindex="0"
                      aria-orientation="vertical"
                      :aria-label="`调整${overviewColumnLabel(column)}列宽`"
                      :aria-valuemin="column.key === 'label' ? 140 : 68"
                      aria-valuemax="720"
                      :aria-valuenow="columnWidth('overview', column.key)"
                      @pointerdown="beginColumnResize($event, 'overview', column.key)"
                      @keydown="adjustColumnWidth($event, 'overview', column.key)"
                    />
                  </th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="(row, index) in sortedOverviewRows" :key="row.key">
                  <td class="resource-dashboard-rank-cell">{{ index + 1 }}</td>
                  <th class="resource-dashboard-identity-cell" scope="row">
                    <span class="resource-dashboard-identity-content">
                      <span
                        class="resource-dashboard-alliance-swatch"
                        :class="{ 'resource-dashboard-alliance-swatch--country': row.countryId }"
                        :style="{ background: row.color }"
                        role="img"
                        :aria-label="`${allianceDisplayName(row.alliance)}底座颜色`"
                      />
                      <CountryFlagThumbnail v-if="row.countryId" :country-id="row.countryId" :alt="`${row.label} 国旗`" :interactive="false" />
                      <span>{{ row.label }}<small v-if="row.countryId">{{ row.countryId }} · {{ allianceDisplayName(row.alliance) }}</small></span>
                    </span>
                  </th>
                  <td v-for="column in OVERVIEW_COLUMNS.slice(1)" :key="column.key">{{ overviewCellValue(row, column.key) }}</td>
                </tr>
              </tbody>
            </table>
          </div>

          <div v-else class="resource-dashboard-table-scroll" role="tabpanel" aria-label="各国家兵种数据">
            <table
              class="resource-dashboard-unit-table resource-dashboard-data-table"
              :style="{
                width: `${unitTableWidth}px`,
                minWidth: '100%',
                '--resource-dashboard-rank-width': `${columnWidth('units', 'rank')}px`
              }"
            >
              <colgroup>
                <col :style="{ width: `${columnWidth('units', 'rank')}px` }" />
                <col :style="{ width: `${columnWidth('units', 'label')}px` }" />
                <col :style="{ width: `${columnWidth('units', 'total')}px` }" />
                <col
                  v-for="column in unitColumns"
                  :key="`unit-col:${column.key}`"
                  :style="{ width: `${columnWidth('units', column.key)}px` }"
                />
              </colgroup>
              <thead>
                <tr>
                  <th class="resource-dashboard-rank-column" scope="col">
                    序号
                    <span
                      class="resource-dashboard-column-resizer"
                      role="separator"
                      tabindex="0"
                      aria-orientation="vertical"
                      aria-label="调整序号列宽"
                      aria-valuemin="46"
                      aria-valuemax="720"
                      :aria-valuenow="columnWidth('units', 'rank')"
                      @pointerdown="beginColumnResize($event, 'units', 'rank')"
                      @keydown="adjustColumnWidth($event, 'units', 'rank')"
                    />
                  </th>
                  <th class="resource-dashboard-identity-column" scope="col" :aria-sort="ariaSort(unitSort, 'label')">
                    <button type="button" @click="setUnitSort('label')">
                      <span>国家</span>
                      <ArrowUp v-if="unitSort.key === 'label' && unitSort.direction === 'asc'" :size="13" aria-hidden="true" />
                      <ArrowDown v-else-if="unitSort.key === 'label'" :size="13" aria-hidden="true" />
                      <ArrowUpDown v-else :size="13" aria-hidden="true" />
                    </button>
                    <span
                      class="resource-dashboard-column-resizer"
                      role="separator"
                      tabindex="0"
                      aria-orientation="vertical"
                      aria-label="调整国家列宽"
                      aria-valuemin="140"
                      aria-valuemax="720"
                      :aria-valuenow="columnWidth('units', 'label')"
                      @pointerdown="beginColumnResize($event, 'units', 'label')"
                      @keydown="adjustColumnWidth($event, 'units', 'label')"
                    />
                  </th>
                  <th scope="col" :aria-sort="ariaSort(unitSort, 'total')">
                    <button type="button" @click="setUnitSort('total')">
                      <span>部队总数</span>
                      <ArrowUp v-if="unitSort.key === 'total' && unitSort.direction === 'asc'" :size="13" aria-hidden="true" />
                      <ArrowDown v-else-if="unitSort.key === 'total'" :size="13" aria-hidden="true" />
                      <ArrowUpDown v-else :size="13" aria-hidden="true" />
                    </button>
                    <span
                      class="resource-dashboard-column-resizer"
                      role="separator"
                      tabindex="0"
                      aria-orientation="vertical"
                      aria-label="调整部队总数列宽"
                      aria-valuemin="68"
                      aria-valuemax="720"
                      :aria-valuenow="columnWidth('units', 'total')"
                      @pointerdown="beginColumnResize($event, 'units', 'total')"
                      @keydown="adjustColumnWidth($event, 'units', 'total')"
                    />
                  </th>
                  <th v-for="column in unitColumns" :key="column.key" scope="col" :aria-sort="ariaSort(unitSort, column.key)">
                    <button type="button" @click="setUnitSort(column.key)">
                      <span>{{ column.label }}</span>
                      <ArrowUp v-if="unitSort.key === column.key && unitSort.direction === 'asc'" :size="13" aria-hidden="true" />
                      <ArrowDown v-else-if="unitSort.key === column.key" :size="13" aria-hidden="true" />
                      <ArrowUpDown v-else :size="13" aria-hidden="true" />
                    </button>
                    <span
                      class="resource-dashboard-column-resizer"
                      role="separator"
                      tabindex="0"
                      aria-orientation="vertical"
                      :aria-label="`调整${column.label}列宽`"
                      aria-valuemin="68"
                      aria-valuemax="720"
                      :aria-valuenow="columnWidth('units', column.key)"
                      @pointerdown="beginColumnResize($event, 'units', column.key)"
                      @keydown="adjustColumnWidth($event, 'units', column.key)"
                    />
                  </th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="(row, index) in sortedUnitRows" :key="row.key">
                  <td class="resource-dashboard-rank-cell">{{ index + 1 }}</td>
                  <th class="resource-dashboard-identity-cell" scope="row">
                    <span class="resource-dashboard-identity-content">
                      <span
                        class="resource-dashboard-alliance-swatch resource-dashboard-alliance-swatch--country"
                        :style="{ background: row.color }"
                        role="img"
                        :aria-label="`${allianceDisplayName(row.alliance)}底座颜色`"
                      />
                      <CountryFlagThumbnail v-if="row.countryId" :country-id="row.countryId" :alt="`${row.label} 国旗`" :interactive="false" />
                      <span>{{ row.label }}<small v-if="row.countryId">{{ row.countryId }} · {{ allianceDisplayName(row.alliance) }}</small></span>
                    </span>
                  </th>
                  <td>{{ row.units }}</td>
                  <td v-for="column in unitColumns" :key="column.key">{{ row.unitCounts[column.key] ?? 0 }}</td>
                </tr>
              </tbody>
            </table>
          </div>
        </section>
      </template>
    </div>
  </section>
</template>
