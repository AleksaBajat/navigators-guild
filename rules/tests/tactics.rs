use rules::{dice::Rng, tactics::*};

fn fight(foes: &[&str]) -> Battle {
    let mut b = Battle::start(&["brunna", "tomas", "skib", "ilvane"], foes, 5, &mut vec![]);
    for f in &mut b.foes { f.reactions_left = 0; }
    b
}
fn turn(b: &mut Battle, id: &str) { b.turn = b.order.iter().position(|o| o == id).unwrap(); b.stepped = false; b.pending = None; }
fn use_skill(id: &str, target: &str) -> Command { Command::Skill { id: id.into(), target: target.into() } }
fn give(u: &mut Unit, condition: Condition) { u.conditions.push(Active { condition, turns: 1 }); }
fn line(l: &[Unit]) -> Vec<&str> { l.iter().map(|u| u.id.as_str()).collect() }
/// Repeats with other luck until it goes the wanted way.
fn until(b: &Battle, c: &Command, ok: impl Fn(&Battle, &[Event]) -> bool) -> (Battle, Vec<Event>) {
    for seed in 1..3000 { let mut b = b.clone(); b.rng = seed; let e = b.command(c, &mut Secrets::new()).unwrap(); if ok(&b, &e) { return (b, e); } }
    panic!("it never happened");
}
fn hit(e: &[Event]) -> Option<(Quality, i32)> { e.iter().find_map(|e| match e { Event::Hit { quality, damage, .. } => Some((*quality, *damage)), _ => None }) }

#[test]
fn places_decide_what_is_possible() {
    let mut b = fight(&["thug", "thug", "hexer", "slinger"]);
    turn(&mut b, "ilvane");
    assert!(b.command(&use_skill("shot", "thug#1"), &mut Secrets::new()).is_err(), "too close");
    turn(&mut b, "tomas");
    assert!(b.command(&use_skill("sword", "hexer#3"), &mut Secrets::new()).is_err(), "too far");
    b.command(&Command::Step { forward: false }, &mut Secrets::new()).unwrap();
    assert_eq!(line(&b.heroes), ["brunna", "skib", "tomas", "ilvane"]);
    assert!(b.command(&Command::Step { forward: true }, &mut Secrets::new()).is_err(), "one step per turn");
    assert!(b.command(&use_skill("sword", "thug#1"), &mut Secrets::new()).is_err(), "too far back now");
}

#[test]
fn hook_pulls_and_a_raised_shield_holds() {
    let mut b = fight(&["thug", "thug", "hexer", "slinger"]);
    turn(&mut b, "brunna");
    let (after, _) = until(&b, &use_skill("hook", "hexer#3"), |_, e| hit(e).unwrap().0 == Quality::Clean);
    assert_eq!(line(&after.foes), ["hexer#3", "thug#1", "thug#2", "slinger#4"]);
    give(&mut b.foes[2], Condition::Braced);
    for seed in 1..200 { let mut b = b.clone(); b.rng = seed; b.command(&use_skill("hook", "hexer#3"), &mut Secrets::new()).unwrap(); assert_eq!(b.place("hexer#3"), 3); }
}

#[test]
fn the_first_attack_baits_the_reaction() {
    let mut b = fight(&["thug", "slinger"]);
    b.foes[0].reactions_left = 1;
    turn(&mut b, "tomas");
    let mut secrets = Secrets::new();
    let e = b.command(&use_skill("sword", "thug#1"), &mut secrets).unwrap();
    assert!(e.iter().any(|e| matches!(e, Event::Reacted { reaction: Reaction::Parry, .. })));
    assert!(secrets.contains(&("thug".into(), Secret::Reaction)));
    if b.foes[0].id == "thug#1" { assert_eq!(b.foes[0].reactions_left, 0); }
    let mut b = fight(&["thug", "slinger"]);
    b.foes[0].reactions_left = 1;
    give(&mut b.foes[0], Condition::Distracted);
    turn(&mut b, "tomas");
    let e = b.command(&use_skill("sword", "thug#1"), &mut Secrets::new()).unwrap();
    assert!(!e.iter().any(|e| matches!(e, Event::Reacted { .. })), "distracted foes cannot react");
}

