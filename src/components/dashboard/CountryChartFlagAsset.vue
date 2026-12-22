<script setup lang="ts">
import { computed, onBeforeUnmount, watch } from "vue";
import { useManagedImagePreview } from "../../composables/use-managed-image-preview";
import { useCountryFlagVisual } from "../../composables/use-country-flag-visual";
import { useWorkspaceStore } from "../../stores/workspace";
import type { CountryVisualImagePreviewPayload } from "../../types/contracts";

const props = defineProps<{
  countryId: string;
}>();

const emit = defineEmits<{
  resolved: [countryId: string, url: string | null];
}>();

const workspace = useWorkspaceStore();
const { target } = useCountryFlagVisual(() => props.countryId);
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
const { url } = useManagedImagePreview(request, () => workspace.summary?.revision);

watch(url, (value) => emit("resolved", props.countryId, value), { immediate: true });
onBeforeUnmount(() => emit("resolved", props.countryId, null));
</script>

<template>
  <span hidden aria-hidden="true" />
</template>
