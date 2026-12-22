import { scenarioPaintCountries } from "../features/countries/paint-targets";
import { STRUCTURE_BRUSH_TARGETS } from "../map-tools/controllers/scenario-structure-brush";
import {
  SCENARIO_AREA_BRUSH_CLOSED,
  SCENARIO_AREA_BRUSH_OPEN,
  SCENARIO_AREA_BRUSH_NEUTRAL
} from "../map-tools/controllers/scenario-area-brush";
import {
  BadgeMinus,
  BadgePlus,
  Building2,
  CircleDollarSign,
  Eye,
  Flag,
  MoveRight,
  Paintbrush,
  Power,
  Shield,
  SlidersHorizontal,
  Trash2,
  UserPlus
} from "@lucide/vue";
import {
  countryDisplayName
} from "../features/countries/model";
import { isFactionAlliance } from "../features/countries/alliance";
import {
  createScenarioArmyDraftFromPreset,
  placeableScenarioArmyTypes,
  refreshScenarioArmyPresetFromDefinition
} from "../features/scenario-army-presets";
import { displayArmyName } from "../features/display-names/model";
import {
  createScenarioAreaObjectState,
  MAX_AREA_ARMIES
} from "../features/scenario-objects/model";
import {
  LOCALE_MESSAGE_BUNDLE_API_VERSION,
  type LocaleMessageBundleContribution
} from "../i18n/contracts";
import type {
  CanonicalScenarioArea,
  CanonicalScenarioCountry,
  ImportPreview,
  ScenarioMode
} from "../types/contracts";
import { useScenarioArmyPresetStore } from "../stores/scenario-army-presets";
import {
  MAP_CONTEXT_ACTION_API_VERSION,
  type MapContextActionChoice,
  type MapContextActionContext,
  type MapContextActionContribution,
  type MapContextArmyEffect,
  type MapContextArmyEffectOperation
} from "./contracts";

const NO_COUNTRY_CHOICE = "no-country";
const ENABLE_AREA_CHOICE = "enabled";
const DISABLE_AREA_CHOICE = "disabled";
const ARMY_ASSAULT_CHOICE = "army-buff:assault";
const ARMY_DEFENSE_CHOICE = "army-buff:defense";
const ARMY_TRANSPORT_CHOICE = "army-buff:transport";
const ARMY_RANK_CHOICE = "army-rank:cycle";
const DEFAULT_ARMY_PRESET_CHOICE = "army-preset:default";
const CREATE_ALLIANCE_CHOICE = "alliance:create";
const SCENARIO_AREA_SECTION_CHOICES = ["structure", "armies"] as const;

export function scenarioObjectTuningContextAction(mode: ScenarioMode): MapContextActionContribution {
  return {
    apiVersion: MAP_CONTEXT_ACTION_API_VERSION, id: `tune-map-objects-${mode}`, label: '微调位置',
    description: '调整兵模、底座、血条、建筑、工事和旗帜的位置与大小', order: 35, group: 'object-tuning',
    icon: SlidersHorizontal, focusTarget: 'canvas',
    visible: context => scenarioDocumentState(context, mode) !== null && !!context.beginObjectTuning,
    execute: context => { if (!context.signal.aborted) context.beginObjectTuning?.(); }
  };
}

export function scenarioStructureBrushContextAction(mode: ScenarioMode, clearing = false): MapContextActionContribution {
  const toolId = `structure-brush-${mode}`;
  return {
    apiVersion: MAP_CONTEXT_ACTION_API_VERSION, id: `${clearing ? 'batch-clear-objects' : 'batch-structures'}-${mode}`,
    label: clearing ? "扫描式批量去除" : "添加建筑与设施",
    description: clearing ? "按住左键扫描，批量去除兵模、城市、建筑或工事，可撤销" : "批量添加城市、工厂、要塞、战壕和防空炮",
    order: clearing ? 34 : 33, group: "batch-operation", icon: clearing ? Trash2 : Building2, focusTarget: "canvas",
    visible: context => scenarioDocumentState(context, mode) !== null,
    disabled: context => !context.configureTool || (context.getToolState(toolId)?.disabled ?? true),
    disabledReason: context => context.getToolState(toolId)?.disabledReason ?? "请先载入剧本地图",
    choices: () => STRUCTURE_BRUSH_TARGETS.filter(item => item.value.startsWith("clear-") === clearing
      && item.value !== "clear-construction").map(item => ({ id: item.value, label: clearing ? item.label : `添加${item.label}` })),
    execute: (context, choiceId) => {
      if (context.signal.aborted) return;
      if (clearing) context.configureTool?.(toolId, "singleArea", false);
      if (typeof choiceId !== "string" || !context.configureTool?.(toolId, "target", choiceId)
        || !context.activateTool(toolId, true)) throw new Error("建筑与设施笔刷启动失败，请重新选择目标。");
    }
  };
}

export function scenarioQuickInspectContextAction(
  mode: ScenarioMode
): MapContextActionContribution {
  const actionId = mode === "conquest"
    ? "inspect-current-conquest-area"
    : "inspect-current-battle-area";
  const namespace = `map.context.${actionId}`;
  return {
    apiVersion: MAP_CONTEXT_ACTION_API_VERSION,
    id: actionId,
    label: "立即查看当前地块",
    labelKey: `${namespace}.label`,
    description: "选中当前地块并打开对象编辑区",
    descriptionKey: `${namespace}.description`,
    order: 100,
    group: "current-area",
    icon: Eye,
    focusTarget: "area-details",
    localeMessages: quickInspectLocaleMessages(actionId),
    visible: (context) => scenarioState(context, mode) !== null,
    execute: (context) => {
      if (context.signal.aborted) return;
      const state = scenarioState(context, mode);
      if (!state) {
        throw new Error(
          context.translate(`${namespace}.stale`, {}, "场景地块已失效，请重新打开快捷菜单。")
        );
      }
      context.selectArea(state.mapArea);
      context.revealAreaDetails?.();
    }
  };
}

export function scenarioAreaDetailsContextAction(
  mode: ScenarioMode
): MapContextActionContribution {
  const actionId = mode === "conquest"
    ? "inspect-conquest-area"
    : "inspect-battle-area";
  const namespace = `map.context.${actionId}`;
  return {
    apiVersion: MAP_CONTEXT_ACTION_API_VERSION,
    id: actionId,
    label: "地块全属性",
    labelKey: `${namespace}.label`,
    description: "显示当前地块的建筑、设施、驻军与可保存属性",
    descriptionKey: `${namespace}.description`,
    order: 110,
    group: "current-area",
    icon: SlidersHorizontal,
    focusTarget: "area-details",
    localeMessages: areaDetailsLocaleMessages(actionId),
    visible: (context) => scenarioState(context, mode) !== null,
    choices: (context) => SCENARIO_AREA_SECTION_CHOICES.map((sectionId) => ({
      id: sectionId,
      label: context.translate(
        `${namespace}.choice.${sectionId}.label`,
        {},
        sectionId === "structure"
          ? "建筑与设施"
          : "驻军"
      ),
      description: context.translate(
        `${namespace}.choice.${sectionId}.description`,
        {},
        sectionId === "structure"
          ? "定位到建筑类型、等级和固定设施"
          : "定位到驻军顺序、兵种与实例数值"
      )
    })),
    execute: (context, choiceId) => {
      if (context.signal.aborted || !choiceId) return;
      const state = scenarioState(context, mode);
      if (!state) {
        throw new Error(
          context.translate(
            `${namespace}.stale`,
            {},
            "场景地块已失效，请重新打开快捷菜单。"
          )
        );
      }
      if (!SCENARIO_AREA_SECTION_CHOICES.includes(
        choiceId as typeof SCENARIO_AREA_SECTION_CHOICES[number]
      )) {
        throw new Error(
          context.translate(`${namespace}.stale-choice`, {}, "目标属性区域已失效，请重新打开快捷菜单。")
        );
      }
      context.selectArea(state.mapArea);
      context.revealAreaDetails?.(choiceId);
    }
  };
}

