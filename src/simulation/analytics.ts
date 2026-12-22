import type {
  CombatResolvedEnginePayload,
  CountryDefeatedEnginePayload,
  CountrySnapshot,
  EngineEventEnvelope,
  HistoricalEventEnginePayload,
  RoundCompletedEnginePayload,
  RunCompletedEnginePayload,
  RunStartedEnginePayload,
  TerritoryChangedEnginePayload,
  UnitLifecycleEnginePayload
} from "./contracts";

export interface VictoryDatum {
  id: string;
  wins: number;
  winRate: number;
}

export interface ExtremeSummary {
  averageEndRound: number;
  fastestWinRound?: number;
  fastestWinRunId?: string;
  fastestWinFactionIds?: string[];
  fastestWinCountryIds?: string[];
  fastestDefeatRound?: number;
  fastestDefeatCountryId?: string;
}

export interface CountryTrend {
  countryId: string;
  rounds: number[];
  money: number[];
  taxRate: number[];
  income: number[];
  strength: number[];
  territory: number[];
}

export interface CountryPower {
  countryId: string;
  winRate: number;
  economy: number;
  income: number;
  strength: number;
  territory: number;
}

export interface EventTimelineDatum {
  eventId: string;
  averageRound: number;
  minimumRound: number;
  maximumRound: number;
  triggerCount: number;
}

export interface HeatAreaDatum {
  areaId: number;
  x: number;
  y: number;
  combatCount: number;
  casualtyValue: number;
  territoryChanges: number;
}

export interface UnitEfficiencyDatum {
  countryId: string;
  unitType: string;
  averageCost: number;
  averageMaintenance: number;
  averageKillValue: number;
  averageSurvivalRounds: number;
  samples: number;
}

export interface TreemapFrame {
  round: number;
  countries: Array<{ countryId: string; territory: number }>;
}

export interface SimulationAnalysisSnapshot {
  settledRuns: number;
  mapId?: number;
  factionWins: VictoryDatum[];
  countryWins: VictoryDatum[];
  countryFactions: Record<string, string>;
  extremes: ExtremeSummary;
  trends: CountryTrend[];
  powers: CountryPower[];
  eventTimeline: EventTimelineDatum[];
  heatAreas: HeatAreaDatum[];
  unitEfficiency: UnitEfficiencyDatum[];
  treemapFrames: TreemapFrame[];
}

interface MetricAccumulator {
  count: number;
  money: number;
  taxRate: number;
  income: number;
  strength: number;
  territory: number;
}

interface CountryTotals extends MetricAccumulator {
  samples: number;
}

interface EventAccumulator {
  count: number;
  sumRound: number;
  minimumRound: number;
  maximumRound: number;
}

interface HeatAccumulator {
  areaId: number;
  x: number;
  y: number;
  combatCount: number;
  casualtyValue: number;
  territoryChanges: number;
}

interface LiveUnit {
  countryId: string;
  unitType: string;
  spawnedRound: number;
}

interface AreaLocation {
  x: number;
  y: number;
}

interface UnitAccumulator {
  countryId: string;
  unitType: string;
  samples: number;
  totalCost: number;
  totalMaintenance: number;
  totalKillValue: number;
  totalSurvivalRounds: number;
  survivalSamples: number;
}

interface RunAggregate {
  countryFactions: Map<string, string>;
  trends: Map<string, Map<number, MetricAccumulator>>;
  countryTotals: Map<string, CountryTotals>;
  events: Map<string, EventAccumulator>;
  heat: Map<number, HeatAccumulator>;
  units: Map<string, UnitAccumulator>;
  liveUnits: Map<string, LiveUnit>;
  defeatedCountryIds: Set<string>;
  fastestDefeatRound?: number;
  fastestDefeatCountryId?: string;
  completion?: RunCompletedEnginePayload;
}

const EMPTY_ANALYSIS: SimulationAnalysisSnapshot = {
  settledRuns: 0,
  factionWins: [],
  countryWins: [],
  countryFactions: {},
  extremes: { averageEndRound: 0 },
  trends: [],
  powers: [],
  eventTimeline: [],
  heatAreas: [],
  unitEfficiency: [],
  treemapFrames: []
};

const MAX_TREND_POINTS_PER_COUNTRY = 512;

export function emptySimulationAnalysis(): SimulationAnalysisSnapshot {
  return { ...EMPTY_ANALYSIS, extremes: { averageEndRound: 0 } };
}

