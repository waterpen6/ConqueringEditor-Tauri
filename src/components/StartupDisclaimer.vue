<script setup lang="ts">
import { getCurrentWindow } from "@tauri-apps/api/window";
import { CheckCircle2, LogOut, ShieldAlert } from "@lucide/vue";
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { useDialogFocus } from "../composables/use-dialog-focus";
import { isTauriRuntime } from "../services/tauri-client";
import { useLocaleStore } from "../stores/locale";
import { useShellStore } from "../stores/shell";

interface DisclaimerSegment {
  readonly key: string;
  readonly emphasis?: boolean;
}

interface DisclaimerClause {
  readonly segments: readonly DisclaimerSegment[];
  readonly critical?: boolean;
}

interface DisclaimerSection {
  readonly titleKey: string;
  readonly clauses?: readonly DisclaimerClause[];
  readonly paragraphKey?: string;
}

const WAIT_DURATION_MS = 5_000;
const locale = useLocaleStore();
const shell = useShellStore();
const dialog = ref<HTMLElement | null>(null);
const rejectButton = ref<HTMLButtonElement | null>(null);
const remainingSeconds = ref(WAIT_DURATION_MS / 1_000);
const exiting = ref(false);
const exitError = ref("");
const rememberForThirtyDays = ref(false);
const canAgree = computed(() => remainingSeconds.value === 0);
const { trapFocus } = useDialogFocus(dialog, () => rejectButton.value);
let countdownTimer: number | null = null;
let unlockAt = 0;

const sections: readonly DisclaimerSection[] = [
  {
    titleKey: "core-shell.startup.section.warranty",
    clauses: [
      { segments: [{ key: "core-shell.startup.warranty.item-1" }] },
      {
        segments: [
          { key: "core-shell.startup.warranty.item-2.emphasis", emphasis: true },
          { key: "core-shell.startup.warranty.item-2.rest" }
        ]
      },
      { segments: [{ key: "core-shell.startup.warranty.item-3" }] }
    ]
  },
  {
    titleKey: "core-shell.startup.section.liability",
    clauses: [
      {
        critical: true,
        segments: [{ key: "core-shell.startup.liability.item-1", emphasis: true }]
      },
      {
        segments: [
          { key: "core-shell.startup.liability.item-2.before" },
          { key: "core-shell.startup.liability.item-2.emphasis", emphasis: true },
          { key: "core-shell.startup.liability.item-2.after" }
        ]
      }
    ]
  },
  {
    titleKey: "core-shell.startup.section.data",
    clauses: [
      {
        segments: [
          { key: "core-shell.startup.data.item-1.label", emphasis: true },
          { key: "core-shell.startup.data.item-1.rest" }
        ]
      },
      {
        segments: [
          { key: "core-shell.startup.data.item-2.label", emphasis: true },
          { key: "core-shell.startup.data.item-2.before" },
          { key: "core-shell.startup.data.item-2.emphasis", emphasis: true }
        ]
      },
      {
        segments: [
          { key: "core-shell.startup.data.item-3.label", emphasis: true },
          { key: "core-shell.startup.data.item-3.rest" }
        ]
      }
    ]
  },
  {
    titleKey: "core-shell.startup.section.independence",
    clauses: [
      {
        segments: [
          { key: "core-shell.startup.independence.item-1.label", emphasis: true },
          { key: "core-shell.startup.independence.item-1.before" },
          { key: "core-shell.startup.independence.item-1.emphasis", emphasis: true }
        ]
      },
      {
        segments: [
          { key: "core-shell.startup.independence.item-2.label", emphasis: true },
          { key: "core-shell.startup.independence.item-2.rest" }
        ]
      }
    ]
  },
  {
    titleKey: "core-shell.startup.section.user-duty",
    clauses: [
      {
        segments: [
          { key: "core-shell.startup.user-duty.item-1.label", emphasis: true },
          { key: "core-shell.startup.user-duty.item-1.rest" }
        ]
      },
      {
        segments: [
          { key: "core-shell.startup.user-duty.item-2.label", emphasis: true },
          { key: "core-shell.startup.user-duty.item-2.before" },
          { key: "core-shell.startup.user-duty.item-2.emphasis", emphasis: true }
        ]
      }
    ]
  },
  {
    titleKey: "core-shell.startup.section.termination",
    paragraphKey: "core-shell.startup.termination"
  }
];

function updateCountdown(): void {
  const remainingMs = Math.max(0, unlockAt - performance.now());
  remainingSeconds.value = Math.ceil(remainingMs / 1_000);
  if (remainingMs === 0) stopCountdown();
}

function stopCountdown(): void {
  if (countdownTimer === null) return;
  window.clearInterval(countdownTimer);
  countdownTimer = null;
}

