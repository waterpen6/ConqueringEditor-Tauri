import type { AreaType, ViewportLayer } from "../types/contracts";

const MAGIC = "CEVP";
const VERSION = 6;
const HEADER_BYTES = 80;
const CHUNK_WORLD_SIZE = 512;
const MAX_PATCH_CELLS = 8_388_608;
const MAX_PATCH_BYTES = 64 * 1024 * 1024;
const MAX_PALETTE_ENTRIES = 32_768;
const MAX_CHUNKS = 4_096;
const MAX_LABELS = 100_000;
const KNOWN_FLAGS = 0b1111;

const layerBits: Array<[ViewportLayer, number]> = [
  ["areas", 1 << 0],
  ["boundaries", 1 << 1],
  ["anchors", 1 << 2],
  ["labels", 1 << 3]
];

export class ViewportPatchError extends Error {
  readonly code = "INVALID_VIEWPORT_PATCH";

  constructor(message: string) {
    super(message);
    this.name = "ViewportPatchError";
  }
}

export interface ViewportPoint {
  x: number;
  y: number;
}

export interface ViewportRect extends ViewportPoint {
  width: number;
  height: number;
}

export interface ViewportArea {
  id: number;
  name: string;
  rgba: number;
  terrain: "land" | "sea";
  visualTerrain?: "land" | "sea";
  movementCost?: number;
  unitCapacity?: number;
  attackBonus?: number | null;
  defenseBonus?: number | null;
  areaType: AreaType;
  usesGlobalColor: boolean;
  tax: number;
  industry: number;
  bounds: ViewportRect;
  anchors: {
    army: ViewportPoint;
    construction: ViewportPoint;
    installation: ViewportPoint;
  };
  adjacencyCount: number;
  flagRegions?: ViewportRect[];
}

export interface ViewportChunk {
  chunkX: number;
  chunkY: number;
  worldX: number;
  worldY: number;
  worldWidth: number;
  worldHeight: number;
  cellWidth: number;
  cellHeight: number;
  version: number;
  areaIds: Int16Array;
}

export interface ViewportLabel {
  id: string;
  text: string;
  fontFamily: string;
  position: ViewportPoint;
  fontSize: number;
  rgba: number;
  strokeRgba: number;
  strokeWidth: number;
  rotation: number;
  scaleX: number;
  scaleY: number;
  skewX: number;
  skewY: number;
  bend: number;
  opacity: number;
  align: "left" | "center" | "right";
  boundaryPlacement: "above" | "below" | "inherit";
  visible: boolean;
}

export interface ViewportPatch {
  operationId: string;
  revision: number;
  mapId: number;
  mapWidth: number;
  mapHeight: number;
  chunkSize: number;
  gridSize: 4 | 8;
  clip: { left: number; top: number; right: number; bottom: number };
  layers: ViewportLayer[];
  areas: Map<number, ViewportArea>;
  chunks: ViewportChunk[];
  labels: ViewportLabel[];
}

export interface ViewportPatchExpectation {
  operationId: string;
  revision: number;
  mapId: number;
  objectLayoutOnly?: boolean;
}

class BinaryReader {
  private readonly view: DataView;
  private readonly bytes: Uint8Array;
  private offset = 0;

  constructor(buffer: ArrayBuffer) {
    this.view = new DataView(buffer);
    this.bytes = new Uint8Array(buffer);
  }

  get position(): number {
    return this.offset;
  }

  get length(): number {
    return this.bytes.byteLength;
  }

  readU8(label: string): number {
    this.ensure(1, label);
    return this.view.getUint8(this.offset++);
  }

  readU16(label: string): number {
    this.ensure(2, label);
    const value = this.view.getUint16(this.offset, true);
    this.offset += 2;
    return value;
  }

  readAreaIds(count: number, knownAreas: Uint8Array, label: string): Int16Array {
    this.ensure(count * 2, label);
    const values = new Int16Array(count);
    for (let index = 0; index < count; index += 1) {
      const id = this.view.getInt16(this.offset + index * 2, true);
      if (id < -1 || (id >= 0 && knownAreas[id] !== 1)) {
        throw new ViewportPatchError(`${label} 包含非法或未声明的地块 ID ${id}`);
      }
      values[index] = id;
    }
    this.offset += count * 2;
    return values;
  }