export class SimulationAnalyticsAccumulator {
  private readonly factionWins = new Map<string, number>();
  private readonly countryWins = new Map<string, number>();
  private readonly countryFactions = new Map<string, string>();
  private readonly trends = new Map<string, Map<number, MetricAccumulator>>();
  private readonly countryTotals = new Map<string, CountryTotals>();
  private readonly events = new Map<string, EventAccumulator>();
  private readonly heat = new Map<number, HeatAccumulator>();
  private readonly units = new Map<string, UnitAccumulator>();
  private readonly activeRuns = new Map<string, RunAggregate>();
  private readonly settledRunIds = new Set<string>();
  private settledRuns = 0;
  private totalEndRounds = 0;
  private fastestWinRound?: number;
  private fastestWinRunId?: string;
  private fastestWinFactionIds?: string[];
  private fastestWinCountryIds?: string[];
  private fastestDefeatRound?: number;
  private fastestDefeatCountryId?: string;
  private mapId?: number;
  private readonly mapAreas = new Map<number, AreaLocation>();
  private trendBucketSize = 1;

  accept(event: EngineEventEnvelope): void {
    if (event.type === "runStarted") {
      if (this.settledRunIds.has(event.runId) || this.activeRuns.has(event.runId)) return;
      const run = createRunAggregate();
      this.activeRuns.set(event.runId, run);
      this.acceptRunStarted(run, event);
      return;
    }
    if (event.type === "runCompleted") {
      this.acceptCompleted(event);
      return;
    }
    const run = this.activeRuns.get(event.runId);
    if (!run) return;
    switch (event.type) {
      case "roundCompleted":
        this.acceptRound(run, event);
        break;
      case "combatResolved":
        this.acceptCombat(run, event);
        break;
      case "territoryChanged":
        this.acceptTerritory(run, event);
        break;
      case "countryDefeated":
        this.acceptDefeat(run, event);
        break;
      case "historicalEventTriggered":
        this.acceptHistoricalEvent(run, event);
        break;
      case "unitLifecycle":
        this.acceptUnitLifecycle(run, event);
    }
  }

  discardRun(runId: string): void {
    this.activeRuns.delete(runId);
  }

  finishJob(): void {
    this.activeRuns.clear();
    this.settledRunIds.clear();
    this.mapAreas.clear();
  }

  finalizeRun(runId: string): void {
    if (this.settledRunIds.has(runId)) return;
    const run = this.activeRuns.get(runId);
    const completion = run?.completion;
    if (!run || !completion) return;
    this.activeRuns.delete(runId);
    this.settledRunIds.add(runId);
    this.finishLiveUnits(run, completion.finalRound);
    this.mergeRun(run);
    this.settledRuns += 1;
    this.totalEndRounds += completion.finalRound;
    for (const faction of completion.winningFactionIds) {
      increment(this.factionWins, faction);
    }
    for (const country of completion.winningCountryIds) {
      increment(this.countryWins, country);
    }
    if (completion.winningCountryIds.length > 0 &&
        (this.fastestWinRound === undefined || completion.finalRound < this.fastestWinRound)) {
      this.fastestWinRound = completion.finalRound;
      this.fastestWinRunId = runId;
      this.fastestWinFactionIds = [...completion.winningFactionIds];
      this.fastestWinCountryIds = [...completion.winningCountryIds];
    }
  }

