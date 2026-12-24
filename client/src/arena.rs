//! The new combat on screen: two lines of four, icons on the cards, and a pause when you can react.

use crate::fx::{Fx, Mark, SHOT_TIME};
use crate::icons::icon;
use crate::looks::{Figure, Grip, Look, Slot};
use crate::pose::{self, Action as Move};
use crate::sound::Noise;
use crate::tip::{self, Line};
use crate::rig::{Character, Mood, FINE};
use crate::stage::{base, Stage, H, W};
use crate::ui::*;
use macroquad::prelude::*;
use rules::content::DamageType;
use rules::tactics::{Command, Condition, Event, Kind, Quality, Reaction, Secret, Spot, Stop};
use server::arena::*;
use server::protocol::{ClientMessage, ServerMessage};
use std::collections::VecDeque;

const CONTACT: f32 = 0.475;
/// Pulling a neighbor into the way takes this long, so it starts just before the blow lands.
const DUCK: f32 = 0.18;
const FLOOR: f32 = 518.0;
const SPELL: Color = Color::new(0.52, 0.82, 1.0, 1.0);

struct Actor {
    id: String, name: String, body: Character, facing: f32, hp: i32, max_hp: i32, conditions: Vec<Condition>, charging: Option<String>,
    /// Slides from one place to another.
    from: Vec2, to: Vec2, moved: f32,
    fell: Option<f32>, hurt: f32, rush: Option<Vec2>,
    /// How far the last hit throws them back, for a moment.
    thrown: f32,
    /// 0 in the line, 1 stepped out of it because it is their turn.
    focus: f32,
    /// Jumps in front of a friend: where, and since when.
    cover: Option<(Vec2, f32)>,
}
impl Actor {
    fn has(&self, c: Condition) -> bool { self.conditions.contains(&c) }
    fn size(&self) -> f32 { self.body.scale * (1.0 + 0.2 * self.focus) }
    fn home(&self, clock: f32) -> Vec2 {
        let t = ((clock - self.moved) / 0.32).clamp(0.0, 1.0);
        self.from.lerp(self.to, t * t * (3.0 - 2.0 * t)) - vec2(0.0, (t * std::f32::consts::PI).sin() * 16.0 * f32::from(self.from != self.to))
    }
    fn at(&self, clock: f32) -> Vec2 {
        let home = self.home(clock) + vec2(self.facing * 34.0, 9.0) * self.focus;
        let t = (clock - self.hurt) / 0.28;
        let home = if (0.0..1.0).contains(&t) { home - vec2(self.facing * self.thrown * (t * std::f32::consts::PI).sin(), 0.0) } else { home };
        let ease = |x: f32| { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) };
        let home = self.cover.map_or(home, |(spot, since)| home.lerp(spot, ease((clock - since) / 0.32) - ease((clock - since - CONTACT - 0.4) / 0.3)));
        let (Some(goal), Move::Attack) = (self.rush, self.body.action) else { return home };
        let t = (clock - self.body.since) / pose::length(Move::Attack);
        home.lerp(goal, ease((t - 0.05) / 0.38) - ease((t - 0.66) / 0.34))
    }
    /// Where they stand for a hit.
    fn stand(&self) -> Vec2 { self.cover.map_or(self.to, |c| c.0) }
    fn chest(&self) -> Vec2 { self.stand() - vec2(0.0, self.body.height() * 0.6) }
    fn top(&self) -> Vec2 { self.stand() - vec2(0.0, self.body.height()) }
    fn area(&self) -> Rect { let h = self.body.height(); Rect::new(self.to.x - 58.0, self.to.y - h - 30.0, 116.0, h + 110.0) }
}

/// An action that was announced and has not landed yet.
#[derive(Clone)]
struct Act { who: String, kind: Kind, damage_type: Option<DamageType>, targets: Vec<String>, /** Who reacts to it, and how. */ reaction: Option<(String, Reaction)> }

enum Cue { Happened(Event), Swing(Act), Show(Box<ArenaView>) }

#[derive(Clone, Copy, PartialEq)]
enum Card { Skill(usize), Brace, Forward, Back }

pub enum Leave { Stay, Again, Menu }

pub struct Arena {
    actors: Vec<Actor>, view: Option<ArenaView>, cues: VecDeque<Cue>, busy_until: f32, waiting: bool,
    act: Option<Act>,
    picked: Option<Card>,
    /// Who is in the light while the show runs.
    active: Option<String>, target: Option<String>,
    banner: Option<(String, String, Color, f32)>, note: Option<(String, f32)>,
    fx: Fx, outbox: Vec<ClientMessage>, beat: bool,
    /// The fight's own time. It stands still for a moment when a big hit lands.
    now: f32, last: f32, frozen: f32, freeze_at: f32,
    /// Type of the attack that is landing.
    damage_type: Option<DamageType>,
    noises: Vec<(Noise, f32)>,
    /// Where a cancelled spell ends.
    fizzle: Option<Vec2>,
    ducking: bool,
    /// For screenshots: explain this skill or fighter, as if the mouse were on it.
    look: Option<String>,
}

impl Arena {
    pub fn new() -> Arena {
        Arena { actors: vec![], view: None, cues: VecDeque::new(), busy_until: 0.0, waiting: true, act: None, picked: None, active: None, target: None, banner: None, note: None, fx: Fx::default(), outbox: vec![ClientMessage::StartArena], beat: false, now: 0.0, last: 0.0, frozen: 0.0, freeze_at: 0.0, damage_type: None, noises: vec![], fizzle: None, ducking: false, look: None }
    }
    pub fn take_outbox(&mut self) -> Vec<ClientMessage> { std::mem::take(&mut self.outbox) }
    /// What should be heard now.
    pub fn take_noises(&mut self) -> Vec<(Noise, f32)> { std::mem::take(&mut self.noises) }
    fn hear(&mut self, noise: Noise) { self.noises.push((noise, 1.0)); }
    pub fn knock(&self) -> Vec2 { self.fx.knock(self.now) }
    fn see(&self, id: &str) -> Option<&Actor> { self.actors.iter().find(|a| a.id == id) }
    fn actor(&mut self, id: &str) -> Option<&mut Actor> { self.actors.iter_mut().find(|a| a.id == id) }
    fn name(&self, id: &str) -> String { self.see(id).map_or(String::new(), |a| a.name.clone()) }
    fn is_hero(&self, id: &str) -> bool { self.see(id).is_some_and(|a| a.facing > 0.0) }

