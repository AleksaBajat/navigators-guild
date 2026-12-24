import type { EnemyState, HeroState, WeaponEffect } from "./types.ts";

/**
 * Weapon effects plug into an attack here. A new effect needs a kind in types.ts and a case below;
 * a new weapon that reuses an effect needs only data.
 */
export function damageBonus(effect: WeaponEffect, hero: HeroState, enemy: EnemyState): number {
  switch (effect.kind) {
    case "grudge": return hero.lastHitBy === enemy.id ? effect.amount : 0;
    case "unhurt": return hero.hurtSinceLastTurn ? 0 : effect.amount;
    default: return 0;
  }
}

export function cannotMiss(effect: WeaponEffect, hero: HeroState): boolean {
  return effect.kind === "patient" && hero.guardedLastTurn;
}

export function canTaunt(effect: WeaponEffect): boolean {
  return effect.kind === "taunt";
}
