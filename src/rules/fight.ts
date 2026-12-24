import { chance, critical, diceText, parseDice, Rng, rollDice, succeeds, type Dice } from "./dice.ts";
import { knows, learn, trueReaction, type Knowledge } from "./knowledge.ts";
import { DAMAGE_TYPES } from "./types.ts";
import type {
  Ability, AttackAbility, Choice, Content, DamageType, EnemyState, FightEvent, FightState, Hero, HeroState, Monster, MonsterMove, Reaction, Stat,
} from "./types.ts";
import { canTaunt, cannotMiss, damageBonus } from "./weaponEffects.ts";

export const STUDY_DIFFICULTY = 12;
export const DISCOVERY_REWARD = 1;
export const GUARD_DAMAGE_TAKEN = 0.5;
export const DEFAULT_OPENING_DIFFICULTY = 12;
const MULTIPLIER: Record<Reaction, number> = { weak: 2, normal: 1, resistant: 0.5, immune: 0 };

export const maxHp = (hero: Hero): number => 16 + 2 * hero.stats.constitution;
export const heroDefense = (hero: Hero): number => 10 + hero.stats.dexterity;

function get<T>(table: Record<string, T>, id: string, what: string): T {
  const found = Object.hasOwn(table, id) ? table[id] : undefined;
  if (!found) throw new Error(`Unknown ${what}: ${id}`);
  return found;
}
const byId = <T extends { id: string }>(list: T[], id: string, what: string): T => {
  const found = list.find((x) => x.id === id);
  if (!found) throw new Error(`Unknown ${what}: ${id}`);
  return found;
};
const standing = (state: FightState) => state.heroes.filter((h) => h.hp > 0);
const alive = (state: FightState) => state.enemies.filter((e) => e.hp > 0);

export function startFight(content: Content, heroIds: string[], monsterIds: string[], seed: number): FightState {
  const rng = new Rng(seed);
  const heroes: HeroState[] = heroIds.map((id) => {
    const hp = maxHp(get(content.heroes, id, "hero"));
    return {
      id, hp, maxHp: hp, raceUsed: false, hitBonus: 0, hurtSinceLastTurn: false, guardedLastTurn: false,
      lastHitBy: null, lastAbility: null, guard: null, slipping: false, heldBy: null,
    };
  });
  const enemies: EnemyState[] = monsterIds.map((monster, i) => {
    const hp = get(content.monsters, monster, "monster").hp;
    return { id: `${monster}#${i + 1}`, monster, hp, maxHp: hp, tauntedBy: null, empowered: 0, blinded: null, openedBy: null, hitBy: [] };
  });
  const initiative = [
    ...heroes.map((h) => ({ id: h.id, roll: rng.d20(), bonus: get(content.heroes, h.id, "hero").stats.dexterity })),
    ...enemies.map((e) => ({ id: e.id, roll: rng.d20(), bonus: get(content.monsters, e.monster, "monster").initiative })),
  ];
  // On a tie the higher bonus goes first, and heroes go before enemies.
  initiative.sort((x, y) => y.roll + y.bonus - (x.roll + x.bonus) || y.bonus - x.bonus);
  return { round: 1, rng: rng.state, heroes, enemies, initiative, turn: 0, bonusUsed: false, outcome: "ongoing" };
}

/** Id of the hero or enemy whose turn it is. */
export const current = (state: FightState): string => state.initiative[state.turn]!.id;
export const isHeroTurn = (state: FightState): boolean => state.heroes.some((h) => h.id === current(state));

/** The d20 bonus shown to the player. "sure" means it cannot miss, so nothing is rolled. */
export function toHit(content: Content, state: FightState, heroId: string, ability: AttackAbility): { bonus: number; sure: boolean } {
  const hero = get(content.heroes, heroId, "hero");
  const heroState = byId(state.heroes, heroId, "hero");
  return {
    bonus: hero.stats[ability.stat] + heroState.hitBonus,
    sure: !!ability.weapon && cannotMiss(get(content.weapons, hero.weapon, "weapon").effect, heroState),
  };
}

/** The real chance to hit. For bots and balancing only: it gives away the monster's defense. */
export function hitChance(content: Content, state: FightState, heroId: string, ability: AttackAbility, enemyId: string): number {
  const { bonus, sure } = toHit(content, state, heroId, ability);
  return sure ? 1 : chance(bonus, get(content.monsters, byId(state.enemies, enemyId, "enemy").monster, "monster").defense);
}

