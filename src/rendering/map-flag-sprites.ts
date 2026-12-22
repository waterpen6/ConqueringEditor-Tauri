import type { CountryFlagVisualTarget } from '../features/country-visuals/model';
import type { CanonicalCountryVisualAtlas } from '../types/contracts';
import type { GameSpriteCommand, GameSpriteCrop } from './game-scene-render-plan';
import { FLAG_HEIGHT, FLAG_WIDTH, type FlagPoint } from './flag-placement';

export function resolveMapFlagPole(
  atlases: readonly (CanonicalCountryVisualAtlas | null | undefined)[]
): CountryFlagVisualTarget | null {
  const flags = atlases.flatMap(atlas => atlas?.sprites
    .filter(sprite => /^flag_.+\.png$/iu.test(sprite.name) && sprite.height > sprite.width)
    .map(sprite => ({ atlas, sprite })) ?? []);
  return flags.find(flag => flag.sprite.name.toLowerCase() === 'flag_cn.png') ?? flags[0] ?? null;
}

export function buildMapFlagSprites(
  command: GameSpriteCommand, flag: CountryFlagVisualTarget, pole: CountryFlagVisualTarget | null,
  position: FlagPoint, scale: number
): GameSpriteCommand[] {
  const fullCrop = (target: CountryFlagVisualTarget): GameSpriteCrop => ({
    x: 0, y: 0, width: target.sprite.width, height: target.sprite.height
  });
  const part = (suffix: string, target: CountryFlagVisualTarget, crop: GameSpriteCrop,
    x: number, y: number, width: number, height: number): GameSpriteCommand => {
    const pixelScale = target.atlas.descriptorFile.toLowerCase().includes('_hd.') ? 0.5 : 1;
    const scaleX = scale * width / (crop.width * pixelScale);
    const scaleY = scale * height / (crop.height * pixelScale);
    return {
      ...command, id: `${command.id}${suffix}`, position,
      atlasDescriptorFile: target.atlas.descriptorFile, spriteName: target.sprite.name, crop,
      offsetX: (x - FLAG_WIDTH / 2) * scale + target.sprite.referenceX * pixelScale * scaleX,
      offsetY: (y - FLAG_HEIGHT) * scale + target.sprite.referenceY * pixelScale * scaleY,
      scaleX, scaleY
    };
  };
  if (flag.sprite.width < flag.sprite.height) {
    return [part('', flag, fullCrop(flag), 0, 0, FLAG_WIDTH, FLAG_HEIGHT)];
  }
  const sprites: GameSpriteCommand[] = [];
  if (pole) {
    const { width, height } = pole.sprite;
    sprites.push(part('-pole', pole, { x: 0, y: 0, width: width * 22 / 65, height },
      0, 0, 11, FLAG_HEIGHT));
    sprites.push(part('-shadow', pole, { x: width * 22 / 65, y: height * 50 / 115,
      width: width * 43 / 65, height: height * 65 / 115 }, 11, 25, FLAG_WIDTH - 11, FLAG_HEIGHT - 25));
  }
  sprites.push(part('', flag, fullCrop(flag), 10.5, 9, 22, 22 * flag.sprite.height / flag.sprite.width));
  return sprites;
}
