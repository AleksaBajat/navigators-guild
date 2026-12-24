import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { loadWorld } from "../content/load.ts";
import { applyReaction, current, damageDice, foresee, healDice, isHeroTurn, isReady, startFight, takeTurn, toHit, useBonus } from "../rules/fight.ts";
import { diceText, highest, lowest } from "../rules/dice.ts";
import { belief, type Belief, type Knowledge } from "../rules/knowledge.ts";
import { DAMAGE_TYPES } from "../rules/types.ts";
import type { Ability, AttackAbility, Choice, FightEvent, FightState } from "../rules/types.ts";
import { canTaunt } from "../rules/weaponEffects.ts";
import { howToPlay } from "./howToPlay.ts";

const content = loadWorld("fantasy");
const { values: args } = parseArgs({
  options: { fight: { type: "string" }, seed: { type: "string" }, forget: { type: "boolean", default: false } },
});
if (args.fight !== undefined && !content.encounters[args.fight]) {
  console.error(`Unknown fight "${args.fight}". Available: ${Object.keys(content.encounters).join(", ")}`);
  process.exit(1);
}
const seed = args.seed === undefined ? Date.now() % 1_000_000 : Number(args.seed);
if (!Number.isInteger(seed)) { console.error("--seed must be a whole number"); process.exit(1); }

// ---- Saved knowledge ----
const saveDir = new URL("../../saves/", import.meta.url);
const saveFile = new URL("knowledge.json", saveDir);
if (args.forget) rmSync(saveFile, { force: true });
let knowledge: Knowledge = existsSync(saveFile) ? (JSON.parse(readFileSync(saveFile, "utf8")) as Knowledge) : {};
const saveKnowledge = () => { mkdirSync(saveDir, { recursive: true }); writeFileSync(saveFile, JSON.stringify(knowledge, null, 2)); };

// ---- Terminal helpers ----
const color = process.stdout.isTTY && !process.env.NO_COLOR;
const paint = (code: number) => (s: string) => (color ? `\x1b[${code}m${s}\x1b[0m` : s);
const bold = paint(1), dim = paint(2), red = paint(31), green = paint(32), yellow = paint(33), cyan = paint(36);

const showHelp = () => console.log(`\n${howToPlay(content, bold)}\n`);

const lines = createInterface({ input: process.stdin })[Symbol.asyncIterator]();
async function ask(prompt: string): Promise<string> {
  process.stdout.write(prompt);
  const next = await lines.next();
  if (next.done) { console.log("\nBye!"); process.exit(0); }
  const answer = next.value.trim().toLowerCase();
  if (answer === "q") { console.log("Bye!"); process.exit(0); }
  return answer;
}

interface Option<T> { label: string; value: T }
/** Returns null when the player types "b" to go back. */
async function choose<T>(title: string, options: Option<T>[]): Promise<T | null> {
  const show = () => {
    console.log(title);
    options.forEach((o, i) => console.log(`  ${bold(String(i + 1))}. ${o.label}`));
  };
  show();
  for (;;) {
    const answer = await ask("> ");
    if (answer === "b") return null;
    if (answer === "h") { showHelp(); show(); continue; }
    const picked = /^\d+$/.test(answer) ? options[Number(answer) - 1] : undefined;
    if (picked) return picked.value;
    console.log(dim(`Type 1-${options.length}, b to go back, h for how to play, or q to quit.`));
  }
}

// ---- Words ----
const heroName = (id: string) => content.heroes[id]!.name;
const reactionText = { weak: green("WEAK x2"), normal: "normal", resistant: yellow("resistant x0.5"), immune: red("IMMUNE") };
let state: FightState;
const party = Object.keys(content.heroes);
const monsterOf = (enemyId: string) => content.monsters[state.enemies.find((e) => e.id === enemyId)!.monster]!;
/** "Bandit Thug A" when there are several of the same kind. */
const enemyName = (enemyId: string): string => {
  const monster = monsterOf(enemyId);
  const same = state.enemies.filter((e) => e.monster === monster.id);
  return same.length === 1 ? monster.name : `${monster.name} ${String.fromCharCode(65 + same.findIndex((e) => e.id === enemyId))}`;
};
const d20 = (bonus: number) => `d20${bonus > 0 ? `+${bonus}` : bonus < 0 ? bonus : ""}`;
const list = (ids: string[]) => ids.map(heroName).join(" and ");

