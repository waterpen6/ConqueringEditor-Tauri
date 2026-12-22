<script setup lang="ts">
import { shallowRef } from "vue";
import type { EditorModuleNavigationTarget } from "../../commands/contracts";
import { useModuleNavigation } from "../../composables/use-module-navigation";
import CommanderDefinitionsWorkspace from "../commander-definitions/CommanderDefinitionsWorkspace.vue";

const navigationTarget = shallowRef<EditorModuleNavigationTarget | null>(null);

useModuleNavigation("general-portraits", (target) => {
  navigationTarget.value = target;
});
</script>

<template>
  <section class="generals-workspace">
    <div class="generals-view-host">
      <CommanderDefinitionsWorkspace :navigation-target="navigationTarget" embedded />
    </div>
  </section>
</template>
