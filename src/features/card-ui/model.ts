import type {
  CanonicalCardUiAsset,
  CardUiAssetSlot,
  CanonicalCardUiElement,
  CanonicalCardUiLayout,
  CanonicalCardUiProject,
  CanonicalCardUiStat,
  CardUiTitleLayer
} from "../../types/contracts";

export type CardUiElementId = keyof CanonicalCardUiLayout["elements"];
export type CardUiStatId = keyof CanonicalCardUiLayout["stats"];

export const CARD_UI_IMPORT_ID = "project-card-ui" as const;
export const CARD_UI_WIDTH = 640 as const;
export const CARD_UI_HEIGHT = 320 as const;
export const CARD_UI_MIN_ZOOM = 0.25 as const;
export const CARD_UI_MAX_ZOOM = 2 as const;
export const CARD_UI_ZOOM_STEP = 0.05 as const;
export const CARD_UI_TITLE_MAX_ID = 127 as const;

export const CARD_UI_ELEMENT_IDS = Object.freeze([
  "background",
  "tabs",
  "cardList",
  "cardSlot",
  "description",
  "resources",
  "back",
  "confirm"
] as const satisfies readonly CardUiElementId[]);

export const CARD_UI_STAT_IDS = Object.freeze([
  "attack",
  "hp",
  "movement",
  "price",
  "industry"
] as const satisfies readonly CardUiStatId[]);

export const CARD_UI_ASSET_SLOTS = Object.freeze([
  "element/background",
  "element/tabs",
  "element/cardList",
  "element/cardSlot",
  "element/description",
  "element/resources",
  "element/back",
  "element/confirm",
  "material/army",
  "material/navy",
  "material/airforce",
  "material/development",
  "material/strategy"
] as const satisfies readonly CardUiAssetSlot[]);

export const CARD_UI_ELEMENT_SLOT: Readonly<Record<CardUiElementId, CardUiAssetSlot>> =
  Object.freeze({
    background: "element/background",
    tabs: "element/tabs",
    cardList: "element/cardList",
    cardSlot: "element/cardSlot",
    description: "element/description",
    resources: "element/resources",
    back: "element/back",
    confirm: "element/confirm"
  });

export interface CardUiTitleAssetPair {
  cardId: number;
  background: CanonicalCardUiAsset;
  text: CanonicalCardUiAsset;
}

export function cardUiTitleAssetPath(cardId: number, layer: CardUiTitleLayer): string {
  return `card_custom_title_${layer === "background" ? "bg" : "text"}_${cardId}.png`;
}

export function cardUiTitleAssetPairs(
  project: CanonicalCardUiProject
): CardUiTitleAssetPair[] {
  const byId = new Map<number, Partial<Record<CardUiTitleLayer, CanonicalCardUiAsset>>>();
  for (const asset of project.assets) {
    const match = /^card_custom_title_(bg|text)_(0|[1-9]\d?|1[01]\d|12[0-7])\.png$/.exec(asset.path);
    if (!match) continue;
    const cardId = Number(match[2]);
    if (!Number.isInteger(cardId) || cardId < 0 || cardId > CARD_UI_TITLE_MAX_ID) continue;
    const layer = match[1] === "bg" ? "background" : "text";
    const entry = byId.get(cardId) ?? {};
    entry[layer] = asset;
    byId.set(cardId, entry);
  }
  return [...byId.entries()]
    .filter(([, pair]) => pair.background && pair.text)
    .map(([cardId, pair]) => ({
      cardId,
      background: pair.background as CanonicalCardUiAsset,
      text: pair.text as CanonicalCardUiAsset
    }))
    .sort((left, right) => left.cardId - right.cardId);
}

export type CardUiSelection =
  | { kind: "element"; id: CardUiElementId }
  | { kind: "title"; id: "title" }
  | { kind: "stat"; id: CardUiStatId };

export type CardUiDraftIssueCode =
  | "asset-path"
  | "board"
  | "color"
  | "element-bounds"
  | "font-family"
  | "stat-range"
  | "title-range";

export interface CardUiDraftIssue {
  field: string;
  code: CardUiDraftIssueCode;
}

