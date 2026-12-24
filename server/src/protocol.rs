//! Everything that crosses the network. A client knows only what is in here.

use rules::content::{DamageType, RaceAbilityId};
use rules::fight::{Choice, Event, Initiative, Outcome};
use rules::knowledge::Belief;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ClientMessage {
    StartFight { encounter: String },
    /// The bonus action of the hero whose turn it is.
    Bonus { target: String },
    Foresee { target: String, damage_type: DamageType },
    Act(Choice),
    /// The new combat.
    StartArena,
    Arena(rules::tactics::Command),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ServerMessage {
    Welcome { encounters: Vec<EncounterView> },
    /// Something happened. `view` is how things stand afterwards.
    Step { events: Vec<Event>, view: Box<View> },
    Arena { events: Vec<rules::tactics::Event>, view: Box<crate::arena::ArenaView> },
    Refused { reason: String },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EncounterView { pub id: String, pub name: String, pub monsters: Vec<String> }

/// One player's screen. Hidden numbers are left out, not marked as hidden.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct View {
    pub round: u32,
    pub initiative: Vec<Initiative>,
    pub current: String,
    pub heroes: Vec<HeroView>,
    pub enemies: Vec<EnemyView>,
    /// What the current hero can do. None on an enemy's turn.
    pub turn: Option<TurnView>,
    pub outcome: Outcome,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HeroView {
    pub id: String, pub name: String, pub hp: i32, pub max_hp: i32, pub hit_bonus: i32,
    /// Who this hero covers, while guarding.
    pub guarding: Option<Vec<String>>,
    pub slipping: bool, pub held_by: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EnemyView {
    pub id: String, pub monster: String, pub name: String, pub clue: String, pub hp: i32, pub max_hp: i32,
    pub opened_by: Option<String>, pub empowered: i32, pub taunted_by: Option<String>, pub blinded: bool,
    pub beliefs: Vec<(DamageType, Belief)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TurnView {
    pub hero: String,
    pub weapon: String,
    pub abilities: Vec<AbilityView>,
    /// None once it is used.
    pub bonus: Option<CheckView>,
    pub study: CheckView,
    pub race: Option<RaceView>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CheckView { pub name: String, pub text: String, pub bonus: i32 }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RaceView { pub id: RaceAbilityId, pub name: String, pub text: String }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Target { Enemy, AllEnemies, AnyHero, /** Up to this many. */ Allies(usize), Nobody }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AbilityView {
    pub id: String, pub name: String, pub text: String, pub ready: bool, pub target: Target,
    /// A few words for the card, such as "heal 3-8".
    pub short: String,
    pub damage_type: Option<DamageType>,
    /// d20 bonus. None if nothing is rolled to hit, or if it cannot miss.
    pub to_hit: Option<i32>,
    /// Can make the enemy target this hero next.
    pub taunts: bool,
    pub previews: Vec<Preview>,
}

/// Damage against one enemy. Counts a weakness or resistance only when it is known for sure.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Preview { pub enemy: String, pub dice: String, pub low: i32, pub high: i32, pub belief: Belief }
