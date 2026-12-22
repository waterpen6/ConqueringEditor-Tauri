import {
  AppWindow,
  CircleUserRound,
  FileCode2,
  Flag,
  FolderArchive,
  Image,
  Images,
  Languages,
  LayoutDashboard,
  Medal,
  Music2,
  PackageCheck,
  PanelsTopLeft,
  SlidersHorizontal,
  Type
} from "@lucide/vue";
import {
  LOCALE_MESSAGE_BUNDLE_API_VERSION,
  type LocaleMessageBundleContribution
} from "../i18n/contracts";
import {
  MANAGED_RESOURCE_EXPORTER_API_VERSION,
  type ManagedResourceExporterContribution
} from "./contracts";

const namespace = "countries.country-definitions";

const localeMessages: readonly LocaleMessageBundleContribution[] = [
  {
    apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
    id: "country-definitions-exporter-ui",
    locale: "zh-CN",
    namespace,
    messages: {
      [`${namespace}.title`]: "导出国家与兵种数据",
      [`${namespace}.description`]: "导出前会检查国家、兵种与卡片关系，避免生成不完整数据。",
      [`${namespace}.target`]: "国家数据导出目录",
      [`${namespace}.running`]: "正在检查并导出…",
      [`${namespace}.action`]: "导出国家数据",
      [`${namespace}.completed`]: "国家数据导出完成"
    }
  },
  {
    apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
    id: "country-definitions-exporter-ui",
    locale: "en-US",
    namespace,
    messages: {
      [`${namespace}.title`]: "Verify and export country definitions",
      [`${namespace}.description`]: "armydef.xml and carddef.xml are exported as one release unit. The target must be an existing empty directory.",
      [`${namespace}.target`]: "Country-definition export directory",
      [`${namespace}.running`]: "Validating and exporting…",
      [`${namespace}.action`]: "Export country definitions",
      [`${namespace}.completed`]: "Country definitions exported"
    }
  }
];

export const countryDefinitionsExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: namespace,
  resourceKind: "country-definitions",
  format: "country-definitions-v1",
  label: "导出国家与兵种数据",
  labelKey: `${namespace}.title`,
  description: "导出前会检查国家、兵种与卡片关系，避免生成不完整数据。",
  descriptionKey: `${namespace}.description`,
  targetLabel: "国家数据导出目录",
  targetLabelKey: `${namespace}.target`,
  actionLabel: "导出国家数据",
  actionLabelKey: `${namespace}.action`,
  busyLabel: "正在检查并导出…",
  busyLabelKey: `${namespace}.running`,
  completedLabel: "国家数据导出完成",
  completedLabelKey: `${namespace}.completed`,
  placeholder: "F:\\...\\country-definitions",
  order: 100,
  icon: FileCode2,
  localeMessages
};

const countryVisualsNamespace = "countries.country-visuals";

const countryVisualsLocaleMessages: readonly LocaleMessageBundleContribution[] = [
  {
    apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
    id: "country-visuals-exporter-ui",
    locale: "zh-CN",
    namespace: countryVisualsNamespace,
    messages: {
      [`${countryVisualsNamespace}.title`]: "复检导出国家视觉聚合",
      [`${countryVisualsNamespace}.description`]: "核心 Atlas、纹理和独立兵种动画三件套始终作为一个发布单元导出；目标必须是已存在的空目录。",
      [`${countryVisualsNamespace}.target`]: "国家视觉导出目录",
      [`${countryVisualsNamespace}.running`]: "正在校验并导出…",
      [`${countryVisualsNamespace}.action`]: "导出国家视觉聚合",
      [`${countryVisualsNamespace}.completed`]: "国家视觉导出完成"
    }
  },
  {
    apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
    id: "country-visuals-exporter-ui",
    locale: "en-US",
    namespace: countryVisualsNamespace,
    messages: {
      [`${countryVisualsNamespace}.title`]: "Verify and export country visuals",
      [`${countryVisualsNamespace}.description`]: "Core atlases, textures, and standalone unit animation triplets are exported as one release unit. The target must be an existing empty directory.",
      [`${countryVisualsNamespace}.target`]: "Country-visual export directory",
      [`${countryVisualsNamespace}.running`]: "Validating and exporting…",
      [`${countryVisualsNamespace}.action`]: "Export country visuals",
      [`${countryVisualsNamespace}.completed`]: "Country visuals exported"
    }
  }
];