    fn spot(hero: bool, place: usize) -> Vec2 { vec2(640.0 + if hero { -1.0 } else { 1.0 } * (125.0 + place as f32 * 122.0), FLOOR) }

    pub fn receive(&mut self, message: ServerMessage, party: &[(String, Character)], figures: &[Figure], looks: &[Look]) {
        let clock = self.now;
        match message {
            ServerMessage::Refused { reason } => { self.waiting = false; self.note = Some((reason, clock)); }
            ServerMessage::Arena { events, view } => {
                self.waiting = false;
                if self.actors.is_empty() {
                    for (hero, line) in [(true, &view.heroes), (false, &view.foes)] {
                        for (i, u) in line.iter().enumerate() {
                            let mine = party.iter().find(|p| p.0 == u.figure).map(|p| p.1.clone());
                            let body = mine.unwrap_or_else(|| Character::new(figures.iter().find(|f| f.id == u.figure).unwrap_or_else(|| panic!("no figure for {}", u.figure)), looks));
                            let spot = Arena::spot(hero, i);
                            self.actors.push(Actor { id: u.id.clone(), name: u.name.clone(), body, facing: if hero { 1.0 } else { -1.0 }, hp: u.hp, max_hp: u.max_hp, conditions: vec![], charging: None, from: spot, to: spot, moved: -9.0, fell: None, hurt: -9.0, rush: None, focus: 0.0, thrown: 0.0, cover: None });
                        }
                    }
                }
                self.stage_events(events, view.pending.is_some());
                self.cues.push_back(Cue::Show(view));
            }
            _ => {}
        }
    }

    /// Turns facts into a show. The swing comes right before its first result.
    /// Puts the events in the order they should be seen: first the swing, then at the moment of contact the reaction and
    /// the result together, and what was learned from it last.
    fn stage_events(&mut self, events: Vec<Event>, pending: bool) {
        let mut learned = vec![];
        let mut back: Option<Act> = None;
        for (i, e) in events.iter().enumerate() {
            if let Event::Used { who, kind, damage_type, target, .. } = e {
                self.act = Some(Act { who: who.clone(), kind: *kind, damage_type: *damage_type, targets: vec![target.clone()], reaction: None });
            }
            let lands = matches!(e, Event::Hit { .. } | Event::Reacted { .. } | Event::Healed { .. } | Event::Condition { .. } | Event::Charges { .. } | Event::Lines { .. } | Event::Turn { .. });
            if lands && let Some(mut act) = self.act.take() {
                let rest = || events[i..].iter().take_while(|e| !matches!(e, Event::Turn { .. } | Event::Round { .. }));
                let hits: Vec<String> = rest().filter_map(|e| if let Event::Hit { target, .. } = e { Some(target.clone()) } else { None }).filter(|t| self.is_hero(t) != self.is_hero(&act.who)).collect();
                if let Some((who, reaction, target)) = rest().find_map(|e| if let Event::Reacted { who, reaction, target } = e { Some((who.clone(), *reaction, target.clone())) } else { None }) {
                    // The attacker goes for the one they meant to hit.
                    act.targets = vec![target];
                    if reaction == Reaction::Riposte { back = Some(Act { who: who.clone(), kind: Kind::Melee, damage_type: Some(DamageType::Blade), targets: vec![act.who.clone()], reaction: None }); }
                    act.reaction = Some((who, reaction));
                } else if !hits.is_empty() { act.targets = hits; }
                self.cues.push_back(Cue::Swing(act));
            }
            if matches!(e, Event::Hit { target, .. } if back.as_ref().is_some_and(|b| b.targets[0] == *target)) && let Some(act) = back.take() { self.cues.push_back(Cue::Swing(act)); }
            if matches!(e, Event::Turn { .. } | Event::Round { .. } | Event::Ended { .. }) { self.cues.extend(learned.drain(..).map(Cue::Happened)); }
            if matches!(e, Event::Learned { .. }) { learned.push(e.clone()); } else { self.cues.push_back(Cue::Happened(e.clone())); }
        }
        self.cues.extend(learned.into_iter().map(Cue::Happened));
        if !pending && let Some(act) = self.act.take() { self.cues.push_back(Cue::Swing(act)); }
    }

    fn play(&mut self, cue: Cue, clock: f32) -> f32 {
        match cue {
            Cue::Show(view) => {
                for u in view.heroes.iter().chain(&view.foes) {
                    if let Some(a) = self.actor(&u.id) {
                        (a.hp, a.conditions, a.charging) = (u.hp, u.conditions.clone(), u.charging.clone());
                        if !a.has(Condition::Braced) && a.body.action == Move::Guard { a.body.play(Move::Idle, clock); }
                    }
                }
                self.arrange(&view.heroes.iter().map(|u| u.id.clone()).collect::<Vec<_>>(), &view.foes.iter().map(|u| u.id.clone()).collect::<Vec<_>>(), clock);
                self.picked = None;
                self.view = Some(*view);
                0.0
            }
            Cue::Swing(act) => {
                self.damage_type = act.damage_type;
                let Some(me) = self.see(&act.who) else { return 0.0 };
                let reaction = act.reaction.as_ref().map(|r| r.1);
                let mut targets: Vec<(Vec2, Vec2)> = act.targets.iter().filter_map(|t| self.see(t)).map(|t| (t.chest(), t.to + vec2(t.facing * 78.0, 6.0))).collect();
                let (from, bow) = (me.chest() + vec2(me.facing * 40.0, 0.0), me.body.outfit.get(Slot::Main).grip() == Grip::Bow);
                match act.kind { Kind::Shot => self.hear(Noise::Arrow), Kind::Spell => self.hear(Noise::Spell), Kind::Trick => self.hear(Noise::Wind), _ => {} }
                match (&act.reaction, act.targets.first().and_then(|t| self.see(t)).map(|t| (t.to, t.facing))) {
                    // Has to be there before the blow lands.
                    (Some((who, Reaction::Intercept)), Some((spot, facing))) => {
                        for t in &mut targets { t.1.x += facing * 52.0; }
                        if let Some(a) = self.actor(who) { a.cover = Some((spot + vec2(facing * 52.0, 8.0), clock)); }
                    }
                    // A cancelled spell never arrives.
                    (Some((_, Reaction::Counterspell)), _) => for t in &mut targets { t.0 = from.lerp(t.0, 0.5); },
                    _ => {}
                }
                let Some(me) = self.actor(&act.who) else { return 0.0 };
                me.rush = if act.kind == Kind::Melee && targets.len() == 1 { Some(targets[0].1) } else { None };
                me.body.play(if matches!(act.kind, Kind::Help | Kind::Own) { Move::Guard } else { Move::Attack }, clock);
                if matches!(act.kind, Kind::Shot | Kind::Spell | Kind::Trick) {
                    let color = if act.kind == Kind::Trick { Color::from_hex(0xd9bf8a) } else { act.damage_type.map_or(PAPER, type_color) };
                    self.fizzle = targets.first().map(|t| t.0);
                    for (to, _) in targets { self.fx.shoot(from, to, color, act.kind == Kind::Shot && bow, clock + CONTACT - SHOT_TIME); }
                }
                if matches!(act.kind, Kind::Help | Kind::Own) { 0.25 } else if reaction == Some(Reaction::Duck) { CONTACT - DUCK } else { CONTACT }
            }
            Cue::Happened(event) => self.show(event, clock),
        }
    }

