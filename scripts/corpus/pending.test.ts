import { expect, it } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";

// An import of the names is wrapped anew with each of them, and a list with new names at its end grows in one place: two
// teams that each print another form would meet there.
it("a printer lists what it does not print yet one name a line and by the alphabet, and imports none by name", () => {
  const files = [...new Bun.Glob("src/crates/emit-*/src/pending.rs").scanSync(ROOT)];
  expect(files.length).toBe(4);
  for (const file of files) {
    const text = readFileSync(join(ROOT, file), "utf8");
    const names = [...text.matchAll(/^ {4}(\w+),$/gm)].map(([, name = ""]) => name);
    expect(names.length).toBeGreaterThan(0);
    expect(names).toEqual(names.toSorted());
    expect(text.match(/^use spec_lang_lir::pending.*$/gm)).toEqual(["use spec_lang_lir::pending::*;"]);
  }
});