export function scenarioAreaEnabledContextAction(
  mode: ScenarioMode
): MapContextActionContribution {
  const actionId = mode === "conquest"
    ? "set-conquest-area-enabled"
    : "set-battle-area-enabled";
  const namespace = `map.context.${actionId}`;
  return {
    apiVersion: MAP_CONTEXT_ACTION_API_VERSION,
    id: actionId,
    label: "开放或关闭地块",
    labelKey: `${namespace}.label`,
    description: "切换地块是否可进入，并保留国家、建筑与驻军数据",
    descriptionKey: `${namespace}.description`,
    order: 10,
    group: "drawing-mode",
    icon: Power,
    localeMessages: areaEnableLocaleMessages(actionId),
    visible: (context) => scenarioSurfaceState(context, mode) !== null,
    disabled: (context) => {
      const state = scenarioSurfaceState(context, mode);
      return state === null
        || context.workspace.busyAction !== null
        || !supportsCapability(state.artifact, "scenario-area-enable-edit")
        || areaEnabled(state.artifact, state.mapArea.id) === null;
    },
    disabledReason: (context) => {
      const state = scenarioSurfaceState(context, mode);
      if (context.workspace.busyAction !== null) {
        return context.translate(`${namespace}.busy`, {}, "另一项编辑仍在执行");
      }
      if (state && !supportsCapability(state.artifact, "scenario-area-enable-edit")) {
        return context.translate(
          `${namespace}.unsupported`,
          {},
          "当前场景缺少可验证的地块启用表"
        );
      }
      return context.translate(`${namespace}.unavailable`, {}, "地块启用状态已失效");
    },
    choices: (context) => areaEnableChoices(context, mode, namespace),
    execute: async (context, choiceId) => {
      if (context.signal.aborted || !choiceId) return;
      const state = scenarioSurfaceState(context, mode);
      const enabled = choiceId === ENABLE_AREA_CHOICE
        ? true
        : choiceId === DISABLE_AREA_CHOICE
          ? false
          : null;
      if (!state || enabled === null || areaEnabled(state.artifact, state.mapArea.id) === null) {
        throw new Error(
          context.translate(`${namespace}.stale`, {}, "地块启用状态已失效，请重新打开快捷菜单。")
        );
      }
      if (context.signal.aborted) return;
      const changed = await context.workspace.setScenarioAreaEnabled(
        state.mapArea.id,
        enabled,
        state.artifact.importId
      );
      if (!changed && !context.signal.aborted) {
        throw new Error(
          context.workspace.scenarioEditError
          || context.translate(`${namespace}.failed`, {}, "地块开放状态写回失败")
        );
      }
    }
  };
}

export function scenarioAreaCountryContextAction(
  mode: ScenarioMode
): MapContextActionContribution {
  const actionId = mode === "conquest"
    ? "assign-conquest-country"
    : "assign-battle-country";
  const namespace = `map.context.${actionId}`;
  return {
    apiVersion: MAP_CONTEXT_ACTION_API_VERSION,
    id: actionId,
    label: "设置地块归属",
    labelKey: `${namespace}.label`,
    description: "通过场景语义事务修改地块国家归属",
    descriptionKey: `${namespace}.description`,
    order: 20,
    group: "drawing-mode",
    icon: Flag,
    localeMessages: countryLocaleMessages(actionId),
    visible: (context) => scenarioOwnerState(context, mode) !== null,
    disabled: (context) => {
      const state = scenarioOwnerState(context, mode);
      return state === null
        || context.workspace.busyAction !== null
        || !supportsCountryAssignment(state.artifact);
    },
    disabledReason: (context) => {
      const state = scenarioOwnerState(context, mode);
      if (context.workspace.busyAction !== null) {
        return context.translate(`${namespace}.busy`, {}, "另一项编辑仍在执行");
      }
      if (state && !supportsCountryAssignment(state.artifact)) {
        return context.translate(
          `${namespace}.unsupported`,
          {},
          "当前剧本不支持修改国家归属"
        );
      }
      return context.translate(`${namespace}.unavailable`, {}, "场景地块已失效");
    },
    choices: (context) => countryChoices(context, mode, namespace),
    execute: async (context, choiceId) => {
      if (context.signal.aborted || !choiceId) return;
      const state = scenarioOwnerState(context, mode);
      if (!state) {
        throw new Error(
          context.translate(
            `${namespace}.stale-area`,
            {},
            "场景地块已失效，请重新打开快捷菜单。"
          )
        );
      }
      const countryId = choiceId === NO_COUNTRY_CHOICE
        ? ""
        : state.scenario.countries.find(
            (country) => countryChoiceId(country.id) === choiceId
          )?.id;
      if (countryId === undefined) {
        throw new Error(
          context.translate(
            `${namespace}.stale-country`,
            {},
            "目标国家已失效，请重新打开快捷菜单。"
          )
        );
      }
      if (!countryId && state.area.armies.length > 0) {
        throw new Error(
          context.translate(
            `${namespace}.garrison-blocked`,
            {},
            "包含驻军的地块不能取消国家归属。"
          )
        );
      }
      if (context.signal.aborted) return;
      if (state.missing && !countryId) return;
      
      
      const changed = state.missing
        ? await context.workspace.paintScenarioAreas([state.area.id], countryId, state.artifact.importId)
        : await context.workspace.setScenarioAreaCountry(
          state.area.id,
          countryId,
          state.artifact.importId
        );
      if (!changed && !context.signal.aborted) {
        throw new Error(
          context.workspace.scenarioEditError
          || context.translate(`${namespace}.failed`, {}, "国家归属写回失败")
        );
      }
    }
  };
}

export function scenarioQuickPaintContextAction(
  mode: ScenarioMode
): MapContextActionContribution {
  const actionId = mode === "conquest"
    ? "quick-paint-conquest"
    : "quick-paint-battle";
  const namespace = `map.context.${actionId}`;
  const toolId = `quick-paint-${mode}`;
  return {
    apiVersion: MAP_CONTEXT_ACTION_API_VERSION,
    id: actionId,
    label: "快速填色",
    labelKey: `${namespace}.label`,
    description: "选择目标国家并进入连续扫掠填色",
    descriptionKey: `${namespace}.description`,
    order: 30,
    group: "batch-operation",
    icon: Paintbrush,
    focusTarget: "canvas",
    localeMessages: quickPaintLocaleMessages(actionId),
    visible: (context) => scenarioDocumentState(context, mode) !== null,
    disabled: (context) => {
      const toolState = context.getToolState(toolId);
      return scenarioDocumentState(context, mode) === null
        || context.workspace.busyAction !== null
        || !context.configureTool
        || toolState === null
        || toolState.disabled;
    },
    disabledReason: (context) => {
      if (context.workspace.busyAction !== null) {
        return context.translate(`${namespace}.busy`, {}, "另一项编辑仍在执行");
      }
      if (!context.configureTool) {
        return context.translate(
          `${namespace}.configuration-unavailable`,
          {},
          "当前地图宿主不支持配置快速填色工具"
        );
      }
      return context.getToolState(toolId)?.disabledReason
        ?? context.translate(`${namespace}.unavailable`, {}, "快速填色工具不可用");
    },
    choices: (context) => quickPaintCountryChoices(context, mode, namespace),
    execute: (context, choiceId) => {
      if (context.signal.aborted || !choiceId) return;
      const state = scenarioDocumentState(context, mode);
      const country = scenarioPaintCountries(state?.scenario.countries ?? []).find(
        (candidate) => countryChoiceId(candidate.id) === choiceId
      );
      const neutral = choiceId === "target:neutral";
      if (!state || (!country && !neutral)) {
        throw new Error(
          context.translate(
            `${namespace}.stale-country`,
            {},
            "目标国家已失效，请重新打开快捷菜单。"
          )
        );
      }
      if (
        !context.configureTool?.(toolId, "countryId", neutral ? SCENARIO_AREA_BRUSH_NEUTRAL : country!.id)
        || context.signal.aborted
      ) {
        throw new Error(
          context.translate(
            `${namespace}.configuration-failed`,
            {},
            "快速填色目标未被当前工具接受，请重新打开快捷菜单。"
          )
        );
      }
      if (!context.activateTool(toolId, true) && !context.signal.aborted) {
        throw new Error(
          context.translate(`${namespace}.activation-failed`, {}, "快速填色工具启动失败")
        );
      }
    }
  };
}

export function scenarioIncomeBrushContextAction(
  mode: ScenarioMode
): MapContextActionContribution {
  const actionId = `quick-income-${mode}`;
  const namespace = `map.context.${actionId}`;
  const toolId = `income-brush-${mode}`;
  return {
    apiVersion: MAP_CONTEXT_ACTION_API_VERSION,
    id: actionId,
    label: "税收设置模式",
    labelKey: `${namespace}.label`,
    description: "进入税收模式，使用 M/F 选择金钱或工业并逐地块设置",
    descriptionKey: `${namespace}.description`,
    order: 40,
    group: "batch-operation",
    icon: CircleDollarSign,
    focusTarget: "canvas",
    localeMessages: incomeBrushLocaleMessages(actionId),
    visible: (context) => (context.surface.kind !== "scenario"
      || context.surface.hostModuleId !== "map")
      && scenarioDocumentState(context, mode) !== null,
    disabled: (context) => {
      const toolState = context.getToolState(toolId);
      return scenarioDocumentState(context, mode) === null
        || context.workspace.busyAction !== null
        || toolState === null
        || toolState.disabled;
    },
    disabledReason: (context) => {
      if (context.workspace.busyAction !== null) {
        return context.translate(`${namespace}.busy`, {}, "另一项编辑仍在执行");
      }
      return context.getToolState(toolId)?.disabledReason
        ?? context.translate(`${namespace}.unavailable`, {}, "快速设置收入不可用");
    },
    execute: (context) => {
      if (context.signal.aborted) return;
      if (!context.activateTool(toolId, true) && !context.signal.aborted) {
        throw new Error(
          context.translate(`${namespace}.activation-failed`, {}, "快速设置收入工具启动失败")
        );
      }
    }
  };
}

