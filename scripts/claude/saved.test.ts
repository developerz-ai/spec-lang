import { afterAll, describe, expect, it } from "bun:test";
import { chmodSync, cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { makeRepository } from "../queue/git.ts";
import { placeOf, saved } from "./saved.ts";

// A repository of its own, with the lint of this one: a file in ours would be seen by the legs that run beside this test.
const root = mkdtempSync(join(tmpdir(), "saved-"));
mkdirSync(join(root, "scripts"));
cpSync(join(ROOT, "scripts/biome.json"), join(root, "scripts/biome.json"));
symlinkSync(join(ROOT, "scripts/node_modules"), join(root, "scripts/node_modules"));
makeRepository(root);
afterAll(() => rmSync(root, { recursive: true }));

function write(path: string, text: string): string {
  writeFileSync(join(root, path), text);
  return path;
}

describe("a file that was just saved", () => {
  it("is put in its layout without a word", () => {
    const path = write("scripts/a.ts", "export const a  =  1\n");
    expect(saved(root, path)).toBeUndefined();
    expect(readFileSync(join(root, path), "utf8")).toBe("export const a = 1;\n");
  });

  it("is told what is wrong with it", () => {
    expect(saved(root, write("scripts/b.ts", "export const b = ;\n"))).toContain("b.ts");
    expect(saved(root, write("scripts/c.sh", "#!/usr/bin/env bash\ncd $1\n"))).toContain("SC2086");
  });

  it("of spec-lang is read by the binary that is there, a page of docs for its fences", () => {
    const before = process.env.SPEC_LANG;
    const binary = join(root, write("spec-lang", '#!/bin/sh\necho "$1 $(basename "$2")"\n[ "$1" = fmt ] || ! grep -q WRONG "$2"\n'));
    chmodSync(binary, 0o755);
    process.env.SPEC_LANG = binary;
    try {
      expect(saved(root, write("scripts/e.slg", "fn a() -> Int = 1;\n"))).toBeUndefined();
      expect(saved(root, write("scripts/f.slg", "WRONG"))).toBe("parse f.slg");
      expect(saved(root, write("scripts/g.md", "```slg\nWRONG\n```\n"))).toBe("parse g.md");
      expect(saved(root, write("scripts/h.md", "WRONG, and no fence\n"))).toBeUndefined();
    } finally {
      if (before === undefined) delete process.env.SPEC_LANG;
      else process.env.SPEC_LANG = before;
    }
  });

  it("is left alone where nobody here has a say", () => {
    expect(saved(root, "../etc/hostname")).toBeUndefined();
    expect(saved(root, "scripts/gone.ts")).toBeUndefined();
    expect(saved(root, write("scripts/d.txt", "x  =  1"))).toBeUndefined();
    expect(saved(ROOT, "pocs/todo-app/gen/bun/package.json")).toBeUndefined();
  });

  it("belongs to the worktree that it lies in", () => {
    const ana = join(ROOT, ".claude/worktrees/ana");
    expect(placeOf(join(ana, "src/a.rs"))).toEqual({ root: ana, path: "src/a.rs" });
    expect(placeOf(join(ROOT, "src/a.rs"))).toEqual({ root: ROOT, path: "src/a.rs" });
  });
});
