<script setup lang="ts">
import { Check, Clock3, Copy, FolderOpen, Trash2 } from "@lucide/vue";
import { useLocaleStore } from "../stores/locale";
import type { RecentProject } from "../stores/recent-projects";

const props = withDefaults(defineProps<{
  projects: readonly RecentProject[];
  copiedProjectPath?: string;
  openDisabled?: boolean;
  toolsDisabled?: boolean;
  labelledby?: string;
  variant?: "compact" | "dialog";
}>(), {
  copiedProjectPath: "",
  openDisabled: false,
  toolsDisabled: false,
  variant: "compact"
});
const emit = defineEmits<{
  open: [rootPath: string];
  copy: [rootPath: string];
  remove: [rootPath: string];
}>();
const locale = useLocaleStore();

function projectName(rootPath: string): string {
  const parts = rootPath.replace(/[\\/]+$/u, "").split(/[\\/]/u).filter(Boolean);
  return parts.at(-1) ?? rootPath;
}

function compactProjectPath(rootPath: string): string {
  const maxLength = props.variant === "dialog" ? 88 : 58;
  if (rootPath.length <= maxLength) return rootPath;
  const headLength = props.variant === "dialog" ? 36 : 24;
  return `${rootPath.slice(0, headLength)}…${rootPath.slice(-(maxLength - headLength - 1))}`;
}

function formatOpenedAt(openedAtUnixMs: number): string {
  return new Intl.DateTimeFormat(locale.locale, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit"
  }).format(new Date(openedAtUnixMs));
}
</script>

<template>
  <ul
    class="recent-project-list"
    :class="`recent-project-list--${variant}`"
    :aria-labelledby="labelledby"
  >
    <li v-for="project in projects" :key="project.rootPath">
      <button
        class="recent-project-open"
        type="button"
        :disabled="openDisabled"
        :aria-label="locale.t('launcher.recent.open', { name: projectName(project.rootPath) })"
        :title="project.rootPath"
        @click="emit('open', project.rootPath)"
      >
        <span class="recent-project-main">
          <span class="recent-project-name">
            <FolderOpen :size="16" aria-hidden="true" />
            <strong>{{ projectName(project.rootPath) }}</strong>
          </span>
          <span class="recent-project-path" dir="ltr">{{ compactProjectPath(project.rootPath) }}</span>
        </span>
        <span class="recent-project-time">
          <Clock3 :size="14" aria-hidden="true" />
          {{ formatOpenedAt(project.openedAtUnixMs) }}
        </span>
      </button>
      <span class="recent-project-tools">
        <button
          type="button"
          :disabled="toolsDisabled"
          :aria-label="locale.t('launcher.recent.copy', { name: projectName(project.rootPath) })"
          :title="locale.t(copiedProjectPath === project.rootPath ? 'launcher.recent.copied' : 'launcher.recent.copy-short')"
          @click="emit('copy', project.rootPath)"
        >
          <Check v-if="copiedProjectPath === project.rootPath" :size="17" aria-hidden="true" />
          <Copy v-else :size="17" aria-hidden="true" />
        </button>
        <button
          class="recent-project-remove"
          type="button"
          :disabled="toolsDisabled"
          :aria-label="locale.t('launcher.recent.remove', { name: projectName(project.rootPath) })"
          :title="locale.t('launcher.recent.remove-short')"
          @click="emit('remove', project.rootPath)"
        >
          <Trash2 :size="17" aria-hidden="true" />
        </button>
      </span>
    </li>
  </ul>
</template>