export function scenarioCountryAllianceContextAction(
  mode: ScenarioMode
): MapContextActionContribution {
  const actionId = mode === "conquest"
    ? "assign-conquest-alliance"
    : "assign-battle-alliance";
  const namespace = `map.context.${actionId}`;
  return {
    apiVersion: MAP_CONTEXT_ACTION_API_VERSION,
    id: actionId,
    label: "修改阵营",
    labelKey: `${namespace}.label`,
    description: "修改当前地块所属国家的全局阵营",
    descriptionKey: `${namespace}.description`,
    order: 130,
    group: "current-area",
    icon: Shield,
    localeMessages: allianceLocaleMessages(actionId),
    visible: (context) => scenarioState(context, mode) !== null,
    disabled: (context) => {
      const state = scenarioState(context, mode);
      return state === null
        || context.workspace.busyAction !== null
        || !state.area.countryId
        || !supportsCapability(state.artifact, "scenario-country-alliance-edit");
    },
    disabledReason: (context) => {
      const state = scenarioState(context, mode);
      if (context.workspace.busyAction !== null) {
        return context.translate(`${namespace}.busy`, {}, "另一项编辑仍在执行");
      }
      if (state && !state.area.countryId) {
        return context.translate(`${namespace}.no-country`, {}, "无所属国家的地块没有阵营");
      }
      if (state && !supportsCapability(state.artifact, "scenario-country-alliance-edit")) {
        return context.translate(`${namespace}.unsupported`, {}, "当前场景不支持阵营写回");
      }
      return context.translate(`${namespace}.unavailable`, {}, "场景地块已失效");
    },
    choices: (context) => allianceChoices(context, mode, namespace),
    execute: async (context, choiceId) => {
      if (context.signal.aborted || !choiceId) return;
      const state = scenarioState(context, mode);
      const country = state?.scenario.countries.find(
        (candidate) => candidate.id === state.area.countryId
      );
      if (!state || !country) {
        throw new Error(
          context.translate(`${namespace}.stale`, {}, "目标国家已失效，请重新打开快捷菜单。")
        );
      }
      if (choiceId === CREATE_ALLIANCE_CHOICE) {
        if (!context.configureAllianceCreation) {
          throw new Error(
            context.translate(
              `${namespace}.choice.create-unavailable`,
              {},
              "没有可用于新增阵营的底座颜色"
            )
          );
        }
        context.configureAllianceCreation(country.id);
        return;
      }
      const alliance = allianceCodes(state.scenario).find(
        (code) => allianceChoiceId(code) === choiceId
      );
      if (!alliance) {
        throw new Error(
          context.translate(`${namespace}.stale`, {}, "目标阵营已失效，请重新打开快捷菜单。")
        );
      }
      if (context.signal.aborted) return;
      const changed = await context.workspace.setScenarioCountriesAlliance(
        [country.id],
        alliance,
        state.artifact.importId
      );
      if (!changed && !context.signal.aborted) {
        throw new Error(
          context.workspace.countryEditError
          || context.translate(`${namespace}.failed`, {}, "国家阵营写回失败")
        );
      }
    }
  };
}

export function scenarioCountryAddContextAction(
  mode: ScenarioMode
): MapContextActionContribution {
  const actionId = mode === "conquest" ? "add-conquest-country" : "add-battle-country";
  return {
    apiVersion: MAP_CONTEXT_ACTION_API_VERSION,
    id: actionId,
    label: "增减国家",
    description: "勾选加入国家，取消勾选清除当前剧本中的国家及关联内容",
    order: 135,
    group: "current-area",
    icon: UserPlus,
    visible: (context) => scenarioDocumentState(context, mode) !== null,
    disabled: (context) => {
      const state = scenarioDocumentState(context, mode);
      return state === null
        || context.workspace.busyAction !== null
        || !context.configureCountryAddition;
    },
    disabledReason: (context) => context.workspace.busyAction !== null
      ? "另一项编辑仍在执行"
      : "当前地图宿主不支持增减国家",
    execute: (context) => {
      if (context.signal.aborted || !context.configureCountryAddition) return;
      context.configureCountryAddition();
    }
  };
}

export function scenarioAddArmyContextAction(
  mode: ScenarioMode,
  brush = false
): MapContextActionContribution {
  const actionId = `${brush ? "brush" : "add"}-${mode === "conquest" ? "conquest" : "battle"}-army`;
  const namespace = `map.context.${actionId}`;
  return {
    apiVersion: MAP_CONTEXT_ACTION_API_VERSION,
    id: actionId,
    label: brush ? "快速添加部队" : "添加部队",
    labelKey: `${namespace}.label`,
    description: "选择兵种或预设，并进入持续放置模式",
    descriptionKey: `${namespace}.description`,
    order: brush ? 41 : 40,
    group: brush ? "batch-operation" : "drawing-mode",
    icon: UserPlus,
    localeMessages: armyLocaleMessages(actionId, brush),
    visible: (context) => scenarioState(context, mode) !== null,
    disabled: (context) => {
      const state = scenarioState(context, mode);
      return state === null
        || context.workspace.busyAction !== null
        || !state.area.countryId
        || !supportsCapability(state.artifact, "scenario-object-edit")
        || (
          state.area.armies.length === 0
          && scenarioArmyTypes(context, mode).length === 0
        );
    },
    disabledReason: (context) => {
      const state = scenarioState(context, mode);
      if (context.workspace.busyAction !== null) {
        return context.translate(`${namespace}.busy`, {}, "另一项编辑仍在执行");
      }
      if (state && !state.area.countryId) {
        return context.translate(`${namespace}.no-country`, {}, "请先设置地块所属国家");
      }
      if (state && !supportsCapability(state.artifact, "scenario-object-edit")) {
        return context.translate(`${namespace}.unsupported`, {}, "当前场景不支持驻军写回");
      }
      if (state && scenarioArmyTypes(context, mode).length === 0) {
        return context.translate(`${namespace}.no-definitions`, {}, "没有可用的兵种定义");
      }
      return context.translate(`${namespace}.unavailable`, {}, "场景地块已失效");
    },
    choices: (context) => armyChoices(context, mode, namespace),
    execute: async (context, choiceId) => {
      if (context.signal.aborted || !choiceId) return;
      const state = scenarioState(context, mode);
      if (choiceId === DEFAULT_ARMY_PRESET_CHOICE) {
        if (!state || !state.area.countryId || !context.configureArmyPreset) {
          throw new Error(
            context.translate(`${namespace}.preset-unavailable`, {}, "当前地图宿主无法配置预设部队。")
          );
        }
        context.configureArmyPreset(state.area.countryId, brush);
        return;
      }
      const selected = scenarioArmyTypes(context, mode).find(
        (candidate) => armyChoiceId(candidate.armyType) === choiceId
      );
      if (
        !state
        || !selected
        || (!context.beginArmyPlacement && state.area.armies.length >= MAX_AREA_ARMIES)
      ) {
        throw new Error(
          context.translate(`${namespace}.stale`, {}, "驻军目标已失效，请重新打开快捷菜单。")
        );
      }
      const presetStore = useScenarioArmyPresetStore();
      presetStore.initialize();
      const preset = refreshScenarioArmyPresetFromDefinition(
        presetStore.preset,
        context.workspace.armyDefinitions,
        state.area.countryId,
        selected.armyType
      );
      const army = preset
        ? createScenarioArmyDraftFromPreset(
            preset,
            context.workspace.armyDefinitions,
            state.area.countryId
          )
        : null;
      if (!preset || !army) {
        throw new Error(
          context.translate(`${namespace}.stale-definition`, {}, "兵种定义已失效，请重新打开快捷菜单。")
        );
      }
      if (context.beginArmyPlacement) {
        presetStore.replacePreset(preset);
        context.beginArmyPlacement({
          countryId: state.area.countryId,
          preset,
          brush
        });
        return;
      }
      const next = createScenarioAreaObjectState(state.area);
      next.armies.push(army);
      if (context.signal.aborted) return;
      const changed = await context.workspace.replaceScenarioAreaObjects(
        state.area.id,
        next,
        state.artifact.importId
      );
      if (!changed && !context.signal.aborted) {
        throw new Error(
          context.workspace.scenarioEditError
          || context.translate(`${namespace}.failed`, {}, "添加驻军失败")
        );
      }
      if (changed && !context.signal.aborted) presetStore.replacePreset(preset);
    }
  };
}

