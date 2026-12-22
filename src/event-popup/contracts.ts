import type { DeepReadonly, Ref } from "vue";
import type { LocaleMessageBundleContribution } from "../i18n/contracts";

export const EVENT_POPUP_REGION_API_VERSION = 1 as const;

export type EventPopupModeKey = "withImage" | "withoutImage";
export type EventPopupRegionKey =
  | "image"
  | "title"
  | "body"
  | "effect"
  | "choices"
  | "confirm";
export type EventPopupRegionKind = "media" | "text" | "choices" | "control";
export type EventPopupResizeHandle = "n" | "ne" | "e" | "se" | "s" | "sw" | "w" | "nw";

export interface EventPopupRegionContribution {
  apiVersion: typeof EVENT_POPUP_REGION_API_VERSION;
  region: EventPopupRegionKey;
  label: string;
  labelKey?: string;
  description: string;
  descriptionKey?: string;
  kind: EventPopupRegionKind;
  supportsFontSize: boolean;
  activeModes: readonly EventPopupModeKey[];
  previewText: string;
  previewTextKey?: string;
  order: number;
  localeMessages?: readonly LocaleMessageBundleContribution[];
}

export interface EventPopupRegionRegistration {
  readonly region: EventPopupRegionKey;
  dispose(): boolean;
}

export interface EventPopupRegionRegistryView {
  readonly revision: DeepReadonly<Ref<number>>;
  get(region: EventPopupRegionKey): EventPopupRegionContribution | undefined;
  list(): readonly EventPopupRegionContribution[];
}
