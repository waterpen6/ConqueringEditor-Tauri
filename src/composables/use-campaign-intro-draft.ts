import { computed, effectScope, onScopeDispose, ref, shallowRef, watch } from 'vue';
import { useWorkspaceStore } from '../stores/workspace';
import { WORKSPACE_LEAVE_GUARD_API_VERSION, workspaceLeaveGuardRegistry } from '../workspace-leave-guards';
import { campaignBattleIntroCopy, campaignBattleIntroPatches } from '../features/campaign-victory-conditions/model';
import type { CanonicalBattlePresentation } from '../types/contracts';

const retained = new Map<string, ReturnType<typeof createDraft>>();
export function useCampaignIntroDraft(battle: () => CanonicalBattlePresentation) {
  const workspace = useWorkspaceStore();
  const current = shallowRef<ReturnType<typeof createDraft>>();
  watch(() => [workspace.projectSessionGeneration, battle().series, battle().level], () => {
    current.value?.release();
    const key = JSON.stringify([workspace.projectSessionGeneration, battle().series, battle().level]);
    let state = retained.get(key);
    if (!state) { state = createDraft(battle(), () => retained.delete(key)); retained.set(key, state); }
    state.retain(); current.value = state;
  }, { immediate: true });
  onScopeDispose(() => current.value?.release());
  return computed(() => current.value!.api);
}

function createDraft(initial: CanonicalBattlePresentation, remove: () => void) {
  const scope = effectScope(true);
  let hosts = 0;
  const result = scope.run(() => {
    const workspace = useWorkspaceStore(), session = workspace.projectSessionGeneration;
    const liveBattle = () => workspace.battlePresentation?.battles.find(b => b.series === initial.series && b.level === initial.level) ?? initial;
    function read() { const b = liveBattle(), copy = campaignBattleIntroCopy(workspace.stringTables, b); return { title: copy.title, intro: copy.intro, age: b.age ?? '' }; }
    const draft = ref(read()), baseline = ref(read()), error = ref(''), pending = ref(0);
    let serial = 0, resetEpoch = 0, discardSerial = -1;
    const dirty = () => pending.value > 0 || JSON.stringify(draft.value) !== JSON.stringify(baseline.value);
    function validation() {
      const v = draft.value, bytes = (s: string) => new TextEncoder().encode(s).length;
      if (!v.title.trim()) return '游戏显示标题不能为空，草稿已保留。';
      if (bytes(v.title) > 512 || bytes(v.intro) > 8192 || bytes(v.age) > 64) return '战役文案超出长度限制，草稿已保留。';
      if (/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/u.test(v.title + v.intro) || /[\u0000-\u001f\u007f]/u.test(v.age)) return '文案包含不可显示的控制字符，草稿已保留。';
      return '';
    }
    watch(() => [workspace.stringTables, workspace.battlePresentation], () => { if (!dirty()) draft.value = baseline.value = read(); });
    watch(() => workspace.projectSessionGeneration, () => { resetEpoch++; pending.value = 0; error.value = ''; draft.value = baseline.value = read(); releaseIfClean(); });
    async function save(): Promise<boolean> {
      if (session !== workspace.projectSessionGeneration) return false;
      if (!dirty()) return true;
      const issue = validation(); if (issue) { error.value = issue; return false; }
      const value = { ...draft.value }, previous = { ...baseline.value }, request = ++serial, epoch = resetEpoch;
      const battle = { ...liveBattle(), age: value.age.trim() || undefined };
      const patches = campaignBattleIntroPatches(workspace.stringTables, battle, value.title, value.intro);
      const writeCopy = value.title !== previous.title || value.intro !== previous.intro;
      const writeAge = value.age !== previous.age;
      pending.value++; baseline.value = { ...value }; error.value = '';
      
      const copy = writeCopy ? (!workspace.stringTablesEditSupported ? Promise.resolve(false) : patches.length ? workspace.patchStringTableValues(patches) : Promise.resolve(true)) : Promise.resolve(true);
      const age = writeAge ? workspace.replaceBattlePresentation(battle) : Promise.resolve(true);
      const [copyResult, ageResult] = await Promise.allSettled([copy, age]);
      if (session !== workspace.projectSessionGeneration) return false;
      pending.value--;
      if (epoch !== resetEpoch) {
        if (!pending.value && serial === discardSerial) draft.value = baseline.value = read();
        releaseIfClean(); return false;
      }
      const copyOk = copyResult.status === 'fulfilled' && copyResult.value, ageOk = ageResult.status === 'fulfilled' && ageResult.value;
      if (request === serial && (!copyOk || !ageOk)) error.value = '战役文案保存失败，草稿已保留。请重试。';
      if (!pending.value) {
        baseline.value = read();
        if (JSON.stringify(draft.value) !== JSON.stringify(baseline.value) && !error.value) error.value = '战役文案尚未保存，草稿已保留。请重试。';
      }
      releaseIfClean(); return Boolean(copyOk && ageOk) && !dirty();
    }
    function set(field: 'title' | 'intro' | 'age', value: string) { draft.value = { ...draft.value, [field]: value }; void save(); }
    function reset() { resetEpoch++; discardSerial = ++serial; draft.value = baseline.value = read(); error.value = ''; releaseIfClean(); }
    const registration = workspaceLeaveGuardRegistry.replace({ apiVersion: WORKSPACE_LEAVE_GUARD_API_VERSION,
      id: `campaign.intro-${crypto.randomUUID()}`, moduleId: 'campaign', label: `${initial.name} 战役文案`,
      description: '战役文案尚未保存。', isBlocking: dirty, canSave: () => !pending.value && !validation(), saveWhileEditing: true, isSaving: () => pending.value > 0, save, discard: reset }, 'module:campaign');
    function releaseIfClean() { if (!hosts && !dirty()) { registration.dispose(); remove(); scope.stop(); } }
    return { api: { draft, error, pending, set, save, reset }, releaseIfClean };
  })!;
  return { api: result.api, retain: () => { hosts++; }, release: () => { hosts--; result.releaseIfClean(); } };
}
