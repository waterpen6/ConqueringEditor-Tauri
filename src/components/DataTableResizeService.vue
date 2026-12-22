<script setup lang="ts">
import { onBeforeUnmount, onMounted } from "vue";
import { createResizableDataTableController } from "../composables/use-resizable-data-tables";

const controller = createResizableDataTableController();

onMounted(() => controller.mount());
onBeforeUnmount(() => controller.destroy());
</script>

<template><span class="visually-hidden" aria-hidden="true" /></template>
