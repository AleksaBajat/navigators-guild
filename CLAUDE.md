# Party RPG

A virtual tabletop party RPG in Rust. Read `README.md` (how to run, folders) and `docs/GAME_DESIGN.md` (all design decisions, marked [decided], [proposed] or [being tested]) before changing anything.

## How to work with Aleksa
- Short, simple answers. Small steps he can playtest soon. Talk a design idea through briefly before building it.
- Do not start a long check without need. He dislikes waiting without knowing why.
- He judges by playing. After a change, say what to try and ask one or two concrete questions.
- Challenge ideas honestly, with the reason.

## Checking changes
- Rules and content: `cargo test --workspace`, then play it as text: `cargo run -p cli -- --seed 5 --moves "stab thug a"`. No window needed.
- Balance: `cargo run --release -p rules --example tactics 200`. A bot that thinks ahead should clearly beat one that only hits hard.
- Timing on screen: `PARTY_TIMELINE=1` prints every popup with its time. No pictures.
- Pictures (`--shots`) only when the look of the window changes, and then one or two.

## Decisions that are easy to break
- No game engine or editor. Rust and macroquad only.
- The server decides everything. The client only draws and sends what the player chose. Hidden facts (weaknesses, reactions) never reach the client before they are discovered.
- The window and the text version show the same facts. Shared wording lives in `server/src/arena.rs`.
- No random states: a condition always comes from a skill.
- No dice, percentages or grades on screen in fights. The damage number is green, white or red, with icons for the reasons.
- 5% critical hit and 5% critical miss, in every situation.
- Enemies do not announce normal moves. Only big attacks build up in plain sight.
- No "equip best" button. Items should feel distinct, not just have bigger numbers.
- The simple art style stays.

## Where things stand
The new combat (`rules/src/tactics.rs`, `content/fantasy/tactics.json`, `server/src/arena.rs`, `client/src/arena.rs`) is being tested until it is fun. The old fights (`fight.rs`, `battle.rs`) are only there to compare. `src/`, `test/` and `package.json` are the first TypeScript version and can go once he agrees.

- Just changed, not yet played: reactions, misses and criticals show at the moment of impact.
- Known problem: this fight is too easy. Hitting hard wins about as often as thinking ahead.
- Ideas he has not decided on: a strong spell Ilvane has to concentrate on, saving throws against pushes, a reckless attack, tougher enemies.
- Next big step: small fight, camp, boss as one run. Spells come back at camp.
- Later: start simple with fists and guard, places with objects to use, items that do what skills cannot, story events, friends in one fight, narrator voice.
- There is no git repository yet. Set one up first.
