//! The fight on screen. It decides nothing: it plays back what the server says happened, then lets you choose.

use crate::fx::{Die, Fx, SHOT_TIME};
use crate::looks::{Figure, Grip, Look, Slot};
use crate::pose::{self, Action as Move};
use crate::rig::{Character, Mood};
use crate::stage::{base, Stage, H, W};
use crate::ui::*;
use macroquad::prelude::*;
use rules::content::{DamageType, RaceAbilityId, Reaction};
use rules::fight::{Action, Choice, EnemyHit, Event, Outcome, UseRace};
use rules::knowledge::Belief;
use server::protocol::*;
use std::collections::VecDeque;

/// Seconds from the start of an attack until it lands. Matches the third key in pose.rs.
const CONTACT: f32 = 0.475;

struct Actor { id: String, body: Character, home: Vec2, facing: f32, hp: i32, max_hp: i32, fell: Option<f32>, hurt: f32, /** Who it runs at while attacking. */ rush: Option<Vec2> }

impl Actor {
    fn at(&self, clock: f32) -> Vec2 {
        let (Some(goal), Move::Attack) = (self.rush, self.body.action) else { return self.home };
        let t = (clock - self.body.since) / pose::length(Move::Attack);
        let ease = |x: f32| { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) };
        self.home.lerp(goal, ease((t - 0.05) / 0.38) - ease((t - 0.66) / 0.34))
    }
    fn chest(&self, clock: f32) -> Vec2 { self.at(clock) - vec2(0.0, self.body.height() * 0.6) }
    fn top(&self) -> Vec2 { self.home - vec2(0.0, self.body.height()) }
    fn area(&self) -> Rect { let h = self.body.height(); Rect::new(self.home.x - 58.0, self.home.y - h - 20.0, 116.0, h + 66.0) }
}

/// One step of the show.
enum Cue { Happened(Event), /** The roll was shown and the swing arrives. */ Land(Event), Swing { who: String, at: Vec<String>, color: Option<DamageType> }, Show(Box<View>) }

#[derive(Clone, Copy, PartialEq)]
enum Card { Ability(usize), Guard, Study, Bonus, Race }

/// Where the player wants to go after this frame.
pub enum Leave { Stay, Again, Menu }

pub struct Battle {
    pub encounter: String,
    actors: Vec<Actor>, view: Option<View>,
    cues: VecDeque<Cue>, busy_until: f32,
    waiting: bool,
    picked: Option<Card>, race: Option<UseRace>, taunt: bool,
    /// Foresight has an enemy and now needs a damage type.
    foresee: Option<String>,
    note: Option<(String, f32)>,
    fx: Fx,
    outbox: Vec<ClientMessage>,
}

impl Battle {
    pub fn new(encounter: String) -> Battle {
        let outbox = vec![ClientMessage::StartFight { encounter: encounter.clone() }];
        Battle { encounter, actors: vec![], view: None, cues: VecDeque::new(), busy_until: 0.0, waiting: true, picked: None, race: None, taunt: false, foresee: None, note: None, fx: Fx::default(), outbox }
    }

    pub fn take_outbox(&mut self) -> Vec<ClientMessage> { std::mem::take(&mut self.outbox) }
    pub fn knock(&self, clock: f32) -> Vec2 { self.fx.knock(clock) }

    pub fn receive(&mut self, message: ServerMessage, party: &[(String, Character)], figures: &[Figure], looks: &[Look], clock: f32) {
        match message {
            ServerMessage::Welcome { .. } | ServerMessage::Arena { .. } => {}
            ServerMessage::Refused { reason } => { self.waiting = false; self.note = Some((reason, clock)); }
            ServerMessage::Step { events, view } => {
                self.waiting = false;
                if self.actors.is_empty() { self.enter(&view, party, figures, looks); }
                self.stage_events(events);
                self.cues.push_back(Cue::Show(view));
            }
        }
    }

    fn enter(&mut self, view: &View, party: &[(String, Character)], figures: &[Figure], looks: &[Look]) {
        let hero_spots = [vec2(268.0, 570.0), vec2(500.0, 570.0), vec2(160.0, 532.0), vec2(388.0, 534.0)];
        for (h, home) in view.heroes.iter().zip(hero_spots) {
            let body = party.iter().find(|p| p.0 == h.id).unwrap_or_else(|| panic!("no figure for {}", h.id)).1.clone();
            self.actors.push(Actor { id: h.id.clone(), body, home, facing: 1.0, hp: h.hp, max_hp: h.max_hp, fell: None, hurt: -9.0, rush: None });
        }
        let spots: &[Vec2] = if view.enemies.len() == 1 { &[vec2(960.0, 568.0)] } else { &[vec2(815.0, 570.0), vec2(1005.0, 570.0), vec2(1150.0, 532.0), vec2(915.0, 532.0)] };
        for (i, e) in view.enemies.iter().enumerate() {
            let figure = figures.iter().find(|f| f.id == e.monster).unwrap_or_else(|| panic!("no figure for {}", e.monster));
            self.actors.push(Actor { id: e.id.clone(), body: Character::new(figure, looks), home: spots[i % spots.len()], facing: -1.0, hp: e.hp, max_hp: e.max_hp, fell: None, hurt: -9.0, rush: None });
        }
    }