    fn show(&mut self, event: Event, clock: f32) -> f32 {
        let above = |a: &Arena, id: &str| a.see(id).map_or(vec2(640.0, 300.0), |u| u.top() - vec2(0.0, 14.0 + 24.0 * u.conditions.len() as f32 + 40.0 * u.focus));
        self.beat |= matches!(event, Event::Hit { .. } | Event::Reacted { .. } | Event::Charging { .. } | Event::Interrupted { .. } | Event::Held { .. } | Event::Healed { .. });
        match event {
            Event::Round { number, .. } => { self.active = None; self.target = None; self.banner = Some((format!("ROUND {number}"), String::new(), PAPER, clock)); 0.7 }
            Event::Turn { who } => {
                self.target = None;
                let hero = self.is_hero(&who);
                if hero { self.hear(Noise::Turn); }
                self.active = Some(who.clone());
                self.banner = Some((format!("{}'S TURN", self.name(&who).to_uppercase()), if hero { "Your move".into() } else { String::new() }, if hero { AMBER } else { BAD }, clock));
                if hero { 0.65 } else { 0.85 }
            }
            Event::Used { who, skill, target, .. } => {
                self.active = Some(who.clone());
                self.target = Some(target);
                let hero = self.is_hero(&who);
                self.fx.pop(skill, above(self, &who), 32.0, if hero { AMBER } else { BAD }, clock);
                if hero { 0.2 } else { 0.7 }
            }
            Event::Hit { target, quality, damage, weak } => {
                let at = above(self, &target);
                if quality == Quality::Miss {
                    // Sways out of the way.
                    if let Some(a) = self.actor(&target) { (a.hurt, a.thrown) = (clock - 0.05, 20.0); }
                    self.fx.pop("MISS", at, 44.0, QUIET, clock);
                    self.hear(Noise::Dodge);
                    return 0.45;
                }
                let Some(a) = self.actor(&target) else { return 0.0 };
                a.hp = (a.hp - damage).max(0);
                a.hurt = clock;
                a.thrown = match quality { Quality::Miss | Quality::Glance => 6.0, Quality::Clean => 16.0, Quality::Critical => 34.0 };
                let (feet, away, braced) = (a.to, -a.facing, a.has(Condition::Braced));
                if !a.has(Condition::Braced) && a.body.action != Move::Guard && damage > 0 { a.body.play(Move::Hurt, clock); }
                let chest = a.chest();
                if weak { self.fx.pop("WEAK SPOT", at, 24.0, GOOD, clock); }
                let (text, size, color) = match quality { Quality::Miss | Quality::Glance => (format!("weak {damage}"), 28.0, QUIET), Quality::Clean => (damage.to_string(), 48.0, WHITE), Quality::Critical => (format!("{damage}!"), 66.0, AMBER) };
                if damage > 0 { self.fx.pop(text, at, size, color, clock); self.fx.burst(chest, color, 10 + damage as usize * 2, clock); }
                if quality == Quality::Critical { self.fx.pop("CRITICAL!", at - vec2(0.0, 62.0), 34.0, AMBER, clock); }
                let big = quality == Quality::Critical || damage >= 10;
                if damage > 0 {
                    let (mark, noise) = match self.damage_type { Some(DamageType::Blade) => (Mark::Cut, Noise::Blade), Some(DamageType::Frost) => (Mark::Ice, Noise::Frost), Some(DamageType::Spirit) => (Mark::Wind, Noise::Wind), _ => (Mark::Thud, Noise::Blunt) };
                    self.fx.strike(mark, chest, away, match quality { Quality::Miss | Quality::Glance => 0.6, Quality::Clean => 1.0, Quality::Critical => 1.5 }, clock);
                    // A weak hit is the same weapon, only softer.
                    if braced { self.hear(Noise::Block); }
                    self.noises.push((noise, if quality == Quality::Glance || braced { 0.4 } else { 1.0 }));
                }
                if big { self.fx.shake(clock); self.fx.dust(feet, 14, clock); self.hear(Noise::Big); (self.freeze_at, self.frozen) = (clock + 0.06, 0.09); }
                0.3
            }
            Event::Reacted { who, reaction, .. } => {
                let hero = self.is_hero(&who);
                self.fx.pop(format!("{}!", reaction.name().to_uppercase()), above(self, &who), 36.0, if hero { GOOD } else { BAD }, clock);
                self.hear(match reaction { Reaction::Counterspell => Noise::Cancel, Reaction::Parry => Noise::Parry, Reaction::Slip | Reaction::Duck => Noise::Dodge, Reaction::Intercept | Reaction::Riposte => Noise::React });
                if let Some(a) = self.actor(&who) { a.body.play(Move::Guard, clock); }
                // No pause: the blow lands in the same moment.
                self.ducking = reaction == Reaction::Duck;
                if reaction != Reaction::Counterspell { return 0.0; }
                if let Some(at) = self.fizzle.take() { self.fx.burst(at, Color::from_hex(0x84d2ff), 50, clock); }
                0.7
            }
            Event::Healed { who, amount } => {
                if let Some(a) = self.actor(&who) { a.hp = (a.hp + amount).min(a.max_hp); }
                self.hear(Noise::Heal);
                self.fx.pop(format!("+{amount}"), above(self, &who), 40.0, GOOD, clock);
                0.35
            }
            Event::Condition { who, condition, on } => {
                let Some(a) = self.actor(&who) else { return 0.0 };
                a.conditions.retain(|c| *c != condition);
                if !on { if condition == Condition::Braced && a.body.action == Move::Guard { a.body.play(Move::Idle, clock); } return 0.0; }
                a.conditions.push(condition);
                if condition == Condition::Braced { a.body.play(Move::Guard, clock); self.hear(Noise::Shield); }
                let (_, word, color) = condition_look(condition);
                self.fx.pop(word.to_uppercase(), above(self, &who), 22.0, color, clock);
                0.32
            }
            Event::Charges { who, left } => {
                self.fx.pop(match left { 0 => "last spell used".into(), 1 => "1 spell left".into(), n => format!("{n} spells left") }, above(self, &who) - vec2(0.0, 34.0), 20.0, SPELL, clock);
                0.0
            }
            Event::Lines { heroes, foes } => { self.arrange(&heroes, &foes, clock); if std::mem::take(&mut self.ducking) { DUCK } else { 0.36 } }
            Event::Learned { figure, what } => {
                let name = self.view.as_ref().and_then(|v| v.foes.iter().find(|f| f.figure == figure)).map_or(figure, |f| f.name.split(' ').next().unwrap_or("").to_string());
                self.note = Some((format!("Discovered: {} of the {name}", match what { Secret::Weakness => "the weakness", Secret::Reaction => "the reaction" }), clock));
                0.6
            }
            Event::Charging { who, skill } => {
                let at = above(self, &who);
                self.hear(Noise::Charge);
                self.fx.pop(format!("prepares {skill}"), at, 28.0, BAD, clock);
                if let Some(a) = self.actor(&who) { a.charging = Some(skill); let c = a.chest(); self.fx.burst(c, BAD, 40, clock); }
                0.95
            }
            Event::Held { who } => {
                self.hear(Noise::Spell);
                self.fx.pop("keeps concentrating", above(self, &who) - vec2(0.0, 30.0), 22.0, Color::from_hex(0xc58aff), clock);
                0.5
            }
            Event::Interrupted { who } => {
                if let Some(a) = self.actor(&who) { a.charging = None; }
                self.hear(Noise::Cancel);
                self.fx.pop("INTERRUPTED!", above(self, &who), 38.0, GOOD, clock);
                0.7
            }
            Event::Fallen { who } => { if let Some(a) = self.actor(&who) { a.hp = 0; a.fell = Some(clock); a.charging = None; a.conditions.clear(); let at = a.to; self.fx.dust(at, 22, clock + 0.35); } self.hear(Noise::Fall); self.fx.shake(clock); 0.7 }
            Event::Ended { won } => { self.hear(if won { Noise::Win } else { Noise::Lose }); 0.5 }
        }
    }

