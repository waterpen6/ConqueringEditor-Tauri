<script setup lang="ts">
import { useManagedImagePreview } from "../../composables/use-managed-image-preview";
import type { ManagedImagePreviewPayload } from "../../types/contracts";
import ManagedImagePreview from "./ManagedImagePreview.vue";

const props = withDefaults(defineProps<{
  request: ManagedImagePreviewPayload<object> | null;
  revision?: number;
  optimisticKey?: string;
  alt: string;
  loadingLabel: string;
  unavailableLabel: string;
  errorLabel: string;
  compact?: boolean;
  interactive?: boolean;
  replaceable?: boolean;
  replaceBusy?: boolean;
  replaceLabel?: string;
  horizontalSliceRatio?: number;
}>(), {
  revision: undefined,
  compact: false,
  interactive: true,
  replaceable: false,
  replaceBusy: false,
  replaceLabel: "",
  horizontalSliceRatio: 0
});

const emit = defineEmits<{
  replace: [];
}>();

const { url, status, error } = useManagedImagePreview(
  () => props.request,
  () => props.revision,
  () => props.optimisticKey
);
</script>

<template>
  <ManagedImagePreview
    :src="url"
    :status="status"
    :title="error && url ? `${errorLabel}，保留上次预览` : undefined"
    :alt="alt"
    :loading-label="loadingLabel"
    :unavailable-label="unavailableLabel"
    :error-label="errorLabel"
    :compact="compact"
    :interactive="interactive"
    :replaceable="replaceable"
    :replace-busy="replaceBusy"
    :replace-label="replaceLabel"
    :horizontal-slice-ratio="horizontalSliceRatio"
    @replace="emit('replace')"
  />
</template>
