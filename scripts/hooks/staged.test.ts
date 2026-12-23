import { expect, it } from "bun:test";
import { asks } from "./staged.ts";

it("each tool gets the staged files it reads, and Biome those of its folder", () => {
  const there = [
    "scripts/biome.json",
    "scripts/node_modules/.bin/biome",
    "play/biome.json",
    "play/node_modules/.bin/biome",
    "editors/biome.json",
  ];
  const has = (path: string) => there.includes(path);
  const files = [
    "src/crates/ir/src/lib.rs",
    "bin/check",
    "pocs/chess/bin/chess",
    "scripts/release/install.sh",
    "scripts/pr/run.ts",
    "play/src/page/page.ts",
    "editors/test/a.ts", // its Biome is not installed
    "pocs/chess/gen/bun/src/a.ts",
    "libs/web/vocab.slg",
    "src/golden/x/a.slg", // whose marks belong to a line
    "README.md",
  ];
  const all = asks(files, has, "/t/spec-lang");
  expect(
    all.map(({ what, command, cwd }) => [
      what,
      cwd,
      command.filter((a) => /\.|^bin|chess$/.test(a)).slice(what.startsWith("biome") ? 1 : 0),
    ]),
  ).toEqual([
    ["rustfmt", undefined, ["src/crates/ir/src/lib.rs"]],
    ["shellcheck", undefined, ["bin/check", "pocs/chess/bin/chess", "scripts/release/install.sh"]],
    ["biome in scripts", "scripts", ["pr/run.ts"]],
    ["biome in play", "play", ["src/page/page.ts"]],
    ["spec-lang fmt", undefined, ["libs/web/vocab.slg"]],
  ]);
  expect(asks(["libs/web/vocab.slg", "README.md"], has)).toEqual([]);
});
