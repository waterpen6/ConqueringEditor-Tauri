import type { CanonicalArmyDefinition } from '../../types/contracts';
import { sameRuntimeArmyType } from './model';



export function armyRuntimeDefaults(definition: CanonicalArmyDefinition): Record<string, string | number> {
  const is = (type: string) => sameRuntimeArmyType(definition.armyType, type);
  const navy = ['destroyer', 'cruiser', 'battleship', 'aircraftcarrier'].some(is);
  const rocket = is('rocket');
  const targeting = definition.attributes.targeting || (rocket ? 'range' : is('aircraftcarrier') ? 'airstrike' : 'adjacent');
  const range = rocket ? 2 : 1;
  const defaultAttackClass = rocket ? 'rocket' : is('artillery') ? 'artillery' : 'direct';
  const attackClass = definition.attributes.attackclass || defaultAttackClass;
  const counterclasses = attackClass !== defaultAttackClass
    ? ({ direct: 'direct', artillery: 'direct,artillery', rocket: 'rocket', air: 'air' }[attackClass]
      ?? (rocket ? 'rocket' : navy || is('artillery') || is('heavytank') ? 'direct,artillery' : 'direct'))
    : rocket ? 'rocket' : navy || is('artillery') || is('heavytank') ? 'direct,artillery' : 'direct';
  return {
    domain: navy ? 'navy' : 'land', targeting, attackclass: defaultAttackClass, counterclasses,
    minrange: targeting === 'adjacent' ? 1 : range,
    maxrange: targeting === 'adjacent' ? 1 : Math.max(range, Number(definition.attributes.minrange) || range),
    attackcost: 1, productioncitylevel: 1, productionindustrylevel: 1,
    combatradius: 0, radiuspertech: 0, radiusmedalbonus: 0, maxcombatradius: 0,
    constructiondamagechance: is('battleship') ? 30 : 0,
    attackmultiplier: is('panzer') ? 1.3 : 1, receiveddamagemultiplier: is('infantry') ? 1.3 : 1,
    radardamagemultiplier: rocket ? 0.5 : 1, splashfalloff: Number(definition.attributes.stacksplashfalloff) || 0,
    adjacentsplashpercent: 0, retainmoveonkill: is('tank') || is('heavytank') ? '1' : '0',
    fortsecondattack: navy ? '1' : '0', canoccupy: is('artillery') || rocket ? '0' : '1',
    entrenchmentstop: is('infantry') || is('panzer') ? '1' : '0',
    airunit: definition.attributes.airforce || '0', transportunit: '0',
    sailor: '0', sailorwaterattackbonus: 25, mobileretreat: '0', crosscountry: '0'
  };
}
