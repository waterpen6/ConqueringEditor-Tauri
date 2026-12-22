<script setup lang="ts">
import {
  Activity,
  Crosshair,
  LandPlot,
  Radar,
  Route,
  Scale,
  Swords
} from "@lucide/vue";
import type { EChartsOption, SeriesOption } from "echarts";
import { computed, onBeforeUnmount, ref, shallowRef, watch } from "vue";
import CountryFlagThumbnail from "../components/common/CountryFlagThumbnail.vue";
import { useUiThemePalette } from "../composables/use-ui-theme-palette";
import { countryDisplayName, standardCountryName } from "../features/countries/model";
import { useArmyDisplayNames } from "../composables/use-army-display-names";
import { scenarioArmyBaseHex } from "../rendering/scenario-visuals";
import { useLocaleStore } from "../stores/locale";
import { useWorkspaceStore } from "../stores/workspace";
import type { ImportPreview, ScenarioResourceDescriptor } from "../types/contracts";
import type { SimulationAnalysisSnapshot, VictoryDatum } from "./analytics";
import { SimulationChartTooltipAssets } from "./chart-tooltip-assets";
import EChartPanel from "./EChartPanel.vue";
import SimulationChartPreview from "./SimulationChartPreview.vue";
import SimulationHeatMap from "./SimulationHeatMap.vue";

const props = defineProps<{
  analysis: SimulationAnalysisSnapshot;
  scenarioResource: ScenarioResourceDescriptor | null;
  scenarioArtifact: ImportPreview | null;
}>();

const locale = useLocaleStore();
const workspace = useWorkspaceStore();
const { displayArmyName } = useArmyDisplayNames();
const uiTheme = useUiThemePalette();
const trendMetrics = ["money", "taxRate", "income", "strength", "territory"] as const;
type TrendMetric = (typeof trendMetrics)[number];
const trendMetricMessageKeys = {
  money: "simulation.analysis.metric.money",
  taxRate: "simulation.analysis.metric.tax-rate",
  income: "simulation.analysis.metric.income",
  strength: "simulation.analysis.metric.strength",
  territory: "simulation.analysis.metric.territory"
} satisfies Record<TrendMetric, string>;
const trendMetric = ref<TrendMetric>("strength");
const radarExpanded = ref(false);
const trendPanel = ref<HTMLElement | null>(null);
const treemapFlagUrls = shallowRef<Record<string, string | null>>({});

const tooltipAssets = new SimulationChartTooltipAssets(() => ({
  revision: workspace.summary?.revision,
  atlases: workspace.countryVisuals?.atlases,
  armyDefinitions: workspace.armyDefinitions
}));

onBeforeUnmount(() => tooltipAssets.dispose());

const treemapCountryIds = computed(() => [...new Set(
  props.analysis.treemapFrames.flatMap((frame) => frame.countries.map((country) => country.countryId))
)].sort());
watch(
  [
    () => workspace.summary?.revision,
    () => workspace.countryVisuals?.atlases,
    () => treemapCountryIds.value.join("\u0000")
  ],
  async (_value, _previous, onCleanup) => {
    let canceled = false;
    onCleanup(() => { canceled = true; });
    treemapFlagUrls.value = {};
    const flags = await Promise.all(treemapCountryIds.value.map(async (countryId) =>
      [countryId, await tooltipAssets.countryFlagUrl(countryId)] as const
    ));
    if (!canceled) treemapFlagUrls.value = Object.fromEntries(flags);
  },
  { immediate: true }
);

const countriesById = computed(() => new Map(
  (props.scenarioResource?.countries ?? []).map(({ country }) => [
    normalizeIdentity(country.id),
    country
  ] as const)
));
const allCountryIds = computed(() => [...new Set([
  ...(props.scenarioResource?.countries ?? []).map(({ country }) => country.id),
  ...props.analysis.countryWins.map((row) => row.id),
  ...props.analysis.trends.map((row) => row.countryId),
  ...props.analysis.powers.map((row) => row.countryId),
  ...props.analysis.unitEfficiency.map((row) => row.countryId),
  ...props.analysis.treemapFrames.flatMap((frame) =>
    frame.countries.map((row) => row.countryId)
  )
].filter(Boolean))]);
const countrySeriesColors = computed(() => {
  const colors = uiTheme.value.series;
  return new Map(allCountryIds.value.map((countryId, index) => [
    normalizeIdentity(countryId),
    colors[index % colors.length]
  ] as const));
});
const unitRows = computed(() => props.analysis.unitEfficiency.filter(
  (row) => !isAirstrikeUnit(row.unitType)
));
const fastestWinGroups = computed(() => {
  const countryIds = props.analysis.extremes.fastestWinCountryIds ?? [];
  const factionIds = new Set(props.analysis.extremes.fastestWinFactionIds ?? []);
  for (const countryId of countryIds) {
    const factionId = factionIdForCountry(countryId);
    if (factionId) factionIds.add(factionId);
  }
  return [...factionIds].map((factionId) => ({
    factionId,
    label: factionName(factionId),
    color: factionColor(factionId),
    countryIds: countryIds.filter((countryId) =>
      equivalentFaction(factionIdForCountry(countryId), factionId)
    )
  }));
});

