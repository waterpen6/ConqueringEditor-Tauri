import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import {
  LOCALE_MESSAGE_BUNDLE_API_VERSION,
  LOCALE_PACK_API_VERSION,
  type LocaleCode,
  type LocaleMessageBundleContribution,
  type LocaleMessageBundleRegistration,
  type LocalePack,
  type LocaleRegistration,
  type TranslationParams
} from "./contracts";

interface LocaleEntry {
  pack: LocalePack;
  token: symbol;
}

interface MessageBundleEntry {
  contribution: LocaleMessageBundleContribution;
  ownerId: string;
  token: symbol;
}

const MESSAGE_KEY_PATTERN = /^[a-z][a-z0-9-]*(?:\.[a-z][a-z0-9-]*)+$/;
const BUNDLE_ID_PATTERN = /^[a-z][a-z0-9-]*(?:\.[a-z][a-z0-9-]*)*$/;
const NAMESPACE_PATTERN = /^[a-z][a-z0-9-]*(?:\.[a-z][a-z0-9-]*)*$/;
const OWNER_ID_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;

export class LocaleRegistry {
  readonly revision: DeepReadonly<Ref<number>>;
  readonly fallbackLocale: LocaleCode;

  private readonly entries = new Map<LocaleCode, LocaleEntry>();
  private readonly messageBundles = new Map<string, MessageBundleEntry>();
  private readonly revisionState = shallowRef(0);

  constructor(initialPacks: readonly LocalePack[] = [], fallbackLocale = "zh-CN") {
    this.fallbackLocale = canonicalizeLocale(fallbackLocale);
    this.revision = readonly(this.revisionState);
    initialPacks.forEach((pack) => this.register(pack));
  }

  register(pack: LocalePack): LocaleRegistration {
    return this.write(pack, false);
  }

  replace(pack: LocalePack): LocaleRegistration {
    return this.write(pack, true);
  }

  unregister(locale: LocaleCode): boolean {
    const canonical = canonicalizeLocale(locale);
    if (canonical === this.fallbackLocale) return false;
    if (!this.entries.delete(canonical)) return false;
    this.bumpRevision();
    return true;
  }

  registerMessageBundle(
    contribution: LocaleMessageBundleContribution,
    ownerId = "extension"
  ): LocaleMessageBundleRegistration {
    return this.writeMessageBundle(contribution, ownerId, false);
  }

  replaceMessageBundle(
    contribution: LocaleMessageBundleContribution,
    ownerId = "extension"
  ): LocaleMessageBundleRegistration {
    return this.writeMessageBundle(contribution, ownerId, true);
  }

  unregisterMessageBundle(ownerId: string, locale: LocaleCode, id: string): boolean {
    assertOwnerId(ownerId);
    const key = bundleEntryKey(ownerId, canonicalizeLocale(locale), id.trim());
    if (!this.messageBundles.delete(key)) return false;
    this.bumpRevision();
    return true;
  }

  validateOwner(
    ownerId: string,
    contributions: readonly LocaleMessageBundleContribution[]
  ): void {
    this.prepareOwner(ownerId, contributions);
  }

  replaceOwner(
    ownerId: string,
    contributions: readonly LocaleMessageBundleContribution[]
  ): void {
    const prepared = this.prepareOwner(ownerId, contributions);
    const ownedKeys = [...this.messageBundles]
      .filter(([, entry]) => entry.ownerId === ownerId)
      .map(([key]) => key);
    if (ownedKeys.length === 0 && prepared.length === 0) return;

    ownedKeys.forEach((key) => this.messageBundles.delete(key));
    prepared.forEach((contribution) => {
      this.messageBundles.set(bundleEntryKey(ownerId, contribution.locale, contribution.id), {
        contribution,
        ownerId,
        token: Symbol(`${contribution.locale}:${contribution.id}`)
      });
    });
    this.bumpRevision();
  }

