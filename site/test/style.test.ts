// The site's style sheets stand beside those of the playground, whose board is in its pages. A class that both use for
// two things pulls the board apart, so a name has one owner; a rule for a part of the board says whose board it is of.

import { expect, test } from "bun:test";
import { join } from "node:path";
import { sheet } from "../../play/scripts/parts.ts";

const own = (name: string) => Bun.file(join(import.meta.dir, "../src", `${name}.css`)).text();

/** The class each selector starts with. */
function first(css: string): Set<string> {
  const selectors = css.replace(/\/\*[\s\S]*?\*\/|\([^()]*\)/g, "").matchAll(/([^{}]+)\{/g);
  return new Set([...selectors].flatMap((m) => (m[1] ?? "").split(",")).flatMap((s) => /^\s*\.([\w-]+)/.exec(s)?.[1] ?? []));
}

test("no class is the board's and a page's", async () => {
  const board = first((await Promise.all([sheet("base"), sheet("board")].map((s) => Bun.file(s).text()))).join("\n"));
  for (const name of ["site", "live", "front"]) {
    expect([...first(await own(name))].filter((c) => board.has(c))).toEqual([]);
  }
});