export function scenarioArmyEffectContextAction(
  mode: ScenarioMode
): MapContextActionContribution {
  return scenarioArmyEffectOperationContextAction(mode, "add");
}

export function scenarioArmyEffectRemovalContextAction(
  mode: ScenarioMode
): MapContextActionContribution {
  return scenarioArmyEffectOperationContextAction(mode, "remove");
}

function scenarioArmyEffectOperationContextAction(
  mode: ScenarioMode,
  operation: MapContextArmyEffectOperation
): MapContextActionContribution {
  const removing = operation === "remove";
  const actionId = `${operation}-${mode === "conquest" ? "conquest" : "battle"}-army-effect`;
  const namespace = `map.context.${actionId}`;
  return {
    apiVersion: MAP_CONTEXT_ACTION_API_VERSION,
    id: actionId,
    label: removing ? "去除增益效果" : "添加增益效果",
    labelKey: `${namespace}.label`,
    description: `选择效果后，持续左键点击地图或兵模顺序中的兵模${removing ? "去除" : "添加"}`,
    descriptionKey: `${namespace}.description`,
    order: removing ? 46 : 45,
    group: "batch-operation",
    icon: removing ? BadgeMinus : BadgePlus,
    focusTarget: "canvas",
    localeMessages: armyEffectLocaleMessages(actionId, operation),
    visible: (context) => {
      const state = scenarioDocumentState(context, mode);
      return Boolean(
        state && Object.values(state.scenario.areas).some((area) => area.armies.length > 0)
      );
    },
    disabled: (context) => {
      const state = scenarioDocumentState(context, mode);
      return !state
        || !Object.values(state.scenario.areas).some((area) => area.armies.length > 0)
        || context.workspace.busyAction !== null
        || !context.beginArmyEffect
        || !supportsCapability(state.artifact, "scenario-object-edit");
    },
    disabledReason: (context) => {
      if (context.workspace.busyAction !== null) {
        return context.translate(`${namespace}.busy`, {}, "另一项编辑仍在执行");
      }
      if (!context.beginArmyEffect) {
        return context.translate(`${namespace}.host-unavailable`, {}, "当前地图宿主不支持兵模增益模式");
      }
      return context.translate(`${namespace}.unavailable`, {}, "当前剧本没有可编辑的兵模");
    },
    choices: (context) => armyEffectChoices(context, namespace, operation),
    execute: (context, choiceId) => {
      if (context.signal.aborted || !choiceId || !context.beginArmyEffect) return;
      const effect = armyEffectFromChoice(choiceId);
      if (!effect) {
        throw new Error(
          context.translate(`${namespace}.stale-choice`, {}, "增益效果已失效，请重新打开快捷菜单。")
        );
      }
      context.beginArmyEffect(effect, operation);
    }
  };
}

export function scenarioMoveArmyContextAction(
  mode: ScenarioMode
): MapContextActionContribution {
  const actionId = mode === "conquest" ? "move-conquest-army" : "move-battle-army";
  const namespace = `map.context.${actionId}`;
  return {
    apiVersion: MAP_CONTEXT_ACTION_API_VERSION,
    id: actionId,
    label: "移动兵模",
    labelKey: `${namespace}.label`,
    description: "在右侧勾选或全选兵模，再点击有国家归属的目标地块集体移动",
    descriptionKey: `${namespace}.description`,
    order: 50,
    group: "drawing-mode",
    icon: MoveRight,
    focusTarget: "canvas",
    visible: (context) => {
      const state = scenarioDocumentState(context, mode);
      return Boolean(
        state && Object.values(state.scenario.areas).some((area) => area.armies.length > 0)
      );
    },
    disabled: (context) => {
      const state = scenarioDocumentState(context, mode);
      return !state
        || !Object.values(state.scenario.areas).some((area) => area.armies.length > 0)
        || context.workspace.busyAction !== null
        || !context.beginArmyMove
        || !supportsCapability(state.artifact, "scenario-object-edit");
    },
    disabledReason: (context) => {
      if (context.workspace.busyAction !== null) {
        return context.translate(`${namespace}.busy`, {}, "另一项编辑仍在执行");
      }
      return context.translate(`${namespace}.unavailable`, {}, "当前剧本没有可移动的兵模");
    },
    execute: (context) => {
      if (context.signal.aborted || !context.beginArmyMove) return;
      context.beginArmyMove();
    }
  };
}

export function scenarioQuickDeleteArmyContextAction(
  mode: ScenarioMode
): MapContextActionContribution {
  const actionId = mode === "conquest"
    ? "quick-delete-conquest-army"
    : "quick-delete-battle-army";
  const namespace = `map.context.${actionId}`;
  return {
    apiVersion: MAP_CONTEXT_ACTION_API_VERSION,
    id: actionId,
    label: "快速删除兵模",
    labelKey: `${namespace}.label`,
    description: "进入持续删除模式，左键点击地图或兵模顺序中的兵模立即删除",
    descriptionKey: `${namespace}.description`,
    order: 55,
    group: "drawing-mode",
    icon: Trash2,
    focusTarget: "canvas",
    localeMessages: armyDeleteLocaleMessages(actionId),
    visible: (context) => {
      const state = scenarioDocumentState(context, mode);
      return Boolean(
        state && Object.values(state.scenario.areas).some((area) => area.armies.length > 0)
      );
    },
    disabled: (context) => {
      const state = scenarioDocumentState(context, mode);
      return !state
        || !Object.values(state.scenario.areas).some((area) => area.armies.length > 0)
        || context.workspace.busyAction !== null
        || !context.beginArmyDelete
        || !supportsCapability(state.artifact, "scenario-object-edit");
    },
    disabledReason: (context) => {
      if (context.workspace.busyAction !== null) {
        return context.translate(`${namespace}.busy`, {}, "另一项编辑仍在执行");
      }
      if (!context.beginArmyDelete) {
        return context.translate(`${namespace}.host-unavailable`, {}, "当前地图宿主不支持快速删除兵模模式");
      }
      return context.translate(`${namespace}.unavailable`, {}, "当前剧本没有可删除的兵模");
    },
    execute: (context) => {
      if (context.signal.aborted || !context.beginArmyDelete) return;
      context.beginArmyDelete();
    }
  };
}

function scenarioState(context: MapContextActionContext, mode: ScenarioMode) {
  const state = scenarioSurfaceState(context, mode);
  if (!state) return null;
  const area = state.scenario.areas[String(state.mapArea.id)];
  return area ? { ...state, area } : null;
}

function scenarioOwnerState(context: MapContextActionContext, mode: ScenarioMode) {
  const state = scenarioSurfaceState(context, mode);
  if (!state) return null;
  const area = state.scenario.areas[String(state.mapArea.id)];
  if (area) return { ...state, area, missing: false };
  
  
  if (!supportsCapability(state.artifact, "scenario-area-brush-edit")) return null;
  const empty: CanonicalScenarioArea = {
    id: state.mapArea.id, countryId: "",
    construction: { kind: "none", level: 0 }, installation: "none", armies: []
  };
  return { ...state, area: empty, missing: true };
}

function scenarioDocumentState(context: MapContextActionContext, mode: ScenarioMode) {
  const surface = context.surface;
  if (surface.kind !== "scenario" || surface.mode !== mode) return null;
  const artifact = context.workspace.importedScenarioArtifacts.find(
    (candidate) => candidate.importId === surface.importId
  );
  const scenario = artifact?.scenario;
  if (
    !artifact
    || !scenario
    || scenario.id !== surface.scenarioId
    || scenario.mapId !== surface.mapId
    || scenario.mode !== mode
  ) {
    return null;
  }
  return { artifact, scenario };
}

function scenarioSurfaceState(context: MapContextActionContext, mode: ScenarioMode) {
  const state = scenarioDocumentState(context, mode);
  return state && context.area ? { ...state, mapArea: context.area } : null;
}

function supportsCountryAssignment(
  artifact: ImportPreview
): boolean {
  return supportsCapability(artifact, "scenario-area-country-edit");
}

function supportsCapability(
  artifact: ImportPreview,
  capability: string
): boolean {
  return artifact.capabilities.some(
    (entry) => entry.capability === capability && entry.status === "supported"
  );
}