    /// Turns facts into a little show: roll, swing, hit.
    fn stage_events(&mut self, events: Vec<Event>) {
        let all: Vec<String> = events.iter().filter_map(|e| match e { Event::Attack { enemy, .. } => Some(enemy.clone()), Event::EnemyAttack { hero, .. } => Some(hero.clone()), _ => None }).collect();
        let mut swung = false;
        for e in events {
            let swing = match &e {
                Event::Attack { hero, ability, .. } => Some((hero.clone(), self.ability_type(ability))),
                Event::EnemyAttack { enemy, .. } => Some((enemy.clone(), None)),
                _ => None,
            };
            self.cues.push_back(Cue::Happened(e.clone()));
            if let Some((who, color)) = swing {
                if !swung { self.cues.push_back(Cue::Swing { who, at: all.clone(), color }); }
                swung = true;
                self.cues.push_back(Cue::Land(e));
            }
        }
    }

    fn ability_type(&self, id: &str) -> Option<DamageType> {
        self.view.as_ref()?.turn.as_ref()?.abilities.iter().find(|a| a.id == id)?.damage_type
    }
    fn actor(&mut self, id: &str) -> &mut Actor { self.actors.iter_mut().find(|a| a.id == id).expect("someone in this fight") }
    fn see(&self, id: &str) -> &Actor { self.actors.iter().find(|a| a.id == id).expect("someone in this fight") }
    fn name(&self, id: &str) -> String {
        let Some(v) = &self.view else { return String::new() };
        v.heroes.iter().find(|h| h.id == id).map(|h| h.name.clone()).or_else(|| v.enemies.iter().find(|e| e.id == id).map(|e| e.name.clone())).unwrap_or_default()
    }

