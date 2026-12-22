<script setup lang="ts">
import { onScopeDispose, ref, watch } from "vue";
import { useMainHudStore } from "../../stores/main-hud";
import InterfaceScreenDesigner from "../main-hud/InterfaceScreenDesigner.vue";
import CountrySelectAssetsPanel from "./CountrySelectAssetsPanel.vue";

const props = withDefaults(defineProps<{
  newOnly?: boolean;
  scenarioImportId?: string;
  conquestIndex?: number;
}>(), {
  newOnly: false
});
const activeScreen = ref<"countrySelect" | "countrySelectNew">(
  props.newOnly ? "countrySelectNew" : "countrySelect"
);
const mainHud = useMainHudStore();
const designer = ref<InstanceType<typeof InterfaceScreenDesigner> | null>(null);
defineExpose({ save: () => designer.value?.save() ?? Promise.resolve(true) });
const selectedCountryId = ref("");
const detachHost = mainHud.attachHost();
onScopeDispose(detachHost);
watch(() => props.newOnly, (value) => {
  if (value) activeScreen.value = "countrySelectNew";
});
</script>

<template>
  <div class="country-select-interface-panel">
    <nav v-if="!props.newOnly" class="country-select-interface-tabs" role="tablist" aria-label="选国页面样式">
      <button
        type="button"
        role="tab"
        :aria-selected="activeScreen === 'countrySelect'"
        :class="{ 'is-active': activeScreen === 'countrySelect' }"
        @click="activeScreen = 'countrySelect'"
      >原版选国页</button>
      <button
        type="button"
        role="tab"
        :aria-selected="activeScreen === 'countrySelectNew'"
        :class="{ 'is-active': activeScreen === 'countrySelectNew' }"
        @click="activeScreen = 'countrySelectNew'"
      >欧三页面</button>
    </nav>
    <div class="country-select-interface-content">
      <InterfaceScreenDesigner ref="designer" :screen-id="activeScreen" :scenario-import-id="scenarioImportId" :conquest-index="conquestIndex" :selected-country-id="selectedCountryId" />
      <CountrySelectAssetsPanel :show-new-page-settings="activeScreen === 'countrySelectNew'" :scenario-import-id="scenarioImportId" :conquest-index="conquestIndex" @select-country="selectedCountryId = $event" />
    </div>
  </div>
</template>

<style scoped>
.country-select-interface-panel {
  width: 100%;
  height: 100%;
  min-width: 0;
  min-height: 0;
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  overflow: hidden;
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
  background: var(--surface-solid);
}

.country-select-interface-tabs {
  display: flex;
  align-items: center;
  gap: 4px;
  min-height: 42px;
  padding: 5px 8px;
  border-bottom: 1px solid var(--border-subtle);
  background: var(--surface-raised);
}

.country-select-interface-tabs button {
  min-height: 30px;
  padding: 0 12px;
  border: 1px solid transparent;
  border-radius: 5px;
  color: var(--text-secondary);
  background: transparent;
  cursor: pointer;
}

.country-select-interface-tabs button.is-active {
  border-color: var(--border-strong);
  color: var(--text-primary);
  background: var(--surface-solid);
}

.country-select-interface-content {
  min-width: 0;
  min-height: 0;
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(276px, 316px);
  overflow: hidden;
}

@container interface-editor (max-width: 1000px) {
  .country-select-interface-panel {
    grid-template-rows: auto minmax(0, 1fr);
  }

  .country-select-interface-content {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(380px, 1fr) minmax(250px, 0.55fr);
  }

  .country-select-interface-content :deep(.country-select-assets-panel) {
    border-top: 1px solid var(--border-subtle);
    border-left: 0;
  }
}

@container interface-editor (max-width: 620px) {
  .country-select-interface-panel {
    height: auto;
    min-height: 100%;
    grid-template-rows: auto minmax(620px, auto);
    overflow: auto;
  }

  .country-select-interface-content {
    grid-template-rows: minmax(620px, auto) auto;
  }
}
</style>
