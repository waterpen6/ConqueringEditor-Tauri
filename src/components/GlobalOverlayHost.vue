<script setup lang="ts">
import { computed } from "vue";
import { useEditorCommandRuntime } from "../composables/use-editor-command-runtime";
import {
  shellContributionRegistry,
  type GlobalOverlayContribution
} from "../shell-contributions";
import { useLocaleStore } from "../stores/locale";
import ShellSurfaceHost from "./ShellSurfaceHost.vue";

const locale = useLocaleStore();
const runtime = useEditorCommandRuntime();

const overlayState = computed(() => {
  void shellContributionRegistry.revision.value;
  void locale.registryRevision;
  const visible: GlobalOverlayContribution[] = [];
  const errors: string[] = [];
  for (const contribution of shellContributionRegistry.listGlobalOverlays()) {
    try {
      if (contribution.isVisible(runtime)) visible.push(contribution);
    } catch (error) {
      errors.push(
        `${localizedLabel(contribution)}: ${error instanceof Error ? error.message : String(error)}`
      );
    }
  }
  return { visible, errors };
});

function localizedLabel(contribution: GlobalOverlayContribution): string {
  return contribution.labelKey
    ? locale.t(contribution.labelKey, {}, contribution.label)
    : contribution.label;
}
</script>

<template>
  <ShellSurfaceHost
    v-for="overlay in overlayState.visible"
    :key="`${overlay.id}:${shellContributionRegistry.revision.value}`"
    compact
    :loader="overlay.component"
    :label="localizedLabel(overlay)"
    :component-props="overlay.componentProps"
  />
  <p v-if="overlayState.errors.length" class="global-error" role="alert">
    {{ overlayState.errors.join(" · ") }}
  </p>
</template>
