use rules::{bot, content::*, dice::*, fight::*, knowledge::*};

const PARTY: [&str; 4] = ["brunna", "skib", "ilvane", "tomas"];
const TROLL: &str = "bridge-troll#1";

/// A fight with a fixed turn order, at the turn of `whose`.
fn start(c: &Content, monsters: &[&str], whose: &str) -> Fight {
    let monsters: Vec<String> = monsters.iter().map(|m| m.to_string()).collect();
    let mut f = Fight::start(c, &PARTY, &monsters, 1);
    let ids: Vec<String> = PARTY.iter().map(|h| h.to_string()).chain(f.enemies.iter().map(|e| e.id.clone())).collect();
    f.initiative = ids.into_iter().map(|id| Initiative { id, roll: 10, bonus: 0 }).collect();
    turn_of(&mut f, whose);
    f
}
fn turn_of(f: &mut Fight, id: &str) { f.turn = f.initiative.iter().position(|i| i.id == id).unwrap(); f.bonus_used = false; }
fn hero<'a>(f: &'a mut Fight, id: &str) -> &'a mut HeroState { f.heroes.iter_mut().find(|h| h.id == id).unwrap() }
fn cast(id: &str, targets: &[&str]) -> Choice { Action::Ability { id: id.into(), targets: targets.iter().map(|t| t.to_string()).collect(), taunt: false }.into() }
fn guard(ally: Option<&str>) -> Choice { Action::Guard { ally: ally.map(Into::into) }.into() }
fn attack<'a>(c: &'a Content, id: &str) -> &'a Attack { let AbilityKind::Attack(a) = &c.ability(id).kind else { panic!() }; a }

/// Plays the turn with different dice until the wanted thing happens.
fn until(c: &Content, f: &Fight, choice: Option<&Choice>, wanted: impl Fn(&[Event]) -> bool) -> (Fight, Vec<Event>, Knowledge) {
    for seed in 1..5000 {
        let (mut f, mut k) = (f.clone(), Knowledge::default());
        f.rng = seed;
        let events = f.take_turn(c, &mut k, choice).unwrap();
        if wanted(&events) { return (f, events, k); }
    }
    panic!("it never happened");
}
fn moved(events: &[Event], name: &str) -> bool { events.iter().any(|e| matches!(e, Event::EnemyMove { move_name, .. } if move_name == name)) }
fn enemy_attack(events: &[Event]) -> (&str, Option<&str>, EnemyHit, i32, bool) {
    events.iter().find_map(|e| match e { Event::EnemyAttack { hero, instead_of, result, damage, critical, .. } => Some((hero.as_str(), instead_of.as_deref(), *result, *damage, *critical)), _ => None }).unwrap()
}
fn smash_hit(e: &[Event]) -> bool { moved(e, "Smash") && matches!(enemy_attack(e), (_, _, EnemyHit::Hit, _, false)) }

#[test]
fn dice() {
    assert_eq!(chance(5, 12), 0.7);
    for bonus in -5..=12 { for needed in 5..=25 {
        let wins = (1..=20).filter(|r| succeeds(*r, bonus, needed)).count();
        assert_eq!(chance(bonus, needed), wins as f64 / 20.0);
    } }
    for text in ["1d8", "2d6+3", "1d4-1"] { assert_eq!(text.parse::<Dice>().unwrap().to_string(), text); }
    for bad in ["", "d8", "2d", "1d8 + 3", "0d6", "1d8+", "1d8+-2"] { assert!(bad.parse::<Dice>().is_err(), "{bad}"); }
    let d: Dice = "2d6+3".parse().unwrap();
    assert_eq!((d.lowest(), d.highest(), d.average()), (5, 15, 10.0));
}

#[test]
fn initiative_is_highest_first_and_the_fallen_are_skipped() {
    let c = Content::fantasy();
    for seed in 1..200 {
        let f = Fight::start(&c, &PARTY, &c.encounter("toll-gang").monsters, seed);
        assert_eq!(f.initiative.len(), 7);
        assert!(f.initiative.windows(2).all(|w| w[0].roll + w[0].bonus >= w[1].roll + w[1].bonus));
    }
    let mut f = start(&c, &["bridge-troll"], "brunna");
    hero(&mut f, "skib").hp = 0;
    f.take_turn(&c, &mut Knowledge::default(), Some(&guard(None))).unwrap();
    assert_eq!(f.current(), "ilvane");
}

