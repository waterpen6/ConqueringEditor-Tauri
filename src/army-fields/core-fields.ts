import {
  LOCALE_MESSAGE_BUNDLE_API_VERSION,
  type LocaleMessageBundleContribution
} from "../i18n";
import {
  ARMY_FIELD_API_VERSION,
  type ArmyFieldBinding,
  type ArmyFieldContribution,
  type ArmyFieldEditorKind,
  type ArmyFieldGroup,
  type ArmyFieldOption
} from "./contracts";

interface FieldDefinition {
  readonly id: string;
  readonly binding: ArmyFieldBinding;
  readonly group: ArmyFieldGroup;
  readonly order: number;
  readonly editor: ArmyFieldEditorKind;
  readonly zhLabel: string;
  readonly enLabel: string;
  readonly zhDescription: string;
  readonly enDescription: string;
  readonly readOnly?: boolean;
  readonly required?: boolean;
  readonly integer?: boolean;
  readonly min?: number;
  readonly max?: number;
  readonly step?: number;
  readonly searchable?: boolean;
  readonly sortable?: boolean;
  readonly options?: readonly (ArmyFieldOption & { readonly enLabel: string })[];
}

const inheritedBooleanOptions = [
  {
    value: "",
    label: "保持游戏默认",
    enLabel: "Unspecified (preserve protocol default)",
    labelKey: ""
  },
  { value: "1", label: "启用", enLabel: "Enabled", labelKey: "" },
  { value: "0", label: "禁用", enLabel: "Disabled", labelKey: "" }
] as const;

