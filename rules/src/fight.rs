use crate::content::*;
use crate::dice::{chance, succeeds, Dice, Rng};
use crate::knowledge::Knowledge;
use serde::{Deserialize, Serialize};

pub const STUDY_DIFFICULTY: i32 = 12;
pub const DISCOVERY_REWARD: i32 = 1;
pub const GUARD_DAMAGE_TAKEN: f64 = 0.5;
pub const DEFAULT_OPENING_DIFFICULTY: i32 = 12;

#[derive(Clone, PartialEq, Debug)]
pub struct Guard { pub damage_taken: f64, pub covers: Vec<String> }

#[derive(Clone, PartialEq, Debug)]
pub struct HeroState {
    pub id: String, pub hp: i32, pub max_hp: i32,
    pub race_used: bool,
    /// Added to the hit roll of this hero's next attack, then gone.
    pub hit_bonus: i32,
    pub hurt_since_last_turn: bool,
    pub guarded_last_turn: bool,
    /// The enemy that last damaged this hero.
    pub last_hit_by: Option<String>,
    pub last_ability: Option<String>,
    /// Guard or Shield Wall. Lasts until this hero's next turn.
    pub guard: Option<Guard>,
    /// Slip Away is ready: the next attack that would hit misses instead.
    pub slipping: bool,
    /// Hold the Line: this hero takes the next attack aimed here.
    pub held_by: Option<String>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct EnemyState {
    /// Unique in this fight.
    pub id: String,
    pub monster: String, pub hp: i32, pub max_hp: i32,
    /// The certain target of its next single-target move.
    pub taunted_by: Option<String>,
    /// Added to the damage of its next attack.
    pub empowered: i32,
    /// Who caused it, and the penalty to its hit rolls. Ends on that hero's next turn.
    pub blinded: Option<(String, i32)>,
    /// The next single-target hit by someone else rolls double dice. Ends on this hero's next turn.
    pub opened_by: Option<String>,
    /// Damage types that hit it since its last turn.
    pub hit_by: Vec<DamageType>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Initiative { pub id: String, pub roll: i32, pub bonus: i32 }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Outcome { Ongoing, Won, Lost }

/// The whole truth about a fight. Only the server has this.
#[derive(Clone, PartialEq, Debug)]
pub struct Fight {
    pub round: u32, pub rng: u32,
    pub heroes: Vec<HeroState>, pub enemies: Vec<EnemyState>,
    /// Fastest first. Rolled once, at the start.
    pub initiative: Vec<Initiative>,
    /// Whose turn it is: a position in initiative.
    pub turn: usize,
    pub bonus_used: bool,
    pub outcome: Outcome,
}

/// A hero's choice for this turn.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Choice {
    pub action: Action,
    /// Also use the once-per-episode race ability.
    pub race: Option<UseRace>,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct UseRace { /** Who Hold the Line protects. */ pub ally: Option<String> }
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Action {
    Ability { id: String, targets: Vec<String>, /** Loud Sword: make the enemy target you next. */ taunt: bool },
    Guard { ally: Option<String> },
    Study { target: String },
}
impl From<Action> for Choice { fn from(action: Action) -> Choice { Choice { action, race: None } } }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum EnemyHit { Hit, Miss, Dodged }

/// What happened, in order. Never put a hidden number (such as a monster's defense) in here: players see these.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Event {
    /// No roll means it could not miss.
    Attack { hero: String, ability: String, enemy: String, roll: Option<i32>, bonus: i32, hit: bool, critical: bool, rerolled: bool },
    Bonus { hero: String, enemy: String, roll: i32, bonus: i32, success: bool, backfired: bool },
    EnemyDamaged { enemy: String, /** The friend who made the opening. */ opening: Option<String>, dice: String, rolled: i32, amount: i32, damage_type: DamageType, reaction: Reaction },
    EnemyDefeated { enemy: String },
    Discovered { hero: String, monster: String, damage_type: DamageType, reaction: Reaction, reward: i32 },
    Study { hero: String, enemy: String, roll: i32, bonus: i32, success: bool },
    Guard { hero: String, protects: Vec<String> },
    Support { hero: String, ability: String, targets: Vec<String> },
    Healed { hero: String, amount: i32, stood_up: bool },
    Race { hero: String, ability: RaceAbilityId, ally: Option<String> },
    Foreseen { hero: String, monster: String, damage_type: DamageType, reaction: Reaction },
    Taunt { hero: String, enemy: String },
    Empowered { enemy: String, by: String, amount: i32 },
    EnemyMove { enemy: String, move_name: String },
    EnemyAttack { enemy: String, hero: String, instead_of: Option<String>, result: EnemyHit, roll: i32, critical: bool, damage: i32 },
    Downed { hero: String },
    Regenerated { enemy: String, amount: i32 },
    RegenerationStopped { enemy: String, damage_type: DamageType },
    Ended { won: bool },
}

pub type Refused = String;

/// An attack roll that Second Try may repeat once.
struct Roll { value: i32, rerolled: bool, success: bool }

impl Fight {
    pub fn start(content: &Content, heroes: &[&str], monsters: &[String], seed: u32) -> Fight {
        let mut rng = Rng(seed);
        let heroes: Vec<HeroState> = heroes.iter().map(|id| {
            let hp = content.hero(id).max_hp();
            HeroState {
                id: id.to_string(), hp, max_hp: hp, race_used: false, hit_bonus: 0, hurt_since_last_turn: false, guarded_last_turn: false,
                last_hit_by: None, last_ability: None, guard: None, slipping: false, held_by: None,
            }
        }).collect();
        let enemies: Vec<EnemyState> = monsters.iter().enumerate().map(|(i, id)| {
            let hp = content.monster(id).hp;
            EnemyState { id: format!("{id}#{}", i + 1), monster: id.clone(), hp, max_hp: hp, taunted_by: None, empowered: 0, blinded: None, opened_by: None, hit_by: vec![] }
        }).collect();
        let mut initiative = vec![];
        for h in &heroes { initiative.push(Initiative { id: h.id.clone(), roll: rng.d20(), bonus: content.hero(&h.id).stat(Stat::Dexterity) }); }
        for e in &enemies { initiative.push(Initiative { id: e.id.clone(), roll: rng.d20(), bonus: content.monster(&e.monster).initiative }); }
        // On a tie the higher bonus goes first, and heroes go before enemies.
        initiative.sort_by_key(|i| (-(i.roll + i.bonus), -i.bonus));
        Fight { round: 1, rng: rng.0, heroes, enemies, initiative, turn: 0, bonus_used: false, outcome: Outcome::Ongoing }
    }

