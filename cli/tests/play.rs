use cli::*;
use server::{arena::ArenaView, protocol::*, session::Session};

fn send(s: &mut Session, m: ClientMessage, seed: u32) -> (String, ArenaView) {
    let (mut said, mut last) = (String::new(), None);
    for a in s.handle_with(m, seed).expect("an offered move is always accepted") {
        if let ServerMessage::Arena { events, view } = a { for e in &events { said += &tell(&view, e); } last = Some(*view); }
    }
    (said, last.unwrap())
}

/// Only ever types what the list offers.
fn play(seed: u32) -> String {
    let mut s = Session::new(None);
    let (mut said, mut view) = send(&mut s, ClientMessage::StartArena, seed);
    for n in 0..3000u32 {
        if view.won.is_some() { return said; }
        let list = choices(&view);
        assert!(!list.is_empty());
        let pick = &list[(n.wrapping_mul(2654435761).wrapping_add(seed) >> 7) as usize % list.len()];
        assert_eq!(parse(&view, &pick.typed), Ok(pick.command.clone()));
        show(&view);
        for u in view.heroes.iter().chain(&view.foes) { look(&view, &u.id).unwrap(); }
        let (more, next) = send(&mut s, ClientMessage::Arena(pick.command.clone()), seed);
        said += &more;
        view = next;
    }
    panic!("seed {seed} never ended");
}

#[test]
fn every_offered_move_works() { for seed in 1..200 { play(seed); } }

#[test]
fn the_same_seed_and_moves_give_the_same_fight() { assert_eq!(play(7), play(7)); }

#[test]
fn a_tooltip_never_gives_away_a_secret() {
    let (_, view) = send(&mut Session::new(None), ClientMessage::StartArena, 5);
    let said = look(&view, "hexer#3").unwrap();
    assert!(said.contains("Weakness: unknown") && said.contains("Reaction: unknown"), "{said}");
    assert!(!said.contains("Blade") && !said.contains("Counterspell"), "{said}");
}