    fn arrange(&mut self, heroes: &[String], foes: &[String], clock: f32) {
        for (hero, line) in [(true, heroes), (false, foes)] {
            for (i, id) in line.iter().enumerate() {
                let spot = Arena::spot(hero, i);
                if let Some(a) = self.actor(id) && a.to != spot {
                    (a.from, a.to, a.moved) = (a.home(clock), spot, clock);
                    let from = a.from;
                    self.fx.dust(from, 6, clock);
                    self.fx.dust(spot, 8, clock + 0.26);
                    if !self.noises.iter().any(|n| n.0 == Noise::Step) { self.hear(Noise::Step); }
                }
            }
        }
    }

    fn ready(&self) -> bool { !self.waiting && self.cues.is_empty() && self.view.as_ref().is_some_and(|v| v.turn.is_some()) }
    fn asks(&self) -> bool { !self.waiting && self.cues.is_empty() && self.view.as_ref().is_some_and(|v| v.pending.is_some()) }
    pub fn over(&self) -> bool { self.cues.is_empty() && self.view.as_ref().is_some_and(|v| v.won.is_some()) }
    fn send(&mut self, c: Command) { self.outbox.push(ClientMessage::Arena(c)); self.waiting = true; self.picked = None; }

    /// Moves the show on without drawing it.
    pub fn advance(&mut self, clock: f32) {
        let mut passed = (clock - self.last).clamp(0.0, 0.1);
        self.last = clock;
        let still = if self.now >= self.freeze_at { self.frozen.min(passed) } else { 0.0 };
        self.frozen -= still;
        passed -= still;
        self.now += passed;
        let clock = self.now;
        while clock >= self.busy_until { let Some(cue) = self.cues.pop_front() else { break }; self.busy_until = clock + self.play(cue, clock); }
        for a in &mut self.actors { if a.cover.is_some_and(|c| clock > c.1 + CONTACT + 0.75) { a.cover = None; } a.body.update(clock); if a.has(Condition::Braced) && a.body.action == Move::Idle { a.body.play(Move::Guard, clock); } }
        let step = (passed * 7.0).min(1.0);
        for a in &mut self.actors { let goal = f32::from(self.active.as_ref() == Some(&a.id) && a.fell.is_none()); a.focus += (goal - a.focus) * step; }
    }

    pub fn frame(&mut self, stage: &Stage, clock: f32, input: &Input) -> Leave {
        self.advance(clock);
        let clock = self.now;

        let hover = self.actors.iter().filter(|a| a.fell.is_none() && input.over(a.area())).min_by(|a, b| (a.to.x - input.mouse.x).abs().total_cmp(&(b.to.x - input.mouse.x).abs())).map(|a| a.id.clone());
        let hover = hover.or(self.look.clone().filter(|id| self.see(id).is_some()));
        let turn = self.view.as_ref().filter(|_| self.ready()).and_then(|v| v.turn.clone());
        let aim: Option<SkillView> = match (self.picked, &turn) { (Some(Card::Skill(i)), Some(t)) => t.skills.get(i).cloned(), _ => None };
        self.draw_actors(stage, clock, aim.as_ref(), hover.as_deref());
        self.draw_order(stage);
        self.fx.draw(stage, clock);
        self.draw_banner(stage, clock);

        if self.over() { return self.draw_end(stage, input); }
        if self.asks() { self.ask(stage, clock, input); if let Some(id) = hover { self.explain(stage, clock, &id, aim.as_ref()); } return Leave::Stay; }
        let Some(turn) = turn else { if let Some(id) = hover { self.explain(stage, clock, &id, None); } return Leave::Stay };
        if input.back { self.picked = None; }
        if let Some(id) = &hover { self.explain(stage, clock, id, aim.as_ref()); }
        if self.cards(stage, clock, input, &turn, hover.as_deref(), aim.as_ref()) { return Leave::Stay; }
        if let (true, Some(s), Some(id)) = (input.clicked, aim, hover) && s.forecasts.iter().any(|f| f.target == id) { self.send(Command::Skill { id: s.skill.id, target: id }); }
        Leave::Stay
    }

