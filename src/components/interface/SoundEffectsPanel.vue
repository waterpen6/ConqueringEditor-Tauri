<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { RefreshCw, Square, Volume2, Search } from "@lucide/vue";
import { selectAssetSource } from "../../services/asset-source-picker";
import { requestAudioPreview } from "../../services/audio-playback";
import { useWorkspaceStore } from "../../stores/workspace";
import ManagedAudioPreviewSource from "../common/ManagedAudioPreviewSource.vue";
import { errorText } from "./resource-presenters";

const emit = defineEmits<{ error: [message: string] }>();
const workspace = useWorkspaceStore();
const resources = computed(() => workspace.managedResources.filter(item => item.kind === "sound-effects"));
const resourceIdFor = (name: string) => resources.value.find(item => item.fileNames.includes(name))?.resourceId;
const search = ref("");
const selected = ref<string | null>(null);
const playRequest = ref(0);
const preview = ref<InstanceType<typeof ManagedAudioPreviewSource> | null>(null);
const labels: Readonly<Record<string, string>> = {
  "after_war.wav": "战后结算", "btn.wav": "按钮点击", "buff.wav": "增益效果",
  "build.wav": "建造", "buy.wav": "购买", "cancel.wav": "取消",
  "cannon.wav": "火炮", "card_interface.wav": "卡片界面", "celebrate.wav": "庆祝",
  "commander_lvup.wav": "指挥官升级", "draft.wav": "征兵", "exp.wav": "爆炸",
  "fire.wav": "开火", "gas.wav": "毒气", "lvup.wav": "升级",
  "machine_gun.wav": "机枪", "main_interface.wav": "主界面", "move.wav": "移动",
  "naval_gun.wav": "舰炮", "occupy.wav": "占领", "pop.wav": "弹窗",
  "rocket.wav": "火箭炮", "select.wav": "选择", "ship.wav": "舰船",
  "strike.wav": "打击", "supply.wav": "补给", "unlocked.wav": "解锁", "defeat_music.mp3": "失败结算音乐"
};
const files = computed(() => resources.value.flatMap(item => item.fileNames).sort());
const visibleFiles = computed(() => {
  const query = search.value.trim().toLowerCase();
  return files.value.filter(name => `${name} ${label(name)}`.toLowerCase().includes(query));
});
const request = computed(() => selected.value && resourceIdFor(selected.value)
  ? { resourceId: resourceIdFor(selected.value)!, selector: { fileName: selected.value } } : null);
function label(name: string): string { return labels[name.toLowerCase()] ?? name; }
watch(() => workspace.summary?.rootPath, () => { selected.value = null; playRequest.value = 0; });
watch(files, names => { if (selected.value && !names.includes(selected.value)) selected.value = null; });
function play(name: string): void {
  if (selected.value === name && preview.value?.active) {
    preview.value.stop();
    return;
  }
  selected.value = name;
  playRequest.value = requestAudioPreview();
}
function isPreviewActive(name: string): boolean {
  return selected.value === name && Boolean(preview.value?.active);
}
async function replace(name: string): Promise<void> {
  const project = workspace.summary?.rootPath;
  const session = workspace.projectSessionGeneration;
  const resourceId = resourceIdFor(name);
  if (!project || !resourceId || workspace.busyAction) return;
  emit("error", "");
  try {
    const sourcePath = await selectAssetSource({ title: `替换${label(name)}`, filterName: "音频文件（自动转换格式）",
      extensions: ["wav", "mp3", "flac", "ogg", "oga", "opus", "m4a", "aac", "wma", "aif", "aiff", "amr", "ape", "wv", "tta", "caf", "ac3", "au"],
      libraryKinds: ["sound", "music"], importKind: "sound", persistLocal: false });
    if (!sourcePath || workspace.summary?.rootPath !== project || workspace.projectSessionGeneration !== session) return;
    if (!await workspace.putSoundEffect(name, sourcePath, resourceId)) emit("error", workspace.interfaceEditError || "声音替换未完成，原文件已保留。");
  } catch (cause) { emit("error", errorText(cause)); }
}
</script>

