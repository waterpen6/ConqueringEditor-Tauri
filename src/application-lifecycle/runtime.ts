import { getCurrentWindow } from "@tauri-apps/api/window";
import { invoke } from '@tauri-apps/api/core';
import { isTauriRuntime } from "../services/tauri-client";
import type {
  ApplicationWindowLifecycleRuntime,
  ApplicationWindowLifecycleUnlisten
} from "./contracts";

export class TauriApplicationWindowLifecycleRuntime
implements ApplicationWindowLifecycleRuntime {
  private registration: {
    handler: Parameters<ApplicationWindowLifecycleRuntime['listenCloseRequested']>[0];
    unlisten: ApplicationWindowLifecycleUnlisten;
  } | null = null;
  isAvailable(): boolean {
    return isTauriRuntime();
  }

  async listenCloseRequested(
    handler: Parameters<ApplicationWindowLifecycleRuntime["listenCloseRequested"]>[0]
  ): Promise<ApplicationWindowLifecycleUnlisten> {
    const unlisten = await getCurrentWindow().onCloseRequested((event) => {
      handler({ preventDefault: () => event.preventDefault() });
    });
    const registration = { handler, unlisten };
    this.registration = registration;
    return () => {
      if (this.registration === registration) this.registration = null;
      registration.unlisten();
    };
  }

  async destroyWindow(): Promise<void> {
    const registration = this.registration;
    
    
    await registration?.unlisten();
    try {
      await invoke<void>('close_saved_application_window');
    } catch (error) {
      if (registration && this.registration === registration) {
        registration.unlisten = await getCurrentWindow().onCloseRequested(event => {
          registration.handler({ preventDefault: () => event.preventDefault() });
        });
      }
      throw error;
    }
  }

  async minimizeWindow(): Promise<void> {
    await getCurrentWindow().minimize();
  }
}

export const tauriApplicationWindowLifecycleRuntime =
  new TauriApplicationWindowLifecycleRuntime();
