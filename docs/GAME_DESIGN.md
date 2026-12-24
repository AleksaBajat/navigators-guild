# Party RPG - Game Design Plan

Working title. Version 0.24.

Labels: **[decided]** came from Aleksa. **[proposed]** is a suggested default, free to change.

## 1. The game in one paragraph

A virtual tabletop RPG for 1-4 players. You run a party through short **episodes** made of events: choices, dice checks and fights. What happens in an episode changes your characters permanently, and they carry those changes into the next one.

## 2. Pillars

Use these to settle arguments. If a feature serves none of them, cut it.

1. **Nobody sits idle.** Outside fights everyone chooses at once. In fights, turns are quick and can be planned ahead.
2. **Stakes are visible.** Players see their dice, their damage range and the price before choosing. The exceptions are in fights: what a creature reacts to must be discovered, and what it does next is never shown.
3. **Characters carry scars.** Growth comes from what happened, not only from XP.
4. **Few rolls, big rolls.** The game rolls the small stuff; important rolls get a moment on screen.

## 3. Modes

| Mode | Screens | Status |
|---|---|---|
| Solo | One PC, you control the whole party | [decided] |
| Remote (Discord) | Each player on their own PC | [decided] |
| Couch party | Shared screen + phones as controllers | [decided] |

- Squad size is 2, 3 or 4 players. [decided]
- The party always has 4 characters. [decided] This way fights need balancing only once.
- In multiplayer, each player brings one character and **bots** fill the empty seats: [decided]
  - 2 players + 2 bots
  - 3 players + 1 bot
  - 4 players, no bots
- In solo, you control all 4 characters yourself. [decided]

**How bots work** [proposed]

- They are hired companions supplied by the game, set to the episode level. They are not saved characters.
- In fights they pick their own ability from a simple personality (cautious, aggressive, protective) and act on their own turn. They only use what the party already knows.
- In checks, players can send a bot to try.
- They never vote, take loot or have secret goals. The players make the story decisions.
- If a player disconnects, a bot plays their character until they return.


## 4. The loop

**Episode:** pick party -> event -> consequences -> next event -> ... -> finale -> evolve

**One event:**

1. The scene appears on the table view.
2. Players secretly pick an action, with a timer in multiplayer and none in solo.
3. Picks are revealed together.
4. Dice are rolled.
5. Consequences land: HP, loot, marks, story flags.

**Length: about 1 hour.** [decided] An episode has few fights, and each one matters. [decided]

| Part | Time [proposed] |
|---|---|
| Opening | 5 min |
| 3 events | 15 min |
| Small fight | 7 min |
| 3 events | 15 min |
| Boss fight | 12 min |
| Ending, rewards and marks | 6 min |

- Two fights per episode, and never two in a row. Choices can make a fight easier, harder or avoid it completely. [proposed]
- The first prototype stays at about 20 minutes.

### Narrator

- Scenes are spoken by a narrator, using ElevenLabs text-to-speech, so players listen instead of read. [decided]
- Each world has its own narrator voice. [proposed]
- A scene is at most 30 words, about 12 seconds of speech. Speech is slower than reading, so length matters even more. [proposed]
- Choices appear on screen while the narrator speaks, and players can skip. [proposed]
- Subtitles are always available. [proposed]
- **Private information is never spoken:** secret goals and creature knowledge stay on the player's own screen. [proposed]
- Written lines are generated once and saved as audio files. Only lines that change, such as ones with character names, are generated during play, and those are saved too. [proposed]
- If audio fails, the game continues with text. [proposed]

## 5. Characters

Each character has a **race** [decided], six attributes, HP, one ability and a list of marks.

**Attributes:** the six from D&D and Baldur's Gate, from 0 to +5. [decided]

| Attribute | In fights [proposed] | In events [proposed] |
|---|---|---|
| Strength | Heavy weapons | Break, lift, push |
| Dexterity | Quick weapons, defense, initiative | Sneak, dodge traps |
| Constitution | HP, breath attacks | Resist poison, cold, exhaustion |
| Intelligence | Spells | Know, remember, work things out |
| Wisdom | Healing, Study | Notice, sense lies, read people |
| Charisma | Inspire allies | Persuade, bluff, threaten |

**An attribute depends on how you attack, never on the damage type.** [decided] A fire spell and a frost spell both use Intelligence. The type only matters for what a creature is weak to.

**Starter races** [proposed]: +1 to one stat, plus one ability usable once per episode.

