import type { ArmyDefinitionIdentity, CanonicalArmyDefinitionPlacement, CardDefinitionIdentity, CanonicalCardDefinitionPlacement, CanonicalScenarioArea, CanonicalScenarioCountry, ImportPreview, MapEconomyBatchOperation, ScenarioAreaBatchOperation, ScenarioAreaObjectState, ScenarioTaxBatchOperation, ScenarioTaxBatchSelector } from "../../types/contracts";
import { buildArmyDefinitionIndex, cloneArmyDefinition, findArmyDefinition, mergeArmyDefinitionDraft, resolveIndexedArmyDefinition } from "../../features/armies/model";
import type { CanonicalScenarioArmy } from "../../types/contracts";
import type { ViewportArea } from "../../services/viewport-patch";
import type { WorkspaceCore } from "./core";
import { applyScenarioBuildingSelection } from '../../features/gameplay/scenario-buildings';
import { withCardResourceCosts } from '../../features/cards/resource-costs';
import { applyGameplayRuleEdits } from '../../features/gameplay/rule-edits';
import { projectResourceEdit, type ResourceDisplayState } from './display-resource-projection';

export type AreaDisplayProperties = Pick<ViewportArea, "terrain" | "movementCost" | "unitCapacity" | "attackBonus" | "defenseBonus" | "areaType" | "tax" | "industry">
  & Partial<Pick<ViewportArea, "visualTerrain" | "name" | "rgba" | "usesGlobalColor" | "anchors" | "bounds">>;
export type MapDisplayProperties = Readonly<Record<string, Readonly<Record<number, AreaDisplayProperties>>>>;
export interface WorkspaceDisplayState extends ResourceDisplayState {
  scenarios: Readonly<Record<string, ImportPreview>>;
  maps: Readonly<Record<string, ImportPreview>>;
  properties: MapDisplayProperties;
  armies: WorkspaceCore["armyDefinitions"]["value"];
  commanders: WorkspaceCore["commanderDefinitions"]["value"];
  cards: WorkspaceCore["cardDefinitions"]["value"];
  profiles: WorkspaceCore["countryProfiles"]["value"];
  gameplayRules: WorkspaceCore["gameplayRules"]["value"];
  objectScale: WorkspaceCore["mapObjectScale"]["value"];
  mainHud: WorkspaceCore["mainHud"]["value"];
  cardUi: WorkspaceCore["cardUi"]["value"];
  events: Readonly<Record<string, ImportPreview>>;
}

export function mapDisplayKey(importId: string, mapId: number): string { return `${importId}\u0000${mapId}`; }

function emptyArea(id: number): CanonicalScenarioArea {
  return { id, countryId: "", construction: { kind: "none", level: 0 }, installation: "none", armies: [] };
}

export function previewAreaObjects(area: CanonicalScenarioArea, state: ScenarioAreaObjectState, stableArmyIds = false): CanonicalScenarioArea {
  const existing = new Map(area.armies.map(army => [army.instanceId, army.sourceAttributes]));
  return { ...area, construction: state.construction, installation: state.installation,
    armies: state.armies.map((army, index) => {
      const sourceAttributes = { ...(army.instanceId ? existing.get(army.instanceId) ?? (army as CanonicalScenarioArmy).sourceAttributes ?? {} : {}) };
      if (army.commanderPortrait !== undefined) {
        if (army.commanderPortrait) sourceAttributes.commanderPortrait = army.commanderPortrait;
        else delete sourceAttributes.commanderPortrait;
      }
      if (army.absoluteHp !== undefined) {
        if (army.absoluteHp) sourceAttributes.editorHpMode = "absolute-v1";
        else delete sourceAttributes.editorHpMode;
      }
      return { ...army,
        instanceId: stableArmyIds ? army.instanceId ?? army.clientInstanceId ?? `area:${area.id}:army:${index}` : `area:${area.id}:army:${index}`,
        sourceAttributes
      };
    }) };
}

function updateScenario(state: WorkspaceDisplayState, importId: string, update: (artifact: ImportPreview) => ImportPreview): WorkspaceDisplayState {
  const current = state.scenarios[importId];
  if (!current?.scenario) return state;
  const next = update(current);
  return next === current ? state : { ...state, scenarios: { ...state.scenarios, [importId]: next } };
}

