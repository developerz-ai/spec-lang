// `bun test` is green when one of the paths it is given has tests, and says nothing of the others.
import { expect, test } from "bun:test";
import { treeFiles } from "../lib/files.ts";
import { LEGS } from "./legs.ts";

/** The folder and the words of each `bun test` in a command, without the options and what these take. */
function filters(command: string): { folder: string; word: string }[] {
  const folder = /\bcd ([\w/-]+) &&/.exec(command)?.[1] ?? "";
  return [...command.matchAll(/\bbun test\b([^&;)]*)/g)].flatMap(([, words = ""]) =>
    words
      .replace(/--(timeout|path-ignore-patterns) \S+/g, "")
      .split(" ")
      .filter((word) => word !== "" && !word.startsWith("--"))
      .map((word) => ({ folder, word })),
  );
}

test("the words behind a `bun test` are found", () => {
  expect(filters("cd scripts && bun install && bun test --parallel=4 --timeout 9 a/ b.ts")).toEqual([
    { folder: "scripts", word: "a/" },
    { folder: "scripts", word: "b.ts" },
  ]);
});

test("each path that a leg gives to `bun test` has tests", () => {
  const all = LEGS.flatMap((leg) => leg.run.flatMap(filters).map((filter) => ({ leg: leg.name, ...filter })));
  expect(all.length).toBeGreaterThan(2);
  const tests = treeFiles().filter((file) => file.endsWith(".test.ts"));
  expect(all.filter(({ folder, word }) => !tests.some((t) => t.startsWith(`${folder}/`) && t.includes(word)))).toEqual([]);
});
