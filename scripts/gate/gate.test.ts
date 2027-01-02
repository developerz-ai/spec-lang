import { afterAll, describe, expect, it } from "bun:test";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, normalize } from "node:path";
import { programs } from "../corpus/programs.ts";
import { TARGETS } from "../corpus/target.ts";
import { ROOT, treeFiles } from "../lib/files.ts";
import { pocs, readPoc } from "../lib/pocs.ts";
import { below, CRATES } from "./crates.ts";
import { matching, reads, shardOf, Tree } from "./inputs.ts";
import { asked, COMMANDS, isLong, LEGS, type Leg, lacking, parts, poc, select } from "./legs.ts";
import { changedSince, sinceMain } from "./main.ts";
import { mends } from "./mends.ts";
import { howLong } from "./run.ts";
import { cachedKeys, compilerKey, counts, type Job, pack, scope } from "./scope.ts";
import { COMMON_INPUTS, COMPILER_INPUTS, compilerWithout, PRINTERS } from "./sources.ts";
import { keep, reuse, withoutTests } from "./target.ts";
import { type Cache, left, superseded } from "./tidy.ts";
import { greenKey, isGreen, keptIn, markGreen } from "./verdicts.ts";

const dir = mkdtempSync(join(tmpdir(), "gate-"));
afterAll(() => rmSync(dir, { recursive: true }));

const leg = (over: Partial<Leg>): Leg => ({
  name: "a",
  area: "src",
  about: "",
  inputs: ["src/**"],
  tools: [],
  run: ["true"],
  seconds: 10,
  ...over,
});

/** What a Rust source takes in by a literal path: text it includes, a module that lies elsewhere. Its own tests may be left out. */
function embedded(file: string, tests: boolean): string[] {
  const text = readFileSync(join(ROOT, file), "utf8");
  const code = tests ? text : (text.split("#[cfg(test)]")[0] as string);
  const literal = [...code.matchAll(/include_(?:str|bytes)!\(\s*"([^"]+)"/g), ...code.matchAll(/#\[path = "([^"]+)"\]/g)];
  return literal.map(([, path = ""]) => normalize(join(dirname(file), path)));
}

