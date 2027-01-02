// What somebody changes in a program, one step after the other, as an agent does it: a name, a place, a field more, a body, a
// declaration gone. Some of it is wrong on purpose. A step is read off the texts as they are, so any program may be the start.
import type { Rng } from "../rng.ts";

/** The files of a project, by their paths in it. */
export type Files = Map<string, string>;
/** As `spec-lang edit -` and the tool `edit` take it. */
export type Edit = { op: string; target: string; at?: string; with?: string; to?: string; before?: string; after?: string; base?: string };
/** All of one request: every edit or none. */
export type Step = Edit[];

/** `name`: of a member `Seat.free`, whose `word` is `free`. `text`: with its notes. `nameAt`: where the word stands in the file. */
export type Decl = { module: string; path: string; kind: string; name: string; word: string; text: string; nameAt: number };

const HEAD = /^(?:pub )?([a-z]\w*(?:\.[a-z]\w*)*) ([\p{L}_][\p{L}\p{N}_]*)/u;
export const moduleOf = (path: string): string => path.replace(/\.slg$/, "").replaceAll("/", ".");

type Place = { kind: string; word: string; lo: number; hi: number; nameAt: number };

/** The declarations that begin behind `margin`, between two places of a text in the one layout, each with the notes above it. */
function placesIn(text: string, from: number, to: number, margin: string): Place[] {
  const all: Place[] = [];
  let [at, notes] = [from, -1];
  for (const line of text.slice(from, to).split("\n")) {
    const said = line.startsWith(margin) ? line.slice(margin.length) : "";
    const head = said.startsWith("use ") ? null : HEAD.exec(said);
    if (said.startsWith("@") && notes < 0) notes = at;
    if (head !== null) {
      const [whole, kind = "", word = ""] = head;
      all.push({ kind, word, lo: notes < 0 ? at : notes, hi: to, nameAt: at + margin.length + whole.length - word.length });
      notes = -1;
    }
    at += line.length + 1;
  }
  return all.map((d, i) => ({ ...d, hi: all[i + 1]?.lo ?? to }));
}

/** What may have declarations inside. */
const HOLDS = new Set(["handler", "kind", "layout", "note", "type"]);

