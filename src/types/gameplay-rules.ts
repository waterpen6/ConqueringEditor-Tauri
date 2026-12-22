export type ObjectiveTerrain = "land" | "sea" | "any";
export type ObjectiveMatch = "all" | "any";
export interface ResourceAmount { resource: string; amount: number }
export interface ResourceDefinition { id: string; name: string; icon: string }
export interface ResourceBuildingLevel { income: number; money: number; industry: number; costs?: ResourceAmount[]; icon?: string }
export interface ConstructionLevel { income?: number; money?: number; industry?: number; costs?: ResourceAmount[] }
export interface ConstructionRule { id: 'city' | 'industry'; levels: ConstructionLevel[] }
export interface ResourceBuildingDefinition { id: string; name: string; resource: string; cardId: number; terrain: ObjectiveTerrain; icon: string; levels: ResourceBuildingLevel[]; intro?: string; round?: number; tech?: number; maxTimes?: number; cardImage?: string }
export interface ResourceAreaYield { areaId: number; values?: ResourceAmount[] }
export interface ResourceMapRules { mapId: number; areas?: ResourceAreaYield[] }
export interface ResourceBuildingState { areaId: number; building: string; level: number }
export interface VictoryCondition {
  id: string;
  kind: "occupyAreas" | "eliminateEnemies" | "holdAreas" | "resources" | "defeatArmy";
  turnLimit: number;
  scope: "specified" | "allEnabled" | "initial";
  terrain: ObjectiveTerrain;
  areaIds?: number[];
  resourceMatch: ObjectiveMatch;
  resources?: ResourceAmount[];
  army: string;
  armyIds?: string[];
}
export interface VictoryConditionGroup {
  mode: ObjectiveMatch; turnLimit: number; conditions: VictoryCondition[];
  turnMode?: 'deadline' | 'minimum';
  displayText?: string;
}
export interface ScenarioGameplayRules {
  spectator?: boolean;
  file: string; mapId: number; enabledResources?: string[];
  stocks?: { country: string; values?: ResourceAmount[] }[];
  yields?: ResourceAreaYield[]; buildings?: ResourceBuildingState[];
  victory?: VictoryConditionGroup; greatVictory?: VictoryConditionGroup;
  llm?: ScenarioLlmRules;
}
export interface ScenarioLlmRules {
  enabled: boolean;
  alliesEnabled?: boolean;
  narrativeChars?: number;
  background?: string;
  persona?: string;
  countries?: { country: string; background?: string; persona?: string; portrait?: string; commanderName?: string }[];
}
export interface GameplayRules {
  version: 1;
  resources?: ResourceDefinition[]; buildings?: ResourceBuildingDefinition[];
  maps?: ResourceMapRules[]; scenarios?: ScenarioGameplayRules[];
  cardCosts?: { country: string; cardId: number; costs?: ResourceAmount[] }[];
  constructionRules?: ConstructionRule[];
  resourceDisplays?: ResourceDisplayLayout[];
  layout: { x: number; y: number; width: number; rowHeight: number; iconSize: number; columns: number };
}
export type ResourceDisplayId = 'stock' | 'income' | 'roundIncome' | 'cardStock' | 'cardCosts' | 'cardTitle' | 'cardBody';
export interface ResourceDisplayLayout {
  id: ResourceDisplayId; x: number; y: number; width: number; height: number;
  fontSize: number; iconSize: number; gap: number; columns: number;
  rowHeight?: number;
  numberAlign?: 'left' | 'right';
}
export interface GameplayIconUpload { kind: "resource" | "building" | "buildingCard" | "buildingLevel"; id: string; sourcePath: string; level?: number }
export const emptyGameplayRules = (): GameplayRules => ({ version: 1, resources: [], buildings: [], maps: [], scenarios: [], cardCosts: [], layout: { x: 16, y: 68, width: 540, rowHeight: 28, iconSize: 22, columns: 3 } });
export const newVictoryCondition = (): VictoryCondition => ({ id: `condition-${crypto.randomUUID()}`, kind: "eliminateEnemies", turnLimit: 0, scope: "specified", terrain: "land", areaIds: [], resourceMatch: "all", resources: [], army: "" });
export const victoryArmyIds = (condition: Pick<VictoryCondition, 'army' | 'armyIds'>): string[] => condition.armyIds?.length ? condition.armyIds : condition.army ? [condition.army] : [];
