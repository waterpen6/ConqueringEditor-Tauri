import {
  BufferImageSource,
  GlProgram,
  Mesh,
  MeshGeometry,
  Shader,
  Texture,
  type Container
} from "pixi.js";
import type {
  ViewportArea,
  ViewportChunk,
  ViewportPatch
} from "../services/viewport-patch";
import { ChunkTextureCache } from "./chunk-texture-cache";
import { alignAreaIdTextureRows } from "./area-id-texture";
import type {
  MapVisualAreaMaskEncoding,
  MapVisualAreaMaskTile
} from "./map-visual-texture-store";

const PALETTE_WIDTH = 256;
const AREA_TEXTURE_CACHE_ENTRIES = 128;
const AREA_TEXTURE_CACHE_BYTES = 16 * 1024 * 1024;
const AREA_COLOR_MAX_ALPHA = 0.78;
const MERGED_ID_TEXTURE_MAX_DIMENSION = 8_192;
const MERGED_ID_TEXTURE_CACHE_VERSION = 4;
const MAX_ENCODED_AREA_ID = 0xffff;

interface IdTextureEntry {
  readonly texture: Texture;
  readonly width: number;
  readonly height: number;
  readonly bytes: number;
}

interface PaletteState {
  readonly areaCount: number;
  readonly data: Uint8Array;
  readonly texture: Texture;
  readonly source: BufferImageSource;
  readonly highlightData: Uint8Array;
  readonly highlightTexture: Texture;
  readonly highlightSource: BufferImageSource;
  readonly width: number;
  readonly height: number;
}

export interface AreaIdPaletteMaskTile extends MapVisualAreaMaskTile {
   
  readonly maskKind: "detail" | "overview";
  readonly excludeBounds?: WorldBounds;
  readonly texture: Texture;
}

interface AreaMesh {
  readonly mesh: Mesh<MeshGeometry, Shader>;
  readonly geometry: MeshGeometry;
  readonly shader: Shader;
  readonly screenPixelUv: Float32Array;
  readonly worldWidth: number;
  readonly worldHeight: number;
}

interface WorldBounds {
  readonly left: number;
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
}

interface AreaIdFallback {
  readonly texture: IdTextureEntry;
  readonly bounds: WorldBounds;
  readonly detailBounds: WorldBounds;
}

export interface AreaIdPaletteRenderOptions {
  readonly cacheNamespace: string;
  readonly zoom: number;
  readonly renderResolution: number;
  readonly maxTextureDimension?: number;
  readonly clip?: WorldBounds;
  readonly paletteAreaCount?: number;
  readonly areaMaskEncoding?: MapVisualAreaMaskEncoding;
  readonly areaMaskTiles?: readonly AreaIdPaletteMaskTile[];
  readonly gridFallbackForArea?: (area: ViewportArea) => boolean;
  readonly antialias?: boolean;
  readonly effect?: "default" | "fog" | "terrain" | "flat";
  readonly blendMode?: "normal" | "multiply";
  readonly effectTexture?: Texture;
  readonly effectBounds?: WorldBounds;
  readonly effectFallbackTexture?: Texture;
  readonly effectFallbackBounds?: WorldBounds;
}

type GridTile = Pick<ViewportChunk,
  "worldX" | "worldY" | "worldWidth" | "worldHeight" | "cellWidth" | "cellHeight">;

export class AreaIdPaletteLayer {
  private readonly idTextures = new ChunkTextureCache<IdTextureEntry>(
    { maxEntries: AREA_TEXTURE_CACHE_ENTRIES, maxBytes: AREA_TEXTURE_CACHE_BYTES },
    disposeIdTexture
  );
  private readonly meshes: AreaMesh[] = [];
  private palette: PaletteState | null = null;
  private readonly layerState = new Float32Array([1, -1, 0, 0]);
  private readonly selectionColor = new Float32Array([0, 0, 0, 0]);
  private readonly highlightColor = new Float32Array([0, 0, 0, 0]);
  private readonly effectWorldOrigin = new Float32Array([0, 0]);
  private readonly effectWorldSize = new Float32Array([1, 1]);
  private readonly effectUvTransform = new Float32Array([1, 1, 0, 0]);
  private effectTexture: Texture = Texture.WHITE;
  private effectFallbackTexture: Texture = Texture.WHITE;
  private readonly effectFallbackBounds = new Float32Array(4);
  private gridFallbackForArea: AreaIdPaletteRenderOptions["gridFallbackForArea"];
  private blendMode: "normal" | "multiply" = "multiply";
  private pixelsPerWorldUnit = 1;
  private scope = "";
  private destroyed = false;

  render(
    container: Container,
    patch: ViewportPatch,
    areas: ReadonlyMap<number, ViewportArea>,
    options: AreaIdPaletteRenderOptions,
    colorForArea: (area: ViewportArea) => number
  ): void {
    this.assertActive();
    const scope = `${options.cacheNamespace}:${patch.mapId}`;
    if (scope !== this.scope) {
      this.clearMeshes();
      this.idTextures.clear();
      this.destroyPalette();
      this.scope = scope;
    }
    const palette = this.ensurePalette(Math.max(
      paletteEntryCount(areas),
      options.paletteAreaCount ?? 0
    ));
    this.gridFallbackForArea = options.gridFallbackForArea;
    this.updatePalette(palette, areas.values(), colorForArea);
    this.clearMeshes();

    const activeKeys = new Set<string>();
    this.layerState[0] = options.antialias === false ? 0 : 1;
    this.layerState[3] = options.effect === "fog" ? 1 : options.effect === "terrain" ? 2 : options.effect === "flat" ? 3 : 0;
    this.blendMode = options.blendMode ?? (options.effect === "fog" ? "normal" : "multiply");
    this.effectTexture = options.effectTexture ?? Texture.WHITE;
    this.effectFallbackTexture = options.effectFallbackTexture ?? Texture.WHITE;
    const fallback = options.effectFallbackBounds;
    this.effectFallbackBounds.set(fallback
      ? [fallback.left, fallback.top, fallback.right - fallback.left, fallback.bottom - fallback.top]
      : [0, 0, 0, 0]);
    this.setEffectBounds(options.effectBounds ?? {
      left: 0,
      top: 0,
      right: patch.mapWidth,
      bottom: patch.mapHeight
    });
    this.setView(options.zoom, options.renderResolution);
    const renderClip = intersectBounds(patch.clip, options.clip ?? patch.clip);
    if (!renderClip) { this.idTextures.clear(); return; }
    const chunksByPosition = new Map(patch.chunks.map(chunk => [`${chunk.chunkX}:${chunk.chunkY}`, chunk]));
    const gridTiles = renderGridTiles(patch, renderClip, options.maxTextureDimension);
    const areaMaskTiles = options.areaMaskTiles ?? [];



    const detailBounds = coveringBounds(areaMaskTiles.filter(tile => tile.maskKind === "detail"));
    this.renderPatchFallback(
      container,
      patch,
      palette,
      activeKeys,
      detailBounds,
      options.maxTextureDimension,
      renderClip,
      gridTiles,
      chunksByPosition
    );
    const encodingMode = areaMaskEncodingMode(options.areaMaskEncoding);
    const fallbackBounds = { left: 0, top: 0, right: patch.mapWidth, bottom: patch.mapHeight };
    let fallbackTexture: IdTextureEntry | undefined;
    if (areaMaskTiles.length && mergedIdTextureScale(patch, options.maxTextureDimension) > 0) {


      const key = patchIdTextureCacheKey(this.scope, patch, 1);
      activeKeys.add(key);
      fallbackTexture = this.getOrCreatePatchIdTexture(key, patch, 1);
    }
    for (const tile of areaMaskTiles) {
      const intersection = intersectBounds(tile, renderClip);
      if (!intersection) continue;
      for (const visibleTile of subtractBounds(intersection, tile.excludeBounds ?? null)) {
        const idTexture: IdTextureEntry = {
          texture: tile.texture,
          width: tile.pixelWidth,
          height: tile.pixelHeight,
          bytes: tile.pixelWidth * tile.pixelHeight * 2
        };
        const worldWidth = tile.right - tile.left;
        const worldHeight = tile.bottom - tile.top;
        if (fallbackTexture) {
          this.appendMesh(
            container, idTexture, palette,
            createGeometryForBounds(visibleTile, tile),
            worldWidth, worldHeight, encodingMode,
            { texture: fallbackTexture, bounds: fallbackBounds, detailBounds: tile }
          );
        } else {

          for (const chunk of gridTiles) {
            const bounds = {
              left: chunk.worldX, top: chunk.worldY,
              right: chunk.worldX + chunk.worldWidth, bottom: chunk.worldY + chunk.worldHeight
            };
            const piece = intersectBounds(visibleTile, bounds);
            if (!piece) continue;
            const fallback = this.chunkFallback(patch, chunk, chunksByPosition, activeKeys, options.maxTextureDimension);
            this.appendMesh(
              container, idTexture, palette, createGeometryForBounds(piece, tile),
              worldWidth, worldHeight, encodingMode,
              { ...fallback, detailBounds: tile }
            );
          }
        }
      }
    }
    this.idTextures.retain(activeKeys);
  }

