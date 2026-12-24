//! The new combat on the server: keeps the fight, and shows a player only what they may know.

use crate::protocol::ServerMessage;
use rules::content::DamageType;
use rules::tactics::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ArenaView {
    pub round: u32,
    /// Who still acts this round, the current one first.
    pub order: Vec<String>,
    pub heroes: Vec<UnitView>, pub foes: Vec<UnitView>,
    pub turn: Option<ArenaTurn>,
    pub pending: Option<PendingView>,
    pub won: Option<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ReactionState { Ready, /** Once per round. */ Used, /** No more in this fight. */ Spent, /** Distracted. */ Blocked, NoSpells }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UnitView {
    pub id: String, pub figure: String, pub name: String, pub hp: i32, pub max_hp: i32, pub conditions: Vec<Condition>,
    /// Spells left before a rest. Heroes only.
    pub charges: i32, pub max_charges: i32,
    /// None until the party has seen it.
    pub reaction: Option<Reaction>,
    pub reaction_state: ReactionState,
    /// None until the party has found it. Always None for heroes.
    pub weak: Option<DamageType>,
    /// The big attack it is building up.
    pub charging: Option<String>,
    /// That attack is a spell, so any damage may break it.
    pub concentrates: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ArenaTurn { pub hero: String, pub skills: Vec<SkillView>, pub step_forward: bool, pub step_back: bool }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SkillView { pub skill: Skill, pub forecasts: Vec<Forecast> }

/// What would happen to one target, without counting a possible reaction.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Forecast { pub target: String, pub spot: Spot, /** What usually happens. */ pub damage: i32, /** Reasons, and whether they help. */ pub why: Vec<(String, bool)>, /** Only if the target is building up a big attack. */ pub stops: Option<Stop> }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PendingView { pub attacker: String, pub skill: Skill, pub target: String, pub damage: i32, pub spot: Spot, pub options: Vec<(String, Reaction)> }

/// How good the situation is, in words. The window and the terminal use the same ones.
pub fn spot_word(s: Spot) -> &'static str { match s { Spot::Good => "exposed", Spot::Even => "even", Spot::Bad => "guarded" } }
pub fn spot_text(s: Spot) -> &'static str {
    match s { Spot::Good => "Always a full hit, with half again as much damage", Spot::Even => "Usually a full hit, sometimes a weak one", Spot::Bad => "Usually a weak hit" }
}
/// Goes before the name of the attack: "may break Dark Ritual".
pub fn stop_word(s: Stop) -> &'static str { match s { Stop::No => "won't stop", Stop::Unlikely => "unlikely to break", Stop::Maybe => "may break", Stop::Likely => "likely breaks" } }
pub fn condition_word(c: Condition) -> &'static str {
    match c { Condition::Braced => "shield up", Condition::OffBalance => "off balance", Condition::Distracted => "distracted", Condition::Furious => "furious", Condition::Shaken => "shaken" }
}

pub fn condition_text(c: Condition) -> &'static str {
    match c {
        Condition::Braced => "Hits on them are usually weak, and nobody can push or pull them",
        Condition::OffBalance => "Exposed: hits do half again as much. Their own hits are usually weak. Pushes send them further. Can still act",
        Condition::Distracted => "Cannot react, and is exposed: hits do half again as much. Can still act",
        Condition::Furious => "Hits for 2 more, but is exposed: hits do half again as much",
        Condition::Shaken => "Their hits are usually weak",
    }
}

/// One thing worth explaining about a fighter or a skill.
pub struct Fact { pub about: About, pub title: String, pub text: String }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum About { Danger, Condition(Condition), Weakness(Option<DamageType>), Reaction(bool), Spells, Plain }

/// Everything the player may know about a fighter, explained. For tooltips, and `look` in the terminal.
pub fn about_unit(u: &UnitView, hero: bool) -> Vec<Fact> {
    let mut facts = vec![];
    let mut add = |about, title: String, text: &str| facts.push(Fact { about, title, text: text.into() });
    if let Some(c) = &u.charging { add(About::Danger, format!("{c} next turn"), if u.concentrates { "Concentrating. Any damage may break it, and harder hits break it more often. Pushing, off balance or distracted always does" } else { "Stop it: push or pull them, knock them off balance or distract them" }); }
    for c in &u.conditions { let w = condition_word(*c); add(About::Condition(*c), w[..1].to_uppercase() + &w[1..], condition_text(*c)); }
    if !hero {
        match u.weak {
            Some(t) => add(About::Weakness(Some(t)), format!("Weak to {t:?}"), &format!("{t:?} attacks always hit fully and do half again as much")),
            None => add(About::Weakness(None), "Weakness: unknown".into(), "Hit them with different kinds of damage to find it"),
        }
    }
    let state = match u.reaction_state {
        ReactionState::Ready => "ready", ReactionState::Used => "used this round", ReactionState::Spent => "used up for this fight",
        ReactionState::Blocked => "blocked, distracted", ReactionState::NoSpells => "no spells left",
    };
    match u.reaction {
        Some(r) => add(About::Reaction(u.reaction_state == ReactionState::Ready), format!("{} ({state})", r.name()), r.text()),
        None => add(About::Reaction(true), "Reaction: unknown".into(), "The first attack that fits brings it out. Try a weak one"),
    }
    if u.max_charges > 0 { add(About::Spells, format!("Spells: {} of {}", u.charges, u.max_charges), "Each spell and each Counterspell costs one. They come back when you rest"); }
    facts
}