const hasAnalysis = computed(() => props.analysis.settledRuns > 0 || props.analysis.trends.length > 0);
const winOption = computed<EChartsOption>(() => ({
  animationDuration: 700,
  animationEasing: "cubicOut",
  tooltip: {
    trigger: "item",
    renderMode: "html",
    appendTo: document.body,
    className: "simulation-echart-tooltip-shell",
    formatter: (params: unknown) => formatVictoryTooltip(params)
  },
  legend: { show: false },
  series: [
    {
      name: locale.t("simulation.analysis.faction-win"),
      type: "pie",
      radius: ["25%", "48%"],
      center: ["50%", "48%"],
      stillShowZeroSum: false,
      itemStyle: { borderWidth: 2, borderColor: uiTheme.value.divider },
      label: { show: false },
      data: victoryChartData(props.analysis.factionWins, "faction")
    },
    {
      name: locale.t("simulation.analysis.country-win"),
      type: "pie",
      radius: ["56%", "73%"],
      center: ["50%", "48%"],
      stillShowZeroSum: false,
      itemStyle: { borderWidth: 2, borderColor: uiTheme.value.divider },
      label: {
        color: uiTheme.value.text,
        fontSize: 10,
        formatter: (params: unknown) => formatVictoryLabel(params)
      },
      data: victoryChartData(props.analysis.countryWins, "country")
    }
  ]
}));

const trendOption = computed<EChartsOption>(() => {
  const metric = trendMetric.value;
  const rounds = [...new Set(props.analysis.trends.flatMap((trend) => trend.rounds))]
    .sort((left, right) => left - right);
  const series: SeriesOption[] = props.analysis.trends.map((trend) => {
    const values = new Map(trend.rounds.map((round, valueIndex) => [round, trend[metric][valueIndex]]));
    const color = countrySeriesColor(trend.countryId);
    return {
      name: countryName(trend.countryId),
      type: "line",
      smooth: 0.32,
      symbol: "none",
      lineStyle: { width: 2, color },
      itemStyle: { color },
      emphasis: { focus: "series" },
      data: rounds.map((round) => {
        const value = values.get(round);
        return value === undefined
          ? null
          : {
              value: chartNumber(value),
              meta: { countryId: trend.countryId, color }
            };
      })
    };
  });
  return {
    animationDuration: 500,
    tooltip: {
      trigger: "axis",
      renderMode: "html",
      appendTo: document.body,
      order: "valueDesc",
      position: (point, _params, _dom, _rect, size) => {
        const bounds = trendPanel.value?.querySelector(".simulation-echart")?.getBoundingClientRect();
        if (!bounds) return point;
        const [width, height] = size.contentSize;
        const preferredX = bounds.left + point[0] + width + 16 > window.innerWidth
          ? point[0] - width - 16 : point[0] + 16;
        return [
          Math.max(12 - bounds.left, Math.min(preferredX, window.innerWidth - bounds.left - width - 12)),
          Math.max(12 - bounds.top, Math.min(point[1] + 16, window.innerHeight - bounds.top - height - 12))
        ];
      },
      className: "simulation-echart-tooltip-shell simulation-echart-tooltip-shell--trends",
      formatter: (items: unknown) => formatTrendTooltip(items, metric)
    },
    legend: { show: false },
    grid: { top: 20, left: 66, right: 24, bottom: 42 },
    xAxis: {
      type: "category",
      boundaryGap: false,
      data: rounds,
      axisLabel: { color: uiTheme.value.text },
      axisLine: { lineStyle: { color: uiTheme.value.axis } }
    },
    yAxis: {
      type: "value",
      axisLabel: {
        color: uiTheme.value.text,
        formatter: (value: number) => metricValue(value, metric)
      },
      splitLine: { lineStyle: { color: uiTheme.value.grid } }
    },
    series
  };
});