  private renderPatchFallback(
    container: Container,
    patch: ViewportPatch,
    palette: PaletteState,
    activeKeys: Set<string>,
    excludedBounds: WorldBounds | null,
    maxTextureDimension: number | undefined,
    renderClip: WorldBounds,
    gridTiles: readonly GridTile[],
    chunksByPosition: ReadonlyMap<string, ViewportChunk>
  ): void {
    const patchBounds = intersectBounds(
      {
        left: 0,
        top: 0,
        right: patch.mapWidth,
        bottom: patch.mapHeight
      },
      renderClip
    );
    if (!patchBounds) return;
    const mergedTextureScale = mergedIdTextureScale(patch, maxTextureDimension);
    if (mergedTextureScale > 0) {
      const pieces = subtractBounds(patchBounds, excludedBounds);
      if (pieces.length === 0) return;
      const cacheKey = patchIdTextureCacheKey(this.scope, patch, mergedTextureScale);
      activeKeys.add(cacheKey);
      const idTexture = this.getOrCreatePatchIdTexture(cacheKey, patch, mergedTextureScale);
      for (const piece of pieces) {
        this.appendMesh(
          container,
          idTexture,
          palette,
          createGeometryForBounds(piece, {
            left: 0,
            top: 0,
            right: patch.mapWidth,
            bottom: patch.mapHeight
          }),
          patch.mapWidth,
          patch.mapHeight,
          2
        );
      }
      return;
    }
    for (const chunk of gridTiles) {
      const chunkBounds = intersectBounds(
        {
          left: chunk.worldX,
          top: chunk.worldY,
          right: chunk.worldX + chunk.worldWidth,
          bottom: chunk.worldY + chunk.worldHeight
        },
        patchBounds
      );
      if (!chunkBounds) continue;
      const pieces = subtractBounds(chunkBounds, excludedBounds);
      if (pieces.length === 0) continue;
      const fallback = this.chunkFallback(patch, chunk, chunksByPosition, activeKeys, maxTextureDimension);
      for (const piece of pieces) {
        this.appendMesh(
          container,
          fallback.texture,
          palette,
          createGeometryForBounds(piece, fallback.bounds),
          fallback.bounds.right - fallback.bounds.left,
          fallback.bounds.bottom - fallback.bounds.top,
          2
        );
      }
    }
  }

  private chunkFallback(
    patch: ViewportPatch,
    chunk: GridTile,
    chunks: ReadonlyMap<string, ViewportChunk>,
    activeKeys: Set<string>,
    rendererLimit = 4_096
  ): Pick<AreaIdFallback, "texture" | "bounds"> {

    const dimensionLimit = Math.min(rendererLimit, Math.floor(Math.sqrt(AREA_TEXTURE_CACHE_BYTES / 2)));
    const padding = Math.min(
      Math.ceil(0.5 / (this.pixelsPerWorldUnit * patch.gridSize)) + 1,
      Math.max(0, Math.floor((dimensionLimit - Math.max(chunk.cellWidth, chunk.cellHeight)) / 2))
    );
    const left = Math.max(0, chunk.worldX / patch.gridSize - padding);
    const top = Math.max(0, chunk.worldY / patch.gridSize - padding);
    const right = Math.min(patch.mapWidth / patch.gridSize, chunk.worldX / patch.gridSize + chunk.cellWidth + padding);
    const bottom = Math.min(patch.mapHeight / patch.gridSize, chunk.worldY / patch.gridSize + chunk.cellHeight + padding);
    const bounds = {
      left: left * patch.gridSize, top: top * patch.gridSize,
      right: right * patch.gridSize, bottom: bottom * patch.gridSize
    };
    const neighbors: ViewportChunk[] = [];
    for (let y = Math.floor(bounds.top / patch.chunkSize); y < Math.ceil(bounds.bottom / patch.chunkSize); y += 1) {
      for (let x = Math.floor(bounds.left / patch.chunkSize); x < Math.ceil(bounds.right / patch.chunkSize); x += 1) {
        const neighbor = chunks.get(`${x}:${y}`);
        if (neighbor) neighbors.push(neighbor);
      }
    }
    const key = JSON.stringify([
      "area-id-fallback", this.scope, left, top, right, bottom, patch.gridSize,
      ...neighbors.map(neighbor => `${neighbor.chunkX}:${neighbor.chunkY}:${neighbor.version}`)
    ]);
    activeKeys.add(key);
    const cached = this.idTextures.get(key);
    if (cached) return { texture: cached, bounds };
    const width = right - left;
    const height = bottom - top;
    const areaIds = new Int16Array(width * height).fill(-1);
    for (const neighbor of neighbors) {
      const startX = neighbor.worldX / patch.gridSize;
      const startY = neighbor.worldY / patch.gridSize;
      const overlapLeft = Math.max(left, startX);
      const overlapRight = Math.min(right, startX + neighbor.cellWidth);
      for (let y = Math.max(top, startY); y < Math.min(bottom, startY + neighbor.cellHeight); y += 1) {
        const sourceOffset = (y - startY) * neighbor.cellWidth + overlapLeft - startX;
        areaIds.set(neighbor.areaIds.subarray(sourceOffset, sourceOffset + overlapRight - overlapLeft),
          (y - top) * width + overlapLeft - left);
      }
    }
    return {
      texture: this.getOrCreateIdTexture(key, { ...chunk, cellWidth: width, cellHeight: height, areaIds }),
      bounds
    };
  }

