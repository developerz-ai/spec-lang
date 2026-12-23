import { afterAll, describe, expect, it } from "bun:test";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { placeOf, saved } from "./saved.ts";

mkdirSync(join(ROOT, "scripts/claude"), { recursive: true });
const dir = mkdtempSync(join(ROOT, "scripts/claude/saved-"));
afterAll(() => rmSync(dir, { recursive: true }));

function write(name: string, text: string): string {
  const file = join(dir, name);
  writeFileSync(file, text);
  return file;
}

describe("a file that was just saved", () => {
  it("is put in its layout without a word", () => {
    const file = write("a.ts", "export const a  =  1\n");
    expect(saved(file)).toBeUndefined();
    expect(readFileSync(file, "utf8")).toBe("export const a = 1;\n");
  });

  it("is told what is wrong with it", () => {
    expect(saved(write("b.ts", "export const b = ;\n"))).toContain("b.ts");
    expect(saved(write("c.sh", "#!/usr/bin/env bash\ncd $1\n"))).toContain("SC2086");
  });

  it("of spec-lang is read by the binary that is there, a page of docs for its fences", () => {
    const before = process.env.SPEC_LANG;
    const binary = write("spec-lang", '#!/bin/sh\necho "$1 $(basename "$2")"\n[ "$1" = fmt ] || ! grep -q WRONG "$2"\n');
    chmodSync(binary, 0o755);
    process.env.SPEC_LANG = binary;
    try {
      expect(saved(write("e.slg", "fn a() -> Int = 1;\n"))).toBeUndefined();
      expect(saved(write("f.slg", "WRONG"))).toBe("parse f.slg");
      expect(saved(write("g.md", "```slg\nWRONG\n```\n"))).toBe("parse g.md");
      expect(saved(write("h.md", "WRONG, and no fence\n"))).toBeUndefined();
    } finally {
      if (before === undefined) delete process.env.SPEC_LANG;
      else process.env.SPEC_LANG = before;
    }
  });

  it("is left alone where nobody here has a say", () => {
    expect(saved("/etc/hostname")).toBeUndefined();
    expect(saved(join(dir, "gone.ts"))).toBeUndefined();
    expect(saved(write("d.txt", "x  =  1"))).toBeUndefined();
    expect(saved(join(ROOT, "pocs/todo-app/gen/bun/package.json"))).toBeUndefined();
  });

  it("belongs to the copy that it lies in", () => {
    const copy = join(ROOT, "tmp/copies/ana");
    expect(placeOf(join(copy, "src/a.rs"))).toEqual({ root: copy, path: "src/a.rs" });
    expect(placeOf(join(ROOT, "src/a.rs"))).toEqual({ root: ROOT, path: "src/a.rs" });
  });
});