#[test]
fn a_discovery_teaches_everyone_even_on_a_miss() {
    let c = Content::fantasy();
    let f = start(&c, &["bridge-troll"], "skib");
    let (mut f, _, k) = until(&c, &f, Some(&cast("stolen-wand", &[TROLL])), |e| matches!(e[0], Event::Attack { hit: false, .. }));
    for h in PARTY { assert_eq!(k.get(h, "bridge-troll", DamageType::Lightning), Some(Reaction::Immune)); }
    assert_eq!(hero(&mut f, "skib").hit_bonus, DISCOVERY_REWARD);
    assert_eq!(hero(&mut f, "tomas").hit_bonus, 0, "only the finder is rewarded");
}

#[test]
fn knowledge_is_private_and_families_give_hints() {
    let c = Content::fantasy();
    let mut k = Knowledge::default();
    k.learn("ilvane", "bridge-troll", DamageType::Fire, Reaction::Weak);
    assert_eq!(k.belief(&["ilvane"], &c, "bridge-troll", DamageType::Fire), Belief::Known(Reaction::Weak));
    assert_eq!(k.belief(&["skib"], &c, "bridge-troll", DamageType::Fire), Belief::Unknown);
    assert_eq!(k.belief(&PARTY, &c, "cinder-troll", DamageType::Fire), Belief::Probably(Reaction::Weak));
}

#[test]
fn fire_stops_the_troll_from_healing_once() {
    let c = Content::fantasy();
    let mut f = start(&c, &["bridge-troll"], "brunna");
    f.enemies[0].hp = 30;
    let (mut f, ..) = until(&c, &f, Some(&cast("forge-breath", &[])), |e| matches!(e[0], Event::Attack { hit: true, .. }));
    turn_of(&mut f, TROLL);
    let mut k = Knowledge::default();
    assert!(matches!(f.take_turn(&c, &mut k, None).unwrap()[0], Event::RegenerationStopped { .. }));
    turn_of(&mut f, TROLL);
    assert!(matches!(f.take_turn(&c, &mut k, None).unwrap()[0], Event::Regenerated { .. }));
}

#[test]
fn guard_and_shield_wall_cover_allies_until_the_next_turn() {
    let c = Content::fantasy();
    let mut k = Knowledge::default();
    for (choice, share) in [(guard(Some("ilvane")), 0.5), (cast("shield-wall", &["skib", "ilvane", "tomas"]), 0.25)] {
        let mut f = start(&c, &["bridge-troll"], "brunna");
        f.take_turn(&c, &mut k, Some(&choice)).unwrap();
        turn_of(&mut f, TROLL);
        f.enemies[0].taunted_by = Some("ilvane".into());
        let (mut f, events, _) = until(&c, &f, None, smash_hit);
        let (who, instead_of, _, damage, _) = enemy_attack(&events);
        assert_eq!((who, instead_of), ("brunna", Some("ilvane")));
        assert!(damage <= (17.0 * share) as i32, "2d6+5 is 17 at most, took {damage}");
        assert_eq!(hero(&mut f, "brunna").guard, None, "it is her turn again");
    }
    let mut f = start(&c, &["bridge-troll"], "brunna");
    let wall = cast("shield-wall", &[]);
    f.take_turn(&c, &mut k, Some(&wall)).unwrap();
    turn_of(&mut f, "brunna");
    assert!(f.check(&c, "brunna", &wall).unwrap_err().contains("rest"));
}

