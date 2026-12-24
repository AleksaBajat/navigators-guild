//! The game window. `cargo run` plays solo, `cargo run -- --join 192.168.1.5:7777` uses someone's server.

mod arena;
mod battle;
mod fx;
mod icons;
mod looks;
mod net;
mod pose;
mod rig;
mod sound;
mod stage;
mod tip;
mod ui;
mod wardrobe;

use arena::Arena;
use battle::{Battle, Leave};
use looks::Figure;
use macroquad::prelude::*;
use net::Server;
use rig::{Character, FINE};
use server::protocol::{EncounterView, ServerMessage};
use sound::Sounds;
use stage::{base, Stage, H, W};
use ui::*;
use wardrobe::Wardrobe;

const HEROES: [&str; 4] = ["brunna", "skib", "ilvane", "tomas"];

enum Screen { Menu, Battle(Box<Battle>), Arena(Box<Arena>), Wardrobe, Broken(String) }

struct Game { server: Option<Server>, encounters: Vec<EncounterView>, figures: Vec<Figure>, wardrobe: Wardrobe, screen: Screen }

impl Game {
    fn new(server: Result<Server, String>) -> Game {
        let (looks, figures) = (looks::load(), looks::figures());
        let hero = |id: &str| (id.to_string(), Character::new(figures.iter().find(|f| f.id == id).unwrap_or_else(|| panic!("no figure for {id}")), &looks));
        let wardrobe = Wardrobe::new(looks.clone(), HEROES.map(hero).to_vec());
        let (server, screen) = match server { Ok(s) => (Some(s), Screen::Menu), Err(e) => (None, Screen::Broken(e)) };
        Game { server, encounters: vec![], figures, wardrobe, screen }
    }

    fn fight(&mut self, encounter: String) {
        self.screen = if encounter == "arena" { Screen::Arena(Box::new(Arena::new())) } else { Screen::Battle(Box::new(Battle::new(encounter))) };
    }

    /// Takes in news from the server and sends what the player chose.
    fn talk(&mut self, clock: f32) {
        if let (Screen::Arena(a), Some(server)) = (&mut self.screen, &self.server) { for m in a.take_outbox() { server.send(m); } }
        while let Some(server) = &self.server {
            match server.poll() {
                Ok(None) => break,
                Ok(Some(ServerMessage::Welcome { encounters })) => self.encounters = encounters,
                Ok(Some(message)) => match &mut self.screen {
                    Screen::Battle(b) => b.receive(message, &self.wardrobe.people, &self.figures, &self.wardrobe.looks, clock),
                    Screen::Arena(a) => a.receive(message, &self.wardrobe.people, &self.figures, &self.wardrobe.looks),
                    _ => {}
                },
                Err(e) => { self.screen = Screen::Broken(e); self.server = None; }
            }
        }
    }

    /// Draws one frame. Returns how far a heavy hit moves the picture.
    fn frame(&mut self, stage: &Stage, clock: f32, input: &Input) -> Vec2 {
        self.talk(clock);
        match &mut self.screen {
            Screen::Menu => self.menu(stage, clock, input),
            Screen::Wardrobe => if self.wardrobe.frame(stage, clock, input) { self.screen = Screen::Menu; },
            Screen::Broken(why) => stage.text(why, vec2(W / 2.0, H / 2.0), 24.0, BAD),
            Screen::Arena(a) => {
                let leave = a.frame(stage, clock, input);
                let knock = a.knock();
                match leave { arena::Leave::Stay => {} arena::Leave::Menu => self.screen = Screen::Menu, arena::Leave::Again => self.fight("arena".into()) }
                return knock;
            }
            Screen::Battle(b) => {
                let leave = b.frame(stage, clock, input);
                if let Some(server) = &self.server { for m in b.take_outbox() { server.send(m); } }
                let knock = b.knock(clock);
                match leave { Leave::Stay => {} Leave::Menu => self.screen = Screen::Menu, Leave::Again => { let id = b.encounter.clone(); self.fight(id); } }
                return knock;
            }
        }
        Vec2::ZERO
    }

    fn menu(&mut self, stage: &Stage, clock: f32, input: &Input) {
        stage.text("PARTY RPG", vec2(640.0, 90.0), 64.0, AMBER);
        let mut chosen = None;
        let new = EncounterView { id: "arena".into(), name: "New combat: The Toll Gang".into(), monsters: ["slinger", "hexer", "thug", "thug"].map(String::from).to_vec() };
        let card = |r: Rect, e: &EncounterView, scale: f32| {
            panel(r, input.over(r));
            for (n, m) in e.monsters.iter().enumerate() {
                let Some(figure) = self.figures.iter().find(|f| f.id == *m) else { continue };
                let at = vec2(r.center().x + (n as f32 - (e.monsters.len() - 1) as f32 / 2.0) * 100.0 * scale, r.y + r.h - 58.0);
                base(at, 0.9 * scale * figure.scale / 1.35, Color::from_hex(0x65503d));
                Character::new(figure, &self.wardrobe.looks).draw(at, figure.scale * scale, -1.0, clock, RIM, FINE);
            }
            stage.text(&e.name, vec2(r.center().x, r.y + r.h - 18.0), 24.0 * scale.max(0.8), PAPER);
            input.hit(r)
        };
        if card(Rect::new(390.0, 150.0, 500.0, 240.0), &new, 1.0) { chosen = Some(new.id.clone()); }
        for (i, e) in self.encounters.iter().enumerate() {
            let r = Rect::new(640.0 - self.encounters.len() as f32 * 115.0 + i as f32 * 230.0 + 5.0, 425.0, 220.0, 165.0);
            if card(r, e, 0.55) { chosen = Some(e.id.clone()); }
        }
        stage.text("The old rules, to compare", vec2(640.0, 410.0), 15.0, QUIET);
        if button(stage, Rect::new(540.0, 615.0, 200.0, 50.0), "Wardrobe", input) { self.screen = Screen::Wardrobe; }
        if let Some(id) = chosen { self.fight(id); }
    }
}

