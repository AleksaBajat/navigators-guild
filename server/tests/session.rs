use rules::content::{Content, DamageType, Reaction};
use rules::fight::{Action, Event, Outcome};
use rules::knowledge::Belief;
use server::protocol::*;
use server::session::Session;
use tungstenite::Message;

fn first_attack(view: &View) -> ClientMessage {
    let turn = view.turn.as_ref().unwrap();
    let a = &turn.abilities[0];
    ClientMessage::Act(Action::Ability { id: a.id.clone(), targets: vec![a.previews[0].enemy.clone()], taunt: false }.into())
}
fn last(messages: &[ServerMessage]) -> &View { let Some(ServerMessage::Step { view, .. }) = messages.last() else { panic!("{messages:?}") }; view }

#[test]
fn hidden_numbers_never_leave_the_server() {
    let mut s = Session::new(None);
    let messages = s.handle_with(ClientMessage::StartFight { encounter: "bridge-troll".into() }, 3).unwrap();
    let json = serde_json::to_string(&messages).unwrap().to_lowercase();
    for secret in ["defense", "reactions", "openings", "to_hit\":5", "rng", "seed", "weak", "immune"] { assert!(!json.contains(secret), "{secret} leaked"); }
    assert!(last(&messages).enemies[0].beliefs.iter().all(|b| b.1 == Belief::Unknown));
}

#[test]
fn what_the_party_learns_shows_up_and_is_saved() {
    let file = std::env::temp_dir().join(format!("party-rpg-test-{}/knowledge.json", std::process::id()));
    let mut s = Session::new(Some(file.clone()));
    let mut messages = s.handle_with(ClientMessage::StartFight { encounter: "bridge-troll".into() }, 3).unwrap();
    while last(&messages).outcome == Outcome::Ongoing { messages = s.handle_with(first_attack(last(&messages)), 0).unwrap(); }
    let known = |s: &mut Session| {
        let m = s.handle_with(ClientMessage::StartFight { encounter: "bridge-troll".into() }, 4).unwrap();
        last(&m).enemies[0].beliefs.iter().find(|b| b.0 == DamageType::Blunt).unwrap().1
    };
    assert_eq!(known(&mut s), Belief::Known(Reaction::Resistant));
    assert_eq!(known(&mut Session::new(Some(file.clone()))), Belief::Known(Reaction::Resistant), "after a restart");
    std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
}

#[test]
fn a_whole_fight_over_a_real_connection() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(|| server::serve(listener, None));
    let (mut socket, _) = tungstenite::client(format!("ws://{address}"), std::net::TcpStream::connect(address).unwrap()).unwrap();
    let mut next = |send: Option<&str>| -> ServerMessage {
        if let Some(text) = send { socket.send(Message::text(text)).unwrap(); }
        serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap()
    };
    let ServerMessage::Welcome { encounters } = next(None) else { panic!() };
    assert_eq!(encounters.len(), Content::fantasy().encounters.len());
    assert!(matches!(next(Some("nonsense")), ServerMessage::Refused { .. }));
    assert!(matches!(next(Some(r#"{"Bonus":{"target":"x"}}"#)), ServerMessage::Refused { .. }), "no fight yet");
    let mut message = next(Some(r#"{"StartFight":{"encounter":"toll-gang"}}"#));
    loop {
        let ServerMessage::Step { events, view } = message else { panic!("{message:?}") };
        if view.outcome != Outcome::Ongoing { assert!(matches!(events.last(), Some(Event::Ended { .. }))); break; }
        message = match view.turn { Some(_) => next(Some(&serde_json::to_string(&first_attack(&view)).unwrap())), None => next(None) };
    }
}

#[test]
fn the_new_combat_keeps_its_secrets() {
    let mut s = Session::new(None);
    let mut out = s.handle_with(ClientMessage::StartArena, 11).unwrap();
    let json = serde_json::to_string(&out).unwrap();
    for secret in ["\"weak\":\"", "Parry", "Duck", "ready\":true,\"", "rng"] { assert!(!json.contains(secret), "{secret} leaked"); }
    for _ in 0..400 {
        let Some(ServerMessage::Arena { view, .. }) = out.last() else { panic!("{out:?}") };
        if view.won.is_some() { return; }
        let command = if view.pending.is_some() { rules::tactics::Command::React { hero: None } } else {
            let t = view.turn.as_ref().expect("the player's move");
            t.skills.iter().find_map(|s| s.forecasts.first().map(|f| rules::tactics::Command::Skill { id: s.skill.id.clone(), target: f.target.clone() })).unwrap_or(rules::tactics::Command::Brace)
        };
        out = s.handle_with(ClientMessage::Arena(command), 0).unwrap();
    }
    panic!("the fight never ended");
}
