import {
  Ban,
  Bot,
  Factory,
  Flag,
  GitBranch,
  Handshake,
  Hammer,
  Layers3,
  MapPinned,
  Power,
  ShieldAlert,
  Swords
} from "@lucide/vue";
import type { Component } from "vue";
import {
  EVENT_NODE_API_VERSION,
  type EventFieldDefinition,
  type EventFieldOption,
  type EventNodeContribution,
  type EventNodeKind
} from "./contracts";
import { eventMessageSegment, eventNodeNamespace } from "./keys";

interface NodeBlueprint {
  type: string;
  label: string;
  description: string;
  fields: readonly EventFieldDefinition[];
  defaults?: Readonly<Record<string, string>>;
  allowNegate?: boolean;
  icon?: Component;
}

const booleanOptions: readonly EventFieldOption[] = [
  { value: "1", label: "是" },
  { value: "0", label: "否" }
];

const country = field("country", "国家", "text", { required: true, picker: "country" });
const area = field("area", "地块", "number", { required: true, min: 0, step: 1, picker: "area" });
const amount = numberField("amount", "数值", 0);
const minimum = numberField("min", "最小值", 0);
const maximum = numberField("max", "最大值", 0);
const comparator = selectField("operator", "比较", [
  { value: "eq", label: "等于" },
  { value: "ne", label: "不等于" },
  { value: "lt", label: "小于" },
  { value: "lte", label: "小于等于" },
  { value: "gt", label: "大于" },
  { value: "gte", label: "大于等于" }
]);
const alliance = field("alliance", "阵营", "select", {
  required: true,
  picker: "alliance",
  allowNeutralAlliance: true,
  allowKeepAlliance: true,
  options: [
    { value: "-1", label: "保持不变" },
    { value: "a", label: "同盟" },
    { value: "b", label: "轴心" },
    { value: "n", label: "中立" }
  ]
});