/** A friend's opening doubles the dice of a single-target attack. You cannot use your own. */
export function usesOpening(ability: AttackAbility, heroId: string, enemy: EnemyState): boolean {
  return !ability.area && enemy.openedBy !== null && enemy.openedBy !== heroId;
}

/** Damage dice before the creature's reaction, with every bonus included. Spells use only their own dice. */
export function damageDice(content: Content, state: FightState, heroId: string, ability: AttackAbility, enemyId: string): Dice {
  const enemy = byId(state.enemies, enemyId, "enemy");
  const times = usesOpening(ability, heroId, enemy) ? 2 : 1;
  if (ability.dice) { const spell = parseDice(ability.dice); return { ...spell, count: spell.count * times }; }
  const hero = get(content.heroes, heroId, "hero");
  const weapon = get(content.weapons, hero.weapon, "weapon");
  const dice = parseDice(weapon.dice);
  const extra = damageBonus(weapon.effect, byId(state.heroes, heroId, "hero"), enemy);
  return { ...dice, count: dice.count * times, plus: dice.plus + weapon.level - 1 + hero.stats[ability.stat] + (ability.modifier ?? 0) + extra };
}

export function healDice(hero: Hero, ability: { dice: string; stat: Stat }): Dice {
  const dice = parseDice(ability.dice);
  return { ...dice, plus: dice.plus + hero.stats[ability.stat] };
}

export function applyReaction(damage: number, reaction: Reaction): number {
  return Math.floor(damage * MULTIPLIER[reaction]);
}

/** The Elf's race ability. Free, used before choosing, and only the Elf learns the answer. */
export function foresee(
  content: Content, state: FightState, knowledge: Knowledge, heroId: string, enemyId: string, type: DamageType,
): { state: FightState; knowledge: Knowledge; reaction: Reaction } {
  const s = structuredClone(state), k = structuredClone(knowledge);
  const hero = byId(s.heroes, heroId, "hero");
  if (get(content.heroes, heroId, "hero").raceAbility.id !== "foresight") throw new Error(`${heroId} does not have Foresight`);
  if (hero.raceUsed) throw new Error(`${heroId} already used their race ability`);
  if (s.outcome !== "ongoing" || current(s) !== heroId) throw new Error("Foresight can only be used on your turn");
  const enemy = byId(s.enemies, enemyId, "enemy");
  const reaction = trueReaction(get(content.monsters, enemy.monster, "monster"), type);
  hero.raceUsed = true;
  learn(k, heroId, enemy.monster, type, reaction);
  return { state: s, knowledge: k, reaction };
}

/**
 * The bonus action: once per turn, before the action. Success opens an enemy up for a friend.
 * A natural 1 backfires: the enemy goes after this hero instead.
 */
export function useBonus(content: Content, before: FightState, heroId: string, enemyId: string): { state: FightState; events: FightEvent[] } {
  const state = structuredClone(before);
  if (state.outcome !== "ongoing" || current(state) !== heroId) throw new Error("A bonus action can only be used on your turn");
  if (state.bonusUsed) throw new Error("The bonus action is already used this turn");
  const enemy = byId(state.enemies, enemyId, "enemy");
  if (enemy.hp <= 0) throw new Error("Pick a living enemy");
  const hero = get(content.heroes, heroId, "hero");
  const { stat } = hero.bonusAction;
  const rng = new Rng(state.rng);
  const roll = rng.d20(), bonus = hero.stats[stat];
  const success = succeeds(roll, bonus, get(content.monsters, enemy.monster, "monster").openings[stat] ?? DEFAULT_OPENING_DIFFICULTY);
  const backfired = roll === 1;
  if (success) enemy.openedBy = heroId;
  if (backfired) enemy.tauntedBy = heroId;
  state.bonusUsed = true;
  state.rng = rng.state;
  return { state, events: [{ kind: "bonus", hero: heroId, enemy: enemyId, roll, bonus, success, backfired }] };
}

/** False while an ability rests after being used last turn. */
export const isReady = (hero: HeroState, ability: Ability): boolean => !(ability.rest && hero.lastAbility === ability.id);