    /// Whose turn it is.
    pub fn current(&self) -> &str { &self.initiative[self.turn].id }
    pub fn is_hero_turn(&self) -> bool { self.heroes.iter().any(|h| h.id == self.current()) }
    pub fn hero(&self, id: &str) -> Option<&HeroState> { self.heroes.iter().find(|h| h.id == id) }
    pub fn enemy(&self, id: &str) -> Option<&EnemyState> { self.enemies.iter().find(|e| e.id == id) }

    fn hero_at(&self, id: &str) -> usize { self.heroes.iter().position(|h| h.id == id).expect("hero in this fight") }
    fn enemy_at(&self, id: &str) -> usize { self.enemies.iter().position(|e| e.id == id).expect("enemy in this fight") }
    fn standing(&self) -> Vec<usize> { (0..self.heroes.len()).filter(|&i| self.heroes[i].hp > 0).collect() }
    fn alive(&self) -> Vec<usize> { (0..self.enemies.len()).filter(|&i| self.enemies[i].hp > 0).collect() }

    /// The d20 bonus, and whether the attack cannot miss.
    pub fn to_hit(&self, content: &Content, hero: &HeroState, attack: &Attack) -> (i32, bool) {
        let h = content.hero(&hero.id);
        let sure = attack.is_weapon() && hero.guarded_last_turn && matches!(content.weapon(&h.weapon).effect, WeaponEffect::Patient);
        (h.stat(attack.stat) + hero.hit_bonus, sure)
    }

    /// The real chance to hit. For bots and balancing only: it gives away the monster's defense.
    pub fn hit_chance(&self, content: &Content, hero: &HeroState, attack: &Attack, enemy: &EnemyState) -> f64 {
        let (bonus, sure) = self.to_hit(content, hero, attack);
        if sure { 1.0 } else { chance(bonus, content.monster(&enemy.monster).defense) }
    }