  unregisterOwner(ownerId: string): boolean {
    assertOwnerId(ownerId);
    let changed = false;
    for (const [key, entry] of this.messageBundles) {
      if (entry.ownerId !== ownerId) continue;
      this.messageBundles.delete(key);
      changed = true;
    }
    if (changed) this.bumpRevision();
    return changed;
  }

  has(locale: LocaleCode): boolean {
    return this.entries.has(canonicalizeLocale(locale));
  }

  get(locale: LocaleCode): LocalePack | undefined {
    const canonical = canonicalizeLocale(locale);
    const pack = this.entries.get(canonical)?.pack;
    if (!pack) return undefined;
    const messages = { ...pack.messages };
    for (const entry of this.messageBundles.values()) {
      if (entry.contribution.locale !== canonical) continue;
      Object.assign(messages, entry.contribution.messages);
    }
    return Object.freeze({ ...pack, messages: Object.freeze(messages) });
  }

  list(): readonly LocalePack[] {
    return [...this.entries.values()]
      .map((entry) => this.get(entry.pack.locale) ?? entry.pack)
      .sort((left, right) => left.label.localeCompare(right.label));
  }

  listMessageBundles(): readonly (LocaleMessageBundleContribution & { ownerId: string })[] {
    return [...this.messageBundles.values()]
      .map((entry) => Object.freeze({ ...entry.contribution, ownerId: entry.ownerId }))
      .sort(
        (left, right) =>
          left.locale.localeCompare(right.locale) ||
          left.ownerId.localeCompare(right.ownerId) ||
          left.id.localeCompare(right.id)
      );
  }

  translate(
    locale: LocaleCode,
    key: string,
    params: TranslationParams = {},
    fallback?: string
  ): string {
    const canonical = canonicalizeLocale(locale);
    let message =
      this.resolveMessage(canonical, key) ??
      this.resolveMessage(this.fallbackLocale, key) ??
      fallback ??
      key;
    if (fallback !== undefined && [...message.matchAll(/\{([a-zA-Z][a-zA-Z0-9]*)\}/g)]
      .some((match) => !Object.prototype.hasOwnProperty.call(params, match[1]!))) {
      message = fallback;
    }
    return formatMessage(message, params);
  }

  private write(source: LocalePack, replace: boolean): LocaleRegistration {
    const canonical = canonicalizeLocale(source.locale);
    const pack = freezePack(source, canonical);
    this.assertPack(pack);
    this.assertPackMessageOwnership(pack);
    if (!replace && this.entries.has(canonical)) {
      throw new Error(`语言包 ${canonical} 已注册；热替换必须显式调用 replace。`);
    }

    const token = Symbol(canonical);
    this.entries.set(canonical, { pack, token });
    this.bumpRevision();
    return {
      locale: canonical,
      dispose: () => {
        if (canonical === this.fallbackLocale) return false;
        const current = this.entries.get(canonical);
        if (!current || current.token !== token) return false;
        this.entries.delete(canonical);
        this.bumpRevision();
        return true;
      }
    };
  }

  private writeMessageBundle(
    source: LocaleMessageBundleContribution,
    ownerId: string,
    replace: boolean
  ): LocaleMessageBundleRegistration {
    assertOwnerId(ownerId);
    const contribution = freezeMessageBundle(source);
    this.assertMessageBundle(contribution);
    const entryKey = bundleEntryKey(ownerId, contribution.locale, contribution.id);
    const existing = this.messageBundles.get(entryKey);
    if (!replace && existing) {
      throw new Error(
        `语言消息包 ${contribution.locale}/${contribution.id} 已由 ${ownerId} 注册；热替换必须显式调用 replaceMessageBundle。`
      );
    }
    this.assertMessageKeysAvailable(contribution, ownerId, replace ? entryKey : undefined);

    const token = Symbol(`${contribution.locale}:${contribution.id}`);
    this.messageBundles.set(entryKey, { contribution, ownerId, token });
    this.bumpRevision();
    return {
      id: contribution.id,
      locale: contribution.locale,
      ownerId,
      dispose: () => {
        const current = this.messageBundles.get(entryKey);
        if (!current || current.token !== token) return false;
        this.messageBundles.delete(entryKey);
        this.bumpRevision();
        return true;
      }
    };
  }