| Race | Bonus | Ability |
|---|---|---|
| Human | Any stat | **Second Try** - reroll one failed check |
| Dwarf | Constitution | **Hold the Line** - take the next attack aimed at one ally |
| Elf | Intelligence | **Foresight** - see the hidden outcome of one option |
| Goblin | Dexterity | **Slip Away** - avoid one trap, or the next attack that hits you |

No classes in the first version. Race plus marks should give enough identity.

### Evolution: marks

A mark is a permanent trait earned from an event. Most have an upside and a downside. [proposed]

| Mark | Earned by | Upside | Downside |
|---|---|---|---|
| Burned | Dropping to 0 HP from fire | Half damage from fire | -2 on checks near fire |
| Oathbreaker | Betraying a promise | +2 to deceive | -2 to persuade |
| Trap-Scarred | Failing two trap checks | +2 to spot traps | -1 max HP |

- At most 3 active marks. A fourth means choosing which one to replace.

### Saved characters

- The server stores every character and is the only source of truth. [decided]
- Players always continue with the same characters, with the same or different friends. [decided]
- **No permanent death.** [decided] Danger comes from losing loot, gaining marks and changing the story.
- A character belongs to one player and can be used in both solo and multiplayer. [proposed]

### Levels

- Levels run from 1 to 10. Characters start with 6 attribute points plus the race bonus, and each level adds 1 point to a stat they used. [proposed]
- Every episode has a level. Characters above it are **adjusted down** for that episode only, so it is fun for everyone. [decided]
- Characters below it are adjusted up the same way, so new friends can join any group. [decided]

How the adjustment works: [proposed]

| Adjusted to the episode level | Never changes |
|---|---|
| Stats, HP, item strength | Race, ability, marks, appearance, story |

- Stats shrink or grow in proportion, so a strong character is still the strong one.
- Adjusted characters earn full progress, so helping lower-level friends is never a waste.
- The saved character is never modified by the adjustment.

### Items and inventory

- Every character has their own inventory. Items belong to the character and travel with them between episodes and worlds. [decided]
- Players choose what to equip. [decided] They can change it between events, but not during a fight. [proposed]
- Stats and items add up: a strong hero with a strong weapon is even stronger. [decided]
- Items scale with levels, like the character does. [decided]

**Items are not just numbers.** [decided] There is no "equip best" button, because there should be no single best item. The right one depends on the character, their marks, the party and the world.

- **Every item is distinct.** [decided] No plain "Iron Sword", no filler drops, no "+1" versions of the same thing.
- Every item, starting gear included, has a name, one line of flavor and one effect that changes **how you play**. [proposed]
- One effect per item, short enough to read in five seconds. [proposed]
- Items are designed by hand, not generated from random bonuses. [proposed]
- Empty slots are normal. A new character starts with only a weapon, and filling a slot is an event. [proposed]
- The test for a new item: can two players reasonably disagree about whether to wear it? If not, redesign it. [proposed]

Examples: [proposed]

| Item | Slot | Effect |
|---|---|---|
| Gambler's Axe | Main hand | Double damage on an even hit roll, half on an odd one |
| Martyr's Plate | Body armor | When you Guard, you take all of the ally's damage and heal them for 2 |
| Boots of Regret | Boots | Once per episode, change your choice after everyone's picks are revealed |
| Ember Ring | Ring | Your Blade attacks become Fire, but each one burns you for 1. Great for a character with the Burned mark |

**Equipment slots,** in the style of Path of Exile [decided]

| Slot | Mainly gives [proposed] |
|---|---|
| Main hand | Damage |
| Off hand | Shield, second weapon or magic focus. A two-handed weapon fills both hands |
| Helmet, body armor, gloves, boots | Less damage taken, plus the item's effect |
| Belt | HP, plus the item's effect |
| Amulet, ring, ring | Special effects and small stat bonuses |
| 4 potion slots | Single-use items, usable during an episode |

**Inventory** [decided]

- An item is an item: each takes one space, whatever it is. No shapes, no sizes, no rearranging.
- Drag and drop to equip. Dropping onto a filled slot swaps the two items.

**Inventory details** [proposed]

- On phones, tap an item and then "Equip", because dragging on a small screen is awkward.
- No space limit, with sorting and filtering by slot.
- Selecting an item shows it side by side with the equipped one, effect first and numbers second. The game never says which is better.
- Drops are rare: about 2-3 items for the whole party per episode, so each one is worth arguing about.
- Stat bonuses from all gear together are limited to +2 per stat, so the dice keep mattering.

