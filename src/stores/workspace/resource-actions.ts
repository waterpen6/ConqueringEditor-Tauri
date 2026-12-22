import { exportAssetLibraryItem as invokeExportAssetLibraryItem, isTauriRuntime, executeEditorCommand } from "../../services/tauri-client";
import { commandErrorMessage } from "../../i18n/command-error";
import {
  BATTLE_PRESENTATION_IMPORT_ID,
  validateBattlePresentationDraft
} from "../../features/battle-presentation/model";
import type { AssetLibraryMutation, BattleEntryTitleLocale, BattleEntryTitleTextSource, BattlePresentationIdentity, CanonicalScenarioGlobalRules, CanonicalMedalRules, CanonicalMainMenuLayout, CanonicalCountryProfileProject, CanonicalFogOfWarOverride, CanonicalMapDisplayOverride, CanonicalBattleEntrySprite, CanonicalBattleGlobalRules, CanonicalBattlePresentation, BattleMusicScopeKind, BattleMusicSlot, CampaignCardSeries, CampaignCardTextMode, MainMenuElementId, StringTableValuePatch } from "../../types/contracts";
import { COUNTRY_PROFILES_IMPORT_ID, MAIN_MENU_BACKGROUNDS_IMPORT_ID, MAIN_MENU_TITLE_ATLASES_IMPORT_ID, CAMPAIGN_CARD_ATLASES_IMPORT_ID, BATTLE_ENTRY_ATLASES_IMPORT_ID, BATTLE_MUSIC_IMPORT_ID, MAP_DISPLAY_IMPORT_ID, MAP_OBJECT_SCALE_IMPORT_ID, ASSET_LIBRARY_IMPORT_ID, APP_ICONS_IMPORT_ID, APP_NAMES_IMPORT_ID, APP_BUILD_IDENTITY_IMPORT_ID, MEDAL_RULES_IMPORT_ID, STRING_TABLES_IMPORT_ID } from "./shared";
import type { WorkspaceCore } from "./core";
import type { InterfaceEditorCommand, MedalRulesEditorCommand, AssetLibraryEditorCommand, StringTablesEditorCommand, BattlePresentationEditorCommand, ConquestListEditorCommand, BattleEntryAtlasEditorCommand } from "./shared";

const CONQUEST_LIST_IMPORT_ID = "project-conquest-list";