export const countryVisualsExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: countryVisualsNamespace,
  resourceKind: "country-visuals",
  format: "country-visuals-v1",
  label: "复检导出国家视觉聚合",
  labelKey: `${countryVisualsNamespace}.title`,
  description: "核心 Atlas、纹理和独立兵种动画三件套始终作为一个发布单元导出；目标必须是已存在的空目录。",
  descriptionKey: `${countryVisualsNamespace}.description`,
  targetLabel: "国家视觉导出目录",
  targetLabelKey: `${countryVisualsNamespace}.target`,
  actionLabel: "导出国家视觉聚合",
  actionLabelKey: `${countryVisualsNamespace}.action`,
  busyLabel: "正在校验并导出…",
  busyLabelKey: `${countryVisualsNamespace}.running`,
  completedLabel: "国家视觉导出完成",
  completedLabelKey: `${countryVisualsNamespace}.completed`,
  placeholder: "F:\\...\\country-visuals",
  order: 110,
  icon: Images,
  localeMessages: countryVisualsLocaleMessages
};

const cardUiNamespace = "card-ui.export";

export const cardUiExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: cardUiNamespace,
  resourceKind: "card-ui",
  format: "card-ui-v1",
  label: "复检导出 Card UI 聚合",
  labelKey: `${cardUiNamespace}.title`,
  description: "layout.json、layout.xml 与引用图片作为一个发布单元导出；未初始化前不允许导出空投影。",
  descriptionKey: `${cardUiNamespace}.description`,
  targetLabel: "Card UI 导出目录",
  targetLabelKey: `${cardUiNamespace}.target`,
  actionLabel: "导出 Card UI 聚合",
  actionLabelKey: `${cardUiNamespace}.action`,
  busyLabel: "正在校验并导出…",
  busyLabelKey: `${cardUiNamespace}.running`,
  completedLabel: "Card UI 导出完成",
  completedLabelKey: `${cardUiNamespace}.completed`,
  placeholder: "F:\\...\\card-ui",
  order: 120,
  icon: PanelsTopLeft
};

const mainHudNamespace = "main-hud.export";

export const mainHudExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: mainHudNamespace,
  resourceKind: "main-hud",
  format: "main-hud-v1",
  label: "复检导出主 HUD 聚合",
  labelKey: `${mainHudNamespace}.title`,
  description: "layout.json、layout.xml 与六个固定构件引用的图片作为一个发布单元导出；未初始化投影不能导出。",
  descriptionKey: `${mainHudNamespace}.description`,
  targetLabel: "主 HUD 导出目录",
  targetLabelKey: `${mainHudNamespace}.target`,
  actionLabel: "导出主 HUD 聚合",
  actionLabelKey: `${mainHudNamespace}.action`,
  busyLabel: "正在校验并导出…",
  busyLabelKey: `${mainHudNamespace}.running`,
  completedLabel: "主 HUD 导出完成",
  completedLabelKey: `${mainHudNamespace}.completed`,
  placeholder: "F:\\...\\main-hud",
  order: 130,
  icon: LayoutDashboard
};

const interfaceBackgroundNamespace = "interface.backgrounds.export";

export const mainMenuBackgroundsExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: interfaceBackgroundNamespace,
  resourceKind: "main-menu-backgrounds",
  format: "main-menu-backgrounds-v1",
  label: "复检导出主菜单背景",
  labelKey: `${interfaceBackgroundNamespace}.title`,
  description: "四张固定尺寸 WebP 会整组导出；缺少任一图片时不能发布。",
  descriptionKey: `${interfaceBackgroundNamespace}.description`,
  targetLabel: "主菜单背景导出目录",
  targetLabelKey: `${interfaceBackgroundNamespace}.target`,
  actionLabel: "导出背景集合",
  actionLabelKey: `${interfaceBackgroundNamespace}.action`,
  busyLabel: "正在复检并导出…",
  busyLabelKey: `${interfaceBackgroundNamespace}.running`,
  completedLabel: "主菜单背景导出完成",
  completedLabelKey: `${interfaceBackgroundNamespace}.completed`,
  placeholder: "F:\\...\\main-menu-backgrounds",
  order: 140,
  icon: Image
};