  private appendMesh(
    container: Container,
    idTexture: IdTextureEntry,
    palette: PaletteState,
    geometry: MeshGeometry,
    textureWorldWidth: number,
    textureWorldHeight: number,
    encodingMode: number,
    fallback?: AreaIdFallback
  ): void {
    const screenPixelUv = this.screenPixelUvFor(textureWorldWidth, textureWorldHeight);
    const shader = createShader(
      idTexture,
      palette,
      this.layerState,
      this.selectionColor,
      this.highlightColor,
      this.effectWorldOrigin,
      this.effectWorldSize,
      this.effectUvTransform,
      this.effectTexture,
      this.effectFallbackTexture,
      this.effectFallbackBounds,
      screenPixelUv,
      encodingMode,
      fallback
    );
    const mesh = new Mesh({ geometry, shader, roundPixels: false });

    mesh.blendMode = this.blendMode;
    mesh.eventMode = "none";
    container.addChild(mesh);
    this.meshes.push({
      mesh,
      geometry,
      shader,
      screenPixelUv,
      worldWidth: textureWorldWidth,
      worldHeight: textureWorldHeight
    });
  }

  setSelection(areaId: number | null, color = 0, alpha = 0): void {
    this.layerState[1] = areaId === null ? -1 : areaId;
    this.layerState[2] = areaId === null ? 0 : 1;
    this.selectionColor[0] = ((color >>> 16) & 0xff) / 255;
    this.selectionColor[1] = ((color >>> 8) & 0xff) / 255;
    this.selectionColor[2] = (color & 0xff) / 255;
    this.setSelectionAlpha(alpha);
  }

  setSelectionAlpha(alpha: number): void {
    this.selectionColor[3] = Math.max(0, Math.min(1, alpha));
  }

  setHighlights(areaIds: readonly number[], color = 0, alpha = 0): void {
    this.highlightColor[0] = ((color >>> 16) & 0xff) / 255;
    this.highlightColor[1] = ((color >>> 8) & 0xff) / 255;
    this.highlightColor[2] = (color & 0xff) / 255;
    this.highlightColor[3] = Math.max(0, Math.min(1, alpha));
    const palette = this.palette;
    if (!palette) return;
    const next = new Uint8Array(palette.highlightData);
    for (let index = 0; index < next.length; index += 2) next[index] = 0;
    for (const areaId of areaIds) {
      if (Number.isInteger(areaId) && areaId >= 0 && areaId < palette.areaCount) {
        next[areaId * 2] = 255;
      }
    }
    if (next.some((value, index) => value !== palette.highlightData[index])) {
      palette.highlightData.set(next);
      palette.highlightSource.update();
    }
  }

  setView(zoom: number, renderResolution: number): void {
    this.pixelsPerWorldUnit = Math.max(0.000_001, zoom * Math.max(1, renderResolution));
    for (const entry of this.meshes) {
      entry.screenPixelUv[0] = 1 / (entry.worldWidth * this.pixelsPerWorldUnit);
      entry.screenPixelUv[1] = 1 / (entry.worldHeight * this.pixelsPerWorldUnit);
    }
  }

  setEffectBounds(bounds: WorldBounds): void {
    this.effectWorldOrigin[0] = bounds.left;
    this.effectWorldOrigin[1] = bounds.top;
    this.effectWorldSize[0] = Math.max(1, bounds.right - bounds.left);
    this.effectWorldSize[1] = Math.max(1, bounds.bottom - bounds.top);
    const worldAspect = this.effectWorldSize[0]! / this.effectWorldSize[1]!;
    const textureAspect = Math.max(1, this.effectTexture.width)
      / Math.max(1, this.effectTexture.height);
    this.effectUvTransform.set([1, 1, 0, 0]);
    if (worldAspect > textureAspect) {
      this.effectUvTransform[1] = textureAspect / worldAspect;
      this.effectUvTransform[3] = (1 - this.effectUvTransform[1]!) / 2;
    } else {
      this.effectUvTransform[0] = worldAspect / textureAspect;
      this.effectUvTransform[2] = (1 - this.effectUvTransform[0]!) / 2;
    }
  }

  update(
    areas: ReadonlyMap<number, ViewportArea>,
    colorForArea: (area: ViewportArea) => number
  ): void {
    if (!this.palette || this.destroyed) return;
    this.updatePalette(this.palette, areas.values(), colorForArea);

  }

  clearMeshes(): void {
    for (const entry of this.meshes.splice(0)) {
      const geometry = entry.geometry;
      const shader = entry.shader;
      entry.mesh.removeFromParent();
      entry.mesh.destroy();
      geometry.destroy(true);
      shader.destroy(false);
    }
  }

  destroy(): void {
    if (this.destroyed) return;
    this.destroyed = true;
    this.clearMeshes();
    this.idTextures.clear();
    this.destroyPalette();
  }

  private getOrCreateIdTexture(
    cacheKey: string, chunk: Pick<ViewportChunk, "cellWidth" | "cellHeight" | "areaIds">
  ): IdTextureEntry {
    const cached = this.idTextures.get(cacheKey);
    if (cached) return cached;
    const pixels = alignAreaIdTextureRows(encodeChunkIds(chunk), chunk.cellWidth, chunk.cellHeight);
    const source = new BufferImageSource({
      alphaMode: "no-premultiply-alpha",
      autoGenerateMipmaps: false,
      format: "rg8unorm",
      height: chunk.cellHeight,
      resource: pixels,
      width: chunk.cellWidth
    });
    source.style.scaleMode = "nearest";
    source.style.addressMode = "clamp-to-edge";
    const entry = {
      texture: new Texture({ source }),
      width: chunk.cellWidth,
      height: chunk.cellHeight,
      bytes: pixels.byteLength
    };
    this.idTextures.set(cacheKey, entry, entry.bytes);
    return entry;
  }

  private getOrCreatePatchIdTexture(
    cacheKey: string,
    patch: ViewportPatch,
    renderScale: number
  ): IdTextureEntry {
    const cached = this.idTextures.get(cacheKey);
    if (cached) return cached;
    const cellWidth = Math.ceil(patch.mapWidth / patch.gridSize);
    const cellHeight = Math.ceil(patch.mapHeight / patch.gridSize);
    const areaIds = assemblePatchAreaIds(patch, cellWidth, cellHeight);
    const upscaled = upscaleAreaIds(areaIds, cellWidth, cellHeight, renderScale);
    const pixels = alignAreaIdTextureRows(encodeAreaIds(upscaled.areaIds), upscaled.width, upscaled.height);
    const source = new BufferImageSource({
      alphaMode: "no-premultiply-alpha",
      autoGenerateMipmaps: false,
      format: "rg8unorm",
      height: upscaled.height,
      resource: pixels,
      width: upscaled.width
    });
    source.style.scaleMode = "nearest";
    source.style.addressMode = "clamp-to-edge";
    const entry = {
      texture: new Texture({ source }),
      width: upscaled.width,
      height: upscaled.height,
      bytes: pixels.byteLength
    };
    this.idTextures.set(cacheKey, entry, entry.bytes);
    return entry;
  }

