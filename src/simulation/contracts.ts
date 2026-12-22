export const SIMULATION_PROTOCOL = "editor-simulation/v1" as const;
export const ENGINE_PROTOCOL = "remake-sim/v1" as const;

export type SimulationBackend = "mumu" | "windowsSidecar";
export type EngineAvailability = "ready" | "missing" | "incompatible" | "failed";
export type EngineChoicePolicy = "engineDefault" | "firstAvailable" | "seededRandom";
export type SimulationJobState = "succeeded" | "partial" | "failed" | "canceled";

export interface EngineCapabilities {
  protocol: string;
  engineVersion: string;
  buildId: string;
  headless: boolean;
  deterministicSeeds: boolean;
  supportedEvents: string[];
  maxParallelism?: number;
}

export interface SimulationEngineDevice {
  targetId: string;
  name: string;
  state: "stopped" | "starting" | "ready" | "unavailable";
  instanceIndex: number;
}

export interface SimulationEngineStatus {
  protocol: string;
  expectedEngineProtocol: string;
  backend: SimulationBackend;
  availability: EngineAvailability;
  executablePath?: string;
  capabilities?: EngineCapabilities;
  suggestedParallelism: number;
  devices: SimulationEngineDevice[];
  diagnostics: string[];
}

export interface SimulationProbePayload {
  backend: SimulationBackend;
  executablePath?: string;
  mumuInstallDirectory?: string;
}

export interface StartSimulationPayload {
  backend: SimulationBackend;
  environmentRoot?: string;
  executablePath?: string;
  mumuInstallDirectory?: string;
  mumuTargetIds: string[];
  scenarioResourceId: string;
  runCount: number;
  concurrency: number;
  maxRounds: number;
  rootSeed: string;
  runTimeoutSeconds: number;
  heartbeatTimeoutSeconds: number;
  choicePolicy: EngineChoicePolicy;
}

export interface SimulationAccepted {
  protocol: string;
  jobId: string;
  runCount: number;
  concurrency: number;
  resultDirectory: string;
  buildFingerprint?: string;
}

export interface SimulationAttachment {
  accepted: SimulationAccepted;
  recoveredAfterRestart: boolean;
}

export interface EngineEventEnvelope {
  protocol: string;
  runId: string;
  sequence: number;
  type: string;
  round?: number;
  payload: unknown;
}

export interface CountrySnapshot {
  countryId: string;
  factionId: string;
  money: number;
  industry?: number;
  tech?: number;
  customResources?: Array<{resourceId:string;name:string;stock:number;income:number}>;
  objectiveStatus?: -1 | 0 | 1;
  roundIncome: number;
  maintenance: number;
  taxRateBasisPoints: number;
  armyCount: number;
  totalStrength: number;
  territoryCount: number;
  defeated: boolean;
}

export interface MapAreaSnapshot {
  areaId: number;
  x: number;
  y: number;
  initialCountryId: string;
}

export interface RunStartedEnginePayload {
  scenarioResourceId: string;
  scenarioMode: string;
  seed: string;
  mapId?: number;
  areas?: MapAreaSnapshot[];
  countries: CountrySnapshot[];
}

export interface RoundCompletedEnginePayload {
  countries: CountrySnapshot[];
}

export interface CombatResolvedEnginePayload {
  areaId: number;
  x?: number;
  y?: number;
  attackerRuntimeId: string;
  defenderRuntimeId: string;
  attackerCountryId: string;
  defenderCountryId: string;
  attackerUnitType: string;
  defenderUnitType: string;
  attackerDamage: number;
  defenderDamage: number;
  attackerKillValue: number;
  defenderKillValue: number;
  attackerLossValue: number;
  defenderLossValue: number;
}

export interface TerritoryChangedEnginePayload {
  areaId: number;
  x?: number;
  y?: number;
  previousCountryId: string;
  currentCountryId: string;
}

export interface CountryDefeatedEnginePayload {
  countryId: string;
  factionId: string;
  defeatedByCountryId: string;
}

export interface HistoricalEventEnginePayload {
  eventId: string;
  branchId: string;
}

export interface UnitLifecycleEnginePayload {
  runtimeId: string;
  countryId: string;
  unitType: string;
  kind: "spawned" | "defeated" | "disbanded";
  purchaseCost: number;
  maintenanceCost: number;
}

export interface RunCompletedEnginePayload {
  result: "completed" | "maximumRoundsReached" | "canceled" | "loadFailed" | "engineFailed";
  finalRound: number;
  winningFactionIds: string[];
  winningCountryIds: string[];
}

interface SimulationEventBase {
  protocol: string;
  jobId: string;
  sequence: number;
  emittedAtMs: number;
}

export type SimulationEvent = SimulationEventBase & (
  | { type: "jobQueued"; runCount: number; concurrency: number }
  | {
      type: "pipelineProgress";
      stage: string;
      completed: number;
      total: number;
      message: string;
      buildFingerprint?: string;
      apkSha256?: string;
      cacheHit?: boolean;
    }
  | {
      type: "recoverySnapshot";
      completedRuns: number;
      failedRuns: number;
      canceledRuns: number;
    }
  | {
      type: "deviceState";
      workerIndex: number;
      targetId: string;
      name: string;
      state: string;
      message: string;
    }
  | {
      type: "runStarted";
      runId: string;
      runIndex: number;
      seed: string;
      workerIndex: number;
    }
  | { type: "engineEvent"; runIndex: number; event: EngineEventEnvelope }
  | {
      type: "runFinished";
      runId: string;
      runIndex: number;
      state: SimulationJobState;
      elapsedMs: number;
      errorCode?: string;
      message?: string;
    }
  | {
      type: "jobFinished";
      state: SimulationJobState;
      completedRuns: number;
      failedRuns: number;
      canceledRuns: number;
      resultDirectory: string;
    }
);

export type SimulationRunState = "queued" | "running" | SimulationJobState;

export interface SimulationRunMonitor {
  runId: string;
  runIndex: number;
  workerIndex?: number;
  seed?: string;
  state: SimulationRunState;
  round?: number;
  elapsedMs?: number;
  errorCode?: string;
  message?: string;
}

export interface SimulationPipelineState {
  stage: string;
  completed: number;
  total: number;
  message: string;
  buildFingerprint?: string;
  apkSha256?: string;
  cacheHit?: boolean;
}

export interface SimulationDeviceRuntimeState {
  workerIndex: number;
  targetId: string;
  name: string;
  state: string;
  message: string;
}
