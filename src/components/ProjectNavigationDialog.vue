<script setup lang="ts">
import { AlertTriangle, FolderSync, House } from "@lucide/vue";
import { computed, ref } from "vue";
import { useDialogFocus } from "../composables/use-dialog-focus";
import { useExclusiveBodyDialog } from "../composables/use-exclusive-body-dialog";
import { editorModuleRegistry } from "../modules";
import { useLocaleStore } from "../stores/locale";
import { useProjectNavigationStore } from "../stores/project-navigation";

const locale = useLocaleStore();
const projectNavigation = useProjectNavigationStore();
const dialogRef = ref<HTMLElement | null>(null);
const backdropRef = ref<HTMLElement | null>(null);
const stayButtonRef = ref<HTMLButtonElement | null>(null);
const pending = computed(() => projectNavigation.pending);
const switchingProject = computed(() => pending.value?.target.kind === "project");
const moduleRegistryRevision = computed(() => editorModuleRegistry.revision.value);
const { trapFocus } = useDialogFocus(dialogRef, () => stayButtonRef.value);

useExclusiveBodyDialog(backdropRef);

function moduleLabel(moduleId: string): string {
  void moduleRegistryRevision.value;
  const module = editorModuleRegistry.get(moduleId);
  return module?.labelKey
    ? locale.t(module.labelKey, {}, module.label)
    : module?.label ?? moduleId;
}

function guardLabel(label: string, labelKey?: string): string {
  return labelKey ? locale.t(labelKey, {}, label) : label;
}

function guardDescription(description: string, descriptionKey?: string): string {
  return descriptionKey ? locale.t(descriptionKey, {}, description) : description;
}
</script>

