import type { DeepReadonly, Ref } from "vue";
import type { LocaleMessageBundleContribution } from "../i18n";

export const CARD_FIELD_API_VERSION = 1 as const;

export type CardCoreField =
  | "id"
  | "name"
  | "title"
  | "cardType"
  | "price"
  | "industry"
  | "round"
  | "tech"
  | "relatedArmyId"
  | "maxTimes"
  | "intro"
  | "image"
  | "baseImage"
  | "introImage";

export type CardFieldBinding =
  | { readonly kind: "core"; readonly field: CardCoreField }
  | { readonly kind: "attribute"; readonly name: string };

export type CardFieldGroup = "identity" | "availability" | "cost" | "content" | "assets";
export type CardFieldEditorKind = "text" | "number" | "select" | "textarea";

export interface CardFieldOption {
  readonly value: string;
  readonly label: string;
  readonly labelKey?: string;
}

export interface CardFieldContribution {
  readonly apiVersion: typeof CARD_FIELD_API_VERSION;
  readonly id: string;
  readonly binding: CardFieldBinding;
  readonly label: string;
  readonly labelKey?: string;
  readonly description: string;
  readonly descriptionKey?: string;
  readonly group: CardFieldGroup;
  readonly order: number;
  readonly editor: CardFieldEditorKind;
  readonly required?: boolean;
  readonly integer?: boolean;
  readonly min?: number;
  readonly max?: number;
  readonly step?: number;
  readonly options?: readonly CardFieldOption[];
  readonly searchable?: boolean;
  readonly sortable?: boolean;
  readonly localeMessages?: readonly LocaleMessageBundleContribution[];
}

export interface CardFieldRegistration {
  readonly id: string;
  dispose(): boolean;
}

export interface CardFieldRegistryView {
  readonly revision: DeepReadonly<Ref<number>>;
  get(id: string): CardFieldContribution | undefined;
  list(): readonly CardFieldContribution[];
  listGroup(group: CardFieldGroup): readonly CardFieldContribution[];
}
