import type {
  CanonicalMapPresentation,
  CanonicalMapStyle,
  CanonicalPresentationAssetReference
} from "../../types/contracts";
import { MAX_NATIVE_AREA_COUNT } from "../../types/contracts";

export interface MapPresentationDraftIssue {
  path: string;
  messageKey: string;
  messageParams?: Readonly<Record<string, string | number>>;
}

export type MapStyleColorField = {
  [K in keyof CanonicalMapStyle]-?: CanonicalMapStyle[K] extends string
    ? K
    : never;
}[keyof CanonicalMapStyle];

export type MapStyleNumberField = {
  [K in keyof CanonicalMapStyle]-?: CanonicalMapStyle[K] extends number
    ? K
    : never;
}[keyof CanonicalMapStyle];

export const MAP_STYLE_COLOR_FIELDS = [
  "oceanColor",
  "landColor",
  "borderColor",
  "seaBorderColor",
  "coastColor",
  "coastGlowColor",
  "coastShadowColor",
  "landTextureTint",
  "oceanTextureTint",
  "selectedColor",
  "blockedColor",
  "labelColor",
  "labelStrokeColor"
] as const satisfies readonly MapStyleColorField[];

export const MAP_STYLE_NUMBER_RANGES = {
  borderWidth: [0.1, 20],
  internalDashLength: [1, 40],
  internalDashGap: [1, 40],
  seaBorderWidth: [0.1, 20],
  seaInternalDashLength: [1, 40],
  seaInternalDashGap: [1, 40],
  coastWidth: [0.1, 40],
  coastGlowWidth: [0, 80],
  coastGlowOpacity: [0, 1],
  coastShadowWidth: [0, 80],
  coastShadowOpacity: [0, 1],
  landTextureOpacity: [0, 1],
  landTextureScale: [0.1, 4],
  landTextureTintStrength: [0, 1],
  oceanTextureOpacity: [0, 1],
  oceanTextureScale: [0.1, 4],
  oceanTextureTintStrength: [0, 1]
} as const satisfies Record<MapStyleNumberField, readonly [number, number]>;

const HEX_COLOR = /^#[0-9A-Fa-f]{6}$/;