  private ensurePalette(areaCount: number): PaletteState {
    const normalizedCount = Math.max(1, Math.ceil(areaCount));
    const height = Math.max(1, Math.ceil(normalizedCount / PALETTE_WIDTH));
    if (
      this.palette
      && this.palette.areaCount === normalizedCount
      && this.palette.height === height
    ) {
      return this.palette;
    }
    this.destroyPalette();
    const data = new Uint8Array(PALETTE_WIDTH * height * 4);
    const highlightData = new Uint8Array(PALETTE_WIDTH * height * 2);
    const source = new BufferImageSource({
      alphaMode: "no-premultiply-alpha",
      autoGenerateMipmaps: false,
      format: "rgba8unorm",
      height,
      resource: data,
      width: PALETTE_WIDTH
    });
    source.style.scaleMode = "nearest";
    source.style.addressMode = "clamp-to-edge";
    const highlightSource = new BufferImageSource({
      alphaMode: "no-premultiply-alpha",
      autoGenerateMipmaps: false,
      format: "rg8unorm",
      height,
      resource: highlightData,
      width: PALETTE_WIDTH
    });
    highlightSource.style.scaleMode = "nearest";
    highlightSource.style.addressMode = "clamp-to-edge";
    this.palette = {
      areaCount: normalizedCount,
      data,
      highlightData,
      highlightSource,
      highlightTexture: new Texture({ source: highlightSource }),
      source,
      texture: new Texture({ source }),
      width: PALETTE_WIDTH,
      height
    };
    return this.palette;
  }

  private updatePalette(
    palette: PaletteState,
    areas: IterableIterator<ViewportArea>,
    colorForArea: (area: ViewportArea) => number
  ): void {
    let changed = false;
    let metadataChanged = false;
    for (const area of areas) {
      if (!Number.isInteger(area.id) || area.id < 0 || area.id >= palette.areaCount) continue;


      const fallback = (this.gridFallbackForArea?.(area) ?? true)
        ? 255 : (area.visualTerrain ?? area.terrain) === "land" ? 128 : 32;
      if (palette.highlightData[area.id * 2 + 1] !== fallback) {
        palette.highlightData[area.id * 2 + 1] = fallback;
        metadataChanged = true;
      }
      const color = colorForArea(area) >>> 0;
      const offset = area.id * 4;
      const red = (color >>> 24) & 0xff;
      const green = (color >>> 16) & 0xff;
      const blue = (color >>> 8) & 0xff;
      const alpha = color & 0xff;
      if (
        palette.data[offset] !== red
        || palette.data[offset + 1] !== green
        || palette.data[offset + 2] !== blue
        || palette.data[offset + 3] !== alpha
      ) {
        palette.data[offset] = red;
        palette.data[offset + 1] = green;
        palette.data[offset + 2] = blue;
        palette.data[offset + 3] = alpha;
        changed = true;
      }
    }
    if (changed) palette.source.update();
    if (metadataChanged) palette.highlightSource.update();
  }

  private destroyPalette(): void {
    if (!this.palette) return;
    this.palette.texture.destroy(true);
    this.palette.highlightTexture.destroy(true);
    this.palette = null;
  }

  private assertActive(): void {
    if (this.destroyed) throw new Error("地图区域 ID 调色板层已释放");
  }

  private screenPixelUvFor(worldWidth: number, worldHeight: number): Float32Array {
    return new Float32Array([
      1 / (Math.max(1, worldWidth) * this.pixelsPerWorldUnit),
      1 / (Math.max(1, worldHeight) * this.pixelsPerWorldUnit)
    ]);
  }
}

function encodeChunkIds(chunk: Pick<ViewportChunk, "cellWidth" | "cellHeight" | "areaIds">): Uint8Array {
  const pixels = new Uint8Array(chunk.cellWidth * chunk.cellHeight * 2);
  for (let index = 0; index < chunk.areaIds.length; index += 1) {
    const areaId = chunk.areaIds[index] ?? -1;
    writeEncodedAreaId(pixels, index * 2, areaId);
  }
  return pixels;
}

function assemblePatchAreaIds(
  patch: ViewportPatch,
  width: number,
  height: number
): Uint16Array {
  const areaIds = new Uint16Array(width * height);
  for (const chunk of patch.chunks) {
    const startX = Math.round(chunk.worldX / patch.gridSize);
    const startY = Math.round(chunk.worldY / patch.gridSize);
    for (let row = 0; row < chunk.cellHeight; row += 1) {
      const targetY = startY + row;
      if (targetY < 0 || targetY >= height) continue;
      for (let column = 0; column < chunk.cellWidth; column += 1) {
        const targetX = startX + column;
        if (targetX < 0 || targetX >= width) continue;
        areaIds[targetY * width + targetX] = encodedAreaId(
          chunk.areaIds[row * chunk.cellWidth + column] ?? -1
        );
      }
    }
  }
  return areaIds;
}

function upscaleAreaIds(
  source: Uint16Array,
  sourceWidth: number,
  sourceHeight: number,
  scale: number
): { readonly areaIds: Uint16Array; readonly width: number; readonly height: number } {
  let areaIds = source;
  let width = sourceWidth;
  let height = sourceHeight;
  for (let currentScale = 1; currentScale < scale; currentScale *= 2) {
    areaIds = scaleAreaIds2x(areaIds, width, height);
    width *= 2;
    height *= 2;
  }
  return { areaIds, width, height };
}

function scaleAreaIds2x(source: Uint16Array, width: number, height: number): Uint16Array {
  const targetWidth = width * 2;
  const target = new Uint16Array(targetWidth * height * 2);
  for (let y = 0; y < height; y += 1) {
    const previousY = Math.max(0, y - 1);
    const nextY = Math.min(height - 1, y + 1);
    for (let x = 0; x < width; x += 1) {
      const previousX = Math.max(0, x - 1);
      const nextX = Math.min(width - 1, x + 1);
      const center = source[y * width + x]!;
      const top = source[previousY * width + x]!;
      const left = source[y * width + previousX]!;
      const right = source[y * width + nextX]!;
      const bottom = source[nextY * width + x]!;
      const topLeft = top === left && top !== right && left !== bottom ? top : center;
      const topRight = top === right && top !== left && right !== bottom ? top : center;
      const bottomLeft = bottom === left && bottom !== right && left !== top ? bottom : center;
      const bottomRight = bottom === right && bottom !== left && right !== top ? bottom : center;
      const targetOffset = (y * 2) * targetWidth + x * 2;
      target[targetOffset] = topLeft;
      target[targetOffset + 1] = topRight;
      target[targetOffset + targetWidth] = bottomLeft;
      target[targetOffset + targetWidth + 1] = bottomRight;
    }
  }
  return target;
}

function encodeAreaIds(areaIds: Uint16Array): Uint8Array {
  return new Uint8Array(areaIds.buffer, areaIds.byteOffset, areaIds.byteLength);
}

function writeEncodedAreaId(pixels: Uint8Array, offset: number, areaId: number): void {
  const encoded = encodedAreaId(areaId);
  pixels[offset] = encoded & 0xff;
  pixels[offset + 1] = (encoded >>> 8) & 0xff;
}