export function projectWorkspaceEdit(state: WorkspaceDisplayState, kind: string | undefined, args: readonly unknown[]): WorkspaceDisplayState {
  if (kind === "setArmyCombatRules" && state.armies) {
    return { ...state, armies: { ...state.armies, combatRules: args[0] as import('../../types/contracts').ArmyCombatRules } };
  }
  if (kind === "setArmyDefinitionSprite") {
    const [identity, spriteName, allowCreate] = args as [ArmyDefinitionIdentity, string, boolean];
    const existing = findArmyDefinition(state.armies, identity);
    const source = existing?.definition ?? (allowCreate
      ? resolveIndexedArmyDefinition(buildArmyDefinitionIndex(state.armies), [identity.countryId], identity.armyType) : null);
    if (!source) return state;
    const definition = cloneArmyDefinition(source);
    definition.attributes.sprite = spriteName;
    return projectWorkspaceEdit(state, "putArmyDefinition", [existing ? identity : null, { countryId: identity.countryId, definition }]);
  }
  if (kind === "reorderCardDefinitions" && state.cards) {
    const [countryId, identities] = args as [string, CardDefinitionIdentity[]];
    return { ...state, cards: { ...state.cards, groups: state.cards.groups.map(group => {
      if (group.countryId !== countryId) return group;
      const position = (definition: typeof group.definitions[number]) => identities.findIndex(identity => identity.id === definition.id
        && identity.name === definition.name && identity.relatedArmyId === definition.relatedArmyId);
      return { ...group, definitions: [...group.definitions].sort((left, right) => position(left) - position(right)) };
    }) } };
  }
  if (kind === "setMapWrapX" || kind === "setAreaEdgeBlocked") {
    const target = args[kind === "setMapWrapX" ? 1 : 3] as { importId: string; mapId: number };
    const artifact = target && state.maps[target.importId];
    if (!artifact) return state;
    return { ...state, maps: { ...state.maps, [target.importId]: { ...artifact, maps: artifact.maps.map(map => {
      if (map.mapId !== target.mapId) return map;
      if (kind === "setMapWrapX") return { ...map, wrapX: args[0] as boolean };
      const [from, to, blocked] = args as [number, number, boolean];
      const left = Math.min(from, to), right = Math.max(from, to);
      const blockedEdges = (map.blockedEdges ?? []).filter(edge => edge.left !== left || edge.right !== right);
      if (blocked) blockedEdges.push({ left, right });
      return { ...map, blockedEdges };
    }) } } };
  }
  if (kind === "replaceMapPresentation" || kind === "replaceMapAnnotations") {
    const [importId, mapId, value] = args as [string, number, unknown];
    const artifact = state.maps[importId];
    if (!artifact) return state;
    return { ...state, maps: { ...state.maps, [importId]: { ...artifact, maps: artifact.maps.map(map =>
      map.mapId !== mapId ? map : kind === "replaceMapPresentation"
        ? { ...map, presentation: value as import('../../types/contracts').CanonicalMapPresentation }
        : { ...map, annotations: value as import('../../types/contracts').CanonicalMapAnnotation[] }) } } };
  }
  if (kind === "replaceScenarioDialogues" || kind === "replaceScenarioDialoguesAndLocalizations") {
    const dialogues = args[0] as import('../../types/contracts').CanonicalBattleDialogue[];
    const importId = args[kind === "replaceScenarioDialogues" ? 1 : 2] as string;
    const next = updateScenario(state, importId, artifact => ({ ...artifact, scenario: { ...artifact.scenario!, dialogues } }));
    return kind === "replaceScenarioDialoguesAndLocalizations" ? projectResourceEdit(next, "patchStringTableValues", [args[1]]) : next;
  }
  if (kind === "setScenarioMaintenance") {
    const [maintenance, importId, inheritance] = args as [import('../../types/contracts').CanonicalScenarioMaintenanceRules, string, { money: boolean; industry: boolean } | undefined];
    return updateScenario(state, importId, artifact => ({ ...artifact, scenario: { ...artifact.scenario!,
      maintenance: { moneyEnabled: inheritance?.money ? false : maintenance.moneyEnabled,
        moneyRate: inheritance?.money ? 10 : maintenance.moneyRate,
        industryEnabled: inheritance?.industry ? false : maintenance.industryEnabled,
        industryRate: inheritance?.industry ? 10 : maintenance.industryRate },
      ruleInheritance: { ...artifact.scenario!.ruleInheritance,
        maintenanceMoney: inheritance?.money ?? false, maintenanceIndustry: inheritance?.industry ?? false } } }));
  }
  if (kind === "setScenarioWorldWrap") {
    const [enabled, importId, inherit = false] = args as [boolean, string, boolean | undefined];
    return updateScenario(state, importId, artifact => ({ ...artifact, scenario: { ...artifact.scenario!,
      worldWrap: inherit ? false : enabled, ruleInheritance: { ...artifact.scenario!.ruleInheritance, worldWrap: inherit } } }));
  }
  if (kind === "addScenarioCountry") {
    const [country, importId] = args as [CanonicalScenarioCountry, string];
    return updateScenario(state, importId, artifact => {
      const scenario = artifact.scenario!;
      if (scenario.countries.some(existing => existing.id === country.id)) return artifact;
      return { ...artifact, scenario: { ...scenario, countries: [...scenario.countries, country] } };
    });
  }
  if (kind === "removeScenarioCountry") {
    const [countryId, importId] = args as [string, string];
    const source = state.scenarios[importId]?.scenario;
    if (!source) return state;
    const owned = new Set(Object.values(source.areas).filter(area => area.countryId === countryId).map(area => area.id));
    const next = updateScenario(state, importId, artifact => ({ ...artifact, scenario: { ...artifact.scenario!,
      countries: artifact.scenario!.countries.filter(country => country.id !== countryId),
      areas: Object.fromEntries(Object.entries(artifact.scenario!.areas).map(([id, area]) => [id,
        owned.has(area.id) ? { ...area, ...emptyArea(area.id) } : area])),
      diplomacy: artifact.scenario!.diplomacy ? { ...artifact.scenario!.diplomacy,
        relations: artifact.scenario!.diplomacy.relations.filter(relation => relation.from !== countryId && relation.to !== countryId) } : undefined
    } }));
    return { ...next, gameplayRules: next.gameplayRules ? { ...next.gameplayRules,
      scenarios: next.gameplayRules.scenarios?.map(rules => rules.file !== source.fileName ? rules : {
        ...rules, stocks: rules.stocks?.filter(stock => stock.country !== countryId),
        yields: rules.yields?.filter(value => !owned.has(value.areaId)),
        buildings: rules.buildings?.filter(value => !owned.has(value.areaId)),
        llm: rules.llm ? { ...rules.llm, countries: rules.llm.countries?.filter(role => role.country !== countryId) } : rules.llm
      }) } : next.gameplayRules };
  }
  if (kind === "replaceGameplayRules") {
    const [project, , baseline] = args as [import('../../types/gameplay-rules').GameplayRules, unknown, import('../../types/gameplay-rules').GameplayRules | null | undefined];
    return { ...state, gameplayRules: baseline === undefined ? project : applyGameplayRuleEdits(state.gameplayRules, baseline, project) };
  }
  if (kind === 'setGameplayCardCosts') {
    const [country, cardId, costs] = args as [string, number, import('../../types/gameplay-rules').ResourceAmount[] | null];
    return { ...state, gameplayRules: withCardResourceCosts(state.gameplayRules, country, cardId, costs) };
  }
  if (kind === "replaceCommanderDefinition" && state.commanders) {
    const definition = args[0] as import("../../types/contracts").CanonicalCommanderDefinition;
    return { ...state, commanders: { ...state.commanders, commanders: state.commanders.commanders
      .map(current => current.name === definition.name ? definition : current) } };
  }
  if (kind === "replaceEventScenario") {
    const [index, value, importId] = args as [number | null, import("../../types/contracts").EventScenarioState | null, string];
    const artifact = state.events[importId];
    if (!artifact?.scenarioEvents) return state;
    const scenarios = [...artifact.scenarioEvents.scenarios];
    if (index === null && value) scenarios.push({ ...value, sourceIndex: scenarios.length, extensionsPresent: false });
    else if (index !== null && scenarios[index]) {
      if (value) scenarios[index] = { ...scenarios[index]!, ...value };
      else scenarios.splice(index, 1);
    }
    return { ...state, events: { ...state.events, [importId]: { ...artifact, scenarioEvents: { ...artifact.scenarioEvents,
      scenarios: scenarios.map((scenario, sourceIndex) => scenario.sourceIndex === sourceIndex ? scenario : { ...scenario, sourceIndex }) } } } };
  }
  if (kind === "appendEventScenarios") {
    const [values, importId] = args as [import('../../types/contracts').EventScenarioState[], string];
    for (const value of values) state = projectWorkspaceEdit(state, "replaceEventScenario", [null, value, importId]);
    return state;
  }
  if (kind === "replaceEventPopupLayout") {
    const [layout, importId] = args as [import('../../types/contracts').CanonicalEventPopupLayout, string];
    const artifact = state.events[importId];
    return artifact ? { ...state, events: { ...state.events, [importId]: { ...artifact, eventPopupLayout: layout } } } : state;
  }
  if (kind === "setEventTrigger") {
    const [scenarioIndex, eventIndex, rules, importId] = args as [number, number, import('../../types/contracts').CanonicalEventTriggerRules, string];
    const artifact = state.events[importId];
    const scenario = artifact?.scenarioEvents?.scenarios[scenarioIndex];
    const event = scenario?.events[eventIndex];
    if (!artifact?.scenarioEvents || !scenario || !event) return state;
    const attributes = { ...event.attributes }, triggerAttributes = { ...event.triggerAttributes };
    
    for (const [key, value] of Object.entries(rules)) {
      delete attributes[key];
      delete triggerAttributes[key];
      if (value !== null && value !== "") triggerAttributes[key] = Array.isArray(value) ? value.join(",") : String(value);
    }
    const events = scenario.events.map((value, index) => index === eventIndex ? { ...value, attributes, triggerAttributes } : value);
    return { ...state, events: { ...state.events, [importId]: { ...artifact, scenarioEvents: { ...artifact.scenarioEvents,
      scenarios: artifact.scenarioEvents.scenarios.map((value, index) => index === scenarioIndex ? { ...value, events } : value) } } } };
  }
  if (kind === "replaceCountryProfiles") return { ...state, profiles: args[0] as WorkspaceDisplayState["profiles"] };
  if (kind === "updateMapObjectPlacements" && state.objectScale) {
    const placements = { ...state.objectScale.placements };
    const patch = args[0] as Record<string, import('../../types/contracts').MapObjectTransform | null>;
    for (const [key, value] of Object.entries(patch)) {
      if (value) placements[key] = { ...value };
      else delete placements[key];
    }
    return { ...state, objectScale: { ...state.objectScale, initialized: true, placements } };
  }
  if (kind === "replaceMapObjectScale") {
    const [armyScalePercent, buildingScalePercent, constructionScalePercent, flagScalePercent, flagsOnlyWithArmies] = args as [number, number, number, number, boolean | undefined];
    return { ...state, objectScale: { ...state.objectScale, initialized: true,
      armyScalePercent, buildingScalePercent, constructionScalePercent, flagScalePercent,
      flagsOnlyWithArmies: flagsOnlyWithArmies ?? state.objectScale?.flagsOnlyWithArmies ?? false } };
  }
  if (kind === "replaceMainHudLayout" && state.mainHud) return { ...state, mainHud: { ...state.mainHud, layout: args[0] as NonNullable<WorkspaceDisplayState["mainHud"]>["layout"] } };
  if (kind === "replaceCardUiLayout" && state.cardUi) return { ...state, cardUi: { ...state.cardUi, layout: args[0] as NonNullable<WorkspaceDisplayState["cardUi"]>["layout"] } };
  if (kind === "putArmyDefinition" && state.armies) {
    const [original, placement, baseline] = args as [ArmyDefinitionIdentity | null, CanonicalArmyDefinitionPlacement, CanonicalArmyDefinitionPlacement | undefined];
    const existing = original && state.armies.groups.find(group => group.countryId === original.countryId)
      ?.definitions.find(definition => definition.armyType === original.armyType);
    const definition = existing && baseline ? mergeArmyDefinitionDraft(existing, baseline.definition, placement.definition) : placement.definition;
    const groups = state.armies.groups.map(group => group.countryId !== original?.countryId && group.countryId !== placement.countryId
      ? group : { ...group, definitions: group.definitions.filter(value =>
        !original || group.countryId !== original.countryId || value.armyType !== original.armyType) });
    const target = groups.find(group => group.countryId === placement.countryId);
    if (target) {
      const index = existing && original?.countryId === placement.countryId
        ? state.armies.groups.find(group => group.countryId === placement.countryId)!.definitions.indexOf(existing) : -1;
      target.definitions.splice(index < 0 ? target.definitions.length : index, 0, definition);
    } else groups.push({ countryId: placement.countryId, attributes: {}, extensionsPresent: false, definitions: [definition] });
    return { ...state, armies: { ...state.armies, groups } };
  }
  if (kind === "putCardDefinition" && state.cards) {
    const [original, placement] = args as [CardDefinitionIdentity | null, CanonicalCardDefinitionPlacement];
    const matches = (definition: typeof placement.definition) => Boolean(original && definition.id === original.id
      && definition.name === original.name && definition.relatedArmyId === original.relatedArmyId);
    const previous = original && state.cards.groups.find(group => group.countryId === original.countryId);
    const index = previous ? previous.definitions.findIndex(matches) : -1;
    const groups = state.cards.groups.map(group => group.countryId !== original?.countryId && group.countryId !== placement.countryId
      ? group : { ...group, definitions: group.definitions.filter(definition =>
        group.countryId !== original?.countryId || !matches(definition)) });
    const target = groups.find(group => group.countryId === placement.countryId);
    if (target) target.definitions.splice(index >= 0 && original?.countryId === placement.countryId ? index : target.definitions.length, 0, placement.definition);
    else groups.push({ countryId: placement.countryId, attributes: {}, extensionsPresent: false, definitions: [placement.definition] });
    return { ...state, cards: { ...state.cards, groups } };
  }
  if (kind === "putScenarioCountry" || kind === "setScenarioCountriesAlliance") {
    const [selection, value, importId] = args as [string | string[], CanonicalScenarioCountry | string, string];
    return updateScenario(state, importId, artifact => ({ ...artifact, scenario: { ...artifact.scenario!,
      countries: artifact.scenario!.countries.map(country => kind === "putScenarioCountry"
        ? country.id === selection ? { ...(value as CanonicalScenarioCountry) } : country
        : (selection as string[]).includes(country.id) ? { ...country, alliance: value as string } : country)
    } }));
  }
  if (kind === "replaceScenarioAreaObjects") {
    const [id, objects, importId] = args as [number, ScenarioAreaObjectState, string];
    let selection = objects.resourceBuilding;
    let file = '';
    const next = updateScenario(state, importId, artifact => {
      const scenario = artifact.scenario!;
      const area = scenario.areas[String(id)];
      if (!area) return artifact;
      file = scenario.fileName;
      if (!selection && (area.construction.kind !== objects.construction.kind || area.construction.level !== objects.construction.level)) selection = { building: '', level: 0 };
      return { ...artifact, scenario: { ...scenario, areas: { ...scenario.areas, [id]: previewAreaObjects(area, objects, scenario.stableArmyIds) } } };
    });
    return selection && file ? { ...next, gameplayRules: applyScenarioBuildingSelection(next.gameplayRules, file, id, selection) } : next;
  }
  if (kind === "setScenarioAreaCountry" || kind === "setScenarioAreaEnabled" || kind === "paintScenarioAreas") {
    const [selection, value, importId] = args as [number | readonly number[], string | boolean, string];
    const ids = typeof selection === "number" ? [selection] : selection;
    return updateScenario(state, importId, artifact => {
      const scenario = artifact.scenario!;
      const areas = { ...scenario.areas };
      const enabled = artifact.scenarioAreaEnableState;
      const enabledAreas = enabled?.enabledAreas.slice();
      for (const id of ids) {
        if (kind !== "setScenarioAreaEnabled" && value !== "__closed__") {
          const area = areas[id] ?? emptyArea(id);
          if (value === "__neutral__" && area.armies.length) continue;
          const countryId = value === "__neutral__" ? "" : String(value);
          areas[id] = { ...area, countryId };
        }
        if (enabledAreas && id >= 0 && id < enabledAreas.length && kind !== "setScenarioAreaCountry") {
          enabledAreas[id] = kind === "setScenarioAreaEnabled" ? Boolean(value) : value !== "__closed__";
        }
      }
      return { ...artifact, scenario: { ...scenario, areas },
        scenarioAreaEnableState: enabled && enabledAreas ? { ...enabled, enabledAreas,
          enabledAreaCount: enabledAreas.filter(Boolean).length } : enabled };
    });
  }
  if (kind === "applyScenarioAreaBatch") {
    const [operation, importId] = args as [ScenarioAreaBatchOperation, string];
    let file = '';
    const next = updateScenario(state, importId, artifact => {
      const scenario = artifact.scenario!;
      file = scenario.fileName;
      const areas = { ...scenario.areas };
      if (operation.type === "clearObjects") {
        for (const id of operation.areaIds) {
          const area = areas[id];
          if (!area) continue;
          areas[id] = { ...area,
            armies: operation.armies ? [] : area.armies,
            construction: operation.buildings || (operation.cities && area.construction.kind === "city")
              ? { kind: "none", level: 0 } : area.construction,
            installation: operation.installations ? "none" : area.installation };
        }
      } else if (operation.type === "setConstruction" || operation.type === "setInstallation") {
        for (const id of operation.areaIds) {
          if (artifact.scenarioAreaEnableState?.enabledAreas[id] !== true) continue;
          areas[id] = { ...(areas[id] ?? emptyArea(id)), ...(operation.type === "setConstruction"
            ? { construction: { ...operation.construction } } : { installation: operation.installation }) };
        }
      } else if (operation.type === "placeArmies") {
        for (const { areaId, army } of operation.placements) {
          const area = areas[areaId];
          if (area) areas[areaId] = previewAreaObjects(area, { ...area, armies: [...area.armies, army] }, scenario.stableArmyIds);
        }
      } else if (operation.type === "moveArmy" || operation.type === "moveArmies") {
        const source = areas[operation.sourceAreaId], target = areas[operation.targetAreaId];
        const moving = (id: string, index: number) => operation.type === "moveArmy"
          ? index === operation.sourceArmyIndex : operation.sourceArmyInstanceIds.includes(id);
        const armies = source?.armies.filter((army, index) => moving(army.instanceId, index));
        if (source && target && armies?.length && source.id !== target.id) {
          areas[source.id] = previewAreaObjects(source, { ...source, armies: source.armies.filter((army, index) => !moving(army.instanceId, index)) }, scenario.stableArmyIds);
          areas[target.id] = previewAreaObjects(target, { ...target, armies: [...target.armies, ...armies] }, scenario.stableArmyIds);
        }
      } else if (operation.type === "setEnabled") {
        const enabled = artifact.scenarioAreaEnableState;
        if (!enabled) return artifact;
        const targets = operation.areaIds === undefined ? null : new Set(operation.areaIds);
        const enabledAreas = enabled.enabledAreas.map((value, id) =>
          targets === null || targets.has(id) ? operation.enabled : value);
        return { ...artifact, scenarioAreaEnableState: { ...enabled,
          enabledAreas, enabledAreaCount: enabledAreas.filter(Boolean).length } };
      } else {
        for (const [key, area] of Object.entries(areas)) {
          if (operation.type === "clearArmies") areas[key] = { ...area, armies: [] };
          if (operation.type === "clearBuildings") areas[key] = { ...area, construction: { kind: "none", level: 0 } };
          if (operation.type === "clearInstallations") areas[key] = { ...area, installation: "none" };
          if (operation.type === "clearOwnership") areas[key] = { ...area, countryId: "" };
        }
      }
      return { ...artifact, scenario: { ...scenario, areas } };
    });
    const buildingTargets = operation.type === 'clearObjects' && operation.buildings ? new Set(operation.areaIds) : operation.type === 'setConstruction'
      ? new Set(operation.areaIds.filter(id => next.scenarios[importId]?.scenarioAreaEnableState?.enabledAreas[id] === true)) : null;
    return (operation.type === 'clearBuildings' || buildingTargets) && file && next.gameplayRules ? { ...next, gameplayRules: {
      ...next.gameplayRules, scenarios: next.gameplayRules.scenarios?.map(s => s.file === file
        ? { ...s, buildings: buildingTargets ? s.buildings?.filter(b => !buildingTargets.has(b.areaId)) : [] } : s)
    } } : next;
  }
  if (kind === "setScenarioTaxRules") {
    const [taxRules, importId] = args as [NonNullable<ImportPreview["scenario"]>["taxRules"], string];
    return updateScenario(state, importId, artifact => ({ ...artifact, scenario: { ...artifact.scenario!, taxRules } }));
  }
  if (kind === "replaceScenarioDiplomacy") {
    const [diplomacy, importId] = args as [NonNullable<ImportPreview["scenario"]>["diplomacy"], string];
    return updateScenario(state, importId, artifact => ({ ...artifact, scenario: { ...artifact.scenario!, diplomacy } }));
  }
  if (kind === "applyScenarioTaxBatch") {
    const [importId, , mapImportId, mapId, selector, operation] = args as [string, string, string, number, ScenarioTaxBatchSelector, ScenarioTaxBatchOperation];
    const shared = state.properties[mapDisplayKey(mapImportId, mapId)] ?? {};
    return updateScenario(state, importId, artifact => {
      const scenario = artifact.scenario!;
      const overrides = { ...scenario.taxRules.overrides };
      const ids = selector.type === "areaIds" ? selector.areaIds : Object.keys(shared).map(Number)
        .filter(id => selector.type !== "sharedAreaType" || shared[id]?.areaType === selector.areaType);
      for (const id of ids) {
        if (operation.type === "clearOverrides") { delete overrides[id]; continue; }
        const original = overrides[id];
        const next = { areaType: original?.areaType ?? null, tax: original?.tax ?? null,
          industry: original?.industry ?? null, sourceAttributes: original?.sourceAttributes ?? {} };
        if (operation.type === "replaceFromShared") {
          if (shared[id]) Object.assign(next, { areaType: shared[id]!.areaType, tax: shared[id]!.tax, industry: shared[id]!.industry });
        } else {
          if (operation.areaType.action !== "keep") next.areaType = operation.areaType.action === "inherit" ? null : operation.areaType.value;
          for (const field of ["tax", "industry"] as const) {
            const mutation = operation[field];
            if (mutation.action === "inherit") next[field] = null;
            if (mutation.action === "set") next[field] = mutation.value;
            if (mutation.action === "multiply") {
              const value = original?.[field] ?? shared[id]?.[field];
              if (value !== undefined) next[field] = roundIncome(value * mutation.percent / 100);
            }
          }
        }
        if (next.areaType === null && next.tax === null && next.industry === null && !Object.keys(next.sourceAttributes).length) delete overrides[id];
        else overrides[id] = next;
      }
      return { ...artifact, scenario: { ...scenario, taxRules: { mode: operation.type === "clearOverrides" ? scenario.taxRules.mode : "independent", overrides } } };
    });
  }
  if (kind === "updateSelectedArea") {
    const [patch, target] = args as [import("../../types/contracts").AreaPropertyPatch, { importId: string; mapId: number; areaId: number }];
    const artifact = target && state.maps[target.importId];
    if (!artifact) return state;
    const key = mapDisplayKey(target.importId, target.mapId);
    const known = state.properties[key];
    const current = known?.[target.areaId];
    if (current) {
      const { entryCost: _entryCost, color, ...values } = patch;
      const rgba = color && /^#[\da-f]{6}([\da-f]{2})?$/i.test(color)
        ? Number.parseInt(color.slice(1) + (color.length === 7 ? "ff" : ""), 16) : undefined;
      state = { ...state, properties: { ...state.properties, [key]: { ...known,
        [target.areaId]: { ...current, ...values, ...(rgba === undefined ? {} : { rgba }) } } } };
    }
    if (!patch.entryCost) return state;
    const entry = patch.entryCost;
    const maps = artifact.maps.map(map => {
      if (map.mapId !== target.mapId) return map;
      const rules = map.movementRules?.[target.areaId] ?? { movementCost: 1, entryCosts: {} };
      const entryCosts = { ...rules.entryCosts };
      if (entry.cost === null) delete entryCosts[entry.fromAreaId];
      else entryCosts[entry.fromAreaId] = entry.cost;
      return { ...map, movementRules: { ...map.movementRules, [target.areaId]: { ...rules, entryCosts } } };
    });
    return { ...state, maps: { ...state.maps, [target.importId]: { ...artifact, maps } } };
  }
  if (kind === "setAreaPassage" || kind === "setAreaLink") {
    const [importId, mapId, from, to, mode] = args as [string, number, number, number, string | null];
    const artifact = state.maps[importId];
    if (!artifact) return state;
    const maps = artifact.maps.map(map => {
      if (map.mapId !== mapId) return map;
      const left = Math.min(from, to), right = Math.max(from, to);
      const blockedEdges = (map.blockedEdges ?? []).filter(edge => edge.left !== left || edge.right !== right);
      const oneWayEdges = (map.oneWayEdges ?? []).filter(edge => !(edge.from === from && edge.to === to || edge.from === to && edge.to === from));
      if (mode === "blocked") blockedEdges.push({ left, right });
      if (mode === "outbound") oneWayEdges.push({ from, to });
      if (mode === "inbound") oneWayEdges.push({ from: to, to: from });
      let adjacency = map.adjacency;
      if (kind === "setAreaLink" && adjacency && from !== to && adjacency[from] && adjacency[to]) {
        adjacency = { ...adjacency };
        for (const [id, neighbor] of [[from, to], [to, from]] as const) {
          const row = adjacency[id]!.filter(value => value !== neighbor);
          if (mode !== null) row.push(neighbor);
          adjacency[id] = row.sort((a, b) => a - b);
        }
      }
      return { ...map, adjacency, blockedEdges, oneWayEdges };
    });
    return { ...state, maps: { ...state.maps, [importId]: { ...artifact, maps } } };
  }
  if (kind === "applyMapEconomyBatch") {
    const [scenarioImportId, , importId, mapId, selector, operation] = args as [string, string, string, number,
      import("../../types/contracts").ScenarioTaxBatchSelector, MapEconomyBatchOperation];
    const key = mapDisplayKey(importId, mapId);
    const known = state.properties[key] ?? {};
    const ids = selector.type === "areaIds" ? selector.areaIds : Object.keys(known).map(Number)
      .filter(id => selector.type !== "sharedAreaType" || known[id]?.areaType === selector.areaType);
    const values = { ...known };
    for (const id of ids) {
      const area = known[id];
      if (!area) continue;
      if (operation.type === "setTerrain" && area.terrain !== operation.terrain)
        values[id] = { ...area, visualTerrain: area.visualTerrain ?? area.terrain, terrain: operation.terrain };
      if (operation.type === "setVisualTerrain") values[id] = { ...area, visualTerrain: operation.terrain };
      if (operation.type === "setMovementCost") values[id] = { ...area, movementCost: operation.movementCost };
      if (operation.type === "setUnitCapacity") values[id] = { ...area, unitCapacity: operation.unitCapacity };
      if (operation.type === "setCombatBonus") values[id] = { ...area, [operation.stat === "attack" ? "attackBonus" : "defenseBonus"]: operation.value };
      if (operation.type === "copyScenarioEffective") {
        const rules = state.scenarios[scenarioImportId]?.scenario?.taxRules;
        const override = rules?.mode === "independent" ? rules.overrides[id] : undefined;
        if (override) values[id] = { ...area, areaType: override.areaType ?? area.areaType,
          tax: override.tax ?? area.tax, industry: override.industry ?? area.industry };
      }
      if (operation.type === "patch") {
        const number = (value: number, mutation: typeof operation.tax) => mutation.action === "keep" ? value
          : mutation.action === "set" ? mutation.value : roundIncome(value * mutation.percent / 100);
        values[id] = { ...area, areaType: operation.areaType.action === "set" ? operation.areaType.value : area.areaType,
          tax: number(area.tax, operation.tax), industry: number(area.industry, operation.industry) };
      }
    }
    return { ...state, properties: { ...state.properties, [key]: values } };
  }
  return projectResourceEdit(state, kind, args);
}

function roundIncome(value: number): number {
  return Math.max(-9999, Math.min(9999, Math.sign(value) * Math.round(Math.abs(value))));
}