const conditionBlueprints: readonly NodeBlueprint[] = [
  condition("areaOwner", "地块所属", "检查地块是否由指定国家控制", [country, area, toggle("owned", "必须占领")], { owned: "1" }, MapPinned, false),
  condition("areaOwnerChanged", "地块归属变化", "检查地块归属是否发生变化", [country, area, toggle("owned", "当前占领")], { owned: "1" }, MapPinned, false),
  condition("areaEncircled", "地块被包围", "检查指定地块的包围状态", [area, toggle("owned", "己方地块")], { owned: "1" }, ShieldAlert, false),
  condition("areaEncirclementChanged", "包围状态变化", "检查地块包围状态是否改变", [area, toggle("owned", "己方地块")], { owned: "1" }, ShieldAlert, false),
  condition("countryTurn", "国家回合", "在指定国家的回合触发", [country], {}, Flag),
  condition("countryDefeated", "国家战败", "检查指定国家是否战败", [country], {}, Flag),
  condition("countryLandBelow", "国土占比低于", "检查国家国土占比阈值", [country, numberField("amount", "百分比", 0, 100)], {}, Flag),
  condition("countryLandPercentAtLeast", "国土占比至少", "检查国家国土占比下限", [country, numberField("amount", "百分比", 0, 100)], {}, Flag),
  condition("countryLandAtMost", "国土至多", "检查国家控制地块上限", [country, amount], {}, Flag),
  condition("countryLandAtLeast", "国土至少", "检查国家控制地块下限", [country, amount], {}, Flag),
  condition("moneyAtLeast", "资金至少", "检查国家资金下限", [country, amount], {}, Layers3),
  condition("moneyAtMost", "资金至多", "检查国家资金上限", [country, amount], {}, Layers3),
  condition("moneyRange", "资金范围", "检查国家资金区间", [country, minimum, maximum], {}, Layers3),
  condition("industryAtLeast", "工业至少", "检查国家工业下限", [country, amount], {}, Factory),
  condition("industryAtMost", "工业至多", "检查国家工业上限", [country, amount], {}, Factory),
  condition("industryRange", "工业范围", "检查国家工业区间", [country, minimum, maximum], {}, Factory),
  condition("roundAtLeast", "回合至少", "从指定回合开始满足", [amount], {}, Layers3),
  condition("roundAtMost", "回合至多", "在指定回合前满足", [amount], {}, Layers3),
  condition("roundEquals", "指定回合", "仅在指定回合满足", [amount], {}, Layers3),
  condition("roundRange", "回合范围", "在指定回合区间满足", [minimum, maximum], {}, Layers3),
  condition("roundPeriodic", "周期回合", "按固定周期满足", [amount, numberField("period", "周期", 1)], { amount: "0", period: "1" }, Layers3),
  condition("conditionGroup", "条件组", "创建可嵌套的 AND、OR、NOT 条件组", [
    field("parent", "父条件组 ID", "text", { picker: "condition-group", placeholder: "留空表示根组", maxLength: 63 }),
    selectField("join", "组内关系", [
      { value: "all", label: "全部满足" },
      { value: "any", label: "任一满足" }
    ])
  ], { join: "all" }, Layers3),
  condition("variableCompare", "变量比较", "比较剧本持久变量", [
    field("key", "变量名", "text", { required: true, placeholder: "例如 objective.stage", maxLength: 96 }),
    selectField("valueType", "类型", [
      { value: "integer", label: "整数" },
      { value: "boolean", label: "布尔" },
      { value: "string", label: "文本" }
    ]),
    comparator,
    field("value", "目标值", "text", { required: true, maxLength: 256 })
  ], { valueType: "integer", operator: "eq", value: "0" }, Layers3),
  condition("eventChoice", "决议结果", "检查目标事件选择的选项", [
    field("eventId", "事件", "text", { required: true, picker: "event" }),
    field("choiceId", "选项", "text", { required: true, picker: "event-choice", maxLength: 63 })
  ], {}, GitBranch),
  condition("armyProperty", "部队属性", "按选择器检查部队数量或状态", [
    selectField("targetMode", "目标范围", [
      { value: "area", label: "指定地块" },
      { value: "country", label: "指定国家" },
      { value: "all", label: "全场" }
    ]),
    field("area", "地块", "number", { min: 0, step: 1, picker: "area", visibleWhen: { field: "targetMode", equals: "area" } }),
    field("country", "国家", "text", { picker: "country", visibleWhen: { field: "targetMode", equals: "country" } }),
    selectField("selector", "筛选", [
      { value: "all", label: "全部" },
      { value: "first", label: "第一支" },
      { value: "armyType", label: "兵种" },
      { value: "instanceId", label: "实例 ID" }
    ]),
    field("army", "兵种", "text", { picker: "army", visibleWhen: { field: "selector", equals: "armyType" } }),
    field("instanceId", "实例 ID", "text", { maxLength: 64, visibleWhen: { field: "selector", equals: "instanceId" } }),
    selectField("property", "属性", [
      { value: "count", label: "数量" },
      { value: "hpPercent", label: "生命百分比" },
      { value: "level", label: "等级" },
      { value: "exp", label: "经验" },
      { value: "morale", label: "士气" },
      { value: "cards", label: "卡片位掩码" },
      { value: "movement", label: "行动力" },
      { value: "active", label: "激活状态" },
      { value: "attackBonus", label: "事件攻击加成" },
      { value: "defenseBonus", label: "事件防御加成" }
    ]),
    comparator,
    field("value", "目标值", "number", { required: true, step: 1 }),
    selectField("match", "多目标规则", [
      { value: "any", label: "任一目标" },
      { value: "all", label: "全部目标" }
    ])
  ], { targetMode: "area", area: "0", selector: "all", property: "count", operator: "gte", value: "1", match: "any" }, Bot),
  condition("countryProperty", "国家属性", "检查国家的游戏原生状态", [
    country,
    selectField("property", "属性", [
      { value: "land", label: "国土数" }, { value: "capitalCount", label: "首都数" },
      { value: "money", label: "资金" }, { value: "industry", label: "工业" },
      { value: "tech", label: "科技" }, { value: "ai", label: "AI 状态" },
      { value: "defeated", label: "战败状态" }, { value: "alliance", label: "阵营编号" },
      { value: "commanderLevel", label: "指挥官等级" }, { value: "commanderAlive", label: "指挥官存活" },
      { value: "commanderTurn", label: "指挥官冷却" }, { value: "medalLevel", label: "勋章等级" },
      { value: "cardCooldown", label: "卡片冷却" }, { value: "cardTimes", label: "卡片次数" }
    ]),
    numberField("index", "勋章或卡片编号", 0, 127),
    comparator,
    field("value", "目标值", "number", { required: true, step: 1 })
  ], { property: "land", index: "0", operator: "gte", value: "1" }, Flag),
  condition("areaProperty", "地区属性", "检查地区归属、建筑、设施和驻军状态", [
    area,
    selectField("property", "属性", [
      { value: "ownerAlliance", label: "所属阵营" }, { value: "constructionType", label: "建筑类型" },
      { value: "constructionLevel", label: "建筑等级" }, { value: "installation", label: "设施" },
      { value: "areaType", label: "地区类型" }, { value: "armyCount", label: "驻军数" },
      { value: "enabled", label: "是否启用" }, { value: "sea", label: "是否海洋" },
      { value: "tax", label: "基础税收" }
    ]),
    comparator,
    field("value", "目标值", "number", { required: true, step: 1 })
  ], { area: "0", property: "armyCount", operator: "gte", value: "1" }, MapPinned),
  condition("diplomacyState", "外交状态", "检查两个阵营当前关系", [
    field("allianceA", "阵营 A", "select", { required: true, picker: "alliance", options: [{ value: "a", label: "同盟" }, { value: "b", label: "轴心" }] }),
    field("allianceB", "阵营 B", "select", { required: true, picker: "alliance", options: [{ value: "a", label: "同盟" }, { value: "b", label: "轴心" }] }),
    selectField("relation", "关系", [{ value: "war", label: "战争" }, { value: "peace", label: "和平" }, { value: "alliance", label: "同盟" }])
  ], { allianceA: "a", allianceB: "b", relation: "war" }, Handshake)
];

