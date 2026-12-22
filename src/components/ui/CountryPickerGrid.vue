<script setup lang="ts">
import { Check, Search, X } from "@lucide/vue";
import { computed, ref } from "vue";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";

interface CountryOption { id: string; label: string; }

const props = withDefaults(defineProps<{
  modelValue: string;
  options: readonly CountryOption[];
  disabled?: boolean;
  title?: string;
  allowEmpty?: boolean;
}>(), {
  disabled: false,
  title: "选择国家",
  allowEmpty: false
});

const emit = defineEmits<{ close: []; confirm: [value: string] }>();
const query = ref("");
const selected = ref(props.modelValue);
const visibleOptions = computed(() => {
  const value = query.value.trim().toLocaleLowerCase("zh-CN");
  return value
    ? props.options.filter((option) => `${option.label} ${option.id}`.toLocaleLowerCase("zh-CN").includes(value))
    : props.options;
});

function confirm(value: string): void {
  if (props.disabled) return;
  selected.value = value;
  emit("confirm", value);
}
</script>

<template>
  <Teleport to="body">
    <div class="country-picker-backdrop" @click.self="emit('close')">
      <section class="country-picker glass-modal" role="dialog" aria-modal="true" :aria-label="title">
        <header class="country-picker-header">
          <div><p class="eyebrow">国家</p><h2>{{ title }}</h2></div>
          <button class="icon-button" type="button" aria-label="关闭" @click="emit('close')"><X :size="19" aria-hidden="true" /></button>
        </header>
        <label class="country-picker-search"><Search :size="17" aria-hidden="true" /><span class="visually-hidden">搜索国家</span><input v-model="query" type="search" placeholder="搜索名称" /></label>
        <div class="country-picker-grid" role="listbox" :aria-label="title">
          <button v-if="allowEmpty" class="country-picker-option country-picker-option--empty" type="button" :disabled="disabled" :class="{ 'is-selected': selected === '' }" role="option" :aria-selected="selected === ''" @click="confirm('')">
            <span class="country-picker-empty-mark">−</span><span><strong>不指定</strong><small>使用默认设置</small></span><Check v-if="selected === ''" :size="17" aria-hidden="true" />
          </button>
          <button v-for="option in visibleOptions" :key="option.id" class="country-picker-option" type="button" :disabled="disabled" :class="{ 'is-selected': selected === option.id }" role="option" :aria-selected="selected === option.id" @click="confirm(option.id)">
            <CountryFlagThumbnail :country-id="option.id" :alt="`${option.label} 旗帜`" />
            <span><strong>{{ option.label }}</strong><small>{{ option.id === "others" ? "通用" : "国家" }}</small></span><Check v-if="selected === option.id" :size="17" aria-hidden="true" />
          </button>
        </div>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.country-picker-backdrop { position: fixed; inset: 0; z-index: 80; display: grid; place-items: center; padding: 24px; background: var(--overlay-backdrop); }
.country-picker { width: min(680px, 100%); max-height: min(760px, calc(100vh - 48px)); display: grid; grid-template-rows: auto auto minmax(0, 1fr) auto; gap: 14px; padding: 20px; overflow: hidden; }
.country-picker-header, .country-picker-footer { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
.country-picker-header h2 { margin: 0; font-size: 1.05rem; }
.country-picker-search { min-height: 42px; display: flex; align-items: center; gap: 8px; padding: 0 12px; border: 1px solid var(--border-subtle); border-radius: 7px; background: var(--surface-raised); }
.country-picker-search input { min-width: 0; flex: 1; border: 0; outline: 0; color: var(--text-primary); background: transparent; }
.country-picker-grid { min-height: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr)); gap: 8px; overflow: auto; padding: 2px; }
.country-picker-option { min-width: 0; min-height: 64px; display: grid; grid-template-columns: 42px minmax(0, 1fr) auto; align-items: center; gap: 9px; padding: 8px; border: 1px solid var(--border-subtle); border-radius: 7px; color: var(--text-primary); background: var(--surface-raised); text-align: left; cursor: pointer; }
.country-picker-option:hover, .country-picker-option.is-selected { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 10%, var(--surface-raised)); }
.country-picker-option :deep(.managed-image-thumbnail) { width: 42px; height: 30px; }
.country-picker-option > span:not(.managed-image-thumbnail) { min-width: 0; display: grid; gap: 2px; }
.country-picker-option strong, .country-picker-option small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.country-picker-option small { color: var(--text-muted); font-size: 0.68rem; }
.country-picker-option--empty { grid-template-columns: 42px minmax(0, 1fr) auto; }
.country-picker-empty-mark { width: 42px; height: 30px; display: grid; place-items: center; border: 1px dashed var(--border-subtle); border-radius: 5px; color: var(--text-muted); font-size: 1.25rem; }
.country-picker-footer { justify-content: flex-end; }
</style>
