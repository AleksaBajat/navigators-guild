import assert from "node:assert/strict";
import { test } from "node:test";
import { findProblems, loadWorld } from "../src/content/load.ts";
import { randomChoice } from "../src/rules/bot.ts";
import { average, diceText, highest, lowest, parseDice, Rng } from "../src/rules/dice.ts";
import {
  applyReaction, checkChoice, current, damageDice, DISCOVERY_REWARD, foresee, isHeroTurn, startFight, takeTurn, toHit, useBonus, type TurnResult,
} from "../src/rules/fight.ts";
import { belief, learn, type Knowledge } from "../src/rules/knowledge.ts";
import type { AttackAbility, Choice, FightEvent, FightState, MonsterMove } from "../src/rules/types.ts";

const content = loadWorld("fantasy");
const party = ["brunna", "skib", "ilvane", "tomas"];
const TROLL = "bridge-troll#1";
const trollMoves = content.monsters["bridge-troll"]!.moves as Extract<MonsterMove, { dice: string }>[];
const smash = parseDice(trollMoves.find((m) => m.id === "smash")!.dice);
const attackOf = (id: string) => content.abilities[id] as AttackAbility;
const use = (ability: string, ...targets: string[]): Choice => ({ action: "ability", ability, targets });
const of = <K extends FightEvent["kind"]>(events: FightEvent[], kind: K) => events.filter((e): e is Extract<FightEvent, { kind: K }> => e.kind === kind);

/** Starts a fight with a fixed turn order: the party first, then the monsters. */
function start(monsters = ["bridge-troll"], order?: string[]): FightState {
  const s = startFight(content, party, monsters, 1);
  s.initiative = (order ?? [...party, ...s.enemies.map((e) => e.id)]).map((id) => ({ id, roll: 10, bonus: 0 }));
  return s;
}
const turnOf = (s: FightState, id: string): FightState => ({ ...structuredClone(s), turn: s.initiative.findIndex((x) => x.id === id) });
const hero = (s: FightState, id: string) => s.heroes.find((h) => h.id === id)!;

/** Plays the turn with different dice until the wanted thing happens. */
function until(s: FightState, choice: Choice | undefined, ok: (r: TurnResult) => boolean): TurnResult {
  for (let rng = 1; rng < 3000; rng++) {
    const r = takeTurn(content, { ...s, rng }, {}, choice);
    if (ok(r)) return r;
  }
  throw new Error("It never happened");
}
const smashHits = (r: TurnResult) => of(r.events, "enemyMove")[0]!.move === "smash" && of(r.events, "enemyAttack")[0]!.result === "hit" && !of(r.events, "enemyAttack")[0]!.critical;

test("initiative is d20 + bonus, highest first, and stays the same all fight", () => {
  for (let seed = 1; seed <= 200; seed++) {
    let s = startFight(content, party, ["thug", "thug", "hexer"], seed);
    const order = s.initiative.map((x) => x.id), totals = s.initiative.map((x) => x.roll + x.bonus);
    assert.equal(new Set(order).size, 7);
    assert.deepEqual(totals, [...totals].sort((a, b) => b - a));
    assert.equal(s.initiative.find((x) => x.id === "skib")!.bonus, 3);
    const played: string[] = [];
    while (s.round === 1 && s.outcome === "ongoing") {
      played.push(current(s));
      for (const h of s.heroes) h.hp = h.maxHp = 999; // nobody drops out
      s = takeTurn(content, s, {}, isHeroTurn(s) ? { action: "guard" } : undefined).state;
    }
    assert.deepEqual(played, order);
  }
});

