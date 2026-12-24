//! Simple players, for the simulator and later for the empty seats in a party.

use crate::content::*;
use crate::dice::Rng;
use crate::fight::{Action, Choice, Fight};
use crate::knowledge::{Belief, Knowledge};

/// Picks anything legal: a player who pays no attention. It must be a hero's turn.
pub fn random_choice(content: &Content, fight: &Fight, rng: &mut Rng) -> Choice {
    let me = fight.hero(fight.current()).expect("a hero's turn");
    let living: Vec<_> = fight.enemies.iter().filter(|e| e.hp > 0).map(|e| e.id.clone()).collect();
    let enemy = rng.pick(&living).clone();
    let others: Vec<_> = fight.heroes.iter().filter(|h| h.id != me.id).map(|h| h.id.clone()).collect();
    let mut options: Vec<Option<&Ability>> = content.hero(&me.id).abilities.iter().map(|id| content.ability(id)).filter(|a| Fight::is_ready(me, a)).map(Some).collect();
    options.extend([None, None]); // Guard and Study
    let n = options.len();
    let index: Vec<usize> = (0..n).collect();
    let picked = *rng.pick(&index);
    let Some(ability) = options[picked] else {
        return if picked == n - 2 { Action::Guard { ally: Some(rng.pick(&others).clone()) } } else { Action::Study { target: enemy } }.into();
    };
    let targets = match &ability.kind {
        AbilityKind::Attack(Attack { area: true, .. }) | AbilityKind::Rally { .. } => vec![],
        AbilityKind::Attack(_) | AbilityKind::Blind { .. } => vec![enemy],
        AbilityKind::Heal { .. } => vec![rng.pick(&fight.heroes).id.clone()],
        AbilityKind::Protect { allies, .. } => others.into_iter().take(*allies).collect(),
    };
    Action::Ability { id: ability.id.clone(), targets, taunt: false }.into()
}

/// Plays sensibly using only what the party believes, never the hidden reactions.
/// `curiosity` is how much an unknown type is worth compared to a normal one. Below 1 it avoids experiments.
pub fn sensible_choice(content: &Content, fight: &Fight, knowledge: &Knowledge, curiosity: f64) -> Choice {
    let me = fight.hero(fight.current()).expect("a hero's turn");
    let party: Vec<&str> = fight.heroes.iter().map(|h| h.id.as_str()).collect();
    let abilities: Vec<&Ability> = content.hero(&me.id).abilities.iter().map(|id| content.ability(id)).filter(|a| Fight::is_ready(me, a)).collect();
    let act = |id: &str, targets: Vec<String>| Choice::from(Action::Ability { id: id.into(), targets, taunt: false });

    if let Some(heal) = abilities.iter().find(|a| matches!(a.kind, AbilityKind::Heal { .. })) {
        let weakest = fight.heroes.iter().min_by_key(|h| h.hp).expect("a party");
        if weakest.hp <= 6 { return act(&heal.id, vec![weakest.id.clone()]); }
    }
    // A hero who covers others does it when someone is in trouble, the weakest first.
    let mut others: Vec<_> = fight.heroes.iter().filter(|h| h.id != me.id && h.hp > 0).collect();
    others.sort_by_key(|h| h.hp);
    for a in &abilities {
        if let AbilityKind::Protect { allies, .. } = a.kind && me.hp > 8 && others.first().is_some_and(|o| o.hp <= 10) {
            return act(&a.id, others.iter().take(allies).map(|h| h.id.clone()).collect());
        }
    }

    let enemies: Vec<_> = fight.enemies.iter().filter(|e| e.hp > 0).collect();
    let mut best: (f64, &str, Vec<String>) = (-1.0, "", vec![]);
    for a in &abilities {
        let AbilityKind::Attack(attack) = &a.kind else { continue };
        let values: Vec<f64> = enemies.iter().map(|enemy| {
            let base = fight.damage_dice(content, me, attack, enemy).average();
            let expected = match knowledge.belief(&party, content, &enemy.monster, attack.damage_type) {
                Belief::Unknown => base * curiosity,
                Belief::Known(r) | Belief::Probably(r) => (base * match r { Reaction::Weak => 2.0, Reaction::Normal => 1.0, Reaction::Resistant => 0.5, Reaction::Immune => 0.0 }).floor(),
            };
            // Damage beyond the enemy's last HP is wasted, and wounded enemies are worth finishing.
            let focus = 1.0 + 0.4 * (1.0 - f64::from(enemy.hp) / f64::from(enemy.max_hp));
            expected.min(f64::from(enemy.hp)) * focus * fight.hit_chance(content, me, attack, enemy)
        }).collect();
        if attack.area {
            let sum = values.iter().fold(0.0, |x, y| x + y);
            if sum > best.0 { best = (sum, &a.id, vec![]); }
        } else {
            for (e, v) in enemies.iter().zip(values) { if v > best.0 { best = (v, &a.id, vec![e.id.clone()]); } }
        }
    }
    act(best.1, best.2)
}

/// Opens up the enemy the party is likely to hit next: the most wounded one that is not open yet.
pub fn bonus_target(fight: &Fight) -> Option<String> {
    let share = |e: &crate::fight::EnemyState| f64::from(e.hp) / f64::from(e.max_hp);
    fight.enemies.iter().filter(|e| e.hp > 0 && e.opened_by.is_none()).min_by(|a, b| share(a).total_cmp(&share(b))).map(|e| e.id.clone())
}
