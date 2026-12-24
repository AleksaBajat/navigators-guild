export const STATS = ["strength", "dexterity", "constitution", "intelligence", "wisdom", "charisma"] as const;
export type Stat = (typeof STATS)[number];

export const DAMAGE_TYPES = ["Blade", "Blunt", "Fire", "Frost", "Lightning", "Spirit"] as const;
export type DamageType = (typeof DAMAGE_TYPES)[number];

export const REACTIONS = ["weak", "normal", "resistant", "immune"] as const;
export type Reaction = (typeof REACTIONS)[number];

// ---- Content: plain data, loaded from content/ ----

export interface AttackAbility {
  id: string; name: string; kind: "attack";
  /** True for the ability that comes from the weapon. Only this one triggers the weapon effect. */
  weapon?: boolean;
  /** Hits every enemy, with a separate roll for each. */
  area?: boolean;
  type: DamageType;
  /** Added to the d20. Says how the hero attacks and has nothing to do with the type. */
  stat: Stat;
  /**
   * Spells roll their own dice, such as "2d6", and add nothing.
   * Weapon attacks leave this out: they roll the weapon's dice and add the stat.
   */
  dice?: string;
  /** Extra weapon damage. */
  modifier?: number;
}
export type SupportAbility =
  | { id: string; name: string; kind: "protect"; allies: number; /** 0.25 = the protector takes a quarter of the damage */ damageTaken: number }
  | { id: string; name: string; kind: "blind"; amount: number }
  | { id: string; name: string; kind: "heal"; dice: string; stat: Stat }
  | { id: string; name: string; kind: "rally"; stat: Stat };
/** With "rest", an ability cannot be used two turns in a row. */
export type Ability = (AttackAbility | SupportAbility) & { rest?: boolean };

export type WeaponEffect =
  | { kind: "grudge"; amount: number }
  | { kind: "unhurt"; amount: number }
  | { kind: "patient" }
  | { kind: "taunt" };
export interface Weapon {
  id: string; name: string; level: number;
  /** Damage dice at level 1, such as "1d8". Each level above 1 adds 1. */
  dice: string;
  flavor: string; text: string; effect: WeaponEffect;
}

export type RaceAbilityId = "hold-the-line" | "slip-away" | "foresight" | "second-try";
export interface Hero {
  id: string; name: string; race: string;
  stats: Record<Stat, number>;
  weapon: string; abilities: string[];
  raceAbility: { id: RaceAbilityId; name: string; text: string };
  /** Used once per turn, before the action: a check that opens an enemy up for a friend. */
  bonusAction: { name: string; text: string; stat: Stat };
}

/** Moves are picked at random. A move with weight 2 comes up twice as often as one with weight 1. */
export type MonsterMove = { id: string; name: string; weight: number } & (
  | { target: "one" | "all"; dice: string }
  /** Strengthens every other enemy: their next damage gets this bonus. Never picked when alone. */
  | { target: "allies"; empower: number }
);
export interface Encounter { id: string; name: string; intro: string; monsters: string[] }
export interface Monster {
  id: string; name: string; family: string; level: number; clue: string;
  hp: number; defense: number; toHit: number;
  /** Added to its d20 when turn order is rolled. */
  initiative: number;
  /** How hard it is to open up, by the attribute used. */
  openings: Partial<Record<Stat, number>>;
  /** Types not listed here are "normal". */
  reactions: Partial<Record<DamageType, Reaction>>;
  moves: MonsterMove[];
  traits: { kind: "regenerate"; amount: number; stoppedBy: DamageType }[];
}

export interface Content {
  abilities: Record<string, Ability>;
  weapons: Record<string, Weapon>;
  heroes: Record<string, Hero>;
  monsters: Record<string, Monster>;
  encounters: Record<string, Encounter>;
}

// ---- Fight state: plain data, safe to save or send over the network ----

