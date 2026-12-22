<script setup lang="ts">
import { ref, watch } from "vue";
import { FolderOpen, MonitorSmartphone } from "@lucide/vue";
import { selectLocalDirectory } from "../../services/native-dialog";
import { useMumuSettingsStore } from "../../stores/mumu-settings";

const settings = useMumuSettingsStore();
const draft = ref(settings.installDirectory);
const feedback = ref("");
const pickerError = ref("");
watch(() => settings.installDirectory, value => { draft.value = value; });

async function browse(): Promise<void> {
  pickerError.value = "";
  try {
    const selected = await selectLocalDirectory("选择 MuMu 安装目录");
    if (selected) { draft.value = selected; await save(); }
  } catch (cause) {
    pickerError.value = cause instanceof Error ? cause.message : String(cause);
  }
}
async function save(): Promise<void> {
  feedback.value = "";
  pickerError.value = "";
  if (await settings.configure(draft.value)) feedback.value = "已保存，APK 安装和沙盘推演将共用此目录。";
}
</script>

<template>
  <section class="settings-section" aria-labelledby="settings-mumu-title">
    <div class="settings-section-heading">
      <MonitorSmartphone :size="20" aria-hidden="true" />
      <div>
        <h2 id="settings-mumu-title">MuMu 安装目录</h2>
        <p>APK 安装和沙盘推演默认使用此目录，支持新版 MuMu 的 Android 12 / 15 实例。</p>
      </div>
    </div>
    <form class="mumu-settings-path" @submit.prevent="save">
      <label for="settings-mumu-directory">安装目录</label>
      <input id="settings-mumu-directory" v-model="draft" type="text" spellcheck="false"
        placeholder="C:\Program Files\MuMuPlayer" :disabled="settings.configuring"
        :aria-invalid="Boolean(settings.error || pickerError)"
        aria-describedby="settings-mumu-feedback" />
      <button class="button button--quiet" type="button" :disabled="settings.configuring" @click="browse">
        <FolderOpen :size="17" aria-hidden="true" />选择目录
      </button>
      <button class="button button--quiet" type="submit" :disabled="settings.configuring || !draft.trim()">
        {{ settings.configuring ? '正在检查…' : '保存目录' }}
      </button>
    </form>
    <p id="settings-mumu-feedback" :role="settings.error || pickerError ? 'alert' : 'status'">
      {{ pickerError || settings.error || feedback || (settings.configured ? settings.installDirectory : '尚未设置，可选择 MuMuPlayer 安装文件夹。') }}
    </p>
  </section>
</template>

<style scoped>
.mumu-settings-path { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
.mumu-settings-path input { flex: 1 1 260px; min-width: 0; padding: 8px; color: var(--text-primary); background: var(--surface-inset); border: 1px solid var(--border-subtle); border-radius: 4px; }
.mumu-settings-path input:focus-visible { outline: 2px solid var(--accent-strong); outline-offset: 2px; }
p[role] { overflow-wrap: anywhere; color: var(--text-secondary); }
p[role="alert"] { color: var(--danger); }
</style>
