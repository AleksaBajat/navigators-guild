use crate::arena::Arena;
use crate::protocol::*;
use rules::content::*;
use rules::fight::*;
use rules::knowledge::{Belief, Knowledge};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// One solo player: the party, what it has learned, and the fight it is in.
pub struct Session { content: Content, knowledge: Knowledge, save: Option<PathBuf>, fight: Option<Fight>, arena: Arena }

/// PARTY_SEED on the server's computer makes every fight the same. Otherwise each one is new.
pub fn new_seed() -> u32 {
    std::env::var("PARTY_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or_else(|| SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u32))
}

impl Session {
    pub fn new(save: Option<PathBuf>) -> Session {
        let knowledge = save.as_ref().and_then(|p| std::fs::read(p).ok()).and_then(|text| {
            serde_json::from_slice(&text).inspect_err(|e| eprintln!("The saved discoveries cannot be read, starting fresh: {e}")).ok()
        });
        Session { content: Content::fantasy(), knowledge: knowledge.unwrap_or_default(), save, fight: None, arena: Arena::default() }
    }

    pub fn welcome(&self) -> ServerMessage {
        let encounters = self.content.encounters.iter().map(|e| EncounterView { id: e.id.clone(), name: e.name.clone(), monsters: e.monsters.clone() }).collect();
        ServerMessage::Welcome { encounters }
    }

    pub fn handle(&mut self, message: ClientMessage) -> Vec<ServerMessage> {
        self.handle_with(message, new_seed()).unwrap_or_else(|reason| vec![ServerMessage::Refused { reason }])
    }

    /// Like `handle`, with a chosen seed for new fights.
    pub fn handle_with(&mut self, message: ClientMessage, seed: u32) -> Result<Vec<ServerMessage>, Refused> {
        match &message {
            ClientMessage::StartArena => return Ok(self.arena.start(seed)),
            ClientMessage::Arena(command) => return self.arena.command(command),
            _ => {}
        }
        let content = &self.content;
        if let ClientMessage::StartFight { encounter } = &message {
            let encounter = content.encounters.iter().find(|e| e.id == *encounter).ok_or("There is no such fight")?;
            let party: Vec<&str> = content.heroes.iter().map(|h| h.id.as_str()).collect();
            self.fight = Some(Fight::start(content, &party, &encounter.monsters, seed));
            let mut steps = vec![self.step(vec![])];
            self.enemies_act(&mut steps);
            return Ok(steps);
        }
        let fight = self.fight.as_mut().ok_or("Start a fight first")?;
        let hero = fight.current().to_string();
        let events = match message {
            ClientMessage::Bonus { target } => fight.use_bonus(content, &hero, &target)?,
            ClientMessage::Foresee { target, damage_type } => fight.foresee(content, &mut self.knowledge, &hero, &target, damage_type)?,
            ClientMessage::Act(choice) => fight.take_turn(content, &mut self.knowledge, Some(&choice))?,
            ClientMessage::StartFight { .. } | ClientMessage::StartArena | ClientMessage::Arena(_) => unreachable!("handled above"),
        };
        let mut steps = vec![self.step(events)];
        self.enemies_act(&mut steps);
        self.store();
        Ok(steps)
    }

    /// Plays every enemy turn until a hero has to choose.
    fn enemies_act(&mut self, steps: &mut Vec<ServerMessage>) {
        while let Some(fight) = self.fight.as_mut().filter(|f| f.outcome == Outcome::Ongoing && !f.is_hero_turn()) {
            let events = fight.take_turn(&self.content, &mut self.knowledge, None).expect("an enemy's turn");
            steps.push(self.step(events));
        }
    }

    fn store(&self) {
        let Some(path) = &self.save else { return };
        let write = || { if let Some(folder) = path.parent() { std::fs::create_dir_all(folder)?; } std::fs::write(path, serde_json::to_vec_pretty(&self.knowledge)?) };
        if let Err(e) = write() { eprintln!("Could not save discoveries: {e}"); }
    }

    fn step(&self, events: Vec<Event>) -> ServerMessage {
        ServerMessage::Step { events, view: Box::new(self.view(self.fight.as_ref().expect("a fight"))) }
    }

    fn view(&self, f: &Fight) -> View {
        let c = &self.content;
        let party: Vec<&str> = f.heroes.iter().map(|h| h.id.as_str()).collect();
        let belief = |e: &EnemyState, t| self.knowledge.belief(&party, c, &e.monster, t);
        let heroes = f.heroes.iter().map(|h| HeroView {
            id: h.id.clone(), name: c.hero(&h.id).name.clone(), hp: h.hp, max_hp: h.max_hp, hit_bonus: h.hit_bonus,
            guarding: h.guard.as_ref().map(|g| g.covers.clone()), slipping: h.slipping, held_by: h.held_by.clone(),
        }).collect();
        let enemies = f.enemies.iter().enumerate().map(|(i, e)| {
            let m = c.monster(&e.monster);
            let twins = f.enemies.iter().filter(|o| o.monster == e.monster).count();
            let letter = f.enemies[..i].iter().filter(|o| o.monster == e.monster).count() as u8;
            EnemyView {
                id: e.id.clone(), monster: m.id.clone(), clue: m.clue.clone(), hp: e.hp, max_hp: e.max_hp,
                name: if twins > 1 { format!("{} {}", m.name, (b'A' + letter) as char) } else { m.name.clone() },
                opened_by: e.opened_by.clone(), empowered: e.empowered, taunted_by: e.taunted_by.clone(), blinded: e.blinded.is_some(),
                beliefs: DamageType::ALL.map(|t| (t, belief(e, t))).to_vec(),
            }
        }).collect();
        let turn = f.hero(f.current()).filter(|_| f.outcome == Outcome::Ongoing).map(|me| {
            let hero = c.hero(&me.id);
            let weapon = c.weapon(&hero.weapon);
            let check = |name: &str, text: &str, stat| CheckView { name: name.into(), text: text.into(), bonus: hero.stat(stat) };
            TurnView {
                hero: me.id.clone(), weapon: format!("{}: {}", weapon.name, weapon.text),
                abilities: hero.abilities.iter().map(|id| ability_view(c, f, me, c.ability(id), &belief)).collect(),
                bonus: (!f.bonus_used).then(|| check(&hero.bonus_action.name, &hero.bonus_action.text, hero.bonus_action.stat)),
                study: check("Study", "Find out how one creature reacts to something", Stat::Wisdom),
                race: (!me.race_used).then(|| RaceView { id: hero.race_ability.id, name: hero.race_ability.name.clone(), text: hero.race_ability.text.clone() }),
            }
        });
        View { round: f.round, initiative: f.initiative.clone(), current: f.current().into(), heroes, enemies, turn, outcome: f.outcome }
    }
}

fn ability_view(c: &Content, f: &Fight, me: &HeroState, a: &Ability, belief: &dyn Fn(&EnemyState, DamageType) -> Belief) -> AbilityView {
    let hero = c.hero(&me.id);
    let mut view = AbilityView { id: a.id.clone(), name: a.name.clone(), text: String::new(), short: String::new(), ready: Fight::is_ready(me, a), target: Target::Nobody, damage_type: None, to_hit: None, taunts: false, previews: vec![] };
    match &a.kind {
        AbilityKind::Attack(attack) => {
            let (bonus, sure) = f.to_hit(c, me, attack);
            let weapon = c.weapon(&hero.weapon);
            view.target = if attack.area { Target::AllEnemies } else { Target::Enemy };
            view.damage_type = Some(attack.damage_type);
            view.to_hit = (!sure).then_some(bonus);
            view.taunts = attack.is_weapon() && matches!(weapon.effect, WeaponEffect::Taunt);
            view.text = if attack.area { "Hits every enemy".into() } else if attack.is_weapon() { weapon.text.clone() } else { "A spell with its own dice".into() };
            view.previews = f.enemies.iter().filter(|e| e.hp > 0).map(|e| {
                let (dice, belief) = (f.damage_dice(c, me, attack, e), belief(e, attack.damage_type));
                let seen = if let Belief::Known(r) = belief { r } else { Reaction::Normal };
                Preview { enemy: e.id.clone(), dice: dice.to_string(), low: seen.apply(dice.lowest()), high: seen.apply(dice.highest()), belief }
            }).collect();
        }
        AbilityKind::Protect { allies, damage_taken } => {
            view.target = Target::Allies(*allies);
            view.short = "cover everyone".into();
            view.text = format!("Take hits for up to {allies} allies at {}% damage, until your next turn. Then rests a turn", damage_taken * 100.0);
        }
        AbilityKind::Blind { amount } => { view.target = Target::Enemy; view.short = format!("-{amount} to hit"); view.text = format!("The enemy gets -{amount} to hit until your next turn"); }
        AbilityKind::Heal { dice, stat } => {
            let dice = dice.add(hero.stat(*stat));
            view.target = Target::AnyHero;
            view.short = format!("heal {}-{}", dice.lowest(), dice.highest());
            view.text = format!("Heal {dice} HP. Gets a downed ally back up");
        }
        AbilityKind::Rally { stat } => { view.short = format!("allies +{}", hero.stat(*stat)); view.text = format!("Allies get +{} to hit on their next attack", hero.stat(*stat)); }
    }
    view
}
