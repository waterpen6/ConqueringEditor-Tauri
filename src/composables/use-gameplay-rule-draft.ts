import { effectScope, onScopeDispose, ref, watch } from 'vue';
import { useWorkspaceStore } from '../stores/workspace';
import { WORKSPACE_LEAVE_GUARD_API_VERSION, workspaceLeaveGuardRegistry } from '../workspace-leave-guards';
import { applyGameplayRuleEdits } from '../features/gameplay/rule-edits';
import { emptyGameplayRules, type GameplayIconUpload, type GameplayRules } from '../types/gameplay-rules';

const retained = new Map<string, ReturnType<typeof createDraft>>();

export function useGameplayRuleDraft(moduleId: string, label: string) {
  const key = JSON.stringify([moduleId, label]);
  let state = retained.get(key);
  if (!state) {
    state = createDraft(moduleId, label, () => retained.delete(key));
    retained.set(key, state);
  }
  state.retain();
  onScopeDispose(state.release);
  return state.api;
}

function createDraft(moduleId: string, label: string, remove: () => void) {
  const scope = effectScope(true);
  let hosts = 0;
  const state = scope.run(() => {
  const workspace = useWorkspaceStore();
  const clone = <T,>(value: T): T => JSON.parse(JSON.stringify(value));
  const draft = ref<GameplayRules>(clone(workspace.gameplayRules ?? emptyGameplayRules()));
  let baseline = clone(draft.value), settledBaseline = clone(draft.value), generation = 0, resetEpoch = 0;
  let failedWrites = false;
  const pending = ref(0), error = ref('');
  const uploads = new Map<string, { icon: GameplayIconUpload; serial: number; failed: boolean }>();
  const uploadError = () => [...uploads.values()].some(v => v.failed) ? '图标上传失败，选择重试会重新上传原文件，也可以重新选择图片。' : '';
  function reset() { generation++; resetEpoch++; failedWrites = false; uploads.clear(); draft.value = clone(workspace.gameplayRules ?? emptyGameplayRules()); baseline = clone(draft.value); settledBaseline = clone(baseline); error.value = ''; releaseIfClean(); }
  watch(() => workspace.projectSessionGeneration, () => { pending.value = 0; reset(); });
  watch(() => workspace.gameplayRules, value => {
    if (!pending.value) {
      try {
        draft.value = clone(applyGameplayRuleEdits(value, baseline, draft.value, true));
        baseline = clone(value ?? emptyGameplayRules());
        settledBaseline = clone(baseline);
      } catch (cause) { error.value = cause instanceof Error ? cause.message : String(cause); }
      releaseIfClean();
    }
  });
  const changed = () => JSON.stringify(draft.value) !== JSON.stringify(workspace.gameplayRules ?? emptyGameplayRules());
  function dirty() { return pending.value > 0 || uploads.size > 0 || Boolean(error.value) || changed(); }
  async function save(icon?: GameplayIconUpload) {
    if (!icon && !changed() && (!error.value || uploadError())) return !uploads.size;
    const serial = ++generation, session = workspace.projectSessionGeneration, epoch = resetEpoch;
    const before = clone(baseline), snapshot = clone(draft.value);
    try { applyGameplayRuleEdits(workspace.gameplayRules, before, snapshot, true); }
    catch (cause) { error.value = cause instanceof Error ? cause.message : String(cause); return false; }
    const uploadKey = icon ? JSON.stringify([icon.kind, icon.id, icon.level ?? null]) : '';
    if (icon) uploads.set(uploadKey, { icon: { ...icon }, serial, failed: false });
    baseline = clone(snapshot); pending.value++; error.value = uploadError();
    const ok = await workspace.replaceGameplayRules(snapshot, icon, before);
    if (session !== workspace.projectSessionGeneration) { releaseIfClean(); return false; }
    pending.value--;
    if (epoch !== resetEpoch) { releaseIfClean(); return ok; }
    failedWrites ||= !ok;
    if (icon && uploads.get(uploadKey)?.serial === serial) {
      if (ok) uploads.delete(uploadKey); else uploads.get(uploadKey)!.failed = true;
    }
    if (ok) for (const [key, request] of uploads) {
      const targets = request.icon.kind === 'resource' ? snapshot.resources : snapshot.buildings;
      if (request.serial <= serial && !targets?.some(target => target.id === request.icon.id
        && (request.icon.kind !== 'buildingLevel' || ('levels' in target && Array.isArray(target.levels) && (request.icon.level ?? 0) > 0 && (request.icon.level ?? 0) <= target.levels.length)))) uploads.delete(key);
    }
    
    
    if (ok) settledBaseline = clone(applyGameplayRuleEdits(settledBaseline, before, snapshot));
    if (!pending.value) {
      try {
        draft.value = clone(applyGameplayRuleEdits(workspace.gameplayRules, settledBaseline, draft.value, true));
        baseline = clone(workspace.gameplayRules ?? emptyGameplayRules());
        settledBaseline = clone(baseline);
        error.value = uploadError() || (failedWrites && changed() ? '保存未完成，修改已保留。请修正后重试，详细原因见工作区提示。' : '');
        failedWrites = false;
      } catch (cause) {
        baseline = clone(settledBaseline);
        error.value = cause instanceof Error ? cause.message : String(cause);
      }
    } else if (uploadError()) {
      error.value = uploadError();
    }
    releaseIfClean();
    return ok && !uploadError();
  }
  async function retry() {
    const failed = [...uploads.entries()].filter(([, value]) => value.failed);
    if (!failed.length) return save();
    for (const [key, request] of failed) {
      if (uploads.get(key) !== request) continue;
      await save(request.icon);
    }
    return !dirty();
  }
  const registration = workspaceLeaveGuardRegistry.replace({ apiVersion: WORKSPACE_LEAVE_GUARD_API_VERSION, id: `gameplay.draft-${crypto.randomUUID()}`, moduleId, label,
    description: `${label}还有未保存的修改。`, isBlocking: dirty, canSave: () => !pending.value && !error.value,
    saveWhileEditing: true, isSaving: () => pending.value > 0, save: retry, discard: reset }, `module:${moduleId}`);
  function releaseIfClean() {
    if (!hosts && !pending.value && !dirty()) { registration.dispose(); remove(); scope.stop(); }
  }
  return { api: { draft, error, pending, save, retry, reset, dirty }, releaseIfClean };
  })!;
  return { api: state.api, retain: () => { hosts++; }, release: () => { hosts--; state.releaseIfClean(); } };
}
