<script setup lang="ts">
import { ChevronsUp, Footprints, HeartPulse, Shield, Ship, Swords } from "@lucide/vue";
import { computed } from "vue";
import { useArmyDisplayNames } from "../../composables/use-army-display-names";
import { scenarioArmyBaseHex } from "../../rendering/scenario-visuals";
import { useArmyVisualDefinition } from "../../composables/use-army-visual-definition";
import type { ScenarioArmyDraft } from "../../types/contracts";
import ArmyTypeThumbnail from "../common/ArmyTypeThumbnail.vue";

const props = withDefaults(defineProps<{
  army: ScenarioArmyDraft;
  countryId: string;
  alliance: string;
  healthDisplay?: "bar" | "number";
}>(), { healthDisplay: "bar" });

const { displayArmyInstanceName } = useArmyDisplayNames();
const { definition } = useArmyVisualDefinition(() => props.countryId, () => props.army.unitType);
const baseColor = computed(() =>
  `#${scenarioArmyBaseHex({ alliance: props.alliance }).toString(16).padStart(6, "0")}`
);
const maxHp = computed(() => normalizedStat(
  props.army.maxHp ?? props.army.strength ?? definition.value?.strength,
  1
));
const hp = computed(() => {
  const value = normalizedStat(props.army.hp, maxHp.value);
  return maxHp.value > 0 ? Math.min(value, maxHp.value) : value;
});
const hpRatio = computed(() =>
  `${Math.max(0, Math.min(100, hp.value / Math.max(1, maxHp.value) * 100))}%`
);
const movement = computed(() => normalizedStat(
  props.army.movement ?? definition.value?.movement,
  0
));
const minAttack = computed(() => normalizedStat(
  props.army.minAttack ?? definition.value?.minAttack,
  0
));
const maxAttack = computed(() => Math.max(
  minAttack.value,
  normalizedStat(props.army.maxAttack ?? definition.value?.maxAttack, minAttack.value)
));
const summary = computed(() => [
  displayArmyInstanceName(props.army.unitType, props.army.displayName, props.countryId),
  `等级 ${props.army.level}`,
  `生命 ${hp.value}/${maxHp.value}`,
  `攻击 ${minAttack.value}-${maxAttack.value}`,
  `移动 ${movement.value}`
].join("，"));

function cardEnabled(bit: 0 | 1 | 2): boolean {
  return (props.army.cards & (1 << bit)) !== 0;
}

function normalizedStat(value: number | null | undefined, fallback: number): number {
  return Number.isFinite(value) ? Math.max(0, Math.round(value!)) : fallback;
}
</script>

<template>
  <span
    class="scenario-army-model-preview"
    :class="{
      'is-inactive': army.active === false,
      'has-positive-morale': Number(army.morale) > 0,
      'has-negative-morale': Number(army.morale) < 0,
      'has-numeric-health': healthDisplay === 'number'
    }"
    :style="{
      '--army-base-color': baseColor,
      '--army-hp-ratio': hpRatio,
      '--army-direction': army.direction ?? 1
    }"
    role="img"
    :aria-label="summary"
  >
    <span class="scenario-army-model-preview__base" aria-hidden="true" />
    <span class="scenario-army-model-preview__sprite" aria-hidden="true">
      <ArmyTypeThumbnail
        :country-id="countryId"
        :army-type="army.unitType"
        :interactive="false"
      />
    </span>

    <span v-if="army.level > 0" class="scenario-army-model-preview__rank" aria-hidden="true">
      <ChevronsUp :size="11" />{{ Math.min(4, army.level) }}
    </span>

    <span class="scenario-army-model-preview__tactics" aria-hidden="true">
      <span v-if="cardEnabled(0)" class="is-assault"><Swords :size="12" /></span>
      <span v-if="cardEnabled(1)" class="is-defend"><Shield :size="12" /></span>
      <span v-if="cardEnabled(2)" class="is-carrier"><Ship :size="12" /></span>
    </span>

    <span class="scenario-army-model-preview__movement" aria-hidden="true">
      <Footprints :size="11" />{{ movement }}
    </span>
    <span class="scenario-army-model-preview__attack" aria-hidden="true">
      <Swords :size="11" />{{ minAttack }}-{{ maxAttack }}
    </span>
    <span v-if="healthDisplay === 'number'" class="scenario-army-model-preview__hp-value" aria-hidden="true">
      <HeartPulse :size="11" />{{ hp }}/{{ maxHp }}
    </span>
    <span v-else class="scenario-army-model-preview__hp" aria-hidden="true">
      <span />
    </span>
  </span>
</template>

<style scoped>
.scenario-army-model-preview {
  position: relative;
  width: 100%;
  height: 100%;
  min-width: 0;
  min-height: 82px;
  display: block;
  overflow: hidden;
  border-radius: 5px;
  background: rgb(255 255 255 / 4%);
  isolation: isolate;
}

.scenario-army-model-preview__base {
  position: absolute;
  z-index: 0;
  right: 13%;
  bottom: 13px;
  left: 13%;
  height: 10px;
  border: 2px solid rgb(255 255 255 / 52%);
  border-radius: 50%;
  background: var(--army-base-color);
  box-shadow: 0 2px 5px rgb(0 0 0 / 58%);
}

