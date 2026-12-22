<script setup lang="ts">
import { ChevronLeft, ChevronRight, History, X } from "@lucide/vue";
import { computed, ref, watch } from "vue";
import { useDialogFocus } from "../composables/use-dialog-focus";
import { useLocaleStore } from "../stores/locale";
import type { RecentProject } from "../stores/recent-projects";
import RecentProjectList from "./RecentProjectList.vue";

const props = defineProps<{
  projects: readonly RecentProject[];
  copiedProjectPath: string;
  openDisabled: boolean;
  toolsDisabled: boolean;
}>();
const emit = defineEmits<{
  close: [];
  open: [rootPath: string];
  copy: [rootPath: string];
  remove: [rootPath: string];
}>();
const locale = useLocaleStore();
const dialog = ref<HTMLElement | null>(null);
const closeButton = ref<HTMLButtonElement | null>(null);
const { trapFocus } = useDialogFocus(dialog, () => closeButton.value);
const pageSize = 5;
const currentPage = ref(1);
const pageCount = computed(() => Math.max(1, Math.ceil(props.projects.length / pageSize)));
const pageStartIndex = computed(() => (currentPage.value - 1) * pageSize);
const visibleProjects = computed(() => props.projects.slice(
  pageStartIndex.value,
  pageStartIndex.value + pageSize
));
const visibleStart = computed(() => props.projects.length ? pageStartIndex.value + 1 : 0);
const visibleEnd = computed(() => Math.min(pageStartIndex.value + pageSize, props.projects.length));

watch(
  () => props.projects.length,
  (projectCount) => {
    if (!projectCount) {
      emit("close");
      return;
    }
    currentPage.value = Math.min(currentPage.value, pageCount.value);
  }
);

function setPage(page: number): void {
  currentPage.value = Math.min(Math.max(1, page), pageCount.value);
}
</script>

<template>
  <Teleport to="body">
    <div
      class="modal-backdrop recent-projects-dialog-backdrop"
      role="presentation"
      @mousedown.self="emit('close')"
    >
      <section
        ref="dialog"
        class="recent-projects-dialog glass-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="recent-projects-dialog-title"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc.stop.prevent="emit('close')"
      >
        <header class="recent-projects-dialog__header">
          <div class="recent-projects-dialog__heading">
            <span class="recent-projects-dialog__icon" aria-hidden="true">
              <History :size="20" />
            </span>
            <div>
              <p class="eyebrow">{{ locale.t("launcher.recent.title") }}</p>
              <h2 id="recent-projects-dialog-title">{{ locale.t("launcher.recent.all-title") }}</h2>
            </div>
          </div>
          <div class="recent-projects-dialog__meta">
            <span>{{ locale.t("launcher.recent.count", { count: projects.length }) }}</span>
            <button
              ref="closeButton"
              class="icon-button"
              type="button"
              :aria-label="locale.t('launcher.recent.close')"
              :title="locale.t('launcher.recent.close')"
              @click="emit('close')"
            >
              <X :size="18" aria-hidden="true" />
            </button>
          </div>
        </header>
        <div class="recent-projects-dialog__body">
          <RecentProjectList
            :projects="visibleProjects"
            :copied-project-path="copiedProjectPath"
            :open-disabled="openDisabled"
            :tools-disabled="toolsDisabled"
            labelledby="recent-projects-dialog-title"
            variant="dialog"
            @open="emit('open', $event)"
            @copy="emit('copy', $event)"
            @remove="emit('remove', $event)"
          />
        </div>
        <footer v-if="pageCount > 1" class="recent-projects-dialog__pagination">
          <span>
            {{ locale.t("launcher.recent.page-summary", {
              start: visibleStart,
              end: visibleEnd,
              count: projects.length
            }) }}
          </span>
          <nav :aria-label="locale.t('launcher.recent.pagination')">
            <button
              class="icon-button"
              type="button"
              :disabled="currentPage === 1"
              :aria-label="locale.t('launcher.recent.previous-page')"
              :title="locale.t('launcher.recent.previous-page')"
              @click="setPage(currentPage - 1)"
            >
              <ChevronLeft :size="18" aria-hidden="true" />
            </button>
            <button
              v-for="page in pageCount"
              :key="page"
              class="recent-projects-dialog__page"
              type="button"
              :class="{ 'is-active': currentPage === page }"
              :aria-current="currentPage === page ? 'page' : undefined"
              :aria-label="locale.t('launcher.recent.page', { page })"
              @click="setPage(page)"
            >
              {{ page }}
            </button>
            <button
              class="icon-button"
              type="button"
              :disabled="currentPage === pageCount"
              :aria-label="locale.t('launcher.recent.next-page')"
              :title="locale.t('launcher.recent.next-page')"
              @click="setPage(currentPage + 1)"
            >
              <ChevronRight :size="18" aria-hidden="true" />
            </button>
          </nav>
        </footer>
      </section>
    </div>
  </Teleport>
</template>
