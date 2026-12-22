<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useScenarioRuleContext } from '../../scenario-rules';
import { useGameplayRuleDraft } from '../../composables/use-gameplay-rule-draft';
import { useWorkspaceStore } from '../../stores/workspace';
import { countryDisplayName, countryRuntimeResourceKey, standardCountryName } from '../../features/countries/model';
import type { ScenarioLlmRules } from '../../types/gameplay-rules';
import ToggleSwitch from '../ui/ToggleSwitch.vue';
import VisualResourceSelect from '../ui/VisualResourceSelect.vue';
import GeneralPortraitThumbnail from '../common/GeneralPortraitThumbnail.vue';
import CountryFlagThumbnail from '../common/CountryFlagThumbnail.vue';

const context = useScenarioRuleContext();
const workspace = useWorkspaceStore();
const disabled = computed(() => Boolean(workspace.busyAction));
const { draft, error, save, retry } = useGameplayRuleDraft(context.hostModuleId, '大模型剧本指挥');
const scenario = computed(() => context.scenario.value);
const rules = computed(() => draft.value.scenarios?.find(s => s.file === scenario.value.fileName)?.llm);
const selectedCountry = ref('');
const narrativeInput = ref('');
const narrativeError = ref('');
watch([() => scenario.value.fileName, () => rules.value?.narrativeChars], () => {
  narrativeInput.value = String(rules.value?.narrativeChars ?? '');
  narrativeError.value = '';
}, { immediate: true });
function setNarrativeChars(event: Event) {
  const input = event.target as HTMLInputElement;
  narrativeInput.value = input.value;
  const value = input.valueAsNumber;
  if (input.validity.badInput || (input.value !== '' && (!Number.isInteger(value) || value < 50 || value > 2000))) {
    narrativeError.value = '请输入 50–2000 的整数；清空可恢复默认约 250 字。';
    return;
  }
  narrativeError.value = '';
  edit(llm => { if (input.value === '' || value === 250) delete llm.narrativeChars; else llm.narrativeChars = value; });
}
watch(() => scenario.value.fileName, () => { selectedCountry.value = ''; });
const countries = computed(() => {
  const rows = scenario.value.countries.map(c => ({
    value: c.id,
    label: `${countryDisplayName(c, '未命名国家')}${c.ai === '0' ? '（玩家控制）' : ''}`,
    description: ''
  }));
  for (const role of rules.value?.countries ?? []) {
    if (!rows.some(c => c.value === role.country)) rows.push({ value: role.country, label: standardCountryName(role.country) || role.country, description: '保留的国家背景' });
  }
  return [{ value: '', label: '选择国家', description: '' }, ...rows];
});
function countryFlagKey(value: string): string {
  const country = scenario.value.countries.find(c => c.id === value);
  return country ? countryRuntimeResourceKey(country) : value;
}
const role = computed(() => rules.value?.countries?.find(c => c.country === selectedCountry.value));
const portraitOptions = computed(() => {
  const choices = [{ value: '', label: '沿用本国默认指挥官', description: '自动读取当前对局的统帅头像' },
    ...(workspace.generalPortraits?.portraits ?? []).map(p => ({ value: p.name,
      label: workspace.commanderDefinitions?.commanders.find(c => c.name === p.name)?.sourceAttributes?.displayName || p.name,
      description: p.resolvedFileName ? '已有指挥官头像' : '素材暂未找到' }))];
  if (role.value?.portrait && !choices.some(p => p.value === role.value!.portrait))
    choices.push({ value: role.value.portrait, label: role.value.portrait, description: '保留的头像引用，素材暂未找到' });
  return choices;
});
function setIdentity(field: 'portrait' | 'commanderName', value: string) {
  const country = selectedCountry.value;
  edit(llm => {
    const roles = llm.countries ??= []; let target = roles.find(c => c.country === country);
    if (!target) { target = { country }; roles.push(target); }
    target[field] = value;
  });
}
function edit(change: (llm: ScenarioLlmRules) => void) {
  const rows = draft.value.scenarios ??= [];
  let row = rows.find(s => s.file === scenario.value.fileName);
  if (!row) { row = { file: scenario.value.fileName, mapId: scenario.value.mapId }; rows.push(row); }
  change(row.llm ??= { enabled: false });
  void save();
}
function setText(field: 'background' | 'persona', event: Event, country = '') {
  const value = (event.target as HTMLTextAreaElement).value;
  edit(llm => {
    if (!country) { llm[field] = value; return; }
    const roles = llm.countries ??= [];
    let target = roles.find(c => c.country === country);
    if (!target) { target = { country }; roles.push(target); }
    target[field] = value;
  });
}
</script>