const resourceFields = (): readonly EventFieldDefinition[] => [
  country,
  selectField("valueMode", "数值模式", [
    { value: "fixed", label: "固定" },
    { value: "random", label: "随机范围" }
  ]),
  numberField("amount", "数值", undefined, undefined, { field: "valueMode", equals: "fixed" }),
  numberField("min", "最小值", undefined, undefined, { field: "valueMode", equals: "random" }),
  numberField("max", "最大值", undefined, undefined, { field: "valueMode", equals: "random" })
];

const selectorFields = (): readonly EventFieldDefinition[] => [
  area,
  selectField("selector", "目标部队", [
    { value: "first", label: "第一支" },
    { value: "all", label: "全部" },
    { value: "armyType", label: "指定兵种" },
    { value: "country", label: "指定国家" },
    { value: "instanceId", label: "实例 ID" }
  ]),
  field("army", "兵种", "text", { picker: "army", visibleWhen: { field: "selector", equals: "armyType" } }),
  field("country", "国家", "text", { picker: "country", visibleWhen: { field: "selector", equals: "country" } }),
  field("instanceId", "实例 ID", "text", { maxLength: 64, visibleWhen: { field: "selector", equals: "instanceId" } })
];

const spawnArmyFields = (random: boolean): readonly EventFieldDefinition[] => [
  field("army", "兵种", "text", { required: true, picker: "army" }),
  numberField("level", "等级", 0, 4),
  field("cards", "卡片", "bitmask", { required: true, options: [
    { value: "1", label: "突击" }, { value: "2", label: "防御" },
    { value: "4", label: "航母运输" }, { value: "8", label: "指挥官" }
  ] }),
  numberField("count", random ? "生成总数" : "数量", 1, random ? 99 : 4),
  numberField("movement", "行动力", 0, 99),
  numberField("exp", "经验", 0),
  numberField("morale", "士气", 0, 2),
  field("instanceId", "实例 ID", "text", { placeholder: "可选，供后续事件精确引用", maxLength: 64 }),
  field("displayName", "显示名称", "text", { placeholder: "可选", maxLength: 32 })
];