  snapshot(): SimulationAnalysisSnapshot {
    const countryIds = new Set([
      ...this.countryFactions.keys(),
      ...this.countryTotals.keys(),
      ...this.countryWins.keys()
    ]);
    const factionIds = new Set([
      ...this.countryFactions.values(),
      ...this.factionWins.keys()
    ]);
    const trends = [...this.trends.entries()]
      .map(([countryId, byRound]) => {
        const rows = [...byRound.entries()].sort(([left], [right]) => left - right);
        return {
          countryId,
          rounds: rows.map(([round]) => round),
          money: rows.map(([, value]) => average(value.money, value.count)),
          taxRate: rows.map(([, value]) => average(value.taxRate, value.count)),
          income: rows.map(([, value]) => average(value.income, value.count)),
          strength: rows.map(([, value]) => average(value.strength, value.count)),
          territory: rows.map(([, value]) => average(value.territory, value.count))
        };
      })
      .sort((left, right) => left.countryId.localeCompare(right.countryId));
    const powers = [...this.countryTotals.entries()]
      .map(([countryId, totals]) => ({
        countryId,
        winRate: this.settledRuns > 0
          ? ((this.countryWins.get(countryId) ?? 0) / this.settledRuns) * 100
          : 0,
        economy: average(totals.money, totals.samples),
        income: average(totals.income, totals.samples),
        strength: average(totals.strength, totals.samples),
        territory: average(totals.territory, totals.samples)
      }))
      .sort((left, right) => right.strength - left.strength);
    const eventTimeline = [...this.events.entries()]
      .map(([eventId, value]) => ({
        eventId,
        averageRound: average(value.sumRound, value.count),
        minimumRound: value.minimumRound,
        maximumRound: value.maximumRound,
        triggerCount: value.count
      }))
      .sort((left, right) => left.averageRound - right.averageRound);
    const unitEfficiency = [...this.units.values()]
      .filter((value) => !isAirstrikeUnit(value.unitType))
      .map((value) => ({
        countryId: value.countryId,
        unitType: value.unitType,
        averageCost: average(value.totalCost, value.samples),
        averageMaintenance: average(value.totalMaintenance, value.samples),
        averageKillValue: average(value.totalKillValue, value.samples),
        averageSurvivalRounds: average(value.totalSurvivalRounds, value.survivalSamples),
        samples: value.samples
      }))
      .sort((left, right) => right.samples - left.samples);

    return {
      settledRuns: this.settledRuns,
      mapId: this.mapId,
      factionWins: sortedVictories(this.factionWins, factionIds, this.settledRuns),
      countryWins: sortedVictories(this.countryWins, countryIds, this.settledRuns),
      countryFactions: Object.fromEntries(this.countryFactions),
      extremes: {
        averageEndRound: average(this.totalEndRounds, this.settledRuns),
        fastestWinRound: this.fastestWinRound,
        fastestWinRunId: this.fastestWinRunId,
        fastestWinFactionIds: this.fastestWinFactionIds
          ? [...this.fastestWinFactionIds]
          : undefined,
        fastestWinCountryIds: this.fastestWinCountryIds
          ? [...this.fastestWinCountryIds]
          : undefined,
        fastestDefeatRound: this.fastestDefeatRound,
        fastestDefeatCountryId: this.fastestDefeatCountryId
      },
      trends,
      powers,
      eventTimeline,
      heatAreas: [...this.heat.values()].sort(
        (left, right) => right.casualtyValue - left.casualtyValue
      ),
      unitEfficiency,
      treemapFrames: createTreemapFrames(trends)
    };
  }

  private acceptRunStarted(run: RunAggregate, event: EngineEventEnvelope): void {
    const payload = event.payload as RunStartedEnginePayload;
    if (Number.isSafeInteger(payload.mapId) && (payload.mapId ?? -1) >= 0) {
      if (this.mapId === undefined) this.mapId = payload.mapId;
    }
    if (this.mapAreas.size === 0) {
      for (const area of payload.areas ?? []) {
        this.mapAreas.set(area.areaId, { x: area.x, y: area.y });
      }
    }
    for (const country of payload.countries ?? []) {
      run.countryFactions.set(country.countryId, country.factionId);
    }
    this.acceptCountrySnapshots(run, 0, payload.countries ?? []);
  }

  private acceptRound(run: RunAggregate, event: EngineEventEnvelope): void {
    const payload = event.payload as RoundCompletedEnginePayload;
    this.acceptCountrySnapshots(run, event.round ?? 0, payload.countries ?? []);
  }

  private acceptCountrySnapshots(
    run: RunAggregate,
    round: number,
    countries: CountrySnapshot[]
  ): void {
    this.ensureTrendCapacity(round);
    const bucket = this.trendBucket(round);
    for (const country of countries) {
      run.countryFactions.set(country.countryId, country.factionId);
      let byRound = run.trends.get(country.countryId);
      if (!byRound) {
        byRound = new Map();
        run.trends.set(country.countryId, byRound);
      }
      const metric = byRound.get(bucket) ?? emptyMetric();
      metric.count += 1;
      metric.money += country.money;
      metric.taxRate += country.taxRateBasisPoints / 100;
      metric.income += country.roundIncome;
      metric.strength += country.totalStrength;
      metric.territory += country.territoryCount;
      byRound.set(bucket, metric);

      const totals = run.countryTotals.get(country.countryId) ?? {
        ...emptyMetric(),
        samples: 0
      };
      totals.samples += 1;
      totals.money += country.money;
      totals.taxRate += country.taxRateBasisPoints / 100;
      totals.income += country.roundIncome;
      totals.strength += country.totalStrength;
      totals.territory += country.territoryCount;
      run.countryTotals.set(country.countryId, totals);
    }
  }