function encodedAreaId(areaId: number): number {
  if (areaId < 0) return 0;
  const encoded = areaId + 1;
  if (!Number.isInteger(encoded) || encoded > MAX_ENCODED_AREA_ID) {
    throw new Error(`地图区域 ID ${areaId} 超出 RG16 纹理编码范围`);
  }
  return encoded;
}

function paletteEntryCount(areas: ReadonlyMap<number, ViewportArea>): number {
  let highestAreaId = 0;
  for (const areaId of areas.keys()) {
    if (Number.isInteger(areaId) && areaId >= 0) highestAreaId = Math.max(highestAreaId, areaId);
  }
  return highestAreaId + 1;
}

function coveringBounds(tiles: readonly MapVisualAreaMaskTile[]): WorldBounds | null {
  if (tiles.length === 0) return null;
  return tiles.reduce<WorldBounds>((bounds, tile) => ({
    left: Math.min(bounds.left, tile.left),
    top: Math.min(bounds.top, tile.top),
    right: Math.max(bounds.right, tile.right),
    bottom: Math.max(bounds.bottom, tile.bottom)
  }), {
    left: Number.POSITIVE_INFINITY,
    top: Number.POSITIVE_INFINITY,
    right: Number.NEGATIVE_INFINITY,
    bottom: Number.NEGATIVE_INFINITY
  });
}

function intersectBounds(left: WorldBounds, right: WorldBounds): WorldBounds | null {
  const intersection = {
    left: Math.max(left.left, right.left),
    top: Math.max(left.top, right.top),
    right: Math.min(left.right, right.right),
    bottom: Math.min(left.bottom, right.bottom)
  };
  return intersection.right > intersection.left && intersection.bottom > intersection.top
    ? intersection
    : null;
}

function subtractBounds(base: WorldBounds, excluded: WorldBounds | null): WorldBounds[] {
  if (!excluded) return [base];
  const overlap = intersectBounds(base, excluded);
  if (!overlap) return [base];
  const pieces: WorldBounds[] = [];
  if (overlap.top > base.top) {
    pieces.push({ ...base, bottom: overlap.top });
  }
  if (overlap.bottom < base.bottom) {
    pieces.push({ ...base, top: overlap.bottom });
  }
  if (overlap.left > base.left) {
    pieces.push({
      left: base.left,
      top: overlap.top,
      right: overlap.left,
      bottom: overlap.bottom
    });
  }
  if (overlap.right < base.right) {
    pieces.push({
      left: overlap.right,
      top: overlap.top,
      right: base.right,
      bottom: overlap.bottom
    });
  }
  return pieces;
}

function createGeometryForBounds(
  bounds: WorldBounds,
  textureBounds: WorldBounds
): MeshGeometry {
  const textureWidth = textureBounds.right - textureBounds.left;
  const textureHeight = textureBounds.bottom - textureBounds.top;
  return createGeometry(
    bounds.left,
    bounds.top,
    bounds.right - bounds.left,
    bounds.bottom - bounds.top,
    (bounds.left - textureBounds.left) / textureWidth,
    (bounds.top - textureBounds.top) / textureHeight,
    (bounds.right - textureBounds.left) / textureWidth,
    (bounds.bottom - textureBounds.top) / textureHeight
  );
}

function createGeometry(
  x: number,
  y: number,
  width: number,
  height: number,
  uvLeft = 0,
  uvTop = 0,
  uvRight = 1,
  uvBottom = 1
): MeshGeometry {
  return new MeshGeometry({
    indices: new Uint32Array([0, 1, 2, 0, 2, 3]),
    positions: new Float32Array([
      x,
      y,
      x + width,
      y,
      x + width,
      y + height,
      x,
      y + height
    ]),
    uvs: new Float32Array([
      uvLeft,
      uvTop,
      uvRight,
      uvTop,
      uvRight,
      uvBottom,
      uvLeft,
      uvBottom
    ])
  });
}

function areaMaskEncodingMode(encoding?: MapVisualAreaMaskEncoding): number {
  if (encoding === "id12-coverage4") return 1;
  if (encoding === "id16-opaque") return 2;
  return 0;
}

function createShader(
  idTexture: IdTextureEntry,
  palette: PaletteState,
  layerState: Float32Array,
  selectionColor: Float32Array,
  highlightColor: Float32Array,
  effectWorldOrigin: Float32Array,
  effectWorldSize: Float32Array,
  effectUvTransform: Float32Array,
  effectTexture: Texture,
  effectFallbackTexture: Texture,
  effectFallbackBounds: Float32Array,
  screenPixelUv: Float32Array,
  areaMaskEncoding: number,
  fallback?: AreaIdFallback
): Shader {
  const glProgram = GlProgram.from({
    name: "conquest-area-id-palette",
    preferredFragmentPrecision: "highp",
    vertex: AREA_ID_VERTEX_SHADER,
    fragment: AREA_ID_FRAGMENT_SHADER
  });
  return new Shader({
    glProgram,
    resources: {
      areaUniforms: {
        uIdTextureSize: {
          type: "vec2<f32>",
          value: new Float32Array([idTexture.width, idTexture.height])
        },
        uIdFallbackSize: {
          type: "vec2<f32>",
          value: new Float32Array(fallback
            ? [fallback.texture.width, fallback.texture.height] : [1, 1])
        },
        uIdFallbackTransform: {
          type: "vec4<f32>",
          value: new Float32Array(fallback ? [
            (fallback.detailBounds.right - fallback.detailBounds.left) / (fallback.bounds.right - fallback.bounds.left),
            (fallback.detailBounds.bottom - fallback.detailBounds.top) / (fallback.bounds.bottom - fallback.bounds.top),
            (fallback.detailBounds.left - fallback.bounds.left) / (fallback.bounds.right - fallback.bounds.left),
            (fallback.detailBounds.top - fallback.bounds.top) / (fallback.bounds.bottom - fallback.bounds.top)
          ] : [1, 1, 0, 0])
        },
        uIdFallbackEnabled: { type: "f32", value: fallback ? 1 : 0 },
        uNativeSeamRepairEnabled: { type: "f32", value: fallback
          && fallback.detailBounds.right - fallback.detailBounds.left <= idTexture.width
          && fallback.detailBounds.bottom - fallback.detailBounds.top <= idTexture.height ? 1 : 0 },
        uPaletteSize: {
          type: "vec2<f32>",
          value: new Float32Array([palette.width, palette.height])
        },
        uPaletteAreaCount: {
          type: "f32",
          value: palette.areaCount
        },
        uLayerState: {
          type: "vec4<f32>",
          value: layerState
        },
        uSelectionColor: {
          type: "vec4<f32>",
          value: selectionColor
        },
        uHighlightColor: {
          type: "vec4<f32>",
          value: highlightColor
        },
        uEffectWorldOrigin: {
          type: "vec2<f32>",
          value: effectWorldOrigin
        },
        uEffectWorldSize: {
          type: "vec2<f32>",
          value: effectWorldSize
        },
        uEffectUvTransform: {
          type: "vec4<f32>",
          value: effectUvTransform
        },
        uEffectFallbackBounds: {
          type: "vec4<f32>",
          value: effectFallbackBounds
        },
        uScreenPixelUv: {
          type: "vec2<f32>",
          value: screenPixelUv
        },
        uAreaMaskEncoding: {
          type: "f32",
          value: areaMaskEncoding
        }
      },
      uIdSampler: idTexture.texture.source.style,
      uIdTexture: idTexture.texture.source,
      uIdFallbackSampler: (fallback?.texture ?? idTexture).texture.source.style,
      uIdFallbackTexture: (fallback?.texture ?? idTexture).texture.source,
      uHighlightSampler: palette.highlightSource.style,
      uHighlightTexture: palette.highlightSource,
      uEffectSampler: effectTexture.source.style,
      uEffectTexture: effectTexture.source,
      uEffectFallbackSampler: effectFallbackTexture.source.style,
      uEffectFallbackTexture: effectFallbackTexture.source,
      uPaletteSampler: palette.source.style,
      uPaletteTexture: palette.source
    }
  });
}

