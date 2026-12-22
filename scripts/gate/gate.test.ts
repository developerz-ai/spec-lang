import { afterAll, describe, expect, it } from "bun:test";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, normalize } from "node:path";
import { ROOT } from "../lib/files.ts";
import { pocs, readPoc } from "../lib/pocs.ts";
import { matching, Tree, treeFiles } from "./inputs.ts";
import { COMPILER_INPUTS, LEGS, type Leg, poc, select } from "./legs.ts";
import { compilerKey, scope } from "./scope.ts";
import { greenKey, isGreen, markGreen } from "./verdicts.ts";

const dir = mkdtempSync(join(tmpdir(), "gate-"));
afterAll(() => rmSync(dir, { recursive: true }));

const leg = (over: Partial<Leg>): Leg => ({ name: "a", area: "src", about: "", inputs: ["src/**"], tools: [], run: ["true"], ...over });

describe("a leg's inputs", () => {
  it("a glob names files, and `!` takes some out again", () => {
    const files = ["src/a.rs", "src/tests/a.rs", "docs/a.md", ".github/x.yml"];
    expect(matching(["src/**", "!src/tests/**"], files)).toEqual(["src/a.rs"]);
    expect(matching(["**"], files)).toEqual(files);
  });

  it("the hash moves with a file it reads, a rename, the command, and nothing else", () => {
    mkdirSync(join(dir, "src"), { recursive: true });
    mkdirSync(join(dir, "docs"), { recursive: true });
    const write = (f: string, text: string) => writeFileSync(join(dir, f), text);
    write("src/a.rs", "1");
    write("docs/a.md", "1");
    const hash = (files: string[], l = leg({})) => new Tree(files, dir).leg(l);
    const first = hash(["docs/a.md", "src/a.rs"]);
    write("docs/a.md", "2");
    expect(hash(["docs/a.md", "src/a.rs"])).toBe(first);
    expect(hash(["docs/a.md", "src/a.rs"], leg({ run: ["false"] }))).not.toBe(first);
    write("src/b.rs", "1");
    expect(hash(["src/b.rs"])).not.toBe(first);
    write("src/a.rs", "2");
    expect(hash(["docs/a.md", "src/a.rs"])).not.toBe(first);
  });

  it("the compiler's key covers every file its sources embed", () => {
    const files = treeFiles();
    const key = new Set(matching(COMPILER_INPUTS, files));
    const embedded = files
      .filter((f) => /^src\/crates\/[^/]+\/src\/.*(?<!\/tests)\.rs$/.test(f))
      .flatMap((f) => {
        const [code = ""] = readFileSync(join(ROOT, f), "utf8").split("#[cfg(test)]");
        const literal = code.matchAll(/include_(?:str|bytes)!\(\s*"([^"]+)"/g);
        return [...literal].map(([, path = ""]) => normalize(join(dirname(f), path)));
      });
    expect(embedded.length).toBeGreaterThan(50);
    expect(embedded.filter((f) => !key.has(f))).toEqual([]);
  });

  it("every glob of every leg names something", () => {
    const files = treeFiles();
    const mayBeEmpty = (g: string) => g.startsWith("!pocs/"); // not every proof of concept has docs/ or out/
    for (const l of LEGS)
      for (const g of l.inputs.filter((g) => !mayBeEmpty(g)))
        expect(`${l.name} ${g} ${matching([g.replace(/^!/, "")], files).length > 0}`).toBe(`${l.name} ${g} true`);
  });
});

describe("proofs of concept", () => {
  it("every folder of pocs/ has a poc.json, its two legs, and the scripts they run", () => {
    const files = treeFiles();
    const folders = [...new Set(files.flatMap((f) => /^pocs\/([^/]+)\//.exec(f)?.[1] ?? []))];
    expect(folders.length).toBeGreaterThan(1);
    expect(pocs().map((p) => p.name)).toEqual(folders);
    for (const name of folders) {
      expect(select([`${name}-spec`, `${name}-apps`]).map((l) => l.run)).toEqual([
        [`pocs/${name}/bin/check spec`],
        [`pocs/${name}/bin/check apps`],
      ]);
      expect(statSync(join(ROOT, "pocs", name, "bin/check")).mode & 0o111).not.toBe(0);
    }
  });

  it("a poc.json names tools the gate can install, and nothing else", () => {
    const write = (text: string) => writeFileSync(join(dir, "poc.json"), text);
    write('{"tools": ["rust", "raylib"], "programs": {"rust": "gen/rust/target/release/x"}}');
    expect(poc(readPoc(dir)).map((l) => l.tools)).toEqual([["compiler"], ["rust", "raylib"]]);
    write('{"tools": ["cobol"]}');
    expect(() => poc(readPoc(dir))).toThrow("no tool cobol");
    write('{"tools": "rust"}');
    expect(() => readPoc(dir)).toThrow('"tools" is a list');
    write('{"tools": [], "apps": 1}');
    expect(() => readPoc(dir)).toThrow("not apps");
  });
});

describe("verdicts", () => {
  it("remembers green per hash", () => {
    markGreen("a", "11", join(dir, "green"));
    expect(isGreen("a", "11", join(dir, "green"))).toBe(true);
    expect(isGreen("a", "22", join(dir, "green"))).toBe(false);
  });
});

describe("what CI runs", () => {
  const tree = { leg: (l: Leg) => `h-${l.name}`, compiler: () => "c" };
  const legs = [leg({ name: "lint" }), leg({ name: "corpus", tools: ["compiler", "ruby"] })];

  it("everything when nothing is known, and the toolchain with it", () => {
    const s = scope(tree, new Set(), legs);
    expect(s.now).toEqual([{ name: "lint", key: "green-lint-h-lint", tools: ",," }]);
    expect(s.after.map((e) => e.tools)).toEqual([",compiler,ruby,"]);
    expect(s.build).toBe(true);
  });

  it("no toolchain when it is cached, or when no leg that needs it is due", () => {
    expect(scope(tree, new Set([compilerKey("c")]), legs).build).toBe(false);
    const s = scope(tree, new Set([greenKey("corpus", "h-corpus")]), legs);
    expect(s.build).toBe(false);
    expect(s.after).toEqual([]);
    expect(s.skipped).toEqual(["corpus"]);
  });
});

describe("select", () => {
  it("takes legs and areas, and names what it does not know", () => {
    expect(select(["docs", "rust-lint"]).map((l) => l.name)).toEqual(["docs", "rust-lint"]);
    expect(() => select(["nope"])).toThrow("no leg or area named nope");
  });
});

describe("the workflows", () => {
  const files = [
    ...readdirSync(join(ROOT, ".github/workflows")).map((f) => `.github/workflows/${f}`),
    ...readdirSync(join(ROOT, ".github/actions")).map((d) => `.github/actions/${d}/action.yml`),
  ];
  const text = files.map((f) => readFileSync(join(ROOT, f), "utf8")).join("\n");

  it("pin every third-party action to a full commit", () => {
    const uses = [...text.matchAll(/uses:\s*(\S+)/g)].map((m) => m[1] as string).filter((u) => !u.startsWith("./"));
    expect(uses.length).toBeGreaterThan(0);
    expect(uses.filter((u) => !/@[0-9a-f]{40}$/.test(u))).toEqual([]);
  });

  it("install every tool a leg can ask for", () => {
    const tools = new Set(LEGS.flatMap((l) => l.tools));
    expect([...tools].filter((t) => !text.includes(`',${t},'`))).toEqual([]);
  });
});