const interfaceTitlesNamespace = "interface.titles.export";

export const mainMenuTitleAtlasesExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: interfaceTitlesNamespace,
  resourceKind: "main-menu-title-atlases",
  format: "main-menu-title-atlases-v1",
  label: "复检导出主菜单标题图集",
  labelKey: `${interfaceTitlesNamespace}.title`,
  description: "两份 XML 和两张 989x204 PNG 会整组导出；缺少任一文件时不能发布。",
  descriptionKey: `${interfaceTitlesNamespace}.description`,
  targetLabel: "主菜单标题图集导出目录",
  targetLabelKey: `${interfaceTitlesNamespace}.target`,
  actionLabel: "导出标题图集",
  actionLabelKey: `${interfaceTitlesNamespace}.action`,
  busyLabel: "正在复检并导出…",
  busyLabelKey: `${interfaceTitlesNamespace}.running`,
  completedLabel: "主菜单标题图集导出完成",
  completedLabelKey: `${interfaceTitlesNamespace}.completed`,
  placeholder: "F:\\...\\main-menu-title-atlases",
  order: 145,
  icon: Type
};

const campaignCardsNamespace = "interface.campaign-cards.export";

export const campaignCardAtlasesExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: campaignCardsNamespace,
  resourceKind: "campaign-card-atlases",
  format: "campaign-card-atlases-v1",
  label: "复检导出四大战役卡片",
  labelKey: `${campaignCardsNamespace}.title`,
  description: "双 atlas XML 与双纹理作为一个共享像素发布单元导出；库存不完整时禁止发布。",
  descriptionKey: `${campaignCardsNamespace}.description`,
  targetLabel: "四大战役卡片导出目录",
  targetLabelKey: `${campaignCardsNamespace}.target`,
  actionLabel: "导出卡片 atlas",
  actionLabelKey: `${campaignCardsNamespace}.action`,
  busyLabel: "正在复检并导出…",
  busyLabelKey: `${campaignCardsNamespace}.running`,
  completedLabel: "四大战役卡片导出完成",
  completedLabelKey: `${campaignCardsNamespace}.completed`,
  placeholder: "F:\\...\\campaign-card-atlases",
  order: 147,
  icon: Images
};

const battlePresentationNamespace = "campaign.presentation.export";

export const battlePresentationExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: battlePresentationNamespace,
  resourceKind: "battle-presentation",
  format: "battle-presentation-v1",
  label: "复检导出战役呈现",
  labelKey: `${battlePresentationNamespace}.title`,
  description: "battlelist.xml 经过规范模型、来源扩展和文件身份复检后作为单文件发布单元导出。",
  descriptionKey: `${battlePresentationNamespace}.description`,
  targetLabel: "战役呈现导出目录",
  targetLabelKey: `${battlePresentationNamespace}.target`,
  actionLabel: "导出 battlelist.xml",
  actionLabelKey: `${battlePresentationNamespace}.action`,
  busyLabel: "正在复检并导出…",
  busyLabelKey: `${battlePresentationNamespace}.running`,
  completedLabel: "战役呈现导出完成",
  completedLabelKey: `${battlePresentationNamespace}.completed`,
  placeholder: "F:\\...\\battle-presentation",
  order: 148,
  icon: Flag
};

const battleEntryAtlasesNamespace = "campaign.entry-atlases.export";

export const battleEntryAtlasesExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: battleEntryAtlasesNamespace,
  resourceKind: "battle-entry-atlases",
  format: "battle-entry-atlases-v1",
  label: "复检导出战役入口 Atlas",
  labelKey: `${battleEntryAtlasesNamespace}.title`,
  description: "按钮和六种语言标题的七份 XML 与七张纹理会整组导出。",
  descriptionKey: `${battleEntryAtlasesNamespace}.description`,
  targetLabel: "战役入口 Atlas 导出目录",
  targetLabelKey: `${battleEntryAtlasesNamespace}.target`,
  actionLabel: "导出入口 Atlas",
  actionLabelKey: `${battleEntryAtlasesNamespace}.action`,
  busyLabel: "正在复检并导出…",
  busyLabelKey: `${battleEntryAtlasesNamespace}.running`,
  completedLabel: "战役入口 Atlas 导出完成",
  completedLabelKey: `${battleEntryAtlasesNamespace}.completed`,
  placeholder: "F:\\...\\battle-entry-atlases",
  order: 149,
  icon: Images
};

