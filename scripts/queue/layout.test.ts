import { afterAll, beforeAll, expect, it } from "bun:test";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { layOut } from "./layout.ts";

const root = mkdtempSync(join(tmpdir(), "layout-"));
const before = process.env.SPEC_LANG;

/** A tool that knows one layout: no two spaces. */
beforeAll(() => {
  const binary = join(root, "spec-lang");
  writeFileSync(binary, '#!/bin/sh\n[ "$1" = parse ] || sed -i "s/  */ /g" "$2"\n', { mode: 0o755 });
  process.env.SPEC_LANG = binary;
});
afterAll(() => {
  if (before === undefined) delete process.env.SPEC_LANG;
  else process.env.SPEC_LANG = before;
  rmSync(root, { recursive: true });
});

function write(path: string, text: string): string {
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), text);
  return path;
}

const read = (path: string): string => readFileSync(join(root, path), "utf8");

it("lays out the programs that a worktree changes, and names those that were not", () => {
  const odd = ["src/corpus/a/a.slg", "libs/text/text.slg", "pocs/b/src/b.slg"].map((path) => write(path, "fn a()  =  1;"));
  const right = write("src/corpus/a/b.slg", "fn b() = 1;");
  expect(layOut(root, [...odd, right, "src/corpus/gone/gone.slg"])).toEqual(odd);
  expect(odd.map(read)).toEqual(odd.map(() => "fn a() = 1;"));
});

it("lays out the programs in a page of a library, and not those of the design", () => {
  const page = "# a\n\n```slg\nfn a()  =  1;\n```\n";
  const [library, design] = [write("libs/text/README.md", page), write("docs/idea/06.md", page)];
  expect(layOut(root, [library, design])).toEqual([library]);
  expect([library, design].map((path) => read(path).includes("  =  "))).toEqual([false, true]);
});

it("leaves alone what is odd on purpose, and what is no program", () => {
  const others = ["src/golden/a/main.slg", "editors/fixtures/a.slg", "src/corpus/README.md"].map((path) => write(path, "a  b"));
  expect(layOut(root, others)).toEqual([]);
  expect(others.map(read)).toEqual(others.map(() => "a  b"));
});
