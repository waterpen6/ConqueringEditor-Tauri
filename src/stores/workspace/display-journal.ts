import { computed, shallowRef, watch } from "vue";
import type { ViewportArea } from "../../services/viewport-patch";
import type { WorkspaceCore } from "./core";
import type { WorkspaceWriteQueue } from "./write-queue";
import { mapDisplayKey, projectWorkspaceEdit, type AreaDisplayProperties, type MapDisplayProperties, type WorkspaceDisplayState } from "./display-projection";

type Entry = { id: number; kind?: string; args: readonly unknown[]; state: "pending" | "saved" | "failed";
  before: WorkspaceDisplayState; after: WorkspaceDisplayState };
type Layer = { entry: Entry; apply(state: WorkspaceDisplayState): WorkspaceDisplayState };
const HISTORY_LIMIT = 32;
const resourceImportIds = {
  armies: "project-country-definitions", cards: "project-country-definitions",
  commanders: "project-commander-definitions", profiles: "project-country-profiles",
  gameplayRules: "project-gameplay-rules", objectScale: "project-map-object-scale",
  mainHud: "project-main-hud", cardUi: "project-card-ui", mapDisplay: "project-map-display",
  mainMenuTitleAtlases: "project-main-menu-title-atlases", battlePresentation: "project-battle-presentation",
  conquestList: "project-conquest-list", appNames: "project-app-names", appBuildIdentity: "project-app-build-identity",
  medalRules: "project-medal-rules", stringTables: "project-string-tables", campaignCardAtlases: "project-campaign-card-atlases"
} as const;

function cachedProjection(kind: string | undefined, args: readonly unknown[]) {
  let input: WorkspaceDisplayState | undefined;
  let output: WorkspaceDisplayState;
  return (state: WorkspaceDisplayState): WorkspaceDisplayState => {
    
    
    if (input && (Object.keys(state) as (keyof WorkspaceDisplayState)[]).every(key => input![key] === state[key])) return output;
    input = state;
    output = projectWorkspaceEdit(state, kind, args);
    return output;
  };
}