const interfaceMusicNamespace = "interface.music.export";

const assetLibraryNamespace = "asset-library.export";

export const assetLibraryExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: assetLibraryNamespace,
  resourceKind: "asset-library",
  format: "asset-library-v1",
  label: "复检导出统一素材库",
  labelKey: `${assetLibraryNamespace}.title`,
  description: "素材清单与所有原始媒体按冻结库存作为一个发布单元导出。",
  descriptionKey: `${assetLibraryNamespace}.description`,
  targetLabel: "素材库导出目录",
  targetLabelKey: `${assetLibraryNamespace}.target`,
  actionLabel: "导出素材库",
  actionLabelKey: `${assetLibraryNamespace}.action`,
  busyLabel: "正在复检并导出…",
  busyLabelKey: `${assetLibraryNamespace}.running`,
  completedLabel: "素材库导出完成",
  completedLabelKey: `${assetLibraryNamespace}.completed`,
  placeholder: "F:\\...\\asset-library",
  order: 149,
  icon: FolderArchive
};

export const soundEffectsExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: "interface.sound-effects.export",
  resourceKind: "sound-effects",
  format: "sound-effects-v1",
  label: "导出游戏音效",
  description: "按工程原文件名导出当前音效，保留已替换内容。",
  targetLabel: "音效导出目录",
  actionLabel: "导出音效",
  busyLabel: "正在导出音效…",
  completedLabel: "游戏音效导出完成",
  placeholder: "请选择空目录",
  order: 151,
  icon: Music2
};

export const battleMusicExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: interfaceMusicNamespace,
  resourceKind: "battle-music",
  format: "battle-music-v2",
  label: "复检导出战斗音乐",
  labelKey: `${interfaceMusicNamespace}.title`,
  description: "全局战斗音乐、战役/征服覆盖及单剧本覆盖作为一个发布单元导出；库存不完整时禁止发布。",
  descriptionKey: `${interfaceMusicNamespace}.description`,
  targetLabel: "战斗音乐导出目录",
  targetLabelKey: `${interfaceMusicNamespace}.target`,
  actionLabel: "导出音乐集合",
  actionLabelKey: `${interfaceMusicNamespace}.action`,
  busyLabel: "正在复检并导出…",
  busyLabelKey: `${interfaceMusicNamespace}.running`,
  completedLabel: "战斗音乐导出完成",
  completedLabelKey: `${interfaceMusicNamespace}.completed`,
  placeholder: "F:\\...\\battle-music",
  order: 150,
  icon: Music2
};

const mapDisplayNamespace = "map.display.export";

export const mapDisplayExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: mapDisplayNamespace,
  resourceKind: "map-display",
  format: "map-display-v1",
  label: "复检导出地图显示倍率",
  labelKey: `${mapDisplayNamespace}.title`,
  description: "全局倍率与单剧本覆盖以 mapdisplay.xml 作为一个发布单元导出。",
  descriptionKey: `${mapDisplayNamespace}.description`,
  targetLabel: "地图显示倍率导出目录",
  targetLabelKey: `${mapDisplayNamespace}.target`,
  actionLabel: "导出显示倍率",
  actionLabelKey: `${mapDisplayNamespace}.action`,
  busyLabel: "正在复检并导出…",
  busyLabelKey: `${mapDisplayNamespace}.running`,
  completedLabel: "地图显示倍率导出完成",
  completedLabelKey: `${mapDisplayNamespace}.completed`,
  placeholder: "F:\\...\\map-display",
  order: 151,
  icon: SlidersHorizontal
};

const mapObjectScaleNamespace = "map.object-scale.export";

export const mapObjectScaleExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: mapObjectScaleNamespace,
  resourceKind: "map-object-scale",
  format: "map-object-scale-v1",
  label: "复检导出地图对象缩放",
  labelKey: `${mapObjectScaleNamespace}.title`,
  description: "兵模、建筑/设施、城市/工厂与旗帜倍率以 mapobjectscale.xml 作为一个发布单元导出。",
  descriptionKey: `${mapObjectScaleNamespace}.description`,
  targetLabel: "地图对象缩放导出目录",
  targetLabelKey: `${mapObjectScaleNamespace}.target`,
  actionLabel: "导出对象缩放",
  actionLabelKey: `${mapObjectScaleNamespace}.action`,
  busyLabel: "正在复检并导出…",
  busyLabelKey: `${mapObjectScaleNamespace}.running`,
  completedLabel: "地图对象缩放导出完成",
  completedLabelKey: `${mapObjectScaleNamespace}.completed`,
  placeholder: "F:\\...\\map-object-scale",
  order: 152,
  icon: SlidersHorizontal
};