describe("a leg's inputs", () => {
  it("have the settings of every runtime, which `test` reads, and nothing else of a printer left out", () => {
    const read = matching(compilerWithout(Object.values(PRINTERS)), treeFiles());
    const of = (glob: string) => matching([glob], read);
    expect(of(`src/crates/{${Object.values(PRINTERS).join(",")}}/**`)).toEqual([]);
    expect(of("libs/*/real/{rust,ts,ruby,cpp}/**").every((f) => f.endsWith("/runtime.conf"))).toBe(true);
    expect(of("libs/*/real/*/runtime.conf")).toEqual(matching(["libs/*/real/*/runtime.conf"], treeFiles()));
  });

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

  it("of a Markdown file it reads for its fences, only those count", () => {
    const files = ["a.md", "b.md"];
    const write = (f: string, text: string) => writeFileSync(join(dir, f), text);
    const hash = (l: Partial<Leg> = {}) => new Tree(files, dir).leg(leg({ inputs: [], fences: ["*.md"], ...l }));
    write("a.md", "One.\n\n```slg\nfn a();\n```\n");
    write("b.md", "Two.\n");
    const first = hash();
    write("a.md", "Another word, and more.\n\n```slg\nfn a();\n```\n\n```ts\nx;\n```\n");
    write("b.md", "Three.\n");
    expect(hash()).toBe(first);
    const whole = hash({ inputs: ["a.md"] });
    write("a.md", "One.\n\n```slg\nfn a();\n```\n");
    expect(hash({ inputs: ["a.md"] })).not.toBe(whole);
    write("b.md", "Three.\n\n```slg\nfn b();\n```\n");
    expect(hash()).not.toBe(first);
    write("b.md", "Three.\n");
    write("a.md", "One.\n\n```slg\nfn b();\n```\n");
    expect(hash()).not.toBe(first);
  });

  it("holds what of its row decides it, and nothing else of the table", () => {
    const tree = new Tree([], dir);
    const of = (l: Partial<Leg>) => tree.leg(leg(l));
    expect(of({ about: "x", seconds: 99, landing: true, fix: ["x"], area: "docs" })).toBe(of({}));
    const others: Partial<Leg>[] = [{ run: ["false"] }, { tools: ["ruby"] }, { tests: { crates: ["ir"] } }, { name: "a.1of2" }];
    expect(new Set([of({}), ...others.map(of)]).size).toBe(others.length + 1);
  });

  it("holds every module that runs a leg; those that only show, choose, remember or say which build ends first are named here", () => {
    const seen = new Set<string>();
    const follow = (file: string) => {
      if (seen.has(file)) return;
      seen.add(file);
      const text = readFileSync(join(ROOT, file), "utf8");
      for (const [, from = ""] of text.matchAll(/^import (?!type ).*? from "(\.[^"]+)";$/gm)) follow(normalize(join(dirname(file), from)));
    };
    follow("scripts/gate/run.ts");
    const outside = [...seen].filter((f) => matching(COMMON_INPUTS, [f]).length === 0);
    // The table and what it is made from are in every hash as the rows that come out of them.
    const table = ["scripts/corpus/refused.ts", "scripts/gate/crates.ts", "scripts/gate/legs.ts", "scripts/lib/pocs.ts"];
    const shown = [
      "scripts/gate/annotation.ts",
      "scripts/gate/main.ts",
      "scripts/gate/progress.ts",
      "scripts/gate/verdicts.ts",
      "scripts/lib/front.ts",
      "scripts/lib/memory.ts",
    ];
    expect(outside.sort()).toEqual([...table, ...shown].sort());
  });

  it("the compiler's key covers every file its sources embed", () => {
    const files = treeFiles();
    const key = new Set(matching(COMPILER_INPUTS, files));
    const taken = files.filter((f) => /^src\/crates\/[^/]+\/src\/.*(?<!\/tests)\.rs$/.test(f)).flatMap((f) => embedded(f, false));
    expect(taken.length).toBeGreaterThan(50);
    expect(taken.filter((f) => !key.has(f))).toEqual([]);
  });

  it("of the judge hold every mark that it looks for in a program, also one that is not there yet", () => {
    const marks = ["main.slg", "expected.tsv", "refused", "warns", "runs.txt", "kills.txt"];
    const files = programs(["lir", ...Object.keys(TARGETS)]).flatMap(({ path }) => marks.map((mark) => `${path}/${mark}`));
    const judges = LEGS.filter((l) => l.run.some((command) => command.startsWith("src/bin/corpus")));
    expect(judges.map((l) => l.name)).toContain("one-store");
    for (const l of judges) expect([l.name, files.filter((f) => !matching(reads(l), [f]).length)]).toEqual([l.name, []]);
  });

  it("a leg reads each file of scripts/ that its commands source or run by its path", () => {
    const files = new Set(treeFiles());
    const inText = (text: string) => (text.match(/scripts\/[\w./-]+\.(?:sh|ts)\b/g) ?? []).filter((f) => files.has(f));
    // A script of the shell says itself what it sources, by its path from here or from its own folder.
    const isShell = (f: string) => f.endsWith(".sh") || readFileSync(join(ROOT, f), "utf8").startsWith("#!/usr/bin/env bash\n");
    const sourced = (f: string) =>
      (isShell(f) ? readFileSync(join(ROOT, f), "utf8").split("\n") : []).filter((l) => /^\s*(source|\.) /.test(l)).flatMap(inText);
    // A command that has no ending is called by its path too: `.devcontainer/check`.
    const called = (command: string) => command.split(/[\s;"'()]+/).filter((word) => word.includes("/") && files.has(word));
    const named = (l: Leg) => new Set(l.run.flatMap((c) => [...inText(c), ...called(c)]).flatMap((f) => [f, ...sourced(f)]));
    const lacks = LEGS.flatMap((l) => {
      const read = new Set([...matching(l.inputs, [...files]), ...matching(COMMON_INPUTS, [...files])]);
      return [...named(l)].filter((f) => !read.has(f)).map((f) => `${l.name} does not name ${f}`);
    });
    expect(lacks).toEqual([]);
    expect(LEGS.filter((l) => named(l).has("scripts/lib/asked.sh")).length).toBeGreaterThan(2);
  });

  it("every glob of every leg names something", () => {
    const files = treeFiles();
    const mayBeEmpty = (g: string) => g.startsWith("!pocs/"); // not every proof of concept has docs/ or out/
    for (const l of LEGS)
      for (const g of [...l.inputs, ...(l.fences ?? [])].filter((g) => !mayBeEmpty(g)))
        expect(`${l.name} ${g} ${matching([g.replace(/^!/, "")], files).length > 0}`).toBe(`${l.name} ${g} true`);
  });
});

describe("proofs of concept", () => {
  it("every folder of pocs/ has a poc.json, its legs, and the scripts they run", () => {
    const files = treeFiles();
    const folders = [...new Set(files.flatMap((f) => /^pocs\/([^/]+)\//.exec(f)?.[1] ?? []))];
    expect(folders.length).toBeGreaterThan(1);
    expect(pocs().map((p) => p.name)).toEqual(folders);
    for (const name of folders) {
      expect(select([`${name}-spec`, `${name}-checks`, `${name}-apps`]).map((l) => l.run)).toEqual([
        [`pocs/${name}/bin/check printed`],
        [`pocs/${name}/bin/check checks`],
        [`pocs/${name}/bin/check apps`],
      ]);
      expect(statSync(join(ROOT, "pocs", name, "bin/check")).mode & 0o111).not.toBe(0);
    }
  });

  it("a poc.json names tools the gate can install, and nothing else", () => {
    const write = (text: string) => writeFileSync(join(dir, "poc.json"), text);
    write('{"tools": ["rust", "raylib"], "programs": {"rust": "gen/rust/target/release/x"}}');
    expect(poc(readPoc(dir)).map((l) => l.tools)).toEqual([["compiler"], ["compiler"], ["rust", "raylib"]]);
    write('{"tools": ["cobol"]}');
    expect(() => poc(readPoc(dir))).toThrow("no tool cobol");
    write('{"tools": "rust"}');
    expect(() => readPoc(dir)).toThrow('"tools" is a list');
    write('{"tools": [], "apps": 1}');
    expect(() => readPoc(dir)).toThrow("not apps");
  });

  it("one with a gate in assets/ has a leg for it, which needs what draws them", () => {
    const assets = poc({ name: "x", tools: ["rust", "raylib"], programs: {}, assets: true, runtimes: false, mistakes: false }).find(
      (l) => l.name === "x-assets",
    );
    expect([assets?.run, assets?.tools]).toEqual([["pocs/x/bin/check assets"], ["raylib"]]);
    expect(LEGS.filter((l) => l.name.endsWith("-assets")).map((l) => l.name)).toEqual(["platformer-assets"]);
  });

  it("one with a table of mistakes has a leg that plants them, before a landing that changes the program or the engine", () => {
    const tables = new Set(matching(["pocs/*/mistakes/table.json"], treeFiles()).map((f) => f.split("/")[1]));
    const legs = LEGS.filter((l) => l.name.endsWith("-planted"));
    expect(tables.size).toBeGreaterThan(1);
    expect(legs.map((l) => l.name)).toEqual([...tables].sort().map((name) => `${name}-planted`));
    for (const l of legs) {
      expect([l.landing, l.run]).toEqual([true, [`pocs/${l.name.replace(/-planted$/, "")}/bin/check planted`]]);
      expect(matching(l.inputs, ["src/crates/engine/src/lib.rs", "scripts/poc/planted.ts", "src/crates/lsp/src/lib.rs"])).toEqual([
        "src/crates/engine/src/lib.rs",
        "scripts/poc/planted.ts",
      ]);
    }
  });

  it("a table of mistakes outside pocs/ is planted too", () => {
    const tables = matching(["**/mistakes/table.json", "!pocs/**", "!scripts/**"], treeFiles()).map((f) =>
      f.replace("/mistakes/table.json", ""),
    );
    const [leg] = select(["planted"]);
    expect(tables.length).toBeGreaterThan(1);
    expect(leg?.run.map((command) => command.replace(/^cd (\S+) .*/, "$1")).sort()).toEqual(tables.sort());
    expect(leg?.run[0]).toBe("cd libs/control && bun ../../scripts/poc/planted.ts");
  });

  it("one with library runtimes of its own has its Rust and C++ type-checked and its Ruby called before every landing that prints them anew", () => {
    const own = new Set(matching(["pocs/*/libs/*/real/**"], treeFiles()).map((f) => f.split("/")[1]));
    const libs = LEGS.filter((l) => l.name.endsWith("-libs"));
    expect(libs.map((l) => l.name)).toEqual([...own].sort().map((name) => `${name}-libs`));
    for (const l of libs) expect([l.landing, l.tools]).toEqual([true, ["rust", "ruby", "cpp"]]);
  });
});

describe("the apps before a landing", () => {
  it("asks for the one that draws when a printer or a library of the window has changed, and for no other", () => {
    const apps = LEGS.filter((l) => l.area === "pocs" && l.name.endsWith("-apps"));
    const of = (file: string) => apps.filter((l) => asked(l, [file])).map((l) => l.name);
    for (const file of ["libs/raylib/real/rust/mod.rs", "libs/game/real/ruby/lib/libs/game.rb", "src/crates/emit-ruby/src/lib.rs"])
      expect(of(file)).toEqual(["platformer-apps"]);
    expect(of("libs/cli/real/rust/mod.rs")).toEqual([]);
    expect(of("pocs/platformer/src/hop/screen.slg")).toEqual([]);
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
  const legs = [leg({ name: "lint" }), leg({ name: "corpus", tools: ["compiler", "ruby"], shards: 2 })];
  const names = (jobs: Job[]) => jobs.map((j) => j.name);

  it("everything when nothing is known, and the toolchain with it", () => {
    const s = scope(tree, new Set(), legs);
    expect(s.now).toEqual([{ name: "lint", tools: ",," }]);
    expect(s.after).toEqual([{ name: "corpus.1of2 corpus.2of2", tools: ",compiler,ruby," }]);
    expect(s.build).toBe(true);
  });

  it("no toolchain when it is cached, or when no leg that needs it is due", () => {
    expect(scope(tree, new Set([compilerKey("c")]), legs).build).toBe(false);
    const s = scope(tree, new Set([greenKey("corpus", "h-corpus")]), legs);
    expect(s.build).toBe(false);
    expect(s.after).toEqual([]);
    expect(s.skipped).toEqual(["corpus"]);
  });

  it("a few legs that need no tool in the first job, when nothing else is due", () => {
    const prose = [leg({ name: "docs" }), leg({ name: "scripts" }), legs[1] as Leg];
    const green = greenKey("corpus", "h-corpus");
    expect(scope(tree, new Set([green]), prose)).toEqual({
      compiler: compilerKey("c"),
      build: false,
      here: "docs scripts",
      now: [],
      after: [],
      skipped: ["corpus"],
    });
    expect(scope(tree, new Set(), prose)).toMatchObject({ here: "", now: [{ name: "docs scripts" }] });
    expect(scope(tree, new Set([green]), [...prose, leg({ name: "long" })]).here).toBe("");
    expect(scope(tree, new Set([green]), [leg({ name: "lint", tools: ["rust"] }), ...prose.slice(2)]).here).toBe("");
  });

  it("knows a verdict by the job that recorded it: several legs in one entry, one part of a leg", () => {
    const entry = `${greenKey("lint", "h-lint")}+corpus.1of2-h-corpus.1of2`;
    const s = scope(tree, new Set([entry]), legs);
    expect(s.now).toEqual([]);
    expect(names(s.after)).toEqual(["corpus.2of2"]);
    expect(s.skipped).toEqual(["lint", "corpus.1of2"]);
    expect(keptIn("spec-lang-1+2")).toEqual([]);
  });

  it("short legs share a job as long as there is room", () => {
    const of = (seconds: number[]) => seconds.map((n) => leg({ name: `s${n}`, seconds: n, tools: n > 50 ? ["rust"] : [] }));
    expect(names(pack(of([10, 70, 40, 20, 5]), 60))).toEqual(["s70", "s40 s20", "s10 s5"]);
    expect(pack(of([51, 5]), 60)).toEqual([{ name: "s51 s5", tools: ",rust," }]);
  });

  it("the judge's languages share a job for each part, and nothing else does with them", () => {
    const judge = (name: string) => leg({ name, shards: 2, seconds: 4 });
    const others = [leg({ name: "short", seconds: 1 }), leg({ name: "long", seconds: 200 })];
    const jobs = names(pack([...["corpus-ts", "corpus-cpp"].flatMap((name) => parts(judge(name))), ...others], 60));
    expect(jobs).toEqual(["long", "corpus-ts.1of2 corpus-cpp.1of2", "corpus-ts.2of2 corpus-cpp.2of2", "short"]);
    expect(new Set(LEGS.filter((l) => l.name.startsWith("corpus-")).map((l) => l.shards)).size).toBe(1);
  });

  it("an entry that records a whole job is no longer than a cache key may be", () => {
    const { now, after } = scope(tree, new Set());
    for (const { name } of [...now, ...after]) {
      const key = keptIn(greenKey(name.replaceAll(" ", `-${"0".repeat(20)}+`), "0".repeat(20))).join("+");
      expect(key.length).toBeLessThan(512);
    }
  });
});

describe("a leg in parts", () => {
  const whole = leg({ name: "corpus-x", shards: 3, seconds: 90 });

  it("has a name, a share of the time and a SHARD for each", () => {
    expect(parts(whole).map((l) => [l.name, l.seconds, shardOf(l)])).toEqual([
      ["corpus-x.1of3", 30, "1/3"],
      ["corpus-x.2of3", 30, "2/3"],
      ["corpus-x.3of3", 30, "3/3"],
    ]);
    expect(parts(leg({ shards: 1 })).map((l) => l.name)).toEqual(["a"]);
    expect(shardOf(whole)).toBeUndefined();
  });

  it("is chosen once, also when it has one part", () => {
    const one = leg({ name: "one", shards: 1 });
    expect(select(["one"], [one])).toEqual([one]);
    for (const l of LEGS) expect(select([l.name])).toHaveLength(1);
  });

  it("is chosen whole by its name and its area, and one part by the part's", () => {
    const legs = [whole, leg({ name: "b" })];
    expect(select(["corpus-x"], legs)).toEqual([whole]);
    expect(select(["src"], legs).map((l) => l.name)).toEqual(["corpus-x", "b"]);
    expect(select(["corpus-x.2of3"], legs).map((l) => l.name)).toEqual(["corpus-x.2of3"]);
    expect(() => select(["corpus-x.4of3"], legs)).toThrow("no leg or area named corpus-x.4of3");
  });

  it("asks each command that has parts for its own", () => {
    for (const l of LEGS) expect(`${l.name} ${l.run.join(" ").includes("$SHARD")}`).toBe(`${l.name} ${l.shards !== undefined}`);
  });
});

/** The crates whose tests a leg runs. */
const testedBy = (l: Leg): string[] => l.run.filter((r) => r.includes("nextest")).flatMap((r) => r.match(/(?<=-p spec-lang-)\S+/g) ?? []);

describe("the crates", () => {
  it("are tested by one leg each, but for a test program with a leg of its own, which the other leaves out", () => {
    const all = LEGS.filter((l) => l.tests?.only === undefined);
    expect(all.flatMap(testedBy).sort()).toEqual(CRATES);
    const has = (crate: string, program?: string) => existsSync(join(ROOT, `src/crates/${crate}/tests/${program}.rs`));
    const pairs = (which: "only" | "but") =>
      LEGS.flatMap(({ tests: t }) => (t?.crates ?? []).filter((c) => has(c, t?.[which])).map((c) => `${c} ${t?.[which]}`));
    expect(pairs("only").sort()).toEqual(["emit-cpp runtime", "emit-rust runtime", "testing closures"]);
    expect(pairs("but").sort()).toEqual(pairs("only").sort());
  });

  it("know what they are built from, of their tests too", () => {
    expect([...below(["ident"])].sort()).toEqual(["check", "diag", "engine", "ident", "ir", "syntax", "types", "wire", "world"]);
    expect([...below(["ledger"])].sort()).toEqual(["ledger", "wire"]);
    expect([...below(["wire"])]).toEqual(["wire"]);
    expect([...below(["wire"], true)].sort()).toEqual(["wire", "world"]);
  });

  it("whose tests a leg runs are read by it whole: a test that changes is run", () => {
    const files = treeFiles();
    const unread = LEGS.flatMap(({ name, inputs, tests }) => {
      const read = new Set(matching(inputs, files));
      const own = files.filter((f) => tests?.crates.some((crate) => f.startsWith(`src/crates/${crate}/`)));
      return own.filter((f) => !read.has(f)).map((f) => `${name}: ${f}`);
    });
    expect(unread).toEqual([]);
  });

  it("whose tests a leg runs name every program and text that they open by its path", () => {
    const files = treeFiles();
    const texts = files.filter((f) => /\.(slg|json|md)$/.test(f) && !f.startsWith("src/crates/") && !f.endsWith("README.md"));
    const inside = (path: string) => texts.filter((f) => f === path || (f.startsWith(`${path.replace(/\/$/, "")}/`) && f.endsWith(".slg")));
    /** What a source of a crate calls by a path from the repository's root, `"../../../pocs/todo-app/src"`. */
    const opened = files.flatMap((source) => {
      const [, crate, program] = /^src\/crates\/([^/]+)\/(?:tests\/([^/]+)|.*)\.rs$/.exec(source) ?? [];
      const paths = crate ? readFileSync(join(ROOT, source), "utf8").matchAll(/"(?:\.\.\/)*((?:src|docs|pocs|libs)\/[\w./-]+)"/g) : [];
      return [...paths].map(([, path = ""]) => ({ crate, program, files: inside(path) }));
    });
    expect(opened.filter((o) => o.crate === "cli").flatMap((o) => o.files)).toContain("pocs/chess/src/chess/board.slg");
    // Those of the runtimes read no program: `testedBy` says the crates, not that it is one of their test programs.
    for (const l of LEGS.filter((l) => testedBy(l).length > 0 && l.tests?.only !== "runtime")) {
      const named = new Set(matching(reads(l), texts));
      const own = opened.filter((o) => testedBy(l).includes(o.crate as string) && (o.program === undefined || o.program !== l.tests?.but));
      expect([l.name, ...new Set(own.flatMap((o) => o.files).filter((f) => !named.has(f)))]).toEqual([l.name]);
    }
  });

  it("whose tests a leg runs name every file that the sources embed", () => {
    const files = treeFiles();
    for (const l of LEGS) {
      const tested = testedBy(l);
      const compiled = below(tested, true);
      const crate = (f: string) => /^src\/crates\/([^/]+)\/.*\.rs$/.exec(f)?.[1] ?? "";
      const inputs = new Set(matching(l.inputs, files));
      const sources = tested.length === 0 ? [] : files.filter((f) => inputs.has(f) && compiled.has(crate(f)));
      const outside = sources.flatMap((f) =>
        embedded(f, tested.includes(crate(f))).flatMap((e) => (inputs.has(e) ? [] : [`${l.name}: ${f} embeds ${e}`])),
      );
      expect(outside).toEqual([]);
    }
  });
});

describe("what cargo built in an earlier run", () => {
  const root = join(dir, "target");
  const write = (file: string, text: string) => {
    mkdirSync(dirname(join(root, file)), { recursive: true });
    writeFileSync(join(root, file), text);
  };
  const now = new Date();
  const checkout = (files: string[], at: Date) => {
    const folders = files.flatMap((f) => [dirname(f), dirname(dirname(f))]).filter((d) => d !== ".");
    for (const path of [...files, ...folders]) utimesSync(join(root, path), at, at);
    return new Tree(files, root);
  };
  const dated = (paths: string[], at: Date) => paths.filter((p) => statSync(join(root, p)).mtimeMs === at.getTime());

  it("is kept without the programs of the tests", () => {
    const unit = (path: string, ...files: string[]) => files.map((f) => write(`src/target/debug/build/${path}/${f}`, ""));
    unit("spec-lang-x/1", "fingerprint/test-integration-test-a", "out/a-1");
    unit("spec-lang-x/2", "fingerprint/lib-spec_lang_x", "out/libspec_lang_x-2.rlib");
    unit("spec-lang-x/3", "fingerprint/run-build-script-build-script-build", "out/made.rs");
    expect(withoutTests(root)).toBe(1);
    expect(readdirSync(join(root, "src/target/debug/build/spec-lang-x")).sort()).toEqual(["2", "3"]);
    rmSync(join(root, "src/target"), { recursive: true });
  });

  it("has nothing in it that a test of an earlier run wrote, neither when it is kept nor when it is taken up", () => {
    const written = "src/target/tmp/printed/clippy.toml";
    for (const step of [keep, reuse]) {
      write(written, "enum-variant-size-threshold = 9000");
      write("src/target/debug/x", "");
      step(new Tree([], root), root);
      expect([existsSync(join(root, written)), existsSync(join(root, "src/target/debug/x"))]).toEqual([false, true]);
    }
    rmSync(join(root, "src/target"), { recursive: true });
  });

  it("names no folder of the cache that it leaves out: that does nothing where the one above it is taken", () => {
    for (const file of matching([".github/**/*.yml"], treeFiles())) {
      const left = readFileSync(join(ROOT, file), "utf8").match(/^ *!\S+$/gm) ?? [];
      expect([file, left]).toEqual([file, []]);
    }
  });

  it("stays good for the files with the same content, and for the folders with the same files", () => {
    const [first, second] = [new Date("2020-01-01"), new Date("2020-01-02")];
    const files = ["src/a/one.rs", "src/a/two.rs", "src/b/one.rs", "src/c/one.rs"];
    for (const f of ["src/target/x", ...files]) write(f, f);
    expect(reuse(checkout(files, first), root)).toBe(0); // nothing was kept
    keep(new Tree(files, root), root);

    write("src/a/one.rs", "changed");
    write("src/b/new.rs", "new");
    const later = ["src/a/one.rs", "src/a/two.rs", "src/b/new.rs", "src/b/one.rs"]; // and src/c went away
    reuse(checkout(later, second), root);
    const all = ["src", "src/a", "src/b", ...later];
    expect(dated(all, first)).toEqual(["src/a", "src/a/two.rs", "src/b/one.rs"]);
    expect(dated(all, second)).toEqual(["src", "src/b", "src/a/one.rs", "src/b/new.rs"]);

    // Whether the second run built anything or not, a file has the date of its content.
    keep(new Tree(later, root), root);
    reuse(checkout(later, now), root);
    expect(dated(all, second)).toEqual(["src", "src/b", "src/a/one.rs", "src/b/new.rs"]);
  });
});

describe("a cache made elsewhere", () => {
  const [main, pull, other, mine] = ["refs/heads/main", "refs/pull/1/merge", "refs/pull/2/merge", "refs/heads/try/ana"];
  it("counts for a pull request when it is its own or main's, whatever it is asked to read", () => {
    for (const key of ["green-a-1", "spec-lang-1"])
      expect([main, pull, other, mine].filter((ref) => counts(key, ref, pull, other))).toEqual([main, pull]);
  });

  it("counts for a try as a verdict, never as something to restore", () => {
    const from = (key: string) =>
      [main, pull, other, mine, "refs/heads/try/bo", "refs/heads/x"].filter((ref) => counts(key, ref, mine, pull));
    expect(from("green-a-1")).toEqual([main, pull, mine, "refs/heads/try/bo"]);
    expect(from("spec-lang-1")).toEqual([main, mine]);
  });

  it("is found when it is main's, however many tries came after it", async () => {
    const tries = Array.from({ length: 1300 }, (_, i) => ({ key: `green-try-${i}`, ref: "refs/heads/try/bo" }));
    const mains = Array.from({ length: 101 }, (_, i) => ({ key: `green-main-${i}`, ref: main }));
    const all = [...tries, ...mains, { key: "spec-lang-1", ref: main }, { key: "green-pull-1", ref: other }]; // the newest first
    const server = Bun.serve({
      port: 0,
      fetch(request) {
        const { key = "", ref, page } = Object.fromEntries(new URL(request.url).searchParams);
        const hits = all.filter((c) => c.key.startsWith(key) && (ref === undefined || c.ref === ref));
        return Response.json({ actions_caches: hits.slice((Number(page) - 1) * 100, Number(page) * 100) });
      },
    });
    const as = (own: string, verdicts = "") =>
      cachedKeys(verdicts, { GITHUB_REPOSITORY: "ana/toy", GITHUB_TOKEN: "t", GITHUB_REF: own, GITHUB_API_URL: server.url.origin });
    try {
      expect([...(await as(pull))]).toEqual(["spec-lang-1", ...mains.map((c) => c.key)]);
      const ofTry = await as(mine, other);
      expect([ofTry.size, ofTry.has("green-main-100"), ofTry.has("green-pull-1")]).toEqual([1200 + 101 + 2, true, true]);
    } finally {
      await server.stop(true);
    }
  });
});

describe("what earlier runs built", () => {
  it("goes when the same job of the same branch has built anew, and nothing else does", () => {
    const cache = (id: number, job: string, minute: number, ref = "a"): Cache => {
      return { id, key: `${job}-${String(id).repeat(20).slice(0, 20)}`, ref, created_at: `2026-01-01T00:0${minute}:00Z` };
    };
    const all = [cache(1, "target-rust-ir", 2), cache(2, "target-rust-ir", 1), cache(3, "target-rust-ir", 3, "b")];
    all.push(cache(4, "target-play", 1), cache(5, "green-rust-ir", 1), cache(6, "green-rust-ir", 2), cache(7, "target-rust-ir+rust-x", 1));
    expect(superseded(all, "a").map((c) => c.id)).toEqual([2]);
    expect(superseded(all, "b")).toEqual([]);
  });

  it("goes when it is the toolchain of a try that is over, and main's stays", () => {
    const at = (hour: number, ref: string, key = "spec-lang-1"): Cache => ({
      id: hour,
      key,
      ref,
      created_at: `2026-01-01T0${hour}:00:00Z`,
    });
    const all = [at(3, "refs/heads/try/bo"), at(1, "refs/heads/try/ana"), at(2, "refs/heads/main"), at(4, "refs/heads/try/queue")];
    all.push(at(0, "refs/heads/try/ana", "green-docs-1"));
    const old = (...branches: string[]) => left(all, new Set(branches), Date.parse("2026-01-01T05:30:00Z")).map((c) => c.id);
    expect(old()).toEqual([1, 3]);
    expect(old("refs/heads/try/ana")).toEqual([3]); // it runs again under the same name
  });
});

describe("a leg before a landing", () => {
  it("is asked always, never, or when the landing changes the files it names", () => {
    // `strangers` has its numbers, as every leg of the table has once it has landed.
    const name = "strangers";
    const [always, never, some] = [leg({ name, landing: true }), leg({ name }), leg({ name, landing: ["src/crates/{a,b}/**"] })];
    const of = (changed?: string[]) => [always, never, some].map((l) => asked(l, changed));
    expect(of(["docs/x.md"])).toEqual([true, false, false]);
    expect(of(["docs/x.md", "src/crates/b/src/lib.rs"])).toEqual([true, false, true]);
    expect(of()).toEqual([true, false, true]);
  });

  it("is asked by the next landing, whatever that changes, when nobody has written down how much it asks", () => {
    const fresh = leg({ name: "not-asked-yet" });
    expect([fresh, ...parts({ ...fresh, shards: 2 })].map((l) => asked(l, ["docs/x.md"]))).toEqual([true, true, true]);
  });

  it("names files that are there", () => {
    const files = treeFiles();
    for (const l of LEGS)
      for (const g of Array.isArray(l.landing) ? l.landing : [])
        expect(`${l.name} ${g} ${matching([g], files).length > 0}`).toBe(`${l.name} ${g} true`);
  });

  it("is mended with a built toolchain or without, and none is left out of the two", () => {
    const { now, built } = mends(LEGS);
    expect([...now, ...built].sort()).toEqual(LEGS.map((l) => l.name).sort());
    expect(built).toEqual(expect.arrayContaining(["slg-fmt", "todo-app-spec", "quotes", "site-printed"]));
    expect(built.filter((name) => /^(docs|scripts-|rust-|corpus-)/.test(name))).toEqual([]);
  });

  it("the runtimes of the printers are tested by one of the two legs that share their crates", () => {
    const crates = treeFiles().flatMap((f) => /^src\/crates\/(emit[^/]*)\/tests\/runtime\.rs$/.exec(f)?.[1] ?? []);
    const [run = ""] = LEGS.find((l) => l.name === "rust-runtimes")?.run ?? [];
    for (const crate of crates) expect(run).toContain(`-p spec-lang-${crate} `);
    expect(crates.length).toBe(run.split(" -p ").length - 1);
  });
});

describe("select", () => {
  it("takes legs and areas, and names what it does not know", () => {
    expect(select(["docs", "rust-lint"]).map((l) => l.name)).toEqual(["docs", "rust-lint"]);
    expect(() => select(["nope"])).toThrow("no leg or area named nope");
    expect(select(["corpus", "docs"]).map((l) => l.name)).toEqual(["docs", "corpus-rust", "corpus-ts", "corpus-ruby", "corpus-cpp"]);
    expect(() => select(["corp"])).toThrow("no leg or area named corp");
  });
});

it("only a leg that nobody would wait for is left to CI for its length", () => {
  expect(LEGS.filter(isLong).map((l) => l.name)).toEqual(["same"]);
});

it("the time it will take is said with the machine it was measured on, and as a span where nothing has run yet", () => {
  expect(howLong(12, true)).toBe("about 12 minutes by what they last took here");
  expect(howLong(27, false)).toBe("27 to 41 minutes on a machine of GitHub with four cores");
});

describe("a machine without a tool", () => {
  it("leaves the legs that ask it to CI", () => {
    const has =
      (...there: string[]) =>
      (command: string) =>
        there.includes(command) ? command : null;
    const rust = ["cargo", "cc"];
    expect(lacking(leg({ tools: ["compiler", "ruby"] }), has(...rust, "ruby"))).toBeUndefined();
    expect(lacking(leg({ tools: ["compiler", "ruby"] }), has(...rust))).toBe("ruby");
    expect(lacking(leg({ tools: ["compiler"] }), has("cargo"))).toBe("cc");
    expect(lacking(leg({ tools: ["clang"] }), has())).toBeUndefined();
    expect(lacking(leg({ calls: ["uv"] }), has())).toBe("uv");
    expect(["chromium", "google-chrome"].map((one) => lacking(leg({ tools: ["chrome"] }), has(one)))).toEqual([undefined, undefined]);
    expect(lacking(leg({ tools: ["chrome"] }), has())).toBe("google-chrome");
  });

  it("is told of every command by bin/setup", () => {
    const asked = readFileSync(join(ROOT, "bin/setup"), "utf8");
    const all = [...Object.values(COMMANDS).flat(), ...LEGS.flatMap((l) => l.calls ?? [])].flatMap((c) => c.split("|"));
    const words = new Set(asked.split(/[\s;()]+/));
    expect(all.filter((command) => !words.has(command))).toEqual([]);
  });
});

describe("a clone", () => {
  const home = join(dir, "clone");
  const git = (...args: string[]) => {
    const { exitCode, stderr } = Bun.spawnSync(["git", "-c", "user.name=x", "-c", "user.email=x@example.com", ...args], { cwd: home });
    if (exitCode !== 0) throw new Error(stderr.toString());
  };
  const write = (file: string, text: string) => {
    mkdirSync(dirname(join(home, file)), { recursive: true });
    writeFileSync(join(home, file), text);
  };

  it("owes the legs of what it changed, committed or not, new or gone, and not those of main", () => {
    write("src/a.rs", "1");
    write("docs/a.md", "1");
    git("init", "--quiet", "--initial-branch=main");
    git("add", ".");
    git("commit", "--quiet", "--message", "one");
    expect(changedSince(home)).toBeUndefined(); // no origin
    expect(sinceMain(undefined)(leg({}))).toBeUndefined();
    git("update-ref", "refs/remotes/origin/main", "HEAD");
    const owed = () => [["src/**"], ["docs/**"]].map((inputs) => sinceMain(changedSince(home))(leg({ inputs })));
    expect(owed()).toEqual([[], []]);

    write("docs/b.md", "1");
    expect(owed()).toEqual([[], ["docs/b.md"]]);
    git("add", ".");
    git("commit", "--quiet", "--message", "two");
    expect(owed()).toEqual([[], ["docs/b.md"]]);
    rmSync(join(home, "src/a.rs"));
    expect(owed()).toEqual([["src/a.rs"], ["docs/b.md"]]);
  });

  it("owes every leg after a change of the table or of how legs are run", () => {
    for (const file of ["scripts/gate/legs.ts", "pocs/x/poc.json", "scripts/gate/run.ts"])
      expect(sinceMain([file])(leg({}))).not.toEqual([]);
    expect(sinceMain(["scripts/gate/scope.ts"])(leg({}))).toEqual([]);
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

  type Workflow = { permissions?: object; concurrency?: object; jobs: Record<string, { uses?: string; "timeout-minutes"?: number }> };
  const flows = files
    .filter((f) => f.startsWith(".github/workflows/"))
    .map((f) => ({ f, flow: Bun.YAML.parse(readFileSync(join(ROOT, f), "utf8")) as Workflow }));

  it("say what they may do, which run gives way to which, and when a job has hung", () => {
    for (const { f, flow } of flows) {
      expect([f, flow.permissions === undefined, flow.concurrency === undefined]).toEqual([f, false, false]);
      // One that calls another workflow has the limits of that one.
      const endless = Object.entries(flow.jobs).filter(([, job]) => !job.uses && !job["timeout-minutes"]);
      expect([f, ...endless.map(([name]) => name)]).toEqual([f]);
    }
  });

  it("tell a 0 that somebody gave from a number that nobody did", () => {
    type Asks = { on: { workflow_dispatch?: { inputs?: Record<string, { type?: string }> } | null } };
    const numbers = flows.flatMap(({ f, flow }) =>
      Object.entries((flow as unknown as Asks).on.workflow_dispatch?.inputs ?? {}).flatMap(([name, { type }]) =>
        type === "number" ? [{ f, name }] : [],
      ),
    );
    expect(numbers.length).toBeGreaterThan(0);
    for (const { f, name } of numbers)
      expect([f, readFileSync(join(ROOT, f), "utf8").match(new RegExp(`inputs\\.${name} \\|\\|`))]).toEqual([f, null]);
  });

  it("label by files that are there", () => {
    type Rule = { "changed-files": { "any-glob-to-any-file": string[] }[] };
    const rules = Bun.YAML.parse(readFileSync(join(ROOT, ".github/labeler.yml"), "utf8")) as Record<string, Rule[]>;
    const tree = treeFiles();
    for (const [label, of] of Object.entries(rules))
      for (const glob of of.flatMap((r) => r["changed-files"].flatMap((c) => c["any-glob-to-any-file"])))
        expect([label, glob, matching([glob], tree).length > 0]).toEqual([label, glob, true]);
  });

  it("build the devcontainer on images named by what is in them", () => {
    const from = [...readFileSync(join(ROOT, ".devcontainer/Dockerfile"), "utf8").matchAll(/^FROM (\S+)/gm)].map((m) => m[1] as string);
    expect(from.length).toBeGreaterThan(0);
    expect(from.filter((image) => !/:[^@]+@sha256:[0-9a-f]{64}$/.test(image))).toEqual([]);
  });

  it("have Dependabot look into every folder of our own tools, which hold one version of each", () => {
    type Update = { "package-ecosystem": string; directories?: string[] };
    const { updates } = Bun.YAML.parse(readFileSync(join(ROOT, ".github/dependabot.yml"), "utf8")) as { updates: Update[] };
    const folders = matching(["*/bun.lock"], treeFiles()).map(dirname).sort();
    expect(
      updates
        .find((u) => u["package-ecosystem"] === "bun")
        ?.directories?.map((d) => d.slice(1))
        .sort(),
    ).toEqual(folders);
    const versions = new Map<string, Set<string>>();
    for (const folder of folders) {
      const { devDependencies } = JSON.parse(readFileSync(join(ROOT, folder, "package.json"), "utf8")) as {
        devDependencies: Record<string, string>;
      };
      for (const [name, version] of Object.entries(devDependencies)) versions.set(name, (versions.get(name) ?? new Set()).add(version));
    }
    expect([...versions].filter(([, of]) => of.size > 1).map(([name]) => name)).toEqual([]);
  });

  it("install every tool a leg can ask for", () => {
    const tools = new Set(LEGS.flatMap((l) => l.tools));
    expect([...tools].filter((t) => !text.includes(`',${t},'`))).toEqual([]);
  });
});
