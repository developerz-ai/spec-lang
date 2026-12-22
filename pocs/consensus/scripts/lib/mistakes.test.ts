import { expect, test } from "bun:test";
import { history, load, mistakes, plant } from "./mistakes.ts";
import { type Frame, frames } from "./replay.ts";

const right = await load();
const end = (all: Frame[]): string[] => all.at(-1)?.broken ?? [];

for (const m of mistakes) {
  test(`${m.name} breaks ${m.law}, and the program without it does not`, async () => {
    expect(end(frames(await load(plant(m)), history(m.name)))).toContain(m.law);
    expect(end(frames(right, history(m.name)))).toEqual([]);
  }, 60_000);
}

test("a history begins with the founders and names the message each move takes", () => {
  const all = frames(right, "TimeOut(1), arrivals: [0]\nLose(0)\n");
  expect(all.map((f) => [f.what, f.took])).toEqual([
    ["Three servers have founded a cluster, two more could join it", null],
    ["S1 hears from no leader and stands for election", null],
    ["Arrives: S1 to S2, term 1: vote for me, my log ends with entry 0 of term 0", 0],
    ["Lost: S1 to S3, term 1: vote for me, my log ends with entry 0 of term 0", 0],
  ]);
  expect(all.at(-1)?.world.net).toEqual([{ from: 2, to: 1, term: 1, says: "you have my vote" }]);
  expect(all.at(-1)?.world.servers[1]).toMatchObject({ no: 2, role: "Follower", term: 1, vote: 1, committed: 1 });
});

test("a move that changes nothing is no step", () => {
  expect(frames(right, "Beat(1)\nLose(3)\nRestart(4)\n")).toHaveLength(1);
});