**How a hit works** [proposed]

- The stat decides **how often** you hit: d20 + stat against the enemy's defense.
- Weapon dice and stat together decide **how hard**, such as 1d8+3. The ability modifier and creature reaction in section 8 come after that. [decided]
- Each weapon has its own dice: 1d8 is wild, 2d3 is reliable. Each weapon level above 1 adds 1.
- A natural 20 is a critical hit: the damage dice are rolled twice.
- Each weapon uses one stat: an axe uses Strength, a dagger or bow Dexterity.
- Spells roll their own dice and add nothing. The attribute only helps them hit.
- Weapons do not improve the hit roll. Otherwise high-level heroes would never miss and the dice would stop mattering.

**Scaling an item** [proposed]

An item moves by the same number of levels as its owner, and never goes below level 1. Special effects always stay.

Example: a level 8 hero joins a level 2 episode, so everything moves down by 6.

| | Normally | In this episode |
|---|---|---|
| Strength | 5 | 3 |
| Axe (1d8), level 9 | 1d8+8 | level 3, 1d8+2 |
| Total damage | 1d8+13 (14-21) | 1d8+5 (6-13) |

The axe was one level better than its owner and still is, so good gear keeps its value.

**Keeping and losing items** [proposed]

- Items brought into an episode are never lost. Only loot found in a failed episode is.
- An item can be at most 2 levels above its owner.
- A favorite item can be upgraded, so nobody has to throw it away after levelling up.

### Starting numbers [proposed]

- HP = 16 + 2 x Constitution
- Defense = 10 + Dexterity

## 6. Dice

One rule for every check:

**d20 + stat + bonuses, compared with a difficulty number. Equal or higher succeeds.**

- Difficulty: easy 8, normal 12, hard 16.
- Natural 1 always fails and natural 20 always succeeds, so odds stay between 5% and 95%.
- The game shows **the dice, not a percentage**: "d20+3 to hit, 4-11 damage (1d8+3)". [decided]
- The difficulty number stays hidden. Players hear that 17 hit and 14 missed, and work out the rest. In events, a word gives a hint: easy, normal or hard. [proposed]
- New players see a one-screen summary of dice, attributes and discovery before their first game, and can reopen it any time. [decided]
- Failure must **change the situation**. "Nothing happens" is not allowed.

Traps are rolled automatically from stat + roll + ability. [decided] The player's decision comes earlier: who goes first, and how carefully.

## 7. Events

| Type | What players do | Example |
|---|---|---|
| Choice | Pick or vote on a path with known stakes | Safe road, or the short one through the swamp |
| Check | Choose who tries and how | Disarm it, jump it or trigger it on purpose |
| Dilemma | Decide who pays or who gains | One healing potion, two wounded |
| Fight | Pick an ability on your turn | See section 8 |

**Tied votes:** a dice roll-off decides, shown on the table view. [proposed]

**Randomness:** an episode has a fixed start and finale. The middle events are drawn from a pool, and their details (enemy, loot, difficulty) vary. [proposed]

**Story flags:** an event can remember something ("spared the bandit") that a later event reacts to. This is the cheapest way to make choices matter.

## 8. Fights

### Being tested: the new combat

Playtest result: the dice took over, turns were easy to miss, there were too many cards, and fights came down to odds. This version tries to fix that. If it is more fun, it replaces the rest of this section.

- **No dice on screen in fights.** Dice stay in story events.
- **Conditions only come from skills.** [decided] Off balance, distracted, shield up, furious and shaken are always caused by someone's action. They can stack and end after the owner's next turn. Nothing changes at random between rounds, apart from the turn order.
- **Spells cost charges.** [proposed] Ilvane has 3. Frost Bolt, Gust and Counterspell each use one. Weapon skills are free.
- **Enemy reactions are limited per fight:** Thug and Slinger 2, Hexer 1. The first fitting attack always draws one out.
- **Three situations.** [being tested] An attack is green (the target is exposed: always a full hit, half again as much damage), white (usually full, 22% weak) or red (75% weak). Several reasons do not add up, and good and bad ones cancel out. The number shown is what usually happens, with icons for the reasons. No grades and no percentages.
- **5% critical hit, 5% critical miss.** [decided] In every situation. A critical does double damage, a miss nothing. A hero at full health always survives one blow with 1 health.
- **Four places per side.** Every skill says where you must stand and whom it reaches. Skills push, pull and swap.
- **Reactions:** everyone has one per round. The fight stops and asks when a hero can react. Enemies react too, so a weak attack can bait out their reaction.
- **Big attacks build up for a turn** in plain sight. Moving the enemy, distracting it or breaking its balance interrupts them.
- **Concentration and saving throws.** [decided] A big spell needs concentration. Any damage forces a saving throw: 1d20 + will against 8 + damage. Failing breaks the spell. The player sees words ("may break Dark Ritual"), not the roll. A wound-up swing is not concentration, so damage alone does not stop it.
- **Two secrets per enemy kind,** its weakness and its reaction, instead of six reactions.
- **Three skills per hero,** plus Raise Shield and one free step per turn.