  readI32(label: string): number {
    this.ensure(4, label);
    const value = this.view.getInt32(this.offset, true);
    this.offset += 4;
    return value;
  }

  readU32(label: string): number {
    this.ensure(4, label);
    const value = this.view.getUint32(this.offset, true);
    this.offset += 4;
    return value;
  }

  readU64(label: string): number {
    this.ensure(8, label);
    const value = this.view.getBigUint64(this.offset, true);
    this.offset += 8;
    if (value > BigInt(Number.MAX_SAFE_INTEGER)) {
      throw new ViewportPatchError(`${label} 超出 JavaScript 安全整数范围`);
    }
    return Number(value);
  }

  readF32(label: string): number {
    this.ensure(4, label);
    const value = this.view.getFloat32(this.offset, true);
    this.offset += 4;
    if (!Number.isFinite(value)) {
      throw new ViewportPatchError(`${label} 不是有限数`);
    }
    return value;
  }

  readAscii(length: number, label: string): string {
    const bytes = this.readBytes(length, label);
    if (!bytes.every((byte) => byte <= 0x7f)) {
      throw new ViewportPatchError(`${label} 不是 ASCII`);
    }
    return String.fromCharCode(...bytes);
  }

  readUtf8(length: number, label: string): string {
    const bytes = this.readBytes(length, label);
    try {
      return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
    } catch {
      throw new ViewportPatchError(`${label} 不是合法 UTF-8`);
    }
  }

  ensureEnd(): void {
    if (this.offset !== this.bytes.byteLength) {
      throw new ViewportPatchError(`补丁末尾存在 ${this.bytes.byteLength - this.offset} 个未声明字节`);
    }
  }

  private readBytes(length: number, label: string): Uint8Array {
    this.ensure(length, label);
    const value = this.bytes.subarray(this.offset, this.offset + length);
    this.offset += length;
    return value;
  }

  private ensure(length: number, label: string): void {
    if (!Number.isSafeInteger(length) || length < 0 || this.offset + length > this.bytes.byteLength) {
      throw new ViewportPatchError(`${label} 被截断`);
    }
  }
}

