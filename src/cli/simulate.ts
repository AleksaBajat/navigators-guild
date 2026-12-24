import { loadWorld } from "../content/load.ts";
import { bonusTarget, randomChoice, sensibleChoice } from "../rules/bot.ts";
import { Rng } from "../rules/dice.ts";
import { current, isHeroTurn, startFight, takeTurn, useBonus } from "../rules/fight.ts";
import { learn, trueReaction, type Knowledge } from "../rules/knowledge.ts";
import { DAMAGE_TYPES } from "../rules/types.ts";

const fights = Number(process.argv[2] ?? 3000);
if (!Number.isInteger(fights) || fights < 1) { console.error("Usage: node src/cli/simulate.ts [number of fights]"); process.exit(1); }
const content = loadWorld("fantasy");
const party = Object.keys(content.heroes);

const styles = ["random", "never experiments", "no teamwork", "curious", "knows them"] as const;
const rows = [];
for (const encounter of Object.values(content.encounters)) {
  for (const style of styles) {
    let wins = 0, rounds = 0, downed = 0;
    for (let seed = 1; seed <= fights; seed++) {
      let knowledge: Knowledge = {};
      if (style === "knows them") for (const id of encounter.monsters) for (const t of DAMAGE_TYPES) learn(knowledge, party[0]!, id, t, trueReaction(content.monsters[id]!, t));
      const rng = new Rng(seed + 1_000_000);
      const fell = new Set<string>();
      let state = startFight(content, party, encounter.monsters, seed);
      while (state.outcome === "ongoing" && state.round <= 50) {
        const id = current(state);
        if (isHeroTurn(state) && style !== "no teamwork") {
          const target = style === "random" ? rng.pick(state.enemies.filter((e) => e.hp > 0)).id : bonusTarget(state);
          if (target) state = useBonus(content, state, id, target).state;
        }
        const choice = !isHeroTurn(state) ? undefined
          : style === "random" ? randomChoice(content, state, id, rng)
          : sensibleChoice(content, state, knowledge, id, style === "never experiments" ? 0.6 : undefined);
        const result = takeTurn(content, state, knowledge, choice);
        ({ state, knowledge } = result);
        for (const e of result.events) if (e.kind === "downed") fell.add(e.hero);
      }
      if (state.outcome === "won") wins++;
      rounds += state.round; downed += fell.size;
    }
    rows.push({
      fight: encounter.name, players: style, "wins %": Math.round((100 * wins) / fights),
      "avg rounds": +(rounds / fights).toFixed(1), "avg heroes downed": +(downed / fights).toFixed(1),
    });
  }
}
console.log(`${fights} fights each`);
console.table(rows);
