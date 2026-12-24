import { heroDefense, maxHp } from "../rules/fight.ts";
import { STATS, type Content } from "../rules/types.ts";

/** One screen for new players. Hero numbers come from the content, so they are never out of date. */
export function howToPlay(content: Content, bold: (s: string) => string): string {
  const row = (cells: (string | number)[]) => `  ${cells.map((c, i) => String(c).padEnd(i === 0 ? 17 : 6)).join("")}`.trimEnd();
  return [
    bold("=== HOW TO PLAY ==="),
    "",
    bold("Dice"),
    "  d20 is a 20-sided die. 2d6+3 means: roll two 6-sided dice and add 3.",
    "",
    bold("Attacking"),
    "  1. Roll d20 + the attribute for that attack. Reach the enemy's defense and you hit.",
    "     Its defense is hidden, but you can work it out from what hits and misses.",
    "  2. On a hit, roll the damage dice. Weapons add your attribute, spells have bigger dice instead.",
    "  A rolled 20 always hits and doubles the damage dice. A rolled 1 always misses.",
    "",
    bold("Your turn"),
    "  One bonus action, then one action. The bonus action tries to open an enemy up.",
    "  The next friend who hits an OPEN enemy rolls double damage dice. You can't use your own opening.",
    "",
    bold("Turn order (initiative)"),
    "  When a fight starts, everyone rolls d20 + Dexterity, monsters included. Highest goes first.",
    "  The order stays the same for the whole fight.",
    "",
    bold("Attributes"),
    "  Strength      heavy weapons: hammer and sword",
    "  Dexterity     quick weapons: knife, bow and wand. Added to defense and initiative",
    "  Constitution  more HP, and Forge Breath",
    "  Intelligence  spells",
    "  Wisdom        healing, and Study",
    "  Charisma      inspiring allies, and Rebuke",
    "  The attribute depends on how you attack, never on the damage type.",
    "",
    bold("Your party"),
    row(["", ...STATS.map((s) => s.slice(0, 3).toUpperCase()), "HP", "Defense"]),
    ...Object.values(content.heroes).map((h) => row([`${h.name} (${h.race})`, ...STATS.map((s) => h.stats[s]), maxHp(h), heroDefense(h)])),
    "",
    bold("Discovery"),
    "  Every creature is weak to some damage types and resists others. \"?\" means nobody knows yet.",
    "  Try something and the whole party learns the answer for good, even if you miss.",
    "",
    "  weak = double damage, resistant = half, immune = none",
  ].join("\n");
}