const actionBlueprints: readonly NodeBlueprint[] = [
  action("countryIncident", "随机国家事件", "随机影响一个国家。奖励按存活国家平均回合收入计算；耗损只调整收入。复国选择无驻军的陆地旧都，不夺取存活国家最后的首都。概率和周期在触发条件中修改", [
    selectField("operation", "事件效果", [
      { value: "grantResources", label: "增加钱粮或军械" },
      { value: "reduceIncome", label: "暂时减少收入" },
      { value: "haltArmies", label: "部队停行" },
      { value: "reviveCountry", label: "亡国起义复国" }
    ]),
    field("property", "资源种类", "select", { required: true,
      options: [{ value: "money", label: "金钱" }, { value: "industry", label: "工业" }, { value: "both", label: "两者" }],
      visibleWhen: { field: "operation", in: ["grantResources", "reduceIncome"] } }),
    numberField("min", "最小比例（%）", 1, 1000, { field: "operation", in: ["grantResources", "reduceIncome"] },
      { field: "operation", values: { grantResources: 1000, reduceIncome: 100 } }),
    numberField("max", "最大比例（%）", 1, 1000, { field: "operation", in: ["grantResources", "reduceIncome"] },
      { field: "operation", values: { grantResources: 1000, reduceIncome: 100 } }),
    numberField("duration", "持续回合", 1, 10000, { field: "operation", in: ["reduceIncome", "haltArmies"] }),
    numberField("defeatWait", "亡国后至少等待回合", 1, 10000, { field: "operation", equals: "reviveCountry" }),
    numberField("reviveGap", "全局复国最小间隔", 1, 10000, { field: "operation", equals: "reviveCountry" }),
    field("army", "起义兵种", "text", { required: true, picker: "army", visibleWhen: { field: "operation", equals: "reviveCountry" } }),
    numberField("count", "起义部队数量", 1, 4, { field: "operation", equals: "reviveCountry" }),
    numberField("level", "起义部队等级", 0, 4, { field: "operation", equals: "reviveCountry" }),
    field("cards", "起义部队卡片", "bitmask", { required: true,
      visibleWhen: { field: "operation", equals: "reviveCountry" },
      options: [{ value: "1", label: "突击" }, { value: "2", label: "防御" },
        { value: "4", label: "运输船" }, { value: "8", label: "指挥官" }] })
  ], { operation: "grantResources", property: "money", min: "50", max: "100", duration: "1",
    defeatWait: "15", reviveGap: "40", army: "infantry", count: "4", level: "1", cards: "0" }, Layers3),
  action("money", "增加资金", "增加指定国家资金", resourceFields(), { valueMode: "fixed", amount: "100" }, Layers3),
  action("moneyDelta", "调整资金", "按正负值调整国家资金", resourceFields(), { valueMode: "fixed", amount: "1" }, Layers3),
  action("moneySet", "设定资金", "将国家资金设为目标值", resourceFields(), { valueMode: "fixed", amount: "0" }, Layers3),
  action("industry", "增加工业", "增加指定国家工业", resourceFields(), { valueMode: "fixed", amount: "10" }, Factory),
  action("industryDelta", "调整工业", "按正负值调整国家工业", resourceFields(), { valueMode: "fixed", amount: "1" }, Factory),
  action("industrySet", "设定工业", "将国家工业设为目标值", resourceFields(), { valueMode: "fixed", amount: "0" }, Factory),
  action("countryState", "国家状态", "修改国家阵营或战败状态", [
    country,
    alliance,
    selectField("defeated", "战败状态", [
      { value: "-1", label: "保持" },
      { value: "0", label: "未战败" },
      { value: "1", label: "战败" }
    ])
  ], { alliance: "-1", defeated: "-1" }, Flag),
  action("transferArea", "转移地块", "把地块及可选驻军转交给国家", [country, areaList(), toggle("transferArmies", "转移驻军")], { areas: "0", transferArmies: "1" }, MapPinned),
  action("spawnArmy", "生成部队", "在指定地块生成部队", [
    country,
    areaList("地块或 -1", true),
    ...spawnArmyFields(false)
  ], { areas: "-1", army: "infantry", level: "0", cards: "0", count: "1", movement: "0", exp: "0", morale: "0" }, Swords),
  action("randomSpawnArmy", "随机生成部队", "分别设置部队国家、候选地块国家和生成后的地块归属；遵守海陆兼容和叠兵上限，跳过有其他国家驻军的地块，不改变原驻军国家。触发条件与重复周期在触发条件页设置", [
    field("country", "部队所属国家", "text", { required: true, picker: "country" }),
    selectField("areaMode", "候选范围", [
      { value: "owned", label: "全地图（按国家筛选）" },
      { value: "explicit", label: "指定候选地块" },
      { value: "adjacent", label: "指定地块的相邻地块" }
    ]),
    field("areas", "候选地块", "area-list", { required: true, picker: "areas", visibleWhen: { field: "areaMode", equals: "explicit" } }),
    field("originArea", "中心地块", "number", { required: true, min: 0, step: 1, picker: "area", visibleWhen: { field: "areaMode", equals: "adjacent" } }),
    selectField("candidateOwner", "候选地块所属国家", [
      { value: "army", label: "部队所属国家" },
      { value: "any", label: "不限国家" },
      { value: "explicit", label: "指定国家" }
    ]),
    field("candidateCountry", "候选地块国家", "text", { required: true, picker: "country", visibleWhen: { field: "candidateOwner", equals: "explicit" } }),
    selectField("spawnOwner", "生成后的地块归属", [
      { value: "keep", label: "保持原归属" },
      { value: "army", label: "部队所属国家" },
      { value: "explicit", label: "指定国家" }
    ]),
    field("spawnCountry", "生成后的地块国家", "text", { required: true, picker: "country", visibleWhen: { field: "spawnOwner", equals: "explicit" } }),
    selectField("terrain", "海陆筛选", [
      { value: "any", label: "不限海陆（仍须兼容兵种）" },
      { value: "land", label: "仅陆地" }, { value: "sea", label: "仅海洋" }
    ]),
    selectField("construction", "建筑筛选", [
      { value: "any", label: "不限建筑" }, { value: "none", label: "无建筑" },
      { value: "city", label: "城市" }, { value: "industry", label: "工业" },
      { value: "airport", label: "机场" }
    ]),
    numberField("minConstructionLevel", "最低建筑等级", 1, 4, { field: "construction", in: ["city", "industry", "airport"] }, { field: "construction", values: { city: 4, industry: 3, airport: 1 } }),
    toggle("emptyOnly", "仅选择无驻军地块"),
    selectField("distribution", "随机分布", [
      { value: "random", label: "逐支随机（允许同一地块）" },
      { value: "distinct", label: "分散生成（每块最多一支）" }
    ]),
    selectField("shortage", "空间不足时", [
      { value: "partial", label: "尽量生成，无位置则跳过此效果" },
      { value: "requireAll", label: "必须足额，否则按事件失败策略处理" }
    ]),
    ...spawnArmyFields(true)
  ], { areaMode: "owned", candidateOwner: "army", spawnOwner: "keep", terrain: "any", construction: "any", minConstructionLevel: "1", emptyOnly: "0", distribution: "random", shortage: "partial", army: "infantry", level: "0", cards: "0", count: "4", movement: "0", exp: "0", morale: "0" }, Swords),
  action("removeArmy", "移除部队", "移除符合选择器的部队", selectorFields(), { area: "0", selector: "first" }, Bot),
  action("moveArmy", "移动部队", "把符合选择器的部队移至目标地块", [
    ...selectorFields(),
    field("targetArea", "目标地块", "number", { required: true, min: 0, step: 1, picker: "area" })
  ], { area: "0", targetArea: "1", selector: "first" }, Bot),
  action("armyState", "部队状态", "调整符合选择器的部队数值", [
    ...selectorFields(),
    numberField("hpDelta", "生命增量", -100, 100),
    numberField("levelDelta", "等级增量", -4, 4),
    numberField("attackDelta", "攻击增量"),
    numberField("defenseDelta", "防御增量"),
    numberField("movementDelta", "行动增量", -99, 99)
  ], { area: "0", selector: "first", hpDelta: "10" }, Bot),
  action("construction", "建筑操作", "设置、升级、降级或摧毁建筑", [
    areaList(),
    selectField("operation", "操作", [
      { value: "set", label: "设定" },
      { value: "upgrade", label: "升级" },
      { value: "downgrade", label: "降级" },
      { value: "destroy", label: "摧毁" }
    ]),
    selectField("construction", "建筑", [
      { value: "city", label: "城市" },
      { value: "industry", label: "工业" },
      { value: "airport", label: "机场" }
    ]),
    numberField(
      "level",
      "等级",
      1,
      4,
      { field: "operation", notEquals: "destroy" },
      { field: "construction", values: { city: 4, industry: 3, airport: 1 } }
    )
  ], { areas: "0", operation: "set", construction: "city", level: "1" }, Hammer),
  action("disableEvent", "禁用事件", "禁用同一剧本中的目标事件", [field("eventId", "目标事件", "text", { required: true, picker: "event" })], {}, Ban),
  action("incomeModifier", "收入修正", "临时调整国家的资金、工业或全部收入比例", [
    country,
    selectField("property", "收入类型", [
      { value: "money", label: "资金" },
      { value: "industry", label: "工业" },
      { value: "both", label: "资金与工业" }
    ]),
    numberField("percent", "百分比", -100),
    numberField("duration", "持续回合", 1)
  ], { property: "money", percent: "10", duration: "1" }, Layers3),
  action("countryMovementLock", "国家移动锁", "在指定回合内锁定国家移动", [country, numberField("duration", "持续回合", 1)], { duration: "1" }, ShieldAlert),
  action("areaMovementLock", "地块移动锁", "在指定回合内锁定地块移动", [areaList(), numberField("duration", "持续回合", 1)], { areas: "0", duration: "1" }, ShieldAlert),
  action("constructionRestriction", "建造限制", "临时限制国家建造能力", [
    country,
    toggle("blockArmy", "禁止部队"),
    toggle("blockCity", "禁止城市"),
    toggle("blockIndustry", "禁止工业"),
    numberField("duration", "持续回合", 1)
  ], { blockArmy: "1", blockCity: "0", blockIndustry: "0", duration: "1" }, Ban),
  action("diplomacyRelation", "外交关系", "修改两个阵营之间的外交状态", [
    field("allianceA", "阵营 A", "select", {
      required: true,
      picker: "alliance",
      options: [{ value: "a", label: "同盟" }, { value: "b", label: "轴心" }]
    }),
    field("allianceB", "阵营 B", "select", {
      required: true,
      picker: "alliance",
      options: [{ value: "a", label: "同盟" }, { value: "b", label: "轴心" }]
    }),
    selectField("relation", "关系", [
      { value: "war", label: "战争" },
      { value: "peace", label: "和平" },
      { value: "alliance", label: "同盟" }
    ])
  ], { allianceA: "a", allianceB: "b", relation: "war" }, Handshake),
  action("variableSet", "设置变量", "设置持久剧本变量", [
    field("key", "变量名", "text", { required: true, maxLength: 96 }),
    selectField("valueType", "类型", [{ value: "integer", label: "整数" }, { value: "boolean", label: "布尔" }, { value: "string", label: "文本" }]),
    field("value", "值", "text", { required: true, maxLength: 256 })
  ], { valueType: "integer", value: "0" }, Layers3),
  action("variableAdd", "变量增减", "对整数变量执行增减", [field("key", "变量名", "text", { required: true, maxLength: 96 }), field("value", "增量", "number", { required: true, step: 1 })], { value: "1" }, Layers3),
  action("variableToggle", "切换变量", "切换布尔变量", [field("key", "变量名", "text", { required: true, maxLength: 96 })], {}, Layers3),
  action("enableEvent", "启用事件", "启用目标事件", [field("eventId", "目标事件", "text", { required: true, picker: "event" })], {}, Power),
  action("resetEvent", "重置事件", "清除目标事件运行状态并重新装填", [field("eventId", "目标事件", "text", { required: true, picker: "event" })], {}, Power),
  action("queueEvent", "排队事件", "在指定延迟后强制排队目标事件", [field("eventId", "目标事件", "text", { required: true, picker: "event" }), numberField("delay", "延迟回合", 0, 999)], { delay: "0" }, Power),
  action("cancelPendingEvent", "取消等待事件", "取消目标事件的排队、延迟或待执行状态", [field("eventId", "目标事件", "text", { required: true, picker: "event" })], {}, Ban),
  action("armyProperty", "修改部队属性", "按选择器设置或增减部队原生属性", [
    selectField("targetMode", "目标范围", [{ value: "area", label: "指定地块" }, { value: "country", label: "指定国家" }, { value: "all", label: "全场" }]),
    field("area", "地块", "number", { min: 0, step: 1, picker: "area", visibleWhen: { field: "targetMode", equals: "area" } }),
    field("country", "国家", "text", { picker: "country", visibleWhen: { field: "targetMode", equals: "country" } }),
    selectField("selector", "目标部队", [{ value: "first", label: "第一支" }, { value: "all", label: "全部" }, { value: "armyType", label: "指定兵种" }, { value: "instanceId", label: "实例 ID" }]),
    field("army", "兵种", "text", { picker: "army", visibleWhen: { field: "selector", equals: "armyType" } }),
    field("instanceId", "实例 ID", "text", { maxLength: 64, visibleWhen: { field: "selector", equals: "instanceId" } }),
    selectField("property", "属性", [
      { value: "hpPercent", label: "生命百分比" }, { value: "level", label: "等级" },
      { value: "exp", label: "经验" }, { value: "morale", label: "士气" },
      { value: "cards", label: "卡片位掩码" }, { value: "movement", label: "行动力" },
      { value: "active", label: "激活状态" }, { value: "attackBonus", label: "事件攻击加成" },
      { value: "defenseBonus", label: "事件防御加成" }
    ]),
    selectField("operation", "运算", [{ value: "set", label: "设为" }, { value: "add", label: "增减" }]),
    field("value", "数值", "number", { required: true, step: 1 })
  ], { targetMode: "area", area: "0", selector: "first", property: "movement", operation: "add", value: "1" }, Bot),
  action("countryProperty", "修改国家属性", "设置或增减国家的可持久化原生属性", [
    selectField("countryMode", "国家目标", [
      { value: "explicit", label: "指定国家" }, { value: "current", label: "当前回合国家" },
      { value: "player", label: "玩家国家" }, { value: "areaOwner", label: "地块所有者" },
      { value: "alliance", label: "整个阵营" }
    ]),
    field("country", "国家", "text", { picker: "country", visibleWhen: { field: "countryMode", equals: "explicit" } }),
    field("countryArea", "地块", "number", { min: 0, step: 1, picker: "area", visibleWhen: { field: "countryMode", equals: "areaOwner" } }),
    field("countryAlliance", "阵营", "select", { required: true, picker: "alliance", options: [{ value: "a", label: "同盟" }, { value: "b", label: "轴心" }], visibleWhen: { field: "countryMode", equals: "alliance" } }),
    selectField("property", "属性", [
      { value: "money", label: "资金" }, { value: "industry", label: "工业" },
      { value: "tech", label: "科技" }, { value: "ai", label: "AI 状态" },
      { value: "commanderTurn", label: "指挥官冷却" }, { value: "commanderAlive", label: "指挥官存活" },
      { value: "medalLevel", label: "勋章等级" }, { value: "cardCooldown", label: "卡片冷却" },
      { value: "cardTimes", label: "卡片次数" }
    ]),
    numberField("index", "勋章或卡片编号", 0, 127),
    selectField("operation", "运算", [{ value: "set", label: "设为" }, { value: "add", label: "增减" }]),
    field("value", "数值", "number", { required: true, step: 1 })
  ], { countryMode: "explicit", property: "tech", index: "0", operation: "set", value: "1" }, Flag),
  action("areaProperty", "修改地区属性", "修改可随游戏存档保存的地区设施", [
    selectField("areaMode", "地区目标", [
      { value: "explicit", label: "指定地块" }, { value: "owned", label: "国家全部领土" },
      { value: "capital", label: "国家首都" }, { value: "adjacent", label: "相邻地块" },
      { value: "randomOwned", label: "随机国家领土" }, { value: "construction", label: "按建筑筛选" }
    ]),
    field("areas", "地块列表", "area-list", { required: true, picker: "areas", visibleWhen: { field: "areaMode", equals: "explicit" } }),
    field("country", "国家", "text", { picker: "country", visibleWhen: { field: "areaMode", in: ["owned", "capital", "randomOwned"] } }),
    field("originArea", "中心地块", "number", { min: 0, step: 1, picker: "area", visibleWhen: { field: "areaMode", equals: "adjacent" } }),
    field("construction", "建筑类型", "select", { required: true, options: [{ value: "city", label: "城市" }, { value: "industry", label: "工业" }, { value: "airport", label: "机场" }], visibleWhen: { field: "areaMode", equals: "construction" } }),
    numberField("selectionCount", "随机数量", 1, 999, { field: "areaMode", equals: "randomOwned" }),
    selectField("property", "属性", [{ value: "installation", label: "设施" }]),
    selectField("operation", "运算", [{ value: "set", label: "设为" }]),
    selectField("value", "设施", [
      { value: "0", label: "无" }, { value: "1", label: "要塞" },
      { value: "2", label: "壕沟" }, { value: "3", label: "防空" }, { value: "4", label: "雷达" }
    ])
  ], { areaMode: "explicit", areas: "0", property: "installation", operation: "set", value: "0", selectionCount: "1" }, MapPinned)
];