  private acceptCombat(run: RunAggregate, event: EngineEventEnvelope): void {
    const payload = event.payload as CombatResolvedEnginePayload;
    const location = this.mapAreas.get(payload.areaId);
    const heat = this.ensureHeatArea(
      run,
      payload.areaId,
      payload.x ?? location?.x ?? 0,
      payload.y ?? location?.y ?? 0
    );
    heat.combatCount += 1;
    heat.casualtyValue += payload.attackerLossValue + payload.defenderLossValue;
    this.unitAccumulator(run, payload.attackerCountryId, payload.attackerUnitType).totalKillValue +=
      payload.attackerKillValue;
    this.unitAccumulator(run, payload.defenderCountryId, payload.defenderUnitType).totalKillValue +=
      payload.defenderKillValue;
  }

  private acceptTerritory(run: RunAggregate, event: EngineEventEnvelope): void {
    const payload = event.payload as TerritoryChangedEnginePayload;
    const location = this.mapAreas.get(payload.areaId);
    const heat = this.ensureHeatArea(
      run,
      payload.areaId,
      payload.x ?? location?.x ?? 0,
      payload.y ?? location?.y ?? 0
    );
    heat.territoryChanges += 1;
  }

  private acceptDefeat(run: RunAggregate, event: EngineEventEnvelope): void {
    const payload = event.payload as CountryDefeatedEnginePayload;
    if (run.defeatedCountryIds.has(payload.countryId)) return;
    run.defeatedCountryIds.add(payload.countryId);
    const round = event.round ?? 0;
    if (run.fastestDefeatRound === undefined || round < run.fastestDefeatRound) {
      run.fastestDefeatRound = round;
      run.fastestDefeatCountryId = payload.countryId;
    }
  }

  private acceptHistoricalEvent(run: RunAggregate, event: EngineEventEnvelope): void {
    const payload = event.payload as HistoricalEventEnginePayload;
    const round = event.round ?? 0;
    const current = run.events.get(payload.eventId) ?? {
      count: 0,
      sumRound: 0,
      minimumRound: round,
      maximumRound: round
    };
    current.count += 1;
    current.sumRound += round;
    current.minimumRound = Math.min(current.minimumRound, round);
    current.maximumRound = Math.max(current.maximumRound, round);
    run.events.set(payload.eventId, current);
  }

  private acceptUnitLifecycle(run: RunAggregate, event: EngineEventEnvelope): void {
    const payload = event.payload as UnitLifecycleEnginePayload;
    const identity = payload.runtimeId;
    const round = event.round ?? 0;
    if (payload.kind === "spawned") {
      run.liveUnits.set(identity, {
        countryId: payload.countryId,
        unitType: payload.unitType,
        spawnedRound: round
      });
      const unit = this.unitAccumulator(run, payload.countryId, payload.unitType);
      unit.samples += 1;
      unit.totalCost += payload.purchaseCost;
      unit.totalMaintenance += payload.maintenanceCost;
      return;
    }
    const live = run.liveUnits.get(identity);
    if (!live) return;
    const unit = this.unitAccumulator(run, live.countryId, live.unitType);
    unit.totalSurvivalRounds += Math.max(0, round - live.spawnedRound);
    unit.survivalSamples += 1;
    run.liveUnits.delete(identity);
  }

  private acceptCompleted(event: EngineEventEnvelope): void {
    if (this.settledRunIds.has(event.runId)) return;
    const payload = event.payload as RunCompletedEnginePayload;
    const acceptedResult = payload.result === "completed" ||
      payload.result === "maximumRoundsReached";
    const run = this.activeRuns.get(event.runId);
    if (!acceptedResult || !run) return;
    run.completion = {
      result: payload.result,
      finalRound: payload.finalRound,
      winningFactionIds: [...payload.winningFactionIds],
      winningCountryIds: [...payload.winningCountryIds]
    };
  }

  private finishLiveUnits(run: RunAggregate, finalRound: number): void {
    for (const live of run.liveUnits.values()) {
      const unit = this.unitAccumulator(run, live.countryId, live.unitType);
      unit.totalSurvivalRounds += Math.max(0, finalRound - live.spawnedRound);
      unit.survivalSamples += 1;
    }
    run.liveUnits.clear();
  }