export function decodeViewportPatch(
  buffer: ArrayBuffer,
  expected: ViewportPatchExpectation
): ViewportPatch {
  if (buffer.byteLength < HEADER_BYTES) {
    throw new ViewportPatchError("视口补丁短于固定头");
  }
  const reader = new BinaryReader(buffer);
  if (reader.readAscii(4, "magic") !== MAGIC) {
    throw new ViewportPatchError("视口补丁 magic 不匹配");
  }
  const version = reader.readU16("version");
  if (version !== VERSION && version !== 5 && version !== 4 && version !== 3 && version !== 2) {
    throw new ViewportPatchError("不支持的视口补丁版本");
  }
  if (reader.readU16("headerBytes") !== HEADER_BYTES) {
    throw new ViewportPatchError("视口补丁固定头长度不匹配");
  }
  const flags = reader.readU32("flags");
  if (flags === 0 || (flags & ~KNOWN_FLAGS) !== 0) {
    throw new ViewportPatchError("视口补丁包含未知图层标志");
  }
  if (reader.readU32("headerReserved") !== 0) {
    throw new ViewportPatchError("视口补丁头保留字段必须为零");
  }
  const revision = reader.readU64("revision");
  const mapId = reader.readU32("mapId");
  const mapWidth = reader.readU32("mapWidth");
  const mapHeight = reader.readU32("mapHeight");
  const chunkSize = reader.readU16("chunkSize");
  const gridSize = reader.readU16("gridSize");
  const clip = {
    left: reader.readU32("clipLeft"),
    top: reader.readU32("clipTop"),
    right: reader.readU32("clipRight"),
    bottom: reader.readU32("clipBottom")
  };
  const paletteCount = reader.readU32("paletteCount");
  const chunkCount = reader.readU32("chunkCount");
  const labelCount = reader.readU32("labelCount");
  const totalCellCount = reader.readU32("totalCellCount");
  const operationIdLength = reader.readU16("operationIdLength");
  if (reader.readU16("payloadReserved") !== 0) {
    throw new ViewportPatchError("视口补丁负载保留字段必须为零");
  }
  const payloadLength = reader.readU32("payloadLength");

  if (reader.position !== HEADER_BYTES || payloadLength !== reader.length - HEADER_BYTES) {
    throw new ViewportPatchError("视口补丁负载长度与实际字节数不一致");
  }
  if (payloadLength > MAX_PATCH_BYTES) {
    throw new ViewportPatchError("视口补丁负载超过客户端安全上限");
  }
  if (mapWidth === 0 || mapHeight === 0 || chunkSize !== CHUNK_WORLD_SIZE) {
    throw new ViewportPatchError("视口补丁地图或分块尺寸无效");
  }
  if ((gridSize !== 4 && gridSize !== 8) || mapWidth % gridSize !== 0 || mapHeight % gridSize !== 0) {
    throw new ViewportPatchError("视口补丁网格尺寸无效");
  }
  const emptyClip = clip.left === 0 && clip.top === 0 && clip.right === 0 && clip.bottom === 0;
  if (
    !emptyClip &&
    (clip.left >= clip.right ||
      clip.top >= clip.bottom ||
      clip.right > mapWidth ||
      clip.bottom > mapHeight)
  ) {
    throw new ViewportPatchError("视口补丁裁剪边界无效");
  }
  if (paletteCount > MAX_PALETTE_ENTRIES || chunkCount > MAX_CHUNKS || labelCount > MAX_LABELS) {
    throw new ViewportPatchError("视口补丁记录数量超出客户端安全上限");
  }
  if (totalCellCount > MAX_PATCH_CELLS || operationIdLength === 0 || operationIdLength > 72) {
    throw new ViewportPatchError("视口补丁网格数量或操作 ID 长度无效");
  }
  if (expected.objectLayoutOnly) {
    if (flags !== 4 || chunkCount !== 0 || labelCount !== 0 || totalCellCount !== 0
      || clip.left !== 0 || clip.top !== 0 || clip.right !== mapWidth || clip.bottom !== mapHeight) {
      throw new ViewportPatchError('全图微调数据的范围或记录类型无效');
    }
  } else if (
    (emptyClip && (paletteCount !== 0 || chunkCount !== 0 || labelCount !== 0 || totalCellCount !== 0)) ||
    (!emptyClip && chunkCount === 0)
  ) {
    throw new ViewportPatchError("视口补丁裁剪范围与记录数量不一致");
  }

  const operationId = reader.readAscii(operationIdLength, "operationId");
  if (!/^[A-Za-z0-9_-]+$/.test(operationId)) {
    throw new ViewportPatchError("视口补丁操作 ID 格式无效");
  }
  if (
    operationId !== expected.operationId ||
    revision !== expected.revision ||
    mapId !== expected.mapId
  ) {
    throw new ViewportPatchError("视口补丁身份与当前请求不一致");
  }

  const areas = new Map<number, ViewportArea>();
  const knownAreas = new Uint8Array(MAX_PALETTE_ENTRIES);
  for (let index = 0; index < paletteCount; index += 1) {
    const area = decodeArea(reader, index, version, mapWidth, mapHeight);
    if (areas.has(area.id)) {
      throw new ViewportPatchError(`地块调色板重复声明 ${area.id}`);
    }
    areas.set(area.id, area);
    knownAreas[area.id] = 1;
  }

  const chunks: ViewportChunk[] = [];
  const chunkKeys = new Set<string>();
  let decodedCellCount = 0;
  for (let index = 0; index < chunkCount; index += 1) {
    const chunk = decodeChunk(reader, {
      index,
      revision,
      mapWidth,
      mapHeight,
      chunkSize,
      gridSize: gridSize as 4 | 8,
      knownAreas
    });
    const key = `${chunk.chunkX}:${chunk.chunkY}`;
    if (chunkKeys.has(key)) {
      throw new ViewportPatchError(`分块 ${key} 重复声明`);
    }
    chunkKeys.add(key);
    decodedCellCount += chunk.areaIds.length;
    if (decodedCellCount > MAX_PATCH_CELLS) {
      throw new ViewportPatchError("解码后的视口网格超过客户端安全上限");
    }
    chunks.push(chunk);
  }
  if (decodedCellCount !== totalCellCount) {
    throw new ViewportPatchError("视口补丁网格总数与分块数据不一致");
  }

  const labels: ViewportLabel[] = [];
  const labelIds = new Set<string>();
  for (let index = 0; index < labelCount; index += 1) {
    const label = decodeLabel(reader, index);
    if (labelIds.has(label.id)) {
      throw new ViewportPatchError(`标签 ${label.id} 重复声明`);
    }
    labelIds.add(label.id);
    labels.push(label);
  }
  if (labels.length > 0 && (flags & (1 << 3)) === 0) {
    throw new ViewportPatchError("补丁包含标签记录但未声明标签图层");
  }
  reader.ensureEnd();

  return {
    operationId,
    revision,
    mapId,
    mapWidth,
    mapHeight,
    chunkSize,
    gridSize: gridSize as 4 | 8,
    clip,
    layers: layerBits.filter(([, bit]) => (flags & bit) !== 0).map(([layer]) => layer),
    areas,
    chunks,
    labels
  };
}