Measure for depth: bots that think should beat bots that only hit hard. This fight is now deliberately easier: 98% against 92%, while random play wins 2%. The boss should bring the gap back.

**Text and window show the same game.** [decided] Rules are tested in the text version. The window is only looked at when the window changes, with a few pictures.

**Look and sound:** the simple art style stays. [decided] Effort goes into movement, impact and sound instead: each damage type leaves its own mark, big hits freeze the picture for a moment. Sounds are free packs, not self-made. [decided]

**Camp:** [proposed] once per episode, between the small fight and the boss. It gives back spells and health, but the party cannot do everything: heal, recover spells, or prepare for the boss. Next to build is small fight, camp, boss as one run.

Planned next, if this works: starting with fists and Guard, places with their own rules and objects (a swamp, a chair in a bar), and items that do what skills cannot.

Rolls are automatic, but it should still feel like choosing. [decided] Fights work a bit like Pokemon: pick an ability, and its type is good or bad against the creature. [decided]

### Turns

1. At the start of a fight, everyone rolls **d20 + Dexterity**, monsters included. That order is shown and stays for the whole fight. [decided]
2. On your turn you get **one bonus action** [decided] and then **one action**: an ability, **Guard** or **Study**. Each plays out right away.
3. On an enemy's turn, it acts by itself.

The rules are the same in solo and multiplayer. [decided]

Anything that lasts, such as Guard, Shield Wall or Smoke, holds **until your own next turn**. So when you act in the order matters.

**Keeping multiplayer fast:** [proposed] you can pick your action before your turn comes, each turn has a short timer, and everyone sees the same rolls.

**Enemies do not show their next move.** [decided] They pick a move and a target at random when they act, as in Darkest Dungeon. Moves can be more or less likely. The one thing players can control is a taunt, which makes the target certain.

| Action | Effect [proposed] |
|---|---|
| Ability | Attack or support move with a type and a modifier |
| Guard | Half damage taken, and protect one ally, until your next turn |
| Study | Wisdom check. Success reveals one unknown reaction of the creature |

### Abilities

- An ability has a type, a stat and a modifier. [decided]
- A character brings 4 abilities into an episode, chosen from all they have learned. One always comes from their weapon. [proposed]
- Some abilities hit every enemy, with a separate roll for each. [proposed]
- Race abilities are separate and stay once per episode. [proposed]
- Weapon damage = (weapon dice + attribute + ability modifier) x creature reaction. Spell damage = spell dice x creature reaction. [proposed]

Types: Blade, Blunt, Fire, Frost, Lightning, Spirit. A new world may add one. [proposed]

### Openings: bonus actions and teamwork [decided]

A bonus action is a check that tries to open an enemy up. The next **friend** who hits it with a single-target attack rolls **double damage dice**. You cannot use your own opening, so it only works together.

| Hero | Bonus action [proposed] | Check |
|---|---|---|
| Brunna | Shove | Strength |
| Skib | Dirty Trick | Dexterity |
| Ilvane | Find the Gap | Wisdom |
| Tomas | Insult | Charisma |

- An opening ends when it is used, or on the next turn of the hero who made it. A miss does not waste it. [proposed]
- Enemies differ in what opens them. A troll is hard to shove but easy to insult. The numbers stay hidden. [proposed]
- A natural 1 backfires: the enemy goes after you. [proposed]
- Later, drinking a potion is also a bonus action. [proposed]

### Creature reactions

| Reaction | Damage [proposed] |
|---|---|
| Weak | x2 |
| Normal | x1 |
| Resistant | x0.5 |
| Immune | 0 |