export const coreEventNodes: readonly EventNodeContribution[] = [
  ...materialize("condition", conditionBlueprints),
  ...materialize("action", actionBlueprints)
];

function materialize(
  kind: EventNodeKind,
  blueprints: readonly NodeBlueprint[]
): EventNodeContribution[] {
  return blueprints.map((blueprint, index) => {
    const namespace = eventNodeNamespace(kind, blueprint.type);
    return {
      apiVersion: EVENT_NODE_API_VERSION,
      kind,
      order: index * 10,
      ...blueprint,
      labelKey: `${namespace}.label`,
      descriptionKey: `${namespace}.description`,
      fields: [
        ...blueprint.fields,
        ...(kind === "condition" && blueprint.type !== "conditionGroup"
          ? [field("group", "所属条件组 ID", "text", { picker: "condition-group", placeholder: "留空表示根组", maxLength: 63 })]
          : [])
      ].map((source) => {
        const fieldNamespace = `${namespace}.field.${eventMessageSegment(source.name)}`;
        return {
          ...source,
          labelKey: `${fieldNamespace}.label`,
          options: source.options?.map((option) => ({
            ...option,
            labelKey: `${fieldNamespace}.option.${eventMessageSegment(option.value)}`
          }))
        };
      })
    };
  });
}