    fn draw_actors(&self, stage: &Stage, clock: f32, aim: Option<&SkillView>, hover: Option<&str>) {
        let choosing = self.ready();
        for hero in [true, false] { for i in 0..4 { stage.text(&(i + 1).to_string(), Arena::spot(hero, i) + vec2(0.0, 26.0), 15.0, Color::new(1.0, 1.0, 1.0, 0.28)); } }
        let mut order: Vec<&Actor> = self.actors.iter().collect();
        order.sort_by_key(|a| (a.fell.is_none(), self.active.as_ref() == Some(&a.id)));
        for a in order {
            let gone = a.fell.map_or(0.0, |t| (clock - t - 1.1) / 0.6);
            if gone >= 1.0 { continue; }
            let forecast = aim.and_then(|s| s.forecasts.iter().find(|f| f.target == a.id));
            let active = self.active.as_ref() == Some(&a.id);
            let light = if let Some(s) = aim { if forecast.is_some() || active { 1.0 } else if s.forecasts.is_empty() { 0.6 } else { 0.38 } } else if active || self.target.as_ref() == Some(&a.id) || self.active.is_none() { 1.0 } else if choosing { 0.62 } else { 0.5 };
            let ring = if forecast.is_some() { if hover == Some(a.id.as_str()) { WHITE } else { GOOD } } else if active { AMBER } else { Color::from_hex(0x55443a) };
            let mut at = a.at(clock);
            if a.has(Condition::OffBalance) && a.fell.is_none() { at.x += (clock * 7.0).sin() * 4.0; }
            let size = a.size() * (a.body.race.hips / 11.0).clamp(0.8, 1.3) * 0.74;
            if a.charging.is_some() { let pulse = 1.0 + 0.12 * (clock * 9.0).sin(); for i in 1..9 { draw_circle(at.x, at.y - a.body.height() * 0.5, (30.0 + i as f32 * 8.0) * pulse, Color::new(1.0, 0.2, 0.1, 0.05)); } }
            base(at, size, ring);
            let fall = a.fell.map_or(0.0, |t| ((clock - t) / 0.45).clamp(0.0, 1.0).powi(2));
            a.body.draw(at, a.size(), a.facing, clock, if a.facing > 0.0 { RIM } else { Color::from_hex(0x9fb2e8) }, Mood { fallen: fall, flash: clock - a.hurt < 0.05, light });
        }
        for a in self.actors.iter().filter(|a| a.fell.is_none()) { self.draw_labels(stage, a, clock, aim); }
    }

    fn draw_labels(&self, stage: &Stage, a: &Actor, clock: f32, aim: Option<&SkillView>) {
        let forecast = aim.and_then(|s| s.forecasts.iter().find(|f| f.target == a.id));
        let foot = a.home(clock) + vec2(0.0, 38.0);
        let share = a.hp as f32 / a.max_hp as f32;
        draw_rectangle(foot.x - 51.0, foot.y - 5.0, 102.0, 19.0, Color::new(0.03, 0.03, 0.06, 0.9));
        draw_rectangle(foot.x - 49.0, foot.y - 3.0, 98.0 * share, 15.0, dark(tip::health(share)));
        // What a normal hit would take.
        if let Some(f) = forecast.filter(|f| f.damage > 0) {
            let lost = f.damage.min(a.hp) as f32 / a.max_hp as f32;
            draw_rectangle(foot.x - 49.0 + 98.0 * (share - lost), foot.y - 3.0, 98.0 * lost, 15.0, Color::new(1.0, 1.0, 1.0, 0.45 + 0.25 * (clock * 6.0).sin()));
        }
        stage.text(&format!("{} / {}", a.hp, a.max_hp), foot + vec2(0.0, 4.5), 14.0, WHITE);
        stage.text(&a.name, foot + vec2(0.0, 25.0), 17.0, PAPER);
        if let Some(u) = self.view.as_ref().and_then(|v| v.heroes.iter().chain(&v.foes).find(|u| u.id == a.id)) {
            // One badge for the reaction, and for foes one for the weakness. "?" is still a secret.
            let badge = |x: f32, name: Option<&str>, color: Color, on: bool| {
                let c = vec2(foot.x + x, foot.y + 46.0);
                draw_circle(c.x, c.y, 11.0, Color::new(0.06, 0.05, 0.08, 0.95));
                draw_circle_lines(c.x, c.y, 11.0, 1.5, if on { color } else { Color { a: 0.35, ..QUIET } });
                match name { Some(n) => icon(n, c, 6.5, if on { color } else { Color { a: 0.35, ..QUIET } }), None => stage.text("?", c, 15.0, if on { color } else { QUIET }) }
            };
            let hero = a.facing > 0.0;
            let reaction = u.reaction.map(reaction_icon);
            badge(if hero { 0.0 } else { 14.0 }, reaction, if hero { GOOD } else { Color::from_hex(0xff9a7a) }, u.reaction_state == ReactionState::Ready);
            if !hero { badge(-14.0, u.weak.map(type_icon), u.weak.map_or(PAPER, type_color), true); }
        }
        let mut y = a.home(clock).y - a.body.height() * (1.0 + 0.2 * a.focus) - 14.0;
        let top = foot.x + a.facing * 34.0 * a.focus;
        if let Some(f) = forecast {
            // The number is what usually happens. Its color says how good the situation is, and the icons say why.
            let color = spot_color(f.spot);
            if f.damage > 0 { stage.text(&f.damage.to_string(), vec2(top, y - 6.0), 38.0, color); }
            for (i, (why, helps)) in f.why.iter().enumerate() {
                let c = vec2(top + (i as f32 - (f.why.len() - 1) as f32 / 2.0) * 22.0, y - 34.0);
                draw_circle(c.x, c.y, 10.0, Color::new(0.06, 0.05, 0.08, 0.9));
                icon(why_icon(why, aim), c, 6.5, if *helps { GOOD } else { BAD });
            }
            y -= 56.0;
        }
        for c in &a.conditions {
            let (name, word, color) = condition_look(*c);
            draw_rectangle(top - 52.0, y - 11.0, 104.0, 21.0, Color::new(0.06, 0.05, 0.08, 0.85));
            icon(name, vec2(top - 40.0, y), 7.0, color);
            stage.text(word, vec2(top + 9.0, y), 14.0, color);
            y -= 24.0;
        }
        if let Some(skill) = &a.charging {
            let (text, color) = match forecast.and_then(|f| f.stops) {
                Some(s) => (format!("{} {skill}", stop_word(s)), match s { Stop::Likely => GOOD, Stop::Maybe => AMBER, _ => BAD }),
                None => (format!("{skill} next!"), Color { a: 0.75 + 0.25 * (clock * 9.0).sin(), ..BAD }),
            };
            stage.text(&text, vec2(top, y), 17.0, color);
        }
    }