test("the fallen are skipped, and nobody can act out of turn", () => {
  const s = start(); hero(s, "skib").hp = 0;
  const r = takeTurn(content, s, {}, { action: "guard" });
  assert.equal(current(r.state), "ilvane");
  assert.throws(() => checkChoice(content, s, "tomas", { action: "guard" }), /not Tomas's turn/);
  assert.throws(() => takeTurn(content, s, {}), /has not chosen/);
  assert.throws(() => takeTurn(content, turnOf(s, TROLL), {}, { action: "guard" }), /choose for themselves/);
});

test("a discovery helps the next hero right away, even after a miss", () => {
  const r = until(turnOf(start(), "skib"), use("stolen-wand", TROLL), (x) => !of(x.events, "attack")[0]!.hit);
  for (const id of party) assert.equal(r.knowledge[id]?.["bridge-troll"]?.Lightning, "immune");
  assert.equal(current(r.state), "ilvane");
  assert.equal(hero(r.state, "skib").hitBonus, DISCOVERY_REWARD, "the finder is rewarded");
  assert.equal(hero(r.state, "tomas").hitBonus, 0);
});

test("something the party already knew is not rewarded again", () => {
  const k: Knowledge = {};
  learn(k, "ilvane", "bridge-troll", "Lightning", "immune");
  const r = takeTurn(content, turnOf(start(), "skib"), k, use("stolen-wand", TROLL));
  assert.equal(of(r.events, "discovered").length, 0);
  assert.equal(hero(r.state, "skib").hitBonus, 0);
  assert.equal(r.knowledge.skib?.["bridge-troll"]?.Lightning, "immune", "but everyone still learns it");
});

test("knowledge is private: a friend's screen shows only what the friend knows", () => {
  const k: Knowledge = {};
  learn(k, "ilvane", "bridge-troll", "Fire", "weak");
  assert.deepEqual(belief(k, ["ilvane"], content, "bridge-troll", "Fire"), { certainty: "known", reaction: "weak" });
  assert.deepEqual(belief(k, ["skib"], content, "bridge-troll", "Fire"), { certainty: "unknown" });
  assert.deepEqual(belief(k, ["ilvane"], content, "cinder-troll", "Fire"), { certainty: "probably", reaction: "weak" });
});

test("reactions change damage", () => {
  assert.deepEqual([applyReaction(7, "weak"), applyReaction(7, "normal"), applyReaction(7, "resistant"), applyReaction(7, "immune")], [14, 7, 3, 0]);
});

test("fire stops the troll from healing on its next turn only", () => {
  const s = start(["bridge-troll"], ["brunna", TROLL, "skib", "ilvane", "tomas"]); s.enemies[0]!.hp = 30;
  const burned = until(s, use("forge-breath"), (r) => of(r.events, "attack")[0]!.hit).state;
  const next = takeTurn(content, burned, {});
  assert.equal(of(next.events, "regenerationStopped").length, 1);
  const later = takeTurn(content, turnOf(next.state, TROLL), {});
  assert.equal(of(later.events, "regenerated")[0]?.amount, content.monsters["bridge-troll"]!.traits[0]!.amount);
});

test("Guard halves damage and covers an ally until the guard's next turn", () => {
  const guarded = takeTurn(content, start(), {}, { action: "guard", ally: "ilvane" }).state;
  const s = turnOf(guarded, TROLL); s.enemies[0]!.tauntedBy = "ilvane";
  const seen = new Set<number>();
  for (let rng = 1; rng < 3000; rng++) {
    const r = takeTurn(content, { ...s, rng }, {});
    if (!smashHits(r)) continue;
    const hit = of(r.events, "enemyAttack")[0]!;
    assert.deepEqual([hit.hero, hit.insteadOf], ["brunna", "ilvane"]);
    seen.add(hit.damage);
    assert.equal(hero(r.state, "brunna").guard, null, "it is Brunna's turn again, so the guard is over");
  }
  assert.deepEqual([Math.min(...seen), Math.max(...seen)], [Math.floor(lowest(smash) / 2), Math.floor(highest(smash) / 2)]);
});

test("Shield Wall covers everyone at a quarter of the damage, then rests a turn", () => {
  const wall = use("shield-wall", "skib", "ilvane", "tomas");
  const r = until(turnOf(takeTurn(content, start(), {}, wall).state, TROLL), undefined, smashHits);
  const hit = of(r.events, "enemyAttack")[0]!;
  assert.equal(hit.hero, "brunna");
  assert.ok(hit.damage >= Math.floor(lowest(smash) / 4) && hit.damage <= Math.floor(highest(smash) / 4));
  assert.throws(() => checkChoice(content, r.state, "brunna", wall), /needs a turn of rest/);
  const later = turnOf(takeTurn(content, r.state, {}, { action: "guard" }).state, "brunna");
  assert.doesNotThrow(() => checkChoice(content, later, "brunna", wall));
});

test("Smoke lasts until Skib's next turn, even if he goes down", () => {
  const smoked = takeTurn(content, turnOf(start(), "skib"), {}, use("smoke", TROLL)).state;
  assert.equal(smoked.enemies[0]!.blinded?.amount, 4);
  const down = turnOf(smoked, "brunna"); hero(down, "skib").hp = 0;
  const r = takeTurn(content, down, {}, { action: "guard" });
  assert.equal(current(r.state), "ilvane");
  assert.equal(r.state.enemies[0]!.blinded, null);
});

test("Rally helps each ally's next attack once", () => {
  const s = turnOf(takeTurn(content, turnOf(start(), "tomas"), {}, use("rally")).state, "skib");
  assert.equal(toHit(content, s, "skib", attackOf("backstab")).bonus, 3 + content.heroes.tomas!.stats.charisma);
  const r = takeTurn(content, s, {}, use("backstab", TROLL)).state;
  assert.equal(hero(r, "skib").hitBonus, 0);
  assert.equal(hero(r, "ilvane").hitBonus, content.heroes.tomas!.stats.charisma);
});

test("each weapon effect works", () => {
  const s = start();
  const damage = (id: string, ability: string) => diceText(damageDice(content, s, id, attackOf(ability), TROLL));
  assert.equal(damage("brunna", "hammer-blow"), "1d8+3");
  hero(s, "brunna").lastHitBy = TROLL;
  assert.equal(damage("brunna", "hammer-blow"), "1d8+5");
  assert.equal(damage("brunna", "forge-breath"), "2d4", "spells use their own dice, and the weapon effect does not apply");

  assert.equal(damage("skib", "backstab"), "2d3+6");
  hero(s, "skib").hurtSinceLastTurn = true;
  assert.equal(damage("skib", "backstab"), "2d3+3");

  assert.equal(toHit(content, s, "ilvane", attackOf("aimed-shot")).sure, false);
  const guarded = takeTurn(content, turnOf(s, "ilvane"), {}, { action: "guard" }).state;
  assert.equal(toHit(content, guarded, "ilvane", attackOf("aimed-shot")).sure, true);

  const swing = { action: "ability", ability: "bold-swing", targets: [TROLL], taunt: true } as Choice;
  const taunted = until(turnOf(s, "tomas"), swing, (r) => of(r.events, "taunt").length === 1).state;
  const angry = until(taunted, undefined, (r) => of(r.events, "enemyMove")[0]!.move === "smash");
  assert.equal(of(angry.events, "enemyAttack")[0]!.hero, "tomas");
  assert.equal(angry.state.enemies[0]!.tauntedBy, null, "it lasts one turn");
});

test("race abilities work once", () => {
  const ready = turnOf(takeTurn(content, turnOf(start(), "skib"), {}, { action: "guard", race: {} }).state, TROLL);
  ready.enemies[0]!.tauntedBy = "skib";
  const isSmash = (r: TurnResult) => of(r.events, "enemyMove")[0]!.move === "smash";
  const dodge = until(ready, undefined, (r) => isSmash(r) && of(r.events, "enemyAttack")[0]!.result === "dodged");
  assert.equal(hero(dodge.state, "skib").slipping, false, "used up");
  const missed = until(ready, undefined, (r) => isSmash(r) && of(r.events, "enemyAttack")[0]!.result === "miss");
  assert.equal(hero(missed.state, "skib").slipping, true, "a miss does not waste it");
  assert.throws(() => checkChoice(content, turnOf(dodge.state, "skib"), "skib", { action: "guard", race: {} }), /already used/);

  const elf = turnOf(start(), "ilvane");
  const seen = foresee(content, elf, {}, "ilvane", TROLL, "Fire");
  assert.equal(seen.reaction, "weak");
  assert.equal(seen.knowledge.skib, undefined, "only the Elf learns it");
  assert.equal(current(seen.state), "ilvane", "and she still acts");
  assert.throws(() => foresee(content, seen.state, {}, "ilvane", TROLL, "Frost"), /already used/);
  assert.throws(() => foresee(content, start(), {}, "ilvane", TROLL, "Fire"), /on your turn/);

  const holding = turnOf(takeTurn(content, start(), {}, { ...use("hammer-blow", TROLL), race: { ally: "skib" } } as Choice).state, TROLL);
  holding.enemies[0]!.tauntedBy = "skib";
  const held = until(holding, undefined, isSmash);
  assert.equal(of(held.events, "enemyAttack")[0]!.hero, "brunna");
  assert.equal(hero(held.state, "skib").heldBy, null, "it covers one attack");

  until(turnOf(start(), "tomas"), { ...use("rebuke", TROLL), race: {} } as Choice, (r) => of(r.events, "attack")[0]!.rerolled);
});

test("Mend gets a downed ally back into the turn order, and victory leaves nobody at 0", () => {
  const s = turnOf(start(["bridge-troll"], ["ilvane", "skib", "brunna", "tomas", TROLL]), "ilvane"); hero(s, "skib").hp = 0;
  const r = takeTurn(content, s, {}, use("mend", "skib"));
  assert.equal(of(r.events, "healed")[0]!.stoodUp, true);
  assert.equal(current(r.state), "skib");

  const almost = turnOf(start(), "tomas"); hero(almost, "skib").hp = 0; almost.enemies[0]!.hp = 1;
  const won = until(almost, use("rebuke", TROLL), (x) => of(x.events, "ended").length === 1);
  assert.equal(won.state.outcome, "won");
  assert.equal(hero(won.state, "skib").hp, 1);
});

test("illegal choices are refused", () => {
  const s = start();
  assert.throws(() => checkChoice(content, s, "brunna", use("backstab", TROLL)), /does not have/);
  assert.throws(() => checkChoice(content, s, "brunna", { action: "guard", ally: "brunna" }), /not yourself/);
  assert.throws(() => checkChoice(content, s, "brunna", use("shield-wall", "skib", "skib")), /different/);
  assert.throws(() => checkChoice(content, turnOf(s, "skib"), "skib", use("backstab", "nobody")), /Unknown enemy/);
});

test("moves and targets are random, and follow their weights", () => {
  const moves: Record<string, number> = {}, targets: Record<string, number> = {};
  const s = turnOf(start(), TROLL);
  for (let rng = 1; rng <= 3000; rng++) {
    const { events } = takeTurn(content, { ...s, rng }, {});
    const move = of(events, "enemyMove")[0]!.move;
    moves[move] = (moves[move] ?? 0) + 1;
    if (move === "smash") { const t = of(events, "enemyAttack")[0]!.hero; targets[t] = (targets[t] ?? 0) + 1; }
  }
  const total = trollMoves.reduce((sum, m) => sum + m.weight, 0);
  for (const m of trollMoves) assert.ok(Math.abs(moves[m.id]! - (3000 * m.weight) / total) < 150, JSON.stringify(moves));
  for (const id of party) assert.ok(Math.abs(targets[id]! - moves.smash! / 4) < 100, JSON.stringify(targets));
});

test("a hero's damage stays in the range shown, and a critical hit rolls the dice twice", () => {
  const s = turnOf(start(), "tomas"), shown = damageDice(content, s, "tomas", attackOf("bold-swing"), TROLL);
  assert.deepEqual([lowest(shown), highest(shown), average(shown)], [4, 9, 6.5]);
  const normal = new Set<number>(), crit = new Set<number>();
  for (let rng = 1; rng < 6000; rng++) {
    const { events } = takeTurn(content, { ...s, rng }, {}, use("bold-swing", TROLL));
    const damage = of(events, "enemyDamaged")[0];
    if (damage) (of(events, "attack")[0]!.critical ? crit : normal).add(damage.rolled);
  }
  assert.deepEqual([Math.min(...normal), Math.max(...normal)], [4, 9]);
  assert.deepEqual([Math.min(...crit), Math.max(...crit)], [5, 15]);
});

const gang = () => start(["thug", "thug", "hexer"]);

test("an area attack rolls once for each living enemy", () => {
  const s = gang(); s.enemies[0]!.hp = 0;
  const r = takeTurn(content, s, {}, use("forge-breath"));
  assert.deepEqual(of(r.events, "attack").map((e) => e.enemy), ["thug#2", "hexer#3"]);
  assert.throws(() => checkChoice(content, s, "brunna", use("forge-breath", "thug#2")), /number of targets/);
});

test("War Whisper strengthens each ally's next attack, and is never used alone", () => {
  const hexer = content.monsters.hexer!.moves.find((m) => m.target === "allies") as Extract<MonsterMove, { empower: number }>;
  const r = until(turnOf(gang(), "hexer#3"), undefined, (x) => of(x.events, "enemyMove")[0]!.move === "war-whisper");
  assert.deepEqual(r.state.enemies.map((e) => e.empowered), [hexer.empower, hexer.empower, 0]);
  const spent = takeTurn(content, turnOf(r.state, "thug#1"), {}).state;
  assert.deepEqual(spent.enemies.map((e) => e.empowered), [0, hexer.empower, 0]);

  const alone = turnOf(gang(), "hexer#3"); alone.enemies[0]!.hp = 0; alone.enemies[1]!.hp = 0;
  for (let rng = 1; rng < 300; rng++) assert.equal(of(takeTurn(content, { ...alone, rng }, {}).events, "enemyMove")[0]!.move, "hex");
});

test("a bonus action opens an enemy for a friend's next hit, once", () => {
  let opened: FightState | undefined, backfired: FightState | undefined;
  for (let rng = 1; rng < 500 && !(opened && backfired); rng++) {
    const r = useBonus(content, { ...turnOf(start(), "tomas"), rng }, "tomas", TROLL);
    const e = of(r.events, "bonus")[0]!;
    if (e.success) opened = r.state;
    if (e.backfired) backfired = r.state;
  }
  assert.equal(backfired!.enemies[0]!.openedBy, null);
  assert.equal(backfired!.enemies[0]!.tauntedBy, "tomas");

  const s = opened!;
  assert.equal(current(s), "tomas", "he still has his action");
  assert.throws(() => useBonus(content, s, "tomas", TROLL), /already used/);
  assert.throws(() => useBonus(content, s, "skib", TROLL), /on your turn/);
  const dice = (id: string, a: string) => diceText(damageDice(content, s, id, attackOf(a), TROLL));
  assert.equal(dice("tomas", "bold-swing"), "1d6+3", "not for himself");
  assert.equal(dice("brunna", "hammer-blow"), "2d8+3");
  assert.equal(dice("ilvane", "frost-bolt"), "4d6");
  assert.equal(dice("brunna", "forge-breath"), "2d4", "not for area attacks");

  const next = turnOf(s, "brunna");
  const missed = until(next, use("hammer-blow", TROLL), (r) => !of(r.events, "attack")[0]!.hit);
  assert.equal(missed.state.enemies[0]!.openedBy, "tomas", "a miss does not waste it");
  const hit = until(next, use("hammer-blow", TROLL), (r) => of(r.events, "attack")[0]!.hit && !of(r.events, "attack")[0]!.critical);
  assert.deepEqual([of(hit.events, "enemyDamaged")[0]!.opening, of(hit.events, "enemyDamaged")[0]!.dice], ["tomas", "2d8+3"]);
  assert.equal(hit.state.enemies[0]!.openedBy, null);
  assert.equal(hit.state.bonusUsed, false, "the next hero has a bonus action again");
  const crit = until(next, use("hammer-blow", TROLL), (r) => of(r.events, "attack")[0]!.critical);
  assert.equal(of(crit.events, "enemyDamaged")[0]!.dice, "3d8+3");

  const expired = takeTurn(content, turnOf(s, "ilvane"), {}, { action: "guard" }).state;
  assert.equal(current(expired), "tomas");
  assert.equal(expired.enemies[0]!.openedBy, null, "it ends on Tomas's next turn");
});

test("events never give away a monster's defense", () => {
  const { events } = takeTurn(content, turnOf(start(), "tomas"), {}, use("bold-swing", TROLL));
  assert.deepEqual(Object.keys(of(events, "attack")[0]!).sort(), ["ability", "bonus", "critical", "enemy", "hero", "hit", "kind", "rerolled", "roll"]);
});

test("a turn changes nothing it was given, and the same dice replay the same turn", () => {
  const s = turnOf(start(), "tomas"), copy = structuredClone(s), k: Knowledge = {};
  const a = takeTurn(content, s, k, use("bold-swing", TROLL)), b = takeTurn(content, s, k, use("bold-swing", TROLL));
  assert.deepEqual(s, copy);
  assert.deepEqual(k, {});
  assert.deepEqual(a, b);
});

test("2000 random fights stay within the rules", () => {
  const groups = [["bridge-troll"], ["bridge-troll", "cinder-troll"], ["thug", "thug", "hexer"]];
  for (let seed = 1; seed <= 2000; seed++) {
    const rng = new Rng(seed * 31);
    let state = startFight(content, party, groups[seed % 3]!, seed), knowledge: Knowledge = {};
    for (let i = 0; i < 1500 && state.outcome === "ongoing"; i++) {
      ({ state, knowledge } = takeTurn(content, state, knowledge, isHeroTurn(state) ? randomChoice(content, state, current(state), rng) : undefined));
      for (const x of [...state.heroes, ...state.enemies]) assert.ok(Number.isInteger(x.hp) && x.hp >= 0 && x.hp <= x.maxHp);
    }
    assert.notEqual(state.outcome, "ongoing", `seed ${seed} never ended`);
  }
});

test("mistakes in data files are found", () => {
  assert.deepEqual(findProblems(content), []);
  const broken = structuredClone(content);
  broken.heroes.skib!.weapon = "spoon";
  broken.monsters["bridge-troll"]!.moves[0]!.weight = 0;
  broken.weapons["loud-sword"]!.dice = "two d six";
  assert.equal(findProblems(broken).length, 3);
});
