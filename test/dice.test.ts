import assert from "node:assert/strict";
import { test } from "node:test";
import { chance, diceText, highest, lowest, parseDice, Rng, succeeds } from "../src/rules/dice.ts";

test("+5 against 12 is 70%, as in the design plan", () => assert.equal(chance(5, 12), 0.7));

test("natural 1 fails and natural 20 succeeds, whatever the bonus", () => {
  assert.equal(succeeds(1, 100, 5), false);
  assert.equal(succeeds(20, 0, 100), true);
  assert.equal(chance(100, 5), 0.95);
  assert.equal(chance(0, 100), 0.05);
});

test("the odds shown match the dice", () => {
  for (let bonus = -5; bonus <= 12; bonus++) for (let need = 5; need <= 25; need++) {
    let wins = 0;
    for (let r = 1; r <= 20; r++) if (succeeds(r, bonus, need)) wins++;
    assert.equal(chance(bonus, need), wins / 20, `bonus ${bonus}, need ${need}`);
  }
});

test("d20 is fair and repeatable", () => {
  const a = new Rng(7), b = new Rng(7), counts = new Array<number>(21).fill(0);
  for (let i = 0; i < 100_000; i++) { const r = a.d20(); assert.equal(r, b.d20()); counts[r]!++; }
  assert.equal(counts[0], 0);
  for (let f = 1; f <= 20; f++) assert.ok(Math.abs(counts[f]! - 5000) < 400, `face ${f}: ${counts[f]}`);
});

test("dice are read and written the D&D way", () => {
  for (const text of ["1d8", "2d6+3", "1d4-1"]) assert.equal(diceText(parseDice(text)), text);
  assert.deepEqual([lowest(parseDice("1d8+3")), highest(parseDice("1d8+3"))], [4, 11]);
  for (const bad of ["", "d8", "2d", "1d8 + 3", "0d6"]) assert.throws(() => parseDice(bad), /is not dice/);
});