    /// Everything known about one fighter, next to them.
    fn explain(&self, stage: &Stage, clock: f32, id: &str, aim: Option<&SkillView>) {
        let (Some(a), Some(v)) = (self.see(id), &self.view) else { return };
        let hero = self.is_hero(id);
        let Some(u) = v.heroes.iter().chain(&v.foes).find(|u| u.id == id) else { return };
        let lines: Vec<Line> = about_unit(u, hero).into_iter().map(|f| fact_line(f, u.reaction)).collect();
        // While the game asks for a reaction, the space above is taken: use the other side.
        let (x, bottom) = if self.asks() { (if hero { 900.0 } else { 380.0 }, 610.0) } else {
            let aimed = aim.is_some_and(|s| s.forecasts.iter().any(|f| f.target == id));
            (a.home(clock).x, a.home(clock).y - a.body.height() * (1.0 + 0.2 * a.focus) - 30.0 - 24.0 * (u.conditions.len() + usize::from(u.charging.is_some())) as f32 - if aimed { 50.0 } else { 0.0 })
        };
        tip::draw(stage, x, bottom, &a.name, &format!("{} of {} health", u.hp, u.max_hp), Some(u.hp as f32 / u.max_hp as f32), &lines);
    }

    fn draw_order(&self, stage: &Stage) {
        let Some(view) = &self.view else { return };
        let list: Vec<&String> = view.order.iter().filter(|id| self.see(id).is_some_and(|a| a.fell.is_none())).collect();
        let start = 640.0 - list.len() as f32 * 48.0;
        stage.text(&format!("ROUND {}", view.round), vec2(start - 52.0, 27.0), 14.0, QUIET);
        for (n, id) in list.iter().enumerate() {
            let now = self.active.as_ref() == Some(*id);
            let r = Rect::new(start + n as f32 * 96.0, if now { 8.0 } else { 13.0 }, 90.0, if now { 38.0 } else { 28.0 });
            if now { draw_rectangle(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0, AMBER); }
            draw_rectangle(r.x, r.y, r.w, r.h, Color::from_hex(if self.is_hero(id) { 0x2d4a63 } else { 0x6b2a2c }));
            stage.text(&self.name(id), r.center(), 15.0, PAPER);
        }
    }

    fn draw_banner(&mut self, stage: &Stage, clock: f32) {
        if self.banner.as_ref().is_some_and(|b| clock - b.3 > 1.1) { self.banner = None; }
        if let Some((big, small, color, since)) = &self.banner {
            let t = clock - since;
            let a = (t / 0.12).min((1.1 - t) / 0.25).clamp(0.0, 1.0);
            let slide = (1.0 - (t / 0.18).min(1.0)).powi(2) * 220.0;
            draw_rectangle(0.0, 128.0, W, 96.0, Color::new(0.03, 0.02, 0.05, 0.72 * a));
            draw_rectangle(0.0, 126.0, W, 2.5, Color { a, ..*color });
            draw_rectangle(0.0, 224.0, W, 2.5, Color { a, ..*color });
            stage.text(big, vec2(640.0 - slide, if small.is_empty() { 176.0 } else { 166.0 }), 48.0, Color { a, ..*color });
            if !small.is_empty() { stage.text(small, vec2(640.0 + slide, 204.0), 19.0, Color { a, ..PAPER }); }
        }
        if self.note.as_ref().is_some_and(|n| clock - n.1 > 2.8) { self.note = None; }
        if let Some((text, since)) = &self.note {
            let a = ((2.8 - (clock - since)) / 0.4).min(1.0);
            draw_rectangle(420.0, 240.0, 440.0, 38.0, Color::new(0.07, 0.05, 0.08, 0.88 * a));
            stage.text(text, vec2(640.0, 259.0), 19.0, Color { a, ..AMBER });
        }
    }