function describe(e: FightEvent): string {
  switch (e.kind) {
    case "race": {
      const ability = content.heroes[e.hero]!.raceAbility;
      return cyan(`${heroName(e.hero)} uses ${ability.name}${e.ally ? ` for ${heroName(e.ally)}` : ""}!`);
    }
    case "bonus": {
      const result = e.success ? green(`${enemyName(e.enemy)} is OPEN! The next hit by a friend rolls double dice.`)
        : e.backfired ? red(`Natural 1! It backfires, and ${enemyName(e.enemy)} turns on ${heroName(e.hero)}.`) : red("It doesn't work.");
      return `${cyan(`${heroName(e.hero)}: ${content.heroes[e.hero]!.bonusAction.name}`)} ${dim(`(${d20(e.bonus)}: rolled ${e.roll}${e.bonus ? ` + ${e.bonus} = ${e.roll + e.bonus}` : ""})`)} ${result}`;
    }
    case "guard": return `${heroName(e.hero)} guards${e.protects.length ? ` and covers ${list(e.protects)}` : ""}.`;
    case "support": return `${heroName(e.hero)} uses ${content.abilities[e.ability]!.name}${e.targets.some((t) => content.heroes[t]) ? ` on ${list(e.targets)}` : ""}.`;
    case "healed": return green(`  ${heroName(e.hero)} recovers ${e.amount} HP${e.stoodUp ? " and stands back up" : ""}.`);
    case "attack": {
      const roll = e.roll === null ? "cannot miss" : `${d20(e.bonus)}: rolled ${e.roll}${e.bonus ? ` + ${e.bonus} = ${e.roll + e.bonus}` : ""}${e.rerolled ? ", rerolled" : ""}`;
      const special = e.critical ? bold(green(" CRITICAL HIT, double dice!")) : e.roll === 1 ? red(" Natural 1...") : "";
      return `${bold(heroName(e.hero))}: ${content.abilities[e.ability]!.name} at ${enemyName(e.enemy)}, ${e.hit ? green("hit") : red("miss")} ${dim(`(${roll})`)}${special}`;
    }
    case "enemyDamaged": return `${e.opening ? cyan(`  ${heroName(e.opening)} made the opening: double dice!\n`) : ""}  ${bold(`${e.amount} ${e.type} damage`)} ${dim(`(${e.dice}: rolled ${e.rolled})`)}${e.reaction === "normal" ? "" : ` ${reactionText[e.reaction]}`}`;
    case "discovered": return cyan(`  Discovered: ${content.monsters[e.monster]!.name} and ${e.type}: ${reactionText[e.reaction]}`) + (e.reward ? cyan(`  (${heroName(e.hero)} gets +${e.reward} to hit on the next attack)`) : "");
    case "study": return `${heroName(e.hero)} studies ${enemyName(e.enemy)}: ${e.success ? green("success") : red("learns nothing")} ${dim(`(rolled ${e.roll})`)}`;
    case "taunt": return `  ${enemyName(e.enemy)} now has eyes only for ${heroName(e.hero)}.`;
    case "enemyDefeated": return green(bold(`  ${enemyName(e.enemy)} falls!`));
    case "enemyMove": return `${red(bold(enemyName(e.enemy)))}: ${monsterOf(e.enemy).moves.find((m) => m.id === e.move)!.name}`;
    case "empowered": return yellow(`  ${enemyName(e.enemy)} looks stronger: +${e.amount} damage on its next attack.`);
    case "enemyAttack": {
      const instead = e.insteadOf ? ` (covering ${heroName(e.insteadOf)})` : "";
      if (e.result === "dodged") return `  ${heroName(e.hero)}${instead} slips away.`;
      return `  ${heroName(e.hero)}${instead}: ${e.result === "hit" ? red(`-${e.damage} HP`) + (e.critical ? bold(red(" CRITICAL!")) : "") : "missed"}`;
    }
    case "downed": return red(bold(`  ${heroName(e.hero)} goes down!`));
    case "regenerated": return yellow(`${enemyName(e.enemy)} heals ${e.amount} HP.`);
    case "regenerationStopped": return green(`${e.type} stops ${enemyName(e.enemy)} from healing.`);
    case "ended": return e.outcome === "won" ? green(bold("\nVICTORY!")) : red(bold("\nThe party is defeated. Everyone survives, and what you learned stays with you."));
  }
}