function decodeArea(reader: BinaryReader, index: number, version: number, mapWidth: number, mapHeight: number): ViewportArea {
  const id = reader.readI32(`palette[${index}].id`);
  if (id < 0 || id >= MAX_PALETTE_ENTRIES) {
    throw new ViewportPatchError(`palette[${index}].id 超出地块编号范围`);
  }
  const rgba = reader.readU32(`palette[${index}].rgba`);
  const terrainValue = reader.readU8(`palette[${index}].terrain`);
  const typeValue = reader.readU8(`palette[${index}].areaType`);
  const flags = reader.readU16(`palette[${index}].flags`);
  if (terrainValue > 1 || typeValue > 4 || (flags & ~(version >= 5 ? 4095 : version >= 4 ? 1023 : 1)) !== 0
    || (version >= 4 && ((flags >> 3) & 127) > 98)
    || ((flags & 4) !== 0 && (flags & 2) === 0)) {
    throw new ViewportPatchError(`palette[${index}] 的枚举或标志无效`);
  }
  const tax = reader.readI32(`palette[${index}].tax`);
  const industry = reader.readI32(`palette[${index}].industry`);
  const readBonus = (stat: string): number | null => {
    if (version < 6) return null;
    const value = reader.readI32(`palette[${index}].${stat}`);
    if (value === -2147483648) return null;
    if (value < -99 || value > 99) throw new ViewportPatchError(`palette[${index}].${stat} 超出范围`);
    return value;
  };
  const attackBonus = readBonus("attackBonus"), defenseBonus = readBonus("defenseBonus");
  const bounds = readRect(reader, `palette[${index}].bounds`);
  if (bounds.width <= 0 || bounds.height <= 0) {
    throw new ViewportPatchError(`palette[${index}].bounds 尺寸必须为正数`);
  }
  const anchors = {
    army: readPoint(reader, `palette[${index}].anchors.army`),
    construction: readPoint(reader, `palette[${index}].anchors.construction`),
    installation: readPoint(reader, `palette[${index}].anchors.installation`)
  };
  const adjacencyCount = reader.readU16(`palette[${index}].adjacencyCount`);
  const nameLength = reader.readU16(`palette[${index}].nameLength`);
  const name = reader.readUtf8(nameLength, `palette[${index}].name`);
  if (!name) {
    throw new ViewportPatchError(`palette[${index}].name 不能为空`);
  }
  let flagRegions: ViewportRect[] | undefined;
  if (version >= 3) {
    const count = reader.readU16(`palette[${index}].flagRegionCount`);
    if (count > 32) throw new ViewportPatchError("旗帜安全区域数量超出上限");
    flagRegions = [];
    for (let i = 0; i < count; ++i) {
      const rect = readRect(reader, `palette[${index}].flagRegions[${i}]`);
      if (rect.x < 0 || rect.y < 0 || rect.width <= 0 || rect.height <= 0
        || rect.x + rect.width > mapWidth || rect.y + rect.height > mapHeight)
        throw new ViewportPatchError("旗帜安全区域超出地图范围");
      flagRegions.push(rect);
    }
  }
  const areaTypes: ViewportArea["areaType"][] = [
    "normal",
    "capital",
    "port",
    "large city",
    "normal city"
  ];
  return {
    id,
    name,
    rgba,
    terrain: terrainValue === 0 ? "land" : "sea",
    ...((flags & 2) !== 0 ? { visualTerrain: (flags & 4) !== 0 ? "sea" as const : "land" as const } : {}),
    movementCost: version >= 4 ? ((flags >> 3) & 127) + 1 : 1,
    unitCapacity: version >= 5 ? ((flags >> 10) & 3) + 1 : 4,
    attackBonus, defenseBonus,
    areaType: areaTypes[typeValue]!,
    usesGlobalColor: (flags & 1) !== 0,
    tax,
    industry,
    bounds,
    anchors,
    adjacencyCount,
    ...(flagRegions ? { flagRegions } : {})
  };
}