export function cloneCardUiProject(project: CanonicalCardUiProject): CanonicalCardUiProject {
  return typeof structuredClone === "function"
    ? structuredClone(project)
    : JSON.parse(JSON.stringify(project)) as CanonicalCardUiProject;
}

export function cardUiLayoutFingerprint(layout: CanonicalCardUiLayout): string {
  return JSON.stringify(layout);
}

export function cardUiAssetReference(
  layout: CanonicalCardUiLayout,
  slot: CardUiAssetSlot
): string {
  const [group, name] = slot.split("/") as ["element" | "material", string];
  if (group === "element") {
    const elementId = CARD_UI_ELEMENT_IDS.find((id) => CARD_UI_ELEMENT_SLOT[id] === slot);
    return elementId ? layout.elements[elementId].asset : "";
  }
  return layout.materials[name as keyof CanonicalCardUiLayout["materials"]] ?? "";
}

export function cardUiAssetForSlot(
  project: CanonicalCardUiProject,
  slot: CardUiAssetSlot
): CanonicalCardUiAsset | null {
  const reference = cardUiAssetReference(project.layout, slot);
  return reference ? project.assets.find((asset) => asset.path === reference) ?? null : null;
}

export function cardUiSlotLabelKey(slot: CardUiAssetSlot): string {
  const [group, name] = slot.split("/") as ["element" | "material", string];
  return `card-ui.slot.${group}.${localeSegment(name)}`;
}

export function cardUiSelectionLabelKey(selection: CardUiSelection): string {
  if (selection.kind === "element") return cardUiElementLabelKey(selection.id);
  if (selection.kind === "stat") return `card-ui.stat.${selection.id}`;
  return "card-ui.title.title";
}

export function cardUiElementLabelKey(id: CardUiElementId): string {
  return `card-ui.element.${localeSegment(id)}`;
}

export function validateCardUiLayoutDraft(
  layout: CanonicalCardUiLayout
): CardUiDraftIssue[] {
  const issues: CardUiDraftIssue[] = [];
  if (layout.version !== 1 || layout.width !== CARD_UI_WIDTH || layout.height !== CARD_UI_HEIGHT) {
    issues.push({ field: "layout", code: "board" });
  }

  for (const id of CARD_UI_ELEMENT_IDS) {
    const element = layout.elements[id];
    const bounds = cardUiElementBounds(id);
    if (
      !integerInRange(element.x, 0, bounds.width - element.width) ||
      !integerInRange(element.y, 0, bounds.height - element.height) ||
      !integerInRange(element.width, 16, bounds.width - element.x) ||
      !integerInRange(element.height, 16, bounds.height - element.y) ||
      !integerInRange(element.rotation, -180, 180)
    ) {
      issues.push({ field: `elements.${id}`, code: "element-bounds" });
    }
    if (!validAssetReference(element.asset)) {
      issues.push({ field: `elements.${id}.asset`, code: "asset-path" });
    }
  }

  for (const [id, path] of Object.entries(layout.materials)) {
    if (!validAssetReference(path)) {
      issues.push({ field: `materials.${id}`, code: "asset-path" });
    }
  }

  const title = layout.title;
  if (
    !integerInRange(title.x, -100, 200) ||
    !integerInRange(title.y, -100, 200) ||
    !integerInRange(title.width, 16, 300) ||
    !integerInRange(title.height, 8, 120) ||
    !integerInRange(title.fontSize, 6, 72) ||
    !integerInRange(title.strokeWidth, 0, 8) ||
    !integerInRange(title.shadowX, -12, 12) ||
    !integerInRange(title.shadowY, -12, 12) ||
    !integerInRange(title.shadowBlur, 0, 16)
  ) {
    issues.push({ field: "title", code: "title-range" });
  }
  if (
    !title.fontFamily ||
    title.fontFamily.trim() !== title.fontFamily ||
    [...title.fontFamily].length > 120 ||
    /[\u0000-\u001f\u007f]/.test(title.fontFamily)
  ) {
    issues.push({ field: "title.fontFamily", code: "font-family" });
  }
  for (const field of ["color", "strokeColor", "shadowColor"] as const) {
    if (!validCardUiColor(title[field])) {
      issues.push({ field: `title.${field}`, code: "color" });
    }
  }

  for (const id of CARD_UI_STAT_IDS) {
    const stat = layout.stats[id];
    if (
      !integerInRange(stat.x, -100, 300) ||
      !integerInRange(stat.y, -100, 300) ||
      !integerInRange(stat.fontSize, 6, 48)
    ) {
      issues.push({ field: `stats.${id}`, code: "stat-range" });
    }
    if (!validCardUiColor(stat.color)) {
      issues.push({ field: `stats.${id}.color`, code: "color" });
    }
  }
  return issues;
}