    /// Damage dice before the creature's reaction, with every bonus included.
    pub fn damage_dice(&self, content: &Content, hero: &HeroState, attack: &Attack, enemy: &EnemyState) -> Dice {
        let times = if uses_opening(attack, hero, enemy) { 2 } else { 1 };
        if let Some(spell) = attack.dice { return spell.times(times); }
        let h = content.hero(&hero.id);
        let weapon = content.weapon(&h.weapon);
        let extra = match weapon.effect {
            WeaponEffect::Grudge { amount } if hero.last_hit_by.as_ref() == Some(&enemy.id) => amount,
            WeaponEffect::Unhurt { amount } if !hero.hurt_since_last_turn => amount,
            _ => 0,
        };
        weapon.dice.times(times).add(weapon.level - 1 + h.stat(attack.stat) + attack.modifier + extra)
    }

    /// False while an ability rests after being used last turn.
    pub fn is_ready(hero: &HeroState, ability: &Ability) -> bool { !(ability.rest && hero.last_ability.as_ref() == Some(&ability.id)) }

    fn on_turn(&self, hero: &str) -> Result<(), Refused> {
        if self.outcome != Outcome::Ongoing { return Err("The fight is over".into()); }
        if self.current() != hero || self.hero(hero).is_none() { return Err(format!("It is not the turn of {hero}")); }
        Ok(())
    }
    fn living_enemy(&self, id: &str) -> Result<usize, Refused> {
        self.enemies.iter().position(|e| e.id == id && e.hp > 0).ok_or_else(|| "Pick a living enemy".into())
    }

    /// Never trust what a client sends: every choice goes through here first.
    pub fn check(&self, content: &Content, hero_id: &str, choice: &Choice) -> Result<(), Refused> {
        self.on_turn(hero_id)?;
        let (hero, me) = (content.hero(hero_id), self.hero(hero_id).expect("checked"));
        let ally = |id: &String| if self.hero(id).is_none() || id == hero_id { Err("Pick an ally, not yourself".to_string()) } else { Ok(()) };
        if let Some(race) = &choice.race {
            if me.race_used { return Err(format!("{} already used {}", hero.name, hero.race_ability.name)); }
            match hero.race_ability.id {
                RaceAbilityId::Foresight => return Err("Foresight is used before choosing".into()),
                RaceAbilityId::HoldTheLine => ally(race.ally.as_ref().ok_or("Hold the Line needs an ally")?)?,
                _ => {}
            }
        }
        let (id, targets) = match &choice.action {
            Action::Guard { ally: None } => return Ok(()),
            Action::Guard { ally: Some(id) } => return ally(id),
            Action::Study { target } => return self.living_enemy(target).map(drop),
            Action::Ability { id, targets, .. } => (id, targets),
        };
        if !hero.abilities.contains(id) { return Err(format!("{} does not have {id}", hero.name)); }
        let ability = content.ability(id);
        if !Fight::is_ready(me, ability) { return Err(format!("{} needs a turn of rest", ability.name)); }
        let count = |wanted: std::ops::RangeInclusive<usize>| {
            let different = targets.iter().enumerate().all(|(i, t)| !targets[..i].contains(t));
            if wanted.contains(&targets.len()) && different { Ok(()) } else { Err(format!("{} has the wrong targets", ability.name)) }
        };
        match &ability.kind {
            AbilityKind::Attack(Attack { area: true, .. }) | AbilityKind::Rally { .. } => count(0..=0),
            AbilityKind::Attack(_) | AbilityKind::Blind { .. } => { count(1..=1)?; self.living_enemy(&targets[0]).map(drop) }
            AbilityKind::Heal { .. } => { count(1..=1)?; self.hero(&targets[0]).map(drop).ok_or("Pick a hero".into()) }
            AbilityKind::Protect { allies, .. } => { count(0..=*allies)?; targets.iter().try_for_each(ally) }
        }
    }