<template>
  <section class="llm-rule">
    <header>
      <div><h2>大模型指挥</h2><p>玩家在游戏设置中连接模型后，本剧本可由模型指挥非玩家国家。</p></div>
      <ToggleSwitch :model-value="rules?.enabled ?? false" label="本剧本允许大模型接管其它国家" :disabled="disabled" @update="edit(llm => { llm.enabled = $event; })" />
    </header>
    <p class="hint">背景和人物均可留空。国家人物优先于默认人物；指挥目标始终是赢得对局。普通模式下玩家国家不受接管；看海模式选择大模型后，所有国家均由模型指挥。连接中断时保留当前回合，恢复后继续。</p>
    <div class="llm-rule-control">
      <ToggleSwitch :model-value="rules?.alliesEnabled ?? true" label="玩家盟友使用大模型指挥" :disabled="disabled" @update="edit(llm => { if ($event) delete llm.alliesEnabled; else llm.alliesEnabled = false; })" />
      <p>关闭后，玩家的电脑盟友使用本地 AI，回合详情不显示这些国家。盟友按对局中的实际外交关系判断，玩家控制的国家始终由玩家操作。</p>
    </div>
    <label>每国每回合目标字数
      <input type="number" :value="narrativeInput" min="50" max="2000" step="1" placeholder="默认约 250 字" :disabled="disabled" :aria-invalid="Boolean(narrativeError)" aria-describedby="llm-narrative-hint llm-narrative-error" @input="setNarrativeChars" />
    </label>
    <p id="llm-narrative-hint" class="hint">设置 50–2000 字，清空恢复默认约 250 字。按局势分析、内心活动与指挥发言合计（含标点），实际长度可略有浮动。部署后新开对局生效，已有存档沿用其剧本设置与历史文字。</p>
    <p v-if="narrativeError" id="llm-narrative-error" class="error" role="alert">{{ narrativeError }}</p>
    <label>剧本背景<textarea :value="rules?.background ?? ''" maxlength="2048" rows="4" placeholder="例如：战争所处年代、局势和各方立场。" :disabled="disabled" @input="setText('background', $event)" /></label>
    <label>默认扮演人物<input :value="rules?.persona ?? ''" maxlength="256" placeholder="未单独指定人物的国家采用此设定，可留空。" :disabled="disabled" @input="setText('persona', $event)" /></label>
    <div class="llm-rule-field">
      <span>国家背景与人物</span>
      <VisualResourceSelect v-model="selectedCountry" :options="countries" ariaLabel="选择国家背景与人物" :disabled="disabled">
        <template #visual="{ option }">
          <CountryFlagThumbnail v-if="option?.value" :country-id="countryFlagKey(option.value)" :alt="option.label" :interactive="false" />
        </template>
      </VisualResourceSelect>
    </div>
    <template v-if="selectedCountry">
      <div class="llm-rule-field"><span>回合详情中的指挥官头像</span>
        <VisualResourceSelect :model-value="role?.portrait ?? ''" :options="portraitOptions" ariaLabel="选择该国指挥官头像" :disabled="disabled" @update:model-value="setIdentity('portrait', $event)">
          <template #visual="{ option }"><GeneralPortraitThumbnail v-if="option?.value" :name="option.value" /></template>
        </VisualResourceSelect>
      </div>
      <label>指挥官姓名<input :value="role?.commanderName ?? ''" maxlength="32" placeholder="留空自动读取姓名，只填写姓名，不填写性格。" :disabled="disabled" @input="setIdentity('commanderName', ($event.target as HTMLInputElement).value)" /></label>
      <label>该国背景<textarea :value="role?.background ?? ''" maxlength="1024" rows="3" :disabled="disabled" @input="setText('background', $event, selectedCountry)" /></label>
      <label>人物口吻与性格<textarea :value="role?.persona ?? ''" maxlength="256" rows="3" placeholder="描述这位将领的性格、说话习惯、立场与面对胜败时的反应；这段设定不会直接显示。" :disabled="disabled" @input="setText('persona', $event, selectedCountry)" /></label>
    </template>
    <p class="hint">将领以本人身份回顾战况、表达情绪并下达军令，性格设定不会直接显示。每国每回合请求一次，回合详情随存档保留，并在过回合及回合开始时自动展开。背景与按钮仍可在“界面素材 → 浮层”中替换。</p>
    <p v-if="error" class="error" role="alert">{{ error }} <button class="button button--quiet" type="button" @click="retry()">重试保存</button></p>
  </section>
</template>

<style scoped>
.llm-rule {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 14px;
  min-width: 0;
  padding: 8px;
}
.llm-rule > header { display: flex; align-items: center; justify-content: space-between; gap: 16px; min-width: 0; }
.llm-rule > header > div { min-width: 0; }
.llm-rule-control { display: grid; gap: 6px; min-width: 0; }
.llm-rule h2 { margin: 0 0 6px; font-size: 18px; }
.llm-rule p { margin: 0; color: var(--text-secondary); font-size: 12px; line-height: 1.6; overflow-wrap: anywhere; }
.llm-rule > label,
.llm-rule-field { display: grid; grid-template-columns: minmax(0, 1fr); gap: 7px; font-size: 13px; min-width: 0; }
.llm-rule > label > input,
.llm-rule > label > textarea {
  box-sizing: border-box;
  width: 100%;
  min-width: 0;
  max-width: 100%;
  padding: 9px 11px;
  border: 1px solid var(--border-subtle);
  border-radius: 6px;
  color: var(--text-primary);
  background: var(--surface-input, var(--surface-secondary));
  font: inherit;
}
.llm-rule > label > textarea { resize: vertical; }
.llm-rule > label > textarea:focus-visible { outline: 3px solid var(--focus-ring); outline-offset: 2px; }
.llm-rule .error { color: var(--danger); }
@media(max-width:640px){.llm-rule header{flex-direction:column;align-items:stretch}}
</style>
