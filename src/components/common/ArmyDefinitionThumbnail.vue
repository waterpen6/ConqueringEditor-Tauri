<script setup lang="ts">
import { computed } from "vue";
import { useArmyVisualDefinition } from "../../composables/use-army-visual-definition";
import { resolveArmyVisualTarget } from "../../features/country-visuals/model";
import { useWorkspaceStore } from "../../stores/workspace";
import type { CanonicalArmyDefinition, CountryVisualImagePreviewPayload } from "../../types/contracts";
import ManagedImageThumbnail from "./ManagedImageThumbnail.vue";

const props = withDefaults(defineProps<{
  countryId: string;
  definition: CanonicalArmyDefinition | null;
  armyType?: string;
  eager?: boolean;
  interactive?: boolean;
}>(), { eager: true, interactive: true });

const workspace = useWorkspaceStore();
const type = computed(() => props.definition?.armyType ?? props.armyType ?? '');
const { resourceKey } = useArmyVisualDefinition(() => props.countryId, type);
const atlas = computed(() => workspace.countryVisuals?.atlases.find(
  (candidate) => candidate.descriptorFile === "army_hd.xml"
) ?? null);
const target = computed(() => resolveArmyVisualTarget(
  atlas.value,
  type.value,
  resourceKey.value,
  props.definition?.attributes.sprite
));
const request = computed<CountryVisualImagePreviewPayload | null>(() => {
  const visual = target.value;
  if (!visual) return null;
  return {
    resourceId: "project-country-visuals",
    selector: {
      descriptorFile: "army_hd.xml",
      spriteName: visual.templateSpriteName ?? visual.spriteName
    }
  };
});
</script>

<template>
  <ManagedImageThumbnail
    class="managed-image-thumbnail--army"
    :request="request"
    :revision="workspace.summary?.revision"
    :alt="`${type} 兵模`"
    loading-label="正在读取兵模"
    unavailable-label="没有兵模"
    error-label="兵模预览失败"
    :eager="eager"
    :interactive="interactive"
  />
</template>