export function validateMapPresentationDraft(
  presentation: CanonicalMapPresentation
): MapPresentationDraftIssue[] {
  const issues: MapPresentationDraftIssue[] = [];

  validateGroups(presentation.labelGroups, "labelGroups", issues);
  validateGroups(presentation.annotationGroups, "annotationGroups", issues);

  for (const field of MAP_STYLE_COLOR_FIELDS) {
    if (!HEX_COLOR.test(presentation.style[field])) {
      issues.push(issue(`style.${field}`, "map-visuals.validation.color"));
    }
  }
  for (const [field, [minimum, maximum]] of Object.entries(MAP_STYLE_NUMBER_RANGES) as Array<
    [MapStyleNumberField, readonly [number, number]]
  >) {
    validateNumber(presentation.style[field], `style.${field}`, minimum, maximum, issues);
  }

  const layerIds = new Set<string>();
  let mapLayerCount = 0;
  presentation.visualLayers.forEach((layer, index) => {
    const path = `visualLayers.${index}`;
    validateText(layer.id, `${path}.id`, 100, issues);
    validateText(layer.name, `${path}.name`, 200, issues);
    if (layerIds.has(layer.id)) issues.push(issue(`${path}.id`, "map-visuals.validation.duplicate-id"));
    layerIds.add(layer.id);
    validateNumber(layer.opacity, `${path}.opacity`, 0, 1, issues);
    if (layer.content.kind === "map") mapLayerCount += 1;
    if (layer.content.kind === "image") validateAsset(layer.content.asset, `${path}.asset`, issues);
  });
  if (presentation.visualLayers.length === 0 || presentation.visualLayers.length > 128) {
    issues.push(issue("visualLayers", "map-visuals.validation.layer-count"));
  }
  if (mapLayerCount !== 1) {
    issues.push(issue("visualLayers", "map-visuals.validation.map-layer"));
  }

  const recipe = presentation.imageImport;
  if (recipe) {
    validateInteger(recipe.clusterCount, "imageImport.clusterCount", 2, 64, issues);
    validateInteger(recipe.minComponentCells, "imageImport.minComponentCells", 1, 1000, issues);
    validateNumber(recipe.colorTolerance, "imageImport.colorTolerance", 0, 100, issues);
    validateInteger(recipe.transparentThreshold, "imageImport.transparentThreshold", 0, 255, issues);
    if (recipe.targetAreaCount !== null) {
      validateInteger(
        recipe.targetAreaCount,
        "imageImport.targetAreaCount",
        1,
        MAX_NATIVE_AREA_COUNT,
        issues
      );
    }
    if (recipe.landAreaCountRatio !== null) {
      validateNumber(recipe.landAreaCountRatio, "imageImport.landAreaCountRatio", 1, 99, issues);
    }
  }

  const textureIds = new Set<string>();
  presentation.textureLibrary.forEach((entry, index) => {
    const path = `textureLibrary.${index}`;
    validateText(entry.id, `${path}.id`, 100, issues);
    if (textureIds.has(entry.id)) issues.push(issue(`${path}.id`, "map-visuals.validation.duplicate-id"));
    textureIds.add(entry.id);
    validateAsset(entry.asset, `${path}.asset`, issues);
  });
  for (const [field, asset] of Object.entries({
    background: presentation.background,
    sourceMask: presentation.sourceMask,
    sourceColorGrid: presentation.sourceColorGrid,
    areaTexture: presentation.areaTexture,
    oceanTexture: presentation.oceanTexture
  })) {
    if (asset) validateAsset(asset, field, issues);
  }

  return issues;
}

function validateGroups(
  groups: readonly { id: string; name: string }[],
  path: string,
  issues: MapPresentationDraftIssue[]
): void {
  const ids = new Set<string>();
  groups.forEach((group, index) => {
    validateText(group.id, `${path}.${index}.id`, 100, issues);
    validateText(group.name, `${path}.${index}.name`, 200, issues);
    if (ids.has(group.id)) issues.push(issue(`${path}.${index}.id`, "map-visuals.validation.duplicate-id"));
    ids.add(group.id);
  });
}

function validateAsset(
  asset: CanonicalPresentationAssetReference,
  path: string,
  issues: MapPresentationDraftIssue[]
): void {
  validateText(asset.name, `${path}.name`, 200, issues);
  validateText(asset.file, `${path}.file`, 512, issues);
  if (!asset.mimeType.startsWith("image/")) {
    issues.push(issue(`${path}.mimeType`, "map-visuals.validation.asset"));
  }
}

function validateText(
  value: string,
  path: string,
  maximum: number,
  issues: MapPresentationDraftIssue[]
): void {
  const length = value.trim().length;
  if (length === 0 || length > maximum) {
    issues.push(issue(path, "map-visuals.validation.text", { maximum }));
  }
}

function validateInteger(
  value: number,
  path: string,
  minimum: number,
  maximum: number,
  issues: MapPresentationDraftIssue[]
): void {
  if (!Number.isInteger(value)) {
    issues.push(issue(path, "map-visuals.validation.integer", { minimum, maximum }));
    return;
  }
  validateNumber(value, path, minimum, maximum, issues);
}

function validateNumber(
  value: number,
  path: string,
  minimum: number,
  maximum: number,
  issues: MapPresentationDraftIssue[]
): void {
  if (!Number.isFinite(value) || value < minimum || value > maximum) {
    issues.push(issue(path, "map-visuals.validation.number", { minimum, maximum }));
  }
}

function issue(
  path: string,
  messageKey: string,
  messageParams?: Readonly<Record<string, string | number>>
): MapPresentationDraftIssue {
  return { path, messageKey, ...(messageParams ? { messageParams } : {}) };
}
