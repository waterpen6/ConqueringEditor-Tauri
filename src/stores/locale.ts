import { computed, ref, watch } from "vue";
import { defineStore } from "pinia";
import {
  localeRegistry,
  type LocalizableMessage,
  type LocaleCode,
  type TranslationParams
} from "../i18n";

const LOCALE_STORAGE_KEY = "conquering-editor.locale";
const OPERATION_UUID_SUFFIX = /-[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;

interface OperationLabel {
  key: string;
  fallback: string;
}

export const useLocaleStore = defineStore("locale", () => {
  const locale = ref<LocaleCode>(readLocale());
  const registryRevision = computed(() => localeRegistry.revision.value);
  const availableLocales = computed(() => {
    void registryRevision.value;
    return localeRegistry.list();
  });

  watch(registryRevision, () => {
    if (!localeRegistry.has(locale.value)) locale.value = localeRegistry.fallbackLocale;
    applyLocale();
  });

  function initializeLocale(): void {
    if (!localeRegistry.has(locale.value)) locale.value = localeRegistry.fallbackLocale;
    applyLocale();
  }

  function setLocale(next: LocaleCode): boolean {
    const pack = localeRegistry.get(next);
    if (!pack) return false;
    locale.value = pack.locale;
    writeLocale(pack.locale);
    applyLocale();
    return true;
  }

  function t(key: string, params: TranslationParams = {}, fallback?: string): string {
    void registryRevision.value;
    return localeRegistry.translate(locale.value, key, params, fallback);
  }

  function localizeMessage(source: LocalizableMessage): string {
    return source.messageKey
      ? t(source.messageKey, readableMessageParams(source.messageParams), source.message)
      : source.message;
  }

  function readableMessageParams(params: TranslationParams | undefined): TranslationParams {
    const operationId = params?.operationId;
    if (typeof operationId !== "string") return params ?? {};
    const label = operationLabel(operationId);
    return {
      ...params,
      operationId: t(label.key, {}, label.fallback)
    };
  }

  function operationLabel(operationId: string): OperationLabel {
    const prefix = operationId.replace(OPERATION_UUID_SUFFIX, "").toLocaleLowerCase("en-US");
    if (prefix === "handoff-import") {
      return { key: "operation.label.map-handoff", fallback: "导入外部地图文件" };
    }
    if (prefix === "open" || prefix.includes("open_project")) {
      return { key: "operation.label.open-project", fallback: "打开工程" };
    }
    if (prefix.includes("restore") || prefix.includes("recover")) {
      return { key: "operation.label.restore", fallback: "恢复编辑数据" };
    }
    if (prefix.includes("import")) {
      return { key: "operation.label.import", fallback: "导入地图、剧本或事件资源" };
    }
    if (prefix.includes("deploy")) {
      return { key: "operation.label.deploy", fallback: "部署工程资源" };
    }
    if (prefix.includes("export")) {
      return { key: "operation.label.export", fallback: "导出工程资源" };
    }
    if (prefix.includes("build")) {
      return { key: "operation.label.build", fallback: "构建应用" };
    }
    if (prefix === "execute_command" || prefix.includes("replace") || prefix.includes("update")) {
      return { key: "operation.label.edit", fallback: "修改工程内容" };
    }
    if (prefix.includes("scan") || prefix.includes("validate") || prefix.includes("query")) {
      return { key: "operation.label.inspect", fallback: "检查工程数据" };
    }
    return { key: "operation.label.project-task", fallback: "处理工程内容" };
  }

  function applyLocale(): void {
    if (typeof document === "undefined") return;
    const pack = localeRegistry.get(locale.value) ?? localeRegistry.get(localeRegistry.fallbackLocale);
    document.documentElement.lang = pack?.locale ?? localeRegistry.fallbackLocale;
    document.documentElement.dir = pack?.direction ?? "ltr";
    document.title = t("app.window.title");
    const skipLink = document.getElementById("skip-link");
    if (skipLink) skipLink.textContent = t("app.skip-link");
  }

  return {
    availableLocales,
    initializeLocale,
    localizeMessage,
    locale,
    registryRevision,
    setLocale,
    t
  };
});

function readLocale(): LocaleCode {
  if (typeof localStorage === "undefined") return localeRegistry.fallbackLocale;
  try {
    const stored = localStorage.getItem(LOCALE_STORAGE_KEY);
    return stored && localeRegistry.has(stored) ? stored : localeRegistry.fallbackLocale;
  } catch {
    return localeRegistry.fallbackLocale;
  }
}

function writeLocale(locale: LocaleCode): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(LOCALE_STORAGE_KEY, locale);
  } catch {
    
  }
}
