import { afterAll, beforeEach, describe, expect, it } from "bun:test";
import { cpSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Git, makeRepository } from "./git.ts";

const all = mkdtempSync(join(tmpdir(), "git-"));
afterAll(() => rmSync(all, { recursive: true, force: true }));

describe("a merge", () => {
  let folder = "";
  let git: Git;
  let start = "";
  const commit = (files: Record<string, string>, parent?: string): string => {
    for (const [file, text] of Object.entries(files)) writeFileSync(join(folder, file), text);
    const tree = git.read(folder, join(folder, ".git/index"));
    return git.run(["-c", "user.name=a", "-c", "user.email=a@example.com", "commit-tree", tree, ...(parent ? ["-p", parent] : [])], {
      input: "x",
    });
  };
  const list = (...names: string[]) => `pub const PENDING: &[Form] = &[\n${names.map((n) => `    ${n},\n`).join("")}];\n`;
  const table = (...rows: string[]) => `| Name | Is |\n|---|---|\n${rows.map((r) => `| ${r} | 1 |\n`).join("")}`;

  beforeEach(() => {
    folder = mkdtempSync(join(all, "r-"));
    makeRepository(folder);
    git = new Git(join(folder, ".git"));
    start = commit({ "a.md": table("x"), "b.txt": "1\n", "pending.rs": list("a", "b", "c") });
  });

  it("says which files conflict, and joins the rows of a table and the names of a list", () => {
    const one = commit({ "a.md": table("x", "one"), "b.txt": "one\n", "pending.rs": list("a", "c") }, start);
    const two = commit({ "a.md": table("x", "two"), "b.txt": "two\n", "pending.rs": list("a", "b") }, start);
    const { tree, conflicts } = git.merge(one, two);
    expect(conflicts).toEqual(["b.txt"]);
    expect(git.run(["show", `${tree}:a.md`])).toBe(table("x", "one", "two").trim());
    expect(git.run(["show", `${tree}:pending.rs`])).toBe(list("a").trim());
  });

  it("that cannot be done is no conflict: it throws", () => {
    expect(() => git.merge(start, "0".repeat(40))).toThrow("git merge-tree");
    expect(() => new Git(join(folder, "gone")).merge(start, start)).toThrow();
  });

  it("of a file that is no text is a conflict; a driver that fails says a number git takes for a fault", () => {
    const sides = ["one", "two"].map((side) => commit({ "a.md": `${side}\0` }, start)) as [string, string];
    expect(git.merge(...sides).conflicts).toEqual(["a.md"]);
    const none = join(folder, "none");
    const { exitCode, stderr } = Bun.spawnSync([process.execPath, join(import.meta.dir, "rows.ts"), none, none, none, "a.md"]);
    expect(exitCode).toBeGreaterThan(128);
    expect(stderr.toString()).toContain("rows.ts: a.md:");
  });

  it("by a queue whose own folder is gone throws, before new rows of a table look like a conflict", async () => {
    const tools = join(folder, ".git/tools");
    cpSync(import.meta.dir, tools, { recursive: true });
    const { Git: Copied } = (await import(join(tools, "git.ts"))) as { Git: typeof Git };
    const here = new Copied(join(folder, ".git"));
    const sides = ["one", "two"].map((side) => commit({ "a.md": table("x", side) }, start)) as [string, string];
    expect(here.merge(...sides).conflicts).toEqual([]);
    rmSync(tools, { recursive: true });
    expect(() => here.merge(...sides)).toThrow("is gone");
  });
});
