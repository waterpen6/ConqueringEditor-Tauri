import { computed, inject, provide, ref, shallowRef, watch, type InjectionKey } from 'vue';
import { useWorkspaceStore } from '../stores/workspace';
import { useWorkspaceLeaveGuard } from './use-workspace-leave-guard';
import { mapTuningCategory, type MapPlacementPatch, type MapTuningTarget, type MapTuningCategory, type TunableKind } from '../rendering/map-object-tuning';
import { buildMapTuningGroups } from '../rendering/map-object-tuning-groups';

function createSession(moduleId: string) {
  const workspace = useWorkspaceStore();
  const patch = shallowRef<MapPlacementPatch>({});
  const active = ref(false), surface = ref('map'), syncTypes = ref(true), error = ref('');
  const keepRailPosition = ref(false);
  watch(keepRailPosition, enabled => { if (enabled && surface.value === 'rail') surface.value = 'map'; });
  const mapTargets = shallowRef<readonly MapTuningTarget[]>([]);
  const railTargets = shallowRef<readonly MapTuningTarget[]>([]);
  const catalogTargets = shallowRef<readonly MapTuningTarget[]>([]);
  const catalogReady = ref(false), catalogError = ref(''), catalogRetry = ref(0);
  const panelHost = shallowRef<HTMLElement | null>(null);
  const selectedKeys = ref(new Set<string>());
  const hiddenKinds = ref(new Set<MapTuningCategory>());
  const typeGroups = computed(() => buildMapTuningGroups(workspace.armyDefinitions, workspace.countryVisuals));
  const knownTargets = computed(() => [...catalogTargets.value, ...mapTargets.value, ...railTargets.value]);
  function typeGroup(typeKey: string) { return typeGroups.value.get(typeKey) ?? typeKey; }
  function matchingTypes(typeKey: string): Set<string> {
    const group = typeGroups.value.get(typeKey) ?? typeKey;
    return new Set([typeKey, ...[...typeGroups.value].filter(([, value]) => value === group).map(([key]) => key)]);
  }
  function isSelected(target: MapTuningTarget, keys = selectedKeys.value) {
    return keys.has(target.key) || (syncTypes.value && keys.has(target.typeKey));
  }
  function selectionFor(targets: readonly MapTuningTarget[], checked: boolean, initial = selectedKeys.value, expandTypes = true) {
    const next = new Set(initial);
    const types = new Set(targets.flatMap(target => expandTypes ? [...matchingTypes(target.typeKey)] : [target.typeKey]));
    const locals = new Set(targets.map(target => target.key));
    if (syncTypes.value) {
      for (const target of knownTargets.value) if (types.has(target.typeKey)) locals.add(target.key);
      for (const key of types) { if (checked) next.add(key); else next.delete(key); }
      for (const key of locals) next.delete(key);
    } else for (const key of locals) { if (checked) next.add(key); else next.delete(key); }
    return next;
  }
  function selectTargets(targets: readonly MapTuningTarget[], checked: boolean, expandTypes = true) {
    selectedKeys.value = selectionFor(targets, checked, selectedKeys.value, expandTypes);
  }
  function synchronizedTypes(target: MapTuningTarget) {
    return new Set([target.typeKey, ...[...matchingTypes(target.typeKey)].filter(key => selectedKeys.value.has(key))]);
  }
  watch(syncTypes, enabled => {
    const selected = knownTargets.value.filter(target => selectedKeys.value.has(target.key) || selectedKeys.value.has(target.typeKey));
    selectedKeys.value = enabled ? selectionFor(selected, true, selectedKeys.value, false) : new Set(selected.map(target => target.key));
  });
  function isVisible(kind: TunableKind) { return !active.value || !hiddenKinds.value.has(mapTuningCategory(kind)); }
  function clearCategorySelection(kind: MapTuningCategory) {
    selectedKeys.value = new Set([...selectedKeys.value].filter(key =>
      mapTuningCategory(key.split(':').at(-1)!.split('@')[0] as TunableKind) !== kind));
  }
  function setVisible(kind: MapTuningCategory, visible: boolean) {
    const next = new Set(hiddenKinds.value);
    if (visible) next.delete(kind); else next.add(kind);
    hiddenKinds.value = next;
    if (!visible) clearCategorySelection(kind);
  }
  const saving = ref(false);
  let revision = 0, count = 0;
  function preview(value: MapPlacementPatch) { revision++; patch.value = value; }
  async function persist() {
    const value = structuredClone(patch.value);
    if (!Object.keys(value).length) return true;
    const current = revision, session = workspace.projectSessionGeneration;
    saving.value = ++count > 0;
    try {
      const accepted = await workspace.updateMapObjectPlacements(value);
      if (session !== workspace.projectSessionGeneration || current !== revision) return accepted;
      if (accepted) { preview({}); error.value = ''; }
      else error.value = workspace.interfaceEditMessage?.message || '微调尚未保存，当前草稿已保留。';
      return accepted;
    } catch (cause) {
      if (session === workspace.projectSessionGeneration) error.value = cause instanceof Error ? cause.message : String(cause);
      return false;
    } finally { saving.value = --count > 0; }
  }
  useWorkspaceLeaveGuard({ id: `${moduleId}.object-tuning`, moduleId, label: '地图与右栏微调',
    description: '位置微调尚未保存。', isBlocking: () => Object.keys(patch.value).length > 0,
    save: persist, saveWhileEditing: true, isSaving: () => saving.value, canSave: () => !!workspace.summary,
    discard: () => { preview({}); error.value = ''; active.value = false; } });
  watch(() => workspace.displayHistoryEpoch, () => { preview({}); selectedKeys.value = new Set(); error.value = ''; });
  watch(() => workspace.projectSessionGeneration, () => {
    keepRailPosition.value = false;
    preview({}); active.value = false; mapTargets.value = []; railTargets.value = []; catalogTargets.value = [];
    catalogReady.value = false; catalogError.value = ''; selectedKeys.value = new Set(); hiddenKinds.value = new Set(); error.value = '';
  });
  return { patch, active, surface, syncTypes, keepRailPosition, error, mapTargets, railTargets, knownTargets, panelHost, selectedKeys, hiddenKinds,
    catalogTargets, catalogReady, catalogError, catalogRetry, typeGroup, synchronizedTypes,
    matchingTypes, isSelected, selectionFor, selectTargets, isVisible, setVisible, clearCategorySelection, preview, persist };
}
type TuningSession = ReturnType<typeof createSession>;
const key: InjectionKey<TuningSession> = Symbol('map-object-tuning');
export function provideMapObjectTuning(moduleId: string) { const session = createSession(moduleId); provide(key, session); return session; }
export function useMapObjectTuning() { return inject(key, null); }
