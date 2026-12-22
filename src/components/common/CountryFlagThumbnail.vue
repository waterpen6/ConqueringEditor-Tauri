<script setup lang="ts">
import { Globe2 } from "@lucide/vue";
import { computed } from "vue";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type { CountryVisualImagePreviewPayload } from "../../types/contracts";
import { useCountryFlagVisual } from "../../composables/use-country-flag-visual";
import ManagedImageThumbnail from "./ManagedImageThumbnail.vue";

const props = withDefaults(defineProps<{
  countryId: string;
  resourceName?: string;
  alt?: string;
  eager?: boolean;
  interactive?: boolean;
}>(), { eager: true, interactive: true });

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const { target } = useCountryFlagVisual(() => props.countryId, () => props.resourceName);
const request = computed<CountryVisualImagePreviewPayload | null>(() =>
  target.value
    ? {
        resourceId: "project-country-visuals",
        selector: {
          descriptorFile: target.value.atlas.descriptorFile,
          spriteName: target.value.sprite.name
        }
      }
    : null
);
const altText = computed(() => props.alt ?? locale.t(
  "countries.visual.flag.thumbnail-alt",
  { country: props.countryId },
  `${props.countryId} 的国家旗帜`
));
</script>

<template>
  <ManagedImageThumbnail
    class="managed-image-thumbnail--flag"
    :request="request"
    :revision="workspace.summary?.revision"
    :alt="altText"
    :loading-label="locale.t('countries.visual.flag.loading', {}, '正在读取旗帜')"
    :unavailable-label="locale.t('countries.visual.flag.unavailable', {}, '没有可预览的旗帜')"
    :error-label="locale.t('countries.visual.flag.failed', {}, '旗帜预览失败')"
    :eager="eager"
    :interactive="interactive"
  >
    <template v-if="countryId.trim().toLowerCase() === 'others'" #unavailable-icon>
      <Globe2 :size="17" aria-hidden="true" />
    </template>
  </ManagedImageThumbnail>
</template>
