/** Seeded random numbers. The seed lives in the fight state, so any fight can be replayed exactly. */
export class Rng {
  state: number;
  constructor(seed: number) { this.state = seed >>> 0; }

  /** 0 <= x < 1 (mulberry32) */
  next(): number {
    this.state = (this.state + 0x6d2b79f5) >>> 0;
    let t = this.state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  }
  d20(): number { return 1 + Math.floor(this.next() * 20); }
  pick<T>(items: readonly T[]): T {
    if (items.length === 0) throw new Error("Cannot pick from an empty list");
    return items[Math.floor(this.next() * items.length)]!;
  }
}

/** Natural 1 always fails, natural 20 always succeeds. */
export function succeeds(roll: number, bonus: number, difficulty: number): boolean {
  if (roll === 1) return false;
  if (roll === 20) return true;
  return roll + bonus >= difficulty;
}

/** Chance of success, from 0.05 to 0.95. */
export function chance(bonus: number, difficulty: number): number {
  const winningFaces = 21 - (difficulty - bonus);
  return Math.min(19, Math.max(1, winningFaces)) / 20;
}

/** Damage dice, such as 2d6+3. */
export interface Dice { count: number; sides: number; plus: number }

export function parseDice(text: string): Dice {
  const m = /^(\d+)d(\d+)([+-]\d+)?$/.exec(text);
  if (!m || Number(m[1]) < 1 || Number(m[2]) < 2) throw new Error(`"${text}" is not dice. Write it like 1d8 or 2d6+3`);
  return { count: Number(m[1]), sides: Number(m[2]), plus: Number(m[3] ?? 0) };
}

export function diceText(d: Dice): string {
  return `${d.count}d${d.sides}${d.plus > 0 ? `+${d.plus}` : d.plus < 0 ? d.plus : ""}`;
}

export const lowest = (d: Dice): number => Math.max(0, d.count + d.plus);
export const highest = (d: Dice): number => Math.max(0, d.count * d.sides + d.plus);
export const average = (d: Dice): number => Math.max(0, (d.count * (d.sides + 1)) / 2 + d.plus);

/** A critical hit rolls the dice twice, but adds the bonus once. */
export const critical = (d: Dice): Dice => ({ ...d, count: d.count * 2 });

export function rollDice(d: Dice, rng: Rng): number {
  let total = d.plus;
  for (let i = 0; i < d.count; i++) total += 1 + Math.floor(rng.next() * d.sides);
  return Math.max(0, total);
}
