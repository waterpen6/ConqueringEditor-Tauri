import type { TranslationParams } from "../i18n";
import { useLocaleStore } from "../stores/locale";

export function useEventLocalization() {
  const locale = useLocaleStore();

  function t(
    key: string,
    params: TranslationParams = {},
    fallback?: string
  ): string {
    return locale.t(`events.${key}`, params, fallback);
  }

  function text(
    key: string | undefined,
    fallback: string,
    params: TranslationParams = {}
  ): string {
    return key ? locale.t(key, params, fallback) : fallback;
  }

  return { locale, t, text };
}