    /// The Elf's race ability. Free, used before choosing, and only the Elf learns the answer.
    pub fn foresee(&mut self, content: &Content, knowledge: &mut Knowledge, hero_id: &str, enemy: &str, damage_type: DamageType) -> Result<Vec<Event>, Refused> {
        self.on_turn(hero_id)?;
        if content.hero(hero_id).race_ability.id != RaceAbilityId::Foresight { return Err("Only Foresight can do that".into()); }
        let (h, e) = (self.hero_at(hero_id), self.living_enemy(enemy)?);
        if self.heroes[h].race_used { return Err("Foresight is already used".into()); }
        let monster = content.monster(&self.enemies[e].monster);
        let reaction = monster.reaction(damage_type);
        self.heroes[h].race_used = true;
        knowledge.learn(hero_id, &monster.id, damage_type, reaction);
        Ok(vec![Event::Foreseen { hero: hero_id.into(), monster: monster.id.clone(), damage_type, reaction }])
    }

    /// The bonus action: once per turn, before the action. Success opens an enemy up for a friend.
    /// A natural 1 backfires: the enemy goes after this hero instead.
    pub fn use_bonus(&mut self, content: &Content, hero_id: &str, enemy: &str) -> Result<Vec<Event>, Refused> {
        self.on_turn(hero_id)?;
        if self.bonus_used { return Err("The bonus action is already used this turn".into()); }
        let e = self.living_enemy(enemy)?;
        let hero = content.hero(hero_id);
        let stat = hero.bonus_action.stat;
        let needed = content.monster(&self.enemies[e].monster).openings.get(&stat).copied().unwrap_or(DEFAULT_OPENING_DIFFICULTY);
        let mut rng = Rng(self.rng);
        let (roll, bonus) = (rng.d20(), hero.stat(stat));
        self.rng = rng.0;
        let (success, backfired) = (succeeds(roll, bonus, needed), roll == 1);
        if success { self.enemies[e].opened_by = Some(hero_id.into()); }
        if backfired { self.enemies[e].taunted_by = Some(hero_id.into()); }
        self.bonus_used = true;
        Ok(vec![Event::Bonus { hero: hero_id.into(), enemy: enemy.into(), roll, bonus, success, backfired }])
    }

    /// Plays the current turn and moves on to the next one. On a refusal nothing changes.
    /// A hero's turn needs a choice, an enemy's turn must not have one.
    pub fn take_turn(&mut self, content: &Content, knowledge: &mut Knowledge, choice: Option<&Choice>) -> Result<Vec<Event>, Refused> {
        if self.outcome != Outcome::Ongoing { return Err("The fight is over".into()); }
        let id = self.current().to_string();
        let mut turn = Turn { content, knowledge, events: vec![], rng: Rng(self.rng) };
        match (self.is_hero_turn(), choice) {
            (true, Some(choice)) => { self.check(content, &id, choice)?; self.hero_turn(&mut turn, self.hero_at(&id), choice); }
            (false, None) => self.enemy_turn(&mut turn, self.enemy_at(&id)),
            (true, None) => return Err(format!("{id} has not chosen yet")),
            (false, Some(_)) => return Err("Enemies choose for themselves".into()),
        }
        if self.alive().is_empty() { self.outcome = Outcome::Won; } else if self.standing().is_empty() { self.outcome = Outcome::Lost; }
        match self.outcome {
            Outcome::Ongoing => self.next_turn(),
            outcome => {
                let won = outcome == Outcome::Won;
                if won { for h in &mut self.heroes { h.hp = h.hp.max(1); } }
                turn.events.push(Event::Ended { won });
            }
        }
        self.rng = turn.rng.0;
        Ok(turn.events)
    }

    fn next_turn(&mut self) {
        self.bonus_used = false;
        loop {
            self.turn += 1;
            if self.turn == self.initiative.len() { self.turn = 0; self.round += 1; }
            let id = self.current().to_string();
            if let Some(h) = self.heroes.iter_mut().find(|h| h.id == id) {
                // Things that last "until your next turn" end now, even if the hero is down and cannot act.
                h.guard = None;
                for e in &mut self.enemies {
                    if e.blinded.as_ref().is_some_and(|b| b.0 == id) { e.blinded = None; }
                    if e.opened_by.as_ref() == Some(&id) { e.opened_by = None; }
                }
            }
            if self.hero(&id).map(|h| h.hp).or(self.enemy(&id).map(|e| e.hp)) > Some(0) { return; }
        }
    }

