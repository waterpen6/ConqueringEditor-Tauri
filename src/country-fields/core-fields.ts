import {
  LOCALE_MESSAGE_BUNDLE_API_VERSION,
  type LocaleMessageBundleContribution
} from "../i18n";
import {
  COUNTRY_FIELD_API_VERSION,
  type CountryFieldContribution,
  type CountryFieldEditorKind,
  type CountryFieldGroup,
  type CountryFieldKey,
  type CountryFieldOption
} from "./contracts";

interface FieldDefinition {
  id: string;
  field: CountryFieldKey;
  group: CountryFieldGroup;
  order: number;
  editor: CountryFieldEditorKind;
  zhLabel: string;
  enLabel: string;
  zhDescription: string;
  enDescription: string;
  readOnly?: boolean;
  required?: boolean;
  maxBytes?: number;
  min?: number;
  max?: number;
  step?: number;
  searchable?: boolean;
  sortable?: boolean;
  options?: readonly (CountryFieldOption & { enLabel: string })[];
}

const allianceOptions = ["a", "b", "c", "e", "f", "g", "h", "i", "j", "k", "l", "m", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z"]
  .map((value, index) => ({
    value,
    label: `阵营 ${index + 1}`,
    enLabel: `Faction ${index + 1}`,
    labelKey: `countries.field.alliance.option.${value}`
  }));

const techOptions = Array.from({ length: 5 }, (_, index) => ({
  value: String(index + 1),
  label: `等级 ${index + 1}`,
  enLabel: `Level ${index + 1}`,
  labelKey: `countries.field.tech-level.option.level-${index + 1}`
}));

const definitions: readonly FieldDefinition[] = [
  { id: "id", field: "id", group: "identity", order: 10, editor: "text", zhLabel: "国家代码", enLabel: "Country ID", zhDescription: "WC2 征服选择与运行时引用代码，最多 7 字节", enDescription: "WC2 conquest-selection and runtime reference, up to 7 bytes", readOnly: true, required: true, maxBytes: 7, searchable: true, sortable: true },
  { id: "label", field: "label", group: "identity", order: 20, editor: "text", zhLabel: "显示名称", enLabel: "Display name", zhDescription: "编辑器与界面显示名称", enDescription: "Editor and UI display name", searchable: true, sortable: true },
  { id: "name", field: "name", group: "identity", order: 30, editor: "text", zhLabel: "资源名称", enLabel: "Resource name", zhDescription: "旗帜、卡牌、兵种与征服国家选择资源键，最多 7 字节", enDescription: "Flag, card, army, and conquest-selection resource key, up to 7 bytes", required: true, maxBytes: 7, searchable: true, sortable: true },
  { id: "commander", field: "commander", group: "command", order: 110, editor: "text", zhLabel: "指挥官", enLabel: "Commander", zhDescription: "默认指挥官资源代码，最多 19 字节", enDescription: "Default commander resource ID, up to 19 bytes", required: true, maxBytes: 19, searchable: true },
  { id: "ai", field: "ai", group: "command", order: 120, editor: "select", zhLabel: "控制方", enLabel: "Controller", zhDescription: "征服模式中，开局所选国家始终由玩家控制；额外固定为玩家的国家也可按回合轮流操作。未固定的旧剧本沿用原有选国规则。", enDescription: "In conquest, the selected country is always player-controlled. Additional fixed player countries take turns locally. Legacy scenarios without fixed control retain country selection rules.", options: [
    { value: "0", label: "玩家控制", enLabel: "Player", labelKey: "countries.field.ai.option.player" },
    { value: "1", label: "电脑控制", enLabel: "AI", labelKey: "countries.field.ai.option.ai" }
  ] },
  { id: "control-mode", field: "controlMode", group: "command", order: 125, editor: "select", zhLabel: "控制策略", enLabel: "Control policy", zhDescription: "征服模式中，未选中的国家按固定控制方生效；开局选中的国家始终由玩家控制。沿用游戏规则保持旧剧本行为，联网模式由房间玩家分配。", enDescription: "In conquest, fixed control applies to unselected countries; the selected country is always player-controlled. Game default preserves legacy scenarios, and network games use lobby assignments.", options: [
    { value: "", label: "沿用游戏规则", enLabel: "Game default", labelKey: "countries.field.control-mode.option.default" },
    { value: "fixed", label: "按控制方固定", enLabel: "Use configured controller", labelKey: "countries.field.control-mode.option.fixed" }
  ] },
  { id: "defeated", field: "defeated", group: "command", order: 130, editor: "select", zhLabel: "战败规则", enLabel: "Defeat rule", zhDescription: "国家判负条件", enDescription: "Country defeat condition", options: [
    { value: "land", label: "失去领土", enLabel: "No territory", labelKey: "countries.field.defeated.option.land" },
    { value: "army", label: "失去部队", enLabel: "No armies", labelKey: "countries.field.defeated.option.army" },
    { value: "core", label: "失去核心", enLabel: "No core areas", labelKey: "countries.field.defeated.option.core" },
    { value: "capitallost", label: "失去首都及陆地港口", enLabel: "No capital or land port", labelKey: "countries.field.defeated.option.capitallost" },
    { value: "legacycore", label: "失去城市及陆地港口", enLabel: "No city or land port", labelKey: "countries.field.defeated.option.legacycore" }
  ] },
  { id: "money", field: "money", group: "economy", order: 210, editor: "number", zhLabel: "初始金钱", enLabel: "Starting funds", zhDescription: "场景开始时的有符号整数金钱", enDescription: "Signed-integer funds available at scenario start", min: -2147483648, max: 2147483647, step: 1, sortable: true },
  { id: "industry", field: "industry", group: "economy", order: 220, editor: "number", zhLabel: "初始工业", enLabel: "Starting industry", zhDescription: "场景开始时的有符号整数工业", enDescription: "Signed-integer industry available at scenario start", min: -2147483648, max: 2147483647, step: 1, sortable: true },
  { id: "tax-factor", field: "taxFactor", group: "economy", order: 230, editor: "number", zhLabel: "电脑收入倍率", enLabel: "AI income factor", zhDescription: "电脑资源收入乘数", enDescription: "AI resource income multiplier", min: 0, max: 1000, step: 0.01, sortable: true },
  { id: "tech-level", field: "techLevel", group: "economy", order: 240, editor: "select", zhLabel: "科技等级", enLabel: "Technology level", zhDescription: "初始科技等级", enDescription: "Initial technology level", options: techOptions, sortable: true },
  { id: "alliance", field: "alliance", group: "diplomacy", order: 310, editor: "select", zhLabel: "所属阵营", enLabel: "Faction", zhDescription: "外交阵营代码", enDescription: "Diplomatic faction code", options: [
    { value: "n", label: "中立", enLabel: "Neutral", labelKey: "countries.field.alliance.option.neutral" },
    ...allianceOptions
  ], searchable: true, sortable: true },
  { id: "red", field: "red", group: "appearance", order: 410, editor: "number", zhLabel: "红色通道", enLabel: "Red channel", zhDescription: "地图颜色红色通道", enDescription: "Map color red channel", min: 0, max: 255, step: 1 },
  { id: "green", field: "green", group: "appearance", order: 420, editor: "number", zhLabel: "绿色通道", enLabel: "Green channel", zhDescription: "地图颜色绿色通道", enDescription: "Map color green channel", min: 0, max: 255, step: 1 },
  { id: "blue", field: "blue", group: "appearance", order: 430, editor: "number", zhLabel: "蓝色通道", enLabel: "Blue channel", zhDescription: "地图颜色蓝色通道", enDescription: "Map color blue channel", min: 0, max: 255, step: 1 },
  { id: "alpha", field: "alpha", group: "appearance", order: 440, editor: "number", zhLabel: "不透明度", enLabel: "Opacity", zhDescription: "地图颜色 Alpha 通道", enDescription: "Map color alpha channel", min: 0, max: 255, step: 1 }
];

export const coreCountryFields: readonly CountryFieldContribution[] = definitions.map(toContribution);

function toContribution(definition: FieldDefinition): CountryFieldContribution {
  const namespace = `countries.field.${definition.id}`;
  return {
    apiVersion: COUNTRY_FIELD_API_VERSION,
    id: definition.id,
    field: definition.field,
    group: definition.group,
    order: definition.order,
    editor: definition.editor,
    label: definition.zhLabel,
    labelKey: `${namespace}.label`,
    description: definition.zhDescription,
    descriptionKey: `${namespace}.description`,
    readOnly: definition.readOnly,
    required: definition.required,
    maxBytes: definition.maxBytes,
    min: definition.min,
    max: definition.max,
    step: definition.step,
    searchable: definition.searchable,
    sortable: definition.sortable,
    options: definition.options?.map(({ enLabel: _enLabel, ...option }) => option),
    localeMessages: fieldLocaleMessages(definition)
  };
}

function fieldLocaleMessages(
  definition: FieldDefinition
): readonly LocaleMessageBundleContribution[] {
  const namespace = `countries.field.${definition.id}`;
  const zhMessages: Record<string, string> = {
    [`${namespace}.label`]: definition.zhLabel,
    [`${namespace}.description`]: definition.zhDescription
  };
  const enMessages: Record<string, string> = {
    [`${namespace}.label`]: definition.enLabel,
    [`${namespace}.description`]: definition.enDescription
  };
  for (const option of definition.options ?? []) {
    if (!option.labelKey) continue;
    zhMessages[option.labelKey] = option.label;
    enMessages[option.labelKey] = option.enLabel;
  }
  return [
    {
      apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
      id: `countries-field-${definition.id}`,
      locale: "zh-CN",
      namespace,
      messages: zhMessages
    },
    {
      apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
      id: `countries-field-${definition.id}`,
      locale: "en-US",
      namespace,
      messages: enMessages
    }
  ];
}
