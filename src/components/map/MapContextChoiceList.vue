<script setup lang="ts">
import { Check, Plus } from '@lucide/vue';
import type { MapContextActionChoice, ResolvedMapContextAction } from '../../map-context-actions';
import { scenarioArmyBaseHex } from '../../rendering/scenario-visuals';
import ArmyTypeThumbnail from '../common/ArmyTypeThumbnail.vue';
import CountryFlagThumbnail from '../common/CountryFlagThumbnail.vue';
defineProps<{ action: ResolvedMapContextAction }>();
const emit = defineEmits<{ choose: [choice: MapContextActionChoice] }>();
function role(choice: MapContextActionChoice) {
  return choice.selectionMode === 'checkbox' ? 'menuitemcheckbox'
    : choice.selectionMode === 'radio' || choice.selected !== undefined ? 'menuitemradio' : 'menuitem';
}
const color = (alliance?: string) => `#${scenarioArmyBaseHex({ alliance: alliance ?? 'n' }).toString(16).padStart(6, '0')}`;
</script>
<template>
  <button v-for="choice in action.choices" :key="choice.id" class="map-context-menu__action map-context-menu__choice"
    type="button" :role="role(choice)" data-tooltip-disabled="true"
    :aria-checked="role(choice) === 'menuitem' ? undefined : (choice.selected ?? false)"
    :disabled="action.disabled || choice.disabled" @click="emit('choose', choice)">
    <span class="map-context-menu__choice-leading">
      <span v-if="choice.visual?.kind === 'country'" class="map-context-menu__country-visual">
        <i :style="{ backgroundColor: color(choice.visual.alliance) }" aria-hidden="true" />
        <CountryFlagThumbnail :country-id="choice.visual.countryId" :alt="choice.label" :interactive="false" />
      </span>
      <ArmyTypeThumbnail v-else-if="choice.visual?.kind === 'army'" :country-id="choice.visual.countryId" :army-type="choice.visual.armyType" :interactive="false" />
      <span v-else-if="choice.visual?.kind === 'alliance'" class="map-context-menu__alliance-visual" :style="{ backgroundColor: color(choice.visual.alliance) }" aria-hidden="true"><Check v-if="choice.selected" :size="13" /></span>
      <span v-else-if="choice.visual?.kind === 'alliance-create'" class="map-context-menu__alliance-create-visual" aria-hidden="true"><Plus :size="16" /></span>
      <Check v-else-if="choice.selected" :size="18" aria-hidden="true" />
      <span v-else class="map-context-menu__choice-placeholder" aria-hidden="true" />
    </span>
    <span><strong>{{ choice.label }}</strong><small v-if="choice.disabled ? choice.disabledReason : choice.description">{{ choice.disabled ? choice.disabledReason : choice.description }}</small></span>
  </button>
</template>