interface ChunkContext {
  index: number;
  revision: number;
  mapWidth: number;
  mapHeight: number;
  chunkSize: number;
  gridSize: 4 | 8;
  knownAreas: Uint8Array;
}

function decodeChunk(reader: BinaryReader, context: ChunkContext): ViewportChunk {
  const prefix = `chunks[${context.index}]`;
  const chunkX = reader.readI32(`${prefix}.chunkX`);
  const chunkY = reader.readI32(`${prefix}.chunkY`);
  const worldX = reader.readU32(`${prefix}.worldX`);
  const worldY = reader.readU32(`${prefix}.worldY`);
  const worldWidth = reader.readU16(`${prefix}.worldWidth`);
  const worldHeight = reader.readU16(`${prefix}.worldHeight`);
  const cellWidth = reader.readU16(`${prefix}.cellWidth`);
  const cellHeight = reader.readU16(`${prefix}.cellHeight`);
  const version = reader.readU64(`${prefix}.version`);
  const byteLength = reader.readU32(`${prefix}.byteLength`);
  const reserved = reader.readU32(`${prefix}.reserved`);

  if (chunkX < 0 || chunkY < 0 || reserved !== 0 || version > context.revision) {
    throw new ViewportPatchError(`${prefix} 的坐标、version 或保留字段无效`);
  }
  if (worldX !== chunkX * context.chunkSize || worldY !== chunkY * context.chunkSize) {
    throw new ViewportPatchError(`${prefix} 的世界坐标与分块坐标不一致`);
  }
  const expectedWidth = Math.min(context.chunkSize, context.mapWidth - worldX);
  const expectedHeight = Math.min(context.chunkSize, context.mapHeight - worldY);
  if (
    worldX >= context.mapWidth ||
    worldY >= context.mapHeight ||
    worldWidth !== expectedWidth ||
    worldHeight !== expectedHeight ||
    cellWidth * context.gridSize !== worldWidth ||
    cellHeight * context.gridSize !== worldHeight
  ) {
    throw new ViewportPatchError(`${prefix} 的世界尺寸或网格尺寸无效`);
  }
  const cellCount = cellWidth * cellHeight;
  if (byteLength !== cellCount * 2) {
    throw new ViewportPatchError(`${prefix} 的地块 ID 长度无效`);
  }
  const areaIds = reader.readAreaIds(cellCount, context.knownAreas, `${prefix}.areaIds`);
  return {
    chunkX,
    chunkY,
    worldX,
    worldY,
    worldWidth,
    worldHeight,
    cellWidth,
    cellHeight,
    version,
    areaIds
  };
}