#[test]
fn openings_double_the_dice_for_a_friend_once() {
    let c = Content::fantasy();
    let mut f = start(&c, &["bridge-troll"], "tomas");
    while f.enemies[0].opened_by.is_none() { f.bonus_used = false; f.use_bonus(&c, "tomas", TROLL).unwrap(); }
    assert!(f.use_bonus(&c, "tomas", TROLL).is_err(), "once per turn");
    f.enemies[0].taunted_by = None;
    let dice = |f: &Fight, h: &str, a: &str| f.damage_dice(&c, f.hero(h).unwrap(), attack(&c, a), &f.enemies[0]).to_string();
    assert_eq!(dice(&f, "tomas", "bold-swing"), "1d6+3", "not for himself");
    assert_eq!(dice(&f, "brunna", "hammer-blow"), "2d8+3");
    assert_eq!(dice(&f, "ilvane", "frost-bolt"), "4d6");
    assert_eq!(dice(&f, "brunna", "forge-breath"), "2d4", "not for area attacks");
    turn_of(&mut f, "brunna");
    let blow = cast("hammer-blow", &[TROLL]);
    let (after, events, _) = until(&c, &f, Some(&blow), |e| matches!(e[0], Event::Attack { critical: true, .. }));
    assert!(matches!(&events[1], Event::EnemyDamaged { dice, opening: Some(by), .. } if dice == "3d8+3" && by == "tomas"));
    assert_eq!(after.enemies[0].opened_by, None);
    turn_of(&mut f, "ilvane");
    f.take_turn(&c, &mut Knowledge::default(), Some(&guard(None))).unwrap();
    assert_eq!(f.enemies[0].opened_by, None, "it ends on Tomas's next turn");
}

#[test]
fn weapon_effects() {
    let c = Content::fantasy();
    let mut f = start(&c, &["bridge-troll"], "ilvane");
    let dice = |f: &Fight, h: &str, a: &str| f.damage_dice(&c, f.hero(h).unwrap(), attack(&c, a), &f.enemies[0]).to_string();
    hero(&mut f, "brunna").last_hit_by = Some(TROLL.into());
    assert_eq!(dice(&f, "brunna", "hammer-blow"), "1d8+5");
    assert_eq!(dice(&f, "skib", "backstab"), "2d3+6");
    hero(&mut f, "skib").hurt_since_last_turn = true;
    assert_eq!(dice(&f, "skib", "backstab"), "2d3+3");
    let shot = attack(&c, "aimed-shot");
    assert!(!f.to_hit(&c, f.hero("ilvane").unwrap(), shot).1);
    f.take_turn(&c, &mut Knowledge::default(), Some(&guard(None))).unwrap();
    assert!(f.to_hit(&c, f.hero("ilvane").unwrap(), shot).1);

    let f = start(&c, &["bridge-troll"], "tomas");
    let swing = Action::Ability { id: "bold-swing".into(), targets: vec![TROLL.into()], taunt: true }.into();
    let (f, ..) = until(&c, &f, Some(&swing), |e| e.iter().any(|e| matches!(e, Event::Taunt { .. })));
    let (f, events, _) = until(&c, &f, None, |e| moved(e, "Smash"));
    assert_eq!(enemy_attack(&events).0, "tomas");
    assert_eq!(f.enemies[0].taunted_by, None);
}