function renderGridTiles(patch: ViewportPatch, clip: WorldBounds, rendererLimit = 4_096): GridTile[] {

  const cellsPerChunk = patch.chunkSize / patch.gridSize;
  const groupSize = patch.chunks.length > AREA_TEXTURE_CACHE_ENTRIES
    ? Math.max(1, Math.floor(Math.min(1_024, rendererLimit / 2) / cellsPerChunk))
    : 1;
  const worldSize = groupSize * patch.chunkSize;
  const tiles = new Map<string, GridTile>();
  for (const chunk of patch.chunks) {
    if (chunk.worldX >= clip.right || chunk.worldY >= clip.bottom
      || chunk.worldX + chunk.worldWidth <= clip.left || chunk.worldY + chunk.worldHeight <= clip.top) continue;
    const x = Math.floor(chunk.chunkX / groupSize) * worldSize;
    const y = Math.floor(chunk.chunkY / groupSize) * worldSize;
    const key = `${x}:${y}`;
    if (tiles.has(key)) continue;
    const width = Math.min(worldSize, patch.mapWidth - x);
    const height = Math.min(worldSize, patch.mapHeight - y);
    tiles.set(key, { worldX: x, worldY: y, worldWidth: width, worldHeight: height,
      cellWidth: width / patch.gridSize, cellHeight: height / patch.gridSize });
  }
  return [...tiles.values()];
}

function mergedIdTextureScale(patch: ViewportPatch, rendererLimit?: number): number {
  const width = Math.ceil(patch.mapWidth / patch.gridSize);
  const height = Math.ceil(patch.mapHeight / patch.gridSize);
  const textureDimensionLimit = Math.max(
    1,
    Math.min(
      MERGED_ID_TEXTURE_MAX_DIMENSION,
      Number.isFinite(rendererLimit) ? Math.floor(rendererLimit!) : 4_096
    )
  );
  if (width > textureDimensionLimit || height > textureDimensionLimit
    || width * height * 2 > AREA_TEXTURE_CACHE_BYTES) {
    return 0;
  }
  const dimensionLimit = Math.floor(
    Math.min(textureDimensionLimit / width, textureDimensionLimit / height)
  );
  const byteLimit = Math.floor(Math.sqrt(AREA_TEXTURE_CACHE_BYTES / (width * height * 2)));
  const maximumScale = Math.max(1, Math.min(patch.gridSize, dimensionLimit, byteLimit));
  let scale = 1;
  while (scale * 2 <= maximumScale) scale *= 2;
  return scale;
}

function patchIdTextureCacheKey(scope: string, patch: ViewportPatch, renderScale: number): string {
  return JSON.stringify([
    "area-id-map",
    MERGED_ID_TEXTURE_CACHE_VERSION,
    scope,
    patch.mapId,
    patch.gridSize,
    renderScale,
    patch.mapWidth,
    patch.mapHeight,
    ...patch.chunks.map((chunk) => `${chunk.chunkX}:${chunk.chunkY}:${chunk.version}`)
  ]);
}

function disposeIdTexture(entry: IdTextureEntry): void {
  entry.texture.destroy(true);
}

const AREA_ID_VERTEX_SHADER = `
#version 300 es
precision highp float;
in vec2 aPosition;
in vec2 aUV;
out vec2 vUV;
out vec2 vWorldPosition;
uniform mat3 uProjectionMatrix;
uniform mat3 uWorldTransformMatrix;
uniform mat3 uTransformMatrix;
void main(void) {
  mat3 mvp = uProjectionMatrix * uWorldTransformMatrix * uTransformMatrix;
  gl_Position = vec4((mvp * vec3(aPosition, 1.0)).xy, 0.0, 1.0);
  vUV = aUV;
  vWorldPosition = aPosition;
}
`;

