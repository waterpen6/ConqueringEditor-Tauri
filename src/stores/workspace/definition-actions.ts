import { importCommanderBundle as invokeImportCommanderBundle, isTauriRuntime, executeEditorCommand } from "../../services/tauri-client";
import { commandErrorMessage } from "../../i18n/command-error";
import { validateCardUiLayoutDraft } from "../../features/card-ui/model";
import { validateMainHudLayoutDraft } from "../../features/main-hud/model";
import { generalPortraitNameIssue } from "../../features/general-portraits/model";
import { isRuntimeCommanderName } from "../../features/commander-definitions/model";
import { buildArmyDefinitionIndex, cloneArmyDefinition as cloneArmyDefinitionValue, findArmyDefinition, mergeArmyDefinitionDraft, resolveIndexedArmyDefinition } from "../../features/armies/model";
import type { ArmyDefinitionIdentity, CanonicalArmyDefinitionPlacement, CanonicalCardDefinitionPlacement, CanonicalCardUiLayout, CanonicalCardUiTitle, CanonicalMainHudLayout, CanonicalCommanderDefinition, CardUiAssetSlot, CardUiTitleTextSource, CardDefinitionIdentity, MainHudElementId } from "../../types/contracts";
import { COUNTRY_DEFINITIONS_IMPORT_ID, CARD_UI_IMPORT_ID, MAIN_HUD_IMPORT_ID, GENERAL_PORTRAITS_IMPORT_ID, COUNTRY_VISUALS_IMPORT_ID, COMMANDER_DEFINITIONS_IMPORT_ID, artifactPathKey } from "./shared";
import type { WorkspaceCore } from "./core";
import type { GeneralPortraitEditorCommand, CountryVisualEditorCommand, CommanderDefinitionEditorCommand } from "./shared";
import type { WorkspaceProjectActions } from "./project-actions";

type PutCountryVisualSpriteCommand = Extract<
  CountryVisualEditorCommand,
  { type: "putCountryVisualSprite" }
>;
type RemoveCountryVisualSpriteCommand = Extract<
  CountryVisualEditorCommand,
  { type: "removeCountryVisualSprite" }
>;

