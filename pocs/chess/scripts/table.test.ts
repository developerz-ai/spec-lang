// The page's side of the table: what a player clicks through, without a browser.

import { expect, test } from "bun:test";
import { Table } from "./table.ts";

const play = (table: Table, ...moves: string[]) => moves.map((m) => table.play(m));

test("the opening is there to be played", () => {
  const view = new Table().view();
  expect(view.men.size).toBe(32);
  expect([view.men.get("e1"), view.men.get("e8")]).toEqual(["K", "k"]);
  expect(view.choices.filter((c) => c.from === "e2").map((c) => c.to)).toEqual(["e3", "e4"]);
  expect(view.sentence).toBe("white to move");
});

test("a move shows on the board, in the score and as the last one", () => {
  const table = new Table();
  expect(play(table, "e2e4", "Nf6")).toEqual([null, null]);
  const view = table.view();
  expect(view.men.get("e4")).toBe("P");
  expect(view.last).toEqual(["g8", "f6"]);
  expect(view.score).toEqual([
    { side: "White", number: "1", said: "e4" },
    { side: "Black", number: "1", said: "Nf6" },
  ]);
});

test("a refusal has the program's name for it and changes nothing", () => {
  const table = new Table();
  expect(table.play("e2e5")).toBe("Illegal");
  expect(table.back()).toBe("NothingToTakeBack");
  expect(table.claim()).toBe("NothingToClaim");
  expect(table.start("8/8/8/8/8/8/8/8 w - - 0 1")).toBe("NotLawful");
  expect(table.start("chess")).toBe("NotAPosition");
  expect(table.view()).toEqual(new Table().view());
});

test("a pawn that comes through is four choices", () => {
  const table = new Table();
  expect(table.start("4k3/P7/8/8/8/8/8/4K3 w - - 0 1")).toBeNull();
  const choices = table.view().choices.filter((c) => c.from === "a7");
  expect(choices.map((c) => c.officer)).toEqual(["n", "b", "r", "q"]);
});

test("after mate there is nothing to play, and a move taken back opens the game again", () => {
  const table = new Table();
  play(table, "f3", "e5", "g4", "Qh4#");
  expect(table.view()).toMatchObject({ over: true, choices: [], sentence: "checkmate, black wins" });
  expect(table.play("a3")).toBe("GameOver");
  expect(table.back()).toBeNull();
  expect(table.view().over).toBe(false);
});

test("a third repetition can be claimed, and only then", () => {
  const table = new Table();
  play(table, "Nf3", "Nf6", "Ng1", "Ng8", "Nf3", "Nf6", "Ng1");
  expect(table.view().claimable).toBe(false);
  play(table, "Ng8");
  expect(table.view().claimable).toBe(true);
  expect(table.claim()).toBeNull();
  expect(table.view().sentence).toBe("draw: the third time this position is on the board");
});