const radarOption = computed<EChartsOption>(() => {
  const rows = props.analysis.powers;
  const maxima = {
    winRate: Math.max(100, ...rows.map((row) => row.winRate)),
    economy: maxMetric(rows.map((row) => row.economy)),
    income: maxMetric(rows.map((row) => row.income)),
    strength: maxMetric(rows.map((row) => row.strength)),
    territory: maxMetric(rows.map((row) => row.territory))
  };
  return {
    tooltip: {
      trigger: "item",
      renderMode: "html",
      appendTo: document.body,
      className: "simulation-echart-tooltip-shell",
      formatter: (params: unknown) => formatRadarTooltip(params)
    },
    legend: { show: false },
    radar: {
      radius: radarExpanded.value ? "72%" : "65%",
      center: ["50%", "50%"],
      splitNumber: 4,
      axisName: { color: uiTheme.value.text },
      splitLine: { lineStyle: { color: uiTheme.value.grid } },
      splitArea: { areaStyle: { color: [uiTheme.value.areaSoft, uiTheme.value.areaAlternate] } },
      indicator: [
        { name: locale.t("simulation.analysis.win-rate"), max: maxima.winRate },
        { name: locale.t("simulation.analysis.economy"), max: maxima.economy },
        { name: locale.t("simulation.analysis.income"), max: maxima.income },
        { name: locale.t("simulation.analysis.strength"), max: maxima.strength },
        { name: locale.t("simulation.analysis.territory"), max: maxima.territory }
      ]
    },
    series: [{
      type: "radar",
      symbolSize: 4,
      data: rows.map((row) => {
        const color = countrySeriesColor(row.countryId);
        return {
          name: countryName(row.countryId),
          value: [
            chartNumber(row.winRate),
            chartNumber(row.economy),
            chartNumber(row.income),
            chartNumber(row.strength),
            chartNumber(row.territory)
          ],
          meta: row,
          itemStyle: { color },
          lineStyle: { color },
          areaStyle: { color, opacity: 0.08 }
        };
      })
    }]
  };
});

const timelineOption = computed<EChartsOption>(() => {
  const rows = props.analysis.eventTimeline;
  return {
    color: ["transparent", uiTheme.value.accentMetal],
    tooltip: {
      trigger: "axis",
      renderMode: "html",
      appendTo: document.body,
      className: "simulation-echart-tooltip-shell",
      axisPointer: { type: "shadow" },
      formatter: (items: unknown) => formatTimelineTooltip(items)
    },
    grid: { top: 16, left: 130, right: 34, bottom: 34 },
    xAxis: {
      type: "value",
      axisLabel: { color: uiTheme.value.text, formatter: (value: number) => decimal(value) },
      splitLine: { lineStyle: { color: uiTheme.value.grid } }
    },
    yAxis: {
      type: "category",
      data: rows.map((row) => row.eventId),
      axisLabel: { color: uiTheme.value.text, width: 112, overflow: "truncate" },
      axisLine: { show: false },
      axisTick: { show: false }
    },
    series: [
      {
        name: "start",
        type: "bar",
        stack: "range",
        silent: true,
        itemStyle: { color: "transparent" },
        data: rows.map((row) => row.minimumRound)
      },
      {
        name: locale.t("simulation.analysis.trigger-range"),
        type: "bar",
        stack: "range",
        barWidth: 12,
        itemStyle: { borderRadius: 4, color: uiTheme.value.accentMetal },
        data: rows.map((row) => Math.max(1, row.maximumRound - row.minimumRound))
      }
    ]
  };
});

const heatOption = computed<EChartsOption>(() => {
  const rows = props.analysis.heatAreas.filter((row) => row.combatCount > 0 || row.territoryChanges > 0);
  let maximum = 1;
  for (const row of rows) maximum = Math.max(maximum, row.casualtyValue + row.combatCount);
  return {
    animationDuration: 600,
    tooltip: {
      renderMode: "html",
      appendTo: document.body,
      className: "simulation-echart-tooltip-shell",
      formatter: (params: unknown) => formatHeatTooltip(params)
    },
    grid: { top: 16, left: 16, right: 76, bottom: 16 },
    xAxis: { type: "value", show: false, scale: true },
    yAxis: { type: "value", show: false, scale: true, inverse: true },
    visualMap: {
      min: 0,
      max: chartNumber(maximum),
      right: 2,
      top: "middle",
      calculable: true,
      precision: 2,
      formatter: (value) => decimal(value),
      textStyle: { color: uiTheme.value.text },
      inRange: { color: [...uiTheme.value.heat] }
    },
    series: [{
      type: "scatter",
      data: rows.map((row) => ({
        name: String(row.areaId),
        value: [row.x, row.y, chartNumber(row.casualtyValue + row.combatCount)],
        meta: row
      })),
      symbolSize: (value: unknown) => {
        const weight = Array.isArray(value) ? Number(value[2]) : 0;
        return Math.max(7, Math.min(42, 7 + Math.sqrt(weight) * 1.7));
      },
      itemStyle: { shadowBlur: 14, shadowColor: uiTheme.value.accentShadow }
    }]
  };
});

