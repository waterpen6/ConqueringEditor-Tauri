import {
  EVENT_POPUP_REGION_API_VERSION,
  type EventPopupRegionContribution
} from "./contracts";

export const coreEventPopupRegions: readonly EventPopupRegionContribution[] = [
  {
    apiVersion: EVENT_POPUP_REGION_API_VERSION,
    region: "image",
    label: "战报图",
    labelKey: "events.popup.region.image.label",
    description: "带图模式中的事件主图区域。",
    descriptionKey: "events.popup.region.image.description",
    kind: "media",
    supportsFontSize: false,
    activeModes: ["withImage"],
    previewText: "战报图像",
    previewTextKey: "events.popup.region.image.preview",
    order: 10
  },
  {
    apiVersion: EVENT_POPUP_REGION_API_VERSION,
    region: "title",
    label: "标题",
    labelKey: "events.popup.region.title.label",
    description: "事件弹窗的主标题区域。",
    descriptionKey: "events.popup.region.title.description",
    kind: "text",
    supportsFontSize: true,
    activeModes: ["withImage", "withoutImage"],
    previewText: "战区态势通报",
    previewTextKey: "events.popup.region.title.preview",
    order: 20
  },
  {
    apiVersion: EVENT_POPUP_REGION_API_VERSION,
    region: "body",
    label: "正文",
    labelKey: "events.popup.region.body.label",
    description: "战报正文和叙事内容区域。",
    descriptionKey: "events.popup.region.body.description",
    kind: "text",
    supportsFontSize: true,
    activeModes: ["withImage", "withoutImage"],
    previewText: "前线部队已完成集结，等待下一步命令。",
    previewTextKey: "events.popup.region.body.preview",
    order: 30
  },
  {
    apiVersion: EVENT_POPUP_REGION_API_VERSION,
    region: "effect",
    label: "效果",
    labelKey: "events.popup.region.effect.label",
    description: "资源、外交或战场效果摘要区域。",
    descriptionKey: "events.popup.region.effect.description",
    kind: "text",
    supportsFontSize: true,
    activeModes: ["withImage", "withoutImage"],
    previewText: "士气 +10 · 工业 +5",
    previewTextKey: "events.popup.region.effect.preview",
    order: 40
  },
  {
    apiVersion: EVENT_POPUP_REGION_API_VERSION,
    region: "choices",
    label: "选项",
    labelKey: "events.popup.region.choices.label",
    description: "事件分支选项的排列区域。",
    descriptionKey: "events.popup.region.choices.description",
    kind: "choices",
    supportsFontSize: false,
    activeModes: ["withImage", "withoutImage"],
    previewText: "执行作战方案",
    previewTextKey: "events.popup.region.choices.preview",
    order: 50
  },
  {
    apiVersion: EVENT_POPUP_REGION_API_VERSION,
    region: "confirm",
    label: "确认",
    labelKey: "events.popup.region.confirm.label",
    description: "关闭或确认弹窗的按钮区域。",
    descriptionKey: "events.popup.region.confirm.description",
    kind: "control",
    supportsFontSize: false,
    activeModes: ["withImage", "withoutImage"],
    previewText: "确认",
    previewTextKey: "events.popup.region.confirm.preview",
    order: 60
  }
];
