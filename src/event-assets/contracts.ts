import type { Component, DeepReadonly, Ref } from "vue";
import type { LocaleMessageBundleContribution } from "../i18n/contracts";
import type { EventAssetKind } from "../types/contracts";

export const EVENT_ASSET_SLOT_API_VERSION = 1 as const;

export type EventAssetRole =
  | "notice-image"
  | "background"
  | "popup-background"
  | "audio"
  | "popup-image";

export interface EventAssetSlotContribution {
  apiVersion: typeof EVENT_ASSET_SLOT_API_VERSION;
  role: EventAssetRole;
  label: string;
  labelKey?: string;
  description: string;
  descriptionKey?: string;
  icon?: Component;
  targetDirectory: "event_images" | "event_media" | "event_popup";
  acceptedKinds: readonly EventAssetKind[];
  extensions: readonly string[];
  order: number;
  localeMessages?: readonly LocaleMessageBundleContribution[];
}

export interface EventAssetSlotRegistration {
  readonly role: EventAssetRole;
  dispose(): boolean;
}

export interface EventAssetSlotRegistryView {
  readonly revision: DeepReadonly<Ref<number>>;
  get(role: EventAssetRole): EventAssetSlotContribution | undefined;
  list(): readonly EventAssetSlotContribution[];
}

export interface EventAssetAttachRequest {
  role: EventAssetRole;
  imageIndex: number | null;
  attach: boolean;
}