#[test]
fn a_parry_always_makes_a_glance() {
    let mut b = fight(&["thug"]);
    b.foes[0].reactions_left = 1;
    give(&mut b.foes[0], Condition::OffBalance);
    turn(&mut b, "tomas");
    for seed in 1..300 { let mut b = b.clone(); b.rng = seed; assert!(matches!(hit(&b.command(&use_skill("sword", "thug#1"), &mut Secrets::new()).unwrap()).unwrap().0, Quality::Glance)); }
}

#[test]
fn a_big_attack_can_be_interrupted() {
    let mut b = fight(&["thug", "hexer"]);
    let ritual = b.foes[1].template.skills.iter().find(|s| s.id == "ritual").unwrap().clone();
    b.foes[1].charging = Some(ritual);
    turn(&mut b, "skib");
    let mut stopped = b.clone();
    let e = stopped.command(&use_skill("sand", "hexer#2"), &mut Secrets::new()).unwrap();
    assert!(e.contains(&Event::Interrupted { who: "hexer#2".into() }));
    turn(&mut b, "hexer#2");
    let e = b.foe_turn();
    assert!(matches!(&e[0], Event::Used { skill, .. } if skill == "Dark Ritual"));
    assert_eq!(b.pending.as_ref().unwrap().options, ["ilvane"], "only a counterspell stops it now");
    let mut countered = b.clone();
    let e = countered.command(&Command::React { hero: Some("ilvane".into()) }, &mut Secrets::new()).unwrap();
    assert!(hit(&e).is_none());
    let e = b.command(&Command::React { hero: None }, &mut Secrets::new()).unwrap();
    assert_eq!(e.iter().filter(|e| matches!(e, Event::Hit { .. })).count(), 4, "it hits everyone");
}

#[test]
fn hero_reactions() {
    let start = |who: &str| {
        let mut b = fight(&["thug"]);
        let skill = b.foes[0].template.skills[0].clone();
        b.pending = Some(Pending { attacker: "thug#1".into(), skill, target: who.into(), options: vec!["brunna".into(), "tomas".into(), "skib".into()] });
        b.turn = b.order.iter().position(|o| o == "thug#1").unwrap();
        b
    };
    let react = |h: &str| Command::React { hero: Some(h.into()) };
    let mut b = start("skib");
    b.command(&react("skib"), &mut Secrets::new()).unwrap();
    assert_eq!((b.unit("skib").unwrap().hp, b.place("skib"), b.unit("skib").unwrap().fresh), (16, 4, b.round > 1));
    let mut b = start("skib");
    let e = b.command(&react("brunna"), &mut Secrets::new()).unwrap();
    assert!(e.iter().any(|e| matches!(e, Event::Hit { target, .. } if target == "brunna")));
    assert_eq!(b.unit("skib").unwrap().hp, 16);
    let mut b = start("tomas");
    let before = b.foes[0].hp;
    b.command(&react("tomas"), &mut Secrets::new()).unwrap();
    assert_eq!(b.foes[0].hp, before - 4);
    assert!(start("tomas").command(&react("ilvane"), &mut Secrets::new()).is_err());
}

#[test]
fn random_fights_stay_legal_and_end() {
    for seed in 1..1500 {
        let mut rng = Rng(seed * 7);
        let mut b = Battle::start(&["brunna", "tomas", "skib", "ilvane"], &["thug", "thug", "hexer", "slinger"], seed, &mut vec![]);
        for _ in 0..2000 {
            if b.won.is_some() { break; }
            if b.waits() { b.command(&bot::random(&b, &mut rng), &mut Secrets::new()).unwrap(); } else { b.foe_turn(); }
            assert!(b.heroes.iter().chain(&b.foes).all(|u| u.hp > 0 && u.hp <= u.template.hp));
        }
        assert!(b.won.is_some(), "seed {seed} never ended");
    }
}