  private ensureHeatArea(
    run: RunAggregate,
    areaId: number,
    x: number,
    y: number
  ): HeatAccumulator {
    const existing = run.heat.get(areaId);
    if (existing) {
      if (existing.x === 0 && existing.y === 0) {
        existing.x = x;
        existing.y = y;
      }
      return existing;
    }
    const created = { areaId, x, y, combatCount: 0, casualtyValue: 0, territoryChanges: 0 };
    run.heat.set(areaId, created);
    return created;
  }

  private unitAccumulator(
    run: RunAggregate,
    countryId: string,
    unitType: string
  ): UnitAccumulator {
    const normalizedCountryId = countryId.trim() || "others";
    const normalizedUnitType = unitType.trim() || "unknown";
    const key = unitAccumulatorKey(normalizedCountryId, normalizedUnitType);
    const existing = run.units.get(key);
    if (existing) return existing;
    const created = {
      countryId: normalizedCountryId,
      unitType: normalizedUnitType,
      samples: 0,
      totalCost: 0,
      totalMaintenance: 0,
      totalKillValue: 0,
      totalSurvivalRounds: 0,
      survivalSamples: 0
    };
    run.units.set(key, created);
    return created;
  }

  private mergeRun(run: RunAggregate): void {
    for (const [countryId, factionId] of run.countryFactions) {
      this.countryFactions.set(countryId, factionId);
    }
    mergeNestedMetrics(this.trends, run.trends);
    mergeCountryTotals(this.countryTotals, run.countryTotals);
    mergeEvents(this.events, run.events);
    mergeHeat(this.heat, run.heat);
    mergeUnits(this.units, run.units);
    if (run.fastestDefeatRound !== undefined &&
        (this.fastestDefeatRound === undefined ||
         run.fastestDefeatRound < this.fastestDefeatRound)) {
      this.fastestDefeatRound = run.fastestDefeatRound;
      this.fastestDefeatCountryId = run.fastestDefeatCountryId;
    }
  }

  private trendBucket(round: number): number {
    if (this.trendBucketSize <= 1) return round;
    return Math.floor(Math.max(0, round) / this.trendBucketSize) * this.trendBucketSize;
  }

  private ensureTrendCapacity(round: number): void {
    let nextSize = this.trendBucketSize;
    while (Math.floor(Math.max(0, round) / nextSize) >= MAX_TREND_POINTS_PER_COUNTRY) {
      nextSize *= 2;
    }
    if (nextSize === this.trendBucketSize) return;
    this.trendBucketSize = nextSize;
    rebinNestedMetrics(this.trends, nextSize);
    for (const run of this.activeRuns.values()) {
      rebinNestedMetrics(run.trends, nextSize);
    }
  }
}

function createRunAggregate(): RunAggregate {
  return {
    countryFactions: new Map(),
    trends: new Map(),
    countryTotals: new Map(),
    events: new Map(),
    heat: new Map(),
    units: new Map(),
    liveUnits: new Map(),
    defeatedCountryIds: new Set()
  };
}

function mergeNestedMetrics(
  target: Map<string, Map<number, MetricAccumulator>>,
  source: Map<string, Map<number, MetricAccumulator>>
): void {
  for (const [countryId, sourceRounds] of source) {
    let targetRounds = target.get(countryId);
    if (!targetRounds) {
      targetRounds = new Map();
      target.set(countryId, targetRounds);
    }
    for (const [round, sourceMetric] of sourceRounds) {
      const targetMetric = targetRounds.get(round) ?? emptyMetric();
      addMetric(targetMetric, sourceMetric);
      targetRounds.set(round, targetMetric);
    }
  }
}

function rebinNestedMetrics(
  target: Map<string, Map<number, MetricAccumulator>>,
  bucketSize: number
): void {
  for (const [countryId, sourceRounds] of target) {
    const rebinned = new Map<number, MetricAccumulator>();
    for (const [round, sourceMetric] of sourceRounds) {
      const bucket = Math.floor(Math.max(0, round) / bucketSize) * bucketSize;
      const targetMetric = rebinned.get(bucket) ?? emptyMetric();
      addMetric(targetMetric, sourceMetric);
      rebinned.set(bucket, targetMetric);
    }
    target.set(countryId, rebinned);
  }
}

function mergeCountryTotals(
  target: Map<string, CountryTotals>,
  source: Map<string, CountryTotals>
): void {
  for (const [countryId, sourceTotals] of source) {
    const targetTotals = target.get(countryId) ?? { ...emptyMetric(), samples: 0 };
    addMetric(targetTotals, sourceTotals);
    targetTotals.samples += sourceTotals.samples;
    target.set(countryId, targetTotals);
  }
}