.scenario-army-model-preview__sprite {
  position: absolute;
  z-index: 1;
  inset: 5px 17px 15px;
  display: grid;
  place-items: center;
  filter: drop-shadow(0 2px 2px rgb(0 0 0 / 55%));
}

.scenario-army-model-preview.has-numeric-health .scenario-army-model-preview__base {
  bottom: 24px;
}

.scenario-army-model-preview.has-numeric-health .scenario-army-model-preview__sprite {
  bottom: 26px;
}

.scenario-army-model-preview__sprite :deep(.managed-image-thumbnail),
.scenario-army-model-preview__sprite :deep(.managed-image-preview) {
  width: 100%;
  height: 100%;
  min-width: 0;
  min-height: 0;
  border: 0;
  border-radius: 0;
  background: transparent;
  box-shadow: none;
}

.scenario-army-model-preview__sprite :deep(img) {
  padding: 0;
  object-fit: contain;
  transform: scaleX(var(--army-direction));
}

.scenario-army-model-preview.is-inactive .scenario-army-model-preview__sprite {
  filter: grayscale(0.75) brightness(0.78) drop-shadow(0 2px 2px rgb(0 0 0 / 55%));
}

.scenario-army-model-preview.has-positive-morale .scenario-army-model-preview__sprite {
  filter: sepia(0.35) saturate(1.35) drop-shadow(0 2px 2px rgb(0 0 0 / 55%));
}

.scenario-army-model-preview.has-negative-morale .scenario-army-model-preview__sprite {
  filter: grayscale(0.5) sepia(0.18) hue-rotate(155deg) drop-shadow(0 2px 2px rgb(0 0 0 / 55%));
}

.scenario-army-model-preview__rank,
.scenario-army-model-preview__tactics > span,
.scenario-army-model-preview__movement,
.scenario-army-model-preview__attack {
  position: absolute;
  z-index: 3;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 1px solid rgb(255 255 255 / 34%);
  color: #fff;
  background: rgb(21 23 27 / 90%);
  box-shadow: 0 1px 3px rgb(0 0 0 / 48%);
}

.scenario-army-model-preview.has-numeric-health .scenario-army-model-preview__movement,
.scenario-army-model-preview.has-numeric-health .scenario-army-model-preview__attack {
  bottom: 25px;
}

.scenario-army-model-preview__rank {
  top: 5px;
  left: 5px;
  min-width: 27px;
  height: 21px;
  gap: 1px;
  padding: 0 3px;
  border-radius: 4px;
  color: #ffe39a;
  font-size: 0.62rem;
  font-weight: 800;
}

.scenario-army-model-preview__tactics {
  position: absolute;
  z-index: 3;
  top: 5px;
  right: 5px;
  display: grid;
  gap: 3px;
}

.scenario-army-model-preview__tactics > span {
  position: static;
  width: 20px;
  height: 20px;
  border-radius: 4px;
}

.scenario-army-model-preview__tactics .is-assault {
  color: #ffc1b7;
  background: rgb(132 42 38 / 92%);
}

.scenario-army-model-preview__tactics .is-defend {
  color: #c9e7ff;
  background: rgb(37 76 105 / 92%);
}

.scenario-army-model-preview__tactics .is-carrier {
  color: #d5edcf;
  background: rgb(47 91 62 / 92%);
}

.scenario-army-model-preview__movement,
.scenario-army-model-preview__attack {
  bottom: 6px;
  min-height: 18px;
  gap: 2px;
  padding: 0 4px;
  border-radius: 4px;
  font-size: 0.56rem;
  font-weight: 700;
  line-height: 1;
}

.scenario-army-model-preview__movement {
  left: 5px;
  color: #aee4ff;
}

.scenario-army-model-preview__attack {
  right: 5px;
  color: #ffd4ce;
}

.scenario-army-model-preview__hp {
  position: absolute;
  z-index: 2;
  top: 5px;
  right: 31px;
  left: 31px;
  height: 5px;
  overflow: hidden;
  border: 1px solid rgb(0 0 0 / 64%);
  border-radius: 3px;
  background: rgb(29 31 34 / 88%);
}

.scenario-army-model-preview__hp > span {
  width: var(--army-hp-ratio);
  height: 100%;
  display: block;
  background: #6fbd68;
}

.scenario-army-model-preview__hp-value {
  position: absolute;
  z-index: 3;
  right: 5px;
  bottom: 4px;
  left: 5px;
  min-width: 0;
  height: 18px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 2px;
  overflow: hidden;
  padding: 0 3px;
  border: 1px solid rgb(255 255 255 / 34%);
  border-radius: 4px;
  color: #d5f2d1;
  background: rgb(35 65 41 / 92%);
  box-shadow: 0 1px 3px rgb(0 0 0 / 48%);
  font-size: 0.56rem;
  font-variant-numeric: tabular-nums;
  font-weight: 700;
  line-height: 1;
  white-space: nowrap;
}
</style>
