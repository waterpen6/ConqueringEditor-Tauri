export const LOCALE_PACK_API_VERSION = 1 as const;
export const LOCALE_MESSAGE_BUNDLE_API_VERSION = 1 as const;

export type LocaleCode = string;
export type TranslationValue = string | number;
export type TranslationParams = Readonly<Record<string, TranslationValue>>;

export interface LocalizableMessage {
  message: string;
  messageKey?: string;
  messageParams?: TranslationParams;
}

export interface LocalePack {
  apiVersion: typeof LOCALE_PACK_API_VERSION;
  locale: LocaleCode;
  label: string;
  direction?: "ltr" | "rtl";
  messages: Readonly<Record<string, string>>;
}

export interface LocaleRegistration {
  readonly locale: LocaleCode;
  dispose(): boolean;
}

export interface LocaleMessageBundleContribution {
  apiVersion: typeof LOCALE_MESSAGE_BUNDLE_API_VERSION;
  id: string;
  locale: LocaleCode;
  namespace: string;
  messages: Readonly<Record<string, string>>;
}

export interface LocaleMessageBundleRegistration {
  readonly id: string;
  readonly locale: LocaleCode;
  readonly ownerId: string;
  dispose(): boolean;
}
