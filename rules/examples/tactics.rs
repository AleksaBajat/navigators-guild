//! Does thinking pay off? cargo run --release -p rules --example tactics [fights]
use rules::{dice::Rng, tactics::*};
use std::collections::BTreeMap;

fn main() {
    let fights: u32 = std::env::args().nth(1).map_or(300, |n| n.parse().expect("number of fights"));
    println!("{:<9} {:>6} {:>7} {:>6} {:>9}", "player", "wins %", "rounds", "fell", "decisions");
    for style in ["random", "brute", "thinker"] {
        let (mut wins, mut rounds, mut fell, mut decisions, mut used) = (0, 0, 0, 0, BTreeMap::<String, u32>::new());
        for seed in 1..=fights {
            let mut rng = Rng(seed ^ 0xabcdef);
            let mut secrets = Secrets::new();
            let mut b = Battle::start(&["brunna", "tomas", "skib", "ilvane"], &["thug", "thug", "hexer", "slinger"], seed, &mut vec![]);
            while b.won.is_none() && b.round < 40 {
                if !b.waits() { b.foe_turn(); continue; }
                let c = match style { "random" => bot::random(&b, &mut rng), "brute" => bot::brute(&b), _ => bot::thinker(&b, &mut rng) };
                let what = match &c { Command::Skill { id, .. } => id.clone(), Command::React { hero } => format!("react {}", hero.as_deref().unwrap_or("no")), Command::Step { .. } => "step".into(), Command::Brace => "brace".into() };
                *used.entry(what).or_default() += 1;
                decisions += 1;
                b.command(&c, &mut secrets).expect("legal");
            }
            wins += u32::from(b.won == Some(true)); rounds += b.round; fell += 4 - b.heroes.len();
        }
        let per = |n: f64| n / f64::from(fights);
        println!("{style:<9} {:>6.0} {:>7.1} {:>6.1} {:>9.1}", per(100.0 * f64::from(wins)), per(f64::from(rounds)), per(fell as f64), per(f64::from(decisions)));
        let mut used: Vec<_> = used.into_iter().collect();
        used.sort_by_key(|u| std::cmp::Reverse(u.1));
        println!("          {}", used.iter().map(|(k, n)| format!("{k} {:.0}%", 100.0 * f64::from(*n) / f64::from(decisions))).collect::<Vec<_>>().join(", "));
    }
}