    /// The whole party learns, awake or not. Only news to everyone earns the finder a reward.
    fn discover(&mut self, turn: &mut Turn, finder: usize, monster: &Monster, damage_type: DamageType) {
        let news = !self.heroes.iter().any(|h| turn.knowledge.get(&h.id, &monster.id, damage_type).is_some());
        let reaction = monster.reaction(damage_type);
        for h in &self.heroes { turn.knowledge.learn(&h.id, &monster.id, damage_type, reaction); }
        if !news { return; }
        let reward = if reaction == Reaction::Normal { 0 } else { DISCOVERY_REWARD };
        let h = &mut self.heroes[finder];
        h.hit_bonus = h.hit_bonus.max(reward);
        turn.events.push(Event::Discovered { hero: h.id.clone(), monster: monster.id.clone(), damage_type, reaction, reward });
    }

    fn hero_turn(&mut self, turn: &mut Turn, h: usize, choice: &Choice) {
        let content = turn.content;
        let id = self.heroes[h].id.clone();
        let hero = content.hero(&id);
        let mut second_try = false;
        if let Some(race) = &choice.race {
            self.heroes[h].race_used = true;
            turn.events.push(Event::Race { hero: id.clone(), ability: hero.race_ability.id, ally: race.ally.clone() });
            match hero.race_ability.id {
                RaceAbilityId::SlipAway => self.heroes[h].slipping = true,
                RaceAbilityId::SecondTry => second_try = true,
                RaceAbilityId::HoldTheLine => { let ally = self.hero_at(race.ally.as_ref().expect("checked")); self.heroes[ally].held_by = Some(id.clone()); }
                RaceAbilityId::Foresight => unreachable!("checked"),
            }
        }
        match &choice.action {
            Action::Guard { ally } => {
                let covers: Vec<String> = ally.iter().cloned().collect();
                self.heroes[h].guard = Some(Guard { damage_taken: GUARD_DAMAGE_TAKEN, covers: covers.clone() });
                turn.events.push(Event::Guard { hero: id.clone(), protects: covers });
            }
            Action::Study { target } => {
                let monster = content.monster(&self.enemies[self.enemy_at(target)].monster);
                let bonus = hero.stat(Stat::Wisdom);
                let r = turn.roll(bonus, STUDY_DIFFICULTY, &mut second_try);
                turn.events.push(Event::Study { hero: id.clone(), enemy: target.clone(), roll: r.value, bonus, success: r.success });
                let unknown: Vec<_> = DamageType::ALL.into_iter().filter(|t| !self.heroes.iter().any(|p| turn.knowledge.get(&p.id, &monster.id, *t).is_some())).collect();
                let useful: Vec<_> = unknown.iter().copied().filter(|t| monster.reaction(*t) != Reaction::Normal).collect();
                if r.success && !unknown.is_empty() {
                    let found = *turn.rng.pick(if useful.is_empty() { &unknown } else { &useful });
                    self.discover(turn, h, monster, found);
                }
            }
            Action::Ability { id: ability_id, targets, taunt } => {
                let ability = content.ability(ability_id);
                if !matches!(ability.kind, AbilityKind::Attack(_)) {
                    turn.events.push(Event::Support { hero: id.clone(), ability: ability.id.clone(), targets: targets.clone() });
                }
                match &ability.kind {
                    AbilityKind::Attack(attack) => self.attack(turn, h, &ability.id, attack, targets, *taunt, &mut second_try),
                    AbilityKind::Protect { damage_taken, .. } => self.heroes[h].guard = Some(Guard { damage_taken: *damage_taken, covers: targets.clone() }),
                    AbilityKind::Blind { amount } => { let e = self.enemy_at(&targets[0]); self.enemies[e].blinded = Some((id.clone(), *amount)); }
                    AbilityKind::Rally { stat } => for (i, o) in self.heroes.iter_mut().enumerate() { if i != h { o.hit_bonus = o.hit_bonus.max(hero.stat(*stat)); } },
                    AbilityKind::Heal { dice, stat } => {
                        let rolled = dice.add(hero.stat(*stat)).roll(&mut turn.rng);
                        let t = self.hero_at(&targets[0]);
                        let target = &mut self.heroes[t];
                        let (amount, stood_up) = (rolled.min(target.max_hp - target.hp), target.hp == 0);
                        target.hp += amount;
                        turn.events.push(Event::Healed { hero: target.id.clone(), amount, stood_up });
                    }
                }
            }
        }
        let me = &mut self.heroes[h];
        me.hurt_since_last_turn = false;
        me.guarded_last_turn = me.guard.is_some();
        me.last_ability = match &choice.action { Action::Ability { id, .. } => Some(id.clone()), _ => None };
    }

