import { getCurrentWindow } from "@tauri-apps/api/window";
import { appLogger } from "./app-logger";
import { isTauriRuntime } from "./tauri-client";

export type NativeWindowTheme = "light" | "dark";

let requestedTheme: NativeWindowTheme | null = null;
let appliedTheme: NativeWindowTheme | null = null;
let requestedBackgroundColor: string | null = null;
let appliedBackgroundColor: string | null = null;
let synchronizationActive = false;

export function syncNativeWindowTheme(
  theme: NativeWindowTheme,
  backgroundColor = ""
): void {
  if (!isTauriRuntime()) return;
  requestedTheme = theme;
  requestedBackgroundColor = backgroundColor.trim() || null;
  if (
    synchronizationActive
    || (
      appliedTheme === theme
      && appliedBackgroundColor === requestedBackgroundColor
    )
  ) return;
  synchronizationActive = true;
  void flushNativeWindowTheme();
}

async function flushNativeWindowTheme(): Promise<void> {
  let failedAppearance = "";
  try {
    while (
      requestedTheme !== null
      && (
        requestedTheme !== appliedTheme
        || requestedBackgroundColor !== appliedBackgroundColor
      )
    ) {
      const nextTheme = requestedTheme;
      const nextBackgroundColor = requestedBackgroundColor;
      const nextAppearance = appearanceKey(nextTheme, nextBackgroundColor);
      try {
        const window = getCurrentWindow();
        await window.setTheme(nextTheme);
        if (nextBackgroundColor) {
          await window.setBackgroundColor(nextBackgroundColor);
        }
        appliedTheme = nextTheme;
        appliedBackgroundColor = nextBackgroundColor;
      } catch (error) {
        failedAppearance = nextAppearance;
        appLogger.error("window.appearance", "同步原生窗口主题失败", error, {
          theme: nextTheme,
          backgroundColor: nextBackgroundColor
        });
        break;
      }
    }
  } finally {
    synchronizationActive = false;
    if (
      requestedTheme !== null
      && (
        requestedTheme !== appliedTheme
        || requestedBackgroundColor !== appliedBackgroundColor
      )
      && appearanceKey(requestedTheme, requestedBackgroundColor) !== failedAppearance
    ) {
      synchronizationActive = true;
      void flushNativeWindowTheme();
    }
  }
}

function appearanceKey(theme: NativeWindowTheme, backgroundColor: string | null): string {
  return `${theme}:${backgroundColor ?? ""}`;
}
