import {
  LOCALE_MESSAGE_BUNDLE_API_VERSION,
  type LocaleMessageBundleContribution
} from "../i18n";
import {
  CARD_FIELD_API_VERSION,
  type CardCoreField,
  type CardFieldContribution,
  type CardFieldEditorKind,
  type CardFieldGroup,
  type CardFieldOption
} from "./contracts";

interface FieldDefinition {
  id: string;
  field: CardCoreField;
  group: CardFieldGroup;
  order: number;
  editor: CardFieldEditorKind;
  zhLabel: string;
  enLabel: string;
  zhDescription: string;
  enDescription: string;
  required?: boolean;
  integer?: boolean;
  min?: number;
  max?: number;
  step?: number;
  searchable?: boolean;
  sortable?: boolean;
  options?: readonly (CardFieldOption & { enLabel: string })[];
}

const typeOptions = [
  ["army", "陆军", "Army"],
  ["navy", "海军", "Navy"],
  ["airforce", "空军", "Air force"],
  ["development", "发展", "Development"],
  ["strategy", "战略", "Strategy"]
] as const;

const definitions: readonly FieldDefinition[] = [
  field("id", "id", "identity", 10, "number", "卡片序号", "Card number", "用于区分同一国家下的卡片，范围为 0 到 127", "Distinguishes cards for the same country, from 0 to 127", { required: true, integer: true, min: 0, max: 127, step: 1, searchable: true, sortable: true }),
  field("name", "name", "identity", 20, "text", "卡片名称", "Card name", "用于关联游戏内中文名称；列表会优先显示对应中文", "Links to the in-game name; lists prefer localized text", { required: true, searchable: true, sortable: true }),
  field("related-army-id", "relatedArmyId", "identity", 30, "text", "关联兵种", "Related unit", "选择这张卡片对应的兵种；留空时使用卡片自身编号", "Choose the unit linked to this card; blank uses the card's own number", { searchable: true, sortable: true }),
  field("title", "title", "content", 110, "text", "游戏内标题", "In-game title", "留空时自动使用卡片名称对应的中文", "Uses the localized card name when left blank", { searchable: true }),
  field("type", "cardType", "availability", 210, "select", "卡片类型", "Card type", "决定卡片在游戏中的分类", "Controls the card category in game", { required: true, options: typeOptions.map(([value, label, enLabel]) => ({ value, label, enLabel })) }),
  field("round", "round", "availability", 220, "number", "解锁回合", "Unlock round", "允许出现的最早回合", "Earliest round when the card is available", { required: true, integer: true, min: 0, max: 9999, step: 1, sortable: true }),
  field("tech", "tech", "availability", 230, "number", "科技等级", "Technology level", "卡片要求的科技等级", "Technology level required by the card", { required: true, integer: true, min: 1, max: 5, step: 1, sortable: true }),
  field("max-times", "maxTimes", "availability", 240, "number", "最大使用次数", "Maximum uses", "填 0 表示不限次数", "Zero means unlimited uses", { required: true, integer: true, min: 0, max: 9999, step: 1 }),
  field("price", "price", "cost", 310, "number", "金钱消耗", "Money cost", "使用卡片消耗的金钱；兼容旧配置的负数，游戏按 0 计算", "Money spent when using the card; legacy negative values count as zero", { required: true, integer: true, min: -2147483648, max: 999999, step: 1, sortable: true }),
  field("industry", "industry", "cost", 320, "number", "工业消耗", "Industry cost", "使用卡片所需的工业资源；负数按 0 计算", "Industry required to use the card; negative values count as zero", { required: true, integer: true, min: -2147483648, max: 999999, step: 1, sortable: true }),
  field("intro", "intro", "content", 410, "textarea", "卡片说明", "Description", "游戏中展示的卡片说明", "Description shown in game", { searchable: true }),
  field("image", "image", "assets", 510, "text", "卡面图片", "Card image", "游戏卡片列表与详情优先使用的图片", "Preferred artwork used by the card list and details", { searchable: true }),
  field("base-image", "baseImage", "assets", 520, "text", "底图", "Base image", "卡片合成使用的底图；没有单独卡面时游戏会使用它", "Base artwork used for composition and when no separate card artwork is set", { searchable: true }),
  field("intro-image", "introImage", "assets", 530, "text", "说明图片", "Intro image", "卡片说明区域使用的图片", "Artwork used by the description area", { searchable: true })
];

export const coreCardFields: readonly CardFieldContribution[] = definitions.map(toContribution);

function field(
  id: string,
  coreField: CardCoreField,
  group: CardFieldGroup,
  order: number,
  editor: CardFieldEditorKind,
  zhLabel: string,
  enLabel: string,
  zhDescription: string,
  enDescription: string,
  options: Partial<FieldDefinition> = {}
): FieldDefinition {
  return { id, field: coreField, group, order, editor, zhLabel, enLabel, zhDescription, enDescription, ...options };
}

function toContribution(definition: FieldDefinition): CardFieldContribution {
  const namespace = `cards.field.${definition.id}`;
  const options = definition.options?.map((option) => ({
    value: option.value,
    label: option.label,
    labelKey: `${namespace}.option.${option.value}`
  }));
  return {
    apiVersion: CARD_FIELD_API_VERSION,
    id: definition.id,
    binding: { kind: "core", field: definition.field },
    label: definition.zhLabel,
    labelKey: `${namespace}.label`,
    description: definition.zhDescription,
    descriptionKey: `${namespace}.description`,
    group: definition.group,
    order: definition.order,
    editor: definition.editor,
    required: definition.required,
    integer: definition.integer,
    min: definition.min,
    max: definition.max,
    step: definition.step,
    options,
    searchable: definition.searchable,
    sortable: definition.sortable,
    localeMessages: localeMessages(definition, options)
  };
}

function localeMessages(
  definition: FieldDefinition,
  options: readonly CardFieldOption[] | undefined
): readonly LocaleMessageBundleContribution[] {
  const namespace = `cards.field.${definition.id}`;
  const zh: Record<string, string> = {
    [`${namespace}.label`]: definition.zhLabel,
    [`${namespace}.description`]: definition.zhDescription
  };
  const en: Record<string, string> = {
    [`${namespace}.label`]: definition.enLabel,
    [`${namespace}.description`]: definition.enDescription
  };
  options?.forEach((option, index) => {
    if (!option.labelKey) return;
    zh[option.labelKey] = definition.options?.[index]?.label ?? option.label;
    en[option.labelKey] = definition.options?.[index]?.enLabel ?? option.label;
  });
  return [
    { apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION, id: `cards-field-${definition.id}`, locale: "zh-CN", namespace, messages: zh },
    { apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION, id: `cards-field-${definition.id}`, locale: "en-US", namespace, messages: en }
  ];
}