const definitions: readonly FieldDefinition[] = [
  core("army-type", "armyType", "identity", 10, "text", "兵种代码", "Unit code", "内部引用代码：以英文字母或下划线开头，仅使用英文字母、数字、下划线和连字符。已有旧代码可保留。", "Internal reference: start with a letter or underscore; use ASCII letters, digits, underscores and hyphens. Existing legacy codes are preserved.", { required: true, searchable: true, sortable: true }),
  attribute("display-name", "name", "identity", 20, "text", "显示名称", "Display name", "支持中文，与兵种代码独立；留空使用默认名称。", "Separate from the internal code; leave blank for the default name.", { searchable: true }),
  core("strength", "strength", "combat", 110, "number", "基础血量", "Base strength", "兵种的基础生命值；只有运输船、空袭、轰炸机、空降兵和核弹工具兵种可为零", "Base health; only carrier, airstrike, bomber, airborne, and nuclear-bomb utility units may use zero", { required: true, integer: true, min: 0, max: 9999, step: 1, sortable: true }),
  core("movement", "movement", "combat", 120, "number", "行动力", "Movement", "每回合基础行动点", "Base movement points per turn", { required: true, integer: true, min: 0, max: 99, step: 1, sortable: true }),
  core("min-attack", "minAttack", "combat", 130, "number", "最小攻击", "Minimum attack", "基础攻击区间下限", "Lower bound of base attack", { required: true, integer: true, min: 0, max: 9999, step: 1, sortable: true }),
  core("max-attack", "maxAttack", "combat", 140, "number", "最大攻击", "Maximum attack", "基础攻击区间上限", "Upper bound of base attack", { required: true, integer: true, min: 0, max: 9999, step: 1, sortable: true }),
  attribute("domain", "domain", "behavior", 210, "select", "作战域", "Domain", "陆地或海军单位行为", "Land or naval unit behavior", choiceOptions(["land", "navy"], ["陆地", "海军"], ["Land", "Navy"])),
  attribute("production-rule", "productionrule", "production", 180, "select", "产出条件", "Production requirement", "只修改建筑等级限制；归属、地形、叠兵上限、资源和卡片解锁条件仍然有效。默认沿用原卡片规则。", "Overrides building requirements only; ownership, terrain, capacity, cost and card availability still apply. Unspecified preserves legacy card rules.", choiceOptions(["city", "industry", "either", "both", "any"], ["城市等级", "工业等级", "城市或工业", "城市且工业", "不限制建筑等级"], ["City", "Industry", "City or industry", "City and industry", "No building requirement"])),
  attribute("production-city-level", "productioncitylevel", "production", 181, "number", "所需城市等级", "Required city level", "选择城市相关条件后生效；留空为 1 级。", "Used by city requirements; blank means level 1.", { integer: true, min: 1, max: 10, step: 1 }),
  attribute("production-industry-level", "productionindustrylevel", "production", 182, "number", "所需工业等级", "Required industry level", "选择工业相关条件后生效；留空为 1 级。", "Used by industry requirements; blank means level 1.", { integer: true, min: 1, max: 10, step: 1 }),
  attribute("targeting", "targeting", "behavior", 220, "select", "攻击方式", "Targeting", "邻接、射程、空袭或远程行为", "Adjacent, ranged, airstrike, or remote behavior", choiceOptions(["adjacent", "range", "airstrike", "remote", "airborne"], ["邻接", "射程", "空袭半径", "远程半径", "空运半径"], ["Adjacent", "Range", "Airstrike radius", "Remote radius", "Airborne radius"])),
  attribute("attack-class", "attackclass", "behavior", 230, "select", "攻击类别", "Attack class", "用于反击与能力匹配的攻击类别", "Attack class used by counter and ability rules", choiceOptions(["direct", "artillery", "rocket", "air"], ["直接", "火炮", "火箭", "空中"], ["Direct", "Artillery", "Rocket", "Air"])),
  attribute("counter-classes", "counterclasses", "behavior", 240, "text", "反击判定", "Counter classes", "选择这个兵种可以反击的攻击类型", "Choose the attack categories this unit can counter", { searchable: true }),
  attribute("attack-cost", "attackcost", "behavior", 250, "number", "攻击行动消耗", "Attack cost", "每次攻击消耗的行动点", "Movement points spent per attack", { integer: true, min: 0, max: 99, step: 1 }),
  attribute("min-range", "minrange", "range", 310, "number", "最小射程", "Minimum range", "射程攻击的最近距离", "Minimum distance for ranged targeting", { integer: true, min: 1, max: 99, step: 1 }),
  attribute("max-range", "maxrange", "range", 320, "number", "最大射程", "Maximum range", "射程攻击的最远距离", "Maximum distance for ranged targeting", { integer: true, min: 1, max: 99, step: 1 }),
  attribute("combat-radius", "combatradius", "range", 330, "number", "基础作战半径", "Combat radius", "远程、空袭或运输的基础像素半径", "Base pixel radius for remote, airstrike, or transport behavior", { min: 0, max: 5000, step: 1 }),
  attribute("radius-per-tech", "radiuspertech", "range", 340, "number", "科技半径加成", "Radius per technology", "每级科技增加的作战半径", "Combat radius added per technology level", { min: 0, max: 1000, step: 1 }),
  attribute("radius-medal-bonus", "radiusmedalbonus", "range", 350, "number", "勋章半径加成", "Medal radius bonus", "勋章提供的作战半径", "Combat radius granted by medals", { min: 0, max: 5000, step: 1 }),
  attribute("max-combat-radius", "maxcombatradius", "range", 360, "number", "最大作战半径", "Maximum combat radius", "作战半径的硬上限", "Hard upper limit for combat radius", { min: 0, max: 5000, step: 1 }),
  attribute("construction-damage-chance", "constructiondamagechance", "modifiers", 410, "number", "建筑破坏概率", "Construction damage chance", "攻击建筑时的破坏概率百分比", "Percentage chance to damage construction", { min: 0, max: 100, step: 1 }),
  attribute("attack-multiplier", "attackmultiplier", "modifiers", 420, "number", "伤害倍率", "Attack multiplier", "最终攻击伤害倍率", "Final attack damage multiplier", { min: 0, max: 10, step: 0.01 }),
  attribute("received-damage-multiplier", "receiveddamagemultiplier", "modifiers", 430, "number", "承伤倍率", "Received damage multiplier", "受到攻击时的伤害倍率", "Damage multiplier when receiving an attack", { min: 0, max: 10, step: 0.01 }),
  attribute("radar-damage-multiplier", "radardamagemultiplier", "modifiers", 440, "number", "雷达伤害倍率", "Radar damage multiplier", "雷达相关规则使用的伤害倍率", "Damage multiplier used by radar rules", { min: 0, max: 10, step: 0.01 }),
  attribute("splash-falloff", "splashfalloff", "modifiers", 450, "number", "叠兵溅射衰减", "Stack splash falloff", "同地块多支部队的溅射衰减", "Splash falloff across stacked units", { min: 0, max: 100, step: 0.01, mirrors: ["stacksplashfalloff"] }),
  attribute("adjacent-splash-percent", "adjacentsplashpercent", "modifiers", 460, "number", "邻区溅射比例", "Adjacent splash percent", "对相邻地块造成的伤害百分比", "Damage percentage applied to adjacent areas", { integer: true, min: 0, max: 100, step: 1 }),
  booleanAttribute("retain-movement-on-kill", "retainmoveonkill", 510, "歼灭后保留行动力", "Retain movement on kill", "歼灭目标后不消耗剩余行动力", "Preserve remaining movement after eliminating a target"),
  booleanAttribute("fort-second-attack", "fortsecondattack", 520, "攻击要塞时遭二次反击", "Extra counter from forts", "启用后，这个兵种攻击要塞里的敌军且没有将其消灭时，守军会再反击一次，相当于受到两倍反击；火箭类守军不触发。这不会让本兵种多攻击一次。游戏默认只有海军启用。", "When enabled, attacking an enemy inside a fort without destroying it lets the defender counterattack once more, so this unit takes double counter damage. Rocket defenders do not trigger it. It does not grant this unit an extra attack. By default only naval units have it."),
  booleanAttribute("can-occupy", "canoccupy", 530, "可占领地块", "Can occupy", "允许单位占领目标地块", "Allow the unit to occupy target areas"),
  booleanAttribute("entrenchment-stop", "entrenchmentstop", 540, "堑壕阻断移动", "Entrenchment stops movement", "经过堑壕后停止移动", "Stop movement after crossing entrenchment"),
  booleanAttribute("air-unit", "airunit", 550, "空中单位", "Air unit", "按空中单位规则处理", "Apply air-unit rules", ["airforce"]),
  booleanAttribute("transport-unit", "transportunit", 560, "运输单位", "Transport unit", "允许执行运输类行为", "Allow transport behavior"),
  booleanAttribute("sailor", "sailor", 570, "水兵", "Sailor", "陆军无需运输船即可入水，入水只扣正常移动费用；攻击水中陆军时获得下方设置的伤害加成。默认关闭。", "Land units can enter water without a transport and pay only normal movement costs. Gain the configured damage bonus against land units in water. Disabled by default."),
  attribute("sailor-water-attack-bonus", "sailorwaterattackbonus", "traits", 571, "number", "水兵对水中陆军伤害加成（%）", "Sailor damage bonus against land units in water (%)", "仅启用水兵后生效，留空为 25%；例如填写 50 表示伤害增加 50%。", "Applies only with Sailor enabled. Blank means 25%; 50 increases damage by 50%.", { min: 0, max: 1000, step: 1 }),
  booleanAttribute("mobile-retreat", "mobileretreat", 580, "机动", "Mobile retreat", "受到攻击并存活后，自动退到相邻可容纳的己方地块，优先选择周围敌军最少的位置；无路可退时留在原地。默认关闭。", "After surviving attack damage, retreat to a legal adjacent friendly-owned area with the fewest nearby enemies. Stay when no destination is available. Disabled by default."),
  booleanAttribute("cross-country", "crosscountry", 590, "越野", "Cross-country", "每步移动只消耗 1 点行动力，忽略地块和方向的额外地形费用；仍遵守阻断、单向通行及叠兵限制。默认关闭。", "Pay 1 movement point per step, ignoring extra area and directional terrain costs. Blocking, one-way connections and capacity limits still apply. Disabled by default.")
];