export interface HeroState {
  id: string; hp: number; maxHp: number;
  raceUsed: boolean;
  /** Added to the hit roll of this hero's next attack, then gone. */
  hitBonus: number;
  hurtSinceLastTurn: boolean;
  guardedLastTurn: boolean;
  /** Id of the enemy that last damaged this hero. */
  lastHitBy: string | null;
  /** The ability used last turn, if any. */
  lastAbility: string | null;
  /** Guard or Shield Wall. Lasts until this hero's next turn. damageTaken 0.5 = half damage. */
  guard: { damageTaken: number; covers: string[] } | null;
  /** Slip Away is ready: the next attack that would hit misses instead. */
  slipping: boolean;
  /** Hold the Line: this hero takes the next attack aimed here. */
  heldBy: string | null;
}
export interface EnemyState {
  /** Unique in this fight. */
  id: string;
  monster: string; hp: number; maxHp: number;
  /** This hero is the certain target of its next single-target move. */
  tauntedBy: string | null;
  /** Added to the damage of its next attack. */
  empowered: number;
  /** Penalty to its hit rolls, until the next turn of the hero who caused it. */
  blinded: { by: string; amount: number } | null;
  /** Opened up by this hero: the next single-target hit by someone else rolls double dice. Ends on the opener's next turn. */
  openedBy: string | null;
  /** Damage types that hit it since its last turn. */
  hitBy: DamageType[];
}
export interface FightState {
  round: number;
  rng: number;
  heroes: HeroState[];
  enemies: EnemyState[];
  /** Everyone in the fight, fastest first. Rolled once, at the start. */
  initiative: { id: string; roll: number; bonus: number }[];
  /** Whose turn it is: a position in initiative. */
  turn: number;
  /** Whether the bonus action of this turn is spent. */
  bonusUsed: boolean;
  outcome: "ongoing" | "won" | "lost";
}

export type Choice = {
  /** Use the once-per-episode race ability on top of the action. Hold the Line needs an ally. */
  race?: { ally?: string };
} & (
  | { action: "ability"; ability: string; targets: string[]; taunt?: boolean }
  | { action: "guard"; ally?: string }
  | { action: "study"; target: string }
);

/**
 * What happened, in order. Never put a hidden number (such as a monster's defense) in here,
 * because these events go to every player.
 * Screens (terminal, browser, narrator) turn these into words.
 */
export type FightEvent =
  | { kind: "attack"; hero: string; ability: string; enemy: string; roll: number | null; bonus: number; hit: boolean; critical: boolean; rerolled: boolean }
  | { kind: "bonus"; hero: string; enemy: string; roll: number; bonus: number; success: boolean; backfired: boolean }
  | { kind: "enemyDamaged"; enemy: string; /** The friend who made the opening, if there was one. */ opening: string | null; dice: string; rolled: number; amount: number; type: DamageType; reaction: Reaction }
  | { kind: "enemyDefeated"; enemy: string }
  | { kind: "discovered"; hero: string; monster: string; type: DamageType; reaction: Reaction; reward: number }
  | { kind: "study"; hero: string; enemy: string; roll: number; success: boolean }
  | { kind: "guard"; hero: string; protects: string[] }
  | { kind: "support"; hero: string; ability: string; targets: string[] }
  | { kind: "healed"; hero: string; amount: number; stoodUp: boolean }
  | { kind: "race"; hero: string; ability: RaceAbilityId; ally?: string }
  | { kind: "taunt"; hero: string; enemy: string }
  | { kind: "empowered"; enemy: string; by: string; amount: number }
  | { kind: "enemyMove"; enemy: string; move: string }
  | { kind: "enemyAttack"; enemy: string; hero: string; insteadOf?: string; result: "hit" | "miss" | "dodged"; roll: number; critical: boolean; damage: number }
  | { kind: "downed"; hero: string }
  | { kind: "regenerated"; enemy: string; amount: number }
  | { kind: "regenerationStopped"; enemy: string; type: DamageType }
  | { kind: "ended"; outcome: "won" | "lost" };