  private prepareOwner(
    ownerId: string,
    sources: readonly LocaleMessageBundleContribution[]
  ): readonly LocaleMessageBundleContribution[] {
    assertOwnerId(ownerId);
    const prepared = sources.map(freezeMessageBundle);
    const identities = new Set<string>();
    const keysByLocale = new Map<LocaleCode, Set<string>>();

    for (const contribution of prepared) {
      this.assertMessageBundle(contribution);
      const identity = `${contribution.locale}\u0000${contribution.id}`;
      if (identities.has(identity)) {
        throw new Error(
          `语言消息 owner ${ownerId} 重复声明 ${contribution.locale}/${contribution.id}。`
        );
      }
      identities.add(identity);

      const keys = keysByLocale.get(contribution.locale) ?? new Set<string>();
      for (const key of Object.keys(contribution.messages)) {
        if (keys.has(key)) {
          throw new Error(`语言消息 owner ${ownerId} 在 ${contribution.locale} 重复声明 ${key}。`);
        }
        keys.add(key);
      }
      keysByLocale.set(contribution.locale, keys);
    }

    for (const contribution of prepared) {
      this.assertMessageKeysAvailable(contribution, ownerId, undefined, true);
    }
    return prepared;
  }

  private assertPack(pack: LocalePack): void {
    if (pack.apiVersion !== LOCALE_PACK_API_VERSION) {
      throw new Error(
        `语言包 ${pack.locale} 使用 API v${String(pack.apiVersion)}，当前仅支持 v${LOCALE_PACK_API_VERSION}。`
      );
    }
    if (!pack.label.trim()) throw new Error(`语言包 ${pack.locale} 必须提供非空显示名称。`);
    if (pack.direction !== "ltr" && pack.direction !== "rtl") {
      throw new Error(`语言包 ${pack.locale} 的文字方向无效。`);
    }
    for (const [key, message] of Object.entries(pack.messages)) {
      if (!MESSAGE_KEY_PATTERN.test(key)) {
        throw new Error(`语言包 ${pack.locale} 包含非法翻译键 ${key || "<empty>"}。`);
      }
      if (!message.trim()) {
        throw new Error(`语言包 ${pack.locale} 的翻译键 ${key} 不能为空。`);
      }
    }
  }

  private assertPackMessageOwnership(pack: LocalePack): void {
    for (const key of Object.keys(pack.messages)) {
      const existing = this.findMessageBundleOwner(pack.locale, key);
      if (existing) {
        throw new Error(`语言包 ${pack.locale} 的消息 ${key} 已由 ${existing} 功能包注册。`);
      }
    }
  }

  private assertMessageBundle(contribution: LocaleMessageBundleContribution): void {
    if (contribution.apiVersion !== LOCALE_MESSAGE_BUNDLE_API_VERSION) {
      throw new Error(
        `语言消息包 ${contribution.id || "<unknown>"} 使用 API v${String(contribution.apiVersion)}，当前仅支持 v${LOCALE_MESSAGE_BUNDLE_API_VERSION}。`
      );
    }
    if (!BUNDLE_ID_PATTERN.test(contribution.id)) {
      throw new Error(`语言消息包 ID ${contribution.id || "<empty>"} 必须使用点分 kebab-case。`);
    }
    if (!NAMESPACE_PATTERN.test(contribution.namespace)) {
      throw new Error(
        `语言消息包 ${contribution.id} 的 namespace ${contribution.namespace || "<empty>"} 无效。`
      );
    }
    const messages = Object.entries(contribution.messages);
    if (messages.length === 0) {
      throw new Error(`语言消息包 ${contribution.locale}/${contribution.id} 不能为空。`);
    }
    for (const [key, message] of messages) {
      if (!MESSAGE_KEY_PATTERN.test(key) || !key.startsWith(`${contribution.namespace}.`)) {
        throw new Error(
          `语言消息包 ${contribution.id} 的翻译键 ${key || "<empty>"} 必须属于 ${contribution.namespace}. namespace。`
        );
      }
      if (!message.trim()) {
        throw new Error(`语言消息包 ${contribution.id} 的翻译键 ${key} 不能为空。`);
      }
    }
  }