const nameOf = (id: string) => (content.heroes[id] ? heroName(id) : enemyName(id));
const isUp = (id: string) => (state.heroes.find((h) => h.id === id) ?? state.enemies.find((e) => e.id === id)!).hp > 0;

function showTable(): void {
  const order = state.initiative.filter((x) => isUp(x.id)).map((x) => (x.id === current(state) ? bold(`[${nameOf(x.id)}]`) : nameOf(x.id)));
  console.log(`\n${bold(`--- Round ${state.round} ---`)}  ${order.join(" > ")}`);
  for (const e of state.enemies.filter((x) => x.hp > 0)) {
    const notes = [
      e.openedBy ? green(`OPEN thanks to ${heroName(e.openedBy)}`) : "", e.empowered ? yellow(`+${e.empowered} damage on its next attack`) : "", e.tauntedBy ? cyan(`eyes on ${heroName(e.tauntedBy)}`) : "",
      e.blinded ? cyan(`blinded: -${e.blinded.amount} to hit`) : "",
    ].filter(Boolean).join(", ");
    console.log(`  ${red(enemyName(e.id).padEnd(15))} ${e.hp}/${e.maxHp} HP  ${notes}`);
  }
  for (const h of state.heroes) {
    const notes = [
      h.hitBonus ? green(`+${h.hitBonus} to hit`) : "", h.guard ? cyan(`guarding${h.guard.covers.length ? ` ${list(h.guard.covers)}` : ""}`) : "",
      h.slipping ? cyan("ready to slip away") : "", h.heldBy ? cyan(`protected by ${heroName(h.heldBy)}`) : "",
    ].filter(Boolean).join(", ");
    console.log(`  ${heroName(h.id).padEnd(15)} ${h.hp > 0 ? `${h.hp}/${h.maxHp} HP` : red("DOWN")}  ${notes}`);
  }
}

function beliefText(b: Belief): string {
  return b.certainty === "unknown" ? cyan("?") : b.certainty === "probably" ? `probably ${reactionText[b.reaction]}` : reactionText[b.reaction];
}

/** Dice, damage range and what the party believes, for one attack on one enemy. */
function attackLine(heroId: string, a: AttackAbility, enemyId: string): string {
  const dice = damageDice(content, state, heroId, a, enemyId);
  const b = belief(knowledge, party, content, monsterOf(enemyId).id, a.type);
  const seen = b.certainty === "known" ? b.reaction : "normal"; // only certain knowledge changes the numbers
  const low = applyReaction(lowest(dice), seen), high = applyReaction(highest(dice), seen);
  return `${bold((low === high ? `${low}` : `${low}-${high}`).padStart(5))} damage ${dim(`(${diceText(dice)})`.padEnd(8))} ${beliefText(b)}`;
}

function abilityLabel(heroId: string, a: Ability): string {
  const name = a.name.padEnd(13), hero = content.heroes[heroId]!;
  switch (a.kind) {
    case "attack": {
      const { bonus, sure } = toHit(content, state, heroId, a);
      const enemies = state.enemies.filter((e) => e.hp > 0);
      const start = `${name} ${a.type.padEnd(9)} ${(sure ? "sure hit" : d20(bonus)).padEnd(8)}`;
      if (enemies.length === 1) return `${start} ${attackLine(heroId, a, enemies[0]!.id)}`;
      if (!a.area) return `${start} ${dim("pick a target")}`;
      return [`${start} ${bold("hits every enemy")}`, ...enemies.map((e) => `     ${enemyName(e.id).padEnd(15)} ${attackLine(heroId, a, e.id)}`)].join("\n");
    }
    case "protect": return `${name} take hits for up to ${a.allies} allies, at ${a.damageTaken * 100}% damage, until your next turn${a.rest ? " (then rests a turn)" : ""}`;
    case "blind": return `${name} enemy gets -${a.amount} to hit until your next turn`;
    case "heal": return `${name} heal ${lowest(healDice(hero, a))}-${highest(healDice(hero, a))} HP (${diceText(healDice(hero, a))}), also gets a downed ally back up`;
    case "rally": return `${name} allies get +${hero.stats[a.stat]} to hit on their next attack`;
  }
}

