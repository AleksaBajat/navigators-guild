//! The new combat in words. Uses the same server messages as the window, so both show the same facts and offer the same moves.

use rules::tactics::{Command, Event, Kind, Quality, Secret};
use server::arena::*;
use std::fmt::Write;

/// One legal move: what to type for it, and what it does.
pub struct Choice { pub typed: String, /** The same with the target's name instead of its id. */ named: String, pub text: String, pub command: Command }

fn name<'a>(v: &'a ArenaView, id: &'a str) -> &'a str { v.heroes.iter().chain(&v.foes).find(|u| u.id == id).map_or(id, |u| &u.name) }

/// Everything the player can do now. The window offers exactly this.
pub fn choices(v: &ArenaView) -> Vec<Choice> {
    let simple = |typed: &str, text: String, command| Choice { typed: typed.into(), named: typed.into(), text, command };
    if let Some(p) = &v.pending {
        let mut list: Vec<Choice> = p.options.iter().map(|(hero, r)| {
            let left = v.heroes.iter().find(|h| h.id == *hero).map_or(0, |h| h.charges);
            let cost = if *r == rules::tactics::Reaction::Counterspell { format!(". Costs 1 of {left} spells") } else { String::new() };
            simple(&format!("react {hero}"), format!("{}: {}{cost}", r.name(), r.text()), Command::React { hero: Some(hero.clone()) })
        }).collect();
        list.push(simple("wait", "Let it happen".into(), Command::React { hero: None }));
        return list;
    }
    let Some(t) = &v.turn else { return vec![] };
    let mut list = vec![];
    for s in &t.skills {
        for f in &s.forecasts {
            let why: Vec<String> = f.why.iter().map(|(w, n)| format!("{} {w}", if *n { "+" } else { "-" })).collect();
            let mut text = spot_word(f.spot).to_string();
            if f.damage > 0 { write!(text, " {}", f.damage).unwrap(); }
            if !why.is_empty() { write!(text, " ({})", why.join(", ")).unwrap(); }
            if let Some(stop) = f.stops && let Some(c) = v.foes.iter().find(|u| u.id == f.target).and_then(|u| u.charging.as_ref()) { write!(text, ", {} {c}", stop_word(stop)).unwrap(); }
            if s.skill.is_spell() { text += " [1 spell]"; }
            if s.skill.kind == Kind::Help { text = "friend".into(); }
            list.push(Choice { typed: format!("{} {}", s.skill.id, f.target), named: format!("{} {}", s.skill.id, name(v, &f.target)).to_lowercase(), text: format!("{text}. {}", s.skill.text), command: Command::Skill { id: s.skill.id.clone(), target: f.target.clone() } });
        }
    }
    list.push(simple("shield", "Raise Shield until your next turn".into(), Command::Brace));
    if t.step_back { list.push(simple("back", "Swap with the friend behind. Free, once per turn".into(), Command::Step { forward: false })); }
    if t.step_forward { list.push(simple("forward", "Swap with the friend in front. Free, once per turn".into(), Command::Step { forward: true })); }
    list
}

/// Finds the move someone typed: its number, "hammer thug#1" or "hammer thug a".
pub fn parse(v: &ArenaView, typed: &str) -> Result<Command, String> {
    let typed = typed.trim().to_lowercase();
    let list = choices(v);
    if let Ok(n) = typed.parse::<usize>() { return list.get(n.wrapping_sub(1)).map(|c| c.command.clone()).ok_or(format!("There is no move {n}")); }
    list.iter().find(|c| c.typed == typed || c.named == typed).map(|c| c.command.clone()).ok_or(format!("\"{typed}\" is not possible now"))
}

/// Finds a fighter by id or name. True for a hero.
pub fn find_unit<'a>(v: &'a ArenaView, typed: &str) -> Option<(&'a UnitView, bool)> {
    let typed = typed.trim().to_lowercase();
    v.heroes.iter().map(|u| (u, true)).chain(v.foes.iter().map(|u| (u, false))).find(|(u, _)| u.id == typed || u.name.to_lowercase() == typed)
}

/// The tooltip of a fighter or a skill, in words.
pub fn look(v: &ArenaView, typed: &str) -> Result<String, String> {
    let (title, facts) = if let Some((u, hero)) = find_unit(v, typed) { (format!("{}: {} of {} health", u.name, u.hp, u.max_hp), about_unit(u, hero)) }
        else if let Some((t, s)) = v.turn.as_ref().and_then(|t| Some((t, t.skills.iter().find(|s| s.skill.id == typed.trim())?))) {
            let at = v.heroes.iter().position(|h| h.id == t.hero).unwrap_or(0);
            (s.skill.name.clone(), about_skill(s, at + 1, v.heroes[at].charges))
        } else { return Err(format!("There is no \"{}\" here", typed.trim())) };
    Ok(facts.iter().fold(title, |out, f| format!("{out}\n  {}{}{}", f.title, if f.text.is_empty() { "" } else { ": " }, f.text)))
}

