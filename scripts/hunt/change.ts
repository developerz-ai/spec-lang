// Changes of a program that must not change what it says. What each check without parameters leaves in the world is
// written into it first, so that a check of the changed program is green or it is not.
import { mkdirSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import type { Diagnostic } from "../corpus/reply.ts";
import { replyOf } from "../corpus/reply.ts";
import { alone, isUse, namesOf, open, parted, words } from "./modules.ts";
import { type Answer, died, FEW, type Finding, isSpent, problem, type Sides, sameChecks } from "./sides.ts";
import { isList, isValue, type Node, put, render, walk } from "./tree.ts";

/** The sides that a finding of these has. */
export const [CHANGED, CACHE, EDIT, JOBS] = ["changed", "cache", "edit", "jobs"];

/** Names that are words of a language some printer writes, or of its library. */
const HOSTILE = [
  ..."class def end self new this null true_ int void static final async await yield lambda proc begin rescue ensure module".split(" "),
  ..."undef redo retry super when unless until loop impl trait enum struct crate move box dyn mod_ typeof delete export import".split(" "),
  ..."default const_ namespace template operator auto register volatile union goto arguments eval prototype constructor".split(" "),
  ..."hash freeze object_id send method nil size inspect to_s puts format print value key rt spec checks main std".split(" "),
];
/** No name of the core that a program here uses beside its own. */
const CAPITAL =
  "Object String Number Symbol Error Promise Proxy Kernel Struct Comparable Hash Integer Vec Box Rc Result Ok_ Iterator".split(" ");

/** A name that the generator made, where it is no part of an escape, here or in an address, and no type of core. */
const NAME = /(?<![\\\w%])(?!(?:[ui](?:8|16|32|64))\b)([A-Za-z])([1-9]\d*)\b/g;

const pinOf = (text: string): RegExpExecArray | null => /^state told: .*$/m.exec(text);
const TESTS = /^(test (t\d+) = \{\n(?:(?!\}).*\n)*)\}/gm;
const PINNED = /^t\d+$/;

/** The states of a program and their types, as they are declared. */
const states = (text: string): { name: string; ty: string }[] =>
  [...text.matchAll(/^state (\w+): (.*?)(?: = .*)?;$/gm)].map((m) => ({ name: m[1] ?? "", ty: m[2] ?? "" }));

type Pinned = { decls: string[]; values: Map<string, string> };

/**
 * The declarations of a program whose tests without parameters end with what the world is then: `pinned() -> (..)`.
 * None when its values have no text that a program can write (`nan`), or nobody asks about anything.
 */
async function pinned(sides: Sides, root: Node): Promise<Pinned | undefined> {
  if (!isList(root)) return undefined;
  const text = render(root);
  if (pinOf(text) === null) return undefined;
  const all = states(text);
  // An event has no order that the text decides, a run that waits says so in no world, and what a label hides nobody is told.
  if (/^(event|@on|task) |@pii/m.test(text)) return undefined;
  const look = `rule pinned() -> Text = "${all.map((s) => `{${s.name}}`).join(" ")}";`;
  const decls = [...root.items.map(render), look];
  const asked = decls.join("\n").replace(TESTS, '$1pinned() -> "";\n}');
  const values = await sides.written(asked, async (path) => {
    const ran = await sides.run(["test", path, "--json", "--no-cache", "--no-mends", "--jobs", "1", "--runs", "1", "--traces", "1"]);
    const reply = replyOf(ran.out);
    const found = new Map<string, string>();
    for (const c of reply?.result.checks ?? []) {
      const d =
        c.diagnostic === undefined ? undefined : (reply?.diagnostics[c.diagnostic] as (Diagnostic & { found?: string }) | undefined);
      const name = c.check.replace(/^.*\./, "");
      // Another test may be red on purpose.
      if (PINNED.test(name) && d?.code === "F-TEST" && d.found !== undefined) found.set(name, d.found);
    }
    return found;
  });
  return values.size === 0 ? undefined : { decls, values };
}

/** The declarations with the pins in them. */
const held = ({ decls, values }: Pinned): string[] =>
  decls.map((decl) =>
    decl.replace(TESTS, (whole, body: string, name: string) => {
      const value = values.get(name);
      return value === undefined ? whole : `${body}pinned() -> ${value};\n}`;
    }),
  );
const written = (p: Pinned): string => held(p).join("\n");

/** A number that a text always has, whatever stands beside it, so a program that was cut still gets the same changes. */
const numberOf = (text: string, seed: number): number => Number(Bun.hash.wyhash(text, BigInt(seed)) >> 32n);

/**
 * Every name another one, some of them words of the languages that are printed; `which` says of a name whether it is one.
 * What only looks like a name, in a text that a program works out, stays, and a word that the text has already is no new
 * name: `self` means something in a claim.
 */
