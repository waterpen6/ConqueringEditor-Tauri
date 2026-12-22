<script setup lang="ts">
import { computed, onScopeDispose, ref, watch } from "vue";
import { Download, FolderOpen, GitBranch, KeyRound, PackageCheck, RefreshCw, RotateCcw, Upload } from "@lucide/vue";
import { open, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { useWorkspaceStore } from "../../stores/workspace";
import { useBuildEnvironmentStore } from "../../stores/build-environment";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import { commandErrorText } from "../../i18n/command-error";
import { manageModRelease, type ModReleaseAction, type ModReleaseView } from "../../services/mod-release";
import { isTauriRuntime } from "../../services/tauri-client";
import ConfirmDialog from "../ui/ConfirmDialog.vue";

const workspace = useWorkspaceStore();
const environment = useBuildEnvironmentStore();
const release = ref<ModReleaseView | null>(null);
const busy = ref(false);
const activeAction = ref<ModReleaseAction["action"] | null>(null);
const error = ref("");
const status = ref("");
const versionName = ref("1.0.0");
const nextVersionCode = ref<number | string>(1);
const dialog = ref<"fork" | "backup" | "restore" | "adopt" | null>(null);
const password = ref("");
const passwordRepeat = ref("");
const filePath = ref("");
const legacyPackage = ref("");
const legacyAlias = ref("");
const legacyKeyPassword = ref("");
let generation = 0;
let disposed = false;
const blocked = computed(() => busy.value || Boolean(workspace.busyAction));
const fieldsDisabled = computed(() => Boolean(workspace.busyAction)
  || (busy.value && activeAction.value !== "update" && activeAction.value !== "inspect"));
const dirty = computed(() => Boolean(release.value && !release.value.recordError && (
  versionName.value !== release.value.versionName || Number(nextVersionCode.value) !== release.value.nextVersionCode
)));
const validVersion = computed(() => Boolean(versionName.value.trim()) && versionName.value.length <= 128
  && !/[\u0000-\u001f\u007f&<>"'\\]/u.test(versionName.value)
  && Number.isInteger(Number(nextVersionCode.value))
  && Number(nextVersionCode.value) >= (release.value?.nextVersionCode ?? 1)
  && Number(nextVersionCode.value) <= 2_100_000_000);
const signingLabel = computed(() => ({ pending: "首次构建时生成", ready: "固定签名已就绪", missingOrChanged: "签名缺失或已变化，必须恢复" })[release.value?.signingStatus ?? "pending"]);
const dialogTitle = computed(() => ({ fork: "创建独立分支 MOD", backup: "备份发布身份与签名", restore: "恢复发布身份与签名", adopt: "接续旧 MOD" })[dialog.value ?? "fork"]);
const dialogDescription = computed(() => ({
  fork: "当前工程将切换为新身份、新包名和新签名，不继承原 MOD 的应用数据。不会复制工程文件；原身份和密钥将保留。",
  backup: "备份包含永久身份、版本记录和密码加密的私钥，不包含游戏存档。请妥善保管文件和密码。",
  restore: "恢复原发布身份。恢复后请核对下一版本代码大于所有已分发版本；旧备份无法知道后来发布过的版本。",
  adopt: "填写旧 APK 的完整包名和更大的版本代码，导入其原签名私钥。所选密钥必须与已安装 APK 一致，否则无法覆盖更新。"
})[dialog.value ?? "fork"]);
const confirmValid = computed(() => {
  if (dialog.value === "backup") return /^[\x20-\x7e]{12,256}$/u.test(password.value) && password.value === passwordRepeat.value;
  if (dialog.value === "restore") return Boolean(password.value && filePath.value);
  if (dialog.value === "adopt") return validVersion.value && Boolean(legacyPackage.value.trim() && legacyAlias.value.trim() && filePath.value && password.value);
  return true;
});

function resetDraft(): void {
  versionName.value = release.value?.versionName ?? "1.0.0";
  nextVersionCode.value = release.value?.nextVersionCode ?? 1;
}

async function execute(change: ModReleaseAction): Promise<boolean> {
  const summary = workspace.summary;
  if (!summary || blocked.value || !isTauriRuntime()) return false;
  const token = ++generation;
  const snapshot = { versionName: versionName.value, nextVersionCode: nextVersionCode.value };
  busy.value = true;
  activeAction.value = change.action;
  error.value = "";
  try {
    const result = await manageModRelease(summary.revision, summary.rootPath, release.value?.etag ?? "", environment.selectedRootPath || null, change);
    if (disposed || token !== generation || workspace.summary?.rootPath !== summary.rootPath) return false;
    release.value = result;
    if (versionName.value === snapshot.versionName && nextVersionCode.value === snapshot.nextVersionCode) resetDraft();
    status.value = result.backupPath ? `备份已保存：${result.backupPath}`
      : change.action === "inspect" || change.action === "update" ? "" : "已保存到工程发布档案";
    return true;
  } catch (cause) {
    if (!disposed && token === generation) error.value = commandErrorText(cause);
    return false;
  } finally {
    if (token === generation) { busy.value = false; activeAction.value = null; }
  }
}

async function persist(): Promise<boolean> {
  if (!validVersion.value || !release.value) throw new Error("发布版本设置不合法");
  const ok = await execute({ action: "update", versionName: versionName.value.trim(), nextVersionCode: Number(nextVersionCode.value),
    reviewedContent: null });
  if (!ok) throw new Error(error.value || "发布设置未保存");
  return true;
}

async function saveSettings(): Promise<void> { try { await persist(); } catch {   } }

async function discardDraft(): Promise<void> {
  resetDraft();
  await execute({ action: "inspect" });
}

function showDialog(value: NonNullable<typeof dialog.value>): void {
  error.value = "";
  password.value = "";
  passwordRepeat.value = "";
  legacyKeyPassword.value = "";
  filePath.value = "";
  dialog.value = value;
}

function closeDialog(): void {
  if (busy.value) return;
  if (dialog.value === "adopt") resetDraft();
  dialog.value = null;
  password.value = "";
  passwordRepeat.value = "";
  legacyKeyPassword.value = "";
}

async function selectFile(): Promise<void> {
  const selectedRoot = workspace.summary?.rootPath;
  const selectedDialog = dialog.value;
  try {
    const result = await open({ multiple: false, directory: false, filters: dialog.value === "restore"
      ? [{ name: "MOD 发布备份", extensions: ["modrelease"] }]
      : [{ name: "签名密钥", extensions: ["jks", "keystore", "p12", "pfx"] }] });
    if (typeof result === "string" && workspace.summary?.rootPath === selectedRoot && dialog.value === selectedDialog) filePath.value = result;
  } catch (cause) { error.value = commandErrorText(cause); }
}

async function confirm(): Promise<void> {
  if (!confirmValid.value || blocked.value || !dialog.value) return;
  const selectedRoot = workspace.summary?.rootPath;
  const selectedIdentity = release.value?.etag;
  let change: ModReleaseAction;
  if (dialog.value === "backup") {
    try {
      const path = await saveDialog({ defaultPath: `mod-${release.value?.modId}-${release.value?.nextVersionCode}.modrelease`, filters: [{ name: "MOD 发布备份", extensions: ["modrelease"] }] });
      if (!path) return;
      if (workspace.summary?.rootPath !== selectedRoot || release.value?.etag !== selectedIdentity || dialog.value !== "backup") return;
      change = { action: "backup", path, password: password.value };
    } catch (cause) { error.value = commandErrorText(cause); return; }
  } else if (dialog.value === "restore") {
    change = { action: "restore", path: filePath.value, password: password.value };
  } else if (dialog.value === "adopt") {
    change = { action: "adopt", packageName: legacyPackage.value.trim(), versionName: versionName.value.trim(),
      nextVersionCode: Number(nextVersionCode.value), keystorePath: filePath.value, alias: legacyAlias.value.trim(),
      storePassword: password.value, keyPassword: legacyKeyPassword.value || password.value };
  } else { change = { action: dialog.value }; }
  if (await execute(change)) closeDialog();
}

useWorkspaceLeaveGuard({ id: "interface.mod-release-draft", moduleId: "interface", label: "MOD 发布设置",
  description: "发布版本设置尚未保存", isBlocking: () => dirty.value, save: persist, discard: resetDraft,
  saveWhileEditing: true, canSave: () => validVersion.value && !blocked.value && !dialog.value });

watch(() => workspace.summary?.rootPath, () => {
  generation++;
  busy.value = false;
  release.value = null;
  status.value = "";
  closeDialog();
  resetDraft();
  void execute({ action: "inspect" });
}, { immediate: true });
watch(() => workspace.busyAction, (current, previous) => {
  if (!current && previous && !dirty.value && (!release.value || previous.includes("build"))) {
    void execute({ action: "inspect" });
  }
});
onScopeDispose(() => { disposed = true; generation++; password.value = ""; legacyKeyPassword.value = ""; });
</script>

<template>
  <section class="interface-resource-pane mod-release" :aria-busy="busy">
    <header class="interface-pane-header is-compact">
      <span class="interface-pane-icon" aria-hidden="true"><PackageCheck :size="20" /></span>
      <h2>MOD 应用与发布设置</h2>
      <button class="icon-button" type="button" title="刷新发布档案" aria-label="刷新发布档案" :disabled="blocked || dirty" @click="execute({ action: 'inspect' })"><RefreshCw :size="17" /></button>
    </header>
    <p v-if="error && !dialog" class="interface-field-error" role="alert">{{ error }}</p>
    <p v-if="!release && busy" role="status">正在读取发布档案</p>
    <template v-if="release">
      <p v-if="release.recordError" class="interface-field-error" role="alert">{{ release.recordError }}</p>
      <div v-if="!release.modId" class="mod-release-actions">
        <button v-if="!release.recordError" class="button" :disabled="blocked" @click="showDialog('adopt')"><KeyRound :size="16" />接续旧 MOD</button>
        <button class="button" :disabled="blocked" @click="showDialog('restore')"><Upload :size="16" />从发布备份恢复</button>
      </div>
      <template v-if="!release.recordError">
        <dl class="mod-release-identity">
          <dt>永久 MOD ID</dt><dd>{{ release.modId ?? '待首次构建' }}</dd>
          <dt>实际 APK 包名</dt><dd>{{ release.applicationId ?? '待首次构建' }}</dd>
          <dt>开发状态</dt><dd>{{ release.modId ? '继续开发原 MOD' : '新 MOD' }}</dd>
          <dt>发布签名</dt><dd :class="{ 'interface-field-error': release.signingStatus === 'missingOrChanged' }">{{ signingLabel }}</dd>
          <dt>证书 SHA-256</dt><dd>{{ release.certificateSha256 ?? '尚未生成' }}</dd>
          <dt>最近成功构建版本</dt><dd>{{ release.lastVersionCode ?? '尚未构建' }}</dd>
        </dl>
        <form class="mod-release-form" @submit.prevent="saveSettings">
          <label class="field">版本名称
            <input v-model="versionName" maxlength="128" :disabled="fieldsDisabled" required autocomplete="off" />
          </label>
          <label class="field">下一次构建版本代码
            <input v-model="nextVersionCode" type="number" :min="release.nextVersionCode" :max="2_100_000_000" step="1" :disabled="fieldsDisabled" required />
          </label>
          <p v-if="!validVersion" class="interface-field-error" role="alert">版本名称无效，或下一版本代码低于已预留值、超出 Android 上限。</p>
          <div class="mod-release-actions">
            <button class="icon-button" type="button" title="放弃未保存修改并重新读取" aria-label="放弃未保存修改并重新读取" :disabled="blocked || !dirty" @click="discardDraft"><RotateCcw :size="17" /></button>
          </div>
        </form>
        <div v-if="release.modId" class="mod-release-actions">
          <button class="button" :disabled="blocked || dirty || release.signingStatus !== 'ready'" @click="showDialog('backup')"><Download :size="16" />备份身份与签名</button>
          <button class="button" :disabled="blocked || dirty" @click="showDialog('restore')"><Upload :size="16" />恢复签名备份</button>
          <button class="button" :disabled="blocked || dirty" @click="showDialog('fork')"><GitBranch :size="16" />创建独立分支 MOD</button>
        </div>
      </template>
    </template>
    <p v-if="status" class="mod-release-status" role="status">{{ status }}</p>
  </section>
  <ConfirmDialog v-if="dialog" :title="dialogTitle" :description="dialogDescription" :busy="busy" :danger="dialog === 'fork'"
    :confirm-disabled="!confirmValid || Boolean(workspace.busyAction)" @confirm="confirm" @close="closeDialog">
    <div class="mod-release-dialog-fields">
      <template v-if="dialog === 'adopt'">
        <label class="field">旧 APK 完整包名<input v-model="legacyPackage" :disabled="busy" autocomplete="off" /></label>
        <label class="field">版本名称<input v-model="versionName" :disabled="busy" maxlength="128" /></label>
        <label class="field">下一版本代码（大于所有已发布版本）<input v-model="nextVersionCode" type="number" min="1" max="2100000000" step="1" :disabled="busy" /></label>
        <label class="field">原密钥别名<input v-model="legacyAlias" :disabled="busy" autocomplete="off" /></label>
      </template>
      <template v-if="dialog === 'restore' || dialog === 'adopt'">
        <button class="button" :disabled="busy" @click="selectFile"><FolderOpen :size="16" />{{ dialog === 'restore' ? '选择发布备份' : '选择原签名密钥' }}</button>
        <output class="mod-release-path">{{ filePath || '未选择文件' }}</output>
      </template>
      <label v-if="dialog === 'backup' || dialog === 'restore' || dialog === 'adopt'" class="field">
        {{ dialog === 'adopt' ? '密钥库密码' : dialog === 'backup' ? '备份密码（至少 12 位英文、数字或符号）' : '备份密码' }}
        <input v-model="password" type="password" maxlength="256" :disabled="busy" autocomplete="new-password" />
      </label>
      <label v-if="dialog === 'backup'" class="field">再次输入备份密码<input v-model="passwordRepeat" type="password" maxlength="256" :disabled="busy" autocomplete="new-password" /></label>
      <label v-if="dialog === 'adopt'" class="field">私钥密码（留空则使用密钥库密码）<input v-model="legacyKeyPassword" type="password" maxlength="256" :disabled="busy" autocomplete="new-password" /></label>
      <p v-if="error" class="interface-field-error" role="alert">{{ error }}</p>
    </div>
  </ConfirmDialog>
</template>

<style scoped>
.mod-release { min-width: 0; }
.mod-release > :not(header) { margin: 16px; }
.mod-release-identity { display: grid; grid-template-columns: minmax(130px, auto) minmax(0, 1fr); gap: 12px 20px; }
.mod-release-identity dt { color: var(--text-secondary); }
.mod-release-identity dd { margin: 0; overflow-wrap: anywhere; font-family: var(--font-mono, monospace); }
.mod-release-form { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 16px; }
.mod-release-form > .mod-release-actions, .mod-release-form > p { grid-column: 1 / -1; }
.mod-release-actions { display: flex; flex-wrap: wrap; gap: 10px; }
.mod-release-actions .button { white-space: normal; }
.mod-release-dialog-fields { display: grid; gap: 12px; min-width: 0; }
.mod-release-path, .mod-release-status { overflow-wrap: anywhere; }
.mod-release input:not([type=checkbox]), .mod-release-dialog-fields input { width: 100%; min-width: 0; box-sizing: border-box; }
@media (max-width: 600px) {
  .mod-release-form { grid-template-columns: minmax(0, 1fr); }
  .mod-release-identity { grid-template-columns: minmax(0, 1fr); gap: 6px; }
  .mod-release-identity dd { margin-bottom: 10px; }
}
</style>
