import type { AreaTerrain, AreaType, CapabilityEntry, ScenarioResourceDescriptor } from "./core";

export type ScenarioMode = "conquest" | "battle";
export type ConstructionKind = "none" | "city" | "industry" | "airport";
export type InstallationKind = "none" | "fort" | "entrenchment" | "antiaircraft" | "radar";

export interface CanonicalConstruction {
  kind: ConstructionKind;
  level: number;
}

export interface CanonicalScenarioCountry {
  id: string;
  name: string;
  label: string;
  commander: string;
  ai: string;
  controlMode: string;
  defeated: string;
  taxFactor: string;
  money: string;
  industry: string;
  techLevel: string;
  alliance: string;
  red: string;
  green: string;
  blue: string;
  alpha: string;
}

export interface CanonicalScenarioArmy {
  instanceId: string;
  unitType: string;
  displayName: string | null;
  level: number;
  cards: number;
  strength: number | null;
  hp: number | null;
  maxHp: number | null;
  movement: number | null;
  minAttack: number | null;
  maxAttack: number | null;
  exp: number | null;
  active: boolean | null;
  direction: -1 | 1 | null;
  morale: number | null;
  moraleUpTurn: number | null;
  sourceAttributes: Record<string, string>;
}

export interface ScenarioArmyDraft {
  instanceId: string | null;
  clientInstanceId?: string | null;
  commanderPortrait?: string;
  absoluteHp?: boolean;
  unitType: string;
  displayName: string | null;
  level: number;
  cards: number;
  strength: number | null;
  hp: number | null;
  maxHp: number | null;
  movement: number | null;
  minAttack: number | null;
  maxAttack: number | null;
  exp: number | null;
  active: boolean | null;
  direction: -1 | 1 | null;
  morale: number | null;
  moraleUpTurn: number | null;
}

export interface CanonicalScenarioArea {
  id: number;
  countryId: string;
  construction: CanonicalConstruction;
  installation: InstallationKind;
  armies: CanonicalScenarioArmy[];
}

export interface CanonicalBattleDialogue {
  commander: string;
  text: string | null;
  index: number;
  atRound: number;
  left: boolean;
}

export type DiplomacyRelationState = "war" | "peace" | "alliance";
export type DiplomacyBetrayalPolicy = "war" | "none";

export interface CanonicalDiplomacyRelation {
  from: string;
  to: string;
  state: DiplomacyRelationState;
}

export interface CanonicalDiplomacyRules {
  enabled: boolean;
  allowAlliedAttack: boolean;
  betrayalPolicy: DiplomacyBetrayalPolicy;
  allowAlliedOccupation: boolean;
  alliedOccupationPolicy: DiplomacyBetrayalPolicy;
  relations: CanonicalDiplomacyRelation[];
}

export interface CanonicalScenarioMaintenanceRules {
  moneyEnabled: boolean;
  moneyRate: number;
  industryEnabled: boolean;
  industryRate: number;
}

export interface CanonicalScenarioRuleInheritance {
  worldWrap: boolean;
  maintenanceMoney: boolean;
  maintenanceIndustry: boolean;
}

export interface CanonicalScenarioGlobalRules {
  worldWrap: boolean;
  maintenanceMoneyEnabled: boolean;
  maintenanceMoneyRate: number;
  maintenanceIndustryEnabled: boolean;
  maintenanceIndustryRate: number;
}

export type ScenarioTaxMode = "shared" | "independent";

export interface CanonicalScenarioTaxOverride {
  areaType: AreaType | null;
  tax: number | null;
  industry: number | null;
  sourceAttributes: Record<string, string>;
}

export interface CanonicalScenarioTaxRules {
  mode: ScenarioTaxMode;
  overrides: Record<string, CanonicalScenarioTaxOverride>;
}

export type ScenarioTaxOverrideFilter = "all" | "overridden" | "inherited";

export interface ScenarioTaxTableQuery {
  scenarioImportId: string;
  scenarioId: string;
  mapImportId: string;
  mapId: number;
  offset: number;
  limit: number;
  search?: string;
  sharedAreaType?: AreaType;
  overrideFilter: ScenarioTaxOverrideFilter;
}

export interface ScenarioTaxTableRow {
  areaId: number;
  name: string;
  sharedAreaType: AreaType;
  sharedTax: number;
  sharedIndustry: number;
  scenarioOverride: CanonicalScenarioTaxOverride | null;
  effectiveAreaType: AreaType;
  effectiveTax: number;
  effectiveIndustry: number;
}

export interface ScenarioTaxTablePage {
  scenarioImportId: string;
  scenarioId: string;
  mapImportId: string;
  mapId: number;
  mapAreaSha256: string;
  areaCount: number;
  filteredCount: number;
  offset: number;
  limit: number;
  nextOffset: number | null;
  rows: ScenarioTaxTableRow[];
}

