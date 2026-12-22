<script setup lang="ts">
import { Check, Search, X } from "@lucide/vue";
import { computed, ref } from "vue";
import GeneralPortraitThumbnail from "../common/GeneralPortraitThumbnail.vue";

export interface CommanderPickerOption {
  readonly name: string;
  readonly label: string;
  readonly detail?: string;
}

const props = withDefaults(defineProps<{
  modelValue: string;
  options: readonly CommanderPickerOption[];
  disabled?: boolean;
}>(), { disabled: false });

const emit = defineEmits<{
  close: [];
  confirm: [value: string];
}>();

const search = ref("");
const visibleOptions = computed(() => {
  const query = search.value.trim().toLocaleLowerCase("zh-CN");
  if (!query) return props.options;
  return props.options.filter((option) =>
    [option.label, option.detail, option.name].some((value) =>
      value?.toLocaleLowerCase("zh-CN").includes(query)
    )
  );
});

function choose(value: string): void {
  if (props.disabled) return;
  emit("confirm", value);
}
</script>

<template>
  <Teleport to="body">
    <div class="commander-picker-backdrop" @click.self="emit('close')">
      <section class="commander-picker glass-modal" role="dialog" aria-modal="true" aria-labelledby="commander-picker-title">
        <header>
          <div><p class="eyebrow">指挥官</p><h2 id="commander-picker-title">选择指挥官</h2></div>
          <button class="icon-button" type="button" aria-label="关闭" title="关闭" @click="emit('close')"><X :size="19" /></button>
        </header>
        <label class="commander-picker-search">
          <Search :size="17" aria-hidden="true" />
          <span class="visually-hidden">搜索指挥官</span>
          <input v-model="search" type="search" placeholder="搜索名字" autofocus />
        </label>
        <div class="commander-picker-grid" role="listbox" aria-label="指挥官列表">
          <button type="button" role="option" :aria-selected="!modelValue" :class="{ 'is-selected': !modelValue }" @click="choose('')">
            <span class="commander-picker-empty">无</span>
            <span><strong>不指定</strong><small>保持空缺</small></span>
            <Check v-if="!modelValue" :size="17" aria-hidden="true" />
          </button>
          <button
            v-for="option in visibleOptions"
            :key="option.name"
            type="button"
            role="option"
            :aria-selected="modelValue === option.name"
            :class="{ 'is-selected': modelValue === option.name }"
            @click="choose(option.name)"
          >
            <GeneralPortraitThumbnail :name="option.name" />
            <span><strong>{{ option.label }}</strong><small>{{ option.detail || "指挥官" }}</small></span>
            <Check v-if="modelValue === option.name" :size="17" aria-hidden="true" />
          </button>
        </div>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.commander-picker-backdrop {
  position: fixed;
  z-index: 90;
  inset: 0;
  display: grid;
  place-items: center;
  padding: 24px;
  background: color-mix(in srgb, var(--surface-page) 58%, transparent);
}

.commander-picker {
  width: min(760px, 100%);
  max-height: min(720px, calc(100vh - 48px));
  display: grid;
  grid-template-rows: auto auto minmax(0, 1fr);
  gap: 14px;
  padding: 18px;
  border-radius: 8px;
}

.commander-picker > header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
}

.commander-picker-search {
  min-height: 44px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 12px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-control);
  background: var(--surface-raised);
}

.commander-picker-search input {
  min-width: 0;
  flex: 1;
  border: 0;
  outline: 0;
  background: transparent;
}

.commander-picker-grid {
  min-height: 0;
  overflow: auto;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
  align-content: start;
  gap: 8px;
}

.commander-picker-grid > button {
  min-width: 0;
  min-height: 68px;
  display: grid;
  grid-template-columns: 48px minmax(0, 1fr) auto;
  align-items: center;
  gap: 10px;
  padding: 8px;
  border: 1px solid var(--border-subtle);
  border-radius: 7px;
  background: var(--surface-raised);
  color: var(--text-primary);
  text-align: left;
}

.commander-picker-grid > button:hover,
.commander-picker-grid > button.is-selected {
  border-color: var(--accent);
  background: var(--accent-soft);
}

.commander-picker-grid .managed-image-thumbnail,
.commander-picker-empty {
  width: 48px;
  height: 52px;
  border-radius: 5px;
}

.commander-picker-empty {
  display: grid;
  place-items: center;
  background: var(--surface-hover);
  color: var(--text-muted);
}

.commander-picker-grid > button > span:nth-child(2) {
  min-width: 0;
  display: grid;
  gap: 3px;
}

.commander-picker-grid strong,
.commander-picker-grid small {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.commander-picker-grid small {
  color: var(--text-muted);
  font-size: 0.7rem;
}
</style>
