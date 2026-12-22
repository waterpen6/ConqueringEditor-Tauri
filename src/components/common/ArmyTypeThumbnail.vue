<script setup lang="ts">
import { useArmyVisualDefinition } from "../../composables/use-army-visual-definition";
import ArmyDefinitionThumbnail from "./ArmyDefinitionThumbnail.vue";

const props = withDefaults(defineProps<{
  countryId: string;
  armyType: string;
  interactive?: boolean;
}>(), { interactive: true });

const { definition } = useArmyVisualDefinition(() => props.countryId, () => props.armyType);
</script>

<template>
  <ArmyDefinitionThumbnail
    :country-id="countryId"
    :definition="definition"
    :army-type="armyType"
    :interactive="interactive"
  />
</template>
