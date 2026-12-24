//! Play in the terminal.
//! `cargo run -p cli` asks for each move. With `--moves "sand hexer#3; shield"` it plays those, shows the result and stops.

use cli::*;
use server::{arena::ArenaView, protocol::*, session::Session};
use std::io::{BufRead, Write};

/// Sends a message, tells what happened and returns how things stand.
fn send(session: &mut Session, message: ClientMessage, seed: u32) -> Result<ArenaView, String> {
    let mut last = None;
    for answer in session.handle_with(message, seed)? {
        if let ServerMessage::Arena { events, view } = answer {
            for e in &events { println!("{}", tell(last.as_ref().unwrap_or(&view), e)); }
            last = Some(*view);
        }
    }
    last.ok_or("The server said nothing".into())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| args.iter().position(|a| a == flag).map(|i| args.get(i + 1).cloned().unwrap_or_default());
    let fail = |why: String| -> ! { println!("{why}"); std::process::exit(2) };
    let seed = match value("--seed") { Some(s) => s.parse().unwrap_or_else(|_| fail("--seed needs a number".into())), None => server::session::new_seed() };
    println!("Seed {seed}");
    let mut session = Session::new(None);
    let mut view = send(&mut session, ClientMessage::StartArena, seed).unwrap_or_else(|e| fail(e));
    if let Some(list) = value("--moves") {
        for (i, m) in moves(&list).iter().enumerate() {
            println!("\n> {m}");
            if let Some(what) = m.strip_prefix("look ") { println!("{}", look(&view, what).unwrap_or_else(|e| fail(e))); continue; }
            view = parse(&view, m).and_then(|c| send(&mut session, ClientMessage::Arena(c), seed)).unwrap_or_else(|e| { println!("{}", show(&view)); fail(format!("Move {}: {e}", i + 1)) });
        }
        println!("{}", show(&view));
        return;
    }
    let mut lines = std::io::stdin().lock().lines();
    while view.won.is_none() {
        print!("{}\n> ", show(&view));
        let _ = std::io::stdout().flush();
        let Some(Ok(line)) = lines.next() else { return };
        if line.trim() == "quit" { return; }
        if let Some(what) = line.trim().strip_prefix("look ") { println!("{}", look(&view, what).unwrap_or_else(|e| e)); continue; }
        match parse(&view, &line).and_then(|c| send(&mut session, ClientMessage::Arena(c), seed)) { Ok(v) => view = v, Err(e) => println!("{e}") }
    }
}
