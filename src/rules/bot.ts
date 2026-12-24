import { applyReaction, damageDice, hitChance, isReady } from "./fight.ts";
import { belief, type Knowledge } from "./knowledge.ts";
import { average, Rng } from "./dice.ts";
import type { Choice, Content, FightState } from "./types.ts";

/** Picks anything legal. The baseline: a player who pays no attention. */
export function randomChoice(content: Content, state: FightState, heroId: string, rng: Rng): Choice {
  const enemy = rng.pick(state.enemies.filter((e) => e.hp > 0)).id;
  const me = state.heroes.find((h) => h.id === heroId)!;
  const others = state.heroes.filter((h) => h.id !== heroId).map((h) => h.id);
  const pick = rng.pick([...content.heroes[heroId]!.abilities.filter((id) => isReady(me, content.abilities[id]!)), "guard", "study"]);
  if (pick === "guard") return { action: "guard", ally: rng.pick(others) };
  if (pick === "study") return { action: "study", target: enemy };
  const ability = content.abilities[pick]!;
  switch (ability.kind) {
    case "attack": return { action: "ability", ability: pick, targets: ability.area ? [] : [enemy] };
    case "blind": return { action: "ability", ability: pick, targets: [enemy] };
    case "heal": return { action: "ability", ability: pick, targets: [rng.pick(state.heroes).id] };
    case "protect": return { action: "ability", ability: pick, targets: others.slice(0, ability.allies) };
    case "rally": return { action: "ability", ability: pick, targets: [] };
  }
}

/**
 * Plays sensibly using only what the party believes. It never looks at hidden reactions.
 * curiosity: how much an unknown type is worth compared to a normal one. Below 1 it avoids experiments.
 */
export function sensibleChoice(content: Content, state: FightState, knowledge: Knowledge, heroId: string, curiosity = 1.15): Choice {
  const hero = content.heroes[heroId]!;
  const me = state.heroes.find((h) => h.id === heroId)!;
  const enemies = state.enemies.filter((e) => e.hp > 0);
  const party = state.heroes.map((h) => h.id);
  const abilities = hero.abilities.map((id) => content.abilities[id]!).filter((a) => isReady(me, a));

  const heal = abilities.find((a) => a.kind === "heal");
  if (heal) {
    const weakest = [...state.heroes].sort((a, b) => a.hp - b.hp)[0]!;
    if (weakest.hp <= 6) return { action: "ability", ability: heal.id, targets: [weakest.id] };
  }
  // A hero who covers others does it when someone is in trouble, the weakest first.
  const others = state.heroes.filter((h) => h.id !== heroId && h.hp > 0).sort((a, b) => a.hp - b.hp);
  for (const a of abilities) {
    if (a.kind !== "protect" || me.hp <= 8 || !others[0] || others[0].hp > 10) continue;
    return { action: "ability", ability: a.id, targets: others.slice(0, a.allies).map((h) => h.id) };
  }

  let best = { ability: "", targets: [] as string[], value: -1 };
  for (const a of abilities) {
    if (a.kind !== "attack") continue;
    const values = enemies.map((enemy) => {
      const b = belief(knowledge, party, content, enemy.monster, a.type);
      const base = average(damageDice(content, state, heroId, a, enemy.id));
      const expected = b.certainty === "unknown" ? base * curiosity : applyReaction(base, b.reaction);
      // Damage beyond the enemy's last HP is wasted, and wounded enemies are worth finishing.
      const focus = 1 + 0.4 * (1 - enemy.hp / enemy.maxHp);
      return Math.min(expected, enemy.hp) * focus * hitChance(content, state, heroId, a, enemy.id);
    });
    const options = a.area
      ? [{ targets: [] as string[], value: values.reduce((x, y) => x + y, 0) }]
      : enemies.map((e, i) => ({ targets: [e.id], value: values[i]! }));
    for (const o of options) if (o.value > best.value) best = { ability: a.id, ...o };
  }
  return { action: "ability", ability: best.ability, targets: best.targets };
}

/** Opens up the enemy the party is likely to hit next: the most wounded one that is not open yet. */
export function bonusTarget(state: FightState): string | null {
  const targets = state.enemies.filter((e) => e.hp > 0 && !e.openedBy).sort((a, b) => a.hp / a.maxHp - b.hp / b.maxHp);
  return targets[0]?.id ?? null;
}
