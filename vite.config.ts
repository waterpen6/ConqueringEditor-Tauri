import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import { createChunkBudgetPlugin } from "./scripts/vite-chunk-policy.mjs";

const DEV_WATCH_IGNORES = [
  "**/.git/**",
  "**/node_modules/**",
  "**/src-tauri/**",
  "**/.codex_tmp/**",
  "**/.playwright-cli/**",
  "**/output/**",
  "**/.codegraph/**",
  "**/dist/**",
  "**/coverage/**",
  "**/.vite/**",
  "**/.tauri/**",
  "**/target/**",
  "**/user-data/**",
  "**/apk-output/**",
  "**/.conquering-editor-directory-transactions/**",
  "**/*.trace",
  "**/*.network"
] as const;

const SCENARIO_I18N_BUNDLES = new Set([
  "battle-entry-atlases",
  "campaign-dialogues",
  "campaign-presentation",
  "diplomacy",
  "events",
  "map",
  "map-presentation",
  "map-tools",
  "resource-dashboard",
  "scenario",
  "scenario-area-brush",
  "scenario-maintenance",
  "scenario-runtime-identity",
  "scenario-tax",
  "scenario-world-wrap"
]);

const DEFINITION_I18N_BUNDLES = new Set([
  "all-countries",
  "armies",
  "asset-library",
  "card-ui",
  "cards",
  "commander-definitions",
  "countries",
  "general-portraits",
  "interface",
  "main-hud",
  "medals",
  "string-tables"
]);

const EDITOR_REGISTRY_CHUNKS = [
  ["/src/modules/", "editor-modules"],
  ["/src/commands/", "editor-commands"],
  ["/src/scenario-editors/", "scenario-editors"],
  ["/src/event-nodes/", "event-registries"],
  ["/src/event-assets/", "event-registries"],
  ["/src/event-popup/", "event-registries"],
  ["/src/country-fields/", "definition-registries"],
  ["/src/army-fields/", "definition-registries"],
  ["/src/card-fields/", "definition-registries"],
  ["/src/interface-panels/", "interface-registries"],
  ["/src/managed-resource-exporters/", "managed-resource-exporters"],
  ["/src/shell-contributions/", "shell-contributions"]
] as const;

export default defineConfig({
  plugins: [vue(), createChunkBudgetPlugin()],
  clearScreen: false,
  server: {
    strictPort: true,
    watch: {
      ignored: [...DEV_WATCH_IGNORES],
      followSymlinks: false
    }
  },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  worker: { rollupOptions: { output: { inlineDynamicImports: true } } },
  build: {
    target: "es2022",
    sourcemap: true,
    chunkSizeWarningLimit: 500,
    rollupOptions: {
      output: {
        manualChunks(id) {
          const normalizedId = id.replaceAll("\\", "/");
          const sharedMapPackage = /\/WC2-Map-Editor\/packages\/(domain|i18n|project|native-import|render-primitives|runtime-assets|wc2-codec|validation)\//.exec(normalizedId)?.[1];
          if (sharedMapPackage) return `map-compatibility-${sharedMapPackage}`;
          if (normalizedId.includes('/node_modules/jszip/')) return 'map-compatibility-zip';
          if (normalizedId.endsWith('/src/stores/workspace/deployment-actions.ts')) return 'workspace-deployment';
          if (normalizedId.includes('/src/features/build/')) return 'build-diagnostics';
          if (normalizedId.includes('/src/workspace-leave-guards/')) return 'workspace-drafts';
          if (["tauri-client", "app-logger", "native-path"].some(name => normalizedId.endsWith(`/src/services/${name}.ts`))) {
            return "workspace-client";
          }
          if (normalizedId.includes("/node_modules/@vue/") || normalizedId.includes("/node_modules/pinia/")) {
            return "vue-vendor";
          }
          if (normalizedId.includes("/node_modules/@tauri-apps/")) {
            return "tauri-vendor";
          }
          if (normalizedId.includes("/node_modules/@lucide/vue/")) {
            return "icons-vendor";
          }
          if (normalizedId.includes("/node_modules/tslib/")) {
            return "js-runtime-vendor";
          }
          if (normalizedId.endsWith('/src/services/viewport-patch.ts')) return 'map-data';
          if (normalizedId.endsWith("/src/rendering/flag-placement.ts")
            || normalizedId.endsWith('/src/rendering/game-scene-render-plan.ts')
            || normalizedId.endsWith('/src/rendering/viewport-overlays.ts')
            || normalizedId.endsWith('/src/rendering/image-content-bounds.ts')) {
            return "map-placement";
          }
          if ((normalizedId.includes('/src/features/gameplay/') && !normalizedId.endsWith('/victory-display.ts'))
            || normalizedId.endsWith('/src/features/cards/resource-costs.ts')
            || normalizedId.endsWith('/src/types/gameplay-rules.ts')) {
            return 'gameplay-model';
          }
          if (normalizedId.endsWith("/src/i18n/contracts.ts")) {
            return "editor-i18n-contracts";
          }
          if (
            normalizedId.endsWith("/src/i18n/index.ts")
            || normalizedId.endsWith("/src/i18n/registry.ts")
            || normalizedId.endsWith("/src/i18n/core-locales.ts")
            || normalizedId.endsWith("/src/i18n/bundles/deployment.ts")
            || normalizedId.endsWith("/src/i18n/bundles/viewport.ts")
          ) {
            return "editor-i18n-runtime";
          }
          if (normalizedId.includes("/src/i18n/")) {
            const bundleName = normalizedId.match(/\/src\/i18n\/bundles\/([^/]+)\.ts$/)?.[1];
            if (bundleName && SCENARIO_I18N_BUNDLES.has(bundleName)) {
              return "editor-i18n-scenario";
            }
            if (bundleName && DEFINITION_I18N_BUNDLES.has(bundleName)) {
              return "editor-i18n-definitions";
            }
            return "editor-i18n-system";
          }
          for (const [path, chunk] of EDITOR_REGISTRY_CHUNKS) {
            if (normalizedId.includes(path)) return chunk;
          }
          return undefined;
        }
      }
    }
  }
});