export const coreArmyFields: readonly ArmyFieldContribution[] = definitions.map(toContribution);

function core(
  id: string,
  field: Extract<ArmyFieldBinding, { kind: "core" }>["field"],
  group: ArmyFieldGroup,
  order: number,
  editor: ArmyFieldEditorKind,
  zhLabel: string,
  enLabel: string,
  zhDescription: string,
  enDescription: string,
  options: Partial<FieldDefinition> = {}
): FieldDefinition {
  return {
    id,
    binding: { kind: "core", field },
    group,
    order,
    editor,
    zhLabel,
    enLabel,
    zhDescription,
    enDescription,
    ...options
  };
}

function attribute(
  id: string,
  name: string,
  group: ArmyFieldGroup,
  order: number,
  editor: ArmyFieldEditorKind,
  zhLabel: string,
  enLabel: string,
  zhDescription: string,
  enDescription: string,
  options: Partial<FieldDefinition> & { mirrors?: readonly string[] } = {}
): FieldDefinition {
  const { mirrors, ...fieldOptions } = options;
  return {
    id,
    binding: { kind: "attribute", name, mirrors },
    group,
    order,
    editor,
    zhLabel,
    enLabel,
    zhDescription,
    enDescription,
    ...fieldOptions
  };
}

function booleanAttribute(
  id: string,
  name: string,
  order: number,
  zhLabel: string,
  enLabel: string,
  zhDescription: string,
  enDescription: string,
  mirrors?: readonly string[]
): FieldDefinition {
  return attribute(
    id,
    name,
    "traits",
    order,
    "select",
    zhLabel,
    enLabel,
    zhDescription,
    enDescription,
    { options: inheritedBooleanOptions, mirrors }
  );
}