function areaEnabled(artifact: ImportPreview, areaId: number): boolean | null {
  const state = artifact.scenarioAreaEnableState;
  if (
    !state
    || !Number.isInteger(areaId)
    || areaId < 0
    || areaId >= state.areaCount
    || areaId >= state.enabledAreas.length
  ) {
    return null;
  }
  return state.enabledAreas[areaId] ?? null;
}

function areaEnableChoices(
  context: MapContextActionContext,
  mode: ScenarioMode,
  namespace: string
): readonly MapContextActionChoice[] {
  const state = scenarioSurfaceState(context, mode);
  if (!state) return [];
  const current = areaEnabled(state.artifact, state.mapArea.id);
  if (current === null) return [];
  return [
    {
      id: ENABLE_AREA_CHOICE,
      label: context.translate(`${namespace}.choice.enabled`, {}, "开放"),
      description: context.translate(
        `${namespace}.choice.enabled-description`,
        {},
        "允许该地块参与场景运行；保留现有 XML 内容"
      ),
      selected: current
    },
    {
      id: DISABLE_AREA_CHOICE,
      label: context.translate(`${namespace}.choice.disabled`, {}, "关闭"),
      description: context.translate(
        `${namespace}.choice.disabled-description`,
        {},
        "从场景运行中关闭该地块；保留国家、建筑与驻军"
      ),
      selected: !current
    }
  ];
}

function countryChoices(
  context: MapContextActionContext,
  mode: ScenarioMode,
  namespace: string
): readonly MapContextActionChoice[] {
  const state = scenarioOwnerState(context, mode);
  if (!state) return [];
  const noCountryDisabled = state.area.armies.length > 0;
  return [
    {
      id: NO_COUNTRY_CHOICE,
      label: context.translate(`${namespace}.choice.none`, {}, "无所属国家"),
      description: noCountryDisabled
        ? context.translate(
            `${namespace}.choice.none-blocked`,
            { count: state.area.armies.length },
            `当前地块包含 ${state.area.armies.length} 个驻军`
          )
        : context.translate(
            `${namespace}.choice.none-description`,
            {},
            "仅清除国家归属，保留建筑与设施"
          ),
      selected: state.area.countryId === "",
      disabled: noCountryDisabled,
      disabledReason: noCountryDisabled
        ? context.translate(
            `${namespace}.choice.none-blocked`,
            { count: state.area.armies.length },
            `当前地块包含 ${state.area.armies.length} 个驻军`
          )
        : undefined
    },
    ...[...state.scenario.countries]
      .sort((left, right) =>
        displayCountryName(left, context).localeCompare(displayCountryName(right, context), undefined, {
          numeric: true,
          sensitivity: "base"
        })
      )
      .map((country) => ({
        id: countryChoiceId(country.id),
        label: displayCountryName(country, context),
        description: context.translate(
          `${namespace}.choice.country-description`,
          { id: country.id, alliance: country.alliance || "n" },
          `${country.id} · ${country.alliance || "n"}`
        ),
        selected: state.area.countryId === country.id,
        visual: {
          kind: "country" as const,
          countryId: country.id,
          alliance: country.alliance
        }
      }))
  ];
}

function displayCountryName(
  country: CanonicalScenarioCountry,
  context?: MapContextActionContext
): string {
  const preferredName = context?.workspace.countryProfiles?.profiles.find(
    (profile) => profile.country.id === country.id
  )?.displayName ?? "";
  return countryDisplayName(country, country.id, preferredName);
}

function countryChoiceId(countryId: string): string {
  return `country:${countryId}`;
}

function quickPaintCountryChoices(
  context: MapContextActionContext,
  mode: ScenarioMode,
  namespace: string
): readonly MapContextActionChoice[] {
  const state = scenarioDocumentState(context, mode);
  if (!state) return [];
  const selectedCountryId = context.readToolOption?.(`quick-paint-${mode}`, "countryId");
  return [{
    id: "target:neutral",
    label: context.translate(`${namespace}.choice.neutral`, {}, "无归属国家"),
    selected: selectedCountryId === SCENARIO_AREA_BRUSH_NEUTRAL
  }, ...[...scenarioPaintCountries(state.scenario.countries)]
    .sort((left, right) =>
        displayCountryName(left, context).localeCompare(displayCountryName(right, context), undefined, {
        numeric: true,
        sensitivity: "base"
      })
    )
    .map((country) => ({
      id: countryChoiceId(country.id),
      label: displayCountryName(country, context),
      description: context.translate(
        `${namespace}.choice.country-description`,
        { id: country.id, alliance: country.alliance || "n" },
        `${country.id} · ${country.alliance || "n"}`
      ),
      selected: selectedCountryId === country.id,
      visual: {
        kind: "country" as const,
        countryId: country.id,
        alliance: country.alliance
      }
    }))];
}

function allianceCodes(
  scenario: NonNullable<ReturnType<typeof scenarioState>>["scenario"]
): readonly string[] {
  const active = new Set(
    scenario.countries
      .map((country) => country.alliance)
      .filter(isFactionAlliance)
  );
  return ["n", ...Array.from(active).sort()];
}

function allianceChoices(
  context: MapContextActionContext,
  mode: ScenarioMode,
  namespace: string
): readonly MapContextActionChoice[] {
  const state = scenarioState(context, mode);
  const country = state?.scenario.countries.find(
    (candidate) => candidate.id === state.area.countryId
  );
  if (!state || !country) return [];
  const choices = allianceCodes(state.scenario).map((alliance) => {
    const count = state.scenario.countries.filter(
      (candidate) => candidate.alliance === alliance
    ).length;
    return {
      id: allianceChoiceId(alliance),
      label: alliance === "n"
        ? context.translate(`${namespace}.choice.neutral`, {}, "中立")
        : context.translate(
            `${namespace}.choice.faction`,
            { alliance: alliance.toUpperCase() },
            `阵营 ${alliance.toUpperCase()}`
          ),
      description: context.translate(
        `${namespace}.choice.description`,
        { count },
        `当前包含 ${count} 个国家；变更会作用于该国家在整个场景中的阵营。`
      ),
      selected: country.alliance === alliance,
      visual: {
        kind: "alliance" as const,
        alliance
      }
    };
  });
  const createUnavailable = !context.configureAllianceCreation;
  return [
    ...choices,
    {
      id: CREATE_ALLIANCE_CHOICE,
      label: context.translate(`${namespace}.choice.create`, {}, "新增阵营"),
      description: context.translate(
        `${namespace}.choice.create-description`,
        {},
        "选择未使用的阵营底座颜色，并将当前国家转入新阵营。"
      ),
      disabled: createUnavailable,
      disabledReason: createUnavailable
        ? context.translate(
            `${namespace}.choice.create-unavailable`,
            {},
            "没有可用于新增阵营的底座颜色"
          )
        : undefined,
      visual: { kind: "alliance-create" as const }
    }
  ];
}

function allianceChoiceId(alliance: string): string {
  return `alliance:${alliance}`;
}

function scenarioArmyTypes(
  context: MapContextActionContext,
  mode: ScenarioMode
) {
  const state = scenarioState(context, mode);
  return state
    ? placeableScenarioArmyTypes(context.workspace.armyDefinitions, state.area.countryId)
    : [];
}

function armyChoices(
  context: MapContextActionContext,
  mode: ScenarioMode,
  namespace: string
): readonly MapContextActionChoice[] {
  const state = scenarioState(context, mode);
  if (!state) return [];
  const presetStore = useScenarioArmyPresetStore();
  presetStore.initialize();
  const atLimit = state.area.armies.length >= MAX_AREA_ARMIES;
  const placementDisabled = !context.beginArmyPlacement && atLimit;
  const limitReason = context.translate(
    `${namespace}.limit`,
    { maximum: MAX_AREA_ARMIES },
    `当前地块已达到 ${MAX_AREA_ARMIES} 个驻军上限`
  );
  return [
    {
      id: DEFAULT_ARMY_PRESET_CHOICE,
      label: context.translate(`${namespace}.choice.default-preset`, {}, "预设部队"),
      description: context.translate(
        `${namespace}.choice.default-preset-description`,
        {},
        "查看并编辑当前部队模板，确认后持续放置"
      ),
      disabled: !context.configureArmyPreset,
      disabledReason: !context.configureArmyPreset
        ? context.translate(`${namespace}.preset-unavailable`, {}, "当前地图宿主无法配置预设部队")
        : undefined,
      visual: {
        kind: "army" as const,
        countryId: state.area.countryId,
        armyType: presetStore.preset.unitType
      }
    },
    ...scenarioArmyTypes(context, mode).map((available) => ({
      id: armyChoiceId(available.armyType),
      label: displayArmyName(available.armyType, available.definition.attributes.name, context.workspace.stringTables),
      selected: presetStore.preset.unitType === available.armyType,
      disabled: placementDisabled,
      disabledReason: placementDisabled ? limitReason : undefined,
      description: available.sourceCountryId === state.area.countryId
        ? context.translate(
            `${namespace}.choice.country-definition`,
            { group: available.sourceCountryId },
            `国家专属定义 · ${available.sourceCountryId}`
          )
        : context.translate(
            `${namespace}.choice.shared-definition`,
            { group: available.sourceCountryId },
            `通用定义 · ${available.sourceCountryId}`
          ),
      visual: {
        kind: "army" as const,
        countryId: state.area.countryId,
        armyType: available.armyType
      }
    }))
  ];
}