/** What is written inside of a declaration: its head ends with a bracket that no `=` stands before. Behind one begins a body. */
function membersOf(text: string, { kind, lo, hi }: Place): Place[] {
  if (!HOLDS.has(kind)) return [];
  const open = /^.*\{$/m.exec(text.slice(lo, hi));
  if (open === null || /=(?: \w+)? \{$/.test(open[0])) return [];
  const from = lo + open.index + open[0].length + 1;
  return placesIn(text, from, text.indexOf("\n}", from - 1) + 1, "  ");
}

/** The declarations of a file in the one layout, each followed by its members. */
export function declsOf(path: string, text: string): Decl[] {
  const decl = ({ kind, word, lo, hi, nameAt }: Place, name: string): Decl => ({
    module: moduleOf(path),
    path,
    kind,
    name,
    word,
    text: text.slice(lo, hi),
    nameAt,
  });
  return placesIn(text, 0, text.length, "").flatMap((d) => {
    const members = membersOf(text, d);
    // A template may call a type and a state `this`.
    const isTwin = (m: Place) => m.kind === "state" && members.some((x) => x.kind === "type" && x.word === m.word);
    return [decl(d, d.word), ...members.map((m) => decl(m, `${d.word}.${m.word}${isTwin(m) ? "#state" : ""}`))];
  });
}

export const declsIn = (files: Files): Decl[] => [...files].flatMap(([path, text]) => (path.endsWith(".slg") ? declsOf(path, text) : []));

/** What a new name is called: free, taken, a word of the language or of a language that is printed, or no name at all. */
function called(r: Rng, all: Decl[], old: string, step: number): string {
  const big = /^\p{Lu}/u.test(old);
  const free = big ? `X${step}` : `x${step}`;
  return r.weighted<() => string>([
    [14, () => free],
    [2, () => r.one(all).word],
    [2, () => r.one(big ? ["None", "Some", "Text", "Object", "Self"] : ["none", "it", "self", "result", "max", "every", "class", "begin"])],
    [1, () => r.one(["true", "in", "9x", "a b", ""])],
  ])();
}

/** The names that a declaration binds inside of it, and how an edit names their place. */
const inner = ({ text }: Decl): string[] => [
  ...new Set(
    [...text.replace(/"(?:[^"\\]|\\.)*"/g, '""').matchAll(/[(,] ?(\w+): |\b(?:let|var|for) (\w+)\b|[=|] ([A-Z]\w*)\b/g)].flatMap(
      ([, a, b, c]) => a ?? b ?? c ?? [],
    ),
  ),
];

/** The same text with another layout: whoever writes it has none. */
export const untidy = (r: Rng, text: string): string =>
  text.replace(/([;{,]) /g, (all, sign: string) => (r.chance(0.3) ? `${sign}${r.one(["  ", "\n", "\n   ", " // why\n"])}` : all));

const NEW = (step: number, r: Rng): string[] => [
  `fn x${step}(a: Int, b: Int = ${step}) -> Int = a + b;`,
  `// Nobody asked for it.\nconst X${step}: Int = ${r.int(0, 9)};`,
  `type X${step}(size: Int = 0, name: Text = "");`,
  `state x${step}: Map[Int, Text] = Map();`,
  `test x${step} = { let a = [1, 2, ${step}]; assert a.size == 3; }`,
  `@post(result >= 0)\npub fn x${step}(n: 0..=9) -> Int = n * ${r.int(1, 3)};`,
  // Wrong: of another type, without an end, of a name that is not there.
  `fn x${step}(a: Int) -> Int = "a";`,
  `fn x${step}( = {`,
  `fn x${step}() -> Int = nobody_has_this;`,
];

/** The next step, over the program as it is; `step`: which one it is, so that what is new has a name of its own. */
export function drawn(r: Rng, files: Files, step: number): Step {
  const all = declsIn(files);
  const modules = [...new Set([...files.keys()].filter((p) => p.endsWith(".slg")).map(moduleOf))];
  const one = r.one(all);
  const target = `${one.module}.${one.name}`;
  const module = r.one(modules);
  const [records, funcs] = [
    all.filter((d) => d.kind === "type" && d.text.includes(`type ${d.word}(`)),
    all.filter((d) => /^(fn|rule)$/.test(d.kind)),
  ];
  const edits = r.weighted<() => Step>([
    [5, () => [{ op: "rename", target, to: called(r, all, one.word, step) }]],
    [
      4,
      () => {
        const names = inner(one);
        if (names.length === 0) return [{ op: "rename", target, to: called(r, all, one.word, step) }];
        const at = r.one(names);
        return [{ op: "rename", target, at, to: called(r, all, at, step) }];
      },
    ],
    [3, () => [{ op: "move", target, to: r.chance(0.6) ? module : r.one([`x${step}`, `x${step}.y`]) }]],
    [
      3,
      () => {
        const other = r.one(all.filter((d) => d.module === one.module)).name;
        return [r.chance(0.5) ? { op: "move", target, before: other } : { op: "move", target, after: other }];
      },
    ],
    [
      4,
      () => {
        const to = r.one(records.length > 0 && r.chance(0.6) ? records : [...funcs, one]);
        const start = r.chance(0.85) ? ` = ${r.int(0, 9)}` : "";
        return [{ op: "add", target: `${to.module}.${to.name}`, at: "param", with: `x${step}: Int${start}` }];
      },
    ],
    [
      5,
      () => [
        {
          op: "add",
          target: r.chance(0.8) ? module : `x${step}`,
          with: r.weighted(NEW(step, r).map((t, i) => [i < 6 ? 3 : 1, t] as const)),
        },
      ],
    ],
    [2, () => [{ op: "add", target, with: r.one([`@why("step ${step}, and {braces}")`, "@why(3)", "@pub"]) }]],
    // The same declaration, typed anew: nothing of the program is another.
    [4, () => [{ op: "replace", target, with: untidy(r, one.text) }]],
    // A number more in it: often a check is red then, and it is written all the same.
    [
      5,
      () => {
        const other = one.text.replace(/\b\d+\b(?!["\w.])/g, (n) => (r.chance(0.4) ? String(Number(n) + 1) : n));
        return [{ op: "replace", target, with: other }];
      },
    ],
    [3, () => [{ op: "replace", target, at: "body", with: r.one(["0", '""', "true", "{ return 1; }", "?later", "[]"]) }]],
    [4, () => [{ op: "remove", target }]],
    [2, () => [{ op: "remove", target, at: r.one(["@why", "guard[0]", "body.stmt[0]", "case[0]", "post[0]", "param[x1]"]) }]],
    [1, () => [{ op: "create", target: r.one([`x${step}`, module]), with: `// Of its own.\npub const X${step}: Int = 1;\n` }]],
    [1, () => [{ op: "remove", target: module }]],
    [1, () => [{ op: "replace", target, with: one.text, base: "w:000000000000" }]],
    [1, () => [{ op: "replace", target: `${module}.nobody_has_this`, with: one.text }]],
  ])();
  // More than one in a request: they are made of the program as it was read.
  return r.chance(0.15) ? [...edits, { op: "add", target: module, with: `const Y${step}: Int = ${step};` }] : edits;
}
