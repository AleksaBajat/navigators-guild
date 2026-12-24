//! Plays thousands of fights with simple bots, to see whether the numbers are fair.
//! cargo run --release --example simulate [number of fights]

use rules::{bot, content::*, dice::Rng, fight::*, knowledge::Knowledge};
use std::collections::BTreeSet;

fn main() {
    let fights: u32 = std::env::args().nth(1).map_or(3000, |n| n.parse().expect("number of fights"));
    let content = Content::fantasy();
    let party: Vec<&str> = content.heroes.iter().map(|h| h.id.as_str()).collect();
    println!("{fights} fights each\n{:<15} {:<18} {:>6} {:>7} {:>7}", "fight", "players", "wins %", "rounds", "downed");
    for encounter in &content.encounters {
        for style in ["random", "never experiments", "no teamwork", "curious", "knows them"] {
            let (mut wins, mut rounds, mut downed) = (0, 0, 0);
            for seed in 1..=fights {
                let mut knowledge = Knowledge::default();
                if style == "knows them" {
                    for m in &encounter.monsters { for t in DamageType::ALL { knowledge.learn(party[0], m, t, content.monster(m).reaction(t)); } }
                }
                let mut rng = Rng(seed + 1_000_000);
                let mut fight = Fight::start(&content, &party, &encounter.monsters, seed);
                let mut fell = BTreeSet::new();
                while fight.outcome == Outcome::Ongoing && fight.round <= 50 {
                    let mut choice = None;
                    if fight.is_hero_turn() {
                        let hero = fight.current().to_string();
                        let target = match style {
                            "no teamwork" => None,
                            "random" => { let living: Vec<_> = fight.enemies.iter().filter(|e| e.hp > 0).map(|e| e.id.clone()).collect(); Some(rng.pick(&living).clone()) }
                            _ => bot::bonus_target(&fight),
                        };
                        if let Some(target) = target { fight.use_bonus(&content, &hero, &target).expect("legal"); }
                        choice = Some(match style {
                            "random" => bot::random_choice(&content, &fight, &mut rng),
                            _ => bot::sensible_choice(&content, &fight, &knowledge, if style == "never experiments" { 0.6 } else { 1.15 }),
                        });
                    }
                    for e in fight.take_turn(&content, &mut knowledge, choice.as_ref()).expect("legal") { if let Event::Downed { hero } = e { fell.insert(hero); } }
                }
                wins += u32::from(fight.outcome == Outcome::Won);
                rounds += fight.round;
                downed += fell.len();
            }
            let per = |n: f64| n / f64::from(fights);
            println!("{:<15} {style:<18} {:>6.2} {:>7.3} {:>7.3}", encounter.name, per(100.0 * f64::from(wins)), per(f64::from(rounds)), per(downed as f64));
        }
    }
}