function mergeEvents(
  target: Map<string, EventAccumulator>,
  source: Map<string, EventAccumulator>
): void {
  for (const [eventId, sourceEvent] of source) {
    const targetEvent = target.get(eventId);
    if (!targetEvent) {
      target.set(eventId, { ...sourceEvent });
      continue;
    }
    targetEvent.count += sourceEvent.count;
    targetEvent.sumRound += sourceEvent.sumRound;
    targetEvent.minimumRound = Math.min(targetEvent.minimumRound, sourceEvent.minimumRound);
    targetEvent.maximumRound = Math.max(targetEvent.maximumRound, sourceEvent.maximumRound);
  }
}

function mergeHeat(
  target: Map<number, HeatAccumulator>,
  source: Map<number, HeatAccumulator>
): void {
  for (const [areaId, sourceArea] of source) {
    const targetArea = target.get(areaId);
    if (!targetArea) {
      target.set(areaId, { ...sourceArea });
      continue;
    }
    if (targetArea.x === 0 && targetArea.y === 0) {
      targetArea.x = sourceArea.x;
      targetArea.y = sourceArea.y;
    }
    targetArea.combatCount += sourceArea.combatCount;
    targetArea.casualtyValue += sourceArea.casualtyValue;
    targetArea.territoryChanges += sourceArea.territoryChanges;
  }
}

function mergeUnits(
  target: Map<string, UnitAccumulator>,
  source: Map<string, UnitAccumulator>
): void {
  for (const [key, sourceUnit] of source) {
    const targetUnit = target.get(key) ?? {
      countryId: sourceUnit.countryId,
      unitType: sourceUnit.unitType,
      samples: 0,
      totalCost: 0,
      totalMaintenance: 0,
      totalKillValue: 0,
      totalSurvivalRounds: 0,
      survivalSamples: 0
    };
    targetUnit.samples += sourceUnit.samples;
    targetUnit.totalCost += sourceUnit.totalCost;
    targetUnit.totalMaintenance += sourceUnit.totalMaintenance;
    targetUnit.totalKillValue += sourceUnit.totalKillValue;
    targetUnit.totalSurvivalRounds += sourceUnit.totalSurvivalRounds;
    targetUnit.survivalSamples += sourceUnit.survivalSamples;
    target.set(key, targetUnit);
  }
}

function unitAccumulatorKey(countryId: string, unitType: string): string {
  return `${countryId}\u0000${unitType}`;
}

function isAirstrikeUnit(unitType: string): boolean {
  const normalized = unitType.trim().replace(/[\s_-]+/gu, "").toLocaleLowerCase("en-US");
  return normalized === "airstrike" || normalized === "空袭";
}

function addMetric(target: MetricAccumulator, source: MetricAccumulator): void {
  target.count += source.count;
  target.money += source.money;
  target.taxRate += source.taxRate;
  target.income += source.income;
  target.strength += source.strength;
  target.territory += source.territory;
}

function emptyMetric(): MetricAccumulator {
  return { count: 0, money: 0, taxRate: 0, income: 0, strength: 0, territory: 0 };
}

function average(total: number, count: number): number {
  return count > 0 ? total / count : 0;
}

function increment(map: Map<string, number>, identity: string): void {
  if (!identity) return;
  map.set(identity, (map.get(identity) ?? 0) + 1);
}

function sortedVictories(
  map: Map<string, number>,
  identities: ReadonlySet<string>,
  settledRuns: number
): VictoryDatum[] {
  return [...identities]
    .map((id) => {
      const wins = map.get(id) ?? 0;
      return {
        id,
        wins,
        winRate: settledRuns > 0 ? (wins / settledRuns) * 100 : 0
      };
    })
    .sort((left, right) => right.winRate - left.winRate || left.id.localeCompare(right.id));
}

function createTreemapFrames(trends: CountryTrend[]): TreemapFrame[] {
  const allRounds = new Set<number>();
  for (const trend of trends) {
    for (const round of trend.rounds) allRounds.add(round);
  }
  const rounds = [...allRounds].sort((left, right) => left - right);
  const step = Math.max(1, Math.ceil(rounds.length / 60));
  return rounds
    .filter((_, index) => index % step === 0 || index === rounds.length - 1)
    .map((round) => ({
      round,
      countries: trends
        .map((trend) => {
          const index = trend.rounds.indexOf(round);
          return {
            countryId: trend.countryId,
            territory: index >= 0 ? (trend.territory[index] ?? 0) : 0
          };
        })
        .filter((country) => country.territory > 0)
    }));
}