<template>
  <Teleport to="body">
    <aside v-if="!pending && projectNavigation.migrationResult" class="project-migration-receipt solid-surface" role="status">
      <strong>{{ projectNavigation.migrationResult.runtimeVersion ? "游戏逻辑升级已完成" : "数据迁移已完成" }}</strong>
      <span v-if="projectNavigation.migrationResult.runtimeVersion && projectNavigation.migrationResult.fileCount === 0">当前工程已与所选模板一致，无需重复升级。MOD 自定义内容和设置保留。</span>
      <span v-else-if="projectNavigation.migrationResult.runtimeVersion">已更新 {{ projectNavigation.migrationResult.fileCount }} 个逻辑文件，模板版本 {{ projectNavigation.migrationResult.runtimeVersion }}。当前工程的数据和设置保留，请重新构建游戏。</span>
      <span v-else>已迁移 {{ projectNavigation.migrationResult.fileCount }} 个文件，原工程保留。</span>
      <span v-if="projectNavigation.migrationResult.backupPath">目标原文件备份：<code>{{ projectNavigation.migrationResult.backupPath }}</code></span>
      <button class="button button--quiet" type="button" @click="projectNavigation.dismissMigrationResult">知道了</button>
    </aside>
    <div
      v-if="pending"
      ref="backdropRef"
      class="module-leave-backdrop project-navigation-backdrop"
      @click.self="projectNavigation.cancel"
    >
      <section
        ref="dialogRef"
        class="module-leave-dialog project-navigation-dialog glass-modal"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="project-navigation-title"
        aria-describedby="project-navigation-description"
        :aria-busy="projectNavigation.committing"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc.prevent.stop="projectNavigation.cancel"
      >
        <AlertTriangle :size="23" aria-hidden="true" />
        <div class="module-leave-copy">
          <h2 id="project-navigation-title">
            {{ locale.t(switchingProject
              ? "core-shell.project-navigation.switch-title"
              : "core-shell.project-navigation.home-title") }}
          </h2>
          <p id="project-navigation-description">
            {{ locale.t(switchingProject
              ? "core-shell.project-navigation.switch-description"
              : "core-shell.project-navigation.home-description") }}
          </p>
        </div>

        <p v-if="pending.target.kind === 'project'" class="project-navigation-target">
          <FolderSync :size="18" aria-hidden="true" />
          <span>
            <strong>{{ locale.t("core-shell.project-navigation.target") }}</strong>
            <code dir="ltr">{{ pending.target.rootPath }}</code>
          </span>
        </p>

        <p v-if="switchingProject" class="project-migration-description">
          迁移会把地图、剧本、图片、音频、应用名称与图标及 MOD 身份复制到新工程。新工程保留自己的构建设置，原工程的工作区与撤销历史不随迁移转入。需要完整保留当前编辑成果时，请选择“用模板升级当前工程逻辑”。
        </p>
        <p v-if="switchingProject" class="project-migration-description">
          升级逻辑会先保存当前编辑，再更新当前工程的运行代码，保留原目录、工作区、未部署修改、地图、剧本、素材、设置和签名。旧代码自动备份；构建配置不兼容时保留原工程并说明原因。
        </p>
        <p v-if="projectNavigation.committing" class="project-migration-description" role="status" aria-live="polite">正在保存并处理工程数据，请稍候…</p>

        <ul v-if="pending.guards.length" class="module-leave-guard-list">
          <li v-for="guard in pending.guards" :key="`${guard.ownerId}:${guard.id}`">
            <span class="module-leave-context">
              {{ locale.t("core-shell.project-navigation.guard-module", {
                module: moduleLabel(guard.moduleId)
              }) }}
            </span>
            <strong>{{ guardLabel(guard.label, guard.labelKey) }}</strong>
            <span>{{ guardDescription(guard.description, guard.descriptionKey) }}</span>
            <small v-if="guard.error">{{ guard.error }}</small>
          </li>
        </ul>

        <p v-if="pending.errors.length" class="module-leave-error" role="alert">
          {{ locale.t("core-shell.project-navigation.failed", {
            count: pending.errors.length
          }) }}
        </p>
        <ul v-if="pending.errors.length" class="application-close-errors">
          <li v-for="(error, index) in pending.errors" :key="`${index}:${error}`">
            {{ error }}
          </li>
        </ul>
        <p v-else-if="pending.changedSincePrompt" class="module-leave-error" role="status">
          {{ locale.t("core-shell.project-navigation.changed") }}
        </p>

        <div class="module-leave-actions">
          <button
            ref="stayButtonRef"
            class="button button--quiet"
            type="button"
            :disabled="projectNavigation.committing"
            @click="projectNavigation.cancel"
          >
            {{ locale.t("core-shell.project-navigation.stay") }}
          </button>
          <button
            class="button button--quiet"
            type="button"
            :disabled="projectNavigation.committing"
            @click="projectNavigation.confirm('open')"
          >
            <FolderSync v-if="switchingProject" :size="17" aria-hidden="true" />
            <House v-else :size="17" aria-hidden="true" />
            <span>{{ locale.t(switchingProject
              ? "core-shell.project-navigation.confirm-switch"
              : "core-shell.project-navigation.confirm-home") }}</span>
          </button>
          <button v-if="switchingProject" class="button button--quiet" type="button"
            :disabled="projectNavigation.committing" @click="projectNavigation.confirm('migrate')">
            <FolderSync :size="17" aria-hidden="true" />迁移当前数据到新工程
          </button>
          <button v-if="switchingProject" class="button button--primary" type="button"
            :disabled="projectNavigation.committing" @click="projectNavigation.confirm('upgrade')">
            <FolderSync :size="17" aria-hidden="true" />用模板升级当前工程逻辑
          </button>
        </div>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.project-navigation-dialog .module-leave-actions { flex-wrap: wrap; }
.project-migration-description { grid-column: 1 / -1; margin: 0; color: var(--text-secondary); font-size: 0.8rem; line-height: 1.6; }
.project-migration-receipt { position: fixed; right: 20px; top: 72px; z-index: 1100; width: min(460px, calc(100vw - 40px)); display: grid; gap: 10px; padding: 18px; border: 1px solid var(--border-subtle); border-radius: 10px; box-shadow: var(--shadow-modal); font-size: 0.8rem; }
.project-migration-receipt code { overflow-wrap: anywhere; }
.project-migration-receipt button { justify-self: end; }
</style>
