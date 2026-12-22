import type { Component, DeepReadonly, Ref } from "vue";
import type { LocaleMessageBundleContribution } from "../i18n/contracts";

export const EVENT_NODE_API_VERSION = 1 as const;

export type EventNodeKind = "condition" | "action";
export type EventFieldKind = "text" | "number" | "select" | "boolean" | "bitmask" | "area-list";

export interface EventFieldOption {
  value: string;
  label: string;
  labelKey?: string;
}

export interface EventFieldVisibility {
  field: string;
  equals?: string;
  notEquals?: string;
  in?: readonly string[];
}

export interface EventFieldMaximumByValue {
  field: string;
  values: Readonly<Record<string, number>>;
}

export interface EventFieldDefinition {
  name: string;
  label: string;
  labelKey?: string;
  kind: EventFieldKind;
  required?: boolean;
  min?: number;
  max?: number;
  maxLength?: number;
  maxByValue?: EventFieldMaximumByValue;
  step?: number;
  placeholder?: string;
  placeholderKey?: string;
  options?: readonly EventFieldOption[];
  visibleWhen?: EventFieldVisibility;
  picker?: "country" | "alliance" | "army" | "event" | "event-choice" | "condition-group" | "area" | "areas";
  allowAllAreas?: boolean;
  allowNeutralAlliance?: boolean;
  allowKeepAlliance?: boolean;
}

export interface EventNodeContribution {
  apiVersion: typeof EVENT_NODE_API_VERSION;
  kind: EventNodeKind;
  type: string;
  label: string;
  labelKey?: string;
  description: string;
  descriptionKey?: string;
  order: number;
  icon?: Component;
  fields: readonly EventFieldDefinition[];
  defaults?: Readonly<Record<string, string>>;
  allowNegate?: boolean;
  editor?: Component;
  localeMessages?: readonly LocaleMessageBundleContribution[];
}

export interface EventNodeRegistration {
  readonly kind: EventNodeKind;
  readonly type: string;
  dispose(): boolean;
}

export interface EventNodeRegistryView {
  readonly revision: DeepReadonly<Ref<number>>;
  get(kind: EventNodeKind, type: string): EventNodeContribution | undefined;
  list(kind: EventNodeKind): readonly EventNodeContribution[];
}