const bubbleOption = computed<EChartsOption>(() => ({
  tooltip: {
    renderMode: "html",
    appendTo: document.body,
    className: "simulation-echart-tooltip-shell",
    formatter: (params: unknown) => formatBubbleTooltip(params)
  },
  grid: { top: 64, left: 80, right: 48, bottom: 64, containLabel: true },
  xAxis: {
    type: "value",
    name: locale.t("simulation.analysis.cost-axis"),
    max: (extent: { max: number }) => Math.max(1, extent.max) * 1.18,
    nameLocation: "middle",
    nameGap: 34,
    nameTextStyle: { color: uiTheme.value.text },
    axisLabel: { color: uiTheme.value.text, formatter: (value: number) => decimal(value) },
    splitLine: { lineStyle: { color: uiTheme.value.grid } }
  },
  yAxis: {
    type: "value",
    name: locale.t("simulation.analysis.kill-axis"),
    nameGap: 24,
    max: (extent: { max: number }) => Math.max(1, extent.max) * 1.18,
    nameTextStyle: { color: uiTheme.value.text },
    axisLabel: { color: uiTheme.value.text, formatter: (value: number) => decimal(value) },
    splitLine: { lineStyle: { color: uiTheme.value.grid } }
  },
  series: [{
    type: "scatter",
    data: unitRows.value.map((row) => {
      const color = countrySeriesColor(row.countryId);
      return {
        name: unitName(row.unitType),
        value: [
          chartNumber(row.averageCost + row.averageMaintenance),
          chartNumber(row.averageKillValue)
        ],
        meta: row,
        itemStyle: { color, opacity: 0.84 }
      };
    }),
    symbolSize: (_value: unknown, params: unknown) => {
      const dataIndex = Number((params as { dataIndex?: number })?.dataIndex ?? -1);
      const survival = unitRows.value[dataIndex]?.averageSurvivalRounds ?? 0;
      return Math.max(12, Math.min(54, 12 + Math.sqrt(survival) * 7));
    },
    label: { show: true, formatter: "{b}", position: "top", color: uiTheme.value.text, fontSize: 10 },
    emphasis: { focus: "self", scale: 1.15 }
  }]
}));

const treemapOption = computed<EChartsOption>(() => {
  const frames = props.analysis.treemapFrames;
  const baseOption: EChartsOption = {
    timeline: {
      axisType: "category",
      autoPlay: frames.length > 1,
      playInterval: 900,
      bottom: 0,
      data: frames.map((frame) => `R${frame.round}`),
      label: { color: uiTheme.value.text },
      lineStyle: { color: uiTheme.value.axis },
      checkpointStyle: { color: uiTheme.value.accent, borderColor: uiTheme.value.accent },
      controlStyle: { color: uiTheme.value.text, borderColor: uiTheme.value.text }
    },
    tooltip: {
      renderMode: "html",
      appendTo: document.body,
      className: "simulation-echart-tooltip-shell",
      formatter: (params: unknown) => formatTreemapTooltip(params)
    },
    series: [{ type: "treemap" }]
  };
  return {
    baseOption,
    options: frames.map((frame) => ({
      series: [{
        type: "treemap",
        top: 8,
        bottom: 58,
        roam: false,
        nodeClick: false,
        breadcrumb: { show: false },
        label: {
          show: true,
          formatter: (params: unknown) => {
            const item = params as { name?: string; value?: number };
            return `${item.name ?? ""}\n${decimal(item.value)}`;
          },
          color: "#fff",
          position: "inside",
          align: "center",
          verticalAlign: "middle",
          padding: 0,
          textBorderColor: "rgba(0, 0, 0, 0.85)",
          textBorderWidth: 3
        },
        itemStyle: { borderColor: uiTheme.value.divider, borderWidth: 2, gapWidth: 2 },
        data: frame.countries.map((country) => ({
          name: countryName(country.countryId),
          value: chartNumber(country.territory),
          meta: { countryId: country.countryId },
          itemStyle: { color: uiTheme.value.areaSoft },
          label: {
            backgroundColor: treemapFlagUrls.value[country.countryId]
              ? { image: treemapFlagUrls.value[country.countryId]! }
              : uiTheme.value.areaSoft
          }
        }))
      }]
    }))
  } as EChartsOption;
});

function maxMetric(values: number[]): number {
  return Math.max(1, ...values) * 1.1;
}

function normalizeIdentity(value: string): string {
  return value.trim().toLocaleLowerCase("en-US");
}

function countryName(countryId: string): string {
  const normalized = normalizeIdentity(countryId);
  if (["n", "neutral", "__neutral__", "others"].includes(normalized)) {
    return locale.t("simulation.analysis.neutral-country");
  }
  const country = countriesById.value.get(normalized);
  if (country) return countryDisplayName(country, countryId);
  const standardName = standardCountryName(countryId);
  if (standardName) return standardName;
  const fallback = locale.t("simulation.analysis.unknown-country");
  return countryId.trim() ? `${fallback} · ${countryId}` : fallback;
}

function unitName(unitType: string): string {
  const source = unitType.trim();
  const displayName = displayArmyName(source);
  if (displayName !== source || !/^[a-z0-9_-]+$/iu.test(source)) return displayName;
  return `${locale.t("simulation.analysis.custom-unit")} · ${source}`;
}

