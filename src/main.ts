import { createApp } from "vue";
import { createPinia } from "pinia";
import { appLogger } from "./services/app-logger";
import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/glass.css";
import "./styles/media-preview.css";
import "./styles/layout.css";
import "./styles/titlebar.css";
import "./styles/shell-overlays.css";
import "./styles/loading-overlay.css";
import "./styles/button-tooltip.css";
import "./styles/data-tables.css";
import "./styles/map-context-menu.css";
import "./styles/map-object-scale.css";
import "./styles/map-hierarchy.css";
import "./styles/scenario.css";
import "./styles/campaign.css";
import "./styles/events.css";
import "./styles/event-workflow.css";
import "./styles/countries.css";
import "./styles/diplomacy.css";
import "./styles/all-countries.css";
import "./styles/armies.css";
import "./styles/cards.css";
import "./styles/medals.css";
import "./styles/string-tables.css";
import "./styles/general-portraits.css";
import "./styles/asset-library.css";
import "./styles/asset-source-picker.css";
import "./styles/commander-definitions.css";
import "./styles/card-ui.css";
import "./styles/main-hud.css";
import "./styles/interface-screen-designer.css";
import "./styles/interface.css";
import "./styles/resource-dashboard.css";
import "./styles/event-popup.css";
import "./styles/settings.css";
import "./styles/performance.css";
import "./styles/workspace-headers.css";
import "./styles/scrollbars.css";
import "./styles/zen-mode.css";

appLogger.install();
void startApplication();

async function startApplication(): Promise<void> {
  try {
    const { default: App } = await import("./App.vue");
    appLogger.audit("lifecycle", "编辑器前端开始挂载", { runtime: "tauri" });
    createApp(App).use(createPinia()).mount("#app");
    appLogger.audit("lifecycle", "编辑器前端挂载完成");
  } catch (error) {
    appLogger.error("startup", "编辑器界面加载失败", error);
    void appLogger.flush();
    const root = document.getElementById("app");
    if (!root) return;
    const message = document.createElement("p");
    message.setAttribute("role", "alert");
    message.textContent = "编辑器界面加载失败，错误已记录到应用日志。请重新加载。";
    const retry = document.createElement("button");
    retry.type = "button";
    retry.className = "button";
    retry.textContent = "重新加载";
    retry.addEventListener("click", () => window.location.reload());
    root.replaceChildren(message, retry);
  }
}