export type ScenarioTaxBatchSelector =
  | { type: "all" }
  | { type: "areaIds"; areaIds: number[] }
  | { type: "sharedAreaType"; areaType: AreaType };

export type ScenarioTaxAreaTypeMutation =
  | { action: "keep" }
  | { action: "inherit" }
  | { action: "set"; value: AreaType };

export type ScenarioTaxNumberMutation =
  | { action: "keep" }
  | { action: "inherit" }
  | { action: "set"; value: number }
  | { action: "multiply"; percent: number };

export type ScenarioTaxBatchOperation =
  | { type: "replaceFromShared" }
  | { type: "clearOverrides" }
  | {
      type: "patch";
      areaType: ScenarioTaxAreaTypeMutation;
      tax: ScenarioTaxNumberMutation;
      industry: ScenarioTaxNumberMutation;
    };

export type MapEconomyAreaTypeMutation =
  | { action: "keep" }
  | { action: "set"; value: AreaType };

export type MapEconomyNumberMutation =
  | { action: "keep" }
  | { action: "set"; value: number }
  | { action: "multiply"; percent: number };

export type MapEconomyBatchOperation =
  | { type: "copyScenarioEffective" }
  | { type: "setTerrain"; terrain: AreaTerrain }
  | { type: "setVisualTerrain"; terrain: AreaTerrain }
  | { type: "setMovementCost"; movementCost: number }
  | { type: "setUnitCapacity"; unitCapacity: number }
  | { type: "setCombatBonus"; stat: "attack" | "defense"; value: number | null }
  | {
      type: "patch";
      areaType: MapEconomyAreaTypeMutation;
      tax: MapEconomyNumberMutation;
      industry: MapEconomyNumberMutation;
    };

export interface CanonicalScenario {
  id: string;
  fileName: string;
  mode: ScenarioMode;
  mapId: number;
  areasEnable: string | null;
  worldWrap: boolean;
  stableArmyIds?: boolean;
  ruleInheritance: CanonicalScenarioRuleInheritance;
  maintenance: CanonicalScenarioMaintenanceRules;
  taxRules: CanonicalScenarioTaxRules;
  dialogues: CanonicalBattleDialogue[];
  diplomacy?: CanonicalDiplomacyRules;
  countries: CanonicalScenarioCountry[];
  areas: Record<string, CanonicalScenarioArea>;
}

export type ScenarioWorldWrapEligibilityReason =
  | "eligible"
  | "map-id-unsupported"
  | "missing-areas-enable-reference"
  | "unsafe-areas-enable-reference"
  | "areas-enable-name-too-long"
  | "areas-enable-file-missing"
  | "map-area-file-missing"
  | "area-count-mismatch"
  | "disabled-areas";

export interface ScenarioWorldWrapEligibility {
  eligible: boolean;
  reason: ScenarioWorldWrapEligibilityReason;
  mapId: number;
  areasEnable: string | null;
  areaCount: number | null;
  enabledAreaCount: number | null;
}

export interface ScenarioAreaEnableState {
  fileName: string;
  areaCount: number;
  enabledAreaCount: number;
  enabledAreas: boolean[];
}

export interface ScenarioAreaObjectState {
  construction: CanonicalConstruction;
  resourceBuilding?: { building: string; level: number };
  installation: InstallationKind;
  armies: ScenarioArmyDraft[];
}

export type ScenarioAreaBatchOperation =
  | { type: "moveArmies"; sourceAreaId: number; sourceArmyInstanceIds: string[]; targetAreaId: number }
  | { type: "clearObjects"; areaIds: number[]; armies: boolean; cities: boolean; buildings: boolean; installations: boolean }
  | { type: "setConstruction"; areaIds: number[]; construction: CanonicalConstruction }
  | { type: "setInstallation"; areaIds: number[]; installation: InstallationKind }
  | { type: "placeArmies"; placements: { areaId: number; army: ScenarioArmyDraft }[] }
  | {
      type: "moveArmy";
      sourceAreaId: number;
      sourceArmyIndex: number;
      targetAreaId: number;
    }
  | { type: "clearArmies" }
  | { type: "clearBuildings" }
  | { type: "clearInstallations" }
  | { type: "setEnabled"; enabled: boolean; areaIds?: number[] }
  | { type: "clearOwnership" };

export interface ScenarioAreaUpdate {
  importId: string;
  scenarioId: string;
  area: CanonicalScenarioArea;
}

export interface ScenarioAreaRemoval {
  importId: string;
  scenarioId: string;
  areaId: number;
}

export interface ScenarioCountryRosterUpdate {
  importId: string;
  scenarioId: string;
  countries: CanonicalScenarioCountry[];
}