### Stat blocks

Every monster is defined by a stat block. [decided] It is pure data, so adding a monster needs no new rules. Example: [proposed]

**Bridge Troll**, level 1

| Part | Value |
|---|---|
| HP / Defense / To hit / Initiative | 66 / 12 / +5 / -1 |
| Weak | Fire, Spirit |
| Resistant | Blunt, Frost |
| Immune | Lightning |
| Moves | Smash (2d6+5 to one hero) or Sweep (2d4+3 to everyone), equally likely |
| Trait | Heals 9 HP at the start of its turn, unless Fire hit it since its last turn |
| Clue in the description | "Its wet hide smokes where the campfire sparks landed" |

**Rule for bosses:** trying things out must pay off. The simulator checks this. Against the Bridge Troll, simple bots win about 36% if they never experiment, 77% if they are curious and 89% if they already know it. Without teamwork, curious bots win 69%.

### Groups

A fight can have several enemies. [decided] Each has its own HP, moves and target, and groups mix roles so there is a question of who to beat first. [proposed]

**The Toll Gang:** two Bandit Thugs (32 HP) and a fast but fragile Bandit Hexer (22 HP), who makes the thugs' next attack deal 6 more damage.

### Knowledge

- Reactions are hidden until someone discovers them. [decided]
- When one character discovers a reaction, **the whole party learns it**. [decided]
- Knowledge is saved with the character forever. [proposed]
- Unknown reactions show as "?", known ones show their result next to the ability. [proposed]
- Any attempt teaches, even a missed attack, so bad luck never hides the answer. [proposed]
- Whoever discovers something new gets +1 to hit on their next attack, so a failed experiment is not a wasted turn. It stays small, so knowing a creature is always better than not knowing it. [proposed]
- Knowledge is private until used. [decided] If only some players know a creature, only their screens show it. They can tell the others, or let them find out.
- In solo, you see what any of your 4 characters know. [proposed]
- Knowledge connects: creatures belong to families. Knowing that one troll fears fire marks other trolls as "probably". [proposed]
- Families can have exceptions, always with a visible clue. [proposed]

Knowledge is stored as simple facts: character, creature, type, reaction. The graph is built from those facts plus the creature families.

### Length and defeat [proposed]

- Target length is about 5 rounds against a known boss and 7 against an unknown one. Smaller fights should take 3-4.
- At 0 HP a character is downed, not dead. If anyone is standing at the end, the downed characters recover with 1 HP and may gain a mark.
- If the whole party goes down, the episode ends early. Characters survive and keep their marks and knowledge, but lose the loot from that episode.

## 9. Cooperation or conflict

Cooperative, with small secret goals. [decided]

- The party wins or loses the episode together.
- Each player also gets one small secret goal, such as "finish with the most gold" or "never be downed".
- Goals create tension but never reward making the party fail.
- Goals belong to the player, not the character.
- Solo play has no secret goals. It uses **character wishes** instead: each of the 4 characters openly wants something, they conflict, and a fulfilled wish earns that character a small bonus. [decided]
- Multiplayer rooms can switch them off. [proposed]

## 10. Worlds

The game is a set of many worlds, each with its own flavor, and it can keep growing. [decided] The party travels between them, and each episode takes place in one world.

**Same everywhere (the rules):** stats, dice, reactions, knowledge, marks, event types.

**Different per world (the content):** [proposed]

| Part | Example: a classic fantasy world | Example: a drowned clockwork city |
|---|---|---|
| Tone | Adventurous, a bit funny | Eerie, melancholic |
| Races | Human, Dwarf, Elf, Goblin | Diver, Automaton |
| Enemies and events | Bandits, trolls, toll bridges | Rusted guards, flooded vaults |
| Marks | Burned, Oathbreaker | Waterlogged, Rewound |
| One world rule | None, this is the baseline | The water rises each event; slow choices cost you |

- **The world rule is what makes a world feel different to play,** not only to look at. One rule per world, no more.
- Characters keep their race, marks and stats when they travel, so an Automaton can end up at a toll bridge.
- A world is data, not code. Adding one should not require changing the rules, except for its world rule.
- All worlds and names are original.
- **Build one world first.** The second world comes after the prototype is fun, and proves that the split works.

### Making enough content [decided]

