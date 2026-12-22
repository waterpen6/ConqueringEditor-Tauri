import { FolderOpen } from "@lucide/vue";
import { assetLibraryLocaleMessages } from "../../i18n/bundles/asset-library";
import { assetLibraryExporter } from "../../managed-resource-exporters";
import { defineCoreWorkspaceModule } from "./define-workspace-module";

export const assetLibraryModule = defineCoreWorkspaceModule({
  id: "asset-library",
  label: "素材库",
  labelKey: "module.asset-library.label",
  description: "统一图片、音效与音乐资源中心",
  descriptionKey: "module.asset-library.description",
  order: 82,
  icon: FolderOpen,
  workspace: () =>
    import("../../components/asset-library/AssetLibraryWorkspace.vue").then(
      (loaded) => loaded.default
    ),
  localeMessages: assetLibraryLocaleMessages,
  managedResourceExporters: [assetLibraryExporter],
  capabilities: [
    "workspace.asset-library",
    "managed-resource-exporters.asset-library-v1"
  ]
});
