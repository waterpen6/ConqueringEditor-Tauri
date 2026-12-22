import {
  resolveArmyVisualTarget,
  resolveCountryFlagVisual
} from "../features/country-visuals/model";
import { buildMapFlagSprites, resolveMapFlagPole } from './map-flag-sprites';
import { countryRuntimeResourceKey } from "../features/countries/model";
import {
  buildArmyDefinitionIndex,
  resolveIndexedArmyDefinition
} from "../features/armies/model";
import type { ViewportArea, ViewportPatch, ViewportPoint } from "../services/viewport-patch";
import { scenarioArmyBaseHex } from "./scenario-visuals";
import { createFixedMapObjectLayout } from './fixed-map-object-layout';
import type { FixedObjectPlacement } from './fixed-map-object-packing';
import { tuneMapScene, unionRects, type MapTuningTarget } from './map-object-tuning';
import { spriteBounds } from './flag-placement';
import type { ViewportOverlayMarker } from "./viewport-overlays";
import {
  buildFogOfWarRenderState,
  type FogOfWarRenderState
} from "./fog-of-war";
import type {
  CanonicalArmyDefinition,
  CanonicalArmyDefinitionCatalog,
  CanonicalCountryVisualAtlas,
  CanonicalFogOfWarOverride,
  CanonicalMapObjectScaleProject,
  CanonicalScenario,
  CanonicalScenarioArmy,
  ScenarioAreaEnableState
} from "../types/contracts";

export type GameObjectAnchor = "army" | "construction" | "installation";

