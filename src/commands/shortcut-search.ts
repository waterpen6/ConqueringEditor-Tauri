export type ShortcutSearchBindingKind = "binding" | "modifier";

export interface ShortcutSearchCondition {
  readonly key: string;
  readonly binding: string;
  readonly kind: ShortcutSearchBindingKind;
  readonly label?: string;
}

export interface ShortcutSearchRecord {
  readonly id: string;
  readonly label: string;
  readonly description?: string;
  readonly keywords?: readonly string[];
  readonly effectiveBindings: readonly string[];
}

export interface ShortcutSearchOptions {
  readonly locale?: string;
  readonly modifierLabel?: string;
  readonly bindingLabel?: (binding: string) => string;
  readonly canonicalizeBinding: (value: string) => string | null;
  readonly canonicalizeInputBinding: (value: string) => string;
}

export function appendShortcutSearchCondition(
  conditions: readonly ShortcutSearchCondition[],
  binding: string,
  kind: ShortcutSearchBindingKind,
  label?: string
): readonly ShortcutSearchCondition[] {
  const normalizedBinding = normalizeSearchBindingAlias(binding);
  const existingIndex = conditions.findIndex((condition) =>
    condition.kind === kind
    && normalizeSearchBindingAlias(condition.binding) === normalizedBinding
  );
  if (existingIndex >= 0) {
    const existing = conditions[existingIndex];
    if (!existing) return conditions;
    return [
      ...conditions.slice(0, existingIndex),
      ...conditions.slice(existingIndex + 1),
      {
        ...existing,
        ...(label ? { label } : {})
      }
    ];
  }
  const key = `${kind}:${binding}`;
  return [
    ...conditions,
    { key, binding, kind, ...(label ? { label } : {}) }
  ];
}

export function removeShortcutSearchCondition(
  conditions: readonly ShortcutSearchCondition[],
  key: string
): readonly ShortcutSearchCondition[] {
  return conditions.filter((condition) => condition.key !== key);
}

export function normalizeShortcutSearchText(value: string, locale = ""): string {
  const normalized = value.normalize("NFKC");
  const lower = locale ? normalized.toLocaleLowerCase(locale) : normalized.toLowerCase();
  return lower.replace(/\s*\+\s*/g, "+");
}

export function shortcutSearchTerms(value: string, locale = ""): readonly string[] {
  return normalizeShortcutSearchText(value, locale).trim().split(/\s+/).filter(Boolean);
}

export function normalizeShortcutSearchPart(
  term: string,
  options: ShortcutSearchOptions,
  allowCommandAlias = false
): string | null {
  const normalized = normalizeShortcutSearchText(term, options.locale);
  if (modifierSearchAliases(options, allowCommandAlias).includes(normalized)) {
    return "mod";
  }
  if (normalized === "alt" || normalized === "shift") return normalized;
  if (normalized === "wheelup" || normalized === "wheeldown") return normalized;
  try {
    const canonical = options.canonicalizeInputBinding(normalized);
    return canonical.includes("+") ? null : normalizeShortcutSearchText(canonical, options.locale);
  } catch {
    return null;
  }
}

 
export function normalizeShortcutSearchParts(
  term: string,
  options: ShortcutSearchOptions
): readonly string[] {
  const pieces = normalizeShortcutSearchText(term, options.locale)
    .split("+")
    .filter(Boolean);
  if (pieces.length === 0) return [];
  const parts = pieces.map((piece) => normalizeShortcutSearchPart(piece, options, pieces.length > 1));
  if (parts.some((part): part is null => part === null)) return [];
  const normalized = parts as string[];
  if (new Set(normalized).size !== normalized.length) return [];
  return normalized;
}

export function searchableShortcutBindingValues(
  bindings: readonly string[],
  options: ShortcutSearchOptions
): readonly string[] {
  return bindings.flatMap((binding) => {
    const canonical = canonicalSearchBindingValue(binding, options);
    const displayValues = shortcutBindingDisplayValues(binding, options);
    return [
      canonical,
      ...displayValues,
      ...canonical.split("+").flatMap((part) => part === "mod"
        ? modifierSearchAliases(options)
        : [part])
    ];
  });
}

export function matchesShortcutSearchCondition(
  binding: string,
  condition: ShortcutSearchCondition,
  locale = ""
): boolean {
  const canonical = normalizeSearchBindingAlias(binding, locale);
  const expected = normalizeSearchBindingAlias(condition.binding, locale);
  if (condition.kind === "binding") return canonical === expected;
  const expectedParts = expected.split("+").filter(Boolean);
  const actualParts = canonical.split("+");
  return expectedParts.length > 0 && expectedParts.every((part) => actualParts.includes(part));
}