/** Throws if a choice is not allowed. The server must never trust what a phone sends. */
export function checkChoice(content: Content, state: FightState, heroId: string, choice: Choice): void {
  const hero = get(content.heroes, heroId, "hero");
  const heroState = byId(state.heroes, heroId, "hero");
  if (state.outcome !== "ongoing") throw new Error("The fight is over");
  if (current(state) !== heroId) throw new Error(`It is not ${hero.name}'s turn`);
  const ally = (id: string) => {
    byId(state.heroes, id, "ally");
    if (id === heroId) throw new Error("Pick someone else, not yourself");
  };
  const enemy = (id: string | undefined) => {
    if (id === undefined || byId(state.enemies, id, "enemy").hp <= 0) throw new Error("Pick a living enemy");
  };

  if (choice.race) {
    if (heroState.raceUsed) throw new Error(`${hero.name} already used ${hero.raceAbility.name}`);
    if (hero.raceAbility.id === "foresight") throw new Error("Foresight is used before choosing");
    if (hero.raceAbility.id === "hold-the-line") {
      if (!choice.race.ally) throw new Error("Hold the Line needs an ally");
      ally(choice.race.ally);
    }
  }
  if (choice.action === "guard") { if (choice.ally !== undefined) ally(choice.ally); return; }
  if (choice.action === "study") { enemy(choice.target); return; }

  if (!hero.abilities.includes(choice.ability)) throw new Error(`${hero.name} does not have ${choice.ability}`);
  const ability = get(content.abilities, choice.ability, "ability");
  if (!isReady(heroState, ability)) throw new Error(`${ability.name} needs a turn of rest`);
  const count = (min: number, max: number) => {
    if (choice.targets.length < min || choice.targets.length > max) throw new Error(`${ability.name} has the wrong number of targets`);
    if (new Set(choice.targets).size !== choice.targets.length) throw new Error("Targets must be different");
  };
  switch (ability.kind) {
    case "attack": if (ability.area) { count(0, 0); break; } // otherwise the same as blind
    case "blind": count(1, 1); enemy(choice.targets[0]); break;
    case "heal": count(1, 1); byId(state.heroes, choice.targets[0]!, "ally"); break;
    case "protect": count(0, ability.allies); choice.targets.forEach(ally); break;
    case "rally": count(0, 0); break;
  }
}

export interface TurnResult { state: FightState; knowledge: Knowledge; events: FightEvent[] }

/**
 * Plays the current turn and moves on to the next one. Nothing passed in is changed.
 * On a hero's turn a choice is required. On an enemy's turn it must be left out.
 */
export function takeTurn(content: Content, before: FightState, knowledgeBefore: Knowledge, choice?: Choice): TurnResult {
  if (before.outcome !== "ongoing") throw new Error("The fight is over");
  const t: Turn = {
    content, state: structuredClone(before), knowledge: structuredClone(knowledgeBefore), events: [], rng: new Rng(before.rng),
  };
  const id = current(t.state);
  const hero = t.state.heroes.find((h) => h.id === id);
  if (hero) {
    if (!choice) throw new Error(`${id} has not chosen yet`);
    checkChoice(content, t.state, id, choice);
    heroTurn(t, hero, choice);
  } else {
    if (choice) throw new Error("Enemies choose for themselves");
    enemyTurn(t, byId(t.state.enemies, id, "enemy"));
  }

  const { state } = t;
  if (alive(state).length === 0) state.outcome = "won";
  else if (standing(state).length === 0) state.outcome = "lost";
  if (state.outcome === "won") for (const h of state.heroes) h.hp = Math.max(1, h.hp);
  if (state.outcome === "ongoing") nextTurn(state);
  else t.events.push({ kind: "ended", outcome: state.outcome });
  state.rng = t.rng.state;
  return { state, knowledge: t.knowledge, events: t.events };
}

/** Everything a turn works on. */
interface Turn { content: Content; state: FightState; knowledge: Knowledge; events: FightEvent[]; rng: Rng }

function nextTurn(state: FightState): void {
  state.bonusUsed = false;
  for (;;) {
    state.turn += 1;
    if (state.turn === state.initiative.length) { state.turn = 0; state.round += 1; }
    const id = current(state);
    const hero = state.heroes.find((h) => h.id === id);
    if (hero) {
      // Things that last "until your next turn" end now, even if the hero is down and cannot act.
      hero.guard = null;
      for (const e of state.enemies) {
        if (e.blinded?.by === id) e.blinded = null;
        if (e.openedBy === id) e.openedBy = null;
      }
    }
    if ((hero ?? byId(state.enemies, id, "enemy")).hp > 0) return;
  }
}

const giveHitBonus = (heroes: HeroState[], amount: number) => {
  for (const h of heroes) h.hitBonus = Math.max(h.hitBonus, amount);
};