    #[allow(clippy::too_many_arguments)]
    fn attack(&mut self, turn: &mut Turn, h: usize, ability: &str, attack: &Attack, targets: &[String], taunt: bool, second_try: &mut bool) {
        let content = turn.content;
        let hero = self.heroes[h].id.clone();
        let taunt = taunt && attack.is_weapon() && matches!(content.weapon(&content.hero(&hero).weapon).effect, WeaponEffect::Taunt);
        let (bonus, sure) = self.to_hit(content, &self.heroes[h], attack);
        self.heroes[h].hit_bonus = 0; // used up now, so a discovery below counts for the next attack
        for e in self.alive() {
            let enemy = self.enemies[e].id.clone();
            if !attack.area && enemy != targets[0] { continue; }
            let monster = content.monster(&self.enemies[e].monster);
            let r = if sure { Roll { value: 0, rerolled: false, success: true } } else { turn.roll(bonus, monster.defense, second_try) };
            let critical = r.value == 20;
            turn.events.push(Event::Attack { hero: hero.clone(), ability: ability.into(), enemy: enemy.clone(), roll: (!sure).then_some(r.value), bonus, hit: r.success, critical, rerolled: r.rerolled });
            if r.success {
                let mut dice = self.damage_dice(content, &self.heroes[h], attack, &self.enemies[e]);
                let opening = if uses_opening(attack, &self.heroes[h], &self.enemies[e]) { self.enemies[e].opened_by.take() } else { None };
                // A critical hit adds the normal dice once more, also on top of an opening.
                if critical { dice.count += if opening.is_some() { dice.count / 2 } else { dice.count }; }
                let rolled = dice.roll(&mut turn.rng);
                let reaction = monster.reaction(attack.damage_type);
                let amount = reaction.apply(rolled);
                let state = &mut self.enemies[e];
                state.hp = (state.hp - amount).max(0);
                state.hit_by.push(attack.damage_type);
                turn.events.push(Event::EnemyDamaged { enemy: enemy.clone(), opening, dice: dice.to_string(), rolled, amount, damage_type: attack.damage_type, reaction });
                if taunt && state.hp > 0 {
                    state.taunted_by = Some(hero.clone());
                    turn.events.push(Event::Taunt { hero: hero.clone(), enemy: enemy.clone() });
                }
            }
            self.discover(turn, h, monster, attack.damage_type); // a miss teaches too
            if self.enemies[e].hp == 0 { turn.events.push(Event::EnemyDefeated { enemy }); }
        }
    }