export interface ScenarioDialogueUpdate {
  importId: string;
  scenarioId: string;
  dialogues: CanonicalBattleDialogue[];
}

export interface ScenarioDiplomacyUpdate {
  importId: string;
  scenarioId: string;
  diplomacy: CanonicalDiplomacyRules | null;
}

export interface ScenarioMaintenanceUpdate {
  importId: string;
  scenarioId: string;
  maintenance: CanonicalScenarioMaintenanceRules;
  ruleInheritance: CanonicalScenarioRuleInheritance;
}

export interface ScenarioTaxUpdate {
  importId: string;
  scenarioId: string;
  taxRules: CanonicalScenarioTaxRules;
}

export interface ScenarioWorldWrapUpdate {
  importId: string;
  scenarioId: string;
  enabled: boolean;
  ruleInheritance: CanonicalScenarioRuleInheritance;
  eligibility: ScenarioWorldWrapEligibility;
}

export type ScenarioLifecycleAction = "created" | "deleted" | "restored";

interface ScenarioLifecycleUpdateBase {
  importId: string;
  scenarioId: string;
  fileName: string;
  mode: ScenarioMode;
  mapId: number;
}

export type ScenarioLifecycleUpdate =
  | ScenarioLifecycleUpdateBase & {
      action: Exclude<ScenarioLifecycleAction, "deleted">;
      present: true;
      sourcePath: string;
      workingCopyPath: string;
      resource: ScenarioResourceDescriptor;
      capabilities: CapabilityEntry[];
      scenario: CanonicalScenario;
      worldWrapEligibility: ScenarioWorldWrapEligibility;
      areaEnableState?: ScenarioAreaEnableState;
    }
  | ScenarioLifecycleUpdateBase & {
      action: "deleted";
      present: false;
      sourcePath?: never;
      workingCopyPath?: never;
      resource?: never;
      capabilities?: never;
      scenario?: never;
      worldWrapEligibility?: never;
      areaEnableState?: never;
    };

export interface ScenarioAreaEnableUpdate {
  importId: string;
  scenarioId: string;
  areaId: number;
  enabled: boolean;
  enabledAreaCount: number;
  eligibility: ScenarioWorldWrapEligibility;
}

export interface ArmyDefinitionIdentity {
  countryId: string;
  armyType: string;
}

export interface CanonicalArmyMatchup {
  target: string;
  attackBonus: string;
  damageReduction: string;
  attributes: Record<string, string>;
}

export interface CanonicalArmyDefinition {
  armyType: string;
  strength: number;
  movement: number;
  minAttack: number;
  maxAttack: number;
  attributes: Record<string, string>;
  matchups: CanonicalArmyMatchup[];
  extensionsPresent: boolean;
}

export interface CanonicalArmyDefinitionPlacement {
  countryId: string;
  definition: CanonicalArmyDefinition;
}

export interface CanonicalArmyDefinitionGroup {
  countryId: string;
  attributes: Record<string, string>;
  definitions: CanonicalArmyDefinition[];
  extensionsPresent: boolean;
}

export interface CanonicalArmyDefinitionCatalog {
  removedCountryIds?: string[];
  fileName: "armydef.xml";
  groups: CanonicalArmyDefinitionGroup[];
  runtimeProfile?: string | null;
  combatRules?: ArmyCombatRules;
}

export interface ArmyCombatRules {
  landAttackNavyReceivedBonusPercent: number;
  navyAgainstLandBonusPercent: number;
}

export interface ArmyDefinitionUpdate {
  importId: string;
  catalog: CanonicalArmyDefinitionCatalog;
}

export interface CardDefinitionIdentity {
  countryId: string;
  id: string;
  relatedArmyId: string;
  name: string;
}

export interface CanonicalCardDefinition {
  id: string;
  name: string;
  title: string;
  cardType: string;
  price: string;
  industry: string;
  round: string;
  tech: string;
  relatedArmyId: string;
  maxTimes: string;
  intro: string;
  image: string;
  baseImage: string;
  introImage: string;
  attributes: Record<string, string>;
  extensionsPresent: boolean;
}

export interface CanonicalCardDefinitionPlacement {
  countryId: string;
  definition: CanonicalCardDefinition;
}

export interface CanonicalCardDefinitionGroup {
  countryId: string;
  attributes: Record<string, string>;
  definitions: CanonicalCardDefinition[];
  extensionsPresent: boolean;
}

export interface CanonicalCardDefinitionCatalog {
  fileName: "carddef.xml";
  groups: CanonicalCardDefinitionGroup[];
}

export interface CardDefinitionUpdate {
  importId: string;
  catalog: CanonicalCardDefinitionCatalog;
}