#[test]
fn nothing_changes_without_a_cause() {
    for seed in 1..200 {
        let mut b = Battle::start(&["brunna", "tomas", "skib", "ilvane"], &["thug", "thug", "hexer", "slinger"], seed, &mut vec![]);
        assert!(b.heroes.iter().chain(&b.foes).all(|u| u.conditions.is_empty()));
        for _ in 0..60 {
            if b.won.is_some() { break; }
            let before: Vec<Unit> = b.heroes.iter().chain(&b.foes).cloned().collect();
            // Raising a shield touches nobody else, so any new condition on others would come from nowhere.
            if b.waits() && b.pending.is_none() {
                let me = b.current().to_string();
                b.command(&Command::Brace, &mut Secrets::new()).unwrap();
                for u in before.iter().filter(|u| u.id != me) { assert_eq!(b.unit(&u.id).unwrap().conditions, u.conditions); }
            } else if b.waits() { b.command(&Command::React { hero: None }, &mut Secrets::new()).unwrap(); } else { b.foe_turn(); }
        }
    }
}

#[test]
fn conditions_stack_and_wear_off() {
    let mut b = fight(&["thug", "hexer"]);
    turn(&mut b, "skib");
    b.command(&use_skill("sand", "thug#1"), &mut Secrets::new()).unwrap();
    give(b.foes.iter_mut().find(|f| f.id == "thug#1").unwrap(), Condition::Furious);
    assert!(b.unit("thug#1").unwrap().has(Condition::Distracted) && b.unit("thug#1").unwrap().has(Condition::Furious));
    turn(&mut b, "thug#1");
    b.foe_turn();
    if b.pending.is_some() { b.command(&Command::React { hero: None }, &mut Secrets::new()).unwrap(); }
    assert!(!b.unit("thug#1").unwrap().has(Condition::Distracted), "over after its own turn");
}

#[test]
fn spells_run_out_and_counterspell_costs_one_too() {
    let mut b = fight(&["thug", "hexer"]);
    for left in [2, 1, 0] {
        turn(&mut b, "ilvane");
        for f in &mut b.foes { f.hp = f.template.hp; }
        b.command(&use_skill("gust", "thug#1"), &mut Secrets::new()).unwrap();
        assert_eq!(b.unit("ilvane").unwrap().charges, left);
    }
    turn(&mut b, "ilvane");
    let target = b.foes[0].id.clone();
    assert!(b.command(&use_skill("gust", &target), &mut Secrets::new()).is_err(), "nothing left");
    assert!(!b.unit("ilvane").unwrap().can_react(), "no counterspell either");

    let mut b = fight(&["thug", "hexer"]);
    b.foes[1].charging = b.foes[1].template.skills.iter().find(|s| s.id == "ritual").cloned();
    turn(&mut b, "hexer#2");
    b.foe_turn();
    b.command(&Command::React { hero: Some("ilvane".into()) }, &mut Secrets::new()).unwrap();
    assert_eq!(b.unit("ilvane").unwrap().charges, 2);
}

/// Ilvane shoots a hexer who is in the middle of the ritual. Counts how often it breaks.
fn broken(skill: &str, damage: i32) -> usize {
    (1..=1000).filter(|seed| {
        let mut b = fight(&["thug", "hexer"]);
        let hexer = b.foes.iter_mut().find(|f| f.id == "hexer#2").unwrap();
        hexer.hp = 100;
        hexer.template.weak = None; // a weak spot often breaks their balance, which ends it anyway
        hexer.charging = hexer.template.skills.iter().find(|s| s.id == "ritual").cloned();
        for s in b.heroes.iter_mut().flat_map(|h| &mut h.template.skills).filter(|s| s.id == skill) { s.damage = damage; }
        turn(&mut b, "ilvane");
        b.rng = *seed;
        b.command(&use_skill(skill, "hexer#2"), &mut Secrets::new()).unwrap();
        b.unit("hexer#2").is_some_and(|h| h.charging.is_none())
    }).count()
}

