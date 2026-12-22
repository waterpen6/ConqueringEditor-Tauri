<script setup lang="ts">
import { computed } from "vue";
import {
  shellContributionRegistry,
  type BackgroundServiceContribution
} from "../shell-contributions";
import { useLocaleStore } from "../stores/locale";
import ShellSurfaceHost from "./ShellSurfaceHost.vue";

const locale = useLocaleStore();

const services = computed(() => {
  void shellContributionRegistry.revision.value;
  void locale.registryRevision;
  return shellContributionRegistry.listBackgroundServices();
});

function localizedLabel(contribution: BackgroundServiceContribution): string {
  return contribution.labelKey
    ? locale.t(contribution.labelKey, {}, contribution.label)
    : contribution.label;
}
</script>

<template>
  <ShellSurfaceHost
    v-for="service in services"
    :key="shellContributionRegistry.generationOf(service.id) ?? service.id"
    headless
    :loader="service.component"
    :label="localizedLabel(service)"
    :component-props="service.componentProps"
  />
</template>