function armyEffectChoices(
  context: MapContextActionContext,
  namespace: string,
  operation: MapContextArmyEffectOperation
): readonly MapContextActionChoice[] {
  const removing = operation === "remove";
  const choices: readonly [string, MapContextArmyEffect, string, string][] = [
    [ARMY_ASSAULT_CHOICE, "attack", "assault", removing ? "去除攻击增益" : "攻击增益"],
    [ARMY_DEFENSE_CHOICE, "defense", "defense", removing ? "去除防御增益" : "防御增益"],
    [ARMY_TRANSPORT_CHOICE, "transport", "transport", removing ? "去除运输船增益" : "运输船增益"],
    [ARMY_RANK_CHOICE, "rank", "rank", removing ? "降低军衔" : "升级军衔"]
  ];
  return choices.map(([id, effect, labelKey, fallbackLabel]) => ({
    id,
    label: context.translate(`${namespace}.choice.${labelKey}`, {}, fallbackLabel),
    description: context.translate(
      `${namespace}.choice.${labelKey}-description`,
      {},
      effect === "rank"
        ? removing
          ? "持续点击兵模逐级降低，最低为 0 级"
          : "持续点击兵模逐级升级，最高为 4 级"
        : removing
          ? `持续点击兵模${fallbackLabel}；没有该效果时保持不变`
          : `持续点击兵模添加${fallbackLabel}；已有该效果时保持不变`
    ),
    selected: context.activeArmyEffect === effect
      && (context.activeArmyEffectOperation ?? "add") === operation,
    selectionMode: "radio" as const
  }));
}

function armyEffectFromChoice(choiceId: string): MapContextArmyEffect | null {
  if (choiceId === ARMY_ASSAULT_CHOICE) return "attack";
  if (choiceId === ARMY_DEFENSE_CHOICE) return "defense";
  if (choiceId === ARMY_TRANSPORT_CHOICE) return "transport";
  if (choiceId === ARMY_RANK_CHOICE) return "rank";
  return null;
}

function armyChoiceId(armyType: string): string {
  return `army:${armyType}`;
}

function countryLocaleMessages(actionId: string): readonly LocaleMessageBundleContribution[] {
  const namespace = `map.context.${actionId}`;
  const zhCN = {
    [`${namespace}.label`]: "设置地块归属",
    [`${namespace}.description`]: "通过场景语义事务修改地块国家归属",
    [`${namespace}.busy`]: "另一项编辑仍在执行",
    [`${namespace}.unsupported`]: "当前剧本不支持修改国家归属",
    [`${namespace}.unavailable`]: "场景地块已失效",
    [`${namespace}.failed`]: "国家归属写回失败",
    [`${namespace}.stale-area`]: "场景地块已失效，请重新打开快捷菜单。",
    [`${namespace}.stale-country`]: "目标国家已失效，请重新打开快捷菜单。",
    [`${namespace}.garrison-blocked`]: "包含驻军的地块不能取消国家归属。",
    [`${namespace}.choice.none`]: "无所属国家",
    [`${namespace}.choice.none-description`]: "仅清除国家归属，保留建筑与设施",
    [`${namespace}.choice.none-blocked`]: "当前地块包含 {count} 个驻军",
    [`${namespace}.choice.country-description`]: "{id} · 阵营 {alliance}"
  };
  const enUS: Record<keyof typeof zhCN, string> = {
    [`${namespace}.label`]: "Assign country",
    [`${namespace}.description`]: "Change area ownership through a scenario semantic transaction",
    [`${namespace}.busy`]: "Another edit is still running",
    [`${namespace}.unsupported`]: "This scenario working copy cannot write area ownership",
    [`${namespace}.unavailable`]: "The scenario area is no longer available",
    [`${namespace}.failed`]: "Failed to write area ownership",
    [`${namespace}.stale-area`]: "The scenario area changed. Reopen the quick-action menu.",
    [`${namespace}.stale-country`]: "The target country changed. Reopen the quick-action menu.",
    [`${namespace}.garrison-blocked`]: "An area with garrisons cannot have its country cleared.",
    [`${namespace}.choice.none`]: "No country",
    [`${namespace}.choice.none-description`]: "Clear ownership while preserving construction and installations",
    [`${namespace}.choice.none-blocked`]: "This area contains {count} garrisons",
    [`${namespace}.choice.country-description`]: "{id} · alliance {alliance}"
  };
  return localeMessageBundles(actionId, namespace, zhCN, enUS);
}

function areaDetailsLocaleMessages(
  actionId: string
): readonly LocaleMessageBundleContribution[] {
  const namespace = `map.context.${actionId}`;
  const zhCN = {
    [`${namespace}.label`]: "地块全属性",
    [`${namespace}.description`]: "显示当前地块的建筑、设施、驻军与可保存属性",
    [`${namespace}.stale`]: "场景地块已失效，请重新打开快捷菜单。",
    [`${namespace}.stale-choice`]: "目标属性区域已失效，请重新打开快捷菜单。",
    [`${namespace}.choice.structure.label`]: "建筑与设施",
    [`${namespace}.choice.structure.description`]: "定位到建筑类型、等级和固定设施",
    [`${namespace}.choice.armies.label`]: "驻军",
    [`${namespace}.choice.armies.description`]: "定位到驻军顺序、兵种与实例数值"
  };
  const enUS: Record<keyof typeof zhCN, string> = {
    [`${namespace}.label`]: "Full area properties",
    [`${namespace}.description`]: "Show construction, installations, garrisons, and saveable area properties",
    [`${namespace}.stale`]: "The scenario area changed. Reopen the quick-action menu.",
    [`${namespace}.stale-choice`]: "The target property section changed. Reopen the quick-action menu.",
    [`${namespace}.choice.structure.label`]: "Construction and installations",
    [`${namespace}.choice.structure.description`]: "Jump to building type, level, and fixed installations",
    [`${namespace}.choice.armies.label`]: "Garrison",
    [`${namespace}.choice.armies.description`]: "Jump to garrison order, unit types, and instance values"
  };
  return localeMessageBundles(actionId, namespace, zhCN, enUS);
}

function quickInspectLocaleMessages(
  actionId: string
): readonly LocaleMessageBundleContribution[] {
  const namespace = `map.context.${actionId}`;
  const zhCN = {
    [`${namespace}.label`]: "立即查看当前地块",
    [`${namespace}.description`]: "选中当前地块并打开对象编辑区",
    [`${namespace}.stale`]: "场景地块已失效，请重新打开快捷菜单。"
  };
  const enUS: Record<keyof typeof zhCN, string> = {
    [`${namespace}.label`]: "Inspect current area now",
    [`${namespace}.description`]: "Select this area and open its object editor",
    [`${namespace}.stale`]: "The scenario area changed. Reopen the quick-action menu."
  };
  return localeMessageBundles(actionId, namespace, zhCN, enUS);
}