    fn enemy_turn(&mut self, turn: &mut Turn, e: usize) {
        let content = turn.content;
        let id = self.enemies[e].id.clone();
        let monster = content.monster(&self.enemies[e].monster);

        let me = &mut self.enemies[e];
        for Trait::Regenerate { amount, stopped_by } in &monster.traits {
            if me.hp == me.max_hp { continue; }
            if me.hit_by.contains(stopped_by) {
                turn.events.push(Event::RegenerationStopped { enemy: id.clone(), damage_type: *stopped_by });
            } else {
                let amount = (*amount).min(me.max_hp - me.hp);
                me.hp += amount;
                turn.events.push(Event::Regenerated { enemy: id.clone(), amount });
            }
        }
        me.hit_by.clear();
        let wanted = me.taunted_by.take();

        // Decided only now, so nothing about it can leak to a player beforehand.
        let action = pick_move(monster, &mut turn.rng, self.alive().len() > 1);
        turn.events.push(Event::EnemyMove { enemy: id.clone(), move_name: action.name.clone() });
        let (dice, everyone) = match action.kind {
            MoveKind::One { dice } => (dice, false),
            MoveKind::All { dice } => (dice, true),
            MoveKind::Allies { empower } => {
                for o in self.alive() {
                    if o == e { continue; }
                    self.enemies[o].empowered = self.enemies[o].empowered.max(empower);
                    turn.events.push(Event::Empowered { enemy: self.enemies[o].id.clone(), by: id.clone(), amount: empower });
                }
                return;
            }
        };
        let dice = dice.add(std::mem::take(&mut self.enemies[e].empowered));
        let mut targets = self.standing();
        if !everyone {
            let certain = targets.iter().copied().find(|&t| Some(&self.heroes[t].id) == wanted.as_ref());
            targets = vec![certain.unwrap_or_else(|| *turn.rng.pick(&targets))];
        }
        for aimed in targets {
            // Hold the Line comes first, then anyone guarding this hero.
            let standing = self.standing();
            let holder = standing.iter().copied().find(|&t| Some(&self.heroes[t].id) == self.heroes[aimed].held_by.as_ref());
            if holder.is_some() { self.heroes[aimed].held_by = None; }
            let protector = holder.or_else(|| standing.iter().copied().find(|&t| self.heroes[t].guard.as_ref().is_some_and(|g| g.covers.contains(&self.heroes[aimed].id))));
            let instead_of = protector.map(|_| self.heroes[aimed].id.clone());
            let penalty = self.enemies[e].blinded.as_ref().map_or(0, |b| b.1);
            let target = &mut self.heroes[protector.unwrap_or(aimed)];
            if target.hp <= 0 { continue; }
            let hero = target.id.clone();
            let roll = turn.rng.d20();
            let hit = succeeds(roll, monster.to_hit - penalty, content.hero(&hero).defense());
            if hit && target.slipping {
                target.slipping = false;
                turn.events.push(Event::EnemyAttack { enemy: id.clone(), hero, instead_of, result: EnemyHit::Dodged, roll, critical: false, damage: 0 });
                continue;
            }
            let critical = roll == 20;
            let rolled = if hit { dice.times(if critical { 2 } else { 1 }).roll(&mut turn.rng) } else { 0 };
            let share = target.guard.as_ref().map_or(1.0, |g| g.damage_taken);
            let damage = target.hp.min((f64::from(rolled) * share) as i32);
            turn.events.push(Event::EnemyAttack { enemy: id.clone(), hero: hero.clone(), instead_of, result: if hit { EnemyHit::Hit } else { EnemyHit::Miss }, roll, critical, damage });
            if damage == 0 { continue; }
            target.hp -= damage;
            target.last_hit_by = Some(id.clone());
            target.hurt_since_last_turn = true;
            if target.hp == 0 { target.guard = None; turn.events.push(Event::Downed { hero }); }
        }
    }
}

/// What a turn works on, next to the fight itself.
struct Turn<'a> { content: &'a Content, knowledge: &'a mut Knowledge, events: Vec<Event>, rng: Rng }

impl Turn<'_> {
    fn roll(&mut self, bonus: i32, needed: i32, second_try: &mut bool) -> Roll {
        let first = self.rng.d20();
        if succeeds(first, bonus, needed) || !std::mem::take(second_try) { return Roll { value: first, rerolled: false, success: succeeds(first, bonus, needed) }; }
        let value = self.rng.d20();
        Roll { value, rerolled: true, success: succeeds(value, bonus, needed) }
    }
}

/// A friend's opening doubles the dice of a single-target attack. You cannot use your own.
pub fn uses_opening(attack: &Attack, hero: &HeroState, enemy: &EnemyState) -> bool {
    !attack.area && enemy.opened_by.as_ref().is_some_and(|by| *by != hero.id)
}

fn pick_move<'a>(monster: &'a Monster, rng: &mut Rng, has_allies: bool) -> &'a Move {
    let moves: Vec<&Move> = monster.moves.iter().filter(|m| has_allies || !matches!(m.kind, MoveKind::Allies { .. })).collect();
    let mut left = rng.unit() * moves.iter().map(|m| m.weight).sum::<f64>();
    for m in &moves { left -= m.weight; if left < 0.0 { return m; } }
    moves[moves.len() - 1]
}