export function createWorkspaceResourceActions(context: WorkspaceCore) {
  const { appBuildIdentityEditSupported, appIconEditSupported, applyChangeSet, appNameEditSupported, assetLibraryEditSupported, battleEntryAtlasEditSupported, battleEntryAtlases, battleEntryOrphanCleanupSupported, battleMusicEditSupported, battlePresentation, battlePresentationEditSupported, busyAction, campaignCardAtlasEditSupported, campaignCardManagedTextEditSupported, canEditConquestBackground, canEditConquestButtonVisual, conquestList, countryProfilesEditSupported, deployPlan, errorMessage, exportResult, mainMenuBackgroundEditSupported, mainMenuTitleAtlasEditSupported, mapDisplay, mapDisplayEditSupported, mapObjectScaleEditSupported, medalRulesEditSupported, publishOperationWarnings, scenarioRuntimeIdentity, setAssetLibraryEditError, setBattleEntryAtlasEditError, setBattlePresentationEditError, setCountryEditError, setGlobalError, setInterfaceEditError, setMedalRulesEditError, setStringTablesEditError, stringTablesEditSupported, summary } = context;

  async function putSoundEffect(fileName: string, sourcePath: string, importId = "project-sound-effects"): Promise<boolean> {
    return executeInterfaceMutation("put-sound-effect", {
      type: "putSoundEffect", importId, fileName, sourcePath
    });
  }

  async function replaceMainMenuBackgrounds(sourcePath: string): Promise<boolean> {
    if (!sourcePath.trim()) {
      setInterfaceEditError(
        "主菜单背景源图路径不能为空。",
        "interface.workspace.error.background-source-required"
      );
      return false;
    }
    return executeInterfaceMutation("replace-main-menu-backgrounds", {
      type: "replaceMainMenuBackgrounds",
      importId: MAIN_MENU_BACKGROUNDS_IMPORT_ID,
      sourcePath: sourcePath.trim()
    });
  }

  async function restoreMainMenuBackgrounds(): Promise<boolean> {
    return executeInterfaceMutation("restore-main-menu-backgrounds", {
      type: "restoreMainMenuBackgrounds",
      importId: MAIN_MENU_BACKGROUNDS_IMPORT_ID
    });
  }

  async function replaceMainMenuTitleAtlases(sourcePath: string): Promise<boolean> {
    if (!sourcePath.trim()) {
      setInterfaceEditError(
        "主菜单标题源图路径不能为空。",
        "interface.workspace.error.title-source-required"
      );
      return false;
    }
    return executeInterfaceMutation("replace-main-menu-title-atlases", {
      type: "replaceMainMenuTitleAtlases",
      importId: MAIN_MENU_TITLE_ATLASES_IMPORT_ID,
      sourcePath: sourcePath.trim()
    });
  }

  async function restoreMainMenuTitleAtlases(): Promise<boolean> {
    return executeInterfaceMutation("restore-main-menu-title-atlases", {
      type: "restoreMainMenuTitleAtlases",
      importId: MAIN_MENU_TITLE_ATLASES_IMPORT_ID
    });
  }

  async function setMainMenuLayout(layout: CanonicalMainMenuLayout): Promise<boolean> {
    const ids = new Set(layout.elements.map((element) => element.id));
    if (
      layout.version !== 1
      || layout.width !== 1136
      || layout.height !== 640
      || layout.elements.length !== 9
      || ids.size !== layout.elements.length
      || layout.elements.some((element) =>
        !Number.isInteger(element.x)
        || !Number.isInteger(element.y)
        || !Number.isInteger(element.width)
        || !Number.isInteger(element.height)
        || element.width < 16
        || element.height < 16
        || typeof element.visible !== "boolean"
      )
    ) {
      setInterfaceEditError("主菜单布局必须完整使用 1136x640 的 v1 整数坐标、尺寸和可见性协议。");
      return false;
    }
    return executeInterfaceMutation("set-main-menu-layout", {
      type: "setMainMenuLayout",
      importId: MAIN_MENU_TITLE_ATLASES_IMPORT_ID,
      layout
    });
  }

  async function putMainMenuElementVisual(
    element: Exclude<MainMenuElementId, "title">,
    sourcePath: string
  ): Promise<boolean> {
    if (!sourcePath.trim()) {
      setInterfaceEditError("主菜单元素素材路径不能为空。");
      return false;
    }
    return executeInterfaceMutation(`put-main-menu-element-${element}`, {
      type: "putMainMenuElementVisual",
      importId: CAMPAIGN_CARD_ATLASES_IMPORT_ID,
      element,
      sourcePath: sourcePath.trim()
    });
  }

  async function restoreMainMenuElementVisual(
    element: Exclude<MainMenuElementId, "title">
  ): Promise<boolean> {
    return executeInterfaceMutation(`restore-main-menu-element-${element}`, {
      type: "restoreMainMenuElementVisual",
      importId: CAMPAIGN_CARD_ATLASES_IMPORT_ID,
      element
    });
  }

  async function replaceCampaignCardCompleteImage(
    series: CampaignCardSeries,
    sourcePath: string
  ): Promise<boolean> {
    if (!sourcePath.trim()) {
      setInterfaceEditError(
        "战役成品卡源图路径不能为空。",
        "interface.workspace.error.campaign-card-source-required"
      );
      return false;
    }
    return executeInterfaceMutation(`replace-campaign-card-${series}`, {
      type: "replaceCampaignCardCompleteImage",
      importId: CAMPAIGN_CARD_ATLASES_IMPORT_ID,
      series,
      sourcePath: sourcePath.trim()
    });
  }

  async function putConquestButtonVisual(index: number, sourcePath: string): Promise<boolean> {
    if (!Number.isInteger(index) || index < 1 || index > 128) {
      setInterfaceEditError(
        "征服入口索引必须在 1 到 128 之间。",
        "conquest.scenario.visual.error.index"
      );
      return false;
    }
    if (!sourcePath.trim()) {
      setInterfaceEditError(
        "请选择要导入的征服入口图片。",
        "conquest.scenario.visual.error.source-required"
      );
      return false;
    }
    if (!canEditConquestButtonVisual(index)) {
      setInterfaceEditError(
        index <= 6
          ? "当前工程没有完整的 mui_hd 受控 Atlas。"
          : "当前工程没有完整的 mui2_hd 扩展征服入口 Atlas。",
        index <= 6
          ? "conquest.scenario.visual.error.base-atlas"
          : "conquest.scenario.visual.error.extended-atlas"
      );
      return false;
    }
    return executeInterfaceMutation(`put-conquest-button-${index}`, {
      type: "putConquestButtonVisual",
      importId: CAMPAIGN_CARD_ATLASES_IMPORT_ID,
      index,
      sourcePath: sourcePath.trim()
    });
  }

  async function putConquestBackground(index: number, sourcePath: string): Promise<boolean> {
    if (!canEditConquestBackground(index)) {
      setInterfaceEditError("当前工程没有可编辑的征服视觉资源，或征服索引无效。");
      return false;
    }
    if (!sourcePath.trim()) {
      setInterfaceEditError("请选择要导入的征服内部背景图片。");
      return false;
    }
    return executeInterfaceMutation(`put-conquest-background-${index}`, {
      type: "putConquestBackground",
      importId: CAMPAIGN_CARD_ATLASES_IMPORT_ID,
      index,
      sourcePath: sourcePath.trim()
    });
  }

  async function setCampaignCardComposition(
    series: CampaignCardSeries,
    title: string,
    timeText: string,
    textMode: CampaignCardTextMode,
    titlePngBytes: number[] = [],
    timePngBytes: number[] = [],
    cleanBasePath?: string
  ): Promise<boolean> {
    const normalizedTitle = title.trim();
    const normalizedTime = timeText.trim();
    if (
      normalizedTitle !== title
      || normalizedTime !== timeText
      || Array.from(normalizedTitle).length > 8
      || Array.from(normalizedTime).length > 16
    ) {
      setInterfaceEditError(
        "战役卡标题和时间必须去除首尾空白，且分别不能超过 8 和 16 个 Unicode 字符。",
        "interface.workspace.error.campaign-card-text-invalid"
      );
      return false;
    }
    if (textMode === "managedOverlay" && (!titlePngBytes.length || !timePngBytes.length)) {
      setInterfaceEditError(
        "独立文字模式缺少经过预览确认的标题或时间 PNG 栅格。",
        "interface.workspace.error.campaign-card-raster-required"
      );
      return false;
    }
    const normalizedCleanBasePath = cleanBasePath?.trim();
    return executeInterfaceMutation(`set-campaign-card-${series}`, {
      type: "setCampaignCardComposition",
      importId: CAMPAIGN_CARD_ATLASES_IMPORT_ID,
      series,
      title: normalizedTitle,
      timeText: normalizedTime,
      textMode,
      ...(textMode === "managedOverlay"
        ? {
            rendererIdentity: "webview2-canvas-v1",
            titlePngBytes,
            timePngBytes
          }
        : {
            titlePngBytes: [],
            timePngBytes: []
          }),
      ...(normalizedCleanBasePath ? { cleanBasePath: normalizedCleanBasePath } : {})
    });
  }

  async function saveCampaignCardComposition(): Promise<boolean> {
    const project = summary.value;
    if (!project || busyAction.value) return false;
    if (!campaignCardAtlasEditSupported.value || !isTauriRuntime()) {
      setInterfaceEditError(
        isTauriRuntime()
          ? "当前工程没有可保存的战役卡组。"
          : "浏览器预览不能保存战役卡组合，请在 Tauri 应用中操作。",
        isTauriRuntime()
          ? "interface.workspace.error.unsupported"
          : "interface.workspace.error.preview"
      );
      return false;
    }
    busyAction.value = "save-campaign-card-composition";
    errorMessage.value = "";
    setInterfaceEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "saveCampaignCardCompositionCheckpoint",
        importId: CAMPAIGN_CARD_ATLASES_IMPORT_ID
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setInterfaceEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function replaceBattleEntryButton(
    identity: BattlePresentationIdentity,
    sourcePath: string
  ): Promise<boolean> {
    if (!sourcePath.trim()) {
      setBattleEntryAtlasEditError(
        "请选择要导入的战役入口按钮图片。",
        "campaign.entry-atlases.error.button-source-required"
      );
      return false;
    }
    return executeBattleEntryAtlasMutation("replace-battle-entry-button", {
      type: "replaceBattleEntryButton",
      importId: BATTLE_ENTRY_ATLASES_IMPORT_ID,
      identity,
      sourcePath: sourcePath.trim()
    });
  }

  async function replaceBattleEntryTitle(
    identity: BattlePresentationIdentity,
    locale: BattleEntryTitleLocale,
    sourcePath: string
  ): Promise<boolean> {
    if (!sourcePath.trim()) {
      setBattleEntryAtlasEditError(
        "请选择要导入的战役入口标题图片。",
        "campaign.entry-atlases.error.title-source-required"
      );
      return false;
    }
    return executeBattleEntryAtlasMutation("replace-battle-entry-title", {
      type: "replaceBattleEntryTitle",
      importId: BATTLE_ENTRY_ATLASES_IMPORT_ID,
      identity,
      locale,
      sourcePath: sourcePath.trim()
    });
  }

  async function generateBattleEntryTitle(request: {
    identity: BattlePresentationIdentity;
    locale: BattleEntryTitleLocale;
    source: BattleEntryTitleTextSource;
    titleText: string;
    expectedSprite: CanonicalBattleEntrySprite;
    templateSprite: CanonicalBattleEntrySprite;
    rendererIdentity: string;
    pngBytes: number[];
  }): Promise<boolean> {
    if (!request.titleText.trim() || request.pngBytes.length === 0) {
      setBattleEntryAtlasEditError(
        "生成标题需要非空 battlelist 文本和有效 PNG。",
        "campaign.entry-atlases.error.generation-input"
      );
      return false;
    }
    const target = battleEntryAtlases.value?.sprites.find(
      (sprite) => sprite.kind === "title"
        && sprite.locale === request.locale
        && sprite.identity.series === request.identity.series
        && sprite.identity.level === request.identity.level
    );
    if (!target || target.pixelSha256 !== request.expectedSprite.pixelSha256) {
      setBattleEntryAtlasEditError(
        "标题生成所基于的目标精灵已经失效。",
        "campaign.entry-atlases.error.generation-stale"
      );
      return false;
    }
    return executeBattleEntryAtlasMutation("generate-battle-entry-title", {
      type: "generateBattleEntryTitle",
      importId: BATTLE_ENTRY_ATLASES_IMPORT_ID,
      identity: { ...request.identity },
      locale: request.locale,
      source: request.source,
      titleText: request.titleText,
      expectedSprite: {
        ...request.expectedSprite,
        identity: { ...request.expectedSprite.identity }
      },
      templateSprite: {
        ...request.templateSprite,
        identity: { ...request.templateSprite.identity }
      },
      rendererIdentity: request.rendererIdentity,
      pngBytes: [...request.pngBytes]
    });
  }

  async function removeOrphanBattleEntrySprites(
    identity: BattlePresentationIdentity
  ): Promise<boolean> {
    if (!battleEntryOrphanCleanupSupported.value) {
      setBattleEntryAtlasEditError(
        "当前工程缺少无扩展的完整 Atlas、战役列表或可信运行身份，不能清理孤立入口。",
        "campaign.entry-atlases.error.cleanup-unavailable"
      );
      return false;
    }
    const matching = battleEntryAtlases.value?.sprites.filter(
      (sprite) => sprite.identity.series === identity.series
        && sprite.identity.level === identity.level
    ) ?? [];
    const buttonCount = matching.filter(
      (sprite) => sprite.kind === "button" && sprite.locale === undefined
    ).length;
    const titleLocales = new Set(
      matching
        .filter((sprite) => sprite.kind === "title" && sprite.locale !== undefined)
        .map((sprite) => sprite.locale)
    );
    if (matching.length !== 7 || buttonCount !== 1 || titleLocales.size !== 6) {
      setBattleEntryAtlasEditError(
        "目标入口没有形成一个按钮和六语言标题的严格七精灵集合。",
        "campaign.entry-atlases.error.cleanup-incomplete"
      );
      return false;
    }
    const battlelistReferenced = battlePresentation.value?.battles.some(
      (battle) => battle.series === identity.series && battle.level === identity.level
    ) ?? false;
    const runtimeReferenced = scenarioRuntimeIdentity.value?.entries.some(
      (entry) => entry.mode === "battle"
        && entry.series === identity.series
        && entry.level === identity.level
    ) ?? false;
    if (battlelistReferenced || runtimeReferenced) {
      setBattleEntryAtlasEditError(
        "目标入口仍被战役列表或运行身份引用，不能作为孤立资源清理。",
        "campaign.entry-atlases.error.cleanup-referenced"
      );
      return false;
    }
    return executeBattleEntryAtlasMutation("remove-orphan-battle-entry-sprites", {
      type: "removeOrphanBattleEntrySprites",
      importId: BATTLE_ENTRY_ATLASES_IMPORT_ID,
      identity
    });
  }

  async function executeBattleEntryAtlasMutation(
    action: string,
    command: BattleEntryAtlasEditorCommand
  ): Promise<boolean> {
    const project = summary.value;
    if (!project || busyAction.value) return false;
    if (!battleEntryAtlasEditSupported.value) {
      setBattleEntryAtlasEditError(
        "当前工程没有完整且可编辑的战役入口 Atlas。",
        "campaign.entry-atlases.error.unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setBattleEntryAtlasEditError(
        "浏览器预览不能写入战役入口 Atlas，请在 Tauri 应用中编辑。",
        "campaign.entry-atlases.error.preview"
      );
      return false;
    }

    busyAction.value = action;
    errorMessage.value = "";
    setBattleEntryAtlasEditError("");
    try {
      const result = await executeEditorCommand(project.revision, command);
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setBattleEntryAtlasEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function replaceBattlePresentation(
    battle: CanonicalBattlePresentation
  ): Promise<boolean> {
    const current = battlePresentation.value?.battles.find(
      (candidate) => candidate.series === battle.series && candidate.level === battle.level
    );
    if (!current) {
      setBattlePresentationEditError(
        "目标战役呈现条目不存在或已经失效。",
        "campaign.presentation.error.battle-missing"
      );
      return false;
    }
    const issues = validateBattlePresentationDraft(battle, current);
    const firstIssue = issues[0];
    if (firstIssue) {
      setBattlePresentationEditError(
        `战役呈现草稿包含 ${issues.length} 个无效字段。`,
        firstIssue.messageKey,
        firstIssue.messageParams
      );
      return false;
    }
    return executeBattlePresentationMutation("replace-battle-presentation", {
      type: "replaceBattlePresentation",
      importId: BATTLE_PRESENTATION_IMPORT_ID,
      battle
    });
  }

  async function replaceBattleGlobalRules(
    rules: CanonicalBattleGlobalRules
  ): Promise<boolean> {
    if (
      !Number.isInteger(rules.maintenanceMoneyRate)
      || rules.maintenanceMoneyRate < 0
      || rules.maintenanceMoneyRate > 100
      || !Number.isInteger(rules.maintenanceIndustryRate)
      || rules.maintenanceIndustryRate < 0
      || rules.maintenanceIndustryRate > 100
    ) {
      setBattlePresentationEditError("全局资金与工业维护费率必须是 0 到 100 的整数。");
      return false;
    }
    return executeBattlePresentationMutation("replace-battle-global-rules", {
      type: "replaceBattleGlobalRules",
      importId: BATTLE_PRESENTATION_IMPORT_ID,
      rules: { ...rules }
    });
  }

  async function replaceConquestGlobalRules(
    rules: CanonicalScenarioGlobalRules
  ): Promise<boolean> {
    if (
      !Number.isInteger(rules.maintenanceMoneyRate)
      || rules.maintenanceMoneyRate < 0
      || rules.maintenanceMoneyRate > 100
      || !Number.isInteger(rules.maintenanceIndustryRate)
      || rules.maintenanceIndustryRate < 0
      || rules.maintenanceIndustryRate > 100
    ) {
      setGlobalError("征服全局资金与工业维护费率必须是 0 到 100 的整数。");
      return false;
    }
    return executeConquestListMutation("replace-conquest-global-rules", {
      type: "replaceConquestGlobalRules",
      importId: CONQUEST_LIST_IMPORT_ID,
      rules: { ...rules }
    });
  }

  async function replaceConquestDisplayOrder(
    displayIndex: number,
    displayOrder: number
  ): Promise<boolean> {
    if (!Number.isInteger(displayIndex) || displayIndex < 1 || !Number.isFinite(displayOrder)) {
      setGlobalError("征服剧本编号或显示顺序无效。");
      return false;
    }
    return executeConquestListMutation(`replace-conquest-display-order-${displayIndex}`, {
      type: "replaceConquestDisplayOrder",
      importId: CONQUEST_LIST_IMPORT_ID,
      displayIndex,
      displayOrder: String(displayOrder)
    });
  }

  async function replaceConquestCountrySelectStyle(
    displayIndex: number,
    style: "original" | "new"
  ): Promise<boolean> {
    if (!Number.isInteger(displayIndex) || displayIndex < 1 || !["original", "new"].includes(style)) {
      setGlobalError("征服选国页面样式或剧本编号无效。");
      return false;
    }
    return executeConquestListMutation(`replace-conquest-country-select-style-${displayIndex}`, {
      type: "replaceConquestCountrySelectStyle",
      importId: CONQUEST_LIST_IMPORT_ID,
      displayIndex,
      style
    });
  }

  async function executeConquestListMutation(
    action: string,
    command: ConquestListEditorCommand
  ): Promise<boolean> {
    const project = summary.value;
    if (!project || busyAction.value) return false;
    if (!conquestList.value?.initialized) {
      setGlobalError("当前工程没有可编辑的 conquestlist.xml。");
      return false;
    }
    if (!isTauriRuntime()) {
      setGlobalError("浏览器预览不能写入征服列表设置，请在 Tauri 应用中编辑。");
      return false;
    }

    busyAction.value = action;
    errorMessage.value = "";
    try {
      const result = await executeEditorCommand(project.revision, command);
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      setGlobalError(commandErrorMessage(error));
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function replaceBattlePanelCover(
    identity: BattlePresentationIdentity,
    sourcePath: string
  ): Promise<boolean> {
    if (!sourcePath.trim()) {
      setBattlePresentationEditError(
        "请选择要导入的战役单图封面。",
        "campaign.presentation.cover.error.source-required"
      );
      return false;
    }
    return executeBattlePresentationMutation("replace-battle-panel-cover", {
      type: "replaceBattlePanelCover",
      importId: BATTLE_PRESENTATION_IMPORT_ID,
      identity,
      sourcePath: sourcePath.trim()
    });
  }

  async function executeBattlePresentationMutation(
    action: string,
    command: BattlePresentationEditorCommand
  ): Promise<boolean> {
    const project = summary.value;
    if (!project || busyAction.value) return false;
    if (!battlePresentationEditSupported.value) {
      setBattlePresentationEditError(
        "当前工程没有可编辑的战役展示数据。",
        "campaign.presentation.error.unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setBattlePresentationEditError(
        "浏览器预览不能写入战役呈现，请在 Tauri 应用中编辑。",
        "campaign.presentation.error.preview"
      );
      return false;
    }

    busyAction.value = action;
    errorMessage.value = "";
    setBattlePresentationEditError("");
    try {
      const result = await executeEditorCommand(project.revision, command);
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setBattlePresentationEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function putBattleMusic(
    slot: BattleMusicSlot,
    sourcePath: string
  ): Promise<boolean> {
    if (!sourcePath.trim()) {
      setInterfaceEditError(
        "战斗音乐源文件路径不能为空。",
        "interface.workspace.error.music-source-required"
      );
      return false;
    }
    return executeInterfaceMutation("put-battle-music", {
      type: "putBattleMusic",
      importId: BATTLE_MUSIC_IMPORT_ID,
      slot,
      sourcePath: sourcePath.trim()
    });
  }

  async function removeBattleMusic(slot: BattleMusicSlot | null): Promise<boolean> {
    return executeInterfaceMutation(
      slot ? "remove-battle-music" : "remove-all-battle-music",
      {
        type: "removeBattleMusic",
        importId: BATTLE_MUSIC_IMPORT_ID,
        slot
      }
    );
  }

  async function restoreBattleMusic(): Promise<boolean> {
    return executeInterfaceMutation("restore-battle-music", {
      type: "restoreBattleMusic",
      importId: BATTLE_MUSIC_IMPORT_ID
    });
  }

  async function putScopedBattleMusic(
    scopeKind: BattleMusicScopeKind,
    scopeId: string,
    sourcePath: string
  ): Promise<boolean> {
    if (!scopeId.trim() || !sourcePath.trim()) {
      setInterfaceEditError(
        "独立 BGM 作用域与源文件路径不能为空。",
        "interface.workspace.error.scoped-music-source-required"
      );
      return false;
    }
    return executeInterfaceMutation("put-scoped-battle-music", {
      type: "putScopedBattleMusic",
      importId: BATTLE_MUSIC_IMPORT_ID,
      scopeKind,
      scopeId: scopeId.trim(),
      sourcePath: sourcePath.trim()
    });
  }

  async function removeScopedBattleMusic(
    scopeKind: BattleMusicScopeKind,
    scopeId: string
  ): Promise<boolean> {
    if (!scopeId.trim()) return false;
    return executeInterfaceMutation("remove-scoped-battle-music", {
      type: "removeScopedBattleMusic",
      importId: BATTLE_MUSIC_IMPORT_ID,
      scopeKind,
      scopeId: scopeId.trim()
    });
  }

  async function replaceMapDisplay(
    globalScalePercent: number,
    scenarioOverrides: CanonicalMapDisplayOverride[],
    fogOverrides?: CanonicalFogOfWarOverride[]
  ): Promise<boolean> {
    const normalizedFogOverrides = (fogOverrides ?? mapDisplay.value?.fogOverrides ?? [])
      .map((entry) => ({ ...entry, color: entry.color.toLocaleLowerCase("en-US") }));
    if (
      !Number.isInteger(globalScalePercent)
      || globalScalePercent < 75
      || globalScalePercent > 300
      || scenarioOverrides.some(
        (entry) =>
          !Number.isInteger(entry.scalePercent)
          || entry.scalePercent < 75
          || entry.scalePercent > 300
      )
      || normalizedFogOverrides.some(
        (entry) =>
          !/^#[0-9a-f]{6}$/.test(entry.color)
          || !Number.isInteger(entry.opacityPercent)
          || entry.opacityPercent < 0
          || entry.opacityPercent > 78
      )
    ) {
      setInterfaceEditError(
        "地图显示倍率必须是 75% 到 300% 的整数；战争迷雾颜色必须是 #RRGGBB，透明度必须是 0% 到 78% 的整数。",
        "map.display.error.invalid-scale"
      );
      return false;
    }
    return executeInterfaceMutation("replace-map-display", {
      type: "replaceMapDisplay",
      importId: MAP_DISPLAY_IMPORT_ID,
      globalScalePercent,
      scenarioOverrides: scenarioOverrides.map((entry) => ({ ...entry })),
      fogOverrides: normalizedFogOverrides
    });
  }

  async function createCountry(
    countryId: string,
    sourcePath: string,
    project: CanonicalCountryProfileProject,
    scenario?: { importId: string; scenarioId: string; copyFrom?: string }
  ): Promise<boolean> {
    const current = summary.value;
    if (!current || busyAction.value) return false;
    if (!countryProfilesEditSupported.value || !context.countryVisualEditSupported.value) {
      setCountryEditError("当前工程缺少可编辑的国家档案或国家旗帜资源，不能新增国家。");
      return false;
    }
    if (!isTauriRuntime()) {
      setCountryEditError("浏览器预览不能创建国家，请在 Tauri 应用中编辑。");
      return false;
    }
    busyAction.value = "create-country";
    errorMessage.value = "";
    setCountryEditError("");
    try {
      const result = await executeEditorCommand(current.revision, {
        type: "createCountry",
        countryId,
        sourcePath,
        project: structuredClone(project),
        scenario: scenario ? { ...scenario } : null
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setCountryEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function replaceCountryProfiles(
    project: CanonicalCountryProfileProject
  ): Promise<boolean> {
    const current = summary.value;
    if (!current || busyAction.value) return false;
    if (!countryProfilesEditSupported.value) {
      setCountryEditError("当前工程没有可编辑的国家通用资料。");
      return false;
    }
    if (!isTauriRuntime()) {
      setCountryEditError("浏览器预览不能写入国家通用档案，请在 Tauri 应用中编辑。");
      return false;
    }
    busyAction.value = "replace-country-profiles";
    errorMessage.value = "";
    setCountryEditError("");
    try {
      const result = await executeEditorCommand(current.revision, {
        type: "replaceCountryProfiles",
        importId: COUNTRY_PROFILES_IMPORT_ID,
        project: structuredClone(project),
        materializeScenarios: true
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setCountryEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function replaceMapObjectScale(
    armyScalePercent: number,
    buildingScalePercent: number,
    constructionScalePercent: number,
    flagScalePercent: number,
    flagsOnlyWithArmies?: boolean,
    placements?: Record<string, import('../../types/contracts').MapObjectTransform | null>
  ): Promise<boolean> {
    const values = [
      armyScalePercent,
      buildingScalePercent,
      constructionScalePercent,
      flagScalePercent
    ];
    if (
      values.some(
        (value) => !Number.isInteger(value) || value < 25 || value > 200 || value % 5 !== 0
      )
    ) {
      setInterfaceEditError(
        "地图对象缩放必须是 25% 到 200% 且以 5% 为步进的整数。",
        "map.object-scale.error.invalid-scale"
      );
      return false;
    }
    const rootPath = summary.value?.rootPath;
    if (!rootPath) return false;
    const command: InterfaceEditorCommand = {
      type: "replaceMapObjectScale",
      importId: MAP_OBJECT_SCALE_IMPORT_ID,
      armyScalePercent,
      buildingScalePercent,
      constructionScalePercent,
      flagScalePercent,
      ...(placements === undefined ? {} : { placements }),
      ...(flagsOnlyWithArmies === undefined ? {} : { flagsOnlyWithArmies })
    };
    return executeInterfaceMutation("replace-map-object-scale", command);
  }

  async function updateMapObjectPlacements(placements: Record<string, import('../../types/contracts').MapObjectTransform | null>): Promise<boolean> {
    const scale = context.mapObjectScale.value;
    if (!scale) return false;
    return replaceMapObjectScale(scale.armyScalePercent, scale.buildingScalePercent,
      scale.constructionScalePercent ?? scale.buildingScalePercent, scale.flagScalePercent, undefined, placements);
  }

  async function replaceAppIcons(sourcePath: string): Promise<boolean> {
    if (!sourcePath.trim()) {
      setInterfaceEditError(
        "应用图标源图路径不能为空。",
        "interface.workspace.error.app-icon-source-required"
      );
      return false;
    }
    return executeInterfaceMutation("replace-app-icons", {
      type: "replaceAppIcons",
      importId: APP_ICONS_IMPORT_ID,
      sourcePath: sourcePath.trim()
    });
  }

  async function replaceAppNames(value: string): Promise<boolean> {
    const normalized = value.trim();
    if (!normalized) {
      setInterfaceEditError(
        "应用名称不能为空。",
        "interface.workspace.error.app-name-required"
      );
      return false;
    }
    return executeInterfaceMutation("replace-app-names", {
      type: "replaceAppNames",
      importId: APP_NAMES_IMPORT_ID,
      value: normalized
    });
  }

  async function replaceAppBuildIdentity(
    packageName: string,
    versionCode: number,
    versionName: string
  ): Promise<boolean> {
    const normalizedPackageName = packageName.trim();
    const normalizedVersionName = versionName.trim();
    if (
      !normalizedPackageName ||
      !normalizedVersionName ||
      !Number.isSafeInteger(versionCode) ||
      versionCode < 1 ||
      versionCode > 4_294_967_295
    ) {
      setInterfaceEditError(
        "应用包名、版本号和版本名称必须完整且有效。",
        "interface.workspace.build-identity.error.invalid"
      );
      return false;
    }
    return executeInterfaceMutation("replace-app-build-identity", {
      type: "replaceAppBuildIdentity",
      importId: APP_BUILD_IDENTITY_IMPORT_ID,
      packageName: normalizedPackageName,
      versionCode,
      versionName: normalizedVersionName
    });
  }

  async function replaceMedalRules(rules: CanonicalMedalRules): Promise<boolean> {
    return executeMedalRulesMutation("replace-medal-rules", {
      type: "replaceMedalRules",
      importId: MEDAL_RULES_IMPORT_ID,
      rules
    });
  }

  async function resetMedalRules(): Promise<boolean> {
    return executeMedalRulesMutation("reset-medal-rules", {
      type: "resetMedalRules",
      importId: MEDAL_RULES_IMPORT_ID
    });
  }

  async function executeMedalRulesMutation(
    action: string,
    command: MedalRulesEditorCommand
  ): Promise<boolean> {
    const project = summary.value;
    if (!project || busyAction.value) return false;
    if (!medalRulesEditSupported.value) {
      setMedalRulesEditError(
        "当前工程没有可编辑的勋章规则。",
        "medals.error.unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setMedalRulesEditError(
        "浏览器预览不能写入勋章规则，请在 Tauri 应用中编辑。",
        "medals.error.preview"
      );
      return false;
    }

    busyAction.value = action;
    errorMessage.value = "";
    setMedalRulesEditError("");
    try {
      const result = await executeEditorCommand(project.revision, command);
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setMedalRulesEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function patchStringTableValues(
    updates: readonly StringTableValuePatch[]
  ): Promise<boolean> {
    if (updates.length < 1 || updates.length > 256) {
      setStringTablesEditError(
        "单次字符串表更新必须包含 1 到 256 项。",
        "string-tables.error.invalid-batch"
      );
      return false;
    }
    return executeStringTableMutation({
      type: "patchStringTableValues",
      importId: STRING_TABLES_IMPORT_ID,
      updates: updates.map((update) => ({ ...update }))
    });
  }

  async function executeStringTableMutation(
    command: StringTablesEditorCommand
  ): Promise<boolean> {
    const project = summary.value;
    if (!project || busyAction.value) return false;
    if (!stringTablesEditSupported.value) {
      setStringTablesEditError(
        "当前工程没有可编辑的字符串表。",
        "string-tables.error.unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setStringTablesEditError(
        "浏览器预览不能写入字符串表，请在 Tauri 应用中编辑。",
        "string-tables.error.preview"
      );
      return false;
    }

    busyAction.value = "patch-string-tables";
    errorMessage.value = "";
    setStringTablesEditError("");
    try {
      const result = await executeEditorCommand(project.revision, command);
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setStringTablesEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function mutateAssetLibrary(mutation: AssetLibraryMutation): Promise<boolean> {
    const project = summary.value;
    if (!project || busyAction.value) return false;
    if (!assetLibraryEditSupported.value) {
      setAssetLibraryEditError(
        "当前工程没有可编辑的素材库。",
        "asset-library.error.unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setAssetLibraryEditError(
        "浏览器预览不能写入统一素材库，请在 Tauri 应用中编辑。",
        "asset-library.error.preview"
      );
      return false;
    }

    const command: AssetLibraryEditorCommand = {
      type: "mutateAssetLibrary",
      importId: ASSET_LIBRARY_IMPORT_ID,
      mutation
    };
    busyAction.value = `asset-library-${mutation.type}`;
    errorMessage.value = "";
    setAssetLibraryEditError("");
    try {
      const result = await executeEditorCommand(project.revision, command);
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setAssetLibraryEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function exportAssetLibraryItem(assetId: string, targetPath: string): Promise<boolean> {
    const project = summary.value;
    if (!project || !assetLibraryEditSupported.value || !assetId || !targetPath.trim() || busyAction.value) {
      return false;
    }
    if (!isTauriRuntime()) {
      setAssetLibraryEditError(
        "浏览器预览不能导出素材库原始文件，请在 Tauri 应用中操作。",
        "asset-library.error.preview-export-item"
      );
      return false;
    }

    busyAction.value = "asset-library-export-item";
    errorMessage.value = "";
    exportResult.value = null;
    setAssetLibraryEditError("");
    try {
      const result = await invokeExportAssetLibraryItem(project.revision, {
        importId: ASSET_LIBRARY_IMPORT_ID,
        assetId,
        targetPath: targetPath.trim()
      });
      exportResult.value = result.value;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setAssetLibraryEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  function interfaceMutationSupported(command: InterfaceEditorCommand): boolean {
    switch (command.type) {
      case "putSoundEffect":
        return context.managedResources.value.some(resource => resource.importId === command.importId
          && resource.kind === "sound-effects");
      case "replaceMainMenuBackgrounds":
      case "restoreMainMenuBackgrounds":
        return mainMenuBackgroundEditSupported.value;
      case "replaceMainMenuTitleAtlases":
      case "restoreMainMenuTitleAtlases":
        return mainMenuTitleAtlasEditSupported.value;
      case "setMainMenuLayout":
        return mainMenuTitleAtlasEditSupported.value;
      case "putMainMenuElementVisual":
      case "restoreMainMenuElementVisual":
        return campaignCardAtlasEditSupported.value;
      case "replaceCampaignCardCompleteImage":
        return campaignCardAtlasEditSupported.value;
      case "putConquestButtonVisual":
        return canEditConquestButtonVisual(command.index);
      case "putConquestBackground":
        return canEditConquestBackground(command.index);
      case "setCampaignCardComposition":
        return campaignCardManagedTextEditSupported.value;
      case "putBattleMusic":
      case "removeBattleMusic":
      case "restoreBattleMusic":
      case "putScopedBattleMusic":
      case "removeScopedBattleMusic":
        return battleMusicEditSupported.value;
      case "replaceMapDisplay":
        return mapDisplayEditSupported.value;
      case "replaceMapObjectScale":
        return mapObjectScaleEditSupported.value;
      case "replaceAppIcons":
        return appIconEditSupported.value;
      case "replaceAppNames":
        return appNameEditSupported.value;
      case "replaceAppBuildIdentity":
        return appBuildIdentityEditSupported.value;
    }
  }

  async function executeInterfaceMutation(
    action: string,
    command: InterfaceEditorCommand
  ): Promise<boolean> {
    const project = summary.value;
    if (!project || busyAction.value) return false;
    if (!interfaceMutationSupported(command)) {
      setInterfaceEditError(
        "当前工程没有可编辑的界面资源。",
        "interface.workspace.error.unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setInterfaceEditError(
        "浏览器预览不能写入界面资源，请在 Tauri 应用中编辑。",
        "interface.workspace.error.preview"
      );
      return false;
    }

    busyAction.value = action;
    errorMessage.value = "";
    setInterfaceEditError("");
    try {
      const result = await executeEditorCommand(project.revision, command);
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setInterfaceEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }


  return {
    putSoundEffect,
    replaceMainMenuBackgrounds,
    restoreMainMenuBackgrounds,
    replaceMainMenuTitleAtlases,
    restoreMainMenuTitleAtlases,
    setMainMenuLayout,
    putMainMenuElementVisual,
    restoreMainMenuElementVisual,
    replaceCampaignCardCompleteImage,
    putConquestButtonVisual,
    putConquestBackground,
    setCampaignCardComposition,
    saveCampaignCardComposition,
    replaceBattleEntryButton,
    replaceBattleEntryTitle,
    generateBattleEntryTitle,
    removeOrphanBattleEntrySprites,
    executeBattleEntryAtlasMutation,
    replaceBattlePresentation,
    replaceBattleGlobalRules,
    replaceConquestGlobalRules,
    replaceConquestDisplayOrder,
    replaceConquestCountrySelectStyle,
    replaceBattlePanelCover,
    executeBattlePresentationMutation,
    putBattleMusic,
    removeBattleMusic,
    restoreBattleMusic,
    putScopedBattleMusic,
    removeScopedBattleMusic,
    replaceMapDisplay,
    createCountry,
    replaceCountryProfiles,
    replaceMapObjectScale,
    updateMapObjectPlacements,
    replaceAppIcons,
    replaceAppNames,
    replaceAppBuildIdentity,
    replaceMedalRules,
    resetMedalRules,
    executeMedalRulesMutation,
    patchStringTableValues,
    executeStringTableMutation,
    mutateAssetLibrary,
    exportAssetLibraryItem,
    interfaceMutationSupported,
    executeInterfaceMutation,
  };
}

export type WorkspaceResourceActions = ReturnType<typeof createWorkspaceResourceActions>;