// ---- One hero's turn to choose ----
async function chooseFor(heroId: string): Promise<Choice> {
  const hero = content.heroes[heroId]!;
  const allies = state.heroes.filter((h) => h.id !== heroId);
  const allyOptions = (except: string[] = []) => allies.filter((h) => h.hp > 0 && !except.includes(h.id)).map((h) => ({ label: `${heroName(h.id)} (${h.hp} HP)`, value: h.id }));
  const enemies = state.enemies.filter((e) => e.hp > 0);
  const pickEnemy = async (attack?: AttackAbility) => enemies.length === 1 ? enemies[0]!.id : choose("Which enemy?", enemies.map((e) => ({
    label: `${enemyName(e.id).padEnd(15)} ${String(e.hp).padStart(2)} HP  ${attack ? attackLine(heroId, attack, e.id) : ""}`, value: e.id,
  })));
  let race: { ally?: string } | undefined;

  for (;;) {
    const me = state.heroes.find((h) => h.id === heroId)!;
    const weapon = content.weapons[hero.weapon]!;
    const options: Option<string>[] = hero.abilities.filter((id) => isReady(me, content.abilities[id]!)).map((id) => ({ label: abilityLabel(heroId, content.abilities[id]!), value: id }));
    options.push({ label: "Guard         half damage to you, and take hits for one ally, until your next turn", value: "guard" });
    options.push({ label: `Study         ${d20(hero.stats.wisdom)} to reveal something about a creature`, value: "study" });
    if (!state.bonusUsed) options.push({ label: cyan(`${`Bonus: ${hero.bonusAction.name}`} ${d20(hero.stats[hero.bonusAction.stat])} to ${hero.bonusAction.text} and open it up for a friend (then still act)`), value: "bonus" });
    if (!me.raceUsed && !race) options.push({ label: cyan(`${hero.raceAbility.name}: ${hero.raceAbility.text} (once, then still act)`), value: "race" });

    const action = await choose(`\n${bold(hero.name)} the ${hero.race}, ${me.hp} HP. ${dim(`${weapon.name}: ${weapon.text}`)}`, options);
    if (action === null) { race = undefined; continue; } // back also takes back an unused race ability

    if (action === "bonus") {
      const enemy = await pickEnemy();
      if (enemy === null) continue;
      const result = useBonus(content, state, heroId, enemy);
      state = result.state;
      console.log("");
      for (const e of result.events) console.log(describe(e));
      continue;
    }
    if (action === "race") {
      if (hero.raceAbility.id === "foresight") {
        const enemy = await pickEnemy();
        if (enemy === null) continue;
        const unknown = DAMAGE_TYPES.filter((t) => belief(knowledge, party, content, monsterOf(enemy).id, t).certainty !== "known");
        if (unknown.length === 0) { console.log(dim("You already know everything about it.")); continue; }
        const type = await choose("Look into which type?", unknown.map((t) => ({ label: t, value: t })));
        if (type === null) continue;
        const result = foresee(content, state, knowledge, heroId, enemy, type);
        state = result.state; knowledge = result.knowledge; saveKnowledge();
        console.log(cyan(`${hero.name} sees it: ${type} is `) + reactionText[result.reaction]);
      } else if (hero.raceAbility.id === "hold-the-line") {
        const ally = allyOptions().length ? await choose("Protect who?", allyOptions()) : null;
        if (ally !== null) race = { ally };
      } else race = {};
      continue;
    }

    const extra = race ? { race } : {};
    if (action === "guard") {
      if (allyOptions().length === 0) return { action, ...extra };
      const ally = await choose("Cover who?", [...allyOptions(), { label: "Nobody", value: "" }]);
      if (ally === null) continue;
      return { action, ...(ally ? { ally } : {}), ...extra };
    }
    if (action === "study") {
      const target = await pickEnemy();
      if (target === null) continue;
      return { action, target, ...extra };
    }

    const ability = content.abilities[action]!;
    const targets: string[] = [];
    let taunt = false;
    if (ability.kind === "attack" && ability.area) return { action: "ability", ability: action, targets, ...extra };
    if (ability.kind === "attack" || ability.kind === "blind") {
      const target = await pickEnemy(ability.kind === "attack" ? ability : undefined);
      if (target === null) continue;
      targets.push(target);
      if (ability.kind === "attack" && ability.weapon && canTaunt(weapon.effect)) {
        const answer = await choose("If it hits, make the enemy target you next?", [{ label: "No", value: false }, { label: "Yes", value: true }]);
        if (answer === null) continue;
        taunt = answer;
      }
    } else if (ability.kind === "heal") {
      const target = await choose("Heal who?", state.heroes.map((h) => ({ label: `${heroName(h.id)} (${h.hp}/${h.maxHp} HP)`, value: h.id })));
      if (target === null) continue;
      targets.push(target);
    } else if (ability.kind === "protect") {
      let back = false;
      while (targets.length < ability.allies && allyOptions(targets).length > 0) {
        const target = await choose(`Cover who? (${targets.length + 1} of ${ability.allies})`, allyOptions(targets));
        if (target === null) { back = true; break; }
        targets.push(target);
      }
      if (back) continue;
    }
    return { action: "ability", ability: action, targets, ...(taunt ? { taunt } : {}), ...extra };
  }
}

