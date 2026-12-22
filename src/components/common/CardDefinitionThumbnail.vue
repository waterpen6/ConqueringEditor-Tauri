<script setup lang="ts">
import { computed } from "vue";
import { cardVisualPreviewKey, resolveCardVisualPreview } from "../../features/cards/visual-preview";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type { CanonicalCardDefinition, CardDefinitionIdentity } from "../../types/contracts";
import ManagedImageThumbnail from "./ManagedImageThumbnail.vue";

const props = defineProps<{
  definition: CanonicalCardDefinition;
  identity: CardDefinitionIdentity;
}>();

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const atlas = computed(() => workspace.countryVisuals?.atlases.find(
  (candidate) => candidate.descriptorFile === "cardtex_hd.xml"
) ?? null);
const visual = computed(() => resolveCardVisualPreview(props.definition, atlas.value));
const request = computed(() => visual.value.request);
const displayName = computed(() => props.definition.name || props.definition.id);
</script>

<template>
  <ManagedImageThumbnail
    class="managed-image-thumbnail--card"
    :request="request"
    :optimistic-key="cardVisualPreviewKey(identity)"
    :revision="workspace.summary?.revision"
    :alt="locale.t('cards.visual.preview-alt', { name: displayName })"
    :loading-label="locale.t('cards.visual.loading')"
    :unavailable-label="locale.t('cards.visual.unavailable')"
    :error-label="locale.t('cards.visual.preview-error')"
  />
</template>