function countrySeriesColor(countryId: string): string {
  return countrySeriesColors.value.get(normalizeIdentity(countryId)) ?? uiTheme.value.series[0];
}

function factionIdForCountry(countryId: string): string {
  return props.analysis.countryFactions[countryId]
    ?? props.analysis.countryFactions[normalizeIdentity(countryId)]
    ?? countriesById.value.get(normalizeIdentity(countryId))?.alliance
    ?? "";
}

function normalizedFactionCode(factionId: string): string {
  const normalized = normalizeIdentity(factionId);
  const engineAlliance = /^alliance:(\d+)$/u.exec(normalized);
  if (engineAlliance) {
    const index = Number(engineAlliance[1]);
    if (index === 0 || index === 4) return "n";
    if (index >= 1 && index <= 26) return String.fromCharCode(96 + index);
  }
  if (["neutral", "__neutral__"].includes(normalized)) return "n";
  return normalized;
}

function equivalentFaction(left: string, right: string): boolean {
  return Boolean(left && right && normalizedFactionCode(left) === normalizedFactionCode(right));
}

function factionName(factionId: string): string {
  const code = normalizedFactionCode(factionId);
  return code === "n"
    ? locale.t("simulation.analysis.neutral-faction")
    : locale.t("simulation.analysis.faction-name", { code: code.toUpperCase() });
}

function factionMemberCountryIds(factionId: string): string[] {
  const ids = new Set<string>();
  for (const [countryId, assignedFaction] of Object.entries(props.analysis.countryFactions)) {
    if (equivalentFaction(assignedFaction, factionId)) ids.add(countryId);
  }
  for (const { country } of props.scenarioResource?.countries ?? []) {
    if (equivalentFaction(country.alliance, factionId)) ids.add(country.id);
  }
  return [...ids].sort((left, right) => countryName(left).localeCompare(countryName(right)));
}

function factionColor(factionId: string): string {
  const member = factionMemberCountryIds(factionId)
    .map((countryId) => countriesById.value.get(normalizeIdentity(countryId)))
    .find(Boolean);
  const color = scenarioArmyBaseHex(member ?? { alliance: normalizedFactionCode(factionId) });
  return `#${color.toString(16).padStart(6, "0")}`;
}

function victoryChartData(rows: VictoryDatum[], kind: "country" | "faction") {
  return rows.map((row) => {
    const color = kind === "country" ? countrySeriesColor(row.id) : factionColor(row.id);
    return {
      name: kind === "country" ? countryName(row.id) : factionName(row.id),
      value: chartNumber(row.winRate),
      meta: { row, kind, color },
      itemStyle: { color }
    };
  });
}

function formatVictoryTooltip(params: unknown): HTMLElement | string {
  const data = (params as {
    data?: { meta?: { row: VictoryDatum; kind: "country" | "faction"; color: string } }
  })?.data?.meta;
  if (!data) return "";
  const root = tooltipRoot();
  if (data.kind === "country") {
    tooltipIdentity(root, countryName(data.row.id), {
      color: data.color,
      flagId: data.row.id
    });
  } else {
    tooltipIdentity(root, factionName(data.row.id), { color: data.color });
  }
  tooltipStat(root, locale.t("simulation.analysis.win-rate"), `${decimal(data.row.winRate)}%`);
  tooltipStat(root, locale.t("simulation.analysis.win-record", {
    wins: data.row.wins,
    runs: props.analysis.settledRuns
  }), "");
  if (data.kind === "faction") {
    const members = factionMemberCountryIds(data.row.id);
    if (members.length) {
      tooltipDivider(root, locale.t("simulation.analysis.faction-members"));
      for (const countryId of members) {
        tooltipIdentity(root, countryName(countryId), { flagId: countryId, compact: true });
      }
    }
  }
  return root;
}

function formatVictoryLabel(params: unknown): string {
  const item = params as {
    name?: string;
    data?: { meta?: { row: VictoryDatum } };
  };
  const row = item?.data?.meta?.row;
  return row ? `${item.name || row.id} ${decimal(row.winRate)}%` : "";
}

function formatTrendTooltip(items: unknown, metric: TrendMetric): HTMLElement | string {
  const list = Array.isArray(items) ? items : [];
  if (!list.length) return "";
  const root = tooltipRoot();
  root.classList.add("simulation-chart-tooltip--trends");
  const round = (list[0] as { axisValue?: string | number }).axisValue;
  tooltipTitle(root, locale.t("simulation.events.round", { round: round ?? "-" }));
  const countries = props.analysis.trends.map((trend) => {
    const index = trend.rounds.indexOf(Number(round));
    return { countryId: trend.countryId, value: index < 0 ? undefined : trend[metric][index] };
  }).sort((left, right) => (right.value ?? -Infinity) - (left.value ?? -Infinity));
  const rowsPerColumn = Math.max(1, Math.floor((window.innerHeight - 120) / 28));
  const columns = Math.max(1, Math.ceil(countries.length / rowsPerColumn));
  root.style.width = `${Math.min(window.innerWidth - 24, columns * 260 + 22)}px`;
  const grid = document.createElement("div");
  grid.className = "simulation-chart-tooltip__countries";
  grid.style.gridTemplateColumns = `repeat(${columns}, minmax(0, 1fr))`;
  grid.style.gridTemplateRows = `repeat(${Math.max(1, Math.ceil(countries.length / columns))}, 28px)`;
  root.append(grid);
  for (const country of countries) {
    tooltipIdentity(grid, countryName(country.countryId), {
      color: countrySeriesColor(country.countryId),
      flagId: country.countryId,
      value: metricValue(country.value, metric),
      compact: true
    });
  }
  return root;
}