export interface GameSpriteCrop {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

export interface GameObjectArmyHitTarget {
  readonly kind: "army";
  readonly areaId: number;
  readonly armyInstanceId: string;
}

export interface GameSpriteCommand {
  readonly id: string;
  readonly atlasDescriptorFile: string;
  readonly spriteName: string;
  readonly position: ViewportPoint;
  readonly offsetX: number;
  readonly offsetY: number;
  readonly scaleX: number;
  readonly scaleY: number;
  readonly tint: number;
  readonly alpha: number;
  readonly zIndex: number;
  readonly crop?: GameSpriteCrop;
  readonly hitTarget?: GameObjectArmyHitTarget;
}

export interface GameTextCommand {
  readonly id: string;
  readonly text: string;
  readonly position: ViewportPoint;
  readonly offsetX: number;
  readonly offsetY: number;
  readonly fill: number;
  readonly stroke: number;
  readonly fontSize: number;
  readonly zIndex: number;
}

export interface GameSceneRenderPlan {
  readonly tuningTargets?: readonly MapTuningTarget[];
  readonly sprites: readonly GameSpriteCommand[];
  readonly texts: readonly GameTextCommand[];
  readonly fogOfWar: FogOfWarRenderState | null;
  readonly buildingPositions?: ReadonlyMap<string, FixedObjectPlacement>;
}

export interface ViewportGameScene {
  readonly hiddenObjectKinds?: readonly import('./map-object-tuning').MapTuningCategory[];
  readonly layoutNamespace?: string;
  readonly objectLayoutRevision?: number;
  readonly scenarioIdentity?: string;
  readonly resourceBuildingAreaIds?: ReadonlySet<number>;
  readonly resourceBuildingMarkers?: readonly ViewportOverlayMarker[];
  readonly resourceBuildingIds?: readonly string[];
  readonly visualResourceError?: string;
  readonly visualResourcesPending?: boolean;
  readonly areaProperties?: Readonly<Record<number, Pick<ViewportArea, "terrain" | "areaType">>>;
  readonly terrainOverrides?: Readonly<Record<number, import('../types/contracts').AreaTerrain>>;
  readonly passageDisplay?: import('../features/maps/area-passage').AreaPassageDisplay | null;
  readonly objectAtlas: CanonicalCountryVisualAtlas | null;
  readonly flagAtlas?: CanonicalCountryVisualAtlas | null;
  readonly mapObjectScale: CanonicalMapObjectScaleProject | null;
  readonly scenario?: CanonicalScenario | null;
  readonly areaEnableState?: ScenarioAreaEnableState | null;
  readonly adjacency?: Readonly<Record<string, readonly number[]>> | null;
  readonly armyDefinitions?: CanonicalArmyDefinitionCatalog | null;
  readonly fogOfWar?: CanonicalFogOfWarOverride | null;
  readonly viewerCountryId?: string | null;
}

const NAVY_TYPES = new Set(["destroyer", "cruiser", "battleship", "aircraftcarrier"]);
const ARMY_VERTICAL_OFFSETS = [10, 13, 15, 17] as const;

export async function prepareGameSceneLayout(patch: ViewportPatch, scene: ViewportGameScene | null | undefined, signal?: AbortSignal): Promise<void> {
  const atlas = scene?.objectAtlas ?? scene?.flagAtlas;
  if (!scene || !atlas) return;
  const areas = [...patch.areas.values()];
  await createSceneLayout(scene, atlas).prepare(areas, signal);
}

function createSceneLayout(scene: ViewportGameScene, atlas: CanonicalCountryVisualAtlas) {
  return createFixedMapObjectLayout(atlas, normalizedScale(scene.mapObjectScale?.armyScalePercent),
    normalizedScale(scene.mapObjectScale?.constructionScalePercent ?? scene.mapObjectScale?.buildingScalePercent),
    normalizedScale(scene.mapObjectScale?.buildingScalePercent), normalizedScale(scene.mapObjectScale?.flagScalePercent),
    [...(scene.resourceBuildingIds ?? [])].sort(), scene.armyDefinitions, scene.layoutNamespace);
}

export function buildGameSceneRenderPlan(
  patch: ViewportPatch,
  scene: ViewportGameScene | null | undefined,
  cachedFogOfWar?: FogOfWarRenderState | null
): GameSceneRenderPlan {
  if (!scene) return { sprites: [], texts: [], fogOfWar: null };
  const sprites: GameSpriteCommand[] = [];
  const texts: GameTextCommand[] = [];
  const tuningTargets: MapTuningTarget[] = [];
  const scenario = scene.scenario;
  const fogOfWar = cachedFogOfWar === undefined ? buildFogOfWarRenderState(patch, scene) : cachedFogOfWar;
  const countries = new Map(scenario?.countries.map((country) => [country.id, country]) ?? []);
  const armyDefinitions = buildArmyDefinitionIndex(scene.armyDefinitions);
  const buildingScale = normalizedScale(scene.mapObjectScale?.buildingScalePercent);
  const constructionScale = normalizedScale(
    scene.mapObjectScale?.constructionScalePercent
      ?? scene.mapObjectScale?.buildingScalePercent
  );
  const armyScale = normalizedScale(scene.mapObjectScale?.armyScalePercent);
  const flagScale = normalizedScale(scene.mapObjectScale?.flagScalePercent);
  const atlas = scene.objectAtlas ?? scene.flagAtlas;
  if (!atlas) return { sprites, texts, fogOfWar };
  const resourceMarkerAreas = new Set(scene.resourceBuildingMarkers?.map(marker => marker.areaId) ?? []);
  const buildingPositions = new Map<string, FixedObjectPlacement>();
  const layoutForArea = createSceneLayout(scene, atlas);
  const flagPole = resolveMapFlagPole([atlas, scene.flagAtlas]);
  const countryFlags = new Map([...countries.values()].map(country => {
    const key = countryRuntimeResourceKey(country);
    const flag = (atlas && (resolveCountryFlagVisual([atlas], key) ?? resolveCountryFlagVisual([atlas], country.id)))
      || (scene.flagAtlas && (resolveCountryFlagVisual([scene.flagAtlas], key) ?? resolveCountryFlagVisual([scene.flagAtlas], country.id)));
    return [country.id, flag] as const;
  }));
  const orderedAreas = [...patch.areas.values()].sort((a, b) => a.id - b.id);
  const armyLayer = (orderedAreas.at(-1)?.id ?? 0) * 100 + 100;
  for (const area of orderedAreas) {
    if (scene.areaEnableState?.enabledAreas[area.id] === false) continue;
    let anchors: ReturnType<typeof layoutForArea> | undefined;
    const layout = () => anchors ??= layoutForArea(area);
    if (scene.resourceBuildingAreaIds?.has(area.id) || resourceMarkerAreas.has(area.id)) {
      for (const [id, position] of layout().resources) buildingPositions.set(`resource-${area.id}-${id}`, position);
    }
    const areaState = scenario?.areas[String(area.id)];
    const country = areaState?.countryId ? countries.get(areaState.countryId) : undefined;
    const areaZIndex = area.id * 100;
    if (country && !fogOfWar?.foggedAreaIds.has(area.id)) {
      const flag = countryFlags.get(country.id);
      if (flag && (!scene.mapObjectScale?.flagsOnlyWithArmies || (areaState?.armies.length ?? 0) > 0)) {
        const key = `area:${patch.mapId}:${area.id}:flag`, typeKey = `type:${flag.sprite.name}:flag`;
        const tuning = scene.mapObjectScale?.placements?.[key] ?? scene.mapObjectScale?.placements?.[typeKey];
        const position = tuning ? {
          x: area.anchors.construction.x + tuning.x,
          y: area.anchors.construction.y + tuning.y
        } : layout().flag;
        const scale = tuning ? flagScale : flagScale * (layout().flag.scale ?? 1);
        const flagSprites = buildMapFlagSprites(spriteCommand(
          `flag-${area.id}`,
          flag.atlas.descriptorFile,
          flag.sprite.name,
          position,
          scale,
          -1
        ), flag, flagPole, position, scale);
        const rendered = flagSprites.map(sprite => tuning ? { ...sprite,
          offsetX: sprite.offsetX * tuning.scaleX, offsetY: sprite.offsetY * tuning.scaleY,
          scaleX: sprite.scaleX * tuning.scaleX, scaleY: sprite.scaleY * tuning.scaleY
        } : sprite);
        sprites.push(...rendered);
        const anchor = area.anchors.construction;
        const x = position.x - anchor.x, y = position.y - anchor.y;
        const transform = tuning ?? { x, y, originX: x, originY: y, scaleX: scale / flagScale, scaleY: scale / flagScale };
        tuningTargets.push({ key, typeKey, areaId: area.id, kind: 'flag', label: `旗帜 · #${area.id}`, anchor, transform,
          bounds: unionRects(rendered.map(sprite => {
            const frame = sprite.id === `flag-${area.id}` ? flag.sprite : flagPole!.sprite;
            const pixelScale = sprite.atlasDescriptorFile.toLowerCase().includes('_hd.') ? 0.5 : 1;
            return spriteBounds({ x: sprite.position.x + sprite.offsetX, y: sprite.position.y + sprite.offsetY },
              sprite.crop ? { ...frame, width: sprite.crop.width, height: sprite.crop.height } : frame,
              sprite.scaleX * pixelScale, sprite.scaleY * pixelScale);
          })) });
      }
    }
    const construction = areaState?.construction;
    let constructionRendered = scene.resourceBuildingAreaIds?.has(area.id) === true;
    if (!constructionRendered && scene.objectAtlas && construction && construction.kind !== "none") {
      const spriteName = constructionSprite(construction.kind, construction.level);
      if (spriteName) {
        sprites.push(spriteCommand(
          `construction-${area.id}`,
          scene.objectAtlas.descriptorFile,
          spriteName,
          layout().construction,
          constructionScale * (layout().construction.scale ?? 1),
          areaZIndex + 10
        ));
        constructionRendered = true;
      }
    }
    const properties = scene.areaProperties?.[area.id];
    if (scene.objectAtlas && (properties?.areaType ?? area.areaType) === "port" && !constructionRendered) {
      sprites.push(spriteCommand(
        `port-${area.id}`,
        scene.objectAtlas.descriptorFile,
        "buildmark_port.png",
        layout().construction,
        buildingScale * (layout().construction.scale ?? 1),
        areaZIndex + 11
      ));
    }
    if (scene.objectAtlas && areaState?.installation && areaState.installation !== "none") {
      sprites.push(spriteCommand(
        `installation-${area.id}`,
        scene.objectAtlas.descriptorFile,
        installationSprite(areaState.installation),
        layout().installation,
        buildingScale * (layout().installation.scale ?? 1),
        areaZIndex + 20
      ));
    }
    if (!scene.objectAtlas || !areaState || areaState.armies.length === 0) continue;
    if (!country) continue;
    if (fogOfWar?.foggedAreaIds.has(area.id)) continue;
    const army = areaState.armies[0]!;
    const definition = resolveIndexedArmyDefinition(
      armyDefinitions,
      [areaState.countryId, country?.name],
      army.unitType
    );
    const armyCount = Math.min(4, areaState.armies.length);
    appendArmyCommands({
      sprites,
      texts,
      areaId: area.id,
      atlas: scene.objectAtlas,
      army,
      definition,
      countryId: countryRuntimeResourceKey(country),
      countryColor: scenarioArmyBaseHex(country),
      sea: (properties?.terrain ?? scene.terrainOverrides?.[area.id] ?? area.terrain) === "sea",
      armyCount,
      position: layout().army,
      scale: armyScale * (layout().army.scale ?? 1),
      zIndex: armyLayer + areaZIndex + 40
    });
  }
  return tuneMapScene({ sprites, texts, fogOfWar, buildingPositions, tuningTargets }, patch, scene);
}

interface AppendArmyCommandsOptions {
  sprites: GameSpriteCommand[];
  texts: GameTextCommand[];
  areaId: number;
  atlas: CanonicalCountryVisualAtlas;
  army: CanonicalScenarioArmy;
  definition: CanonicalArmyDefinition | null;
  countryId: string;
  countryColor: number;
  sea: boolean;
  armyCount: number;
  position: ViewportPoint;
  scale: number;
  zIndex: number;
}

function appendArmyCommands(options: AppendArmyCommandsOptions): void {
  const { sprites, texts, army, definition, position, scale, zIndex } = options;
  const atlasDescriptorFile = options.atlas.descriptorFile;
  const verticalOffset = ARMY_VERTICAL_OFFSETS[options.armyCount - 1]! * scale;
  const hitTarget: GameObjectArmyHitTarget = {
    kind: "army",
    areaId: options.areaId,
    armyInstanceId: army.instanceId
  };
  sprites.push({
    ...spriteCommand(
      `army-base-${army.instanceId}`,
      atlasDescriptorFile,
      `unitbase_gray_${options.armyCount}.png`,
      position,
      scale,
      zIndex
    ),
    tint: options.countryColor,
    alpha: 0xe2 / 255,
    hitTarget
  });

  const navy = isNavyArmy(army.unitType, definition);
  const sailor = definition?.attributes.sailor === "1"
    && Number(definition?.attributes.airunit ?? definition?.attributes.airforce ?? 0) === 0;
  if (options.sea && !navy && !sailor) {
    sprites.push({
      ...spriteCommand(
        `army-${army.instanceId}`,
        atlasDescriptorFile,
        "transportship.png",
        position,
        scale,
        zIndex + 1
      ),
      offsetY: -verticalOffset,
      scaleX: (army.direction ?? 1) * scale,
      tint: armyRenderColor(army),
      hitTarget
    });
    const markPrefix = armySpritePrefix(definition?.armyType ?? army.unitType) ?? "soldier";
    sprites.push({
      ...spriteCommand(
        `army-carrier-base-${army.instanceId}`,
        atlasDescriptorFile,
        "mark_carriers_gray.png",
        position,
        scale,
        zIndex + 2
      ),
      offsetY: -20 * scale,
      tint: options.countryColor,
      alpha: 0xe2 / 255,
      hitTarget
    });
    const carrierMark = `mark_carriers_${markPrefix}.png`;
    if (hasSprite(options.atlas, carrierMark)) {
      sprites.push({
        ...spriteCommand(
          `army-carrier-mark-${army.instanceId}`,
          atlasDescriptorFile,
          carrierMark,
          position,
          scale,
          zIndex + 3
        ),
        offsetY: -20 * scale,
        hitTarget
      });
    }
  } else {
    const visual = resolveArmyVisualTarget(
      options.atlas,
      definition?.armyType ?? army.unitType,
      options.countryId,
      definition?.attributes.sprite
    );
    const spriteName = visual?.templateSpriteName ?? visual?.spriteName;
    if (spriteName && hasSprite(options.atlas, spriteName)) {
      sprites.push({
        ...spriteCommand(
          `army-${army.instanceId}`,
          atlasDescriptorFile,
          spriteName,
          position,
          scale,
          zIndex + 1
        ),
        offsetY: -verticalOffset,
        scaleX: (army.direction ?? 1) * scale,
        tint: armyRenderColor(army),
        hitTarget
      });
    }
  }

  const hp = normalizedStat(army.hp ?? army.strength ?? definition?.strength, 1);
  const maxHp = Math.max(hp, normalizedStat(army.maxHp ?? definition?.strength, hp));
  sprites.push({
    ...spriteCommand(
      `army-hpbar-${army.instanceId}`,
      atlasDescriptorFile,
      "hpbar.png",
      position,
      scale,
      zIndex + 10
    ),
    offsetX: -30 * scale,
    offsetY: -verticalOffset - 12 * scale
  });
  sprites.push({
    ...spriteCommand(
      `army-hp-${army.instanceId}`,
      atlasDescriptorFile,
      "hpbar_fill.png",
      position,
      scale,
      zIndex + 11
    ),
    offsetX: -11 * scale,
    offsetY: -verticalOffset - 4 * scale,
    scaleX: Math.max(0, Math.min(1, hp / maxHp)) * 33 * scale,
    tint: hpColor(hp, maxHp),
    crop: { x: 2, y: 0, width: 2, height: 6 }
  });
  const movement = normalizedStat(army.movement ?? definition?.movement, 0);
  const movementMark = movement <= 3
    ? movement > 0
      ? `hpbar_movementmark_${movement}.png`
      : "hpbar_movementmark_e.png"
    : null;
  if (movementMark && hasSprite(options.atlas, movementMark)) {
    sprites.push({
      ...spriteCommand(
        `army-movement-${army.instanceId}`,
        atlasDescriptorFile,
        movementMark,
        position,
        scale,
        zIndex + 12
      ),
      offsetX: -23 * scale,
      offsetY: -verticalOffset - 7 * scale
    });
  } else if (movement > 0) {
    texts.push({
      id: `army-movement-${army.instanceId}`,
      text: String(movement),
      position,
      offsetX: -20 * scale,
      offsetY: -verticalOffset - 2.5 * scale,
      fill: 0x55b8e8,
      stroke: 0x15384c,
      fontSize: 10 * scale,
      zIndex: zIndex + 12
    });
  }
  if (army.level > 0) {
    const level = Math.min(4, army.level);
    sprites.push({
      ...spriteCommand(
        `army-level-${army.instanceId}`,
        atlasDescriptorFile,
        `unitlevelmark_${level}.png`,
        position,
        scale,
        zIndex + 13
      ),
      offsetX: 8 * scale,
      offsetY: -verticalOffset - 8 * scale
    });
  }
  let cardOffset = 0;
  for (let card = 0; card < 3; card += 1) {
    if (((army.cards >> card) & 1) === 0) continue;
    sprites.push({
      ...spriteCommand(
        `army-card-${army.instanceId}-${card}`,
        atlasDescriptorFile,
        `cardmark_${card + 1}.png`,
        position,
        scale,
        zIndex + 14 + card
      ),
      offsetX: 26 * scale,
      offsetY: -verticalOffset - cardOffset
    });
    cardOffset += 15 * scale;
  }
}

function spriteCommand(
  id: string,
  atlasDescriptorFile: string,
  spriteName: string,
  position: ViewportPoint,
  scale: number,
  zIndex: number
): GameSpriteCommand {
  return {
    id,
    atlasDescriptorFile,
    spriteName,
    position,
    offsetX: 0,
    offsetY: 0,
    scaleX: scale,
    scaleY: scale,
    tint: 0xffffff,
    alpha: 1,
    zIndex
  };
}

function constructionSprite(kind: "city" | "industry" | "airport", level: number): string | null {
  if (kind === "airport") return "buildmark_airport.png";
  if (kind === "city") return `buildmark_city_${Math.min(4, Math.max(1, Math.round(level)))}.png`;
  if (kind === "industry") {
    return `buildmark_factory_${Math.min(3, Math.max(1, Math.round(level)))}.png`;
  }
  return null;
}

function installationSprite(
  kind: "fort" | "entrenchment" | "antiaircraft" | "radar"
): string {
  if (kind === "fort") return "buildmark_fortress.png";
  if (kind === "entrenchment") return "buildmark_wire.png";
  if (kind === "antiaircraft") return "buildmark_aagun.png";
  return "buildmark_radar.png";
}

function armySpritePrefix(armyType: string): string | null {
  const normalized = normalize(armyType).replace(/\s+/g, "");
  if (normalized === "infantry" || normalized === "步兵") return "soldier";
  if (normalized === "panzer" || normalized === "装甲车") return "panzer";
  if (normalized === "artillery" || normalized === "火炮") return "cannon";
  if (normalized === "rocket" || normalized === "rocketlauncher" || normalized === "火箭炮") {
    return "rocketlauncher";
  }
  if (normalized === "tank" || normalized === "坦克") return "tank";
  if (normalized === "heavytank" || normalized === "重型坦克") return "heavytank";
  if (normalized === "eliteinfantry" || normalized === "精英步兵") return "eliteinfantry";
  return null;
}

function isNavyArmy(armyType: string, definition: CanonicalArmyDefinition | null): boolean {
  const domain = definition?.attributes.domain?.trim().toLocaleLowerCase("en-US");
  if (domain === "land" || domain === "navy") return domain === "navy";
  return NAVY_TYPES.has(normalize(armyType).replace(/\s+/g, ""));
}

function hasSprite(atlas: CanonicalCountryVisualAtlas, spriteName: string): boolean {
  return atlas.sprites.some((sprite) => sprite.name === spriteName);
}

function normalizedScale(percent: number | undefined): number {
  if (!Number.isFinite(percent)) return 1;
  return Math.min(2, Math.max(0.25, percent! / 100));
}

function normalizedStat(value: number | null | undefined, fallback: number): number {
  return Number.isFinite(value) ? Math.max(0, Math.round(value!)) : fallback;
}

function armyRenderColor(army: CanonicalScenarioArmy): number {
  const active = army.active !== false;
  if (Number(army.morale) > 0) return active ? 0xffc66d : 0xcf9a58;
  if (Number(army.morale) < 0) return active ? 0x8fa5b8 : 0x6f7e88;
  return active ? 0xffffff : 0xb8b8b8;
}

function hpColor(hp: number, maxHp: number): number {
  const ratio = hp / Math.max(1, maxHp);
  if (ratio > 0.5) return 0x68bd63;
  if (ratio > 0.25) return 0xd7a648;
  return 0xb84646;
}

function normalize(value: string): string {
  return value.trim().toLocaleLowerCase("en-US");
}
