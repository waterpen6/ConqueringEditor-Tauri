import { Archive, FolderInput, Images } from "@lucide/vue";
import {
  LOCALE_MESSAGE_BUNDLE_API_VERSION,
  type LocaleMessageBundleContribution
} from "../i18n/contracts";
import {
  ARTIFACT_IMPORTER_API_VERSION,
  type ArtifactImporterContribution
} from "./contracts";

function importerMessages(
  id: string,
  zhCN: Record<string, string>,
  enUS: Record<string, string>
): readonly LocaleMessageBundleContribution[] {
  return [
    {
      apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
      id: `${id}-messages`,
      locale: "zh-CN",
      namespace: id,
      messages: zhCN
    },
    {
      apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
      id: `${id}-messages`,
      locale: "en-US",
      namespace: id,
      messages: enUS
    }
  ];
}

const verifiedId = "core-shell.verified-artifact";
const nativeSourceId = "core-shell.native-source";
const battleEntryCandidatesId = "core-shell.battle-entry-candidates";

export const coreArtifactImporters: readonly ArtifactImporterContribution[] = [
  {
    apiVersion: ARTIFACT_IMPORTER_API_VERSION,
    id: verifiedId,
    formatHint: "auto",
    sourceKinds: ["file"],
    fileExtensions: ["zip", "wc2map", "xml"],
    label: "地图与工程文件",
    labelKey: `${verifiedId}.label`,
    description: "导入地图包、编辑工程、剧本或事件 XML。",
    descriptionKey: `${verifiedId}.description`,
    pathLabel: "资源路径",
    pathLabelKey: `${verifiedId}.path`,
    placeholder: "F:\\...\\map-package.zip、project.wc2map 或 scenario_events.xml",
    placeholderKey: `${verifiedId}.placeholder`,
    actionLabel: "选择并导入",
    actionLabelKey: `${verifiedId}.action`,
    filePickerLabel: "选择地图或工程文件",
    filePickerLabelKey: `${verifiedId}.picker-file`,
    filterLabel: "地图包、WC2 工程或 XML",
    filterLabelKey: `${verifiedId}.filter`,
    order: 10,
    icon: Archive,
    localeMessages: importerMessages(
      verifiedId,
      {
        [`${verifiedId}.label`]: "地图与工程文件",
        [`${verifiedId}.description`]: "选择地图包、WC2 工程、剧本或事件 XML，导入后即可编辑。",
        [`${verifiedId}.path`]: "资源路径",
        [`${verifiedId}.placeholder`]: "F:\\...\\map-package.zip、project.wc2map 或 scenario_events.xml",
        [`${verifiedId}.action`]: "选择并导入",
        [`${verifiedId}.picker-file`]: "选择地图或工程文件",
        [`${verifiedId}.filter`]: "地图包、WC2 工程或 XML"
      },
      {
        [`${verifiedId}.label`]: "Packaged artifact",
        [`${verifiedId}.description`]: "Import a versioned native v1-v4 package, .wc2map v1-v8 project, scenario XML, or event XML.",
        [`${verifiedId}.path`]: "Resource path",
        [`${verifiedId}.placeholder`]: "F:\\...\\map-package.zip, project.wc2map, or scenario_events.xml",
        [`${verifiedId}.action`]: "Import into working copy",
        [`${verifiedId}.picker-file`]: "Select packaged artifact",
        [`${verifiedId}.filter`]: "Map package, WC2 project, or XML"
      }
    )
  },
  {
    apiVersion: ARTIFACT_IMPORTER_API_VERSION,
    id: nativeSourceId,
    formatHint: "native-source",
    sourceKinds: ["directory", "file"],
    fileExtensions: ["apk", "zip", "bin", "raw", "xml", "png", "webp", "pkm"],
    label: "原版 / MOD 资源",
    labelKey: `${nativeSourceId}.label`,
    description: "扫描 APK、资源目录、游戏工程、MOD ZIP 或散文件，并转换为可编辑地图包。",
    descriptionKey: `${nativeSourceId}.description`,
    pathLabel: "资源入口",
    pathLabelKey: `${nativeSourceId}.path`,
    placeholder: "F:\\...\\mod.apk、游戏工程、assets 或 area1.bin",
    placeholderKey: `${nativeSourceId}.placeholder`,
    actionLabel: "检查并转换",
    actionLabelKey: `${nativeSourceId}.action`,
    filePickerLabel: "选择 APK、MOD ZIP 或原生散文件",
    filePickerLabelKey: `${nativeSourceId}.picker-file`,
    directoryPickerLabel: "选择原生资源目录",
    directoryPickerLabelKey: `${nativeSourceId}.picker-directory`,
    filterLabel: "APK、MOD ZIP 或原生地图资源",
    filterLabelKey: `${nativeSourceId}.filter`,
    order: 20,
    icon: FolderInput,
    localeMessages: importerMessages(
      nativeSourceId,
      {
        [`${nativeSourceId}.label`]: "原版 / MOD 资源",
        [`${nativeSourceId}.description`]: "扫描 APK、游戏工程、assets、MOD ZIP 或散文件；无法无损写回的能力会明确阻断。",
        [`${nativeSourceId}.path`]: "资源入口",
        [`${nativeSourceId}.placeholder`]: "F:\\...\\mod.apk、游戏工程、assets 或 area1.bin",
        [`${nativeSourceId}.action`]: "检查并转换",
        [`${nativeSourceId}.picker-file`]: "选择 APK、MOD ZIP 或原生散文件",
        [`${nativeSourceId}.picker-directory`]: "选择原生资源目录",
        [`${nativeSourceId}.filter`]: "APK、MOD ZIP 或原生地图资源"
      },
      {
        [`${nativeSourceId}.label`]: "Original / mod resources",
        [`${nativeSourceId}.description`]: "Safely inventory an APK, game project, assets directory, mod ZIP, or sibling loose files. Unsupported write paths are capability-gated.",
        [`${nativeSourceId}.path`]: "Resource entry",
        [`${nativeSourceId}.placeholder`]: "F:\\...\\mod.apk, game project, assets, or area1.bin",
        [`${nativeSourceId}.action`]: "Audit and convert",
        [`${nativeSourceId}.picker-file`]: "Select APK, mod ZIP, or native loose file",
        [`${nativeSourceId}.picker-directory`]: "Select native resource directory",
        [`${nativeSourceId}.filter`]: "APK, mod ZIP, or native map resource"
      }
    )
  },
  {
    apiVersion: ARTIFACT_IMPORTER_API_VERSION,
    id: battleEntryCandidatesId,
    formatHint: "battle-entry-candidates-v1",
    sourceKinds: ["directory"],
    fileExtensions: [],
    label: "战役入口候选资源",
    labelKey: `${battleEntryCandidatesId}.label`,
    description: "导入按钮图和六种语言的标题图，用于创建战役入口。",
    descriptionKey: `${battleEntryCandidatesId}.description`,
    pathLabel: "候选资源目录",
    pathLabelKey: `${battleEntryCandidatesId}.path`,
    placeholder: "F:\\...\\battle-entry-candidates",
    placeholderKey: `${battleEntryCandidatesId}.placeholder`,
    actionLabel: "校验候选资源",
    actionLabelKey: `${battleEntryCandidatesId}.action`,
    filePickerLabel: "选择战役入口候选文件",
    filePickerLabelKey: `${battleEntryCandidatesId}.picker-file`,
    directoryPickerLabel: "选择战役入口候选目录",
    directoryPickerLabelKey: `${battleEntryCandidatesId}.picker-directory`,
    filterLabel: "战役入口候选资源",
    filterLabelKey: `${battleEntryCandidatesId}.filter`,
    order: 30,
    icon: Images,
    localeMessages: importerMessages(
      battleEntryCandidatesId,
      {
        [`${battleEntryCandidatesId}.label`]: "战役入口候选资源",
        [`${battleEntryCandidatesId}.description`]: "检查资源清单、按钮图和六种语言的标题图；这些图片仅用于创建战役入口，不会随工程导出。",
        [`${battleEntryCandidatesId}.path`]: "候选资源目录",
        [`${battleEntryCandidatesId}.placeholder`]: "F:\\...\\battle-entry-candidates",
        [`${battleEntryCandidatesId}.action`]: "校验候选资源",
        [`${battleEntryCandidatesId}.picker-file`]: "选择战役入口候选文件",
        [`${battleEntryCandidatesId}.picker-directory`]: "选择战役入口候选目录",
        [`${battleEntryCandidatesId}.filter`]: "战役入口候选资源"
      },
      {
        [`${battleEntryCandidatesId}.label`]: "Battle entry candidates",
        [`${battleEntryCandidatesId}.description`]: "Validate the manifest, button image, and six localized title images. Candidates are consumed by one atomic creation and are never exported as project artifacts.",
        [`${battleEntryCandidatesId}.path`]: "Candidate directory",
        [`${battleEntryCandidatesId}.placeholder`]: "F:\\...\\battle-entry-candidates",
        [`${battleEntryCandidatesId}.action`]: "Validate candidates",
        [`${battleEntryCandidatesId}.picker-file`]: "Select battle entry candidate file",
        [`${battleEntryCandidatesId}.picker-directory`]: "Select battle entry candidate directory",
        [`${battleEntryCandidatesId}.filter`]: "Battle entry candidates"
      }
    )
  }
];
