import { FileAudio2, FileImage, ImagePlus, Images, PanelTop } from "@lucide/vue";
import {
  EVENT_ASSET_SLOT_API_VERSION,
  type EventAssetSlotContribution
} from "./contracts";

export const coreEventAssetSlots: readonly EventAssetSlotContribution[] = [
  {
    apiVersion: EVENT_ASSET_SLOT_API_VERSION,
    role: "notice-image",
    label: "战报图片",
    labelKey: "events.asset.notice-image.label",
    description: "事件通知内最多三张图片。",
    descriptionKey: "events.asset.notice-image.description",
    icon: ImagePlus,
    targetDirectory: "event_images",
    acceptedKinds: ["event-image"],
    extensions: ["png", "jpg", "jpeg", "webp"],
    order: 10
  },
  {
    apiVersion: EVENT_ASSET_SLOT_API_VERSION,
    role: "background",
    label: "弹窗背景",
    labelKey: "events.asset.background.label",
    description: "事件通知的背景媒体。",
    descriptionKey: "events.asset.background.description",
    icon: Images,
    targetDirectory: "event_media",
    acceptedKinds: ["media-image"],
    extensions: ["png", "jpg", "jpeg", "webp"],
    order: 20
  },
  {
    apiVersion: EVENT_ASSET_SLOT_API_VERSION,
    role: "popup-background",
    label: "弹窗布局背景",
    labelKey: "events.asset.popup-background.label",
    description: "弹窗布局覆盖使用的背景媒体。",
    descriptionKey: "events.asset.popup-background.description",
    icon: PanelTop,
    targetDirectory: "event_media",
    acceptedKinds: ["media-image"],
    extensions: ["png", "jpg", "jpeg", "webp"],
    order: 30
  },
  {
    apiVersion: EVENT_ASSET_SLOT_API_VERSION,
    role: "audio",
    label: "事件音频",
    labelKey: "events.asset.audio.label",
    description: "事件通知的音效或背景音乐。",
    descriptionKey: "events.asset.audio.description",
    icon: FileAudio2,
    targetDirectory: "event_media",
    acceptedKinds: ["media-audio"],
    extensions: ["mp3", "ogg", "wav"],
    order: 40
  },
  {
    apiVersion: EVENT_ASSET_SLOT_API_VERSION,
    role: "popup-image",
    label: "弹窗界面图片",
    labelKey: "events.asset.popup-image.label",
    description: "弹窗设计器的整板背景、元素背景和确认按钮图片。",
    descriptionKey: "events.asset.popup-image.description",
    icon: FileImage,
    targetDirectory: "event_popup",
    acceptedKinds: ["popup-image"],
    extensions: ["png", "jpg", "jpeg", "webp"],
    order: 50
  }
];
