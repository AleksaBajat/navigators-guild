//! What the world is made of: plain data, read from content/.

use crate::dice::Dice;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stat { Strength, Dexterity, Constitution, Intelligence, Wisdom, Charisma }

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum DamageType { Blade, Blunt, Fire, Frost, Lightning, Spirit }
impl DamageType { pub const ALL: [DamageType; 6] = [Self::Blade, Self::Blunt, Self::Fire, Self::Frost, Self::Lightning, Self::Spirit]; }

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reaction { Weak, Normal, Resistant, Immune }
impl Reaction {
    pub fn apply(self, damage: i32) -> i32 {
        match self { Reaction::Weak => damage * 2, Reaction::Normal => damage, Reaction::Resistant => damage / 2, Reaction::Immune => 0 }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Ability { pub id: String, pub name: String, /** Cannot be used two turns in a row. */ #[serde(default)] pub rest: bool, #[serde(flatten)] pub kind: AbilityKind }

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum AbilityKind {
    Attack(Attack),
    Protect { allies: usize, /** 0.25 = the protector takes a quarter of the damage. */ #[serde(rename = "damageTaken")] damage_taken: f64 },
    Blind { amount: i32 },
    Heal { dice: Dice, stat: Stat },
    Rally { stat: Stat },
}

#[derive(Clone, Debug, Deserialize)]
pub struct Attack {
    /// Hits every enemy, with a separate roll for each.
    #[serde(default)] pub area: bool,
    #[serde(rename = "type")] pub damage_type: DamageType,
    /// Added to the d20. Says how the hero attacks and has nothing to do with the type.
    pub stat: Stat,
    /// Spells roll their own dice and add nothing. Without dice it is a weapon attack: weapon dice + stat + weapon effect.
    pub dice: Option<Dice>,
    /// Extra weapon damage.
    #[serde(default)] pub modifier: i32,
}
impl Attack { pub fn is_weapon(&self) -> bool { self.dice.is_none() } }

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum WeaponEffect {
    /// More damage against whoever hit you last.
    Grudge { amount: i32 },
    /// More damage if nothing hurt you since your last turn.
    Unhurt { amount: i32 },
    /// Cannot miss after a turn of guarding.
    Patient,
    /// On a hit, may make the enemy target you next.
    Taunt,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Weapon { pub id: String, pub name: String, pub level: i32, pub dice: Dice, pub text: String, pub flavor: String, pub effect: WeaponEffect }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RaceAbilityId { HoldTheLine, SlipAway, Foresight, SecondTry }

#[derive(Clone, Debug, Deserialize)]
pub struct RaceAbility { pub id: RaceAbilityId, pub name: String, pub text: String }

/// Used once per turn, before the action: a check that opens an enemy up for a friend.
#[derive(Clone, Debug, Deserialize)]
pub struct BonusAction { pub name: String, pub text: String, pub stat: Stat }

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hero {
    pub id: String, pub name: String, pub race: String,
    pub stats: BTreeMap<Stat, i32>,
    pub weapon: String, pub abilities: Vec<String>,
    pub bonus_action: BonusAction, pub race_ability: RaceAbility,
}
impl Hero {
    pub fn stat(&self, stat: Stat) -> i32 { self.stats.get(&stat).copied().unwrap_or(0) }
    pub fn max_hp(&self) -> i32 { 16 + 2 * self.stat(Stat::Constitution) }
    pub fn defense(&self) -> i32 { 10 + self.stat(Stat::Dexterity) }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Move { pub id: String, pub name: String, /** Moves are picked at random; 2 comes up twice as often as 1. */ pub weight: f64, #[serde(flatten)] pub kind: MoveKind }

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "target", rename_all = "lowercase")]
pub enum MoveKind {
    One { dice: Dice },
    All { dice: Dice },
    /// Every other enemy's next damage gets this bonus. Never picked when alone.
    Allies { empower: i32 },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Trait { Regenerate { amount: i32, #[serde(rename = "stoppedBy")] stopped_by: DamageType } }

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Monster {
    pub id: String, pub name: String, pub family: String, pub level: i32, pub clue: String,
    pub hp: i32, pub defense: i32, pub to_hit: i32, pub initiative: i32,
    /// How hard it is to open up, by the attribute used.
    pub openings: BTreeMap<Stat, i32>,
    /// Types not listed are normal.
    pub reactions: BTreeMap<DamageType, Reaction>,
    pub moves: Vec<Move>, pub traits: Vec<Trait>,
}
impl Monster { pub fn reaction(&self, t: DamageType) -> Reaction { self.reactions.get(&t).copied().unwrap_or(Reaction::Normal) } }

#[derive(Clone, Debug, Deserialize)]
pub struct Encounter { pub id: String, pub name: String, pub intro: String, pub monsters: Vec<String> }

#[derive(Clone, Debug)]
pub struct Content { pub abilities: Vec<Ability>, pub weapons: Vec<Weapon>, pub heroes: Vec<Hero>, pub monsters: Vec<Monster>, pub encounters: Vec<Encounter> }

macro_rules! find {
    ($name:ident, $list:ident, $type:ty) => {
        /// Panics on an unknown id. Ids inside content are checked when it loads; check ids from players first.
        pub fn $name(&self, id: &str) -> &$type { self.$list.iter().find(|x| x.id == id).unwrap_or_else(|| panic!("unknown {}: {id}", stringify!($name))) }
    };
}

impl Content {
    find!(ability, abilities, Ability);
    find!(weapon, weapons, Weapon);
    find!(hero, heroes, Hero);
    find!(monster, monsters, Monster);
    find!(encounter, encounters, Encounter);

    /// The classic fantasy world. Built into the program, so there are no loose files to lose.
    pub fn fantasy() -> Content {
        macro_rules! read { ($file:literal) => { serde_json::from_str(include_str!(concat!("../../content/fantasy/", $file))).unwrap_or_else(|e| panic!("mistake in {}: {e}", $file)) }; }
        let content = Content { abilities: read!("abilities.json"), weapons: read!("weapons.json"), heroes: read!("heroes.json"), monsters: read!("monsters.json"), encounters: read!("encounters.json") };
        let problems = content.problems();
        assert!(problems.is_empty(), "problems in the fantasy world:\n- {}", problems.join("\n- "));
        content
    }

    /// Mistakes that reading the files alone does not catch.
    pub fn problems(&self) -> Vec<String> {
        let mut out = vec![];
        for h in &self.heroes {
            if !self.weapons.iter().any(|w| w.id == h.weapon) { out.push(format!("hero {}: unknown weapon {}", h.id, h.weapon)); }
            let mut weapon_attacks = 0;
            for id in &h.abilities {
                match self.abilities.iter().find(|a| a.id == *id) {
                    None => out.push(format!("hero {}: unknown ability {id}", h.id)),
                    Some(Ability { kind: AbilityKind::Attack(a), .. }) if a.is_weapon() => weapon_attacks += 1,
                    _ => {}
                }
            }
            if weapon_attacks != 1 { out.push(format!("hero {}: needs exactly one weapon attack", h.id)); }
        }
        for m in &self.monsters {
            if m.hp < 1 || m.clue.is_empty() { out.push(format!("monster {}: needs hp and a clue", m.id)); }
            if !m.moves.iter().any(|x| !matches!(x.kind, MoveKind::Allies { .. })) { out.push(format!("monster {}: needs an attack", m.id)); }
            for x in &m.moves { if x.weight <= 0.0 { out.push(format!("monster {}: move {} needs a weight above 0", m.id, x.id)); } }
        }
        for e in &self.encounters {
            if e.monsters.is_empty() { out.push(format!("encounter {}: needs a monster", e.id)); }
            for id in &e.monsters { if !self.monsters.iter().any(|m| m.id == *id) { out.push(format!("encounter {}: unknown monster {id}", e.id)); } }
        }
        out
    }
}