function areaEnableLocaleMessages(
  actionId: string
): readonly LocaleMessageBundleContribution[] {
  const namespace = `map.context.${actionId}`;
  const zhCN = {
    [`${namespace}.label`]: "开放或关闭地块",
    [`${namespace}.description`]: "切换地块是否可进入，并保留国家、建筑与驻军数据",
    [`${namespace}.busy`]: "另一项编辑仍在执行",
    [`${namespace}.unsupported`]: "当前场景缺少可验证的地块启用表",
    [`${namespace}.unavailable`]: "地块启用状态已失效",
    [`${namespace}.stale`]: "地块启用状态已失效，请重新打开快捷菜单。",
    [`${namespace}.failed`]: "地块开放状态写回失败",
    [`${namespace}.choice.enabled`]: "开放",
    [`${namespace}.choice.enabled-description`]: "允许该地块参与场景运行；保留现有 XML 内容",
    [`${namespace}.choice.disabled`]: "关闭",
    [`${namespace}.choice.disabled-description`]: "从场景运行中关闭该地块；保留国家、建筑与驻军"
  };
  const enUS: Record<keyof typeof zhCN, string> = {
    [`${namespace}.label`]: "Open or close area",
    [`${namespace}.description`]: "Change whether the area can be entered while preserving its country, buildings, and garrison",
    [`${namespace}.busy`]: "Another edit is still running",
    [`${namespace}.unsupported`]: "This scenario has no verified area-enable table",
    [`${namespace}.unavailable`]: "The area-enable state is no longer available",
    [`${namespace}.stale`]: "The area-enable state changed. Reopen the quick-action menu.",
    [`${namespace}.failed`]: "Failed to write the area availability",
    [`${namespace}.choice.enabled`]: "Open",
    [`${namespace}.choice.enabled-description`]: "Include this area at runtime while preserving its XML content",
    [`${namespace}.choice.disabled`]: "Closed",
    [`${namespace}.choice.disabled-description`]: "Exclude this area at runtime while preserving ownership, buildings, and garrisons"
  };
  return localeMessageBundles(actionId, namespace, zhCN, enUS);
}

function allianceLocaleMessages(actionId: string): readonly LocaleMessageBundleContribution[] {
  const namespace = `map.context.${actionId}`;
  const zhCN = {
    [`${namespace}.label`]: "修改阵营",
    [`${namespace}.description`]: "修改当前地块所属国家的全局阵营",
    [`${namespace}.busy`]: "另一项编辑仍在执行",
    [`${namespace}.no-country`]: "无所属国家的地块没有阵营",
    [`${namespace}.unsupported`]: "当前场景不支持阵营写回",
    [`${namespace}.unavailable`]: "场景地块已失效",
    [`${namespace}.stale`]: "目标国家或阵营已失效，请重新打开快捷菜单。",
    [`${namespace}.failed`]: "国家阵营写回失败",
    [`${namespace}.choice.neutral`]: "中立",
    [`${namespace}.choice.faction`]: "阵营 {alliance}",
    [`${namespace}.choice.description`]: "当前包含 {count} 个国家；变更会作用于该国家在整个场景中的阵营。",
    [`${namespace}.choice.create`]: "新增阵营",
    [`${namespace}.choice.create-description`]: "选择未使用的阵营底座颜色，并将当前国家转入新阵营。",
    [`${namespace}.choice.create-unavailable`]: "没有可用于新增阵营的底座颜色"
  };
  const enUS: Record<keyof typeof zhCN, string> = {
    [`${namespace}.label`]: "Assign alliance",
    [`${namespace}.description`]: "Change the owning country's alliance across this scenario",
    [`${namespace}.busy`]: "Another edit is still running",
    [`${namespace}.no-country`]: "An area without a country has no alliance",
    [`${namespace}.unsupported`]: "This scenario cannot write alliance assignments",
    [`${namespace}.unavailable`]: "The scenario area is no longer available",
    [`${namespace}.stale`]: "The target country or alliance changed. Reopen the quick-action menu.",
    [`${namespace}.failed`]: "Failed to write the country alliance",
    [`${namespace}.choice.neutral`]: "Neutral",
    [`${namespace}.choice.faction`]: "Alliance {alliance}",
    [`${namespace}.choice.description`]: "Currently contains {count} countries; this changes the country's alliance across the scenario.",
    [`${namespace}.choice.create`]: "Create alliance",
    [`${namespace}.choice.create-description`]: "Choose an unused base color and move the current country into the new alliance.",
    [`${namespace}.choice.create-unavailable`]: "No unused alliance base colors are available"
  };
  return localeMessageBundles(actionId, namespace, zhCN, enUS);
}

function armyLocaleMessages(actionId: string, brush = false): readonly LocaleMessageBundleContribution[] {
  const namespace = `map.context.${actionId}`;
  const zhCN = {
    [`${namespace}.label`]: brush ? "快速添加部队" : "添加部队",
    [`${namespace}.description`]: brush ? "选择兵种或预设，用可调大小的圆形笔刷涂抹部队" : "选择兵种或预设，并进入持续放置模式",
    [`${namespace}.busy`]: "另一项编辑仍在执行",
    [`${namespace}.no-country`]: "请先设置地块所属国家",
    [`${namespace}.limit`]: "当前地块已达到 {maximum} 个驻军上限",
    [`${namespace}.unsupported`]: "当前场景不支持驻军写回",
    [`${namespace}.no-definitions`]: "当前国家与通用定义中没有可用兵种",
    [`${namespace}.unavailable`]: "场景地块已失效",
    [`${namespace}.stale`]: "驻军目标已失效，请重新打开快捷菜单。",
    [`${namespace}.stale-definition`]: "兵种定义已失效，请重新打开快捷菜单。",
    [`${namespace}.failed`]: "添加驻军失败",
    [`${namespace}.choice.country-definition`]: "国家专属定义 · {group}",
    [`${namespace}.choice.shared-definition`]: "通用定义 · {group}"
  };
  const enUS: Record<keyof typeof zhCN, string> = {
    [`${namespace}.label`]: brush ? "Quick add units" : "Add unit",
    [`${namespace}.description`]: "Choose a unit type or preset and enter continuous placement mode",
    [`${namespace}.busy`]: "Another edit is still running",
    [`${namespace}.no-country`]: "Assign the area to a country first",
    [`${namespace}.limit`]: "This area already has the maximum of {maximum} garrisons",
    [`${namespace}.unsupported`]: "This scenario cannot write garrisons",
    [`${namespace}.no-definitions`]: "No army types are available for this country or the shared group",
    [`${namespace}.unavailable`]: "The scenario area is no longer available",
    [`${namespace}.stale`]: "The garrison target changed. Reopen the quick-action menu.",
    [`${namespace}.stale-definition`]: "The army definition changed. Reopen the quick-action menu.",
    [`${namespace}.failed`]: "Failed to add the garrison",
    [`${namespace}.choice.country-definition`]: "Country definition · {group}",
    [`${namespace}.choice.shared-definition`]: "Shared definition · {group}"
  };
  return localeMessageBundles(actionId, namespace, zhCN, enUS);
}

function armyEffectLocaleMessages(
  actionId: string,
  operation: MapContextArmyEffectOperation
): readonly LocaleMessageBundleContribution[] {
  const namespace = `map.context.${actionId}`;
  const removing = operation === "remove";
  const zhCN = {
    [`${namespace}.label`]: removing ? "去除增益效果" : "添加增益效果",
    [`${namespace}.description`]: removing
      ? "选择效果后，持续左键点击地图或兵模顺序中的兵模去除"
      : "选择效果后，持续左键点击地图或兵模顺序中的兵模添加",
    [`${namespace}.busy`]: "另一项编辑仍在执行",
    [`${namespace}.host-unavailable`]: "当前地图宿主不支持兵模增益模式",
    [`${namespace}.unavailable`]: "当前剧本没有可编辑的兵模",
    [`${namespace}.stale-choice`]: "增益效果已失效，请重新打开快捷菜单。",
    [`${namespace}.choice.assault`]: removing ? "去除攻击增益" : "攻击增益",
    [`${namespace}.choice.assault-description`]: removing
      ? "持续点击兵模去除攻击增益；没有该效果时保持不变"
      : "持续点击兵模添加攻击增益；已有该效果时保持不变",
    [`${namespace}.choice.defense`]: removing ? "去除防御增益" : "防御增益",
    [`${namespace}.choice.defense-description`]: removing
      ? "持续点击兵模去除防御增益；没有该效果时保持不变"
      : "持续点击兵模添加防御增益；已有该效果时保持不变",
    [`${namespace}.choice.transport`]: removing ? "去除运输船增益" : "运输船增益",
    [`${namespace}.choice.transport-description`]: removing
      ? "持续点击兵模去除运输船增益；没有该效果时保持不变"
      : "持续点击兵模添加运输船增益；已有该效果时保持不变",
    [`${namespace}.choice.rank`]: removing ? "降低军衔" : "升级军衔",
    [`${namespace}.choice.rank-description`]: removing
      ? "持续点击兵模逐级降低，最低为 0 级"
      : "持续点击兵模逐级升级，最高为 4 级"
  };
  const enUS: Record<keyof typeof zhCN, string> = {
    [`${namespace}.label`]: removing ? "Remove unit effect" : "Add unit effect",
    [`${namespace}.description`]: removing
      ? "Choose an effect, then keep clicking units on the map or in the stack to remove it"
      : "Choose an effect, then keep clicking units on the map or in the stack to add it",
    [`${namespace}.busy`]: "Another edit is still running",
    [`${namespace}.host-unavailable`]: "This map host does not support unit effect mode",
    [`${namespace}.unavailable`]: "This scenario has no editable units",
    [`${namespace}.stale-choice`]: "The unit effect changed. Reopen the quick-action menu.",
    [`${namespace}.choice.assault`]: removing ? "Remove attack buff" : "Attack buff",
    [`${namespace}.choice.assault-description`]: removing
      ? "Keep clicking units to remove the attack buff; units without it stay unchanged"
      : "Keep clicking units to add the attack buff; existing buffs stay unchanged",
    [`${namespace}.choice.defense`]: removing ? "Remove defense buff" : "Defense buff",
    [`${namespace}.choice.defense-description`]: removing
      ? "Keep clicking units to remove the defense buff; units without it stay unchanged"
      : "Keep clicking units to add the defense buff; existing buffs stay unchanged",
    [`${namespace}.choice.transport`]: removing ? "Remove transport buff" : "Transport buff",
    [`${namespace}.choice.transport-description`]: removing
      ? "Keep clicking units to remove the transport buff; units without it stay unchanged"
      : "Keep clicking units to add the transport buff; existing buffs stay unchanged",
    [`${namespace}.choice.rank`]: removing ? "Lower rank" : "Upgrade rank",
    [`${namespace}.choice.rank-description`]: removing
      ? "Keep clicking units to lower one rank at a time, down to rank 0"
      : "Keep clicking units to upgrade one rank at a time, up to rank 4"
  };
  return localeMessageBundles(actionId, namespace, zhCN, enUS);
}