function formatRadarTooltip(params: unknown): HTMLElement | string {
  const row = (params as {
    data?: { meta?: SimulationAnalysisSnapshot["powers"][number] }
  })?.data?.meta;
  if (!row) return "";
  const root = tooltipRoot();
  tooltipIdentity(root, countryName(row.countryId), {
    color: countrySeriesColor(row.countryId),
    flagId: row.countryId
  });
  tooltipStat(root, locale.t("simulation.analysis.win-rate"), `${decimal(row.winRate)}%`);
  tooltipStat(root, locale.t("simulation.analysis.economy"), decimal(row.economy));
  tooltipStat(root, locale.t("simulation.analysis.income"), decimal(row.income));
  tooltipStat(root, locale.t("simulation.analysis.strength"), decimal(row.strength));
  tooltipStat(root, locale.t("simulation.analysis.territory"), decimal(row.territory));
  return root;
}

function formatTimelineTooltip(items: unknown): HTMLElement | string {
  const list = Array.isArray(items) ? items : [];
  const index = Number((list[0] as { dataIndex?: number } | undefined)?.dataIndex ?? -1);
  const row = props.analysis.eventTimeline[index];
  if (!row) return "";
  const root = tooltipRoot();
  tooltipTitle(root, row.eventId);
  tooltipStat(root, locale.t("simulation.analysis.average-round"), decimal(row.averageRound));
  tooltipStat(root, locale.t("simulation.analysis.trigger-range"), `${row.minimumRound} - ${row.maximumRound}`);
  tooltipStat(root, locale.t("simulation.analysis.trigger-count"), String(row.triggerCount));
  return root;
}

function formatHeatTooltip(params: unknown): HTMLElement | string {
  const row = (params as { data?: { meta?: SimulationAnalysisSnapshot["heatAreas"][number] } })
    ?.data?.meta;
  if (!row) return "";
  const root = tooltipRoot();
  tooltipTitle(root, `${locale.t("simulation.analysis.area")} ${row.areaId}`);
  tooltipStat(root, locale.t("simulation.analysis.combats"), String(row.combatCount));
  tooltipStat(root, locale.t("simulation.analysis.casualty-value"), decimal(row.casualtyValue));
  tooltipStat(root, locale.t("simulation.analysis.territory-changes"), String(row.territoryChanges));
  return root;
}

function formatBubbleTooltip(params: unknown): HTMLElement | string {
  const row = (params as { data?: { meta?: SimulationAnalysisSnapshot["unitEfficiency"][number] } })
    ?.data?.meta;
  if (!row) return "";
  const root = tooltipRoot();
  tooltipIdentity(root, unitName(row.unitType), {
    color: countrySeriesColor(row.countryId),
    flagId: row.countryId,
    army: { countryId: row.countryId, unitType: row.unitType },
    subtitle: countryName(row.countryId)
  });
  tooltipStat(root, locale.t("simulation.analysis.average-cost"), decimal(row.averageCost));
  tooltipStat(root, locale.t("simulation.analysis.average-maintenance"), decimal(row.averageMaintenance));
  tooltipStat(root, locale.t("simulation.analysis.average-kill"), decimal(row.averageKillValue));
  tooltipStat(root, locale.t("simulation.analysis.average-survival"), decimal(row.averageSurvivalRounds));
  return root;
}

function formatTreemapTooltip(params: unknown): HTMLElement | string {
  const item = params as {
    value?: number;
    data?: { value?: number; meta?: { countryId: string } };
  };
  const countryId = item.data?.meta?.countryId;
  if (!countryId) return "";
  const root = tooltipRoot();
  tooltipIdentity(root, countryName(countryId), {
    color: countrySeriesColor(countryId),
    flagId: countryId
  });
  tooltipStat(
    root,
    locale.t("simulation.analysis.territory"),
    decimal(item.data?.value ?? item.value)
  );
  if (treemapFlagUrls.value[countryId] === null) {
    tooltipStat(root, locale.t("simulation.analysis.flag-unavailable"), "");
  }
  return root;
}

