import type { DeepReadonly, Ref } from "vue";
import type { EditorCommandRuntime } from "../commands/contracts";
import type { LocaleMessageBundleContribution } from "../i18n/contracts";

export const GLOBAL_SEARCH_PROVIDER_API_VERSION = 1 as const;

export interface GlobalSearchContext {
  readonly query: string;
  readonly normalizedQuery: string;
  readonly locale: string;
  readonly limit: number;
  readonly signal: AbortSignal;
}

export interface GlobalSearchActivationContext {
  readonly signal: AbortSignal;
  isCurrent(): boolean;
}

export interface GlobalSearchResult {
  readonly id: string;
  readonly title: string;
  readonly subtitle?: string;
  readonly moduleId: string;
  readonly keywords?: readonly string[];
  readonly score?: number;
  readonly activate: (
    runtime: EditorCommandRuntime,
    context: GlobalSearchActivationContext
  ) => void | Promise<void>;
}

export interface GlobalSearchProviderContribution {
  apiVersion: typeof GLOBAL_SEARCH_PROVIDER_API_VERSION;
  id: string;
  label: string;
  labelKey?: string;
  order: number;
  minimumQueryLength?: number;
  search(
    context: GlobalSearchContext
  ): ReadonlyArray<GlobalSearchResult> | Promise<ReadonlyArray<GlobalSearchResult>>;
  localeMessages?: readonly LocaleMessageBundleContribution[];
}

export interface GlobalSearchProviderRegistration {
  readonly id: string;
  dispose(): boolean;
}

export interface GlobalSearchProviderRegistryView {
  readonly revision: DeepReadonly<Ref<number>>;
  get(id: string): GlobalSearchProviderContribution | undefined;
  list(): readonly GlobalSearchProviderContribution[];
}
