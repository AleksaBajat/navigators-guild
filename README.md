# Party RPG

Early prototype: single fights against a server that decides everything. The full plan is in [docs/GAME_DESIGN.md](docs/GAME_DESIGN.md).

## The game (Rust)

1. Install Rust from https://rustup.rs. On Windows it also offers to install Microsoft's C++ build tools: say yes.
2. In this folder, run `cargo run`. The first start takes a few minutes, later ones take seconds.

The big card in the menu is the new combat, the small ones are the old rules.

Pick a card at the bottom (or press 1-7), then click a target. Right click or Esc goes back. Hover over a card to see what it does.

```
cargo run                                              play solo, with a private server on this computer
cargo run -p cli                                       play the new combat as text
cargo run -p cli -- --seed 5 --moves "stab thug a"     play these moves, show the result and stop (; between moves)
cargo run -- --seed 5 --moves "stab thug a" --shots pictures
                                                       the same moves in the window, saved as a few pictures
cargo run -p server                                    host a server on port 7777
cargo run -- --join 192.168.1.5:7777                   play on someone's server (each player has their own fight for now)
cargo test --workspace                                 run the tests
cargo run --release -p rules --example simulate        win rates over thousands of fights, old rules
cargo run --release -p rules --example tactics         does thinking beat hitting hard? new combat
```

The small marks above an enemy show what your party knows, one per damage type:
`?` unknown, `~` a guess from a relative, arrow = weak, dash = resists, cross = immune, dot = normal.

In the text version, `look hexer` or `look stab` shows what the window shows when the mouse is over it.
With `--shots`, a last move like `look hexer` takes a picture of that tooltip.

## Sound

`client/assets/sounds/README.md` says how to change them. M turns sound on and off.

On Linux, sound needs `libasound2-dev`. Without it, build with `cargo run --no-default-features`.

## Working on the game

- **Rules and content:** check with `cargo test --workspace` and the text version. No window needed.
- **The window:** take pictures with `--shots`. The same seed and moves give the same fight as in the text version. A last move without a target (`--moves "stab"`) shows the card picked up. `--step 0.1` takes a picture every 0.1 seconds of that move. For timing, text is quicker: set the environment variable `PARTY_TIMELINE=1` and every text that pops up is printed with its time. `--screen menu` and `--screen wardrobe` show those screens.

## The old terminal version

Needs [Node.js](https://nodejs.org) 22.18 or newer. Playing needs no install step.

```
node src/cli/play.ts                      pick a fight and play
node src/cli/play.ts --fight toll-gang    start a certain fight right away
node src/cli/play.ts --forget                  erase what your party has learned
node src/cli/play.ts --seed 5                  the same dice every time
node src/cli/simulate.ts                  play thousands of fights and show win rates
```

For development: `npm install`, then `npm test` and `npm run typecheck`.

## Where things are

| Folder | What |
|---|---|
| `content/fantasy/` | Heroes, weapons, abilities, monsters and fights, as data |
| `rules/` | The rules in Rust. No screens and no network |
| `server/` | Decides every fact and sends each player only what they may see |
| `cli/` | The new combat as text. Same server messages as the window, so the same facts and moves |
| `client/` | The window: battle, character model, wardrobe. Decides nothing |
| `src/`, `test/`, `package.json`, `tsconfig.json` | The old terminal version. Can be deleted once you are happy with the new one |
| `saves/` | What your party knows (created when you play) |

## Adding a monster

Copy an entry in `content/fantasy/monsters.json` and change it. Add it to a fight in `encounters.json`, then run the simulator to see if it is fair. Give it a look in `figures.json`.
Types missing from `reactions` are normal.