/// What a skill does and when it can be used. `place` is where the hero stands.
pub fn about_skill(s: &SkillView, place: usize, charges: i32) -> Vec<Fact> {
    let list = |p: &[usize]| if p.len() == 4 { "any place".to_string() } else { format!("place {}", p.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")) };
    let k = &s.skill;
    let mut facts = vec![];
    let mut add = |about, title: String, text: String| facts.push(Fact { about, title, text });
    if k.is_spell() && charges == 0 { add(About::Danger, "No spells left".into(), "They come back when you rest".into()); }
    else if !k.from.contains(&place) { add(About::Danger, "Wrong place".into(), format!("You stand in place {place}")); }
    else if s.forecasts.is_empty() { add(About::Danger, "Nobody in reach".into(), String::new()); }
    let kind = k.damage_type.filter(|_| k.damage > 0).map(|t| format!("{} {t:?} damage", k.damage));
    add(About::Plain, kind.unwrap_or("Effect".into()), k.text.clone());
    add(About::Plain, format!("Use from {}", list(&k.from)), if k.kind == Kind::Help { format!("Helps a friend in {}", list(&k.reach)) } else { format!("Reaches foes in {}", list(&k.reach)) });
    if k.is_spell() { add(About::Spells, "Costs 1 spell".into(), format!("You have {charges}")); }
    facts
}

#[derive(Default)]
pub struct Arena { battle: Option<Battle>, secrets: Secrets }

impl Arena {
    pub fn start(&mut self, seed: u32) -> Vec<ServerMessage> {
        let mut events = vec![];
        self.battle = Some(Battle::start(&["brunna", "tomas", "skib", "ilvane"], &["thug", "thug", "hexer", "slinger"], seed, &mut events));
        let mut out = vec![self.message(events)];
        self.foes_act(&mut out);
        out
    }

    pub fn command(&mut self, command: &Command) -> Result<Vec<ServerMessage>, String> {
        let events = self.battle.as_mut().ok_or("Start a fight first")?.command(command, &mut self.secrets)?;
        let mut out = vec![self.message(events)];
        self.foes_act(&mut out);
        Ok(out)
    }

    fn foes_act(&mut self, out: &mut Vec<ServerMessage>) {
        while let Some(b) = self.battle.as_mut().filter(|b| !b.waits()) { let events = b.foe_turn(); out.push(self.message(events)); }
    }

    fn message(&self, events: Vec<Event>) -> ServerMessage {
        ServerMessage::Arena { events, view: Box::new(self.view(self.battle.as_ref().expect("a fight"))) }
    }

    fn view(&self, b: &Battle) -> ArenaView {
        let knows = |u: &Unit, what| self.secrets.contains(&(u.template.id.clone(), what));
        let unit = |u: &Unit| {
            let hero = u.template.side == Side::Hero;
            UnitView {
                id: u.id.clone(), figure: u.template.figure.clone(), name: u.template.name.clone(), hp: u.hp, max_hp: u.template.hp,
                conditions: u.conditions.iter().map(|a| a.condition).collect(), charges: u.charges, max_charges: u.template.charges,
                reaction: (hero || knows(u, Secret::Reaction)).then_some(u.template.reaction),
                reaction_state: if u.can_react() { ReactionState::Ready } else if u.has(Condition::Distracted) { ReactionState::Blocked } else if u.reactions_left <= 0 { ReactionState::Spent } else if !u.fresh { ReactionState::Used } else { ReactionState::NoSpells },
                weak: u.template.weak.filter(|_| knows(u, Secret::Weakness)), charging: u.charging.as_ref().map(|s| s.name.clone()), concentrates: u.concentrates(),
            }
        };
        let turn = (b.won.is_none() && b.pending.is_none()).then(|| b.heroes.iter().find(|h| h.id == b.current())).flatten().map(|me| ArenaTurn {
            hero: me.id.clone(),
            step_forward: !b.stepped && b.place(&me.id) > 1, step_back: !b.stepped && b.place(&me.id) < b.heroes.len(),
            skills: me.template.skills.iter().map(|s| SkillView {
                skill: s.clone(),
                forecasts: b.targets(me, s).into_iter().map(|id| {
                    let t = b.unit(&id).expect("a target");
                    let (spot, why) = b.spot(me, s, t, knows(t, Secret::Weakness));
                    let damage = spot.usual(Battle::damage(me, s, t));
                    Forecast { target: id, spot, damage, why: why.into_iter().map(|w| (w.0.to_string(), w.1)).collect(), stops: b.stops(s, t, damage) }
                }).collect(),
            }).collect(),
        });
        let pending = b.pending.as_ref().map(|p| {
            let (me, target) = (b.unit(&p.attacker).expect("alive"), b.unit(&p.target).expect("alive"));
            let spot = b.spot(me, &p.skill, target, false).0;
            PendingView {
                attacker: p.attacker.clone(), skill: p.skill.clone(), target: p.target.clone(), damage: spot.usual(Battle::damage(me, &p.skill, target)), spot,
                options: p.options.iter().map(|h| (h.clone(), b.unit(h).expect("alive").template.reaction)).collect(),
            }
        });
        let order = b.order[b.turn..].iter().filter(|id| b.unit(id).is_some()).cloned().collect();
        ArenaView { round: b.round, order, heroes: b.heroes.iter().map(unit).collect(), foes: b.foes.iter().map(unit).collect(), turn, pending, won: b.won }
    }
}