const interfaceIconsNamespace = "interface.icons.export";

export const appIconsExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: interfaceIconsNamespace,
  resourceKind: "app-icons",
  format: "app-icons-v1",
  label: "复检导出应用图标",
  labelKey: `${interfaceIconsNamespace}.title`,
  description: "五种尺寸的标准和圆形 PNG 会整组导出；缺少任一图片时不能发布。",
  descriptionKey: `${interfaceIconsNamespace}.description`,
  targetLabel: "应用图标导出目录",
  targetLabelKey: `${interfaceIconsNamespace}.target`,
  actionLabel: "导出图标集合",
  actionLabelKey: `${interfaceIconsNamespace}.action`,
  busyLabel: "正在复检并导出…",
  busyLabelKey: `${interfaceIconsNamespace}.running`,
  completedLabel: "应用图标导出完成",
  completedLabelKey: `${interfaceIconsNamespace}.completed`,
  placeholder: "F:\\...\\app-icons",
  order: 160,
  icon: AppWindow
};

const interfaceNamesNamespace = "interface.names.export";

export const appNamesExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: interfaceNamesNamespace,
  resourceKind: "app-names",
  format: "app-names-v1",
  label: "复检导出应用名称",
  labelKey: `${interfaceNamesNamespace}.title`,
  description: "六种语言的 Android strings.xml 会整组导出；缺少任一语言时不能发布。",
  descriptionKey: `${interfaceNamesNamespace}.description`,
  targetLabel: "应用名称导出目录",
  targetLabelKey: `${interfaceNamesNamespace}.target`,
  actionLabel: "导出名称集合",
  actionLabelKey: `${interfaceNamesNamespace}.action`,
  busyLabel: "正在复检并导出…",
  busyLabelKey: `${interfaceNamesNamespace}.running`,
  completedLabel: "应用名称导出完成",
  completedLabelKey: `${interfaceNamesNamespace}.completed`,
  placeholder: "F:\\...\\app-names",
  order: 170,
  icon: Languages
};

const appBuildIdentityNamespace = "interface.build-identity.export";

export const appBuildIdentityExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: appBuildIdentityNamespace,
  resourceKind: "app-build-identity",
  format: "app-build-identity-v1",
  label: "复检导出 Android 构建身份",
  labelKey: `${appBuildIdentityNamespace}.title`,
  description: "AndroidManifest.xml 和 app/build.gradle 会一起导出；配置冲突时不能发布。",
  descriptionKey: `${appBuildIdentityNamespace}.description`,
  targetLabel: "构建身份导出目录",
  targetLabelKey: `${appBuildIdentityNamespace}.target`,
  actionLabel: "导出构建身份",
  actionLabelKey: `${appBuildIdentityNamespace}.action`,
  busyLabel: "正在复检并导出…",
  busyLabelKey: `${appBuildIdentityNamespace}.running`,
  completedLabel: "Android 构建身份导出完成",
  completedLabelKey: `${appBuildIdentityNamespace}.completed`,
  placeholder: "F:\\...\\app-build-identity",
  order: 180,
  icon: PackageCheck
};

const medalRulesNamespace = "medals.export";

export const medalRulesExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: medalRulesNamespace,
  resourceKind: "medal-rules",
  format: "medal-rules-v1",
  label: "复检导出勋章规则",
  labelKey: `${medalRulesNamespace}.title`,
  description: "medalrules.xml 经过规范模型复检后作为单文件发布单元导出；默认投影不会被隐式导出。",
  descriptionKey: `${medalRulesNamespace}.description`,
  targetLabel: "勋章规则导出目录",
  targetLabelKey: `${medalRulesNamespace}.target`,
  actionLabel: "导出勋章规则",
  actionLabelKey: `${medalRulesNamespace}.action`,
  busyLabel: "正在复检并导出…",
  busyLabelKey: `${medalRulesNamespace}.running`,
  completedLabel: "勋章规则导出完成",
  completedLabelKey: `${medalRulesNamespace}.completed`,
  placeholder: "F:\\...\\medal-rules",
  order: 135,
  icon: Medal
};