/** Everyone in the party learns, awake or not. Only news to the whole party earns the finder a reward. */
function discover({ state, knowledge, events }: Turn, finder: HeroState, monster: Monster, type: DamageType): void {
  const isNew = !state.heroes.some((h) => knows(knowledge, h.id, monster.id, type));
  const reaction = trueReaction(monster, type);
  for (const h of state.heroes) learn(knowledge, h.id, monster.id, type, reaction);
  if (!isNew) return;
  const reward = reaction === "normal" ? 0 : DISCOVERY_REWARD;
  giveHitBonus([finder], reward);
  events.push({ kind: "discovered", hero: finder.id, monster: monster.id, type, reaction, reward });
}

function heroTurn(t: Turn, h: HeroState, choice: Choice): void {
  const { content, state, events, rng } = t;
  const hero = get(content.heroes, h.id, "hero");
  let canReroll = false;

  if (choice.race) {
    const race = hero.raceAbility.id;
    h.raceUsed = true;
    events.push({ kind: "race", hero: h.id, ability: race, ...(choice.race.ally ? { ally: choice.race.ally } : {}) });
    if (race === "slip-away") h.slipping = true;
    if (race === "second-try") canReroll = true;
    if (race === "hold-the-line") byId(state.heroes, choice.race.ally!, "ally").heldBy = h.id;
  }
  const roll = (bonus: number, needed: number) => {
    let value = rng.d20(), rerolled = false;
    if (canReroll && !succeeds(value, bonus, needed)) { value = rng.d20(); rerolled = true; canReroll = false; }
    return { value, rerolled, success: succeeds(value, bonus, needed) };
  };

  if (choice.action === "guard") {
    h.guard = { damageTaken: GUARD_DAMAGE_TAKEN, covers: choice.ally ? [choice.ally] : [] };
    events.push({ kind: "guard", hero: h.id, protects: h.guard.covers });
  } else if (choice.action === "study") {
    const enemy = byId(state.enemies, choice.target, "enemy");
    const monster = get(content.monsters, enemy.monster, "monster");
    const r = roll(hero.stats.wisdom, STUDY_DIFFICULTY);
    events.push({ kind: "study", hero: h.id, enemy: enemy.id, roll: r.value, success: r.success });
    const unknown = DAMAGE_TYPES.filter((type) => !state.heroes.some((p) => knows(t.knowledge, p.id, monster.id, type)));
    const useful = unknown.filter((type) => trueReaction(monster, type) !== "normal");
    if (r.success && unknown.length > 0) discover(t, h, monster, rng.pick(useful.length > 0 ? useful : unknown));
  } else {
    const ability = get(content.abilities, choice.ability, "ability");
    if (ability.kind !== "attack") events.push({ kind: "support", hero: h.id, ability: ability.id, targets: choice.targets });
    switch (ability.kind) {
      case "attack": attack(t, h, ability, choice.targets, !!choice.taunt, roll); break;
      case "protect": h.guard = { damageTaken: ability.damageTaken, covers: choice.targets }; break;
      case "blind": byId(state.enemies, choice.targets[0]!, "enemy").blinded = { by: h.id, amount: ability.amount }; break;
      case "rally": giveHitBonus(state.heroes.filter((o) => o !== h), hero.stats[ability.stat]); break;
      case "heal": {
        const target = byId(state.heroes, choice.targets[0]!, "hero");
        const amount = Math.min(rollDice(healDice(hero, ability), rng), target.maxHp - target.hp);
        const stoodUp = target.hp === 0;
        target.hp += amount;
        events.push({ kind: "healed", hero: target.id, amount, stoodUp });
        break;
      }
    }
  }
  h.hurtSinceLastTurn = false;
  h.guardedLastTurn = h.guard !== null;
  h.lastAbility = choice.action === "ability" ? choice.ability : null;
}