export function createWorkspaceDisplayJournal(core: WorkspaceCore, writes: WorkspaceWriteQueue) {
  const version = shallowRef(0);
  const properties = shallowRef<MapDisplayProperties>({});
  const propertyRevisions = new Map<string, number>();
  const propertyGeometry = new Map<string, number>();
  const layers: Layer[] = [];
  const undoStack: Entry[] = [], redoStack: Entry[] = [];
  let sequence = 0;
  let activeWrites = 0;
  let unknownUndo = Boolean(core.summary.value?.canUndo);
  let unknownRedo = Boolean(core.summary.value?.canRedo);
  let applyingHistory = 0;

  function base(): WorkspaceDisplayState {
    const active = core.importedScenarioArtifact.value;
    const scenarios = active && !core.scenarioArtifactsById.value[active.importId]
      ? { ...core.scenarioArtifactsById.value, [active.importId]: active } : core.scenarioArtifactsById.value;
    const map = core.importedArtifact.value;
    const maps = map && !core.projectArtifactsById.value[map.importId]
      ? { ...core.projectArtifactsById.value, [map.importId]: map } : core.projectArtifactsById.value;
    const event = core.importedEventArtifact.value;
    const events = event && !core.eventArtifactsById.value[event.importId]
      ? { ...core.eventArtifactsById.value, [event.importId]: event } : core.eventArtifactsById.value;
    return { scenarios, maps, properties: properties.value, armies: core.armyDefinitions.value,
      cards: core.cardDefinitions.value, profiles: core.countryProfiles.value, objectScale: core.mapObjectScale.value,
      gameplayRules: core.gameplayRules.value,
      mainHud: core.mainHud.value, cardUi: core.cardUi.value, events, commanders: core.commanderDefinitions.value,
      mapDisplay: core.mapDisplay.value, mainMenuTitleAtlases: core.mainMenuTitleAtlases.value,
      battlePresentation: core.battlePresentation.value, conquestList: core.conquestList.value,
      appNames: core.appNames.value, appBuildIdentity: core.appBuildIdentity.value,
      medalRules: core.medalRules.value, stringTables: core.stringTables.value,
      campaignCardAtlases: core.campaignCardAtlases.value };
  }
  const display = computed(() => {
    void version.value;
    let state = base();
    for (const layer of layers) if (layer.entry.state !== "failed") state = layer.apply(state);
    return state;
  });
  const historyEpoch = shallowRef(0);
  const summary = computed(() => {
    void version.value;
    const value = core.summary.value;
    if (!value) return value;
    const dirtyImportIds = new Set(value.dirtyImportIds);
    if (layers.length) {
      const original = base(), projected = display.value;
      for (const kind of ["maps", "scenarios", "events"] as const) {
        for (const [id, artifact] of Object.entries(projected[kind])) {
          if (artifact !== original[kind][id]) dirtyImportIds.add(id);
        }
      }
      for (const [key, properties] of Object.entries(projected.properties)) {
        if (properties !== original.properties[key]) dirtyImportIds.add(key.split("\u0000")[0]!);
      }
      for (const key of Object.keys(resourceImportIds) as (keyof typeof resourceImportIds)[]) {
        if (projected[key] !== original[key]) dirtyImportIds.add(resourceImportIds[key]);
      }
    }
    return value && { ...value, dirty: value.dirty || writes.stagedCount.value > 0,
      dirtyImportIds: [...dirtyImportIds],
      canUndo: undoStack.length > 0 || unknownUndo,
      canRedo: redoStack.length > 0 || unknownRedo };
  });
  function removeLayer(layer: Layer): void {
    const index = layers.indexOf(layer);
    if (index >= 0) layers.splice(index, 1);
  }
  function removeEntry(entry: Entry): void {
    for (const stack of [undoStack, redoStack]) {
      const index = stack.indexOf(entry);
      if (index >= 0) stack.splice(index, 1);
    }
  }
  function restore(state: WorkspaceDisplayState, entry: Entry, direction: "undo" | "redo"): WorkspaceDisplayState {
    const next = { ...state };
    const target = direction === "undo" ? entry.before : entry.after;
    for (const key of Object.keys(target) as (keyof WorkspaceDisplayState)[]) {
      if (entry.before[key] !== entry.after[key]) Object.assign(next, { [key]: target[key] });
    }
    return next;
  }
  function reset(): void {
    layers.length = undoStack.length = redoStack.length = 0;
    applyingHistory = 0;
    unknownUndo = Boolean(core.summary.value?.canUndo);
    unknownRedo = Boolean(core.summary.value?.canRedo);
    version.value += 1;
  }
  watch(core.projectSessionGeneration, () => {
    reset(); properties.value = {}; propertyRevisions.clear(); propertyGeometry.clear(); historyEpoch.value += 1;
  }, { flush: "sync" });
  watch(() => core.summary.value?.revision, () => {
    if (!activeWrites && !writes.pendingCount.value && !writes.stagedCount.value) reset();
  }, { flush: "sync" });

  writes.observe((kind, args, options) => {
    if (options.priority === "idle" || options.history === "none") return;
    core.deployPlan.value = null;
    const session = core.projectSessionGeneration.value;
    const direction = kind === "undo" || kind === "redo" ? kind : null;
    const source = direction === "undo" ? undoStack : redoStack;
    const destination = direction === "undo" ? redoStack : undoStack;
    const entry: Entry = direction ? source.pop() ?? { id: ++sequence, args: [], state: "pending", before: base(), after: base() }
      : { id: ++sequence, kind, args, state: "pending", before: display.value, after: display.value };
    const knownHistory = Boolean(direction && entry.kind);
    if (direction) {
      if (knownHistory) destination.push(entry);
      applyingHistory += 1;
      historyEpoch.value += 1;
    } else if (kind) {
      entry.after = projectWorkspaceEdit(entry.before, kind, args);
      undoStack.push(entry); redoStack.length = 0; unknownRedo = false;
    } else {
      
      
      unknownUndo ||= undoStack.length > 0;
      undoStack.length = redoStack.length = 0;
      unknownRedo = false;
    }
    const layer: Layer = { entry, apply: direction
      ? state => knownHistory ? restore(state, entry, direction) : state
      : cachedProjection(kind, args) };
    if (kind) layers.push(layer);
    version.value += 1;
    let beforeChange = core.lastAppliedChangeSet.value;
    let started = false;
    return {
      canStage: Boolean(direction) || entry.after !== entry.before,
      start() {
        if (core.projectSessionGeneration.value !== session || direction && entry.state === "failed") return false;
        started = true; activeWrites += 1;
        beforeChange = core.lastAppliedChangeSet.value;
        if (!direction) entry.before = base();
        return true;
      },
      retain() {
        if (started) activeWrites -= 1;
        started = false;
      },
      supersede() {
        removeLayer(layer);
        removeEntry(entry);
        version.value += 1;
      },
      setStagedActive(active) {
        removeLayer(layer);
        removeEntry(entry);
        if (active) layers.push(layer);
        if (direction) {
          (active ? destination : source).push(entry);
          applyingHistory += active ? 1 : -1;
        } else (active ? undoStack : redoStack).push(entry);
        historyEpoch.value += 1;
        version.value += 1;
      },
      finish(result, failed) {
        if (started) activeWrites -= 1;
        if (core.projectSessionGeneration.value !== session) return;
        const change = core.lastAppliedChangeSet.value;
        const changed = !failed && result !== false && change !== beforeChange && Boolean(change?.affectedEntities.length);
        if (!direction) {
          entry.state = changed ? "saved" : "failed";
          if (changed && kind) {
            const projected = layer.apply(entry.before);
            if (projected.properties !== entry.before.properties) {
              properties.value = projected.properties;
              for (const key of Object.keys(projected.properties)) {
                if (projected.properties[key] !== entry.before.properties[key]) propertyRevisions.set(key, change!.revision);
              }
            }
            entry.after = base();
          } else if (changed) {
            
            
            for (let i = undoStack.length - 1; i >= 0; i--) if (undoStack[i]!.id < entry.id) undoStack.splice(i, 1);
            unknownUndo = Boolean(core.summary.value?.canUndo); unknownRedo = Boolean(core.summary.value?.canRedo);
          } else removeEntry(entry);
        } else {
          applyingHistory -= 1;
          if (changed) {
            if (knownHistory && entry.before.properties !== entry.after.properties) {
              properties.value = direction === "undo" ? entry.before.properties : entry.after.properties;
              for (const key of Object.keys(properties.value)) propertyRevisions.set(key, change!.revision);
            }
            if (!knownHistory) { unknownUndo = Boolean(core.summary.value?.canUndo); unknownRedo = Boolean(core.summary.value?.canRedo); }
          } else if (knownHistory && entry.state !== "failed") {
            removeEntry(entry); source.push(entry);
          }
        }
        removeLayer(layer);
        
        while (undoStack.length > HISTORY_LIMIT && undoStack[0]!.state !== "pending") { undoStack.shift(); unknownUndo = true; }
        version.value += 1;
      }
    };
  });

  function captureAreas(importId: string, mapId: number, areas: ReadonlyMap<number, ViewportArea>, revision: number, geometryRevision: number): void {
    const key = mapDisplayKey(importId, mapId);
    if (revision < (propertyRevisions.get(key) ?? -1)) return;
    const sameGeometry = propertyGeometry.get(key) === geometryRevision;
    const known = sameGeometry ? properties.value[key] ?? {} : {};
    let values: Record<number, AreaDisplayProperties> | null = sameGeometry ? null : {};
    for (const area of areas.values()) {
      const next = { terrain: area.terrain, visualTerrain: area.visualTerrain, movementCost: area.movementCost ?? 1, unitCapacity: area.unitCapacity ?? 4,
        attackBonus: area.attackBonus ?? null, defenseBonus: area.defenseBonus ?? null,
        areaType: area.areaType, tax: area.tax, industry: area.industry };
      const previous = known[area.id];
      if (previous && previous.terrain === next.terrain && previous.visualTerrain === next.visualTerrain && previous.movementCost === next.movementCost
        && previous.unitCapacity === next.unitCapacity && previous.areaType === next.areaType
        && previous.attackBonus === next.attackBonus && previous.defenseBonus === next.defenseBonus
        && previous.tax === next.tax && previous.industry === next.industry) continue;
      values ??= { ...known };
      values[area.id] = next;
    }
    if (values) properties.value = { ...properties.value, [key]: values };
    propertyRevisions.set(key, revision);
    propertyGeometry.set(key, geometryRevision);
  }
  return { display, summary, historyEpoch, captureAreas,
    scenarios: computed(() => display.value.scenarios),
    historyPending: computed(() => { void version.value; return applyingHistory > 0; }),
    areaProperties: (importId: string, mapId: number) => display.value.properties[mapDisplayKey(importId, mapId)] ?? {} };
}