export function renamer(seed: number, which: (name: string) => boolean = () => true): (text: string) => string {
  const names = new Map<string, string>();
  const taken = new Set<string>();
  return (text) => {
    const words = new Set(text.match(/\w+/g));
    return text.replace(NAME, (old, letter: string) => {
      if (!which(old)) return old;
      const known = names.get(old);
      if (known !== undefined) return known;
      const number = numberOf(old, seed);
      const from = letter === letter.toLowerCase() ? HOSTILE : CAPITAL;
      const word = from[(number >> 1) % from.length] ?? old;
      const now = number % 2 === 0 && !taken.has(word) && !words.has(word) ? word : `${letter}q${old.slice(1)}`;
      names.set(old, now);
      taken.add(now);
      return now;
    });
  };
}

/** Each `f()` as what it gives, where that is one expression that can stand in the hole of a text too. */
function inlined(p: Pinned): string {
  const bodies = new Map(
    p.decls.flatMap((d) => {
      const [, name = "", ty, body] = /^(?:pub )?fn (\w+)\(\) -> (.*?) = (?!match )([^"{}\\]*);$/.exec(d) ?? [];
      return body === undefined ? [] : [[name, `says[${ty}](${body})`] as const];
    }),
  );
  // One of them may call another.
  const put = (text: string, deep: number): string =>
    text.replace(/\b(f\d+)\(\)(?! ->)/g, (call, name: string) => {
      const body = bodies.get(name);
      return body === undefined || deep === 0 ? call : put(body, deep - 1);
    });
  return written({ ...p, decls: p.decls.map((d) => put(d, 3)) });
}

/** Whether something is a name of the program, and no more than a word in the text of a value that it was asked for. */
function nameIn({ decls }: Pinned): (name: string) => boolean {
  const names = new Set(decls.flatMap((d) => [...d.matchAll(NAME)].map((m) => m[0])));
  return (name) => names.has(name);
}

/** Types, variants and fields (`c12`) show their names in a text, and a text has a size and an order: what they are called
 *  may change what is said. */
const isShown = (name: string): boolean => /^(?:[A-Z]|c\d+$)/.test(name);
const SHOWN = "with other names for its types and fields";
const MODULES = "in two modules";

/** What several timers are due for at one instant, or several rules that listen to one event, runs in the order of the source,
 *  and nothing promises that. */
const isInTurn = (decls: string[]): boolean => {
  const events = decls.flatMap((d) => /^@on\((every|\w+\))/m.exec(d)?.[1] ?? []);
  return new Set(events).size < events.length;
};

/** The declarations the other way round, where that must not matter. */
export const inOtherOrder = (decls: string[]): string[] =>
  isInTurn(decls) ? decls : [...decls.filter(isUse), ...decls.toReversed().filter((d) => !isUse(d))];

/** Something that nobody uses: a state, a type and a function. */
const UNREAD = ["state unread: Map[Int, Text];", "type Unread = Never | Ever(x: Int);", "fn unread_too(x: Int) -> Int = x + 1;"];
const withUnread = (decls: string[]): string[] => [...decls.filter(isUse), ...UNREAD, ...decls.filter((d) => !isUse(d))];

const HEAD = /^(?:pub )?(?:fn|rule|task|test|law) /;
/** A `let` without a type tells a function in it nothing of its parameters, so a result that holds one stays. */
const GIVES_FUNCTIONS = /^(?:pub )?\w+ .*\) -> .*->.*\{$/;

/** A name for each result. */
export function withLets(text: string): string {
  let stays = false;
  const lines = text.split("\n").map((line) => {
    if (HEAD.test(line)) stays = GIVES_FUNCTIONS.test(line);
    return stays ? line : line.replace(/^return (.*);$/, "let given = $1;\nreturn given;");
  });
  return lines.join("\n");
}

/** The program in another order, with more in it and a name for each result: nothing that it guarantees is another. A test
 *  with another step is another test. */
export const lookingOther = (decls: string[]): string =>
  withUnread(inOtherOrder(decls))
    .map((d) => (/^test /m.test(d) ? d : withLets(d)))
    .join("\n");

/** The changes, by name. */
const CHANGES: Record<string, (p: Pinned, seed: number) => string> = {
  "with its values written into it": (p) => written(p),
  "with other names": (p, seed) => {
    const known = nameIn(p);
    return renamer(seed, (name) => known(name) && !isShown(name))(written(p));
  },
  [SHOWN]: (p, seed) => {
    const known = nameIn(p);
    return renamer(seed, (name) => known(name) && isShown(name))(written(p));
  },
  "with its declarations the other way round": (p) => written({ ...p, decls: inOtherOrder(p.decls) }),
  [MODULES]: (p) => parted(held(p)),
  "with a state, a type and a function that nobody uses": (p) => written({ ...p, decls: withUnread(p.decls) }),
  "with what a `fn` gives for its call": inlined,
  "with a `let` for each result": (p) => withLets(written(p)),
};

/** The first change that is noticed; `only` that one. */
export async function changed(sides: Sides, root: Node, seed: number, only?: string): Promise<Finding | undefined> {
  const pins = await pinned(sides, root);
  if (pins === undefined) return undefined;
  for (const [name, change] of Object.entries(CHANGES)) {
    if (only !== undefined && only !== name) continue;
    const text = change(pins, seed);
    const finding = await sides.written(name === MODULES ? await sides.declared(text) : text, async (path) => {
      const now = await sides.engine(path);
      if (now.refused !== undefined)
        return problem(CHANGED, `${name} it is refused: ${now.refused[0]?.message}`, now.refused[0]?.message ?? "");
      const red = [...(now.checks ?? [])].find(([check, a]) => a.status !== "pass" && pins.values.has(check.replace(/^.*\./, "")));
      if (now.finding !== undefined) return problem(CHANGED, `${name} it ends otherwise: ${now.finding.kind}`, now.finding.said);
      return red === undefined || name === SHOWN
        ? undefined
        : problem(CHANGED, `${name} it says something else`, `${red[0]}: ${red[1].code}`);
    });
    // What a type nobody wrote is for a literal hangs on what stands around it, so another place may refuse it. And a call
    // or a `let` more may allocate, where a note says that nothing does.
    if (
      finding !== undefined &&
      !/is refused: .*(not known here|one type|not the type of the result|takes another type for|has another type|bits hold|allocates nothing)/.test(
        finding.kind,
      )
    )
      return { ...finding, change: name };
  }
  return undefined;
}

/** The program with one value less: another program that is nearly the same. */
function edited(root: Node, seed: number): Node {
  const values = [...walk(root)].filter(({ node }) => isValue(node) && render(node) !== node.least);
  const [first] = values.map((v) => ({ ...v, number: numberOf(render(v.node), seed) })).sort((a, b) => a.number - b.number);
  return first !== undefined && isValue(first.node) ? put(root, first.path, { ...first.node, of: first.node.least }) : root;
}

/** `ended`: it gave no reply, for this reason; `late` when it was given no more time or memory. */
type Did = { wrote: boolean; red: Set<string>; said: string; ended?: string };

/** What `spec-lang edit` did to a program: whether it wrote, and the checks that it says are red. */
async function edit(sides: Sides, path: string, what: string[]): Promise<Did> {
  const ran = await sides.run(["edit", path, ...what, "--json", "--no-cache", ...FEW]);
  const reply = replyOf(ran.out) as Edited | undefined;
  if (reply === undefined) return { wrote: false, red: new Set(), said: ran.err, ended: isSpent(ran) ? "late" : died(ran) };
  const red = new Set((reply.result.checks?.red ?? []).map((c) => c.check));
  return { wrote: reply.result.written === true, red, said: reply.diagnostics[0]?.message ?? "" };
}

type Edited = { result: { written?: boolean; checks?: { red?: { check: string }[] } }; diagnostics: Diagnostic[] };

const redOf = (answer: Answer): Set<string> =>
  new Set([...(answer.checks ?? [])].flatMap(([name, a]) => (a.status === "pass" ? [] : [name])));

/** Whether an edit does what it says: a rename breaks nothing, and what another value breaks is what it names. */
export async function edits(sides: Sides, root: Node, seed: number): Promise<Finding | undefined> {
  const pins = await pinned(sides, root);
  if (pins === undefined) return undefined;
  const decls = held(pins);
  const whole = decls.join("\n");
  const nameOf = (decl: string) => /^(?:pub )?(?:type|layout|fn|rule|state|event|task|handler) (\w+)/m.exec(decl)?.[1];
  // The name of a type stands in the text of its values, which the pins have.
  const names = decls.flatMap((d) => nameOf(d)?.match(/^[a-z]+\d+$/) ?? []).sort((a, b) => numberOf(a, seed) - numberOf(b, seed));
  const [old] = names;
  if (old === undefined) return undefined;
  const [now = ""] = renamer(seed)(`${old} ${whole}`).split(" ");
  const renamed = await sides.written(whole, async (path) => {
    const said = await edit(sides, path, ["--rename", `m.${old}`, "--to", now]);
    if (said.ended !== undefined) return said.ended === "late" ? undefined : problem(EDIT, `a rename ${said.ended}`, said.said);
    if (!said.wrote) return problem(EDIT, `a rename is refused: ${said.said}`, `${old} to ${now}`);
    const [red] = [...redOf(await sides.engine(path))].filter((c) => pins.values.has(c.replace(/^m\./, "")));
    return red === undefined ? undefined : problem(EDIT, "a rename changes an answer", `${old} to ${now}: ${red}`);
  });
  const moved = renamed ?? (await move(sides, pins, decls, seed));
  if (moved !== undefined || !isList(root)) return moved;
  const other = edited(root, seed);
  const at = isList(other) ? other.items.findIndex((d, i) => render(d) !== pins.decls[i]) : -1;
  const next = isList(other) && at >= 0 ? render(other.items[at] ?? "") : "";
  const name = nameOf(next);
  if (name === undefined) return undefined;
  const wanted = await sides.written(decls.with(at, next).join("\n"), (path) => sides.engine(path));
  return sides.written(whole, async (path) => {
    const before = redOf(await sides.engine(path));
    const said = await edit(sides, path, ["--replace", `m.${name}`, "--with", next]);
    if (said.ended !== undefined) return said.ended === "late" ? undefined : problem(EDIT, `a replacement ${said.ended}`, said.said);
    if (said.wrote !== (wanted.refused === undefined))
      return problem(
        EDIT,
        `a replacement is ${said.wrote ? "written though it is" : "refused though it is not"} wrong: ${said.said}`,
        next,
      );
    if (!said.wrote) return undefined;
    const after = redOf(wanted);
    const silent = [...after].find((c) => !before.has(c) && !said.red.has(c));
    if (silent !== undefined) return problem(EDIT, "an edit breaks a check and does not say so", `${silent}: ${next}`);
    const wrong = [...said.red].find((c) => !after.has(c));
    return wrong === undefined ? undefined : problem(EDIT, "an edit names a check that it did not break", `${wrong}: ${next}`);
  });
}

/** Whether a declaration that names no other can stand in another module, and everything stays as it was: one that does
 *  would need its old module, and modules do not go in a circle. */
async function move(sides: Sides, pins: Pinned, decls: string[], seed: number): Promise<Finding | undefined> {
  const may = alone(decls).map(
    (is, i) => is && !decls.some((other, j) => j !== i && namesOf(other).some((n) => words(decls[i] ?? "").has(n))),
  );
  const all = decls.filter((_, i) => may[i]);
  const one = all[numberOf(String(all.length), seed) % all.length];
  const name = one === undefined ? undefined : namesOf(one)[0];
  if (one === undefined || name === undefined) return undefined;
  const files = ["// file side.slg", "fn unread_there() -> Int = 1;", "// file m.slg", ...decls.map((d) => (d === one ? open(d) : d))].join(
    "\n",
  );
  return sides.written(files, async (path) => {
    const said = await edit(sides, path, ["--move", `m.${name}`, "--to", "side"]);
    if (said.ended !== undefined) return said.ended === "late" ? undefined : problem(EDIT, `a move ${said.ended}`, said.said);
    // What others use says what it fails with.
    if (!said.wrote) return /does not say so/.test(said.said) ? undefined : problem(EDIT, `a move is refused: ${said.said}`, name);
    const [red] = [...redOf(await sides.engine(path))].filter((c) => pins.values.has(c.replace(/^m\./, "")));
    return red === undefined ? undefined : problem(EDIT, "a move changes an answer", `${name}: ${red}`);
  });
}

/** Whether a program answers from kept results as it does without, after one that is nearly the same. */
export async function kept(sides: Sides, root: Node, seed: number): Promise<Finding | undefined> {
  const [before, after] = [render(root), render(edited(root, seed))];
  return sides.written(before, async (path) => {
    const cache = join(dirname(path), "cache");
    mkdirSync(cache);
    const ask = async (text: string) => {
      await Bun.write(path, text);
      const args = ["test", path, "--json", "--no-mends", "--jobs", "1", ...FEW];
      const ran = await sides.run(args, { SPEC_LANG_CACHE: cache });
      const checks = replyOf(ran.out)?.result.checks;
      return checks?.map((c) => [c.check, { status: c.status, earlier: c.earlier === true }] as const);
    };
    try {
      await ask(before);
      const warm = await ask(after);
      const cold = await sides.engine(path);
      if (warm === undefined || cold.checks === undefined) return undefined;
      // A case that an earlier run found and that is false still decides, though this seed draws others.
      const earlier = new Set(warm.flatMap(([name, c]) => (c.earlier ? [name] : [])));
      const now = [...cold.checks].filter(([name]) => !earlier.has(name)).map(([name, { status }]) => [name, { status }] as const);
      const then = warm.filter(([name]) => !earlier.has(name)).map(([name, { status }]) => [name, { status }] as const);
      return sameChecks(CACHE, "a kept result is not what a run gives", new Map(now), new Map(then));
    } finally {
      rmSync(cache, { recursive: true });
    }
  });
}
