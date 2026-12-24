//! The second try at fights: places in a line, reactions, and conditions that skills cause.
//! Nothing changes by itself: whoever is off balance was pushed, or swung too hard.
//! A hit can glance or find an opening, but never fails completely.

use crate::content::DamageType;
use crate::dice::Rng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side { Hero, Foe }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Condition {
    /// Shield up: hits glance, cannot be moved.
    Braced,
    /// Easy to hit well, and is moved further.
    OffBalance,
    /// Cannot react, and is easier to hit well.
    Distracted,
    /// Hits harder, and is easier to hit.
    Furious,
    /// The next attack is worse.
    Shaken,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reaction { Intercept, Slip, Counterspell, Riposte, Parry, Duck }
impl Reaction {
    pub fn name(self) -> &'static str {
        match self { Self::Intercept => "Intercept", Self::Slip => "Slip", Self::Counterspell => "Counterspell", Self::Riposte => "Riposte", Self::Parry => "Parry", Self::Duck => "Duck" }
    }
    pub fn text(self) -> &'static str {
        match self {
            Self::Intercept => "Takes a hit meant for a friend, at half damage",
            Self::Slip => "Dodges, and moves 1 place back",
            Self::Counterspell => "Cancels a spell",
            Self::Riposte => "Takes half damage from a melee hit and strikes back",
            Self::Parry => "Turns a melee hit into a glance",
            Self::Duck => "Swaps places with a neighbor, who takes the hit",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind { Melee, Shot, Spell, /** Works on an enemy without a hit. */ Trick, /** Works on a friend. */ Help, /** Works on the user. */ Own }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Skill {
    pub id: String, pub name: String, pub icon: String, pub text: String, pub kind: Kind,
    #[serde(rename = "type")] pub damage_type: Option<DamageType>,
    /// Places it can be used from and places it reaches. 1 is the front.
    pub from: Vec<usize>, pub reach: Vec<usize>,
    pub damage: i32,
    /// Extra damage against someone off balance or distracted.
    #[serde(default)] pub ambush: i32,
    /// Places the target moves. Above 0 is back, below 0 is forward.
    #[serde(default)] pub push: i32,
    #[serde(default)] pub self_move: i32,
    pub inflict: Option<Condition>,
    /// What the user gets.
    pub self_inflict: Option<Condition>,
    #[serde(default)] pub breaks: bool,
    #[serde(default)] pub taunt: bool,
    #[serde(default)] pub heal: i32,
    /// Gives the target its reaction back.
    #[serde(default)] pub ready: bool,
    /// A Help skill that Counterspell can stop.
    #[serde(default)] pub spell: bool,
    /// Hits everyone in reach.
    #[serde(default)] pub area: bool,
    /// Takes a turn to build up, in plain sight. Moving the foe or breaking its balance stops it.
    #[serde(default)] pub charge: bool,
    /// How often a foe picks it.
    #[serde(default)] pub weight: i32,
}
impl Skill { pub fn is_spell(&self) -> bool { self.kind == Kind::Spell || self.spell } }

#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct Template { pub id: String, pub figure: String, pub name: String, pub side: Side, pub hp: i32, pub speed: i32, pub reaction: Reaction,
    /// How often it can react in one fight. Never more than once per round.
    #[serde(default = "always")] pub reactions: i32,
    /// Helps to keep concentrating on a spell when hurt.
    #[serde(default)] pub will: i32,
    /// Spells it can cast before it has to rest. Only heroes count them.
    #[serde(default)] pub charges: i32,
    pub weak: Option<DamageType>, pub skills: Vec<Skill> }

fn always() -> i32 { 99 }

pub fn templates() -> Vec<Template> {
    let all: Vec<Template> = serde_json::from_str(include_str!("../../content/fantasy/tactics.json")).expect("tactics.json has a mistake");
    for t in &all { for s in &t.skills { assert!(s.from.iter().chain(&s.reach).all(|p| (1..=4).contains(p)), "{}: places go from 1 to 4", s.id); } }
    all
}

#[derive(Clone, PartialEq, Debug)]
pub struct Unit {
    /// Unique in this fight.
    pub id: String,
    pub template: Template, pub hp: i32,
    pub conditions: Vec<Active>,
    /// Has not reacted this round.
    pub fresh: bool,
    pub reactions_left: i32,
    pub charges: i32,
    pub taunted_by: Option<String>,
    /// The big attack it is building up.
    pub charging: Option<Skill>,
}

/// A condition someone has. It ends when the owner's turn has ended `turns` times.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Active { pub condition: Condition, pub turns: u32 }

impl Unit {
    /// Holding a spell together. Being hurt can break it. A wound-up swing is not concentration.
    pub fn concentrates(&self) -> bool { self.charging.as_ref().is_some_and(Skill::is_spell) }
    /// The saving throw: 1d20 + will against 8 + damage. This is the chance in percent to fail it.
    pub fn break_chance(&self, damage: i32) -> i32 { if damage <= 0 { 0 } else { ((7 + damage - self.template.will) * 5).clamp(5, 95) } }
    pub fn has(&self, c: Condition) -> bool { self.conditions.iter().any(|a| a.condition == c) }
    /// Could react right now, if something fits.
    pub fn can_react(&self) -> bool {
        self.fresh && self.reactions_left > 0 && !self.has(Condition::Distracted) && !(self.counts_charges() && self.template.reaction == Reaction::Counterspell && self.charges == 0)
    }
    fn counts_charges(&self) -> bool { self.template.side == Side::Hero }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Stop { No, Unlikely, Maybe, Likely }

/// How well an attack went.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Quality { /** Does nothing at all. */ Miss, Glance, Clean, Critical }

/// Whether the situation is good for an attack. Several reasons do not add up, and good and bad ones cancel out.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Spot { /** Never a weak hit, and half again as much damage. */ Good, Even, /** Mostly weak hits. */ Bad }
impl Spot {
    /// How often a hit is weak, out of 100.
    fn weak(self) -> i32 { match self { Spot::Good => 0, Spot::Even => 22, Spot::Bad => 75 } }
    /// What an attack with this full damage usually does here.
    pub fn usual(self, full: i32) -> i32 { match self { Spot::Good => (full * 3 + 1) / 2, Spot::Even => full, Spot::Bad => (full + 2) / 3 } }
}
/// Out of 100. One attack in twenty misses, and one in twenty is critical, whatever the situation.
const MISS: i32 = 5;
const CRITICAL: i32 = 5;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Event {
    Round { number: u32, order: Vec<String> },
    Turn { who: String },
    Used { who: String, skill: String, icon: String, kind: Kind, damage_type: Option<DamageType>, target: String },
    Hit { target: String, quality: Quality, damage: i32, weak: bool },
    Reacted { who: String, reaction: Reaction, /** Who it helps. */ target: String },
    Healed { who: String, amount: i32 },
    Charging { who: String, skill: String },
    Interrupted { who: String },
    /// Was hurt, but kept concentrating on the spell.
    Held { who: String },
    /// A condition starts or ends.
    Condition { who: String, condition: Condition, on: bool },
    Charges { who: String, left: i32 },
    /// Both lines from front to back after someone moved.
    Lines { heroes: Vec<String>, foes: Vec<String> },
    Learned { figure: String, what: Secret },
    Fallen { who: String },
    Ended { won: bool },
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Secret { Weakness, Reaction }
/// What the party has found out: template id and secret.
pub type Secrets = BTreeSet<(String, Secret)>;

/// A foe's action that waits for the player to react or let it happen.
#[derive(Clone, PartialEq, Debug)]
pub struct Pending { pub attacker: String, pub skill: Skill, pub target: String, /** Heroes who could react. */ pub options: Vec<String> }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Command {
    Skill { id: String, target: String },
    /// Raise the shield until your next turn.
    Brace,
    /// Once per turn, before or instead of nothing: swap with the neighbor in front or behind.
    Step { forward: bool },
    React { hero: Option<String> },
}

#[derive(Clone, PartialEq, Debug)]
pub struct Battle {
    pub round: u32, pub rng: u32,
    /// From front to back. The fallen are gone and the others close up.
    pub heroes: Vec<Unit>, pub foes: Vec<Unit>,
    pub order: Vec<String>, pub turn: usize,
    pub stepped: bool,
    pub pending: Option<Pending>,
    pub won: Option<bool>,
}

impl Battle {
    pub fn start(heroes: &[&str], foes: &[&str], seed: u32, events: &mut Vec<Event>) -> Battle {
        let all = templates();
        let unit = |id: &str, name: String, n: usize| {
            let mut template = all.iter().find(|t| t.id == id).unwrap_or_else(|| panic!("no unit called {id}")).clone();
            template.name = name;
            Unit { id: if n == 0 { id.into() } else { format!("{id}#{n}") }, hp: template.hp, reactions_left: template.reactions, charges: template.charges, template, conditions: vec![], fresh: true, taunted_by: None, charging: None }
        };
        let name = |id: &str| all.iter().find(|t| t.id == id).map_or(String::new(), |t| t.name.clone());
        let foes = foes.iter().enumerate().map(|(i, id)| {
            let twins = foes.iter().filter(|o| o == &id).count();
            let letter = (b'A' + foes[..i].iter().filter(|o| o == &id).count() as u8) as char;
            unit(id, if twins > 1 { format!("{} {letter}", name(id)) } else { name(id) }, i + 1)
        }).collect();
        let mut b = Battle { round: 0, rng: seed, heroes: heroes.iter().map(|id| unit(id, name(id), 0)).collect(), foes, order: vec![], turn: 0, stepped: false, pending: None, won: None };
        b.new_round(events);
        events.push(Event::Turn { who: b.current().into() });
        b
    }

    pub fn current(&self) -> &str { &self.order[self.turn] }
    pub fn unit(&self, id: &str) -> Option<&Unit> { self.heroes.iter().chain(&self.foes).find(|u| u.id == id) }
    fn unit_mut(&mut self, id: &str) -> Option<&mut Unit> { self.heroes.iter_mut().chain(&mut self.foes).find(|u| u.id == id) }
    fn line(&self, side: Side) -> &Vec<Unit> { if side == Side::Hero { &self.heroes } else { &self.foes } }
    /// 1 is the front.
    pub fn place(&self, id: &str) -> usize { self.heroes.iter().position(|u| u.id == id).or_else(|| self.foes.iter().position(|u| u.id == id)).map_or(0, |i| i + 1) }
    fn random<T>(&mut self, f: impl FnOnce(&mut Rng) -> T) -> T { let mut rng = Rng(self.rng); let out = f(&mut rng); self.rng = rng.0; out }

    /// A hero has to choose something now.
    pub fn waits(&self) -> bool { self.won.is_some() || self.pending.is_some() || self.heroes.iter().any(|h| h.id == self.current()) }

    fn new_round(&mut self, events: &mut Vec<Event>) {
        self.round += 1;
        self.turn = 0;
        let mut order: Vec<(i32, String)> = vec![];
        let speeds: Vec<(String, i32)> = self.heroes.iter().chain(&self.foes).map(|u| (u.id.clone(), u.template.speed)).collect();
        for (id, speed) in speeds { let n = self.random(|r| (r.unit() * 5.0) as i32); order.push((speed + n, id)); }
        order.sort_by_key(|o| -o.0);
        self.order = order.into_iter().map(|o| o.1).collect();
        events.push(Event::Round { number: self.round, order: self.order.clone() });
        for u in self.heroes.iter_mut().chain(&mut self.foes) { u.fresh = true; }
    }

    /// Who a skill can be aimed at right now.
    pub fn targets(&self, user: &Unit, skill: &Skill) -> Vec<String> {
        if !skill.from.contains(&self.place(&user.id)) || skill.is_spell() && user.counts_charges() && user.charges == 0 { return vec![]; }
        if skill.kind == Kind::Own { return vec![user.id.clone()]; }
        let side = if skill.kind == Kind::Help { user.template.side } else if user.template.side == Side::Hero { Side::Foe } else { Side::Hero };
        self.line(side).iter().enumerate().filter(|(i, u)| skill.reach.contains(&(i + 1)) && u.id != user.id).map(|(_, u)| u.id.clone()).collect()
    }

    /// Whether the situation helps an attack, and why. `knows_weakness` is false for a player who has not found it yet.
    pub fn spot(&self, user: &Unit, skill: &Skill, target: &Unit, knows_weakness: bool) -> (Spot, Vec<(&'static str, bool)>) {
        let mut why = vec![];
        if target.has(Condition::OffBalance) { why.push(("off balance", true)); }
        if target.has(Condition::Distracted) { why.push(("distracted", true)); }
        if target.has(Condition::Furious) { why.push(("furious", true)); }
        if target.has(Condition::Braced) && !skill.breaks { why.push(("shield up", false)); }
        if knows_weakness && target.template.weak.is_some() && target.template.weak == skill.damage_type { why.push(("weak to this", true)); }
        if user.has(Condition::Shaken) { why.push(("shaken", false)); }
        if user.has(Condition::OffBalance) { why.push(("you are off balance", false)); }
        let spot = match (why.iter().any(|w| w.1), why.iter().any(|w| !w.1)) { (true, false) => Spot::Good, (false, true) => Spot::Bad, _ => Spot::Even };
        (spot, why)
    }

    /// Damage of a full hit, before the situation counts.
    pub fn damage(user: &Unit, skill: &Skill, target: &Unit) -> i32 {
        if skill.damage == 0 { return 0; }
        let ambush = if target.has(Condition::OffBalance) || target.has(Condition::Distracted) { skill.ambush } else { 0 };
        skill.damage + ambush + if user.has(Condition::Furious) { 2 } else { 0 }
    }

    /// Checks and carries out what the player wants. Nothing changes on an error.
    pub fn command(&mut self, command: &Command, secrets: &mut Secrets) -> Result<Vec<Event>, String> {
        if self.won.is_some() { return Err("The fight is over".into()); }
        let mut events = vec![];
        if let Command::React { hero } = command {
            let pending = self.pending.clone().ok_or("There is nothing to react to")?;
            if hero.as_ref().is_some_and(|h| !pending.options.contains(h)) { return Err("They cannot react to this".into()); }
            self.pending = None;
            self.foe_acts(&pending, hero.as_deref(), &mut events);
            self.finish_turn(&mut events);
            return Ok(events);
        }
        if self.pending.is_some() { return Err("React first".into()); }
        let me = self.heroes.iter().find(|h| h.id == self.current()).ok_or("It is not your turn")?.clone();
        match command {
            Command::Step { forward } => {
                if self.stepped { return Err("Only one step per turn".into()); }
                let at = self.place(&me.id) - 1;
                if if *forward { at == 0 } else { at + 1 == self.heroes.len() } { return Err("There is no room to step".into()); }
                self.stepped = true;
                self.shift(&me.id, if *forward { -1 } else { 1 }, &mut events);
                return Ok(events); // the turn goes on
            }
            Command::Brace => self.inflict(&me.id, Condition::Braced, &mut events),
            Command::Skill { id, target } => {
                let skill = me.template.skills.iter().find(|s| s.id == *id).ok_or("No such skill")?.clone();
                if !self.targets(&me, &skill).contains(target) { return Err(format!("{} cannot do that from here", skill.name)); }
                self.hero_acts(&me, &skill, target, secrets, &mut events);
            }
            Command::React { .. } => unreachable!("handled above"),
        }
        self.finish_turn(&mut events);
        Ok(events)
    }

    /// Plays one foe's turn, up to the moment where the player may react.
    pub fn foe_turn(&mut self) -> Vec<Event> {
        let mut events = vec![];
        let me = self.unit(self.current()).expect("a foe's turn").clone();
        if let Some(skill) = &me.charging {
            if let Some(u) = self.unit_mut(&me.id) { u.charging = None; }
            if let Some(target) = self.targets(&me, skill).first().cloned() { return self.announce(&me, skill, target); }
        }
        let options: Vec<(&Skill, Vec<String>)> = me.template.skills.iter().map(|s| (s, self.targets(&me, s))).filter(|o| !o.1.is_empty()).collect();
        if options.is_empty() {
            self.shift(&me.id, -1, &mut events); // nothing in reach: get closer
            self.finish_turn(&mut events);
            return events;
        }
        let mut left = self.random(|r| (r.unit() * f64::from(options.iter().map(|o| o.0.weight).sum::<i32>())) as i32);
        let (skill, targets) = options.iter().find(|o| { left -= o.0.weight; left < 0 }).unwrap_or(&options[0]);
        let target = match &me.taunted_by { Some(t) if targets.contains(t) => t.clone(), _ => self.random(|r| r.pick(targets).clone()) };
        if skill.charge {
            if let Some(u) = self.unit_mut(&me.id) { u.charging = Some((*skill).clone()); }
            events.push(Event::Charging { who: me.id.clone(), skill: skill.name.clone() });
            self.finish_turn(&mut events);
            return events;
        }
        if let Some(u) = self.unit_mut(&me.id) { u.taunted_by = None; }
        self.announce(&me, skill, target)
    }

    /// Shows what a foe does, then waits if a hero can react.
    fn announce(&mut self, me: &Unit, skill: &Skill, target: String) -> Vec<Event> {
        let mut events = vec![used(me, skill, &target)];
        let options = self.heroes.iter().filter(|h| h.can_react() && fits(h, skill, &target) && (h.template.reaction != Reaction::Slip || self.place(&h.id) < self.heroes.len())).map(|h| h.id.clone()).collect::<Vec<_>>();
        let pending = Pending { attacker: me.id.clone(), skill: skill.clone(), target, options };
        if pending.options.is_empty() { self.foe_acts(&pending, None, &mut events); self.finish_turn(&mut events); } else { self.pending = Some(pending); }
        events
    }

    fn foe_acts(&mut self, p: &Pending, reactor: Option<&str>, events: &mut Vec<Event>) {
        let (skill, mut target, mut share) = (&p.skill, p.target.clone(), 1.0);
        let me = self.unit(&p.attacker).expect("the attacker").clone();
        let mut strikes_back = false;
        if let Some(hero) = reactor {
            let h = self.unit_mut(hero).expect("checked");
            h.fresh = false;
            h.reactions_left -= 1;
            let reaction = h.template.reaction;
            events.push(Event::Reacted { who: hero.into(), reaction, target: target.clone() });
            match reaction {
                Reaction::Counterspell => { self.spend_charge(hero, events); return; }
                Reaction::Slip => { self.shift(hero, 1, events); return; }
                Reaction::Intercept => { target = hero.into(); share = 0.5; }
                Reaction::Riposte => { share = 0.5; strikes_back = true; }
                Reaction::Parry | Reaction::Duck => {}
            }
        }
        if matches!(skill.kind, Kind::Help | Kind::Own) {
            self.help(skill, &target, events);
        } else if skill.area {
            for t in self.targets(&me, skill) { self.strike(&me, skill, &t, false, 1.0, events); }
        } else {
            self.strike(&me, skill, &target, false, share, events);
        }
        if strikes_back && self.unit(&target).is_some() { self.hurt(&me.id, 4, Quality::Clean, false, events); }
        if skill.self_move != 0 { self.shift(&me.id, skill.self_move, events); }
        if let Some(c) = skill.self_inflict { self.inflict(&me.id, c, events); }
    }

    fn hero_acts(&mut self, me: &Unit, skill: &Skill, target: &str, secrets: &mut Secrets, events: &mut Vec<Event>) {
        events.push(used(me, skill, target));
        if skill.is_spell() { self.spend_charge(&me.id, events); }
        if skill.kind == Kind::Help { return self.help(skill, target, events); }
        let mut target = target.to_string();
        let mut parried = false;
        if let Some(who) = self.foe_reaction(skill, &target) {
            let foe = self.unit_mut(&who).expect("a living foe");
            let (reaction, kind) = (foe.template.reaction, foe.template.id.clone());
            foe.fresh = false;
            foe.reactions_left -= 1;
            events.push(Event::Reacted { who: who.clone(), reaction, target: target.clone() });
            if secrets.insert((kind.clone(), Secret::Reaction)) { events.push(Event::Learned { figure: kind, what: Secret::Reaction }); }
            match reaction {
                Reaction::Counterspell => return,
                Reaction::Duck => {
                    let at = self.place(&who) - 1;
                    let other = if at > 0 { at - 1 } else { at + 1 };
                    target = self.foes[other].id.clone();
                    self.foes.swap(at, other);
                    events.push(self.lines());
                }
                _ => parried = true,
            }
        }
        let kind = self.unit(&target).expect("a living foe").template.id.clone();
        self.strike(me, skill, &target, parried, 1.0, events);
        if events.iter().any(|e| matches!(e, Event::Hit { weak: true, .. })) && secrets.insert((kind.clone(), Secret::Weakness)) { events.push(Event::Learned { figure: kind, what: Secret::Weakness }); }
        if skill.self_move != 0 { self.shift(&me.id, skill.self_move, events); }
        if let Some(c) = skill.self_inflict { self.inflict(&me.id, c, events); }
    }

    /// The foe whose reaction this triggers. The first fitting attack always does, so it can be baited.
    fn foe_reaction(&self, skill: &Skill, target: &str) -> Option<String> {
        let fits = |u: &&Unit| u.can_react() && match u.template.reaction {
            Reaction::Counterspell => skill.is_spell(),
            Reaction::Parry => skill.kind == Kind::Melee && u.id == target,
            Reaction::Duck => matches!(skill.kind, Kind::Melee | Kind::Shot) && u.id == target && self.foes.len() > 1,
            _ => false,
        };
        self.foes.iter().find(fits).map(|u| u.id.clone())
    }

    fn help(&mut self, skill: &Skill, target: &str, events: &mut Vec<Event>) {
        let Some(t) = self.unit_mut(target) else { return };
        let amount = skill.heal.min(t.template.hp - t.hp);
        t.hp += amount;
        if skill.ready { t.fresh = true; }
        if amount > 0 { events.push(Event::Healed { who: target.into(), amount }); }
        if let Some(c) = skill.inflict { self.inflict(target, c, events); }
    }

    fn strike(&mut self, me: &Unit, skill: &Skill, target: &str, parried: bool, share: f64, events: &mut Vec<Event>) {
        let before = self.unit(target).map_or(0, |t| t.hp);
        self.land(me, skill, target, parried, share, events);
        // Moving, losing balance or being distracted has already ended it. Otherwise a wound calls for a saving throw.
        let Some(t) = self.unit(target).filter(|t| t.concentrates() && t.hp < before) else { return };
        let chance = t.break_chance(before - t.hp);
        let who = target.to_string();
        if self.random(|r| (r.unit() * 100.0) as i32) < chance {
            if let Some(t) = self.unit_mut(target) { t.charging = None; }
            events.push(Event::Interrupted { who });
        } else { events.push(Event::Held { who }); }
    }

    fn land(&mut self, me: &Unit, skill: &Skill, target: &str, parried: bool, share: f64, events: &mut Vec<Event>) {
        let Some(t) = self.unit(target).cloned() else { return };
        let (spot, _) = self.spot(me, skill, &t, true);
        let quality = if skill.damage == 0 { Quality::Clean } else {
            let (roll, weak) = (self.random(|r| (r.unit() * 100.0) as i32), self.random(|r| (r.unit() * 100.0) as i32));
            if parried { Quality::Glance } else if roll < MISS { Quality::Miss } else if roll >= 100 - CRITICAL { Quality::Critical } else if weak < spot.weak() { Quality::Glance } else { Quality::Clean }
        };
        let full = Battle::damage(me, skill, &t);
        let good = if spot == Spot::Good { spot.usual(full) } else { full };
        let damage = match quality { Quality::Miss => 0, Quality::Glance => Spot::Bad.usual(full), Quality::Clean => good, Quality::Critical => good * 2 };
        let damage = (f64::from(damage) * share).ceil() as i32;
        // Nobody in the party falls from full health to a single blow.
        let damage = if t.template.side == Side::Hero && t.hp == t.template.hp { damage.min(t.hp - 1) } else { damage };
        let weak = quality != Quality::Miss && t.template.weak.is_some() && t.template.weak == skill.damage_type;
        if skill.damage > 0 { self.hurt(target, damage, quality, weak, events); }
        let Some(t) = self.unit(target) else { return };
        let braced = t.has(Condition::Braced);
        if braced && skill.breaks && quality != Quality::Miss { self.end_condition(target, Condition::Braced, events); }
        if matches!(quality, Quality::Miss | Quality::Glance) || braced && !skill.breaks && skill.kind != Kind::Trick { return; }
        let off = self.unit(target).is_some_and(|t| t.has(Condition::OffBalance));
        let place = self.place(target);
        if skill.push != 0 && !(braced && !skill.breaks) { self.shift(target, skill.push + if off { skill.push.signum() } else { 0 }, events); }
        if skill.taunt && let Some(t) = self.unit_mut(target) { t.taunted_by = Some(me.id.clone()); }
        let caused = skill.inflict;
        if let Some(c) = caused { self.inflict(target, c, events); }
        let shaken_up = self.place(target) != place || matches!(caused, Some(Condition::OffBalance | Condition::Distracted));
        if shaken_up && let Some(t) = self.unit_mut(target) && t.charging.take().is_some() { events.push(Event::Interrupted { who: target.into() }); }
    }

    /// How likely an attack that does this much damage is to stop the big attack its target is building up. None if there is none.
    pub fn stops(&self, skill: &Skill, target: &Unit, damage: i32) -> Option<Stop> {
        target.charging.as_ref()?;
        let steady = target.has(Condition::Braced) && !skill.breaks;
        if !steady && (skill.push != 0 || matches!(skill.inflict, Some(Condition::OffBalance | Condition::Distracted))) { return Some(Stop::Likely); }
        let chance = if target.concentrates() { target.break_chance(damage) } else { 0 };
        Some(match chance { 0 => Stop::No, 1..=44 => Stop::Unlikely, 45..=64 => Stop::Maybe, _ => Stop::Likely })
    }

    fn hurt(&mut self, who: &str, damage: i32, quality: Quality, weak: bool, events: &mut Vec<Event>) {
        let Some(u) = self.unit_mut(who) else { return };
        u.hp = (u.hp - damage).max(0);
        events.push(Event::Hit { target: who.into(), quality, damage, weak });
        if u.hp > 0 { return; }
        events.push(Event::Fallen { who: who.into() });
        self.heroes.retain(|u| u.hp > 0);
        self.foes.retain(|u| u.hp > 0);
        events.push(self.lines());
    }

    fn lines(&self) -> Event { let ids = |l: &Vec<Unit>| l.iter().map(|u| u.id.clone()).collect(); Event::Lines { heroes: ids(&self.heroes), foes: ids(&self.foes) } }

    /// Moves someone along their line. Above 0 is back.
    fn shift(&mut self, id: &str, by: i32, events: &mut Vec<Event>) {
        let line = if self.heroes.iter().any(|u| u.id == id) { &mut self.heroes } else { &mut self.foes };
        let Some(at) = line.iter().position(|u| u.id == id) else { return };
        let to = (at as i32 + by).clamp(0, line.len() as i32 - 1) as usize;
        if at == to { return; }
        let unit = line.remove(at);
        line.insert(to, unit);
        events.push(self.lines());
    }

    /// Lasts until the end of the owner's next turn. Getting it on your own turn does not count that turn.
    fn inflict(&mut self, id: &str, condition: Condition, events: &mut Vec<Event>) {
        let turns = if self.current() == id { 2 } else { 1 };
        // Raising a shield and losing your balance exclude each other.
        let opposite = match condition { Condition::Braced => Some(Condition::OffBalance), Condition::OffBalance => Some(Condition::Braced), _ => None };
        if let Some(o) = opposite { self.end_condition(id, o, events); }
        let Some(u) = self.unit_mut(id) else { return };
        if let Some(a) = u.conditions.iter_mut().find(|a| a.condition == condition) { a.turns = a.turns.max(turns); return; }
        u.conditions.push(Active { condition, turns });
        events.push(Event::Condition { who: id.into(), condition, on: true });
    }
    fn end_condition(&mut self, id: &str, condition: Condition, events: &mut Vec<Event>) {
        let Some(u) = self.unit_mut(id) else { return };
        if u.has(condition) { u.conditions.retain(|a| a.condition != condition); events.push(Event::Condition { who: id.into(), condition, on: false }); }
    }
    fn spend_charge(&mut self, id: &str, events: &mut Vec<Event>) {
        if let Some(u) = self.unit_mut(id).filter(|u| u.counts_charges()) { u.charges -= 1; events.push(Event::Charges { who: id.into(), left: u.charges }); }
    }

    fn finish_turn(&mut self, events: &mut Vec<Event>) {
        self.stepped = false;
        let me = self.current().to_string();
        let over: Vec<Condition> = self.unit_mut(&me).map_or(vec![], |u| { for a in &mut u.conditions { a.turns -= 1; } u.conditions.iter().filter(|a| a.turns == 0).map(|a| a.condition).collect() });
        for c in over { self.end_condition(&me, c, events); }
        if self.foes.is_empty() || self.heroes.is_empty() {
            self.won = Some(self.foes.is_empty());
            events.push(Event::Ended { won: self.foes.is_empty() });
            return;
        }
        loop {
            self.turn += 1;
            if self.turn >= self.order.len() { self.new_round(events); }
            if self.unit(self.current()).is_some() { break; }
        }
        events.push(Event::Turn { who: self.current().into() });
    }
}

fn used(me: &Unit, s: &Skill, target: &str) -> Event { Event::Used { who: me.id.clone(), skill: s.name.clone(), icon: s.icon.clone(), kind: s.kind, damage_type: s.damage_type, target: target.into() } }

fn fits(h: &Unit, skill: &Skill, target: &str) -> bool {
    let hits = matches!(skill.kind, Kind::Melee | Kind::Shot) && !skill.area;
    match h.template.reaction {
        Reaction::Counterspell => skill.is_spell(),
        Reaction::Intercept => hits && h.id != target,
        Reaction::Slip => hits && h.id == target,
        Reaction::Riposte => hits && skill.kind == Kind::Melee && h.id == target,
        Reaction::Parry | Reaction::Duck => false,
    }
}

/// Players of different skill, to measure whether thinking pays off.
pub mod bot {
    use super::*;

    pub fn commands(b: &Battle) -> Vec<Command> {
        if let Some(p) = &b.pending { return std::iter::once(None).chain(p.options.iter().cloned().map(Some)).map(|hero| Command::React { hero }).collect(); }
        let me = b.unit(b.current()).expect("a hero's turn");
        let mut all = vec![Command::Brace];
        for s in &me.template.skills { for target in b.targets(me, s) { all.push(Command::Skill { id: s.id.clone(), target }); } }
        if !b.stepped {
            if b.place(&me.id) > 1 { all.push(Command::Step { forward: true }); }
            if b.place(&me.id) < b.heroes.len() { all.push(Command::Step { forward: false }); }
        }
        all
    }

    pub fn random(b: &Battle, rng: &mut Rng) -> Command { rng.pick(&commands(b)).clone() }

    /// Always the biggest number in reach, on whoever is weakest. Reacts whenever it can. Never thinks about places or situations.
    pub fn brute(b: &Battle) -> Command {
        let all = commands(b);
        if b.pending.is_some() { return all[all.len() - 1].clone(); }
        let me = b.unit(b.current()).expect("a hero's turn");
        let score = |c: &Command| match c {
            Command::Skill { id, target } => { let s = me.template.skills.iter().find(|s| s.id == *id).expect("own skill"); (s.damage * 100 - b.unit(target).map_or(0, |t| t.hp), 0) }
            Command::Step { forward: true } if !me.template.skills.iter().any(|s| s.damage > 1 && !b.targets(me, s).is_empty()) => (50, 0),
            _ => (-99, 0),
        };
        all.into_iter().max_by_key(score).expect("bracing is always possible")
    }

    fn worth(b: &Battle) -> f64 {
        if let Some(won) = b.won { return if won { 1000.0 } else { -1000.0 }; }
        let side = |l: &Vec<Unit>| l.iter().map(|u| 9.0 + f64::from(u.hp)).sum::<f64>();
        side(&b.heroes) - 1.6 * side(&b.foes) - 2.0 * f64::from(b.round)
    }

    /// Tries every command in its head a few times, with other luck each time, and imagines how the fight goes on.
    pub fn thinker(b: &Battle, rng: &mut Rng) -> Command {
        scores(b, rng).into_iter().max_by(|x, y| x.0.total_cmp(&y.0)).expect("something is always possible").1
    }

    pub fn scores(b: &Battle, rng: &mut Rng) -> Vec<(f64, Command)> {
        const DREAMS: u32 = 24;
        commands(b).into_iter().map(|c| {
            let mut sum = 0.0;
            for _ in 0..DREAMS {
                let mut dream = b.clone();
                dream.rng = (rng.unit() * f64::from(u32::MAX)) as u32;
                let mut secrets = Secrets::new();
                dream.command(&c, &mut secrets).expect("listed as possible");
                let until = b.round + 2;
                while dream.won.is_none() && dream.round < until {
                    if dream.waits() { let c = brute(&dream); dream.command(&c, &mut secrets).expect("possible"); } else { dream.foe_turn(); }
                }
                sum += worth(&dream);
            }
            (sum / f64::from(DREAMS), c)
        }).collect()
    }
}