const AREA_ID_FRAGMENT_SHADER = `
#version 300 es
precision highp float;
in vec2 vUV;
in vec2 vWorldPosition;
out vec4 finalColor;
uniform highp sampler2D uIdTexture;
uniform highp sampler2D uIdFallbackTexture;
uniform vec2 uIdFallbackSize;
uniform vec4 uIdFallbackTransform;
uniform float uIdFallbackEnabled;
uniform float uNativeSeamRepairEnabled;
uniform sampler2D uPaletteTexture;
uniform sampler2D uHighlightTexture;
uniform sampler2D uEffectTexture;
uniform sampler2D uEffectFallbackTexture;
uniform vec4 uEffectFallbackBounds;
uniform vec2 uIdTextureSize;
uniform vec2 uPaletteSize;
uniform float uPaletteAreaCount;
uniform vec4 uLayerState;
uniform vec4 uSelectionColor;
uniform vec4 uHighlightColor;
uniform vec2 uEffectWorldOrigin;
uniform vec2 uEffectWorldSize;
uniform vec4 uEffectUvTransform;
uniform vec2 uScreenPixelUv;
uniform float uAreaMaskEncoding;
float nativeEncodedId(ivec2 pixel) {
  if (any(lessThan(pixel, ivec2(0))) || any(greaterThanEqual(pixel, ivec2(uIdTextureSize)))) return 0.0;
  vec2 packed = floor(texelFetch(uIdTexture, pixel, 0).rg * 255.0 + 0.5);
  float encoded = packed.r + packed.g * 256.0;
  if (uAreaMaskEncoding > 0.5 && uAreaMaskEncoding < 1.5) {
    return floor(encoded / 4096.0) >= 8.0 ? mod(encoded, 4096.0) : 0.0;
  }
  return encoded;
}
float maskMetadata(float encoded) {
  if (encoded < 0.5 || encoded > uPaletteAreaCount) return 0.0;
  vec2 pixel = vec2(mod(encoded - 1.0, 256.0), floor((encoded - 1.0) / 256.0));
  return texture(uHighlightTexture, (pixel + vec2(0.5)) / uPaletteSize).g;
}
bool isNativeLand(float encoded) {
  float metadata = maskMetadata(encoded);
  return metadata > 0.25 && metadata < 0.75;
}
float gridEncodedId(ivec2 pixel) {
  if (any(lessThan(pixel, ivec2(0))) || any(greaterThanEqual(pixel, ivec2(uIdFallbackSize)))) return 0.0;
  vec2 packed = floor(texelFetch(uIdFallbackTexture, pixel, 0).rg * 255.0 + 0.5);
  return packed.r + packed.g * 256.0;
}
bool insideLandGrid(ivec2 pixel) {


  return isNativeLand(gridEncodedId(pixel + ivec2(-1, -1)))
    && isNativeLand(gridEncodedId(pixel + ivec2(0, -1)))
    && isNativeLand(gridEncodedId(pixel + ivec2(1, -1)))
    && isNativeLand(gridEncodedId(pixel + ivec2(-1, 0)))
    && isNativeLand(gridEncodedId(pixel + ivec2(1, 0)))
    && isNativeLand(gridEncodedId(pixel + ivec2(-1, 1)))
    && isNativeLand(gridEncodedId(pixel + ivec2(0, 1)))
    && isNativeLand(gridEncodedId(pixel + ivec2(1, 1)));
}
bool landOnSide(ivec2 pixel, ivec2 direction) {
  return isNativeLand(nativeEncodedId(pixel + direction))
    || isNativeLand(nativeEncodedId(pixel + direction * 2));
}
bool betweenNativeLand(ivec2 pixel) {


  return (landOnSide(pixel, ivec2(-1, 0)) && landOnSide(pixel, ivec2(1, 0)))
    || (landOnSide(pixel, ivec2(0, -1)) && landOnSide(pixel, ivec2(0, 1)));
}
vec2 sampleArea(vec2 idUv) {

  vec2 idPixelPosition = clamp(floor(idUv * uIdTextureSize), vec2(0.0), uIdTextureSize - vec2(1.0));
  vec4 idPixel = texelFetch(uIdTexture, ivec2(idPixelPosition), 0);
  float low = floor(idPixel.r * 255.0 + 0.5);
  float high = floor(idPixel.g * 255.0 + 0.5);
  float encodedPixel = low + high * 256.0;
  float encoded = encodedPixel;
  float coverage = encodedPixel < 0.5 ? 0.0 : 1.0;
  if (uAreaMaskEncoding > 0.5 && uAreaMaskEncoding < 1.5) {
    encoded = mod(encodedPixel, 4096.0);
    coverage = floor(encodedPixel / 4096.0) / 15.0;
  }
  if (uIdFallbackEnabled > 0.5 && coverage < 1.0) {
    vec2 fallbackUv = idUv * uIdFallbackTransform.xy + uIdFallbackTransform.zw;
    if (all(greaterThanEqual(fallbackUv, vec2(0.0))) && all(lessThan(fallbackUv, vec2(1.0)))) {
      ivec2 fallbackPixel = ivec2(floor(fallbackUv * uIdFallbackSize));
      float fallbackId = gridEncodedId(fallbackPixel);
      if (fallbackId > 0.5 && fallbackId <= uPaletteAreaCount) {
        float metadata = maskMetadata(fallbackId);
        if (metadata > 0.75 && (encoded < 0.5 || abs(encoded - fallbackId) < 0.5)) {
          encoded = fallbackId;
          coverage = 1.0;
        } else if (metadata > 0.25 && metadata < 0.75 && coverage == 0.0
          && uNativeSeamRepairEnabled > 0.5 && (encoded < 0.5 || isNativeLand(encoded))) {


          if (betweenNativeLand(ivec2(idPixelPosition))
            && (insideLandGrid(fallbackPixel) || encoded < 0.5)) {
            if (encoded < 0.5) encoded = fallbackId;
            coverage = 1.0;
          }
        }
      }
    }
  }
  return encoded < 0.5 ? vec2(-1.0, 0.0) : vec2(encoded - 1.0, coverage);
}
vec4 sampleAreaPalette(vec2 areaSample) {
  if (areaSample.x < 0.0 || areaSample.x >= uPaletteAreaCount || areaSample.y <= 0.0) {
    return vec4(0.0);
  }
  vec2 palettePixel = vec2(mod(areaSample.x, 256.0), floor(areaSample.x / 256.0));
  vec4 color = texture(uPaletteTexture, (palettePixel + vec2(0.5)) / uPaletteSize);
  float alpha = min(color.a, uLayerState.w > 1.5 ? 1.0 : ${AREA_COLOR_MAX_ALPHA.toFixed(2)}) * areaSample.y;
  return vec4(color.rgb * alpha, alpha);
}
vec4 samplePaletteAt(vec2 uv) {
  return sampleAreaPalette(sampleArea(clamp(uv, vec2(0.0), vec2(1.0))));
}
float selected(vec2 areaSample) {
  return uLayerState.z > 0.5 && abs(areaSample.x - uLayerState.y) < 0.5
    ? areaSample.y
    : 0.0;
}
float highlighted(vec2 areaSample) {
  if (areaSample.x < 0.0 || areaSample.x >= uPaletteAreaCount || areaSample.y <= 0.0) {
    return 0.0;
  }
  vec2 palettePixel = vec2(mod(areaSample.x, 256.0), floor(areaSample.x / 256.0));
  return texture(uHighlightTexture, (palettePixel + vec2(0.5)) / uPaletteSize).r * areaSample.y;
}
void main(void) {
  vec2 inverseSize = vec2(1.0) / uIdTextureSize;
  vec2 clampedUv = clamp(vUV, vec2(0.0), vec2(1.0));
  vec4 paletteColor;
  float selectionCoverage;
  float highlightCoverage;
  if (uLayerState.x > 0.5) {
    vec2 texelFootprint = uScreenPixelUv / inverseSize;
    if (max(texelFootprint.x, texelFootprint.y) > 1.5) {
      vec2 halfTexel = inverseSize * 0.5;
      vec2 minUv = halfTexel;
      vec2 maxUv = vec2(1.0) - halfTexel;
      vec2 area0 = sampleArea(clamp(
        clampedUv + uScreenPixelUv * vec2(-0.375, -0.125),
        minUv,
        maxUv
      ));
      vec2 area1 = sampleArea(clamp(
        clampedUv + uScreenPixelUv * vec2(0.125, -0.375),
        minUv,
        maxUv
      ));
      vec2 area2 = sampleArea(clamp(
        clampedUv + uScreenPixelUv * vec2(-0.125, 0.375),
        minUv,
        maxUv
      ));
      vec2 area3 = sampleArea(clamp(
        clampedUv + uScreenPixelUv * vec2(0.375, 0.125),
        minUv,
        maxUv
      ));
      paletteColor = (
        sampleAreaPalette(area0)
        + sampleAreaPalette(area1)
        + sampleAreaPalette(area2)
        + sampleAreaPalette(area3)
      ) * 0.25;
      selectionCoverage = (
        selected(area0) + selected(area1) + selected(area2) + selected(area3)
      ) * 0.25;
      highlightCoverage = (
        highlighted(area0) + highlighted(area1) + highlighted(area2) + highlighted(area3)
      ) * 0.25;
    } else {
      vec2 pixelPosition = clampedUv * uIdTextureSize - vec2(0.5);
      vec2 basePixel = floor(pixelPosition);
      vec2 maxPixel = uIdTextureSize - vec2(1.0);
      vec2 pixel00 = clamp(basePixel, vec2(0.0), maxPixel);
      vec2 pixel10 = clamp(basePixel + vec2(1.0, 0.0), vec2(0.0), maxPixel);
      vec2 pixel01 = clamp(basePixel + vec2(0.0, 1.0), vec2(0.0), maxPixel);
      vec2 pixel11 = clamp(basePixel + vec2(1.0), vec2(0.0), maxPixel);
      vec2 area00 = sampleArea((pixel00 + vec2(0.5)) * inverseSize);
      vec2 area10 = sampleArea((pixel10 + vec2(0.5)) * inverseSize);
      vec2 area01 = sampleArea((pixel01 + vec2(0.5)) * inverseSize);
      vec2 area11 = sampleArea((pixel11 + vec2(0.5)) * inverseSize);


      vec2 blend = smoothstep(
        vec2(0.0),
        vec2(1.0),
        fract(pixelPosition)
      );
      vec4 weights = vec4((1.0 - blend.x) * (1.0 - blend.y), blend.x * (1.0 - blend.y),
        (1.0 - blend.x) * blend.y, blend.x * blend.y);


      vec2 f = fract(pixelPosition);
      float aa = max(0.01, max(texelFootprint.x, texelFootprint.y) * 0.5);
      if (area10.x == area01.x && area10.x == area11.x && area00.x != area10.x) {
        float corner = 1.0 - smoothstep(0.5 - aa, 0.5 + aa, f.x + f.y);
        weights = vec4(corner, vec3((1.0 - corner) / 3.0));
      } else if (area00.x == area01.x && area00.x == area11.x && area10.x != area00.x) {
        float corner = 1.0 - smoothstep(0.5 - aa, 0.5 + aa, 1.0 - f.x + f.y);
        weights = vec4((1.0 - corner) / 3.0);
        weights.y = corner;
      } else if (area00.x == area10.x && area00.x == area11.x && area01.x != area00.x) {
        float corner = 1.0 - smoothstep(0.5 - aa, 0.5 + aa, f.x + 1.0 - f.y);
        weights = vec4((1.0 - corner) / 3.0);
        weights.z = corner;
      } else if (area00.x == area10.x && area00.x == area01.x && area11.x != area00.x) {
        float corner = 1.0 - smoothstep(0.5 - aa, 0.5 + aa, 2.0 - f.x - f.y);
        weights = vec4(vec3((1.0 - corner) / 3.0), corner);
      }
      paletteColor = sampleAreaPalette(area00) * weights.x + sampleAreaPalette(area10) * weights.y
        + sampleAreaPalette(area01) * weights.z + sampleAreaPalette(area11) * weights.w;
      selectionCoverage = dot(vec4(selected(area00), selected(area10), selected(area01), selected(area11)), weights);
      highlightCoverage = dot(vec4(highlighted(area00), highlighted(area10), highlighted(area01), highlighted(area11)), weights);
    }
  } else {
    vec2 areaSample = sampleArea(clampedUv);
    paletteColor = sampleAreaPalette(areaSample);
    selectionCoverage = selected(areaSample);
    highlightCoverage = highlighted(areaSample);
  }
  if (uLayerState.w > 2.5) {
    finalColor = paletteColor;
    return;
  }
  if (uLayerState.w > 1.5) {

    vec4 terrain = vec4(vec3(0.76), 1.0);
    if (uEffectFallbackBounds.z > 0.0 && uEffectFallbackBounds.w > 0.0) {
      vec2 fallbackUv = (vWorldPosition - uEffectFallbackBounds.xy) / uEffectFallbackBounds.zw;
      if (all(greaterThanEqual(fallbackUv, vec2(0.0))) && all(lessThanEqual(fallbackUv, vec2(1.0)))) {
        vec4 overview = texture(uEffectFallbackTexture, fallbackUv);
        terrain = overview + terrain * (1.0 - overview.a);
      }
    }
    vec2 uv = (vWorldPosition - uEffectWorldOrigin) / max(uEffectWorldSize, vec2(1.0));
    if (all(greaterThanEqual(uv, vec2(0.0))) && all(lessThanEqual(uv, vec2(1.0)))) {
      vec4 detail = texture(uEffectTexture, uv);
      terrain = detail + terrain * (1.0 - detail.a);
    }
    finalColor = terrain * paletteColor.a;
    return;
  }
  if (uLayerState.w > 0.5) {
    vec2 soft = uScreenPixelUv * 7.0;
    vec2 wide = uScreenPixelUv * 15.0;
    vec4 fogColor = paletteColor * 0.24;
    fogColor += samplePaletteAt(clampedUv + vec2(soft.x, 0.0)) * 0.09;
    fogColor += samplePaletteAt(clampedUv - vec2(soft.x, 0.0)) * 0.09;
    fogColor += samplePaletteAt(clampedUv + vec2(0.0, soft.y)) * 0.09;
    fogColor += samplePaletteAt(clampedUv - vec2(0.0, soft.y)) * 0.09;
    fogColor += samplePaletteAt(clampedUv + wide) * 0.10;
    fogColor += samplePaletteAt(clampedUv - wide) * 0.10;
    fogColor += samplePaletteAt(clampedUv + vec2(wide.x, -wide.y)) * 0.10;
    fogColor += samplePaletteAt(clampedUv + vec2(-wide.x, wide.y)) * 0.10;
    vec2 fogUv = clamp(
      (vWorldPosition - uEffectWorldOrigin) / max(uEffectWorldSize, vec2(1.0))
        * uEffectUvTransform.xy
        + uEffectUvTransform.zw,
      vec2(0.0),
      vec2(1.0)
    );
    vec4 textureColor = texture(uEffectTexture, fogUv);
    float textureAlpha = clamp(textureColor.a * 1.55, 0.0, 1.0);
    float alpha = clamp(fogColor.a * textureAlpha, 0.0, 0.78);
    if (alpha <= 0.001) {
      finalColor = vec4(0.0);
      return;
    }
    vec3 straightColor = fogColor.a > 0.001
      ? fogColor.rgb / fogColor.a
      : vec3(0.72, 0.69, 0.61);
    vec3 textureRgb = textureColor.a > 0.001
      ? min(textureColor.rgb / textureColor.a, vec3(1.0))
      : vec3(0.0);
    finalColor = vec4(straightColor * textureRgb * alpha, alpha);
    return;
  }
  if (paletteColor.a <= 0.0 && selectionCoverage <= 0.0 && highlightCoverage <= 0.0) {
    finalColor = vec4(0.0);
    return;
  }
  vec4 baseColor = paletteColor;
  float highlightAlpha = highlightCoverage * uHighlightColor.a;
  vec3 highlightRgb = uHighlightColor.rgb * highlightAlpha;
  vec4 highlightedColor = vec4(
    highlightRgb + baseColor.rgb * (1.0 - highlightAlpha),
    highlightAlpha + baseColor.a * (1.0 - highlightAlpha)
  );
  float selectionAlpha = selectionCoverage * uSelectionColor.a;
  vec3 selectionRgb = uSelectionColor.rgb * selectionAlpha;
  finalColor = vec4(
    selectionRgb + highlightedColor.rgb * (1.0 - selectionAlpha),
    selectionAlpha + highlightedColor.a * (1.0 - selectionAlpha)
  );
}
`;
