<script setup lang="ts">
import { computed, ref } from "vue";
import type { CanonicalCardDefinition } from "../../types/contracts";
import { CARD_DISABLED, CARD_DISABLED_COUNTRIES, cardDisabledCountries } from "../../features/cards/availability";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";

const props = defineProps<{
  definition: CanonicalCardDefinition;
  countryIds: readonly string[];
  countryLabels: Readonly<Record<string, string>>;
  disabled: boolean;
}>();
const emit = defineEmits<{ update: [definition: CanonicalCardDefinition] }>();
const query = ref("");
const globallyDisabled = computed(() => props.definition.attributes[CARD_DISABLED] === "1");
const selected = computed(() => new Set(cardDisabledCountries(props.definition)));
const countries = computed(() => [...new Set([...props.countryIds, ...selected.value])]
  .filter((id) => id !== "others")
  .filter((id) => `${props.countryLabels[id] ?? ""} ${id}`.toLocaleLowerCase().includes(query.value.trim().toLocaleLowerCase())));

function updateAttribute(name: string, value: string): void {
  if (props.disabled) return;
  const attributes = { ...props.definition.attributes };
  if (value) attributes[name] = value;
  else delete attributes[name];
  emit("update", { ...props.definition, attributes });
}

function toggleCountry(id: string): void {
  const next = new Set(selected.value);
  if (next.has(id)) next.delete(id);
  else next.add(id);
  updateAttribute(CARD_DISABLED_COUNTRIES, [...next].sort().join(","));
}
</script>

<template>
  <fieldset class="card-field-group card-availability" :disabled="disabled">
    <legend>卡片禁用</legend>
    <label class="card-country-option">
      <input type="checkbox" :checked="globallyDisabled" @change="updateAttribute(CARD_DISABLED, globallyDisabled ? '' : '1')" />
      <span><strong>全局禁用</strong><small>所有国家的玩家都看不到这张卡片</small></span>
    </label>
    <p class="card-availability-hint">禁用规则适用于同编号卡片的所有国家版本；取消禁用可恢复显示。</p>
    <p class="card-availability-hint">首次使用禁用功能，需要重新构建并安装游戏。</p>
    <details>
      <summary>单独禁用 · 已选择 {{ selected.size }} 个国家</summary>
      <p v-if="globallyDisabled" class="card-availability-hint">全局禁用优先生效；以下国家选择会保留。</p>
      <label class="card-country-search">
        <span>搜索国家</span>
        <input v-model="query" type="search" placeholder="国家名称或编号" />
      </label>
      <div class="card-country-options" role="group" aria-label="禁用国家（可多选）">
        <label v-for="id in countries" :key="id" class="card-country-option">
          <input type="checkbox" :checked="selected.has(id)" :disabled="globallyDisabled || id.includes(',')" @change="toggleCountry(id)" />
          <span><strong>{{ countryLabels[id] || id }}</strong><small>{{ id }}</small></span>
          <CountryFlagThumbnail :country-id="id" :alt="`${countryLabels[id] || id} 旗帜`" />
        </label>
      </div>
      <p v-if="!countries.length" class="card-availability-hint">没有匹配的国家</p>
      <button class="button button--quiet" type="button" :disabled="globallyDisabled || !selected.size" @click="updateAttribute(CARD_DISABLED_COUNTRIES, '')">清空国家选择</button>
    </details>
  </fieldset>
</template>