function armyDeleteLocaleMessages(actionId: string): readonly LocaleMessageBundleContribution[] {
  const namespace = `map.context.${actionId}`;
  const zhCN = {
    [`${namespace}.label`]: "快速删除兵模",
    [`${namespace}.description`]: "进入持续删除模式，左键点击地图或兵模顺序中的兵模立即删除",
    [`${namespace}.busy`]: "另一项编辑仍在执行",
    [`${namespace}.host-unavailable`]: "当前地图宿主不支持快速删除兵模模式",
    [`${namespace}.unavailable`]: "当前剧本没有可删除的兵模"
  };
  const enUS: Record<keyof typeof zhCN, string> = {
    [`${namespace}.label`]: "Quick delete units",
    [`${namespace}.description`]: "Enter persistent delete mode and click units on the map or in the stack to remove them",
    [`${namespace}.busy`]: "Another edit is still running",
    [`${namespace}.host-unavailable`]: "This map host does not support quick unit deletion",
    [`${namespace}.unavailable`]: "This scenario has no removable units"
  };
  return localeMessageBundles(actionId, namespace, zhCN, enUS);
}

function quickPaintLocaleMessages(actionId: string): readonly LocaleMessageBundleContribution[] {
  const namespace = `map.context.${actionId}`;
  const zhCN = {
    [`${namespace}.choice.neutral`]: "无归属国家",
    [`${namespace}.label`]: "快速填色",
    [`${namespace}.description`]: "选择目标国家并进入连续扫掠填色",
    [`${namespace}.busy`]: "另一项编辑仍在执行",
    [`${namespace}.configuration-unavailable`]: "当前地图宿主不支持配置快速填色工具",
    [`${namespace}.unavailable`]: "快速填色工具不可用",
    [`${namespace}.stale-country`]: "目标国家已失效，请重新打开快捷菜单。",
    [`${namespace}.configuration-failed`]: "快速填色目标未被当前工具接受，请重新打开快捷菜单。",
    [`${namespace}.activation-failed`]: "快速填色工具启动失败",
    [`${namespace}.choice.country-description`]: "国家 {id} · 阵营 {alliance}"
  };
  const enUS: Record<keyof typeof zhCN, string> = {
    [`${namespace}.choice.neutral`]: "Unowned country",
    [`${namespace}.label`]: "Quick paint",
    [`${namespace}.description`]: "Choose a target country and start continuous sweep painting",
    [`${namespace}.busy`]: "Another edit is still running",
    [`${namespace}.configuration-unavailable`]: "This map host cannot configure the quick-paint tool",
    [`${namespace}.unavailable`]: "The quick-paint tool is unavailable",
    [`${namespace}.stale-country`]: "The target country changed. Reopen the quick-action menu.",
    [`${namespace}.configuration-failed`]: "The active tool rejected the quick-paint target. Reopen the quick-action menu.",
    [`${namespace}.activation-failed`]: "Failed to start the quick-paint tool",
    [`${namespace}.choice.country-description`]: "Country {id} · faction {alliance}"
  };
  return localeMessageBundles(actionId, namespace, zhCN, enUS);
}

function incomeBrushLocaleMessages(actionId: string): readonly LocaleMessageBundleContribution[] {
  const namespace = `map.context.${actionId}`;
  const zhCN = {
    [`${namespace}.label`]: "税收设置模式",
    [`${namespace}.description`]: "使用 M/F 选择金钱或工业并逐地块设置",
    [`${namespace}.busy`]: "另一项编辑仍在执行",
    [`${namespace}.unavailable`]: "当前地图不支持批量设置收入",
    [`${namespace}.activation-failed`]: "快速设置收入工具启动失败"
  };
  const enUS: Record<keyof typeof zhCN, string> = {
    [`${namespace}.label`]: "Tax setup mode",
    [`${namespace}.description`]: "Use M/F to select money or industry and apply the value area by area",
    [`${namespace}.busy`]: "Another edit is still running",
    [`${namespace}.unavailable`]: "Income batch editing is unavailable on this map",
    [`${namespace}.activation-failed`]: "Failed to start the quick income brush"
  };
  return localeMessageBundles(actionId, namespace, zhCN, enUS);
}

function localeMessageBundles(
  actionId: string,
  namespace: string,
  zhCN: Readonly<Record<string, string>>,
  enUS: Readonly<Record<string, string>>
): readonly LocaleMessageBundleContribution[] {
  return [
    {
      apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
      id: `${actionId}-ui`,
      locale: "zh-CN",
      namespace,
      messages: zhCN
    },
    {
      apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
      id: `${actionId}-ui`,
      locale: "en-US",
      namespace,
      messages: enUS
    }
  ];
}
export function scenarioAreaAvailabilityBrushContextAction(
  mode: ScenarioMode,
  enabled: boolean
): MapContextActionContribution {
  const actionId = `batch-${enabled ? "open" : "close"}-${mode}-areas`;
  const namespace = `map.context.${actionId}`;
  const toolId = `quick-paint-${mode}`;
  const label = enabled ? "批量开放地块" : "批量关闭地块";
  const description = "按住左键涂抹，仅修改地块开放状态，保留国家、建筑与驻军";
  return {
    apiVersion: MAP_CONTEXT_ACTION_API_VERSION,
    id: actionId,
    label,
    labelKey: `${namespace}.label`,
    description,
    descriptionKey: `${namespace}.description`,
    order: enabled ? 31 : 32,
    group: "batch-operation",
    icon: Power,
    focusTarget: "canvas",
    localeMessages: localeMessageBundles(actionId, namespace, {
      [`${namespace}.label`]: label,
      [`${namespace}.description`]: description,
      [`${namespace}.busy`]: "另一项编辑仍在执行",
      [`${namespace}.unavailable`]: "当前地图不支持地块开放状态笔刷",
      [`${namespace}.failed`]: "地块开放状态笔刷启动失败"
    }, {
      [`${namespace}.label`]: enabled ? "Batch open areas" : "Batch close areas",
      [`${namespace}.description`]: "Hold and paint availability while preserving ownership, buildings and units",
      [`${namespace}.busy`]: "Another edit is still running",
      [`${namespace}.unavailable`]: "The area availability brush is unavailable",
      [`${namespace}.failed`]: "Failed to activate the area availability brush"
    }),
    visible: context => scenarioDocumentState(context, mode) !== null,
    disabled: context => !context.configureTool
      || context.workspace.busyAction !== null
      || (context.getToolState(toolId)?.disabled ?? true),
    disabledReason: context => context.workspace.busyAction !== null
      ? context.translate(`${namespace}.busy`, {}, "另一项编辑仍在执行")
      : context.getToolState(toolId)?.disabledReason
        || context.translate(`${namespace}.unavailable`, {}, "当前地图不支持地块开放状态笔刷"),
    execute: context => {
      if (context.signal.aborted) return;
      if (!context.configureTool?.(toolId, "countryId", enabled ? SCENARIO_AREA_BRUSH_OPEN : SCENARIO_AREA_BRUSH_CLOSED)
        || !context.activateTool(toolId, true)) {
        throw new Error(context.translate(`${namespace}.failed`, {}, "地块开放状态笔刷启动失败"));
      }
    }
  };
}