interface TooltipIdentityOptions {
  color?: string;
  flagId?: string;
  army?: { countryId: string; unitType: string };
  subtitle?: string;
  value?: string;
  compact?: boolean;
}

function tooltipRoot(): HTMLDivElement {
  const root = document.createElement("div");
  root.className = "simulation-chart-tooltip";
  return root;
}

function tooltipTitle(root: HTMLElement, title: string): void {
  const heading = document.createElement("strong");
  heading.className = "simulation-chart-tooltip__title";
  heading.textContent = title;
  root.append(heading);
}

function tooltipIdentity(
  root: HTMLElement,
  title: string,
  options: TooltipIdentityOptions = {}
): void {
  const row = document.createElement("div");
  row.className = "simulation-chart-tooltip__identity";
  row.title = title;
  if (options.compact) row.classList.add("is-compact");
  if (options.color) {
    const swatch = document.createElement("i");
    swatch.className = "simulation-chart-tooltip__swatch";
    swatch.style.backgroundColor = options.color;
    swatch.setAttribute("aria-hidden", "true");
    row.append(swatch);
  }
  if (options.army) {
    row.append(tooltipAssets.armyModel(
      options.army.countryId,
      options.army.unitType,
      title
    ));
  }
  if (options.flagId) row.append(tooltipAssets.countryFlag(options.flagId, title));
  const copy = document.createElement("span");
  copy.className = "simulation-chart-tooltip__copy";
  const primary = document.createElement("strong");
  primary.textContent = title;
  copy.append(primary);
  if (options.subtitle) {
    const subtitle = document.createElement("small");
    subtitle.textContent = options.subtitle;
    copy.append(subtitle);
  }
  row.append(copy);
  if (options.value !== undefined) {
    const value = document.createElement("b");
    value.textContent = options.value;
    row.append(value);
  }
  root.append(row);
}

function tooltipStat(root: HTMLElement, label: string, value: string): void {
  const row = document.createElement("div");
  row.className = "simulation-chart-tooltip__stat";
  const name = document.createElement("span");
  name.textContent = label;
  row.append(name);
  if (value) {
    const content = document.createElement("b");
    content.textContent = value;
    row.append(content);
  } else {
    row.classList.add("is-note");
  }
  root.append(row);
}

function tooltipDivider(root: HTMLElement, label: string): void {
  const divider = document.createElement("span");
  divider.className = "simulation-chart-tooltip__divider";
  divider.textContent = label;
  root.append(divider);
}

function chartNumber(value: number): number {
  return Number(decimal(value));
}

function decimal(value: unknown): string {
  const numeric = Number(value);
  return Number.isFinite(numeric) ? numeric.toFixed(2) : "-";
}

function metricValue(value: unknown, metric: TrendMetric): string {
  const formatted = decimal(value);
  return metric === "taxRate" && formatted !== "-" ? `${formatted}%` : formatted;
}

function isAirstrikeUnit(unitType: string): boolean {
  const normalized = unitType.trim().replace(/[\s_-]+/gu, "").toLocaleLowerCase("en-US");
  return normalized === "airstrike" || normalized === "空袭";
}

</script>

