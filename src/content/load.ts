import { readFileSync } from "node:fs";
import { DAMAGE_TYPES, REACTIONS, STATS } from "../rules/types.ts";
import { parseDice } from "../rules/dice.ts";
import type { Ability, Content, Encounter, Hero, Monster, Weapon } from "../rules/types.ts";

/** Reads one world and checks it, so a typo in a data file fails at start and not mid-fight. */
export function loadWorld(world: string): Content {
  const read = <T extends { id: string }>(file: string): Record<string, T> => {
    const list = JSON.parse(readFileSync(new URL(`../../content/${world}/${file}.json`, import.meta.url), "utf8")) as T[];
    const table: Record<string, T> = {};
    for (const item of list) {
      if (table[item.id]) throw new Error(`${file}: "${item.id}" is there twice`);
      table[item.id] = item;
    }
    return table;
  };
  const content: Content = {
    abilities: read<Ability>("abilities"), weapons: read<Weapon>("weapons"),
    heroes: read<Hero>("heroes"), monsters: read<Monster>("monsters"),
    encounters: read<Encounter>("encounters"),
  };
  const problems = findProblems(content);
  if (problems.length > 0) throw new Error(`Problems in world "${world}":\n- ${problems.join("\n- ")}`);
  return content;
}

export function findProblems(c: Content): string[] {
  const out: string[] = [];
  const check = (ok: unknown, message: string) => { if (!ok) out.push(message); };
  const dice = (text: string, where: string) => { try { parseDice(text); } catch (e) { out.push(`${where}: ${(e as Error).message}`); } };
  const oneOf = (list: readonly string[], value: string) => list.includes(value);

  for (const a of Object.values(c.abilities)) {
    check(["attack", "protect", "blind", "heal", "rally"].includes(a.kind), `ability ${a.id}: unknown kind "${a.kind}"`);
    if ("stat" in a) check(oneOf(STATS, a.stat), `ability ${a.id}: unknown stat "${a.stat}"`);
    if ("dice" in a && a.dice) dice(a.dice, `ability ${a.id}`);
    if (a.kind !== "attack") continue;
    check(oneOf(DAMAGE_TYPES, a.type), `ability ${a.id}: unknown type "${a.type}"`);
    check(a.weapon ? !a.dice : a.dice, `ability ${a.id}: needs either "weapon": true or its own dice`);
  }
  for (const w of Object.values(c.weapons)) {
    check(["grudge", "unhurt", "patient", "taunt"].includes(w.effect?.kind), `weapon ${w.id}: every weapon needs a known effect`);
    dice(w.dice, `weapon ${w.id}`);
  }
  for (const h of Object.values(c.heroes)) {
    for (const s of STATS) check(Number.isInteger(h.stats[s]), `hero ${h.id}: ${s} must be a whole number`);
    check(oneOf(STATS, h.bonusAction?.stat), `hero ${h.id}: needs a bonus action with a known stat`);
    check(c.weapons[h.weapon], `hero ${h.id}: unknown weapon "${h.weapon}"`);
    for (const id of h.abilities) check(c.abilities[id], `hero ${h.id}: unknown ability "${id}"`);
    const fromWeapon = h.abilities.filter((id) => { const a = c.abilities[id]; return a?.kind === "attack" && a.weapon; });
    check(fromWeapon.length === 1, `hero ${h.id}: needs exactly one weapon ability`);
  }
  for (const m of Object.values(c.monsters)) {
    check(m.hp > 0, `monster ${m.id}: hp must be above 0`);
    check(Number.isInteger(m.initiative), `monster ${m.id}: initiative must be a whole number`);
    for (const s of Object.keys(m.openings)) check(oneOf(STATS, s), `monster ${m.id}: unknown stat "${s}" in openings`);
    check(m.clue, `monster ${m.id}: needs a clue`);
    check(m.moves.some((x) => x.target !== "allies"), `monster ${m.id}: needs at least one attack`);
    for (const x of m.moves) {
      check(x.weight > 0, `monster ${m.id}: move "${x.id}" needs a weight above 0`);
      if (x.target !== "allies") dice(x.dice, `monster ${m.id}, move ${x.id}`);
    }
    for (const [type, reaction] of Object.entries(m.reactions)) {
      check(oneOf(DAMAGE_TYPES, type), `monster ${m.id}: unknown type "${type}"`);
      check(oneOf(REACTIONS, reaction), `monster ${m.id}: unknown reaction "${reaction}"`);
    }
    for (const t of m.traits) check(oneOf(DAMAGE_TYPES, t.stoppedBy), `monster ${m.id}: unknown type "${t.stoppedBy}"`);
  }
  for (const e of Object.values(c.encounters)) {
    check(e.monsters.length > 0, `encounter ${e.id}: needs a monster`);
    for (const id of e.monsters) check(c.monsters[id], `encounter ${e.id}: unknown monster "${id}"`);
  }
  return out;
}
