import { computed, ref } from "vue";
import { defineStore } from "pinia";
import { inspectMumuInstallation, isTauriRuntime } from "../services/tauri-client";


const STORAGE_KEY = "conquering-editor.simulation.mumu-installation.v1";

export const useMumuSettingsStore = defineStore("mumu-settings", () => {
  const installDirectory = ref(readDirectory());
  const configuring = ref(false);
  const error = ref("");
  const configured = computed(() => Boolean(installDirectory.value));

  async function configure(candidate: string): Promise<boolean> {
    if (configuring.value) return false;
    error.value = "";
    const path = normalizeDirectory(candidate);
    if (!path) { error.value = "MuMu 安装目录不能为空。"; return false; }
    if (!isTauriRuntime()) { error.value = "请在桌面端设置本机 MuMu 安装目录。"; return false; }
    configuring.value = true;
    try {
      await inspectMumuInstallation(path);
      localStorage.setItem(STORAGE_KEY, JSON.stringify({ version: 1, path }));
      installDirectory.value = path;
      return true;
    } catch (cause) {
      error.value = cause && typeof cause === "object" && "message" in cause
        ? String(cause.message) : String(cause);
      return false;
    } finally {
      configuring.value = false;
    }
  }

  return { installDirectory, configured, configuring, error, configure };
});

function normalizeDirectory(value: string): string {
  const path = value.trim();
  return /^[a-z]:[\\/]$/iu.test(path) ? path : path.replace(/[\\/]+$/u, "");
}

function readDirectory(): string {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    const value: unknown = raw ? JSON.parse(raw) : null;
    return value && typeof value === "object" && "version" in value && value.version === 1
      && "path" in value && typeof value.path === "string" ? normalizeDirectory(value.path) : "";
  } catch {
    return "";
  }
}