export function createWorkspaceDefinitionActions(context: WorkspaceCore & WorkspaceProjectActions) {
  const { applyChangeSet, armyDefinitionEditSupported, busyAction, cardDefinitionEditSupported, cardUiEditSupported, cardVisualEditSupported, commanderDefinitionAddSupported, commanderDefinitionEditSupported, commanderDefinitions, commanderReferenceIndex, countryVisualEditSupported, countryVisuals, deployPlan, errorMessage, generalPortraitEditSupported, generalPortraits, importScenarioDescriptor, mainHudEditSupported, publishOperationWarnings, scenarioResources, setArmyDefinitionEditError, setCardDefinitionEditError, setCardUiEditError, setCommanderDefinitionEditError, setCountryVisualEditError, setGeneralPortraitEditError, setGlobalError, setMainHudEditError, summary } = context;

  async function putArmyDefinition(
    original: ArmyDefinitionIdentity | null,
    placement: CanonicalArmyDefinitionPlacement,
    baseline?: CanonicalArmyDefinitionPlacement
  ): Promise<boolean> {
    const latest = original && baseline ? findArmyDefinition(context.armyDefinitions.value, original) : null;
    const currentPlacement = latest && baseline
      ? { countryId: placement.countryId, definition: mergeArmyDefinitionDraft(latest.definition, baseline.definition, placement.definition) }
      : placement;
    return executeArmyDefinitionMutation(
      "put-army-definition",
      {
        type: "putArmyDefinition",
        importId: COUNTRY_DEFINITIONS_IMPORT_ID,
        original,
        placement: currentPlacement
      }
    );
  }

  async function setArmyDefinitionSprite(
    identity: ArmyDefinitionIdentity,
    spriteName: string,
    allowCreate: boolean
  ): Promise<boolean> {
    const catalog = context.armyDefinitions.value;
    const existing = findArmyDefinition(catalog, identity);
    const definition = existing?.definition ?? (allowCreate
      ? resolveIndexedArmyDefinition(buildArmyDefinitionIndex(catalog), [identity.countryId], identity.armyType)
      : null);
    if (!definition) {
      const message = "要绑定图片的兵种已被删除，请重新选择兵种。";
      setArmyDefinitionEditError(message);
      setGlobalError(message);
      return false;
    }
    const placement = { countryId: identity.countryId, definition: cloneArmyDefinitionValue(definition) };
    placement.definition.attributes.sprite = spriteName;
    return putArmyDefinition(existing ? identity : null, placement);
  }

  async function cloneArmyDefinition(
    source: ArmyDefinitionIdentity,
    target: ArmyDefinitionIdentity
  ): Promise<boolean> {
    return executeArmyDefinitionMutation(
      "clone-army-definition",
      {
        type: "cloneArmyDefinition",
        importId: COUNTRY_DEFINITIONS_IMPORT_ID,
        source,
        target
      }
    );
  }

  async function setArmyCombatRules(rules: import("../../types/contracts").ArmyCombatRules): Promise<boolean> {
    return executeArmyDefinitionMutation("set-army-combat-rules", {
      type: "setArmyCombatRules", importId: COUNTRY_DEFINITIONS_IMPORT_ID, rules
    });
  }

  function removeArmyCountry(countryId: string): Promise<boolean> {
    return executeArmyDefinitionMutation("remove-army-definition-country", {
      type: "removeArmyCountry", importId: COUNTRY_DEFINITIONS_IMPORT_ID, countryId
    });
  }

  async function removeArmyDefinition(identity: ArmyDefinitionIdentity): Promise<boolean> {
    return executeArmyDefinitionMutation(
      "remove-army-definition",
      {
        type: "removeArmyDefinition",
        importId: COUNTRY_DEFINITIONS_IMPORT_ID,
        identity
      }
    );
  }

  async function setArmyDefinitionCountries(
    source: ArmyDefinitionIdentity,
    countryIds: readonly string[]
  ): Promise<boolean> {
    return executeArmyDefinitionMutation(
      "set-army-definition-countries",
      {
        type: "setArmyDefinitionCountries",
        importId: COUNTRY_DEFINITIONS_IMPORT_ID,
        source,
        countryIds: [...countryIds]
      }
    );
  }

  async function executeArmyDefinitionMutation(
    action: string,
    command: Extract<
      import("../../types/contracts").EditorCommand,
      {
        type:
          | "putArmyDefinition"
          | "cloneArmyDefinition"
          | "removeArmyDefinition"
          | "removeArmyCountry"
          | "setArmyDefinitionCountries"
          | "setArmyCombatRules";
      }
    >
  ): Promise<boolean> {
    const project = summary.value;
    if (!project || busyAction.value) return false;
    if (!armyDefinitionEditSupported.value) {
      setArmyDefinitionEditError(
        "当前工程没有可编辑的兵种定义。",
        "armies.workspace.error.unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setArmyDefinitionEditError(
        "浏览器预览不能写入兵种定义，请在 Tauri 应用中编辑。",
        "armies.workspace.error.preview"
      );
      return false;
    }

    busyAction.value = action;
    errorMessage.value = "";
    setArmyDefinitionEditError("");
    try {
      const result = await executeEditorCommand(project.revision, command);
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setArmyDefinitionEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function putCardDefinition(
    original: CardDefinitionIdentity | null,
    placement: CanonicalCardDefinitionPlacement
  ): Promise<boolean> {
    return executeCardDefinitionMutation("put-card-definition", {
      type: "putCardDefinition",
      importId: COUNTRY_DEFINITIONS_IMPORT_ID,
      original,
      placement
    });
  }

  async function cloneCardDefinition(
    source: CardDefinitionIdentity,
    target: CardDefinitionIdentity
  ): Promise<boolean> {
    return executeCardDefinitionMutation("clone-card-definition", {
      type: "cloneCardDefinition",
      importId: COUNTRY_DEFINITIONS_IMPORT_ID,
      source,
      target
    });
  }

  async function removeCardDefinition(identity: CardDefinitionIdentity): Promise<boolean> {
    return executeCardDefinitionMutation("remove-card-definition", {
      type: "removeCardDefinition",
      importId: COUNTRY_DEFINITIONS_IMPORT_ID,
      identity
    });
  }

  async function setCardDefinitionCountries(
    source: CardDefinitionIdentity,
    countryIds: readonly string[]
  ): Promise<boolean> {
    return executeCardDefinitionMutation("set-card-definition-countries", {
      type: "setCardDefinitionCountries",
      importId: COUNTRY_DEFINITIONS_IMPORT_ID,
      source,
      countryIds: [...countryIds]
    });
  }

  async function reorderCardDefinitions(
    countryId: string,
    orderedIdentities: readonly CardDefinitionIdentity[]
  ): Promise<boolean> {
    return executeCardDefinitionMutation("reorder-card-definitions", {
      type: "reorderCardDefinitions",
      importId: COUNTRY_DEFINITIONS_IMPORT_ID,
      countryId,
      orderedIdentities: orderedIdentities.map((identity) => ({ ...identity }))
    });
  }

  async function putCardVisual(
    cardIdentity: CardDefinitionIdentity,
    sourcePath: string,
    completeCard = false
  ): Promise<boolean> {
    if (!sourcePath.trim()) {
      setCardDefinitionEditError(
        "请选择要导入的卡牌图片。",
        "cards.workspace.error.visual-source-required"
      );
      return false;
    }
    if (!cardVisualEditSupported.value) {
      setCardDefinitionEditError(
        "当前工程没有完整的 cardtex_hd 受管 Atlas，不能安全编辑卡牌图片。",
        "cards.workspace.error.visual-unsupported"
      );
      return false;
    }
    return executeCardDefinitionMutation("put-card-definition-visual", {
      type: "putCardVisual",
      importId: COUNTRY_DEFINITIONS_IMPORT_ID,
      cardIdentity,
      sourcePath: sourcePath.trim(),
      completeCard
    });
  }

  async function executeCardDefinitionMutation(
    action: string,
    command: Extract<
      import("../../types/contracts").EditorCommand,
      {
        type:
          | "putCardDefinition"
          | "cloneCardDefinition"
          | "removeCardDefinition"
          | "setCardDefinitionCountries"
          | "reorderCardDefinitions"
          | "putCardVisual";
      }
    >
  ): Promise<boolean> {
    const project = summary.value;
    if (!project || busyAction.value) return false;
    if (!cardDefinitionEditSupported.value) {
      setCardDefinitionEditError(
        "当前工程没有可编辑的卡片定义。",
        "cards.workspace.error.unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setCardDefinitionEditError(
        "浏览器预览不能写入卡片定义，请在 Tauri 应用中编辑。",
        "cards.workspace.error.preview"
      );
      return false;
    }

    busyAction.value = action;
    errorMessage.value = "";
    setCardDefinitionEditError("");
    try {
      const result = await executeEditorCommand(project.revision, command);
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setCardDefinitionEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function replaceCardUiLayout(layout: CanonicalCardUiLayout): Promise<boolean> {
    const issues = validateCardUiLayoutDraft(layout);
    if (issues.length) {
      setCardUiEditError(
        `Card UI 布局含 ${issues.length} 个无效字段。`,
        "card-ui.workspace.error.invalid-layout",
        { count: issues.length, field: issues[0]?.field ?? "layout" }
      );
      return false;
    }
    return executeCardUiMutation("replace-card-ui-layout", {
      type: "replaceCardUiLayout",
      importId: CARD_UI_IMPORT_ID,
      layout
    });
  }

  async function putCardUiAsset(
    slot: CardUiAssetSlot,
    sourcePath: string
  ): Promise<boolean> {
    if (!sourcePath.trim()) {
      setCardUiEditError(
        "Card UI 素材源路径不能为空。",
        "card-ui.workspace.error.source-required"
      );
      return false;
    }
    return executeCardUiMutation("put-card-ui-asset", {
      type: "putCardUiAsset",
      importId: CARD_UI_IMPORT_ID,
      slot,
      sourcePath: sourcePath.trim()
    });
  }

  async function removeCardUiAsset(slot: CardUiAssetSlot): Promise<boolean> {
    return executeCardUiMutation("remove-card-ui-asset", {
      type: "removeCardUiAsset",
      importId: CARD_UI_IMPORT_ID,
      slot
    });
  }

  async function putCardUiTitleAssets(
    cardId: number,
    backgroundSourcePath: string,
    textSourcePath: string
  ): Promise<boolean> {
    if (!Number.isInteger(cardId) || cardId < 0 || cardId > 127) {
      setCardUiEditError(
        "Card UI 运行时 ID 必须在 0 到 127 之间。",
        "card-ui.workspace.error.title-id"
      );
      return false;
    }
    if (!backgroundSourcePath.trim() || !textSourcePath.trim()) {
      setCardUiEditError(
        "Card UI 标题底图与文字图都必须选择。",
        "card-ui.workspace.error.title-sources-required"
      );
      return false;
    }
    return executeCardUiMutation("put-card-ui-title-assets", {
      type: "putCardUiTitleAssets",
      importId: CARD_UI_IMPORT_ID,
      cardId,
      backgroundSourcePath: backgroundSourcePath.trim(),
      textSourcePath: textSourcePath.trim()
    });
  }

  async function generateCardUiTitleAssets(
    cardIdentity: CardDefinitionIdentity,
    source: CardUiTitleTextSource,
    titleText: string,
    style: CanonicalCardUiTitle,
    rendererIdentity: string,
    textPngBytes: number[]
  ): Promise<boolean> {
    const runtimeId = Number(cardIdentity.id);
    if (
      !/^(?:0|[1-9]\d{0,2})$/.test(cardIdentity.id)
      || !Number.isInteger(runtimeId)
      || runtimeId > 127
    ) {
      setCardUiEditError(
        "Card UI 运行时 ID 必须是 0 到 127 的无前导零整数。",
        "card-ui.workspace.error.title-id"
      );
      return false;
    }
    if (
      !titleText.trim()
      || Array.from(titleText).length > 256
      || /\p{Cc}/u.test(titleText)
    ) {
      setCardUiEditError(
        "Card UI 标题文字必须为 1 到 256 个非控制字符。",
        "card-ui.workspace.error.title-text"
      );
      return false;
    }
    if (
      !rendererIdentity.trim()
      || textPngBytes.length < 8
      || textPngBytes.length > 20 * 1024 * 1024
      || textPngBytes.some((byte) => !Number.isInteger(byte) || byte < 0 || byte > 255)
    ) {
      setCardUiEditError(
        "Card UI 标题栅格不是有效的受控 PNG 字节流。",
        "card-ui.workspace.error.title-raster"
      );
      return false;
    }
    return executeCardUiMutation("generate-card-ui-title-assets", {
      type: "generateCardUiTitleAssets",
      importId: CARD_UI_IMPORT_ID,
      cardIdentity,
      source,
      titleText,
      style,
      rendererIdentity,
      textPngBytes
    });
  }

  async function removeCardUiTitleAssets(cardId: number): Promise<boolean> {
    return executeCardUiMutation("remove-card-ui-title-assets", {
      type: "removeCardUiTitleAssets",
      importId: CARD_UI_IMPORT_ID,
      cardId
    });
  }

  async function executeCardUiMutation(
    action: string,
    command: Extract<
      import("../../types/contracts").EditorCommand,
      {
        type:
          | "replaceCardUiLayout"
          | "putCardUiAsset"
          | "removeCardUiAsset"
          | "putCardUiTitleAssets"
          | "generateCardUiTitleAssets"
          | "removeCardUiTitleAssets"
      }
    >
  ): Promise<boolean> {
    const project = summary.value;
    if (!project || busyAction.value) return false;
    if (!cardUiEditSupported.value) {
      setCardUiEditError(
        "当前工程没有可编辑的卡片界面数据。",
        "card-ui.workspace.error.unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setCardUiEditError(
        "浏览器预览不能写入 Card UI，请在 Tauri 应用中编辑。",
        "card-ui.workspace.error.preview"
      );
      return false;
    }

    busyAction.value = action;
    errorMessage.value = "";
    setCardUiEditError("");
    try {
      const result = await executeEditorCommand(project.revision, command);
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setCardUiEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function replaceMainHudLayout(layout: CanonicalMainHudLayout): Promise<boolean> {
    const issues = validateMainHudLayoutDraft(layout);
    if (issues.length) {
      setMainHudEditError(
        `主 HUD 布局含 ${issues.length} 个无效字段。`,
        "main-hud.workspace.error.invalid-layout",
        { count: issues.length, field: issues[0]?.field ?? "layout" }
      );
      return false;
    }
    return executeMainHudMutation("replace-main-hud-layout", {
      type: "replaceMainHudLayout",
      importId: MAIN_HUD_IMPORT_ID,
      layout
    });
  }

  async function putMainHudAsset(
    element: MainHudElementId,
    sourcePath: string,
    countryTarget?: import("../../types/contracts").CountrySelectContentTarget
  ): Promise<boolean> {
    if (!sourcePath.trim()) {
      setMainHudEditError(
        "主 HUD 素材源路径不能为空。",
        "main-hud.workspace.error.source-required"
      );
      return false;
    }
    return executeMainHudMutation("put-main-hud-asset", {
      type: "putMainHudAsset",
      importId: MAIN_HUD_IMPORT_ID,
      element,
      sourcePath: sourcePath.trim(),
      ...(countryTarget ? { countryTarget } : {})
    });
  }

  async function removeMainHudAsset(element: MainHudElementId, countryTarget?: import("../../types/contracts").CountrySelectContentTarget): Promise<boolean> {
    return executeMainHudMutation("remove-main-hud-asset", {
      type: "removeMainHudAsset",
      importId: MAIN_HUD_IMPORT_ID,
      element,
      ...(countryTarget ? { countryTarget } : {})
    });
  }

  async function executeMainHudMutation(
    action: string,
    command: Extract<
      import("../../types/contracts").EditorCommand,
      { type: "replaceMainHudLayout" | "putMainHudAsset" | "removeMainHudAsset" }
    >
  ): Promise<boolean> {
    const project = summary.value;
    if (!project || busyAction.value) return false;
    if (!mainHudEditSupported.value) {
      setMainHudEditError(
        "当前工程没有可编辑的主界面数据。",
        "main-hud.workspace.error.unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setMainHudEditError(
        "浏览器预览不能写入主 HUD，请在 Tauri 应用中编辑。",
        "main-hud.workspace.error.preview"
      );
      return false;
    }

    busyAction.value = action;
    errorMessage.value = "";
    setMainHudEditError("");
    try {
      const result = await executeEditorCommand(project.revision, command);
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setMainHudEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function replaceGeneralPortrait(name: string, sourcePath: string): Promise<boolean> {
    const normalizedName = name.trim();
    if (!normalizedName) {
      setGeneralPortraitEditError(
        "请选择要替换的将领立绘。",
        "general-portraits.error.target-required"
      );
      return false;
    }
    if (!sourcePath.trim()) {
      setGeneralPortraitEditError(
        "请选择要导入的将领立绘图片。",
        "general-portraits.error.source-required"
      );
      return false;
    }
    if (!generalPortraits.value?.portraits.some(
      (portrait) => portrait.name === normalizedName && portrait.resolvedFileName
    )) {
      setGeneralPortraitEditError(
        "目标将领立绘不存在、缺少物理图片或已经失效。",
        "general-portraits.error.target-missing"
      );
      return false;
    }
    return executeGeneralPortraitMutation("replace-general-portrait", {
      type: "replaceGeneralPortrait",
      importId: GENERAL_PORTRAITS_IMPORT_ID,
      name: normalizedName,
      sourcePath: sourcePath.trim()
    });
  }

  async function putCountryVisualSprite(
    payload: Omit<PutCountryVisualSpriteCommand, "type" | "importId">
  ): Promise<boolean> {
    const project = summary.value;
    if (!project || busyAction.value) return false;

    const descriptorFile = payload.descriptorFile.trim();
    const spriteName = payload.spriteName.trim();
    const templateSpriteName = payload.templateSpriteName?.trim() || undefined;
    const resizeCurrent = payload.sourceKind === "currentSprite";
    const sourcePath = resizeCurrent ? "" : payload.sourcePath?.trim() ?? "";
    if (!descriptorFile || !spriteName) {
      setCountryVisualEditError(
        "请选择要写入的国家视觉图集与精灵。",
        "country-visuals.error.target-required"
      );
      return false;
    }
    if (resizeCurrent && ![payload.width, payload.height].every(
      (value) => Number.isInteger(value) && value! >= 1 && value! <= 8192
    )) {
      setCountryVisualEditError("兵模宽高必须是 1 到 8192 之间的整数。");
      return false;
    }
    if (!resizeCurrent && !sourcePath) {
      setCountryVisualEditError(
        "请选择要导入的图片。",
        "country-visuals.error.source-required"
      );
      return false;
    }
    if (!countryVisualEditSupported.value) {
      setCountryVisualEditError(
        "当前工程没有完整且可编辑的国家图片资源。",
        "country-visuals.error.unsupported"
      );
      return false;
    }
    const atlas = countryVisuals.value?.atlases.find(
      (candidate) => candidate.descriptorFile === descriptorFile
    );
    const targetExists = atlas?.sprites.some((sprite) => sprite.name === spriteName) === true;
    const templateExists = templateSpriteName
      ? atlas?.sprites.some((sprite) => sprite.name === templateSpriteName) === true
      : false;
    if (!atlas || (!targetExists && !templateExists)) {
      setCountryVisualEditError(
        "目标精灵不存在，且没有可用于创建它的模板。",
        "country-visuals.error.target-missing"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setCountryVisualEditError(
        "浏览器预览不能写入国家视觉资源，请在 Tauri 应用中编辑。",
        "country-visuals.error.preview"
      );
      return false;
    }

    busyAction.value = "put-country-visual-sprite";
    errorMessage.value = "";
    setCountryVisualEditError("");
    try {
      
      const { sourcePath: _payloadSource, ...rest } = payload;
      const result = await executeEditorCommand(project.revision, {
        type: "putCountryVisualSprite",
        importId: COUNTRY_VISUALS_IMPORT_ID,
        ...rest,
        descriptorFile,
        spriteName,
        ...(templateSpriteName ? { templateSpriteName } : {}),
        ...(resizeCurrent ? { sourceKind: "currentSprite" as const } : { sourcePath })
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setCountryVisualEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function removeCountryVisualSprite(
    payload: Omit<RemoveCountryVisualSpriteCommand, "type" | "importId">
  ): Promise<boolean> {
    const project = summary.value;
    if (!project || busyAction.value) return false;

    const descriptorFile = payload.descriptorFile.trim();
    const spriteName = payload.spriteName.trim();
    if (descriptorFile !== "selcountry_hd.xml"
      || !/^newflag_.+\.png$/u.test(spriteName)) {
      setCountryVisualEditError(
        "只能删除欧三页面中已经配置的新国旗。",
        "country-visuals.error.remove-target"
      );
      return false;
    }
    if (!countryVisualEditSupported.value) {
      setCountryVisualEditError(
        "当前工程没有完整且可编辑的国家图片资源。",
        "country-visuals.error.unsupported"
      );
      return false;
    }
    const atlas = countryVisuals.value?.atlases.find(
      (candidate) => candidate.descriptorFile === descriptorFile
    );
    if (!atlas?.sprites.some((sprite) => sprite.name === spriteName)) {
      setCountryVisualEditError(
        "要删除的新国旗不存在或已经被删除。",
        "country-visuals.error.target-missing"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setCountryVisualEditError(
        "浏览器预览不能删除国家视觉资源，请在 Tauri 应用中编辑。",
        "country-visuals.error.preview"
      );
      return false;
    }

    busyAction.value = "remove-country-visual-sprite";
    errorMessage.value = "";
    setCountryVisualEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "removeCountryVisualSprite",
        importId: COUNTRY_VISUALS_IMPORT_ID,
        descriptorFile,
        spriteName
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setCountryVisualEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function putCountryFlagVisual(countryId: string, sourcePath: string): Promise<boolean> {
    const project = summary.value;
    if (!project || busyAction.value) return false;
    const normalizedCountryId = countryId.trim();
    const normalizedSourcePath = sourcePath.trim();
    if (!normalizedCountryId) {
      setCountryVisualEditError(
        "请选择要更新旗帜的国家。",
        "country-visuals.flag.error.country-required"
      );
      return false;
    }
    if (!normalizedSourcePath) {
      setCountryVisualEditError(
        "请选择要导入的旗帜图片。",
        "country-visuals.error.source-required"
      );
      return false;
    }
    if (!countryVisualEditSupported.value) {
      setCountryVisualEditError(
        "当前工程没有完整且可编辑的国家图片资源。",
        "country-visuals.error.unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setCountryVisualEditError(
        "浏览器预览不能写入国家视觉资源，请在 Tauri 应用中编辑。",
        "country-visuals.error.preview"
      );
      return false;
    }

    busyAction.value = "put-country-flag-visual";
    errorMessage.value = "";
    setCountryVisualEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "putCountryFlagVisual",
        importId: COUNTRY_VISUALS_IMPORT_ID,
        countryId: normalizedCountryId,
        sourcePath: normalizedSourcePath
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setCountryVisualEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function addGeneralPortrait(name: string, sourcePath: string): Promise<boolean> {
    const existingNames = generalPortraits.value?.portraits.map((portrait) => portrait.name) ?? [];
    const nameIssue = generalPortraitNameIssue(name, existingNames);
    if (nameIssue === "required") {
      setGeneralPortraitEditError(
        "请输入新增将领名称。",
        "general-portraits.add.error.required"
      );
      return false;
    }
    if (nameIssue === "duplicate") {
      setGeneralPortraitEditError(
        "该将领名称已存在。",
        "general-portraits.add.error.duplicate"
      );
      return false;
    }
    if (nameIssue === "format") {
      setGeneralPortraitEditError(
        "将领名称必须使用规范单空格，且不能包含 XML 保留标点。",
        "general-portraits.add.error.format"
      );
      return false;
    }
    if (!sourcePath.trim()) {
      setGeneralPortraitEditError(
        "请选择要导入的将领立绘图片。",
        "general-portraits.error.source-required"
      );
      return false;
    }
    return executeGeneralPortraitMutation("add-general-portrait", {
      type: "addGeneralPortrait",
      importId: GENERAL_PORTRAITS_IMPORT_ID,
      name,
      sourcePath: sourcePath.trim()
    });
  }

  async function executeGeneralPortraitMutation(
    action: string,
    command: GeneralPortraitEditorCommand
  ): Promise<boolean> {
    const project = summary.value;
    if (!project || busyAction.value) return false;
    if (!generalPortraitEditSupported.value) {
      setGeneralPortraitEditError(
        "当前工程没有完整且可编辑的将领立绘。",
        "general-portraits.error.unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setGeneralPortraitEditError(
        "浏览器预览不能写入将领立绘，请在 Tauri 应用中编辑。",
        "general-portraits.error.preview"
      );
      return false;
    }

    busyAction.value = action;
    errorMessage.value = "";
    setGeneralPortraitEditError("");
    try {
      const result = await executeEditorCommand(project.revision, command);
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setGeneralPortraitEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  function commanderDefinitionRangeIssue(
    definition: CanonicalCommanderDefinition
  ): string | null {
    const values = [
      ["rank", definition.rank, 14],
      ["infantry", definition.infantry, 3],
      ["airForce", definition.airForce, 3],
      ["artillery", definition.artillery, 3],
      ["armour", definition.armour, 3],
      ["navy", definition.navy, 3],
      ["honour", definition.honour, 3]
    ] as const;
    return values.find(([, value, maximum]) =>
      !Number.isInteger(value) || value < 0 || value > maximum
    )?.[0] ?? null;
  }

  async function addCommanderDefinition(
    definition: CanonicalCommanderDefinition
  ): Promise<boolean> {
    if (!commanderDefinitionAddSupported.value) {
      setCommanderDefinitionEditError(
        "新增将领需要可编辑的 commanderdef.xml 和完整的受管立绘库存。",
        "general-portraits.commander-definitions.add.error.unsupported"
      );
      return false;
    }
    const portrait = generalPortraits.value?.portraits.find(
      (candidate) => candidate.name === definition.name
    );
    if (!portrait || !portrait.resolvedFileName || !portrait.byteLength || !portrait.sha256) {
      setCommanderDefinitionEditError(
        "所选身份没有完整且精确同名的受管立绘。",
        "general-portraits.commander-definitions.add.error.portrait-missing"
      );
      return false;
    }
    if (!isRuntimeCommanderName(definition.name)) {
      setCommanderDefinitionEditError(
        "将领身份不符合 commanderdef.xml 的名称合同。",
        "general-portraits.commander-definitions.add.error.name"
      );
      return false;
    }
    const duplicate = commanderDefinitions.value?.commanders.some(
      (candidate) => candidate.name.toLowerCase() === definition.name.toLowerCase()
    );
    if (duplicate) {
      setCommanderDefinitionEditError(
        "该将领定义已经存在。",
        "general-portraits.commander-definitions.add.error.duplicate"
      );
      return false;
    }
    if ((commanderDefinitions.value?.commanders.length ?? 0) >= 1024) {
      setCommanderDefinitionEditError(
        "将领定义数量已经达到安全上限。",
        "general-portraits.commander-definitions.add.error.limit"
      );
      return false;
    }
    if (
      definition.country.trim() !== definition.country
      || !/^[A-Za-z0-9_-]{1,32}$/u.test(definition.country)
    ) {
      setCommanderDefinitionEditError(
        "国家标识必须是 1..32 个 ASCII 字母、数字、下划线或连字符。",
        "general-portraits.commander-definitions.add.error.country"
      );
      return false;
    }
    const invalidField = commanderDefinitionRangeIssue(definition);
    if (invalidField) {
      setCommanderDefinitionEditError(
        `${invalidField} 超出运行时安全范围。`,
        "general-portraits.commander-definitions.error.range",
        { field: invalidField }
      );
      return false;
    }
    const safeDefinition: CanonicalCommanderDefinition = {
      name: portrait.name,
      country: definition.country,
      rank: definition.rank,
      infantry: definition.infantry,
      airForce: definition.airForce,
      artillery: definition.artillery,
      armour: definition.armour,
      navy: definition.navy,
      honour: definition.honour,
      extensionsPresent: false,
      sourceAttributes: {}
    };
    return executeCommanderDefinitionMutation("add-commander-definition", {
      type: "addCommanderDefinition",
      importId: COMMANDER_DEFINITIONS_IMPORT_ID,
      definition: safeDefinition
    });
  }

  async function importCommanderBundle(sourcePath: string) {
    const project = summary.value;
    const normalizedSourcePath = sourcePath.trim();
    if (!project || busyAction.value || !normalizedSourcePath) return null;
    if (!commanderDefinitionAddSupported.value || !generalPortraitEditSupported.value) {
      setCommanderDefinitionEditError(
        "当前工程没有完整且可合并的将领立绘与设置。",
        "general-portraits.commander-definitions.bundle.unavailable"
      );
      return null;
    }
    if (!isTauriRuntime()) {
      setCommanderDefinitionEditError(
        "网页预览不能导入将领素材整包，请在桌面应用中操作。",
        "general-portraits.commander-definitions.bundle.preview"
      );
      return null;
    }
    busyAction.value = "import-commander-bundle";
    errorMessage.value = "";
    setCommanderDefinitionEditError("");
    setGeneralPortraitEditError("");
    try {
      const result = await invokeImportCommanderBundle(project.revision, {
        sourcePath: normalizedSourcePath
      });
      applyChangeSet(result.value.changeSet);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return result.value;
    } catch (error) {
      const message = commandErrorMessage(error);
      setCommanderDefinitionEditError(message);
      setGeneralPortraitEditError(message);
      setGlobalError(message);
      return null;
    } finally {
      busyAction.value = null;
    }
  }

  async function replaceCommanderDefinition(
    definition: CanonicalCommanderDefinition
  ): Promise<boolean> {
    const current = commanderDefinitions.value?.commanders.find(
      (candidate) => candidate.name === definition.name
    );
    if (!current) {
      setCommanderDefinitionEditError(
        "目标将领配置不存在或已经失效。",
        "general-portraits.commander-definitions.error.target-missing"
      );
      return false;
    }
    if (current.extensionsPresent) {
      setCommanderDefinitionEditError(
        "目标将领包含未建模 XML 扩展，不能无损改写。",
        "general-portraits.commander-definitions.error.extensions"
      );
      return false;
    }
    if (
      definition.country.trim() !== definition.country
      || !/^[A-Za-z0-9_-]{1,32}$/u.test(definition.country)
    ) {
      setCommanderDefinitionEditError(
        "国家标识必须是 1..32 个 ASCII 字母、数字、下划线或连字符。",
        "general-portraits.commander-definitions.add.error.country"
      );
      return false;
    }
    const invalidField = commanderDefinitionRangeIssue(definition);
    if (invalidField) {
      setCommanderDefinitionEditError(
        `${invalidField} 超出运行时安全范围。`,
        "general-portraits.commander-definitions.error.range",
        { field: invalidField }
      );
      return false;
    }
    const safeDefinition: CanonicalCommanderDefinition = {
      ...current,
      country: definition.country,
      rank: definition.rank,
      infantry: definition.infantry,
      airForce: definition.airForce,
      artillery: definition.artillery,
      armour: definition.armour,
      navy: definition.navy,
      honour: definition.honour
    };
    return executeCommanderDefinitionMutation("replace-commander-definition", {
      type: "replaceCommanderDefinition",
      importId: COMMANDER_DEFINITIONS_IMPORT_ID,
      definition: safeDefinition
    });
  }

  async function renameCommanderIdentity(currentName: string, newName: string): Promise<boolean> {
    const project = summary.value;
    const index = commanderReferenceIndex.value;
    const identity = index?.identities.find((candidate) => candidate.name === currentName);
    const gate = identity?.operationGates.find((candidate) => candidate.operation === "rename");
    if (!project || busyAction.value) return false;
    if (!gate?.supported) {
      setCommanderDefinitionEditError(
        "全局引用索引尚未达到可安全重命名状态。",
        "general-portraits.commander-definitions.rename.error.blocked"
      );
      return false;
    }
    if (!isRuntimeCommanderName(newName)) {
      setCommanderDefinitionEditError(
        "新身份必须为 1 到 19 字节、首尾无空白且不含控制字符。",
        "general-portraits.commander-definitions.rename.error.name"
      );
      return false;
    }
    if (newName === currentName) return true;
    if (index?.identities.some(
      (candidate) => candidate.name !== currentName
        && candidate.name.toLocaleLowerCase() === newName.toLocaleLowerCase()
    )) {
      setCommanderDefinitionEditError(
        "目标指挥官身份已经存在。",
        "general-portraits.commander-definitions.rename.error.duplicate"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setCommanderDefinitionEditError(
        "浏览器预览不能执行跨资源身份重命名，请在 Tauri 应用中操作。",
        "general-portraits.commander-definitions.rename.error.preview"
      );
      return false;
    }

    const referencedPaths = new Set(
      (index?.references ?? [])
        .filter((reference) => reference.identity === currentName && (
          reference.kind === "scenario-country" || reference.kind === "scenario-dialogue"
        ))
        .map((reference) => reference.resourcePath)
    );
    const resources = [...referencedPaths].map((path) => scenarioResources.value.find(
      (resource) => artifactPathKey(resource.relativePath) === artifactPathKey(path)
    ));
    if (resources.some((resource) => !resource)) {
      setCommanderDefinitionEditError(
        "引用索引包含已失效的场景资源。",
        "general-portraits.commander-definitions.rename.error.scenario-missing"
      );
      return false;
    }

    busyAction.value = "rename-commander-identity";
    errorMessage.value = "";
    setCommanderDefinitionEditError("");
    try {
      for (const resource of resources) {
        if (!resource) continue;
        const imported = await importScenarioDescriptor(resource, false);
        publishOperationWarnings(imported.warnings);
      }
      const result = await executeEditorCommand(project.revision, {
        type: "renameCommanderIdentity",
        importId: COMMANDER_DEFINITIONS_IMPORT_ID,
        currentName,
        newName
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setCommanderDefinitionEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function executeCommanderDefinitionMutation(
    action: string,
    command: CommanderDefinitionEditorCommand
  ): Promise<boolean> {
    const project = summary.value;
    if (!project || busyAction.value) return false;
    if (!commanderDefinitionEditSupported.value) {
      setCommanderDefinitionEditError(
        "当前工程没有可编辑的将领配置。",
        "general-portraits.commander-definitions.error.unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setCommanderDefinitionEditError(
        "浏览器预览不能写入将领配置，请在 Tauri 应用中编辑。",
        "general-portraits.commander-definitions.error.preview"
      );
      return false;
    }

    busyAction.value = action;
    errorMessage.value = "";
    setCommanderDefinitionEditError("");
    try {
      const result = await executeEditorCommand(project.revision, command);
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setCommanderDefinitionEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }


  return {
    putArmyDefinition,
    setArmyDefinitionSprite,
    setArmyCombatRules,
    cloneArmyDefinition,
    removeArmyDefinition,
    removeArmyCountry,
    setArmyDefinitionCountries,
    executeArmyDefinitionMutation,
    putCardDefinition,
    cloneCardDefinition,
    removeCardDefinition,
    setCardDefinitionCountries,
    reorderCardDefinitions,
    putCardVisual,
    executeCardDefinitionMutation,
    replaceCardUiLayout,
    putCardUiAsset,
    removeCardUiAsset,
    putCardUiTitleAssets,
    generateCardUiTitleAssets,
    removeCardUiTitleAssets,
    executeCardUiMutation,
    replaceMainHudLayout,
    putMainHudAsset,
    removeMainHudAsset,
    executeMainHudMutation,
    replaceGeneralPortrait,
    putCountryVisualSprite,
    removeCountryVisualSprite,
    putCountryFlagVisual,
    addGeneralPortrait,
    executeGeneralPortraitMutation,
    commanderDefinitionRangeIssue,
    addCommanderDefinition,
    importCommanderBundle,
    replaceCommanderDefinition,
    renameCommanderIdentity,
    executeCommanderDefinitionMutation,
  };
}

export type WorkspaceDefinitionActions = ReturnType<typeof createWorkspaceDefinitionActions>;
