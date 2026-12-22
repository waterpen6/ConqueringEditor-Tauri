<script setup lang="ts">
import {
  AlertTriangle,
  PackageCheck
} from "@lucide/vue";
import { computed, ref, watch } from "vue";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";

const APP_BUILD_IDENTITY_IMPORT_ID = "project-app-build-identity";
const MAX_VERSION_CODE = 4_294_967_295;
const packageNamePattern = /^(?:[A-Za-z][A-Za-z0-9_]*\.)+[A-Za-z][A-Za-z0-9_]*$/u;
const forbiddenVersionNameCharacters = /[\u0000-\u001f\u007f&<>"'\\]/u;

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const packageName = ref("");
const versionCode = ref("");
const versionName = ref("");
const saving = ref(false);
const identity = computed(() => workspace.appBuildIdentity);
const replaceBusy = computed(() => workspace.busyAction === "replace-app-build-identity");
const saveBusy = computed(() => workspace.busyAction === "save-app-build-identity");
const anyBusy = computed(() => Boolean(workspace.busyAction));
const fieldsDisabled = computed(() => !workspace.appBuildIdentityEditSupported || (anyBusy.value && !saving.value));
const dirty = computed(
  () => workspace.summary?.dirtyImportIds.includes(APP_BUILD_IDENTITY_IMPORT_ID) ?? false
);
const normalizedPackageName = computed(() => packageName.value.trim());
const normalizedVersionName = computed(() => versionName.value.trim());
const parsedVersionCode = computed(() => {
  const source = String(versionCode.value).trim();
  if (!/^\d+$/u.test(source)) return null;
  const value = Number(source);
  return Number.isSafeInteger(value) && value >= 1 && value <= MAX_VERSION_CODE
    ? value
    : null;
});
const packageNameErrorKey = computed(() => {
  if (!normalizedPackageName.value) {
    return "interface.workspace.build-identity.error.package-required";
  }
  if (
    normalizedPackageName.value.length > 255 ||
    !packageNamePattern.test(normalizedPackageName.value)
  ) {
    return "interface.workspace.build-identity.error.package-invalid";
  }
  return "";
});
const versionCodeErrorKey = computed(() =>
  parsedVersionCode.value === null
    ? "interface.workspace.build-identity.error.version-code-invalid"
    : ""
);
const versionNameErrorKey = computed(() => {
  if (!normalizedVersionName.value) {
    return "interface.workspace.build-identity.error.version-name-required";
  }
  if (
    normalizedVersionName.value.length > 128 ||
    forbiddenVersionNameCharacters.test(normalizedVersionName.value)
  ) {
    return "interface.workspace.build-identity.error.version-name-invalid";
  }
  return "";
});
const valid = computed(
  () =>
    !packageNameErrorKey.value &&
    !versionCodeErrorKey.value &&
    !versionNameErrorKey.value
);
const confirmationRequired = computed(() => identity.value?.synchronized === false);
const valuesChanged = computed(() => {
  const project = identity.value;
  return Boolean(
    project &&
    (
      normalizedPackageName.value !== project.packageName ||
      parsedVersionCode.value !== project.versionCode ||
      normalizedVersionName.value !== project.versionName
    )
  );
});
useWorkspaceLeaveGuard({
  id: "interface.app-build-identity-draft",
  moduleId: "interface",
  label: "Application build identity draft",
  labelKey: "interface.workspace.build-identity.unsaved.title",
  description: "Package or version values have not been written to the controlled working copy.",
  descriptionKey: "interface.workspace.build-identity.unsaved.description",
  isBlocking: () => valuesChanged.value,
  save: save,
  saveWhileEditing: true,
  isSaving: () => saving.value,
  canSave: () => valid.value && !anyBusy.value && !saving.value,
  discard: resetDraft
});
const canSave = computed(
  () =>
    workspace.appBuildIdentityEditSupported &&
    valid.value &&
    !anyBusy.value &&
    (valuesChanged.value || confirmationRequired.value || dirty.value)
);

watch(
  identity,
  () => { if (!saving.value) resetDraft(); },
  { immediate: true }
);

function resetDraft(): void {
  const project = identity.value;
  packageName.value = project?.packageName ?? "";
  versionCode.value = project ? String(project.versionCode) : "";
  versionName.value = project?.versionName ?? "";
}

function requestSave(): void {
  if (!canSave.value || parsedVersionCode.value === null) return;
  void save();
}

async function save(): Promise<boolean> {
  if (!canSave.value || parsedVersionCode.value === null || saving.value) return false;
  saving.value = true;
  try {
    return await workspace.replaceAppBuildIdentity(
      normalizedPackageName.value, parsedVersionCode.value, normalizedVersionName.value
    );
  } finally { saving.value = false; }
}
</script>

<template>
  <section
    v-if="identity"
    class="interface-resource-pane interface-build-identity-pane"
    :aria-busy="replaceBusy || saveBusy"
  >
    <header class="interface-pane-header is-compact">
      <span class="interface-pane-icon" aria-hidden="true"><PackageCheck :size="20" /></span>
      <h2>{{ locale.t("interface.workspace.build-identity.title") }}</h2>
    </header>

    <div class="interface-build-identity-body">
      <form class="interface-build-identity-form" @submit.prevent="requestSave">
        <div class="interface-build-identity-fields">
          <label class="field interface-build-field" for="interface-package-name">
            <span>{{ locale.t("interface.workspace.build-identity.package-name") }}</span>
            <input
              id="interface-package-name"
              v-model="packageName"
              type="text"
              autocomplete="off"
              maxlength="255"
              :disabled="fieldsDisabled"
              :aria-invalid="Boolean(packageNameErrorKey)"
              :aria-describedby="packageNameErrorKey ? 'interface-package-name-error' : undefined"
            />
          </label>
          <label class="field interface-build-field" for="interface-version-code">
            <span>{{ locale.t("interface.workspace.build-identity.version-code") }}</span>
            <input
              id="interface-version-code"
              v-model="versionCode"
              type="number"
              inputmode="numeric"
              min="1"
              :max="MAX_VERSION_CODE"
              step="1"
              :disabled="fieldsDisabled"
              :aria-invalid="Boolean(versionCodeErrorKey)"
              :aria-describedby="versionCodeErrorKey ? 'interface-version-code-error' : undefined"
            />
          </label>
          <label class="field interface-build-field" for="interface-version-name">
            <span>{{ locale.t("interface.workspace.build-identity.version-name") }}</span>
            <input
              id="interface-version-name"
              v-model="versionName"
              type="text"
              autocomplete="off"
              maxlength="128"
              :disabled="fieldsDisabled"
              :aria-invalid="Boolean(versionNameErrorKey)"
              :aria-describedby="versionNameErrorKey ? 'interface-version-name-error' : undefined"
            />
          </label>
          <label class="field interface-build-field" for="interface-coexist-package">
            <span>{{ locale.t("interface.workspace.build-identity.coexist-package") }}</span>
            <input
              id="interface-coexist-package"
              type="text"
              :value="identity.coexistApplicationId || '—'"
              readonly
            />
          </label>
        </div>
        <p
          v-if="packageNameErrorKey"
          id="interface-package-name-error"
          class="interface-field-error"
          role="alert"
        >
          <AlertTriangle :size="15" aria-hidden="true" />{{ locale.t(packageNameErrorKey) }}
        </p>
        <p
          v-if="versionCodeErrorKey"
          id="interface-version-code-error"
          class="interface-field-error"
          role="alert"
        >
          <AlertTriangle :size="15" aria-hidden="true" />{{ locale.t(versionCodeErrorKey) }}
        </p>
        <p
          v-if="versionNameErrorKey"
          id="interface-version-name-error"
          class="interface-field-error"
          role="alert"
        >
          <AlertTriangle :size="15" aria-hidden="true" />{{ locale.t(versionNameErrorKey) }}
        </p>

      </form>
    </div>
  </section>
</template>