  private assertMessageKeysAvailable(
    contribution: LocaleMessageBundleContribution,
    ownerId: string,
    ignoredEntryKey?: string,
    ignoreCurrentOwner = false
  ): void {
    const baseMessages = this.entries.get(contribution.locale)?.pack.messages;
    for (const key of Object.keys(contribution.messages)) {
      if (baseMessages && Object.prototype.hasOwnProperty.call(baseMessages, key)) {
        throw new Error(`语言消息 ${contribution.locale}/${key} 已由基础语言包注册。`);
      }
      for (const [entryKey, entry] of this.messageBundles) {
        if (entryKey === ignoredEntryKey || (ignoreCurrentOwner && entry.ownerId === ownerId)) continue;
        if (entry.contribution.locale !== contribution.locale) continue;
        if (!Object.prototype.hasOwnProperty.call(entry.contribution.messages, key)) continue;
        throw new Error(
          `语言消息 ${contribution.locale}/${key} 已由 ${entry.ownerId} 的 ${entry.contribution.id} 注册。`
        );
      }
    }
  }

  private findMessageBundleOwner(locale: LocaleCode, key: string): string | undefined {
    for (const entry of this.messageBundles.values()) {
      if (
        entry.contribution.locale === locale &&
        Object.prototype.hasOwnProperty.call(entry.contribution.messages, key)
      ) {
        return entry.ownerId;
      }
    }
    return undefined;
  }

  private resolveMessage(locale: LocaleCode, key: string): string | undefined {
    const base = this.entries.get(locale)?.pack.messages[key];
    if (base !== undefined) return base;
    for (const entry of this.messageBundles.values()) {
      if (entry.contribution.locale !== locale) continue;
      const message = entry.contribution.messages[key];
      if (message !== undefined) return message;
    }
    return undefined;
  }

  private bumpRevision(): void {
    this.revisionState.value += 1;
  }
}

function freezePack(source: LocalePack, locale: LocaleCode): LocalePack {
  return Object.freeze({
    apiVersion: source.apiVersion,
    locale,
    label: source.label.trim(),
    direction: source.direction ?? "ltr",
    messages: Object.freeze({ ...source.messages })
  });
}

function freezeMessageBundle(
  source: LocaleMessageBundleContribution
): LocaleMessageBundleContribution {
  return Object.freeze({
    apiVersion: source.apiVersion,
    id: source.id.trim(),
    locale: canonicalizeLocale(source.locale),
    namespace: source.namespace.trim(),
    messages: Object.freeze({ ...source.messages })
  });
}

function bundleEntryKey(ownerId: string, locale: LocaleCode, id: string): string {
  return `${ownerId}\u0000${locale}\u0000${id}`;
}

function assertOwnerId(ownerId: string): void {
  if (!OWNER_ID_PATTERN.test(ownerId)) {
    throw new Error(`语言消息 owner ${ownerId || "<empty>"} 无效。`);
  }
}

function canonicalizeLocale(locale: LocaleCode): LocaleCode {
  try {
    const [canonical] = Intl.getCanonicalLocales(locale.trim());
    if (canonical) return canonical;
  } catch {
    
  }
  throw new Error(`语言代码 ${locale || "<empty>"} 不是有效的 BCP 47 标记。`);
}

function formatMessage(message: string, params: TranslationParams): string {
  return message.replace(/\{([a-zA-Z][a-zA-Z0-9]*)\}/g, (placeholder, name: string) =>
    Object.prototype.hasOwnProperty.call(params, name) ? String(params[name]) : placeholder
  );
}