#[test]
fn being_hurt_can_break_concentration_and_harder_hits_do_it_more() {
    let (soft, hard) = (broken("shot", 3), broken("shot", 12));
    assert!(soft > 250 && soft < 600, "{soft}");
    assert!(hard > soft + 200 && hard < 1000, "{hard}");
}

#[test]
fn a_wound_up_swing_is_not_concentration() {
    let mut b = fight(&["thug"]);
    b.foes[0].charging = b.foes[0].template.skills.iter().find(|s| s.id == "wreck").cloned();
    assert!(!b.foes[0].concentrates());
    let (me, t) = (b.unit("ilvane").unwrap().clone(), b.foes[0].clone());
    let skill = |id: &str| me.template.skills.iter().find(|s| s.id == id).unwrap().clone();
    assert_eq!(b.stops(&skill("shot"), &t, 5), Some(Stop::No));
    assert_eq!(b.stops(&skill("gust"), &t, 4), Some(Stop::Likely));
}

/// How often each kind of hit happens, out of 4000, and the damage it does.
fn hits(prepare: fn(&mut Battle)) -> std::collections::BTreeMap<String, (usize, i32)> {
    let mut found = std::collections::BTreeMap::new();
    for seed in 1..=4000 {
        let mut b = fight(&["thug"]);
        b.foes[0].hp = 100;
        prepare(&mut b);
        turn(&mut b, "tomas");
        b.rng = seed * 7919;
        let (quality, damage) = hit(&b.command(&use_skill("sword", "thug#1"), &mut Secrets::new()).unwrap()).unwrap();
        let entry = found.entry(format!("{quality:?}")).or_insert((0, damage));
        entry.0 += 1;
        assert_eq!(entry.1, damage, "always the same for the same kind of hit");
    }
    found
}

#[test]
fn one_in_twenty_misses_and_one_in_twenty_is_critical_whatever_the_situation() {
    let even = hits(|_| {});
    let good = hits(|b| { give(&mut b.foes[0], Condition::OffBalance); give(&mut b.foes[0], Condition::Distracted); });
    let bad = hits(|b| give(&mut b.foes[0], Condition::Braced));
    let both = hits(|b| { give(&mut b.foes[0], Condition::Distracted); give(&mut b.foes[0], Condition::Braced); });
    for (name, h) in [("even", &even), ("good", &good), ("bad", &bad), ("both", &both)] {
        for kind in ["Miss", "Critical"] { assert!((140..=260).contains(&h[kind].0), "{name} {kind} {}", h[kind].0); }
        assert_eq!(h["Miss"].1, 0);
        assert_eq!(h["Critical"].1, h["Clean"].1 * 2);
    }
    assert!(!good.contains_key("Glance"));
    assert!(good["Clean"].1 > even["Clean"].1);
    assert!(bad["Glance"].0 > 2400 && even["Glance"].0 < 1100);
    assert_eq!(both, even, "good and bad cancel out");
}

#[test]
fn no_hero_falls_from_full_health_to_one_blow() {
    for seed in 1..400 {
        let mut b = fight(&["thug", "thug"]);
        b.rng = seed;
        for f in &mut b.foes { for s in &mut f.template.skills { s.damage = 50; } }
        turn(&mut b, "thug#1");
        b.foe_turn();
        if b.pending.is_some() { b.command(&Command::React { hero: None }, &mut Secrets::new()).unwrap(); }
        assert_eq!(b.heroes.len(), 4);
    }
}
