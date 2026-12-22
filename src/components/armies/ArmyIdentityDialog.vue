<script setup lang="ts">
import { ChevronDown, Copy, Plus, X } from "@lucide/vue";
import { computed, ref, watch } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import { armyIdentityKey, validArmyCode, validArmyKey } from "../../features/armies/model";
import { useLocaleStore } from "../../stores/locale";
import type { ArmyDefinitionIdentity } from "../../types/contracts";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";
import CountryPickerGrid from "../ui/CountryPickerGrid.vue";

const props = defineProps<{
  mode: "create" | "clone";
  source?: ArmyDefinitionIdentity | null;
  countryIds: readonly string[];
  countryLabels: Readonly<Record<string, string>>;
  existingKeys: ReadonlySet<string>;
  busy: boolean;
}>();
const emit = defineEmits<{
  close: [];
  confirm: [identity: ArmyDefinitionIdentity];
}>();

const locale = useLocaleStore();
const dialogRef = ref<HTMLElement | null>(null);
const countryInputRef = ref<HTMLInputElement | null>(null);
const countryPickerOpen = ref(false);
const countryId = ref("others");
const armyType = ref("");
const baselineIdentityKey = ref("");
const { trapFocus } = useDialogFocus(dialogRef, () => countryInputRef.value);

const identity = computed<ArmyDefinitionIdentity>(() => ({
  countryId: countryId.value,
  armyType: armyType.value
}));

watch(
  () => [props.mode, props.source] as const,
  () => {
    countryId.value = props.source?.countryId ?? "others";
    armyType.value = nextAvailableArmyCode(props.source?.armyType ?? "new_unit", countryId.value);
    baselineIdentityKey.value = armyIdentityKey(identity.value);
  },
  { immediate: true }
);

const dirty = computed(() => armyIdentityKey(identity.value) !== baselineIdentityKey.value);
useWorkspaceLeaveGuard({
  id: "armies.identity-dialog-draft",
  moduleId: "armies",
  label: "Unit identity dialog draft",
  labelKey: "workspace-leave.dialog-draft.title",
  description: "The unit identity in the dialog has not been created or cloned.",
  descriptionKey: "workspace-leave.dialog-draft.description",
  isBlocking: () => dirty.value,
  discard: () => emit("close")
});
const duplicate = computed(() =>
  props.existingKeys.has(`${identity.value.countryId}\u0000${identity.value.armyType}`)
);
const valid = computed(
  () => validArmyKey(countryId.value) && validArmyCode(armyType.value) && !duplicate.value
);
const title = computed(() =>
  locale.t(props.mode === "clone" ? "armies.identity.clone-title" : "armies.identity.create-title")
);

function nextAvailableArmyCode(base: string, targetCountryId: string): string {
  let clean = base.trim().replace(/[^A-Za-z0-9_-]+/gu, "_").replace(/^_+|_+$/gu, "") || "new_unit";
  if (!/^[A-Za-z_]/u.test(clean)) clean = `unit_${clean}`;
  clean = clean.slice(0, 128);
  if (!props.existingKeys.has(`${targetCountryId}\u0000${clean}`)) return clean;
  for (let index = 2; index < 10_000; index += 1) {
    const suffix = `_${index}`;
    const candidate = `${clean.slice(0, 128 - suffix.length)}${suffix}`;
    if (!props.existingKeys.has(`${targetCountryId}\u0000${candidate}`)) return candidate;
  }
  return `${clean.slice(0, 100)}_${Date.now()}`;
}

function chooseCountry(value: string): void {
  countryId.value = value;
  armyType.value = nextAvailableArmyCode(armyType.value, value);
  countryPickerOpen.value = false;
}

function confirm(): void {
  if (props.busy || !valid.value) return;
  emit("confirm", identity.value);
}
</script>

<template>
  <Teleport to="body">
    <div class="army-dialog-backdrop" @click.self="emit('close')">
      <section
        ref="dialogRef"
        class="army-dialog glass-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="army-identity-title"
        aria-describedby="army-identity-description"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc="emit('close')"
      >
        <header class="army-dialog-header">
          <div>
            <p class="eyebrow">{{ locale.t("armies.identity.eyebrow") }}</p>
            <h2 id="army-identity-title">{{ title }}</h2>
            <p id="army-identity-description">
              {{ locale.t(mode === "clone" ? "armies.identity.clone-description" : "armies.identity.create-description") }}
            </p>
          </div>
          <button class="icon-button" type="button" :aria-label="locale.t('armies.dialog.close')" @click="emit('close')">
            <X :size="19" aria-hidden="true" />
          </button>
        </header>

        <form class="army-identity-form" @submit.prevent="confirm">
          <label>
            <span>{{ locale.t("armies.identity.country") }}</span>
            <button class="visual-select" type="button" :disabled="busy" @click="countryPickerOpen = true"><CountryFlagThumbnail :country-id="countryId" /><strong>{{ countryLabels[countryId] || '通用' }}</strong><ChevronDown :size="17" aria-hidden="true" /></button>
          </label>
          <label>
            <span>兵种代码</span>
            <input
              ref="countryInputRef"
              v-model="armyType"
              type="text"
              required
              maxlength="128"
              :disabled="busy"
              placeholder="例如 infantry_2"
              aria-describedby="army-code-help"
              :aria-invalid="armyType && (!validArmyCode(armyType) || duplicate) ? 'true' : undefined"
            />
          </label>
          <p id="army-code-help">代码用于内部引用，以英文字母或下划线开头，仅使用英文字母、数字、下划线和连字符。显示名称支持中文，可在兵种详情中单独修改。</p>
          <p v-if="duplicate" class="army-dialog-error" role="alert">
            {{ locale.t("armies.identity.duplicate") }}
          </p>
          <p v-else-if="(countryId && !validArmyKey(countryId)) || (armyType && !validArmyCode(armyType))" class="army-dialog-error" role="alert">
            请输入有效国家标识和兵种代码，兵种代码不能包含中文或空格。
          </p>
        </form>

        <footer class="army-dialog-footer">
          <button class="button button--quiet" type="button" :disabled="busy" @click="emit('close')">
            {{ locale.t("armies.dialog.cancel") }}
          </button>
          <button class="button button--primary" type="button" :disabled="!valid || busy" :aria-busy="busy" @click="confirm">
            <Copy v-if="mode === 'clone'" :size="17" aria-hidden="true" />
            <Plus v-else :size="17" aria-hidden="true" />
            {{ busy
              ? locale.t("armies.identity.applying")
              : locale.t(mode === "clone" ? "armies.identity.clone" : "armies.identity.create") }}
          </button>
        </footer>
      </section>
    </div>
    <CountryPickerGrid v-if="countryPickerOpen" :model-value="countryId" :options="countryIds.map(id => ({ id, label: countryLabels[id] || (id === 'others' ? '通用' : '国家') }))" title="选择兵种归属" :disabled="busy" @close="countryPickerOpen = false" @confirm="chooseCountry" />
  </Teleport>
</template>