export function searchShortcutRecords<T extends ShortcutSearchRecord>(
  records: readonly T[],
  query: string,
  conditions: readonly ShortcutSearchCondition[],
  options: ShortcutSearchOptions
): readonly T[] {
  const terms = shortcutSearchTerms(query, options.locale);
  const fullBinding = safeCanonicalizeBinding(query, options);
  const compositeBinding = fullBinding?.includes("+") ? fullBinding : null;
  const parsedSingleTerm = terms.length === 1
    ? normalizeShortcutSearchParts(terms[0] ?? "", options)
    : [];
  const multiTermBindingParts = terms.length > 1
    ? normalizedBindingPartsForTerms(terms, options)
    : [];
  const modifierParts = parsedSingleTerm.length > 0
    && parsedSingleTerm.every((part) => isModifierSearchPart(part))
    ? parsedSingleTerm
    : [];
  const singleBindingPart = parsedSingleTerm.length === 1
    ? parsedSingleTerm[0]
    : null;
  const filtered = records.filter((record) => {
    const textualSearchable = normalizeShortcutSearchText([
      record.id,
      record.label,
      record.description ?? "",
      ...(record.keywords ?? [])
    ].join(" "), options.locale);
    const bindingSearchable = normalizeShortcutSearchText([
      textualSearchable,
      ...searchableShortcutBindingValues(record.effectiveBindings, options)
    ].join(" "), options.locale);
    const exactBindingMatch = hasExactShortcutMatch(record, query, fullBinding, options);
    const textMatch = terms.length > 0 && (compositeBinding
      ? exactBindingMatch
      : multiTermBindingParts.length > 0
        ? (record.effectiveBindings.some((binding) => {
            const bindingParts = canonicalSearchBindingValue(binding, options).split("+");
            return multiTermBindingParts.every((part) => bindingParts.includes(part));
          }) || terms.every((term) => textualSearchable.includes(term)))
      : modifierParts.length > 0
        ? record.effectiveBindings.some((binding) =>
            modifierParts.every((part) =>
              canonicalSearchBindingValue(binding, options).split("+").includes(part)
            )
          ) || textualSearchable.includes(terms[0] ?? "")
      : singleBindingPart
        ? record.effectiveBindings.some((binding) =>
            bindingMatchesSearchTerm(binding, terms[0] ?? "", options)
          ) || textualSearchable.includes(terms[0] ?? "")
      : terms.every((term) => bindingSearchable.includes(term)));
    const bindingMatch = conditions.some((condition) =>
      record.effectiveBindings.some((binding) =>
        matchesShortcutSearchCondition(binding, condition, options.locale)
      )
    );
    return terms.length === 0 && conditions.length === 0 || textMatch || bindingMatch;
  });
  if (terms.length === 0 && conditions.length === 0) return filtered;
  return filtered
    .map((record, index) => ({ record, index, score: scoreShortcutRecord(record, terms, conditions, options) }))
    .sort((left, right) => right.score - left.score || left.index - right.index)
    .map(({ record }) => record);
}

function scoreShortcutRecord<T extends ShortcutSearchRecord>(
  record: T,
  terms: readonly string[],
  conditions: readonly ShortcutSearchCondition[],
  options: ShortcutSearchOptions
): number {
  let score = 0;
  for (let index = conditions.length - 1; index >= 0; index -= 1) {
    const condition = conditions[index];
    if (!condition) continue;
    if (!record.effectiveBindings.some((binding) =>
      matchesShortcutSearchCondition(binding, condition, options.locale)
    )) continue;
    score = Math.max(score, (index + 1) * 10_000 + (condition.kind === "binding" ? 300 : 200));
  }
  if (terms.length === 0) return score;
  const fullBinding = safeCanonicalizeBinding(terms.join(" "), options);
  if (hasExactShortcutMatch(record, terms.join(" "), fullBinding, options)) {
    return Math.max(score, 9_000);
  }
  if (matchesTextBindingParts(record, terms, options)) return Math.max(score, 4_000);
  return Math.max(score, 1_000);
}