<template>
  <section class="simulation-analysis" aria-labelledby="simulation-analysis-title">
    <header class="simulation-analysis-header">
      <div class="simulation-section-heading">
        <Scale :size="19" aria-hidden="true" />
        <div>
          <h2 id="simulation-analysis-title">{{ locale.t("simulation.analysis.title") }}</h2>
          <p>{{ locale.t("simulation.analysis.samples", { count: analysis.settledRuns }) }}</p>
        </div>
      </div>
    </header>

    <div v-if="!hasAnalysis" class="simulation-analysis-empty">
      {{ locale.t("simulation.analysis.empty") }}
    </div>

    <template v-else>
      <div class="simulation-extremes">
        <article>
          <span>{{ locale.t("simulation.analysis.average-end") }}</span>
          <strong>{{ decimal(analysis.extremes.averageEndRound) }}</strong>
          <small>{{ locale.t("simulation.analysis.round-unit") }}</small>
        </article>
        <article>
          <span>{{ locale.t("simulation.analysis.fastest-win") }}</span>
          <strong>{{ analysis.extremes.fastestWinRound ?? "-" }}</strong>
          <div v-if="fastestWinGroups.length" class="simulation-extreme-winners">
            <div v-for="group in fastestWinGroups" :key="group.factionId">
              <span class="simulation-extreme-faction">
                <i :style="{ backgroundColor: group.color }" aria-hidden="true" />
                <b>{{ group.label }}</b>
              </span>
              <span v-for="countryId in group.countryIds" :key="countryId" class="simulation-extreme-country">
                <CountryFlagThumbnail
                  :country-id="countryId"
                  :alt="countryName(countryId)"
                  :interactive="false"
                />
                <span>{{ countryName(countryId) }}</span>
              </span>
            </div>
          </div>
          <small v-else>{{ locale.t("simulation.analysis.no-winner") }}</small>
        </article>
        <article>
          <span>{{ locale.t("simulation.analysis.fastest-defeat") }}</span>
          <strong>{{ analysis.extremes.fastestDefeatRound ?? "-" }}</strong>
          <small v-if="analysis.extremes.fastestDefeatCountryId" class="simulation-extreme-country">
            <i
              class="simulation-extreme-faction-color"
              :style="{ backgroundColor: factionColor(factionIdForCountry(analysis.extremes.fastestDefeatCountryId)) }"
              aria-hidden="true"
            />
            <CountryFlagThumbnail
              :country-id="analysis.extremes.fastestDefeatCountryId"
              :alt="countryName(analysis.extremes.fastestDefeatCountryId)"
              :interactive="false"
            />
            <span>{{ countryName(analysis.extremes.fastestDefeatCountryId) }}</span>
          </small>
          <small v-else>{{ locale.t("simulation.analysis.no-defeat") }}</small>
        </article>
      </div>

      <div class="simulation-chart-grid">
        <article class="simulation-chart-panel">
          <header><Swords :size="17" /><h3>{{ locale.t("simulation.analysis.wins") }}</h3></header>
          <EChartPanel :option="winOption" :features="['pie']" :accessible-label="locale.t('simulation.analysis.wins')" :height="340" />
        </article>

        <article ref="trendPanel" class="simulation-chart-panel simulation-chart-panel--wide">
          <header>
            <Activity :size="17" />
            <h3>{{ locale.t("simulation.analysis.trends") }}</h3>
            <div class="simulation-chart-tabs" role="group" :aria-label="locale.t('simulation.analysis.trends')">
              <button v-for="metric in trendMetrics"
                :key="metric" type="button" :class="{ 'is-active': trendMetric === metric }"
                :aria-pressed="trendMetric === metric" @click="trendMetric = metric">
                {{ locale.t(trendMetricMessageKeys[metric]) }}
              </button>
            </div>
          </header>
          <EChartPanel :option="trendOption" :features="['line']" :accessible-label="locale.t('simulation.analysis.trends')" :height="360" />
        </article>

        <article class="simulation-chart-panel simulation-chart-panel--radar">
          <header><Radar :size="17" /><h3>{{ locale.t("simulation.analysis.radar") }}</h3></header>
          <SimulationChartPreview
            :title="locale.t('simulation.analysis.radar')"
            :expand-label="locale.t('simulation.analysis.radar-expand')"
            :close-label="locale.t('simulation.analysis.radar-close')"
            :height="340"
            @expanded="radarExpanded = $event"
            v-slot="{ expanded }"
          >
            <EChartPanel :option="radarOption" :features="['radar']"
              :accessible-label="locale.t('simulation.analysis.radar')" :height="340" :fill="expanded" />
          </SimulationChartPreview>
        </article>

        <article v-if="analysis.eventTimeline.length" class="simulation-chart-panel simulation-chart-panel--wide">
          <header><Route :size="17" /><h3>{{ locale.t("simulation.analysis.timeline") }}</h3></header>
          <EChartPanel :option="timelineOption" :features="['bar']" :accessible-label="locale.t('simulation.analysis.timeline')" :height="360" />
        </article>

        <article
          class="simulation-chart-panel"
          :class="analysis.eventTimeline.length ? 'simulation-chart-panel--full' : 'simulation-chart-panel--wide'"
        >
          <header><Crosshair :size="17" /><h3>{{ locale.t("simulation.analysis.heat") }}</h3></header>
          <SimulationHeatMap
            :analysis="analysis"
            :fallback-option="heatOption"
            :scenario="scenarioArtifact?.scenario ?? null"
            :area-enable-state="scenarioArtifact?.scenarioAreaEnableState ?? null"
          />
        </article>

        <article class="simulation-chart-panel simulation-chart-panel--full">
          <header><Swords :size="17" /><h3>{{ locale.t("simulation.analysis.units") }}</h3></header>
          <SimulationChartPreview
            :title="locale.t('simulation.analysis.units')"
            :expand-label="locale.t('simulation.analysis.units-expand')"
            :close-label="locale.t('simulation.analysis.units-close')"
            :height="370"
            v-slot="{ expanded }"
          >
            <EChartPanel :option="bubbleOption" :features="['scatter']"
              :accessible-label="locale.t('simulation.analysis.units')" :height="370" :fill="expanded" />
          </SimulationChartPreview>
        </article>

        <article class="simulation-chart-panel simulation-chart-panel--full">
          <header><LandPlot :size="17" /><h3>{{ locale.t("simulation.analysis.treemap") }}</h3></header>
          <EChartPanel :option="treemapOption" :features="['treemap']" :accessible-label="locale.t('simulation.analysis.treemap')" :height="430" />
        </article>
      </div>
    </template>
  </section>
</template>