    /// The cards. True if one was clicked.
    fn cards(&mut self, stage: &Stage, clock: f32, input: &Input, turn: &ArenaTurn, hover: Option<&str>, aim: Option<&SkillView>) -> bool {
        let mut hint: Option<(String, Color)> = None;
        let mut clicked = None;
        let mut tip: Option<(f32, SkillView)> = None;
        let place = self.view.as_ref().and_then(|v| v.heroes.iter().position(|h| h.id == turn.hero)).map_or(0, |i| i + 1);
        let (w, h, y) = (112.0, 92.0, H - 97.0);
        let total = turn.skills.len() as f32 * (w + 8.0) + 24.0 + w + 8.0 + 24.0 + 2.0 * 78.0;
        let mut x = (W - total) / 2.0;
        let me = self.view.as_ref().and_then(|v| v.heroes.iter().find(|h| h.id == turn.hero)).cloned();
        if let Some(me) = &me { self.portrait(stage, clock, me, x - 212.0); }
        let mut slot = |arena: &Arena, card: Card, x: f32, w: f32, name: &str, picture: &str, color: Color, on: bool| -> (Rect, bool) {
            let mut r = Rect::new(x, y, w, h);
            let over = input.over(r);
            if arena.picked == Some(card) { r.y -= 9.0; }
            panel(r, on && (over || arena.picked == Some(card)));
            let c = if on { color } else { Color { a: 0.28, ..QUIET } };
            draw_rectangle(r.x, r.y, r.w, 4.0, c);
            icon(picture, vec2(r.center().x, r.y + 33.0), 21.0, c);
            stage.text(name, vec2(r.center().x, r.y + 65.0), 14.0, if on { PAPER } else { Color { a: 0.35, ..PAPER } });
            if on && input.hit(Rect::new(x, y, w, h)) { clicked = Some(card); }
            (r, over)
        };
        for (i, s) in turn.skills.iter().enumerate() {
            let on = !s.forecasts.is_empty();
            let color = s.skill.damage_type.map_or(if s.skill.kind == Kind::Help { GOOD } else { Color::from_hex(0xd9bf8a) }, type_color);
            let (r, over) = slot(self, Card::Skill(i), x, w, &s.skill.name, &s.skill.icon, color, on);
            if s.skill.damage > 0 { stage.text(&s.skill.damage.to_string(), vec2(r.x + r.w - 15.0, r.y + 18.0), 19.0, if on { PAPER } else { QUIET }); }
            // Dots: where you must stand (left) and who it reaches (right). The gap is the middle of the field.
            let reach_color = if s.skill.kind == Kind::Help { GOOD } else { BAD };
            for p in 1..=4usize {
                let left = vec2(r.center().x - 5.0 - p as f32 * 10.0, r.y + 82.0);
                let right = vec2(r.center().x + 5.0 + p as f32 * 10.0, r.y + 82.0);
                draw_circle(left.x, left.y, 3.6, if s.skill.from.contains(&p) { AMBER } else { Color::from_hex(0x453a3c) });
                draw_circle(right.x, right.y, 3.6, if s.skill.reach.contains(&p) { reach_color } else { Color::from_hex(0x453a3c) });
                if p == place { draw_circle_lines(left.x, left.y, 5.6, 1.2, WHITE); }
            }
            if s.skill.is_spell() { draw_poly(r.x + 14.0, r.y + 18.0, 4, 7.0, 0.0, if on { SPELL } else { Color { a: 0.35, ..QUIET } }); }
            if over || self.look.as_ref() == Some(&s.skill.id) { tip = Some((r.center().x, s.clone())); }
            x += w + 8.0;
        }
        x += 24.0;
        if slot(self, Card::Brace, x, w, "Raise Shield", "shield", AMBER, true).1 { hint = Some(("Until your next turn, hits on you are usually weak and nobody can move you".into(), PAPER)); }
        x += w + 32.0;
        if slot(self, Card::Forward, x + 78.0, 70.0, "Forward", "right", Color::from_hex(0x8fb8e8), turn.step_forward).1 { hint = Some(("Swap with the friend in front. Free, once per turn".into(), PAPER)); }
        if slot(self, Card::Back, x, 70.0, "Back", "left", Color::from_hex(0x8fb8e8), turn.step_back).1 { hint = Some(("Swap with the friend behind. Free, once per turn".into(), PAPER)); }

        if clicked.is_none() && let Some(k) = input.key {
            let all: Vec<(Card, bool)> = turn.skills.iter().enumerate().map(|(i, s)| (Card::Skill(i), !s.forecasts.is_empty())).chain([(Card::Brace, true), (Card::Back, turn.step_back), (Card::Forward, turn.step_forward)]).collect();
            clicked = all.get(k).filter(|c| c.1).map(|c| c.0);
        }
        if hint.is_none() {
            if let Some(s) = aim {
                let f = s.forecasts.iter().find(|f| Some(f.target.as_str()) == hover);
                hint = Some(match f {
                    Some(f) if s.skill.kind == Kind::Help || f.damage == 0 => (s.skill.text.clone(), PAPER),
                    Some(f) => {
                        let why = f.why.iter().map(|(t, helps)| format!("{} {t}", if *helps { "+" } else { "-" })).collect::<Vec<_>>().join("   ");
                        (format!("{}{}", spot_text(f.spot), if why.is_empty() { why } else { format!("   ({why})") }), spot_color(f.spot))
                    }
                    None => (if s.skill.kind == Kind::Help { "Pick a friend" } else { "Pick a target" }.into(), PAPER),
                });
            }
        }
        if let Some((text, color)) = hint && self.banner.is_none() { stage.text(&text, vec2(640.0, 88.0), 21.0, color); }
        if let Some((x, s)) = tip {
            let lines: Vec<Line> = about_skill(&s, place, me.map_or(0, |m| m.charges)).into_iter().map(|f| fact_line(f, None)).collect();
            tip::draw(stage, x, y - 16.0, &s.skill.name, "", None, &lines);
        }
        let Some(card) = clicked else { return false };
        self.hear(Noise::Card);
        match card {
            Card::Brace => self.send(Command::Brace),
            Card::Forward => self.send(Command::Step { forward: true }),
            Card::Back => self.send(Command::Step { forward: false }),
            Card::Skill(_) => self.picked = if self.picked == Some(card) { None } else { Some(card) },
        }
        true
    }

    /// Whose cards these are: the hero up close, the name, and the spells left.
    fn portrait(&self, stage: &Stage, clock: f32, me: &UnitView, x: f32) {
        let Some(a) = self.see(&me.id) else { return };
        let r = Rect::new(x, H - 104.0, 194.0, 104.0);
        draw_rectangle(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0, AMBER);
        draw_rectangle(r.x, r.y, r.w, r.h, Color::from_hex(0x2d2430));
        // Big enough that the screen's edge cuts it off below the chest.
        let scale = 96.0 / (a.body.race.torso + a.body.race.head * 2.0);
        let feet = vec2(r.x + 48.0, H + a.body.race.leg * scale + 8.0);
        a.body.draw(feet, scale, 1.0, clock, RIM, FINE);
        draw_rectangle(r.x + 98.0, r.y, r.w - 98.0, r.h, Color::from_hex(0x2d2430)); // keeps weapons off the name
        stage.text(&a.name, vec2(r.x + 146.0, r.y + 28.0), 20.0, AMBER);
        stage.text("your move", vec2(r.x + 146.0, r.y + 49.0), 13.0, PAPER);
        for i in 0..me.max_charges { let c = vec2(r.x + 146.0 + (i as f32 - (me.max_charges - 1) as f32 / 2.0) * 20.0, r.y + 72.0); if i < me.charges { draw_poly(c.x, c.y, 4, 8.0, 0.0, SPELL); } else { draw_poly_lines(c.x, c.y, 4, 8.0, 0.0, 1.5, QUIET); } }
        if me.max_charges > 0 { stage.text("spells", vec2(r.x + 146.0, r.y + 91.0), 12.0, SPELL); }
    }