function condition(
  type: string,
  label: string,
  description: string,
  fields: readonly EventFieldDefinition[],
  defaults: Readonly<Record<string, string>> = {},
  icon: Component = Layers3,
  allowNegate = true
): NodeBlueprint {
  return { type, label, description, fields, defaults, icon, allowNegate };
}

function action(
  type: string,
  label: string,
  description: string,
  fields: readonly EventFieldDefinition[],
  defaults: Readonly<Record<string, string>> = {},
  icon: Component = Swords
): NodeBlueprint {
  return { type, label, description, fields, defaults, icon };
}

function field(
  name: string,
  label: string,
  kind: EventFieldDefinition["kind"],
  options: Omit<EventFieldDefinition, "name" | "label" | "kind"> = {}
): EventFieldDefinition {
  return { name, label, kind, ...options };
}

function numberField(
  name: string,
  label: string,
  min?: number,
  max?: number,
  visibleWhen?: EventFieldDefinition["visibleWhen"],
  maxByValue?: EventFieldDefinition["maxByValue"]
): EventFieldDefinition {
  return field(name, label, "number", {
    required: true,
    min,
    max,
    maxByValue,
    step: 1,
    visibleWhen
  });
}

function selectField(
  name: string,
  label: string,
  options: readonly EventFieldOption[]
): EventFieldDefinition {
  return field(name, label, "select", { required: true, options });
}

function toggle(name: string, label: string): EventFieldDefinition {
  return field(name, label, "boolean", { required: true, options: booleanOptions });
}

function areaList(label = "地块列表", allowAllAreas = false): EventFieldDefinition {
  return field("areas", label, "area-list", {
    required: true,
    picker: "areas",
    allowAllAreas
  });
}
