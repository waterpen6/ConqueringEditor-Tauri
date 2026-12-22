import type { DeepReadonly, Ref } from "vue";
import type { LocaleMessageBundleContribution } from "../i18n";

export const ARMY_FIELD_API_VERSION = 1 as const;

export type ArmyCoreField =
  | "armyType"
  | "strength"
  | "movement"
  | "minAttack"
  | "maxAttack";

export type ArmyFieldBinding =
  | { readonly kind: "core"; readonly field: ArmyCoreField }
  | {
      readonly kind: "attribute";
      readonly name: string;
      readonly mirrors?: readonly string[];
    };

export type ArmyFieldGroup =
  | "identity"
  | "combat"
  | "production"
  | "behavior"
  | "range"
  | "modifiers"
  | "traits";

export type ArmyFieldEditorKind = "text" | "number" | "select";

export interface ArmyFieldOption {
  readonly value: string;
  readonly label: string;
  readonly labelKey?: string;
}

export interface ArmyFieldContribution {
  readonly apiVersion: typeof ARMY_FIELD_API_VERSION;
  readonly id: string;
  readonly binding: ArmyFieldBinding;
  readonly label: string;
  readonly labelKey?: string;
  readonly description: string;
  readonly descriptionKey?: string;
  readonly group: ArmyFieldGroup;
  readonly order: number;
  readonly editor: ArmyFieldEditorKind;
  readonly readOnly?: boolean;
  readonly required?: boolean;
  readonly integer?: boolean;
  readonly min?: number;
  readonly max?: number;
  readonly step?: number;
  readonly options?: readonly ArmyFieldOption[];
  readonly searchable?: boolean;
  readonly sortable?: boolean;
  readonly localeMessages?: readonly LocaleMessageBundleContribution[];
}

export interface ArmyFieldRegistration {
  readonly id: string;
  dispose(): boolean;
}

export interface ArmyFieldRegistryView {
  readonly revision: DeepReadonly<Ref<number>>;
  get(id: string): ArmyFieldContribution | undefined;
  list(): readonly ArmyFieldContribution[];
  listGroup(group: ArmyFieldGroup): readonly ArmyFieldContribution[];
}
