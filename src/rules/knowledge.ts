import type { Content, DamageType, Monster, Reaction } from "./types.ts";

/** character id -> monster id -> type -> reaction */
export type Knowledge = Record<string, Record<string, Partial<Record<DamageType, Reaction>>>>;

export function trueReaction(monster: Monster, type: DamageType): Reaction {
  return monster.reactions[type] ?? "normal";
}

export function knows(k: Knowledge, hero: string, monster: string, type: DamageType): boolean {
  return k[hero]?.[monster]?.[type] !== undefined;
}

export function learn(k: Knowledge, hero: string, monster: string, type: DamageType, reaction: Reaction): void {
  ((k[hero] ??= {})[monster] ??= {})[type] = reaction;
}

export type Belief =
  | { certainty: "known"; reaction: Reaction }
  | { certainty: "probably"; reaction: Reaction }
  | { certainty: "unknown" };

/**
 * What these heroes together believe. Pass one hero for a private screen, the whole party for solo.
 * "probably" comes from relatives in the same family, and it can be wrong.
 */
export function belief(k: Knowledge, heroes: string[], content: Content, monsterId: string, type: DamageType): Belief {
  for (const h of heroes) {
    const reaction = k[h]?.[monsterId]?.[type];
    if (reaction) return { certainty: "known", reaction };
  }
  const family = content.monsters[monsterId]?.family;
  const seen = new Set<Reaction>();
  for (const h of heroes) {
    for (const [id, facts] of Object.entries(k[h] ?? {})) {
      if (id !== monsterId && content.monsters[id]?.family === family && facts[type]) seen.add(facts[type]);
    }
  }
  // Relatives that disagree tell us nothing.
  return seen.size === 1 ? { certainty: "probably", reaction: [...seen][0]! } : { certainty: "unknown" };
}