function matchesTextBindingParts<T extends ShortcutSearchRecord>(
  record: T,
  terms: readonly string[],
  options: ShortcutSearchOptions
): boolean {
  const parts = terms.flatMap((term) => normalizeShortcutSearchParts(term, options));
  const uniqueParts = [...new Set(parts)];
  return record.effectiveBindings.some((binding) => {
    const bindingParts = canonicalSearchBindingValue(binding, options).split("+");
    return terms.every((term) => bindingMatchesSearchTerm(binding, term, options))
      && uniqueParts.every((part) => bindingParts.includes(part));
  });
}

function normalizedBindingPartsForTerms(
  terms: readonly string[],
  options: ShortcutSearchOptions
): readonly string[] {
  const parsed = terms.map((term) => normalizeShortcutSearchParts(term, options));
  if (parsed.some((parts) => parts.length === 0)) return [];
  return [...new Set(parsed.flat())];
}

function modifierSearchAliases(
  options: ShortcutSearchOptions,
  allowCommandAlias = false
): readonly string[] {
  const modifierLabel = normalizeShortcutSearchText(options.modifierLabel ?? "ctrl", options.locale);
  const aliases = ["mod", "ctrl", "control", "meta", "cmd", modifierLabel];
  
  
  
  if (allowCommandAlias || modifierLabel === "command") aliases.push("command");
  return [...new Set(aliases)];
}

 
function normalizeSearchBindingAlias(value: string, locale = ""): string {
  const normalized = normalizeShortcutSearchText(value, locale)
    .replace(/\bcontrol\b|\bctrl\b|\bmeta\b|\bcmd\b|\bcommand\b/g, "mod");
  const parts = normalized.split("+").filter(Boolean);
  if (parts.length < 2) return normalized;
  const modifiers = ["mod", "alt", "shift"];
  return [
    ...modifiers.filter((modifier) => parts.includes(modifier)),
    ...parts.filter((part) => !modifiers.includes(part))
  ].join("+");
}

function canonicalSearchBindingValue(
  value: string,
  options: ShortcutSearchOptions
): string {
  const aliased = normalizeSearchBindingAlias(value, options.locale);
  try {
    return normalizeSearchBindingAlias(
      options.canonicalizeInputBinding(aliased),
      options.locale
    );
  } catch {
    return aliased;
  }
}

function safeCanonicalizeBinding(
  value: string,
  options: ShortcutSearchOptions
): string | null {
  try {
    return options.canonicalizeBinding(value);
  } catch {
    return null;
  }
}

function hasExactShortcutMatch<T extends ShortcutSearchRecord>(
  record: T,
  query: string,
  fullBinding: string | null,
  options: ShortcutSearchOptions
): boolean {
  const expected = fullBinding
    ? normalizeSearchBindingAlias(fullBinding, options.locale)
    : null;
  const normalizedQuery = normalizeShortcutSearchText(query, options.locale).trim();
  return record.effectiveBindings.some((binding) => {
    if (expected && canonicalSearchBindingValue(binding, options) === expected) return true;
    const displayValues = shortcutBindingDisplayValues(binding, options);
    return normalizedQuery.length > 0 && displayValues.slice(0, 2).includes(normalizedQuery);
  });
}

function bindingMatchesSearchTerm(
  binding: string,
  term: string,
  options: ShortcutSearchOptions
): boolean {
  const canonicalParts = canonicalSearchBindingValue(binding, options).split("+");
  const normalizedTerm = normalizeShortcutSearchText(term, options.locale);
  const parsedParts = normalizeShortcutSearchParts(term, options);
  if (parsedParts.length > 0) {
    return parsedParts.every((part) => canonicalParts.includes(part));
  }
  const pieces = normalizedTerm.split("+").filter(Boolean);
  if (pieces.length > 1) {
    return pieces.every((piece) => {
      const parsed = normalizeShortcutSearchPart(piece, options, true);
      return parsed
        ? canonicalParts.includes(parsed)
        : shortcutBindingDisplayValues(binding, options).includes(piece);
    });
  }
  return shortcutBindingDisplayValues(binding, options).includes(normalizedTerm);
}

export function shortcutBindingDisplayValues(
  binding: string,
  options: ShortcutSearchOptions
): readonly string[] {
  const bindingLabel = options.bindingLabel ?? ((value: string) => value);
  let display = binding;
  try {
    display = bindingLabel(binding);
  } catch {
    
  }
  const normalized = normalizeShortcutSearchText(display, options.locale).trim();
  if (!normalized) return [];
  return [
    normalized,
    normalized.replace(/\s+/g, ""),
    ...normalized.split("+").map((part) => part.trim()).filter(Boolean)
  ];
}

function isModifierSearchPart(part: string): boolean {
  return part === "mod" || part === "alt" || part === "shift";
}