function decodeLabel(reader: BinaryReader, index: number): ViewportLabel {
  const prefix = `labels[${index}]`;
  const position = readPoint(reader, `${prefix}.position`);
  const fontSize = reader.readF32(`${prefix}.fontSize`);
  const rgba = reader.readU32(`${prefix}.rgba`);
  const strokeRgba = reader.readU32(`${prefix}.strokeRgba`);
  const strokeWidth = reader.readF32(`${prefix}.strokeWidth`);
  const rotation = reader.readF32(`${prefix}.rotation`);
  const scaleX = reader.readF32(`${prefix}.scaleX`);
  const scaleY = reader.readF32(`${prefix}.scaleY`);
  const skewX = reader.readF32(`${prefix}.skewX`);
  const skewY = reader.readF32(`${prefix}.skewY`);
  const bend = reader.readF32(`${prefix}.bend`);
  const opacity = reader.readF32(`${prefix}.opacity`);
  const alignValue = reader.readU8(`${prefix}.align`);
  const placementValue = reader.readU8(`${prefix}.boundaryPlacement`);
  const flags = reader.readU16(`${prefix}.flags`);
  const idLength = reader.readU16(`${prefix}.idLength`);
  const textLength = reader.readU16(`${prefix}.textLength`);
  const fontFamilyLength = reader.readU16(`${prefix}.fontFamilyLength`);
  const reserved = reader.readU16(`${prefix}.reserved`);
  if (
    fontSize <= 0 ||
    strokeWidth < 0 ||
    scaleX <= 0 ||
    scaleY <= 0 ||
    opacity < 0 ||
    opacity > 1 ||
    alignValue > 2 ||
    placementValue > 2 ||
    (flags & ~1) !== 0 ||
    reserved !== 0
  ) {
    throw new ViewportPatchError(`${prefix} 的样式、枚举或保留字段无效`);
  }
  const id = reader.readUtf8(idLength, `${prefix}.id`);
  const text = reader.readUtf8(textLength, `${prefix}.text`);
  const fontFamily = reader.readUtf8(fontFamilyLength, `${prefix}.fontFamily`);
  if (!id || !fontFamily) {
    throw new ViewportPatchError(`${prefix} 的 ID 或字体不能为空`);
  }
  const aligns: ViewportLabel["align"][] = ["left", "center", "right"];
  const placements: ViewportLabel["boundaryPlacement"][] = ["above", "below", "inherit"];
  return {
    id,
    text,
    fontFamily,
    position,
    fontSize,
    rgba,
    strokeRgba,
    strokeWidth,
    rotation,
    scaleX,
    scaleY,
    skewX,
    skewY,
    bend,
    opacity,
    align: aligns[alignValue]!,
    boundaryPlacement: placements[placementValue]!,
    visible: (flags & 1) !== 0
  };
}

function readPoint(reader: BinaryReader, prefix: string): ViewportPoint {
  return {
    x: reader.readF32(`${prefix}.x`),
    y: reader.readF32(`${prefix}.y`)
  };
}

function readRect(reader: BinaryReader, prefix: string): ViewportRect {
  return {
    ...readPoint(reader, prefix),
    width: reader.readF32(`${prefix}.width`),
    height: reader.readF32(`${prefix}.height`)
  };
}

export function packedRgbaToCss(rgba: number): string {
  const red = (rgba >>> 24) & 0xff;
  const green = (rgba >>> 16) & 0xff;
  const blue = (rgba >>> 8) & 0xff;
  const alpha = (rgba & 0xff) / 255;
  return `rgba(${red}, ${green}, ${blue}, ${alpha.toFixed(3)})`;
}

export function packedRgbaToHexString(rgba: number): string {
  const value = rgba.toString(16).padStart(8, "0").toUpperCase();
  return value.endsWith("FF") ? `#${value.slice(0, 6)}` : `#${value}`;
}

export function packedRgbaToHex(rgba: number): number {
  return (rgba >>> 8) & 0xffffff;
}