// ---- First time playing ----
const introFile = new URL("intro-seen", saveDir);
if (!existsSync(introFile)) {
  showHelp();
  await ask("Press Enter to start. Type h any time to see this again. ");
  mkdirSync(saveDir, { recursive: true });
  writeFileSync(introFile, "");
  console.log("");
}

// ---- The fight ----
let fight = args.fight;
while (fight === undefined) {
  fight = (await choose(bold("Pick a fight"), Object.values(content.encounters).map((e) => ({ label: e.name, value: e.id })))) ?? undefined;
}
const encounter = content.encounters[fight]!;
const kinds = [...new Set(encounter.monsters)].map((id) => content.monsters[id]!);
state = startFight(content, party, encounter.monsters, seed);
console.log(bold(`\n${encounter.intro}`));
for (const m of kinds) console.log(`${m.name}: ${m.clue}`);
console.log(dim(`\nTurns go in initiative order, and each one plays out right away. b = back, h = how to play, q = quit. Seed ${seed}.`));

console.log(`\n${bold("Initiative")}`);
for (const x of state.initiative) console.log(`  ${nameOf(x.id).padEnd(15)} ${dim(`${d20(x.bonus)}: rolled ${x.roll}, total`)} ${bold(String(x.roll + x.bonus))}`);

while (state.outcome === "ongoing") {
  let choice: Choice | undefined;
  if (isHeroTurn(state)) {
    showTable();
    choice = await chooseFor(current(state));
  }
  console.log("");
  const result = takeTurn(content, state, knowledge, choice);
  state = result.state; knowledge = result.knowledge;
  for (const e of result.events) console.log(describe(e));
  saveKnowledge();
}

for (const m of kinds) {
  console.log(`\nWhat the party knows about the ${m.name}:`);
  for (const t of DAMAGE_TYPES) {
    const b = belief(knowledge, party, content, m.id, t);
    console.log(`  ${t.padEnd(9)} ${b.certainty === "known" ? reactionText[b.reaction] : cyan("?")}`);
  }
}
console.log(dim(`\nSaved in ${fileURLToPath(saveFile)}. Use --forget to start fresh.`));
process.exit(0);
