// What Helix, Neovim and Zed read: every query fits the grammar, and says of a program what the editor makes of it.
import { describe, expect, it, setDefaultTimeout } from "bun:test";
import { createHash } from "node:crypto";
import { mkdirSync, readdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { EDITORS, fences, programs, read, type Source } from "./files.ts";
import { captures, GRAMMAR, inScratch, treeSitter } from "./tree-sitter.ts";

// The whole repository, on a machine that may be busy
setDefaultTimeout(300_000);

const DIRECTORIES = ["tree-sitter-slg/queries", "helix/queries/slg", "neovim/queries/slg", "zed/languages/slg"];
const queries = DIRECTORIES.flatMap((dir) =>
  readdirSync(join(EDITORS, dir))
    .filter((f) => f.endsWith(".scm"))
    .map((f) => join(dir, f)),
);
const parsed = [...programs().filter((s) => !s.name.startsWith("src/golden/E-PARSE")), ...fences()];
const source: Source = {
  name: "f",
  text: `// Two lines
// of comment.
@why("x")
@cases((1, 2) -> 3)
fn add(a: Int, b: Int) -> Int = a + b;
type Seat(no: Int);
rule hold(n: Int) = {
  for x in xs { add(x, n); }
  match n { A => 1; }
}
test holds = { hold(1); }
`,
};

/** What a query captures in the program above, by the name of the capture: each text that is on one line. */
function said(query: string): Map<string, string[]> {
  const out = new Map<string, string[]>();
  for (const c of captures([source], join(EDITORS, query)).get("f") ?? []) out.set(c.name, [...(out.get(c.name) ?? []), c.text]);
  return out;
}

/** The first and last line, from 0, of what a query captures over several lines. */
function spans(query: string, name: string): string[] {
  return inScratch((dir) => {
    const file = join(dir, "f.slg");
    writeFileSync(file, source.text);
    const { stdout } = treeSitter(["query", join(EDITORS, query), "--captures", file]);
    const all = stdout.matchAll(/capture: \d+ - (\S+), start: \((\d+), \d+\), end: \((\d+), \d+\)/g);
    return [...all].filter((m) => m[1] === name).map((m) => `${m[2]}-${m[3]}`);
  });
}

describe("the queries", () => {
  it("are there for every editor", () => {
    const names = (dir: string) => queries.filter((q) => q.startsWith(`${dir}/`)).map((q) => q.slice(dir.length + 1, -4));
    expect(names("helix/queries/slg").sort()).toEqual(["highlights", "indents", "injections", "locals", "textobjects"]);
    expect(names("neovim/queries/slg").sort()).toEqual(["folds", "highlights", "injections", "locals", "textobjects"]);
    const zed = ["brackets", "highlights", "indents", "injections", "outline", "overrides", "runnables", "textobjects"];
    expect(names("zed/languages/slg").sort()).toEqual(zed);
  });

  // Most stand in several places and are one file; the highlights have tests of their own.
  const files = new Set(queries.map((q) => realpathSync(join(EDITORS, q))));

  it.each([...files].filter((f) => !f.endsWith("/highlights.scm")))(
    "%s fits the grammar, and finds something in the texts of the repository",
    (query) => {
      const found = [...captures(parsed, query).values()].flat();
      expect(found.length).toBeGreaterThan(0);
    },
  );
});

describe("what they say of a program", () => {
  it("a parameter is bound where it is declared, and read in the body", () => {
    const locals = said("tree-sitter-slg/queries/locals.scm");
    expect(locals.get("local.definition.variable.parameter")).toEqual(["a", "b", "no", "n"]);
    expect(locals.get("local.definition.variable")).toEqual(["x"]);
    expect(locals.get("local.reference")).toContain("n");
  });

  it("a declaration, its body, a parameter and a comment are text objects, by the names of each editor", () => {
    const objects = said("tree-sitter-slg/queries/textobjects.scm");
    for (const [helix, neovim] of [
      ["function.inside", "function.inner"],
      ["class.around", "class.outer"],
      ["parameter.inside", "parameter.inner"],
    ] as const) {
      expect(objects.get(helix)?.length).toBeGreaterThan(0);
      expect(objects.get(neovim)).toEqual(objects.get(helix) as string[]);
    }
    expect(objects.get("function.inside")).toContain("a + b");
    expect(objects.get("class.around")).toEqual(["type Seat(no: Int);"]);
    expect(objects.get("parameter.inside")).toContain("b: Int");
    expect(spans("tree-sitter-slg/queries/textobjects.scm", "function.around")).toEqual(expect.arrayContaining(["2-4", "6-9"]));
    expect(objects.get("test.around")).toEqual(["test holds = { hold(1); }"]);
  });

  it("Zed has an outline of the declarations, and a button at what has checks", () => {
    expect(said("zed/languages/slg/outline.scm").get("name")).toEqual(["add", "Seat", "hold", "holds"]);
    expect(said("zed/languages/slg/runnables.scm").get("run")?.sort()).toEqual(["add", "holds"]);
  });
});

describe("the extension for Zed", () => {
  const toml = <T>(file: string) => Bun.TOML.parse(read(`editors/zed/${file}`)) as T;

  it("names the language, the grammar and the server by one name each", () => {
    type Extension = { grammars: Record<string, { rev: string; path: string }>; language_servers: Record<string, { languages: string[] }> };
    const extension = toml<Extension>("extension.toml");
    const language = toml<{ name: string; grammar: string; path_suffixes: string[] }>("languages/slg/config.toml");
    expect(Object.keys(extension.grammars)).toEqual([language.grammar]);
    expect(extension.language_servers["spec-lang"]?.languages).toEqual([language.name]);
    expect(join(EDITORS, "..", extension.grammars.slg?.path ?? "")).toBe(GRAMMAR);
    expect(extension.grammars.slg?.rev).toMatch(/^[0-9a-f]{40}$/);
    expect(language.path_suffixes).toEqual(["slg"]);
  });

  it("builds the parser that stands here: its `rev` has the file with this hash", () => {
    const noted = /^# sha256 of src\/parser\.c there: ([0-9a-f]{64})$/m.exec(read("editors/zed/extension.toml"))?.[1];
    const now = createHash("sha256")
      .update(readFileSync(join(GRAMMAR, "src/parser.c")))
      .digest("hex");
    expect(noted).toBe(now);
  });

  it("runs a check by the name that the button gives", () => {
    const tasks = JSON.parse(read("editors/zed/languages/slg/tasks.json")) as { args: string[]; tags?: string[] }[];
    expect(tasks[0]).toMatchObject({ args: ["test", "$ZED_CUSTOM_check"], tags: ["slg-check"] });
  });
});

// CI has one (.github/actions/leg), and must: elsewhere whoever has none is not kept from the other tests.
describe.skipIf(!Bun.which("nvim") && !process.env.CI)("the plugin for Neovim", () => {
  const LOOK = `
vim.opt.rtp:prepend(vim.env.PLUGIN)
vim.opt.rtp:prepend(vim.env.PARSER)
vim.cmd("filetype plugin indent on")
vim.cmd("edit " .. vim.env.FILE)
local coloured = vim.treesitter.highlighter.active[vim.api.nvim_get_current_buf()] ~= nil
vim.cmd("silent normal! gg=G")
local folds = {}
for i = 1, vim.api.nvim_buf_line_count(0) do folds[i] = vim.fn.foldlevel(i) end
local lines = vim.api.nvim_buf_get_lines(0, 0, -1, false)
vim.fn.writefile({ vim.fn.json_encode({ filetype = vim.bo.filetype, coloured = coloured, folds = folds, lines = lines }) }, vim.env.OUT)
vim.cmd("qa!")
`;

  it("colours, folds and indents a program whose lines had lost their indentation", () => {
    inScratch((dir) => {
      const at = (name: string) => join(dir, name);
      const text = read("editors/fixtures/forms.slg");
      writeFileSync(at("look.lua"), LOOK);
      writeFileSync(at("f.slg"), text.replace(/^ +/gm, ""));
      mkdirSync(at("parser"));
      const built = Bun.spawnSync([
        "cc",
        "-shared",
        "-fPIC",
        "-I",
        join(GRAMMAR, "src"),
        join(GRAMMAR, "src/parser.c"),
        "-o",
        at("parser/slg.so"),
      ]);
      expect(built.stderr.toString()).toBe("");
      const env = { ...process.env, PLUGIN: join(EDITORS, "neovim"), PARSER: dir, FILE: at("f.slg"), OUT: at("out.json") };
      const run = Bun.spawnSync(["nvim", "--clean", "--headless", "-u", at("look.lua")], { env, timeout: 60_000 });
      expect(run.exitCode).toBe(0);
      type Seen = { filetype: string; coloured: boolean; folds: number[]; lines: string[] };
      const seen = JSON.parse(readFileSync(at("out.json"), "utf8")) as Seen;
      expect({ ...seen, folds: undefined, lines: undefined }).toEqual({
        filetype: "slg",
        coloured: true,
        folds: undefined,
        lines: undefined,
      });
      expect(seen.lines.join("\n")).toBe(text.trimEnd());
      expect(seen.folds[seen.lines.findIndex((l) => l.startsWith("  let until"))]).toBeGreaterThan(0);
    });
  });
});