    fn roll(&mut self, value: i32, bonus: Option<i32>, title: String, result: (&'static str, Color), slow: f32, clock: f32) -> f32 {
        let sum = match bonus { Some(b) if b != 0 => format!("{value} {} {} = {}", if b > 0 { "+" } else { "-" }, b.abs(), value + b), _ => String::new() };
        self.fx.die = Some(Die { value, born: clock, lands: clock + slow, gone: clock + slow + 0.75, title, sum, result: result.0, color: result.1 });
        slow + 0.30
    }

    /// Plays one cue and says how long to wait before the next.
    fn play(&mut self, cue: Cue, clock: f32) -> f32 {
        match cue {
            Cue::Land(event) => self.land(event, clock),
            Cue::Show(view) => {
                for h in &view.heroes { self.sync(&h.id, h.hp, clock); if h.guarding.is_none() && self.see(&h.id).body.action == Move::Guard { self.actor(&h.id).body.play(Move::Idle, clock); } }
                for e in &view.enemies { self.sync(&e.id, e.hp, clock); }
                let done = view.outcome != Outcome::Ongoing;
                if self.view.as_ref().is_none_or(|v| v.current != view.current) { self.picked = None; self.race = None; self.foresee = None; }
                self.view = Some(*view);
                if done { 0.6 } else { 0.05 }
            }
            Cue::Swing { who, at, color } => {
                let targets: Vec<Vec2> = at.iter().map(|t| self.see(t).chest(clock)).collect();
                let me = self.see(&who);
                let grip = me.body.outfit.get(Slot::Main).grip();
                let spell = color.is_some_and(|c| !matches!(c, DamageType::Blade | DamageType::Blunt));
                let from = me.chest(clock) + vec2(me.facing * 40.0, 0.0);
                let near = at.first().map(|t| { let t = self.see(t); t.home + vec2(t.facing * (74.0 + me.body.scale * 26.0), 4.0) });
                let ranged = spell || matches!(grip, Grip::Bow | Grip::Staff);
                let me = self.actor(&who);
                me.rush = if ranged || at.len() > 1 { None } else { near };
                me.body.play(Move::Attack, clock);
                if ranged {
                    let paint = color.map_or(Color::from_hex(0xb36bff), type_color);
                    for to in targets { self.fx.shoot(from, to, paint, !spell && grip == Grip::Bow, clock + CONTACT - SHOT_TIME); }
                }
                CONTACT
            }
            Cue::Happened(event) => self.show(event, clock),
        }
    }

    fn show(&mut self, event: Event, clock: f32) -> f32 {
        let pop_at = |b: &Battle, id: &str| b.see(id).top() - vec2(0.0, 8.0);
        match event {
            Event::Attack { hero, roll, bonus, hit, critical, rerolled, enemy, .. } => {
                let Some(value) = roll else { return 0.0 };
                let title = format!("{} attacks {}{}", self.name(&hero), self.name(&enemy), if rerolled { " (Second Try)" } else { "" });
                let result = if critical { ("CRITICAL!", AMBER) } else if hit { ("HIT", GOOD) } else { ("MISS", BAD) };
                self.roll(value, Some(bonus), title, result, 0.55, clock)
            }
            Event::EnemyAttack { enemy, hero, roll, result, critical, .. } => {
                let title = format!("{} attacks {}", self.name(&enemy), self.name(&hero));
                let result = match result { _ if critical => ("CRITICAL!", BAD), EnemyHit::Hit => ("HIT", BAD), EnemyHit::Dodged => ("DODGED", GOOD), EnemyHit::Miss => ("MISS", GOOD) };
                self.roll(roll, None, title, result, 0.38, clock)
            }
            Event::Bonus { hero, enemy, roll, bonus, success, backfired } => {
                let name = self.view.as_ref().and_then(|v| v.turn.as_ref()).and_then(|t| t.bonus.as_ref()).map_or(String::new(), |b| b.name.clone());
                let result = if success { ("OPEN!", GOOD) } else if backfired { ("BACKFIRES!", BAD) } else { ("FAILED", BAD) };
                self.actor(&hero).body.play(Move::Guard, clock);
                let wait = self.roll(roll, Some(bonus), format!("{}: {name} on {}", self.name(&hero), self.name(&enemy)), result, 0.55, clock);
                wait + 0.45
            }
            Event::Study { hero, enemy, roll, bonus, success } => {
                let title = format!("{} studies {}", self.name(&hero), self.name(&enemy));
                self.roll(roll, Some(bonus), title, if success { ("FOUND SOMETHING", GOOD) } else { ("NOTHING", BAD) }, 0.55, clock) + 0.4
            }
            Event::EnemyDamaged { enemy, opening, amount, damage_type, reaction, .. } => {
                let at = self.see(&enemy).chest(clock);
                if opening.is_some() { self.fx.pop("DOUBLE DICE", pop_at(self, &enemy), 22.0, GOOD, clock); }
                let color = match reaction { Reaction::Weak => AMBER, Reaction::Normal => WHITE, _ => QUIET };
                self.fx.pop(amount.to_string(), pop_at(self, &enemy), if reaction == Reaction::Weak { 62.0 } else { 48.0 }, color, clock);
                self.fx.burst(at, type_color(damage_type), 16 + amount.min(30) as usize, clock);
                if amount >= 10 { self.fx.shake(clock); }
                self.wound(&enemy, amount, clock);
                0.35
            }
            Event::Discovered { hero, damage_type, reaction, .. } | Event::Foreseen { hero, damage_type, reaction, .. } => {
                if reaction == Reaction::Normal { return 0.0; }
                let (word, _) = reaction_word(reaction);
                self.note = Some((format!("{} discovered: {damage_type:?} {word}", self.name(&hero)), clock));
                0.75
            }
            Event::EnemyDefeated { enemy } => { self.fell(&enemy, clock); self.fx.shake(clock); 0.6 }
            Event::Downed { hero } => { self.fell(&hero, clock); self.fx.pop("DOWN!", pop_at(self, &hero), 34.0, BAD, clock); 0.6 }
            Event::Guard { hero, .. } => { self.actor(&hero).body.play(Move::Guard, clock); self.fx.pop("GUARD", pop_at(self, &hero), 26.0, AMBER, clock); 0.5 }
            Event::Support { hero, ability, .. } => {
                let name = self.view.as_ref().and_then(|v| v.turn.as_ref()).and_then(|t| t.abilities.iter().find(|a| a.id == ability)).map_or(ability, |a| a.name.clone());
                self.actor(&hero).body.play(Move::Guard, clock);
                self.fx.pop(name, pop_at(self, &hero), 26.0, AMBER, clock);
                0.55
            }
            Event::Healed { hero, amount, .. } => {
                self.fx.burst(self.see(&hero).home - vec2(0.0, 40.0), GOOD, 26, clock);
                self.fx.pop(format!("+{amount}"), pop_at(self, &hero), 44.0, GOOD, clock);
                let a = self.actor(&hero);
                a.hp = (a.hp + amount).min(a.max_hp);
                a.fell = None;
                0.5
            }
            Event::Race { hero, ability, .. } => {
                let name = match ability { RaceAbilityId::HoldTheLine => "Hold the Line!", RaceAbilityId::SlipAway => "Slip Away!", RaceAbilityId::Foresight => "Foresight!", RaceAbilityId::SecondTry => "Second Try!" };
                self.fx.pop(name, pop_at(self, &hero), 28.0, AMBER, clock);
                0.5
            }
            Event::Taunt { enemy, .. } => { self.fx.pop("TAUNTED", pop_at(self, &enemy), 24.0, AMBER, clock); 0.3 }
            Event::Empowered { enemy, amount, .. } => {
                self.fx.burst(self.see(&enemy).chest(clock), Color::from_hex(0xb36bff), 24, clock);
                self.fx.pop(format!("+{amount} DAMAGE"), pop_at(self, &enemy), 24.0, BAD, clock);
                0.35
            }
            Event::EnemyMove { enemy, move_name } => { self.fx.pop(move_name, pop_at(self, &enemy), 30.0, PAPER, clock); 0.55 }
            Event::Regenerated { enemy, amount } => {
                self.fx.pop(format!("+{amount}"), pop_at(self, &enemy), 34.0, GOOD, clock);
                let a = self.actor(&enemy);
                a.hp = (a.hp + amount).min(a.max_hp);
                0.45
            }
            Event::RegenerationStopped { enemy, .. } => { self.fx.pop("CAN'T HEAL", pop_at(self, &enemy), 24.0, GOOD, clock); 0.4 }
            Event::Ended { .. } => 0.4,
        }
    }

    fn land(&mut self, event: Event, clock: f32) -> f32 {
        let (who, miss, damage) = match event {
            Event::Attack { enemy, hit, .. } => (enemy, (!hit).then_some("MISS"), 0),
            Event::EnemyAttack { hero, result, damage, instead_of, .. } => {
                if instead_of.is_some() { let at = self.see(&hero).top() - vec2(0.0, 8.0); self.fx.pop("PROTECTS", at, 20.0, AMBER, clock); }
                (hero, match result { EnemyHit::Miss => Some("MISS"), EnemyHit::Dodged => Some("DODGED"), EnemyHit::Hit => None }, damage)
            }
            _ => return 0.0,
        };
        let top = self.see(&who).top() - vec2(0.0, 8.0);
        if let Some(word) = miss { self.fx.pop(word, top, 28.0, QUIET, clock); return 0.45; }
        if damage > 0 {
            self.fx.pop(format!("-{damage}"), top, 48.0, BAD, clock);
            self.fx.burst(self.see(&who).chest(clock), BAD, 18, clock);
            self.fx.shake(clock);
            self.wound(&who, damage, clock);
            return 0.5;
        }
        0.0
    }

    fn wound(&mut self, id: &str, amount: i32, clock: f32) {
        let a = self.actor(id);
        a.hp = (a.hp - amount).max(0);
        if amount == 0 { return; }
        a.hurt = clock;
        if a.body.action != Move::Guard { a.body.play(Move::Hurt, clock); }
    }
    fn fell(&mut self, id: &str, clock: f32) { let a = self.actor(id); a.hp = 0; a.fell.get_or_insert(clock); }
    /// The server's word is final, whatever the show did.
    fn sync(&mut self, id: &str, hp: i32, clock: f32) {
        let a = self.actor(id);
        a.hp = hp;
        if hp == 0 { a.fell.get_or_insert(clock); } else { a.fell = None; }
    }

    /// True when it is the player's move.
    pub fn ready(&self) -> bool { !self.waiting && self.cues.is_empty() && self.view.as_ref().is_some_and(|v| v.turn.is_some()) }
    fn send(&mut self, message: ClientMessage) { self.outbox.push(message); self.waiting = true; self.picked = None; self.foresee = None; }
    fn act(&mut self, action: Action) { let race = self.race.take(); self.send(ClientMessage::Act(Choice { action, race })); }

    pub fn frame(&mut self, stage: &Stage, clock: f32, input: &Input) -> Leave {
        while clock >= self.busy_until { let Some(cue) = self.cues.pop_front() else { break }; self.busy_until = clock + self.play(cue, clock); }
        for a in &mut self.actors { a.body.update(clock); }

        let ready = self.ready();
        let targets = if ready { self.targets() } else { vec![] };
        let hovered = self.actors.iter().filter(|a| input.over(a.area())).min_by(|a, b| (a.home.x - input.mouse.x).abs().total_cmp(&(b.home.x - input.mouse.x).abs())).map(|a| a.id.clone());
        self.draw_actors(stage, clock, &targets, hovered.as_deref());
        self.draw_order(stage);
        self.fx.draw(stage, clock);
        self.draw_note(stage, clock, hovered.as_deref());

        let Some(view) = self.view.clone() else { return Leave::Stay };
        if view.outcome != Outcome::Ongoing && self.cues.is_empty() { return self.draw_end(stage, input, view.outcome == Outcome::Won); }
        if !ready { return Leave::Stay; }
        let turn = view.turn.expect("ready means a hero's turn");

        if input.back { if self.picked.is_none() { self.race = None; } self.picked = None; self.foresee = None; }
        if let Some(enemy) = self.foresee.clone() {
            let known = view.enemies.iter().find(|e| e.id == enemy).map(|e| e.beliefs.clone()).unwrap_or_default();
            stage.text("Look into which type?", vec2(640.0, 392.0), 22.0, PAPER);
            for (i, t) in DamageType::ALL.into_iter().enumerate() {
                let r = Rect::new(640.0 - 369.0 + i as f32 * 124.0, 412.0, 118.0, 44.0);
                let done = known.iter().any(|b| b.0 == t && matches!(b.1, Belief::Known(_)));
                panel(r, !done && input.over(r));
                draw_rectangle(r.x, r.y, 6.0, r.h, type_color(t));
                stage.text(&format!("{t:?}"), r.center(), 18.0, if done { Color { a: 0.35, ..PAPER } } else { PAPER });
                if !done && input.hit(r) { self.send(ClientMessage::Foresee { target: enemy.clone(), damage_type: t }); return Leave::Stay; }
            }
        }
        if self.cards(stage, input, &turn) { return Leave::Stay; }
        if let (true, Some(id)) = (input.clicked, &hovered) && targets.contains(id) { self.aim(&turn, id.clone()); }
        Leave::Stay
    }

    /// Who can be clicked for the picked card.
    fn targets(&self) -> Vec<String> {
        let (Some(v), Some(card)) = (&self.view, self.picked) else { return vec![] };
        let Some(turn) = &v.turn else { return vec![] };
        let enemies = || v.enemies.iter().filter(|e| e.hp > 0).map(|e| e.id.clone()).collect::<Vec<_>>();
        let heroes = |keep: &dyn Fn(&HeroView) -> bool| v.heroes.iter().filter(|h| keep(h)).map(|h| h.id.clone()).collect::<Vec<_>>();
        match card {
            Card::Study | Card::Bonus => enemies(),
            Card::Guard => heroes(&|h| h.hp > 0), // clicking yourself covers nobody
            Card::Race => match turn.race.as_ref().map(|r| r.id) {
                Some(RaceAbilityId::HoldTheLine) => heroes(&|h| h.hp > 0 && h.id != turn.hero),
                Some(RaceAbilityId::Foresight) => enemies(),
                _ => vec![],
            },
            Card::Ability(i) => match turn.abilities[i].target {
                Target::Enemy => enemies(),
                Target::AnyHero => heroes(&|h| h.hp < h.max_hp),
                _ => vec![],
            },
        }
    }

    fn aim(&mut self, turn: &TurnView, id: String) {
        match self.picked {
            Some(Card::Study) => self.act(Action::Study { target: id }),
            Some(Card::Bonus) => self.send(ClientMessage::Bonus { target: id }),
            Some(Card::Guard) => self.act(Action::Guard { ally: (id != turn.hero).then_some(id) }),
            Some(Card::Race) if turn.race.as_ref().is_some_and(|r| r.id == RaceAbilityId::Foresight) => { self.foresee = Some(id); }
            Some(Card::Race) => { self.race = Some(UseRace { ally: Some(id) }); self.picked = None; }
            Some(Card::Ability(i)) => { let a = &turn.abilities[i]; let taunt = a.taunts && self.taunt; self.act(Action::Ability { id: a.id.clone(), targets: vec![id], taunt }); }
            None => {}
        }
    }

    /// The cards at the bottom. True if a card was clicked.
    fn cards(&mut self, stage: &Stage, input: &Input, turn: &TurnView) -> bool {
        struct Face { card: Card, name: String, first: String, second: String, text: String, color: Color, on: bool }
        let bonus = |b: i32| if b == 0 { "d20".to_string() } else { format!("d20{b:+}") };
        let mut faces: Vec<Face> = turn.abilities.iter().enumerate().map(|(i, a)| {
            let (first, second) = match a.damage_type {
                Some(t) => {
                    let (low, high) = a.previews.iter().fold((i32::MAX, 0), |m, p| (m.0.min(p.low), m.1.max(p.high)));
                    (format!("{t:?}  {}", a.to_hit.map_or("sure hit".into(), bonus)), damage_text(low, high))
                }
                None => (a.short.clone(), if a.ready { String::new() } else { "resting".into() }),
            };
            Face { card: Card::Ability(i), name: a.name.clone(), first, second, text: a.text.clone(), color: a.damage_type.map_or(AMBER, type_color), on: a.ready }
        }).collect();
        faces.push(Face { card: Card::Guard, name: "Guard".into(), first: "half damage".into(), second: "cover a friend".into(), text: "Until your next turn. Click a friend to take their hits too, or yourself for nobody".into(), color: AMBER, on: true });
        faces.push(Face { card: Card::Study, name: "Study".into(), first: bonus(turn.study.bonus), second: "reveal a secret".into(), text: turn.study.text.clone(), color: AMBER, on: true });
        if let Some(b) = &turn.bonus {
            faces.push(Face { card: Card::Bonus, name: b.name.clone(), first: format!("BONUS  {}", bonus(b.bonus)), second: "open for a friend".into(), text: format!("Try to {}. The next friend who hits it rolls double dice. You can still act", b.text), color: GOOD, on: true });
        }
        if let Some(r) = &turn.race {
            faces.push(Face { card: Card::Race, name: r.name.clone(), first: "once per fight".into(), second: if self.race.is_some() { "READY".into() } else { "free".into() }, text: format!("{}. You can still act", capital(&r.text)), color: Color::from_hex(0xc58aff), on: true });
        }

        let (w, h) = (150.0, 76.0);
        let left = (W - faces.len() as f32 * (w + 10.0) + 10.0) / 2.0;
        let mut hint = format!("{}'s turn", self.name(&turn.hero));
        let mut clicked = false;
        for (i, f) in faces.iter().enumerate() {
            let mut r = Rect::new(left + i as f32 * (w + 10.0), H - h - 6.0, w, h);
            let chosen = self.picked == Some(f.card) || f.card == Card::Race && self.race.is_some();
            let over = input.over(r);
            if chosen { r.y -= 8.0; }
            panel(r, f.on && (over || chosen));
            draw_rectangle(r.x, r.y, r.w, 5.0, if f.on { f.color } else { QUIET });
            let dim = |c: Color| if f.on { c } else { Color { a: 0.35, ..c } };
            stage.text(&f.name, vec2(r.center().x, r.y + 20.0), 18.0, dim(PAPER));
            stage.text(&f.first, vec2(r.center().x, r.y + 42.0), 14.0, dim(f.color));
            stage.text(&f.second, vec2(r.center().x, r.y + 61.0), 15.0, dim(PAPER));
            let taunts = matches!(f.card, Card::Ability(n) if turn.abilities[n].taunts);
            let pill = Rect::new(left - 70.0, H - 58.0, 60.0, 30.0);
            if taunts {
                panel(pill, self.taunt || input.over(pill));
                stage.text("Taunt", pill.center(), 15.0, if self.taunt { AMBER } else { QUIET });
                if input.over(pill) { hint = format!("On a hit, make the enemy target you next: {}", if self.taunt { "on" } else { "off" }); }
                if input.hit(pill) { self.taunt = !self.taunt; clicked = true; }
            }
            if over { hint = f.text.clone(); }
            if f.on && (input.hit(r) || input.key == Some(i)) { self.pick(f.card, turn); clicked = true; }
        }
        if !clicked && self.picked.is_some() && !input.over(Rect::new(0.0, H - 90.0, W, 90.0)) { hint = "Pick a target. Right click to go back".into(); }
        if self.fx.die.is_none() { stage.text(&hint, vec2(640.0, 92.0), 20.0, PAPER); }
        clicked
    }

    fn pick(&mut self, card: Card, turn: &TurnView) {
        self.foresee = None;
        if self.picked == Some(card) { self.picked = None; return; }
        match card {
            // Nothing to aim: do it right away.
            Card::Ability(i) => {
                let a = &turn.abilities[i];
                let friends = || self.view.iter().flat_map(|v| &v.heroes).filter(|h| h.id != turn.hero).map(|h| h.id.clone());
                let targets = match a.target { Target::AllEnemies | Target::Nobody => Some(vec![]), Target::Allies(n) => Some(friends().take(n).collect()), _ => None };
                if let Some(targets) = targets { let id = a.id.clone(); return self.act(Action::Ability { id, targets, taunt: false }); }
            }
            Card::Race => match turn.race.as_ref().map(|r| r.id) {
                _ if self.race.is_some() => { self.race = None; return; }
                Some(RaceAbilityId::SlipAway | RaceAbilityId::SecondTry) => { self.race = Some(UseRace { ally: None }); return; }
                _ => {}
            },
            _ => {}
        }
        self.picked = Some(card);
    }

    fn draw_actors(&self, stage: &Stage, clock: f32, targets: &[String], hovered: Option<&str>) {
        let mut order: Vec<&Actor> = self.actors.iter().collect();
        order.sort_by(|a, b| a.home.y.total_cmp(&b.home.y));
        let current = self.view.as_ref().filter(|v| v.outcome == Outcome::Ongoing).map(|v| v.current.as_str());
        for a in &order {
            let target = targets.contains(&a.id);
            let ring = if target && hovered == Some(a.id.as_str()) { WHITE } else if target { GOOD } else if current == Some(a.id.as_str()) { AMBER } else { Color::from_hex(0x65503d) };
            let fall = a.fell.map_or(0.0, |t| ((clock - t) / 0.45).clamp(0.0, 1.0).powi(2));
            let at = a.at(clock);
            let size = a.body.scale * (a.body.race.hips / 11.0).clamp(0.8, 1.3) * 0.78;
            if target || current == Some(a.id.as_str()) { for i in 1..7 { ring_glow(at, size, i as f32, ring); } }
            base(at, size, ring);
            a.body.draw(at, a.body.scale, a.facing, clock, if a.facing > 0.0 { RIM } else { Color::from_hex(0x9fb2e8) }, Mood { fallen: fall, flash: clock - a.hurt < 0.09, light: 1.0 });
        }
        for a in &order { self.draw_labels(stage, a, targets.contains(&a.id)); }
    }

    fn draw_labels(&self, stage: &Stage, a: &Actor, target: bool) {
        let Some(view) = &self.view else { return };
        let foot = a.home + vec2(0.0, 22.0);
        let share = a.hp as f32 / a.max_hp as f32;
        let w = if a.max_hp > 40 { 150.0 } else { 100.0 };
        draw_rectangle(foot.x - w / 2.0 - 2.0, foot.y - 2.0, w + 4.0, 12.0, Color::new(0.03, 0.03, 0.06, 0.9));
        draw_rectangle(foot.x - w / 2.0, foot.y, w * share, 8.0, if share > 0.5 { Color::from_hex(0x61c76b) } else if share > 0.25 { Color::from_hex(0xe5b13f) } else { Color::from_hex(0xea5c43) });
        stage.text(&format!("{}  {}", self.name(&a.id), a.hp), foot + vec2(0.0, 23.0), 18.0, if a.hp > 0 { PAPER } else { QUIET });
        if a.hp == 0 { return; }

        let mut tags: Vec<(String, Color)> = vec![];
        let mut y = a.top().y - 20.0;
        if let Some(h) = view.heroes.iter().find(|h| h.id == a.id) {
            if h.guarding.is_some() { tags.push(("guarding".into(), AMBER)); }
            if h.hit_bonus > 0 { tags.push((format!("+{} to hit", h.hit_bonus), GOOD)); }
            if h.slipping { tags.push(("slippery".into(), GOOD)); }
            if let Some(by) = &h.held_by { tags.push((format!("held by {}", self.name(by)), GOOD)); }
        }
        if let Some(e) = view.enemies.iter().find(|e| e.id == a.id) {
            let aimed = if target { self.preview(view, &e.id) } else { None };
            if let Some((text, color)) = aimed { stage.text(&text, vec2(a.home.x, y - 26.0), 24.0, color); }
            // What the party knows: one mark per damage type
            for (i, (t, b)) in e.beliefs.iter().enumerate() { mark(stage, vec2(a.home.x - 50.0 + i as f32 * 20.0, y), *t, *b); }
            y -= if target { 52.0 } else { 24.0 };
            if e.opened_by.is_some() { tags.push(("OPEN: double dice".into(), GOOD)); }
            if e.empowered > 0 { tags.push((format!("+{} next damage", e.empowered), BAD)); }
            if e.blinded { tags.push(("blinded".into(), GOOD)); }
            if let Some(by) = &e.taunted_by { tags.push((format!("hunting {}", self.name(by)), AMBER)); }
        }
        for (i, (text, color)) in tags.iter().enumerate() { stage.text(text, vec2(a.home.x, y - i as f32 * 20.0), 17.0, *color); }
    }

    /// What the picked attack would do to this enemy.
    fn preview(&self, view: &View, enemy: &str) -> Option<(String, Color)> {
        let Some(Card::Ability(i)) = self.picked else { return None };
        let p = view.turn.as_ref()?.abilities[i].previews.iter().find(|p| p.enemy == enemy)?;
        let (word, color) = match p.belief { Belief::Unknown => ("?".into(), PAPER), Belief::Known(r) => (reaction_word(r).0.to_string(), reaction_word(r).1), Belief::Probably(r) => (format!("{}?", reaction_word(r).0), reaction_word(r).1) };
        Some((format!("{}  {word}", damage_text(p.low, p.high).replace(" damage", "")), color))
    }

    fn draw_order(&self, stage: &Stage) {
        let Some(view) = &self.view else { return };
        let alive: Vec<_> = view.initiative.iter().filter(|i| self.see(&i.id).hp > 0).collect();
        let w = 104.0;
        for (n, i) in alive.iter().enumerate() {
            let now = i.id == view.current;
            let hero = self.see(&i.id).facing > 0.0;
            let r = Rect::new(640.0 - alive.len() as f32 * (w + 6.0) / 2.0 + n as f32 * (w + 6.0), if now { 14.0 } else { 18.0 }, w, if now { 42.0 } else { 34.0 });
            if now { draw_rectangle(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0, AMBER); }
            draw_rectangle(r.x, r.y, r.w, r.h, Color::from_hex(if hero { 0x2d4a63 } else { 0x6b2a2c }));
            stage.text(&self.name(&i.id).replace("Bandit ", ""), r.center(), 16.0, PAPER);
        }
    }

    fn draw_note(&mut self, stage: &Stage, clock: f32, hovered: Option<&str>) {
        if self.note.as_ref().is_some_and(|n| clock - n.1 > 2.6) { self.note = None; }
        if let Some((text, since)) = &self.note {
            let a = ((2.6 - (clock - since)) / 0.4).min(1.0);
            draw_rectangle(430.0, 374.0, 420.0, 40.0, Color::new(0.07, 0.05, 0.08, 0.85 * a));
            stage.text(text, vec2(640.0, 394.0), 20.0, Color { a, ..AMBER });
        } else if let Some(e) = self.view.as_ref().and_then(|v| v.enemies.iter().find(|e| Some(e.id.as_str()) == hovered && e.hp > 0)) && self.picked.is_none() && self.fx.die.is_none() {
            stage.text(&e.clue, vec2(640.0, 122.0), 17.0, QUIET);
        }
    }

    fn draw_end(&self, stage: &Stage, input: &Input, won: bool) -> Leave {
        draw_rectangle(0.0, 0.0, W, H, Color::new(0.02, 0.01, 0.04, 0.55));
        stage.text(if won { "VICTORY" } else { "DEFEATED" }, vec2(640.0, 250.0), 84.0, if won { AMBER } else { BAD });
        stage.text(if won { "The party stands" } else { "Everyone survives, and what you learned stays with you" }, vec2(640.0, 325.0), 22.0, PAPER);
        if button(stage, Rect::new(440.0, 380.0, 190.0, 56.0), "Fight again", input) { return Leave::Again; }
        if button(stage, Rect::new(650.0, 380.0, 190.0, 56.0), "Menu", input) { return Leave::Menu; }
        Leave::Stay
    }
}

fn ring_glow(at: Vec2, size: f32, i: f32, color: Color) {
    let k = size * (1.0 + i * 0.05);
    let p = |n: i32| { let a = n as f32 / 40.0 * std::f32::consts::TAU; at + vec2(a.cos() * 46.0, a.sin() * 13.0) * k };
    for n in 0..40 { draw_triangle(at, p(n), p(n + 1), Color { a: 0.07, ..color }); }
}

/// A small colored square: "?" is unknown, an arrow up is weak, a dash resists, a cross is immune.
fn mark(stage: &Stage, at: Vec2, t: DamageType, b: Belief) {
    let c = type_color(t);
    let (sign, sure) = match b { Belief::Unknown => ("?", 0.45), Belief::Probably(_) => ("~", 0.7), Belief::Known(_) => ("", 1.0) };
    draw_rectangle(at.x - 8.0, at.y - 8.0, 16.0, 16.0, Color::new(0.05, 0.04, 0.07, 0.85));
    draw_rectangle(at.x - 7.0, at.y - 7.0, 14.0, 14.0, Color::new(c.r * 0.5 * sure, c.g * 0.5 * sure, c.b * 0.5 * sure, 0.9));
    draw_rectangle(at.x - 7.0, at.y + 5.0, 14.0, 2.5, c);
    if !sign.is_empty() { stage.text(sign, at - vec2(0.0, 1.0), 12.0, PAPER); return; }
    let Belief::Known(r) = b else { return };
    match r {
        Reaction::Weak => draw_triangle(at + vec2(-5.0, 3.0), at + vec2(5.0, 3.0), at + vec2(0.0, -6.0), GOOD),
        Reaction::Normal => draw_circle(at.x, at.y - 1.0, 2.0, PAPER),
        Reaction::Resistant => draw_rectangle(at.x - 5.0, at.y - 2.5, 10.0, 3.0, AMBER),
        Reaction::Immune => { draw_line(at.x - 4.0, at.y - 5.0, at.x + 4.0, at.y + 3.0, 2.5, BAD); draw_line(at.x + 4.0, at.y - 5.0, at.x - 4.0, at.y + 3.0, 2.5, BAD); }
    }
}

fn damage_text(low: i32, high: i32) -> String {
    if high == 0 { "no effect".into() } else if low == high { format!("{low} damage") } else { format!("{low}-{high} damage") }
}

fn capital(s: &str) -> String { let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) }
