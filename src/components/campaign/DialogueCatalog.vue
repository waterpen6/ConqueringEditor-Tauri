<script setup lang="ts">
import { ListPlus, Search } from "@lucide/vue";
import { computed, nextTick, ref, watch } from "vue";
import {
  MAX_BATTLE_DIALOGUES,
  type BattleDialogueDraft
} from "../../features/scenario-dialogues/model";
import { useLocaleStore } from "../../stores/locale";

interface DialogueListRow {
  key: string;
  dialogue: BattleDialogueDraft;
  position: number;
}

const props = withDefaults(defineProps<{
  drafts: readonly BattleDialogueDraft[];
  selectedKey: string;
  disabled: boolean;
  editingSupported: boolean;
  forceInlineText?: boolean;
}>(), {
  forceInlineText: false
});
const emit = defineEmits<{
  select: [key: string];
  add: [];
}>();
const locale = useLocaleStore();
const search = ref("");
const rows = computed<readonly DialogueListRow[]>(() => {
  const query = search.value.trim().toLocaleLowerCase();
  return props.drafts
    .map((dialogue, position) => ({ key: dialogue.key, dialogue, position }))
    .filter(({ dialogue }) =>
      !query
      || [
        dialogue.commander,
        dialogue.text ?? "",
        String(dialogue.index),
        String(dialogue.atRound)
      ].some((value) => value.toLocaleLowerCase().includes(query))
    );
});

const dialogueListRef = ref<HTMLElement | null>(null);

function revealRow(key: string): void {
  const row = rows.value.find((entry) => entry.key === key);
  if (!row) return;
  dialogueListRef.value
    ?.querySelector<HTMLElement>(`#dialogue-row-${row.position}`)
    ?.scrollIntoView({ block: "nearest", inline: "nearest" });
}

watch(
  () => props.selectedKey,
  (key) => {
    if (key) void nextTick(() => revealRow(key));
  },
  { flush: "post" }
);

function moveSelection(direction: -1 | 1 | "first" | "last"): void {
  if (rows.value.length === 0) return;
  const current = rows.value.findIndex((row) => row.key === props.selectedKey);
  const index = direction === "first"
    ? 0
    : direction === "last"
      ? rows.value.length - 1
      : Math.max(0, Math.min(rows.value.length - 1, (current < 0 ? 0 : current) + direction));
  const target = rows.value[index];
  if (!target) return;
  emit("select", target.key);
  void nextTick(() => revealRow(target.key));
}
</script>

<template>
  <aside class="dialogue-catalog">
    <header>
      <div>
        <strong>{{ locale.t("campaign.dialogues.list") }}</strong>
        <span>{{ locale.t("campaign.dialogues.list-count", {
          visible: rows.length,
          total: drafts.length
        }) }}</span>
      </div>
      <label class="dialogue-search">
        <Search :size="16" aria-hidden="true" />
        <span class="visually-hidden">{{ locale.t("campaign.dialogues.search") }}</span>
        <input
          v-model="search"
          type="search"
          :placeholder="locale.t('campaign.dialogues.search-placeholder')"
        />
      </label>
      <button
        class="button button--quiet"
        type="button"
        :disabled="disabled || drafts.length >= MAX_BATTLE_DIALOGUES || !editingSupported"
        @click="emit('add')"
      >
        <ListPlus :size="17" aria-hidden="true" />
        {{ locale.t("campaign.dialogues.add") }}
      </button>
    </header>
    <div
      ref="dialogueListRef"
      class="dialogue-list"
      role="listbox"
      :aria-label="locale.t('campaign.dialogues.list')"
    >
      <button
        v-for="row in rows"
        :id="`dialogue-row-${row.position}`"
        :key="row.key"
        class="dialogue-row"
        :class="{ 'is-selected': selectedKey === row.key }"
        type="button"
        role="option"
        :aria-selected="selectedKey === row.key"
        :tabindex="selectedKey === row.key ? 0 : -1"
        @click="emit('select', row.key)"
        @keydown.up.prevent="moveSelection(-1)"
        @keydown.down.prevent="moveSelection(1)"
        @keydown.home.prevent="moveSelection('first')"
        @keydown.end.prevent="moveSelection('last')"
      >
        <strong>{{ locale.t("campaign.dialogues.row.title", {
          index: row.dialogue.index,
          commander: row.dialogue.commander || "-"
        }) }}</strong>
        <span>
          {{ locale.t("campaign.dialogues.row.round", { round: row.dialogue.atRound }) }}
          · {{ locale.t(row.dialogue.left
            ? "campaign.dialogues.row.left"
            : "campaign.dialogues.row.right") }}
        </span>
        <small>{{ locale.t(row.dialogue.text === null && !forceInlineText
          ? "campaign.dialogues.row.fallback"
          : "campaign.dialogues.row.inline") }}</small>
      </button>
      <div v-if="rows.length === 0" class="dialogue-list-empty">
        {{ locale.t("campaign.dialogues.no-results") }}
      </div>
    </div>
  </aside>
</template>