const stringTablesNamespace = "string-tables.export";

export const stringTablesExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: stringTablesNamespace,
  resourceKind: "string-tables",
  format: "string-tables-v1",
  label: "复检导出多语言字符串表",
  labelKey: `${stringTablesNamespace}.title`,
  description: "现有桌面与 iPad plist 字符串表按冻结库存复检后作为一个发布单元导出；不会隐式创建缺失文件。",
  descriptionKey: `${stringTablesNamespace}.description`,
  targetLabel: "字符串表导出目录",
  targetLabelKey: `${stringTablesNamespace}.target`,
  actionLabel: "导出字符串表",
  actionLabelKey: `${stringTablesNamespace}.action`,
  busyLabel: "正在复检并导出…",
  busyLabelKey: `${stringTablesNamespace}.running`,
  completedLabel: "字符串表导出完成",
  completedLabelKey: `${stringTablesNamespace}.completed`,
  placeholder: "F:\\...\\string-tables",
  order: 137,
  icon: Languages
};

const generalPortraitsNamespace = "general-portraits.export";

export const generalPortraitsExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: generalPortraitsNamespace,
  resourceKind: "general-portraits",
  format: "general-portraits-v1",
  label: "导出将领立绘",
  labelKey: `${generalPortraitsNamespace}.title`,
  description: "导出前会确认所有将领立绘齐全，避免遗漏素材。",
  descriptionKey: `${generalPortraitsNamespace}.description`,
  targetLabel: "将领立绘导出目录",
  targetLabelKey: `${generalPortraitsNamespace}.target`,
  actionLabel: "导出将领立绘",
  actionLabelKey: `${generalPortraitsNamespace}.action`,
  busyLabel: "正在检查并导出…",
  busyLabelKey: `${generalPortraitsNamespace}.running`,
  completedLabel: "将领立绘导出完成",
  completedLabelKey: `${generalPortraitsNamespace}.completed`,
  placeholder: "F:\\...\\general-portraits",
  order: 138,
  icon: CircleUserRound
};

const commanderDefinitionsNamespace = "general-portraits.commander-definitions.export";

export const commanderDefinitionsExporter: ManagedResourceExporterContribution = {
  apiVersion: MANAGED_RESOURCE_EXPORTER_API_VERSION,
  id: commanderDefinitionsNamespace,
  resourceKind: "commander-definitions",
  format: "commander-definitions-v1",
  label: "导出将领能力",
  labelKey: `${commanderDefinitionsNamespace}.title`,
  description: "导出前会检查所有将领的军衔与能力，避免生成不可用数据。",
  descriptionKey: `${commanderDefinitionsNamespace}.description`,
  targetLabel: "将领能力导出目录",
  targetLabelKey: `${commanderDefinitionsNamespace}.target`,
  actionLabel: "导出将领能力",
  actionLabelKey: `${commanderDefinitionsNamespace}.action`,
  busyLabel: "正在检查并导出…",
  busyLabelKey: `${commanderDefinitionsNamespace}.running`,
  completedLabel: "将领能力导出完成",
  completedLabelKey: `${commanderDefinitionsNamespace}.completed`,
  placeholder: "F:\\...\\commander-definitions",
  order: 139,
  icon: CircleUserRound
};

export const coreManagedResourceExporters = Object.freeze([
  countryDefinitionsExporter,
  countryVisualsExporter,
  cardUiExporter,
  mainHudExporter,
  medalRulesExporter,
  stringTablesExporter,
  generalPortraitsExporter,
  commanderDefinitionsExporter,
  mainMenuBackgroundsExporter,
  mainMenuTitleAtlasesExporter,
  campaignCardAtlasesExporter,
  battlePresentationExporter,
  battleEntryAtlasesExporter,
  assetLibraryExporter,
  battleMusicExporter,
  soundEffectsExporter,
  mapDisplayExporter,
  mapObjectScaleExporter,
  appIconsExporter,
  appNamesExporter,
  appBuildIdentityExporter
]) satisfies readonly ManagedResourceExporterContribution[];