/// "sand hexer#3; shield" as separate moves.
pub fn moves(text: &str) -> Vec<String> { text.split(';').map(str::trim).filter(|m| !m.is_empty()).map(String::from).collect() }

/// What happened, one line. No catch-all on purpose: a new kind of event must be put into words before this compiles.
pub fn tell(v: &ArenaView, e: &Event) -> String {
    let n = |id: &str| name(v, id).to_string();
    match e {
        Event::Round { number, .. } => format!("\n=== Round {number} ==="),
        Event::Turn { who } => format!("\n{}'s turn", n(who)),
        Event::Used { who, skill, target, .. } => if who == target { format!("  {} uses {skill}", n(who)) } else { format!("  {} uses {skill} on {}", n(who), n(target)) },
        Event::Hit { target, quality: Quality::Miss, .. } => format!("  Misses {} completely!", n(target)),
        Event::Hit { target, quality, damage, weak } => format!("  {} takes {damage}{}{}", n(target), match quality { Quality::Glance => " (weak hit)", Quality::Critical => " (CRITICAL!)", Quality::Clean | Quality::Miss => "" }, if *weak { " WEAK SPOT" } else { "" }),
        Event::Reacted { who, reaction, target } => format!("  {} reacts: {}{}", n(who), reaction.name(), if who == target { String::new() } else { format!(" for {}", n(target)) }),
        Event::Healed { who, amount } => format!("  {} heals {amount}", n(who)),
        Event::Charging { who, skill } => format!("  {} prepares {skill} for next turn", n(who)),
        Event::Interrupted { who } => format!("  {} is interrupted!", n(who)),
        Event::Held { who } => format!("  {} keeps concentrating", n(who)),
        Event::Condition { who, condition, on } => format!("  {} is {}{}", n(who), if *on { "now " } else { "no longer " }, condition_word(*condition)),
        Event::Charges { who, left } => format!("  {} has {left} spells left", n(who)),
        Event::Lines { heroes, foes } => format!("  Lines: {} | {}", heroes.iter().rev().map(|h| n(h)).collect::<Vec<_>>().join(", "), foes.iter().map(|f| n(f)).collect::<Vec<_>>().join(", ")),
        Event::Learned { figure, what } => format!("  Discovered: the {} of the {figure}", match what { Secret::Weakness => "weakness", Secret::Reaction => "reaction" }),
        Event::Fallen { who } => format!("  {} FALLS", n(who)),
        Event::Ended { won } => format!("\n{}", if *won { "VICTORY" } else { "DEFEATED" }),
    }
}

/// How things stand, and what you can do.
pub fn show(v: &ArenaView) -> String {
    let mut out = format!("\nRound {}. Order: {}\n", v.round, v.order.iter().map(|id| name(v, id)).collect::<Vec<_>>().join(", "));
    for (title, line, foe) in [("Heroes", &v.heroes, false), ("Foes", &v.foes, true)] {
        writeln!(out, "{title} (front first)").unwrap();
        for (i, u) in line.iter().enumerate() {
            write!(out, "  {} {:<10} {:<10} {:>2}/{} HP  reaction: {}{}", i + 1, u.id, u.name, u.hp, u.max_hp, u.reaction.map_or("?", |r| r.name()), match u.reaction_state { ReactionState::Ready => "", ReactionState::Used => " (used this round)", ReactionState::Spent => " (used up)", ReactionState::Blocked => " (blocked)", ReactionState::NoSpells => " (no spells)" }).unwrap();
            if foe { write!(out, "  weak to: {}", u.weak.map_or("?".into(), |w| format!("{w:?}"))).unwrap(); }
            if u.max_charges > 0 { write!(out, "  spells: {}/{}", u.charges, u.max_charges).unwrap(); }
            if !u.conditions.is_empty() { write!(out, "  [{}]", u.conditions.iter().map(|c| condition_word(*c)).collect::<Vec<_>>().join(", ")).unwrap(); }
            if let Some(c) = &u.charging { write!(out, "  !! {c} NEXT").unwrap(); }
            out.push('\n');
        }
    }
    if let Some(p) = &v.pending {
        let what = if p.skill.area { format!("hits everyone for {}", p.damage) } else if p.skill.kind == Kind::Help { format!("helps {}", name(v, &p.target)) } else { format!("hits {} for {}", name(v, &p.target), p.damage) };
        writeln!(out, "\n{}: {} {what}. React?", name(v, &p.attacker), p.skill.name).unwrap();
    } else if let Some(t) = &v.turn { writeln!(out, "\n{}, your move:", name(v, &t.hero)).unwrap(); }
    for (i, c) in choices(v).iter().enumerate() { writeln!(out, "  {:>2}  {:<20} {}", i + 1, c.typed, c.text).unwrap(); }
    if let Some(t) = &v.turn {
        for s in t.skills.iter().filter(|s| s.forecasts.is_empty()) { writeln!(out, "   -  {:<20} not now: from place {:?}, reaches {:?}", s.skill.id, s.skill.from, s.skill.reach).unwrap(); }
    }
    out
}