function confirmAgreement(): void {
  if (!canAgree.value || exiting.value) return;
  shell.acceptStartupNotice(rememberForThirtyDays.value);
}

async function rejectAndExit(): Promise<void> {
  if (exiting.value) return;
  exiting.value = true;
  exitError.value = "";
  if (!isTauriRuntime()) {
    window.close();
    window.setTimeout(() => {
      if (window.closed) return;
      exiting.value = false;
      exitError.value = locale.t("core-shell.startup.exit-failed");
    }, 0);
    return;
  }
  try {
    await getCurrentWindow().destroy();
  } catch {
    exiting.value = false;
    exitError.value = locale.t("core-shell.startup.exit-failed");
  }
}

function focusReject(): void {
  rejectButton.value?.focus();
}

onMounted(() => {
  unlockAt = performance.now() + WAIT_DURATION_MS;
  updateCountdown();
  countdownTimer = window.setInterval(updateCountdown, 100);
});

onBeforeUnmount(stopCountdown);
</script>

<template>
  <div
    class="modal-backdrop startup-notice-backdrop"
    role="presentation"
    @mousedown.self.prevent
    @keydown.esc.stop.prevent="focusReject"
  >
    <section
      ref="dialog"
      class="startup-notice glass-modal"
      role="dialog"
      aria-modal="true"
      aria-labelledby="startup-notice-title"
      aria-describedby="startup-notice-description"
      tabindex="-1"
      @keydown="trapFocus"
      @keydown.esc.stop.prevent="focusReject"
    >
      <header class="startup-notice__header">
        <span class="startup-notice__icon" aria-hidden="true">
          <ShieldAlert :size="24" />
        </span>
        <h1 id="startup-notice-title">{{ locale.t("core-shell.startup.title") }}</h1>
      </header>

      <div id="startup-notice-description" class="startup-notice__body">
        <p class="startup-notice__lead">
          <strong class="startup-notice__special-label">{{ locale.t("core-shell.startup.special.label") }}</strong>
          <span>{{ locale.t("core-shell.startup.special.intro") }}</span>
          <strong class="startup-notice__critical">{{ locale.t("core-shell.startup.special.acceptance") }}</strong>
          <span>{{ locale.t("core-shell.startup.special.reject") }}</span>
        </p>

        <hr class="startup-notice__divider" />

        <section
          v-for="section in sections"
          :key="section.titleKey"
          class="startup-notice__section"
        >
          <h2>{{ locale.t(section.titleKey) }}</h2>
          <ol v-if="section.clauses" class="startup-notice__clauses">
            <li v-for="(clause, index) in section.clauses" :key="index">
              <p class="startup-notice__clause" :class="{ 'is-critical': clause.critical }">
                <component
                  :is="segment.emphasis ? 'strong' : 'span'"
                  v-for="segment in clause.segments"
                  :key="segment.key"
                >{{ locale.t(segment.key) }}</component>
              </p>
            </li>
          </ol>
          <p v-else-if="section.paragraphKey" class="startup-notice__section-paragraph">
            {{ locale.t(section.paragraphKey) }}
          </p>
        </section>
      </div>

      <footer class="startup-notice__footer">
        <p v-if="exitError" class="startup-notice__exit-error" role="alert">{{ exitError }}</p>
        <p id="startup-notice-wait-status" class="visually-hidden" role="status" aria-live="polite">
          {{ canAgree
            ? locale.t("core-shell.startup.ready")
            : locale.t("core-shell.startup.countdown", { seconds: remainingSeconds }) }}
        </p>
        <div class="startup-notice__actions">
          <button
            ref="rejectButton"
            class="button startup-notice__reject"
            type="button"
            :disabled="exiting"
            :aria-busy="exiting"
            @click="rejectAndExit"
          >
            <LogOut :size="18" aria-hidden="true" />
            <span>{{ exiting
              ? locale.t("core-shell.startup.exiting")
              : locale.t("core-shell.startup.reject") }}</span>
          </button>
          <button
            class="button button--primary startup-notice__continue"
            type="button"
            :disabled="!canAgree || exiting"
            :aria-disabled="!canAgree || exiting"
            :aria-describedby="!canAgree ? 'startup-notice-wait-status' : undefined"
            @click="confirmAgreement()"
          >
            <CheckCircle2 :size="18" aria-hidden="true" />
            <span>{{ canAgree
              ? locale.t("core-shell.startup.agree")
              : locale.t("core-shell.startup.countdown", { seconds: remainingSeconds }) }}</span>
          </button>
          <label class="startup-notice__remember">
            <input v-model="rememberForThirtyDays" type="checkbox" :disabled="exiting" />
            <span>{{ locale.t("core-shell.startup.agree-remember") }}</span>
          </label>
        </div>
      </footer>
    </section>
  </div>
</template>