fn window() -> Conf {
    Conf { window_title: "Party RPG".into(), window_width: W as i32, window_height: H as i32, high_dpi: true, ..Default::default() }
}

#[macroquad::main(window)]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| args.iter().position(|a| a == flag).map(|i| args.get(i + 1).cloned().unwrap_or_default());
    // Only for the private server, which starts below. Nothing else runs yet, so changing the environment is safe.
    if let Some(seed) = value("--seed") { unsafe { std::env::set_var("PARTY_SEED", seed); } }
    let server = match value("--join") { Some(address) => Server::join(&address), None => Server::solo() };
    let stage = Stage::new();
    let mut game = Game::new(server);
    if let Some(folder) = value("--shots") { return shots(&stage, game, &folder, &value("--screen").unwrap_or("fight".into()), &value("--moves").unwrap_or_default(), value("--step").and_then(|s| s.parse().ok())).await; }
    let mut sounds = Sounds::load("client/assets/sounds").await;
    loop {
        let clock = get_time() as f32;
        let keys = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4, KeyCode::Key5, KeyCode::Key6, KeyCode::Key7];
        let input = Input {
            mouse: stage.mouse(), clicked: is_mouse_button_pressed(MouseButton::Left),
            back: is_mouse_button_pressed(MouseButton::Right) || is_key_pressed(KeyCode::Escape), key: keys.iter().position(|k| is_key_pressed(*k)),
        };
        stage.begin(clock);
        let knock = game.frame(&stage, clock, &input);
        stage.end(knock);
        if is_key_pressed(KeyCode::M) { sounds.muted = !sounds.muted; }
        if let Screen::Arena(a) = &mut game.screen { for (n, loud) in a.take_noises() { sounds.play(n, loud); } }
        next_frame().await;
    }
}

/// Takes a few pictures and closes. Plays the moves unseen, except the last: that one gets a picture whenever
/// something lands (or every `step` seconds, to check timing), and one when it is your turn again. The moves are the same as in the terminal version.
async fn shots(stage: &Stage, mut game: Game, folder: &str, screen: &str, moves: &str, step: Option<f32>) {
    std::fs::create_dir_all(folder).expect("a folder for the pictures");
    let nothing = Input { mouse: vec2(-100.0, -100.0), clicked: false, back: false, key: None };
    let mut clock = 0.0;
    let mut taken = 0;
    match screen { "menu" => {} "wardrobe" => game.screen = Screen::Wardrobe, _ => game.fight("arena".into()) }
    let moves = cli::moves(moves);
    // -1 is the start of the fight.
    for n in -1..moves.len() as i32 {
        if !matches!(game.screen, Screen::Arena(_)) { game.talk(clock); std::thread::sleep(std::time::Duration::from_millis(100)); game.talk(clock); break; }
        if n >= 0 && let Screen::Arena(a) = &mut game.screen && let Err(e) = a.type_move(&moves[n as usize]) { println!("Move {}: {e}", n + 1); std::process::exit(2); }
        let last = n + 1 == moves.len() as i32;
        let mut photo_at = None;
        loop {
            game.talk(clock);
            let Screen::Arena(a) = &mut game.screen else { println!("The fight stopped"); std::process::exit(2) };
            if !last { a.skip(); }
            a.advance(clock);
            if last && n >= 0 && let Some(step) = step { if photo_at.is_none() { photo_at = Some(clock + step); } } else if last && n >= 0 && a.take_beat() { photo_at = Some(clock + 0.08); }
            if a.waits() { break; }
            if a.quiet() { std::thread::sleep(std::time::Duration::from_millis(5)); } // the server answers in real time
            if photo_at.is_some_and(|t| clock >= t) && taken < if step.is_some() { 20 } else { 5 } { photo_at = None; photo(stage, &mut game, clock, &nothing, &format!("{folder}/{taken:02}-action.png")).await; taken += 1; }
            clock += 1.0 / 30.0;
        }
    }
    // Lets everyone step into place.
    for _ in 0..45 { clock += 1.0 / 30.0; if let Screen::Arena(a) = &mut game.screen { a.advance(clock); } }
    photo(stage, &mut game, clock, &nothing, &format!("{folder}/{taken:02}-now.png")).await;
    println!("{} pictures in {folder}", taken + 1);
}

async fn photo(stage: &Stage, game: &mut Game, clock: f32, input: &Input, path: &str) {
    stage.begin(clock);
    let knock = game.frame(stage, clock, input);
    stage.end(knock);
    get_screen_data().export_png(path);
    next_frame().await;
}