#[test]
fn race_abilities_work_once() {
    let c = Content::fantasy();
    let mut k = Knowledge::default();
    let with_race = |action: Action, ally: Option<&str>| Choice { action, race: Some(UseRace { ally: ally.map(Into::into) }) };

    let mut f = start(&c, &["bridge-troll"], "skib");
    let slip = with_race(Action::Guard { ally: None }, None);
    f.take_turn(&c, &mut k, Some(&slip)).unwrap();
    turn_of(&mut f, TROLL);
    f.enemies[0].taunted_by = Some("skib".into());
    let (mut f, events, _) = until(&c, &f, None, |e| moved(e, "Smash") && enemy_attack(e).2 != EnemyHit::Miss);
    assert_eq!(enemy_attack(&events).2, EnemyHit::Dodged);
    turn_of(&mut f, "skib");
    assert!(f.check(&c, "skib", &slip).is_err());

    let mut f = start(&c, &["bridge-troll"], "brunna");
    f.take_turn(&c, &mut k, Some(&with_race(Action::Study { target: TROLL.into() }, Some("skib")))).unwrap();
    turn_of(&mut f, TROLL);
    f.enemies[0].taunted_by = Some("skib".into());
    let (f, events, _) = until(&c, &f, None, |e| moved(e, "Smash"));
    assert_eq!(enemy_attack(&events).0, "brunna");
    assert_eq!(f.hero("skib").unwrap().held_by, None);

    let mut f = start(&c, &["bridge-troll"], "ilvane");
    let mut k = Knowledge::default();
    f.foresee(&c, &mut k, "ilvane", TROLL, DamageType::Fire).unwrap();
    assert_eq!(k.get("ilvane", "bridge-troll", DamageType::Fire), Some(Reaction::Weak));
    assert_eq!(k.get("skib", "bridge-troll", DamageType::Fire), None, "only the Elf knows");
    assert_eq!(f.current(), "ilvane", "she still acts");
    assert!(f.foresee(&c, &mut k, "ilvane", TROLL, DamageType::Frost).is_err());

    let f = start(&c, &["bridge-troll"], "tomas");
    let Choice { action, .. } = cast("rebuke", &[TROLL]);
    until(&c, &f, Some(&with_race(action, None)), |e| e.iter().any(|e| matches!(e, Event::Attack { rerolled: true, .. })));
}

#[test]
fn mend_brings_a_friend_back_and_victory_leaves_nobody_down() {
    let c = Content::fantasy();
    let mut f = start(&c, &["bridge-troll"], "ilvane");
    hero(&mut f, "skib").hp = 0;
    let mut healed = f.clone();
    let events = healed.take_turn(&c, &mut Knowledge::default(), Some(&cast("mend", &["skib"]))).unwrap();
    assert!(matches!(events[1], Event::Healed { stood_up: true, .. }));
    f.enemies[0].hp = 1;
    let (mut f, ..) = until(&c, &f, Some(&cast("aimed-shot", &[TROLL])), |e| e.contains(&Event::Ended { won: true }));
    assert_eq!((f.outcome, hero(&mut f, "skib").hp), (Outcome::Won, 1));
}

#[test]
fn illegal_choices_change_nothing() {
    let c = Content::fantasy();
    let f = start(&c, &["bridge-troll"], "brunna");
    for bad in [cast("backstab", &[TROLL]), cast("no-such-thing", &[]), cast("hammer-blow", &["nobody"]), cast("hammer-blow", &[]), cast("shield-wall", &["skib", "skib"]), cast("shield-wall", &["brunna"]), guard(Some("brunna")), guard(Some("nobody")), cast("forge-breath", &[TROLL])] {
        let (mut g, mut k) = (f.clone(), Knowledge::default());
        assert!(g.take_turn(&c, &mut k, Some(&bad)).is_err(), "{bad:?}");
        assert_eq!((g, k), (f.clone(), Knowledge::default()));
    }
    assert!(f.check(&c, "tomas", &guard(None)).is_err(), "not his turn");
    assert!(f.clone().take_turn(&c, &mut Knowledge::default(), None).is_err());
}

#[test]
fn random_fights_always_end_and_stay_in_range() {
    let c = Content::fantasy();
    for seed in 1..2000 {
        let monsters = [vec!["bridge-troll"], vec!["bridge-troll", "cinder-troll"], vec!["thug", "thug", "hexer"]][seed as usize % 3].iter().map(|m| m.to_string()).collect::<Vec<_>>();
        let (mut f, mut k, mut rng) = (Fight::start(&c, &PARTY, &monsters, seed), Knowledge::default(), Rng(seed * 31));
        for _ in 0..1500 {
            if f.outcome != Outcome::Ongoing { break; }
            let choice = f.is_hero_turn().then(|| bot::random_choice(&c, &f, &mut rng));
            f.take_turn(&c, &mut k, choice.as_ref()).unwrap();
            assert!(f.heroes.iter().all(|h| (0..=h.max_hp).contains(&h.hp)) && f.enemies.iter().all(|e| (0..=e.max_hp).contains(&e.hp)));
        }
        assert_ne!(f.outcome, Outcome::Ongoing, "seed {seed}");
    }
}
