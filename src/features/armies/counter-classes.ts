export interface ArmyCounterClassPresentation {
  value: string;
  label: string;
  description: string;
}

export interface ArmyCounterSelectionPresentation {
  title: string;
  description: string;
}

const BUILTIN_PRESENTATIONS: Readonly<Record<string, Omit<ArmyCounterClassPresentation, "value">>> = {
  direct: {
    label: "普通直接攻击",
    description: "可以反击普通直接攻击，通常包括步兵、装甲等常规单位的攻击。"
  },
  artillery: {
    label: "火炮攻击",
    description: "可以反击使用火炮攻击类别的单位。"
  },
  rocket: {
    label: "火箭攻击",
    description: "可以反击使用火箭攻击类别的单位。"
  },
  air: {
    label: "空中攻击",
    description: "可以反击使用空中攻击类别的单位。"
  }
};

export const CORE_ARMY_COUNTER_CLASSES = ["direct", "artillery", "rocket", "air"] as const;

export function armyCounterClassPresentation(value: string): ArmyCounterClassPresentation {
  const normalized = value.trim();
  const builtin = BUILTIN_PRESENTATIONS[normalized];
  if (builtin) return { value: normalized, ...builtin };
  return {
    value: normalized,
    label: /[\u3400-\u9fff]/u.test(normalized) ? normalized : `特殊攻击类别 ${normalized}`,
    description: `可以反击工程中攻击类别为“${normalized}”的单位。`
  };
}

export function armyCounterSelectionPresentation(value: string, defaultValue?: string): ArmyCounterSelectionPresentation {
  const values = value.split(",").map((entry) => entry.trim()).filter(Boolean);
  if (values.includes("none")) {
    return {
      title: "当前状态：无法反击",
      description: "受到任何类别的攻击后都不会自动还击。"
    };
  }
  if (values.length === 0) {
    const defaults = defaultValue?.split(',').filter(Boolean).map(entry => armyCounterClassPresentation(entry).label);
    return {
      title: defaults?.length ? `默认可反击：${defaults.join('、')}` : "当前状态：使用游戏默认规则",
      description: "默认规则按兵种及攻击类别决定，不代表可以反击所有攻击；可在此手动指定。"
    };
  }
  const labels = values.map((entry) => armyCounterClassPresentation(entry).label);
  return {
    title: `当前可反击：${labels.join("、")}`,
    description: `受到以上 ${labels.length} 类攻击时会自动还击。`
  };
}