function attack(
  t: Turn, h: HeroState, ability: AttackAbility, targetIds: string[], taunt: boolean,
  roll: (bonus: number, needed: number) => { value: number; rerolled: boolean; success: boolean },
): void {
  const { content, state, events, rng } = t;
  const effect = get(content.weapons, get(content.heroes, h.id, "hero").weapon, "weapon").effect;
  const { bonus, sure } = toHit(content, state, h.id, ability);
  h.hitBonus = 0; // used up now, so a discovery below counts for the next attack
  for (const enemy of alive(state)) {
    if (!ability.area && enemy.id !== targetIds[0]) continue;
    const monster = get(content.monsters, enemy.monster, "monster");
    const r = sure ? { value: null, rerolled: false, success: true } : roll(bonus, monster.defense);
    const crit = r.value === 20;
    events.push({ kind: "attack", hero: h.id, ability: ability.id, enemy: enemy.id, roll: r.value, bonus, hit: r.success, critical: crit, rerolled: r.rerolled });
    if (r.success) {
      const reaction = trueReaction(monster, ability.type);
      const normal = damageDice(content, state, h.id, ability, enemy.id);
      const opening = usesOpening(ability, h.id, enemy) ? enemy.openedBy : null;
      // A critical hit adds the normal dice once more, also on top of an opening.
      const dice = !crit ? normal : opening ? { ...normal, count: normal.count * 1.5 } : critical(normal);
      if (opening) enemy.openedBy = null;
      const rolled = rollDice(dice, rng);
      const amount = applyReaction(rolled, reaction);
      enemy.hp = Math.max(0, enemy.hp - amount);
      enemy.hitBy.push(ability.type);
      events.push({ kind: "enemyDamaged", enemy: enemy.id, opening, dice: diceText(dice), rolled, amount, type: ability.type, reaction });
      if (ability.weapon && taunt && canTaunt(effect) && enemy.hp > 0) {
        enemy.tauntedBy = h.id;
        events.push({ kind: "taunt", hero: h.id, enemy: enemy.id });
      }
    }
    discover(t, h, monster, ability.type); // a miss teaches too
    if (enemy.hp === 0) events.push({ kind: "enemyDefeated", enemy: enemy.id });
  }
}

function enemyTurn({ content, state, events, rng }: Turn, enemy: EnemyState): void {
  const monster = get(content.monsters, enemy.monster, "monster");

  for (const trait of monster.traits) {
    if (enemy.hp === enemy.maxHp) continue;
    if (enemy.hitBy.includes(trait.stoppedBy)) {
      events.push({ kind: "regenerationStopped", enemy: enemy.id, type: trait.stoppedBy });
    } else {
      const amount = Math.min(trait.amount, enemy.maxHp - enemy.hp);
      enemy.hp += amount;
      events.push({ kind: "regenerated", enemy: enemy.id, amount });
    }
  }
  enemy.hitBy = [];

  // Decided only now, so nothing about it can leak to a player's screen beforehand.
  const move = pickMove(monster, rng, alive(state).length > 1);
  const wanted = enemy.tauntedBy;
  enemy.tauntedBy = null;
  events.push({ kind: "enemyMove", enemy: enemy.id, move: move.id });
  if (move.target === "allies") {
    for (const other of alive(state)) {
      if (other === enemy) continue;
      other.empowered = Math.max(other.empowered, move.empower);
      events.push({ kind: "empowered", enemy: other.id, by: enemy.id, amount: move.empower });
    }
    return;
  }

  const dice = parseDice(move.dice);
  dice.plus += enemy.empowered;
  enemy.empowered = 0;
  let targets = standing(state);
  if (move.target === "one") targets = [targets.find((h) => h.id === wanted) ?? rng.pick(targets)];
  for (const aimed of targets) {
    // Hold the Line comes first, then anyone guarding this hero.
    const holder = standing(state).find((h) => h.id === aimed.heldBy);
    if (holder) aimed.heldBy = null;
    const protector = holder ?? standing(state).find((h) => h.guard?.covers.includes(aimed.id));
    const target = protector ?? aimed;
    if (target.hp <= 0) continue;
    const result = { kind: "enemyAttack" as const, enemy: enemy.id, hero: target.id, ...(protector ? { insteadOf: aimed.id } : {}) };
    const value = rng.d20();
    const hit = succeeds(value, monster.toHit - (enemy.blinded?.amount ?? 0), heroDefense(get(content.heroes, target.id, "hero")));
    if (hit && target.slipping) {
      target.slipping = false;
      events.push({ ...result, result: "dodged", roll: value, critical: false, damage: 0 });
      continue;
    }
    const rolled = hit ? rollDice(value === 20 ? critical(dice) : dice, rng) : 0;
    const damage = Math.min(target.hp, Math.floor(rolled * (target.guard?.damageTaken ?? 1)));
    events.push({ ...result, result: hit ? "hit" : "miss", roll: value, critical: value === 20, damage });
    if (damage === 0) continue;
    target.hp -= damage;
    target.lastHitBy = enemy.id;
    target.hurtSinceLastTurn = true;
    if (target.hp > 0) continue;
    target.guard = null;
    events.push({ kind: "downed", hero: target.id });
  }
}

function pickMove(monster: Monster, rng: Rng, hasAllies: boolean): MonsterMove {
  const moves = monster.moves.filter((m) => hasAllies || m.target !== "allies");
  let left = rng.next() * moves.reduce((sum, m) => sum + m.weight, 0);
  for (const move of moves) if ((left -= move.weight) < 0) return move;
  return moves.at(-1)!;
}