1. **Events are built from parts:** situation + person + complication. 20 + 10 + 10 parts give 2,000 combinations.
2. **Characters change events:** marks, items and secret goals make the same event play differently.
3. **An LLM drafts, a person chooses.** Drafts are data files, checked for mistakes and simulated for fairness. No live LLM storytelling at first.
4. **Player-made worlds** come later, once there are players.

Items stay handmade, about 20-30 per world. Everything that can be data is data, from the first version.

### World items and replaying

- Some items can only be found in one world. [decided]
- Episodes can be replayed as often as players like. [decided]

How replaying stays fun: [proposed]

- **Choices decide the item, not only luck.** Sparing the bandit chief earns one item, robbing him another. You cannot get both in one run.
- **Different runs differ:** the middle events are drawn from a pool, so a replay is not the same episode again.
- **No duplicates.** An item the character already owns is not offered again, so every run can bring something new.
- **Collection page per world:** items not yet found show as a silhouette with a hint, such as "The chief remembers kindness".
- **Level adjustment keeps old episodes challenging,** so returning to an early world is never a walkover.
- A world item keeps working in every other world.

## 11. First prototype: "The Toll Bridge"

Set in the classic fantasy world. About 20 minutes, 6 events, no progression between episodes.

| # | Type | Event |
|---|---|---|
| 1 | Choice | A bandit demands a toll: pay, bluff or refuse |
| 2 | Check | The bridge is trapped: choose who crosses first |
| 3 | Dilemma | A chest holds one great item: who takes it? |
| 4 | Choice | A wounded traveller: help and lose supplies, or walk on |
| 5 | Fight | The bandit chief and his Bridge Troll. Easier or harder depending on event 1 |
| 6 | Choice | The chief surrenders: spare, rob or hand over |

If event 4's traveller was helped, they join the fight in event 5.

**It works if:**

- People talk and argue before locking in choices.
- Nobody waits more than about 20 seconds with nothing to do.
- Players can name one choice that mattered.
- Someone asks to play again.

**Items in the prototype:** four starting weapons, and the Gambler's Axe in the chest in event 3. [proposed]

| Weapon | Stat | Effect |
|---|---|---|
| Grudgehammer (Dwarf) | Strength | +2 damage against whoever hit you last |
| Borrowed Knife (Goblin) | Dexterity | +3 damage if you were not hurt since your last turn |
| Patient Bow (Elf) | Dexterity | Guard on one turn, and your shot on the next cannot miss |
| Loud Sword (Human) | Strength | On a hit, you may make the enemy target you next |

**Abilities in the prototype:** 3 per character instead of 4. [proposed]

| Character | Weapon | Second | Third |
|---|---|---|---|
| Dwarf | Hammer Blow (Blunt) | Forge Breath (Fire, hits every enemy) | Shield Wall: takes hits for all allies at a quarter of the damage, then rests a turn |
| Goblin | Backstab (Blade) | Stolen Wand (Lightning) | Smoke: one enemy has -4 to hit |
| Elf | Aimed Shot (Blade) | Frost Bolt (Frost) | Mend: heal an ally for 1d6 + Wisdom |
| Human | Bold Swing (Blade) | Rebuke (Spirit) | Rally: allies add his Charisma to hit on their next attack |

The troll is the discovery test: the Goblin's Lightning does nothing, and the Dwarf's Fire stops its healing.

**Not in the prototype:** narrator voice, accounts, saved characters, levels, marks, inventory management, shops, maps, art beyond simple placeholders, an episode editor.

### Technology and look

- Written in Rust, without a game engine or editor. The client draws with macroquad. [decided]
- A server decides every fact: dice, damage and turns. The client only shows them and sends choices. [decided]
- The look: tabletop miniatures on wooden bases, drawn by code. [proposed]
- **One character model for everyone.** [decided] Every race is the same skeleton with other proportions. Items attach to its hands, head, body and back, and are visibly used.
- The weapon's grip picks the animation (swing, stab, two-handed, bow, staff), so one animation works for every race and every weapon of that kind.
- **How an item looks is separate from what it does.** [decided] A cosmetic changes the look and never the strength, so skins are worth having and stay fair.

## 12. Build order

1. Rules as pure code: checks, events, fights, no screens
2. "The Toll Bridge" playable solo in the browser
3. Rooms and bots, so friends can join from their own PCs -> **first real playtest**
4. Phone and shared-screen layout, and the narrator voice
5. Saved characters, inventory, marks, levels and a second episode
6. A second world

## 13. Open questions

None blocking the prototype. Numbers get tuned in playtests.