export function validCardUiColor(value: string): boolean {
  return /^#[0-9a-f]{6}$/.test(value);
}

export function selectedCardUiElement(
  layout: CanonicalCardUiLayout,
  selection: CardUiSelection
): CanonicalCardUiElement | null {
  return selection.kind === "element" ? layout.elements[selection.id] : null;
}

export function selectedCardUiStat(
  layout: CanonicalCardUiLayout,
  selection: CardUiSelection
): CanonicalCardUiStat | null {
  return selection.kind === "stat" ? layout.stats[selection.id] : null;
}

export function moveCardUiSelection(
  layout: CanonicalCardUiLayout,
  selection: CardUiSelection,
  deltaX: number,
  deltaY: number
): CanonicalCardUiLayout {
  if (!Number.isInteger(deltaX) || !Number.isInteger(deltaY)) return layout;
  const next = cloneCardUiProject({ initialized: true, layout, assets: [] }).layout;
  if (selection.kind === "element") {
    const element = next.elements[selection.id];
    const maximum = cardUiElementBounds(selection.id);
    element.x = clamp(element.x + deltaX, 0, maximum.width - element.width);
    element.y = clamp(element.y + deltaY, 0, maximum.height - element.height);
  } else if (selection.kind === "title") {
    next.title.x = clamp(next.title.x + deltaX, -100, 200);
    next.title.y = clamp(next.title.y + deltaY, -100, 200);
  } else {
    const stat = next.stats[selection.id];
    stat.x = clamp(stat.x + deltaX, -100, 300);
    stat.y = clamp(stat.y + deltaY, -100, 300);
  }
  return next;
}

export function resizeCardUiElement(
  layout: CanonicalCardUiLayout,
  id: CardUiElementId,
  width: number,
  height: number
): CanonicalCardUiLayout {
  const next = cloneCardUiProject({ initialized: true, layout, assets: [] }).layout;
  const element = next.elements[id];
  const bounds = cardUiElementBounds(id);
  const availableWidth = bounds.width - element.x;
  const availableHeight = bounds.height - element.y;
  let nextWidth = clamp(Math.round(width), 16, availableWidth);
  let nextHeight = clamp(Math.round(height), 16, availableHeight);
  if (element.lockAspect) {
    const ratio = element.width / element.height;
    if (Math.abs(nextWidth - element.width) >= Math.abs(nextHeight - element.height)) {
      nextHeight = clamp(Math.round(nextWidth / ratio), 16, availableHeight);
      nextWidth = clamp(Math.round(nextHeight * ratio), 16, availableWidth);
    } else {
      nextWidth = clamp(Math.round(nextHeight * ratio), 16, availableWidth);
      nextHeight = clamp(Math.round(nextWidth / ratio), 16, availableHeight);
    }
  }
  element.width = nextWidth;
  element.height = nextHeight;
  return next;
}

export function cardUiElementBounds(id: CardUiElementId): { width: number; height: number } {
  return id === "cardSlot"
    ? { width: 599, height: 150 }
    : { width: CARD_UI_WIDTH, height: CARD_UI_HEIGHT };
}

function clamp(value: number, minimum: number, maximum: number): number {
  return Math.min(Math.max(value, minimum), Math.max(minimum, maximum));
}

function integerInRange(value: number, minimum: number, maximum: number): boolean {
  return Number.isInteger(value) && value >= minimum && value <= maximum;
}

function validAssetReference(value: string): boolean {
  if (!value) return true;
  return /^card_ui\/(?!\.)[^/\\:]{1,160}\.(?:png|jpe?g|webp)$/i.test(value)
    && !value.includes("..");
}

function localeSegment(value: string): string {
  return value.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
}
