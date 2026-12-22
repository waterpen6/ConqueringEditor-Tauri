<script setup lang="ts">
import { computed } from "vue";
import { useLazyThumbnail } from "../../composables/use-lazy-thumbnail";
import {
  useManagedImagePreview,
  hasManagedImagePreview,
  type ManagedImagePreviewStatus
} from "../../composables/use-managed-image-preview";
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
  eager?: boolean;
  interactive?: boolean;
  replaceable?: boolean;
  replaceBusy?: boolean;
  replaceLabel?: string;
}>(), {
  revision: undefined,
  eager: false,
  interactive: true,
  replaceable: false,
  replaceBusy: false,
  replaceLabel: ""
});

const emit = defineEmits<{
  replace: [];
}>();

const { host, active } = useLazyThumbnail();
const enabled = computed(() => props.eager || active.value || hasManagedImagePreview(props.revision, props.request));
const deferredRequest = computed(() => enabled.value ? props.request : null);
const { url, status, error } = useManagedImagePreview(
  deferredRequest,
  () => props.revision,
  () => props.optimisticKey
);
const visibleStatus = computed<ManagedImagePreviewStatus>(() =>
  props.request && !enabled.value ? "loading" : status.value
);
</script>

<template>
  <span ref="host" class="managed-image-thumbnail">
    <ManagedImagePreview
      :src="url"
      :status="visibleStatus"
      :title="error && url ? `${errorLabel}，保留上次预览` : undefined"
      :alt="alt"
      :loading-label="loadingLabel"
      :unavailable-label="unavailableLabel"
      :error-label="errorLabel"
      :eager="eager"
      :interactive="interactive"
      :replaceable="replaceable"
      :replace-busy="replaceBusy"
      :replace-label="replaceLabel"
      compact
      @replace="emit('replace')"
    >
      <template v-if="$slots['unavailable-icon']" #unavailable-icon>
        <slot name="unavailable-icon" />
      </template>
    </ManagedImagePreview>
  </span>
</template>