    /// The fight stands still: react, or let it happen?
    fn ask(&mut self, stage: &Stage, clock: f32, input: &Input) {
        let Some(p) = self.view.as_ref().and_then(|v| v.pending.clone()) else { return };
        let (Some(from), Some(to)) = (self.see(&p.attacker).map(Actor::chest), self.see(&p.target).map(Actor::chest)) else { return };
        let friend = p.skill.kind == Kind::Help;
        if !p.skill.area && p.attacker != p.target {
            let way = (to - from).normalize_or_zero();
            for i in 0..12 { let q = from.lerp(to, ((i as f32 + (clock * 3.0).fract()) / 12.0).min(1.0)); draw_poly(q.x, q.y, 3, 9.0, way.y.atan2(way.x).to_degrees(), Color { a: 0.8, ..BAD }); }
        }
        draw_rectangle(0.0, 62.0, W, 232.0, Color::new(0.03, 0.02, 0.05, 0.80));
        draw_rectangle(0.0, 60.0, W, 2.5, BAD);
        draw_rectangle(0.0, 294.0, W, 2.5, BAD);
        let what = if p.skill.area { format!("hits everyone for {}", p.damage) } else if friend { format!("heals {} and makes them furious", self.name(&p.target)) } else { format!("hits {} for {}, who has {} health", self.name(&p.target), p.damage, self.see(&p.target).map_or(0, |a| a.hp)) };
        stage.text(&p.skill.name.to_uppercase(), vec2(640.0, 92.0), 38.0, BAD);
        stage.text(&format!("{} {what}. React?", self.name(&p.attacker)), vec2(640.0, 128.0), 21.0, PAPER);
        let n = p.options.len() + 1;
        let w = 290.0;
        let mut chosen = None;
        for i in 0..n {
            let r = Rect::new(640.0 - n as f32 * (w + 12.0) / 2.0 + i as f32 * (w + 12.0) + 6.0, 154.0, w, 118.0);
            panel(r, input.over(r));
            let (picture, color, title, text) = match p.options.get(i) {
                Some((hero, reaction)) => (reaction_icon(*reaction), GOOD, format!("{}: {}", self.name(hero), reaction.name()), reaction.text()),
                None => ("wait", QUIET, "Let it happen".into(), "Keep your reactions for later"),
            };
            icon(picture, vec2(r.center().x, r.y + 32.0), 20.0, color);
            stage.text(&title, vec2(r.center().x, r.y + 70.0), 20.0, color);
            let left = p.options.get(i).filter(|o| o.1 == Reaction::Counterspell).and_then(|o| self.view.as_ref()?.heroes.iter().find(|h| h.id == o.0)).map(|h| h.charges);
            let text = left.map_or(text.to_string(), |n| format!("Cancels it. Costs 1 of your {n} spells"));
            stage.text(&text, vec2(r.center().x, r.y + 97.0), 12.5, PAPER);
            if input.hit(r) || input.key == Some(i) { chosen = Some(p.options.get(i).map(|o| o.0.clone())); }
        }
        if let Some(hero) = chosen { self.send(Command::React { hero }); }
    }

    fn draw_end(&self, stage: &Stage, input: &Input) -> Leave {
        let won = self.view.as_ref().and_then(|v| v.won) == Some(true);
        draw_rectangle(0.0, 0.0, W, H, Color::new(0.02, 0.01, 0.04, 0.55));
        stage.text(if won { "VICTORY" } else { "DEFEATED" }, vec2(640.0, 250.0), 84.0, if won { AMBER } else { BAD });
        if button(stage, Rect::new(440.0, 340.0, 190.0, 56.0), "Fight again", input) { return Leave::Again; }
        if button(stage, Rect::new(650.0, 340.0, 190.0, 56.0), "Menu", input) { return Leave::Menu; }
        Leave::Stay
    }

    // ----- For screenshots -----

    pub fn waits(&self) -> bool { self.ready() || self.asks() || self.over() }
    /// Nothing to show: waiting for the server.
    pub fn quiet(&self) -> bool { self.cues.is_empty() }
    /// Jumps over the rest of the show.
    pub fn skip(&mut self) {
        let clock = self.now;
        while let Some(cue) = self.cues.pop_front() { self.play(cue, clock); }
        for a in &mut self.actors { a.moved = -9.0; a.hurt = -9.0; a.body.play(Move::Idle, clock); if a.fell.is_some() { a.fell = Some(-9.0); } }
        (self.busy_until, self.fx, self.banner, self.note, self.beat) = (clock, Fx::default(), None, None, false);
        self.noises.clear();
    }
    /// True once after something worth a picture has happened.
    pub fn take_beat(&mut self) -> bool { std::mem::take(&mut self.beat) }
    /// Does what was typed. A skill without a target only picks its card.
    pub fn type_move(&mut self, typed: &str) -> Result<(), String> {
        let view = self.view.as_ref().ok_or("No fight yet")?;
        if let Some(what) = typed.trim().strip_prefix("look ") {
            self.look = Some(cli::find_unit(view, what).map_or(what.trim().into(), |(u, _)| u.id.clone()));
            return Ok(());
        }
        if let Some(i) = view.turn.as_ref().and_then(|t| t.skills.iter().position(|s| s.skill.id == typed.trim())) { self.picked = Some(Card::Skill(i)); return Ok(()); }
        let command = cli::parse(view, typed)?;
        self.send(command);
        Ok(())
    }
}

fn dark(c: Color) -> Color { Color::new(c.r * 0.72, c.g * 0.72, c.b * 0.72, 1.0) }

fn fact_line(f: Fact, reaction: Option<Reaction>) -> Line {
    let (picture, color) = match f.about {
        About::Danger => ("flame", BAD),
        About::Condition(c) => { let (picture, _, color) = condition_look(c); (picture, color) }
        About::Weakness(t) => (t.map_or("?", type_icon), t.map_or(PAPER, type_color)),
        About::Reaction(ready) => (reaction.map_or("?", reaction_icon), if ready { GOOD } else { QUIET }),
        About::Spells => ("spell", SPELL),
        About::Plain => ("dot", AMBER),
    };
    Line { picture, color, title: f.title, text: f.text }
}

fn spot_color(s: Spot) -> Color { match s { Spot::Good => GOOD, Spot::Even => WHITE, Spot::Bad => BAD } }
fn why_icon(why: &str, aim: Option<&SkillView>) -> &'static str {
    match why { "off balance" | "you are off balance" => "tilt", "distracted" => "stars", "furious" => "flame", "shield up" => "shield", "shaken" => "down", _ => aim.and_then(|s| s.skill.damage_type).map_or("dot", type_icon) }
}
fn condition_look(c: Condition) -> (&'static str, &'static str, Color) {
    let (picture, color) = match c { Condition::Braced => ("shield", 0x9cc4ff), Condition::OffBalance => ("tilt", 0x8fe07a), Condition::Distracted => ("stars", 0xffe08a), Condition::Furious => ("flame", 0xff7a4a), Condition::Shaken => ("down", 0xc58aff) };
    (picture, condition_word(c), Color::from_hex(color))
}
fn reaction_icon(r: Reaction) -> &'static str { match r { Reaction::Intercept => "shield", Reaction::Slip => "roll", Reaction::Counterspell => "cancel", Reaction::Riposte | Reaction::Parry => "sword", Reaction::Duck => "swap" } }
fn type_icon(t: DamageType) -> &'static str { match t { DamageType::Blade => "sword", DamageType::Blunt => "hammer", DamageType::Fire => "flame", DamageType::Frost => "frost", DamageType::Lightning => "down", DamageType::Spirit => "gust" } }