<template>
  <section class="interface-resource-pane interface-music-pane sound-effects-pane" aria-label="游戏特效声音">
    <header class="interface-pane-header">
      <span class="interface-pane-icon" aria-hidden="true"><Volume2 :size="20" /></span>
      <div>
        <h2>游戏特效声音</h2>
        <p>管理战斗、界面和结算声音，点击试听，再次点击停止。替换支持 WAV、MP3、FLAC、OGG、M4A 等常见音频，自动转换为游戏所需格式并保留原文件名。四首战斗背景音乐在上方设置。</p>
      </div>
      <span class="interface-state-badge">{{ files.length }} 个音效</span>
    </header>
    <div class="interface-music-toolbar">
      <label class="workspace-search sound-effects-search">
        <Search :size="16" aria-hidden="true" />
        <input v-model="search" type="search" placeholder="搜索声音或文件名" aria-label="搜索游戏特效声音" />
      </label>
    </div>
    <section v-if="selected" class="interface-audio-preview" aria-label="音效试听">
      <header><div><span>音效试听</span><strong>{{ label(selected) }} · {{ selected }}</strong></div></header>
      <ManagedAudioPreviewSource
        ref="preview"
        :key="workspace.projectSessionGeneration"
        :request="request" :revision="workspace.summary?.revision" :play-request="playRequest"
        :label="`试听${label(selected)}`" loading-label="正在读取音效"
        unavailable-label="音效暂不可用" error-label="无法播放音效"
      />
    </section>
    <ul class="interface-slot-list interface-music-list">
      <li v-for="name in visibleFiles" :key="name">
        <span class="interface-track-index" aria-hidden="true"><Volume2 :size="17" /></span>
        <div class="interface-slot-copy"><strong>{{ label(name) }}</strong><small>{{ name }}</small></div>
        <div class="interface-music-actions">
          <button class="interface-slot-action" type="button" :class="{ 'is-active': isPreviewActive(name) }"
            :aria-pressed="isPreviewActive(name)"
            :aria-label="`${isPreviewActive(name) ? '停止试听' : '试听'}${label(name)}`"
            :title="`${isPreviewActive(name) ? '停止试听' : '试听'}${label(name)}`" @click="play(name)">
            <Square v-if="isPreviewActive(name)" :size="17" aria-hidden="true" />
            <Volume2 v-else :size="17" aria-hidden="true" />
          </button>
          <button class="interface-slot-action" type="button" :disabled="Boolean(workspace.busyAction)"
            :aria-label="`替换${label(name)}`" :title="`替换${label(name)}`" @click="replace(name)">
            <RefreshCw :size="17" aria-hidden="true" />
          </button>
        </div>
      </li>
    </ul>
    <p v-if="!visibleFiles.length" class="sound-effects-empty" role="status">
      {{ !resources.length ? '当前音效资源暂不可用，请查看工程加载提示。' : files.length ? '没有匹配的音效。' : '当前工程没有特效或结算声音。' }}
    </p>
  </section>
</template>

<style scoped>
.sound-effects-pane { margin-top: 18px; }
.sound-effects-search { min-width: 0; width: min(100%, 360px); font-size: 0.8125rem; font-weight: 400; }
.sound-effects-search:focus-within { border-color: var(--accent); box-shadow: 0 0 0 3px var(--focus-ring); }
.sound-effects-search > svg { flex: 0 0 auto; }
.sound-effects-search input { min-height: 40px; }
.sound-effects-search input::placeholder { color: var(--text-muted); }
.interface-slot-copy { min-width: 0; overflow-wrap: anywhere; }
.interface-slot-copy small { display: block; margin-top: 4px; }
.sound-effects-empty { padding: 16px; }
</style>