function choiceOptions(
  values: readonly string[],
  zhLabels: readonly string[],
  enLabels: readonly string[]
): Pick<FieldDefinition, "options"> {
  return {
    options: [
      ...inheritedBooleanOptions.slice(0, 1),
      ...values.map((value, index) => ({
        value,
        label: zhLabels[index] ?? value,
        enLabel: enLabels[index] ?? value,
        labelKey: ""
      }))
    ]
  };
}

function toContribution(definition: FieldDefinition): ArmyFieldContribution {
  const namespace = `armies.field.${definition.id}`;
  const options = definition.options?.map((option, index) => ({
    value: option.value,
    label: option.label,
    labelKey: `${namespace}.option.${optionKey(option.value, index)}`
  }));
  return {
    apiVersion: ARMY_FIELD_API_VERSION,
    id: definition.id,
    binding: definition.binding,
    label: definition.zhLabel,
    labelKey: `${namespace}.label`,
    description: definition.zhDescription,
    descriptionKey: `${namespace}.description`,
    group: definition.group,
    order: definition.order,
    editor: definition.editor,
    readOnly: definition.readOnly,
    required: definition.required,
    integer: definition.integer,
    min: definition.min,
    max: definition.max,
    step: definition.step,
    options,
    searchable: definition.searchable,
    sortable: definition.sortable,
    localeMessages: fieldLocaleMessages(definition, options)
  };
}

function fieldLocaleMessages(
  definition: FieldDefinition,
  options: readonly ArmyFieldOption[] | undefined
): readonly LocaleMessageBundleContribution[] {
  const namespace = `armies.field.${definition.id}`;
  const zhMessages: Record<string, string> = {
    [`${namespace}.label`]: definition.zhLabel,
    [`${namespace}.description`]: definition.zhDescription
  };
  const enMessages: Record<string, string> = {
    [`${namespace}.label`]: definition.enLabel,
    [`${namespace}.description`]: definition.enDescription
  };
  options?.forEach((option, index) => {
    if (!option.labelKey) return;
    zhMessages[option.labelKey] = definition.options?.[index]?.label ?? option.label;
    enMessages[option.labelKey] = definition.options?.[index]?.enLabel ?? option.label;
  });
  return [
    {
      apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
      id: `armies-field-${definition.id}`,
      locale: "zh-CN",
      namespace,
      messages: zhMessages
    },
    {
      apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
      id: `armies-field-${definition.id}`,
      locale: "en-US",
      namespace,
      messages: enMessages
    }
  ];
}

function optionKey(value: string, index: number): string {
  if (!value) return "unspecified";
  if (value === "1") return "enabled";
  if (value === "0") return "disabled";
  const normalized = value
    .replace(/[^a-z0-9]+/gi, "-")
    .replace(/^-|-$/g, "")
    .toLowerCase();
  if (!normalized) return `item-${index + 1}`;
  return /^[a-z]/.test(normalized) ? normalized : `value-${normalized}`;
}
