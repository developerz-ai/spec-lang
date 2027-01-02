// The commands that read a whole program, besides `test`: each has to answer, whatever a program holds, and each takes the
// names that `view` lists. Five say what can be held against the engine: the rows that `edges` prints hold where they are
// pasted, `run` leaves the states as a test does, the test that a broken law brings is red, what `prove` proves no run
// breaks (asked of every program that has a claim made to be broken), `diff` finds nothing between a program and the same in
// another order, `retrace` finds in the calls of a test what is wrong with them and nothing else, and `land` calls nothing
// weaker in a program that only looks another.
import { dirname, join } from "node:path";
import type { Ran } from "../corpus/process.ts";
import { inOtherOrder, lookingOther } from "./change.ts";
import { type Did, logOf, storeOf } from "./log.ts";
import { MET } from "./program.ts";
import { HOLDS, PART } from "./rows.ts";
import { type Answer, died, FEW, type Finding, isSpent, problem, type Said, SILENT, type Sides } from "./sides.ts";
import type { Partly } from "./tally.ts";
import { isList, type Node, render } from "./tree.ts";

/** The side that a finding of these has. */
export const VERBS = "verbs";
/** That of the prover. */
export const PROVE = "prove";

const DIAGRAMS = ["class", "state", "sequence", "modules", "effects", "calls", "impact"];
/** How many names a command is asked about, and how many `edges` is: a declaration may have none. */
const NAMES = 3;
const WITH_EDGES = 8;

type Reply = {
  decls?: { decl: string; kind: string }[];
  laws?: { name: string; level: string }[];
  declarations?: { name: string; claims: { claim: string; kind: string; level: string }[] }[];
  table?: string[];
  did?: Did[];
  differs?: { line: number; test?: { edits?: { with?: string }[] } }[];
  weaker?: Weaker[];
  changed?: unknown[];
  added?: unknown[];
  gone?: unknown[];
  gaps?: { line: number; why: string }[];
  renamed?: unknown[];
  diagnostics?: { code?: string; message?: string; counterexample?: { test?: string } }[];
  /** Why there is no answer: that is one, too. */
  why?: string;
};

function replyOf(ran: Ran): Reply | undefined {
  try {
    const { result, diagnostics } = JSON.parse(ran.out.split("\n")[0] ?? "") as Reply & { result?: Reply };
    return result && { ...result, diagnostics };
  } catch {
    return undefined;
  }
}

/** Whether the call made for the claim of `name`, a law or a rule, breaks it. What it calls may have a false `@post` of its own. */
function isMet({ checks, blamed }: Answer, name: string): boolean {
  const code = checks?.get(name + MET)?.code;
  return code === "F-TEST" || (code === "E-CLAIM-POST" && blamed?.get(name + MET) === name);
}

/** Of a program with a write behind a rare condition: whether the call that meets it breaks its claim. */
export function met(answer: Answer): boolean | undefined {
  const names = [...(answer.checks?.keys() ?? [])].filter((c) => c.endsWith(MET)).map((c) => c.slice(0, -MET.length));
  return names.length === 0 ? undefined : names.some((name) => isMet(answer, name));
}

/** A law that is false though the checker has promised it: whose a row is decides who sees it and who changes it. */
export function promised({ checks }: Answer): Finding | undefined {
  const broken = [...(checks ?? [])].find(([name, { code }]) => name.endsWith(HOLDS) && code === "F-LAW");
  return broken && problem("engine", "a law is false that holds of every program with such rows", broken[0]);
}

/** What is counted beside the findings of `prove`: what it says of each claim and law, and of those that a call for a part
 * of the rows was made for. */
export type Told = { levels: (levels: string[]) => void; partly: (claims: Partly[]) => void };

/**
 * How `prove` is asked of the program with this number. A search that is cut short may tell wrongly what it left out. And
 * `--self-check`, for its own tests, takes back a proof that it calls wrong: whoever writes a program has none, so half of them
 * are asked without. One alarm of it is known to be false: a claim nobody ruled on stands at the place of the stop.
 */
export const provingOf = (index: number): string[] => {
  const budget = ["60", "500", "2000"][index % 3] ?? "";
  return ["--jobs", "1", "--runs", "10", "--budget", budget, ...(Math.floor(index / 6) % 2 === 0 ? ["--self-check"] : [])];
};

/** What `prove` proves no run breaks, neither one that is drawn nor the call made for it; and its terms are what runs do. */
export async function proofs(sides: Sides, path: string, how: string[], answer: Answer, tell: Told): Promise<Said> {
  const ran = await sides.run(["prove", path, "--json", ...how]);
  if (isSpent(ran)) return SILENT;
  const reply = replyOf(ran);
  if (ran.code === 1 && reply?.why !== undefined) return SILENT;
  if (reply === undefined || ran.code > 1) return problem(PROVE, `ends with ${ran.code}: ${died(ran)}`, ran.err || ran.out);
  const declared = reply.declarations ?? [];
  tell.levels([...declared.flatMap((d) => d.claims), ...(reply.laws ?? [])].map((c) => c.level));
  // The test of each comes to one claim: its `@post`, or the only one that is not about the size of a number.
  const readers = declared.flatMap(({ name, claims }) => {
    // `m.f1[Text]` is one of a generic `fn`.
    const call = answer.checks?.get(name.replace(/\[.*$/, "") + PART);
    const posts = claims.filter((c) => c.kind === "post");
    const meant = posts.length > 0 ? posts : claims.filter((c) => c.kind !== "fits");
    return call === undefined
      ? []
      : meant.map(({ claim, level }) => ({ claim, isProven: level === "proven", isBroken: call.status === "fail" }));
  });
  tell.partly(readers);
  const isBroken = (name: string) => answer.checks?.get(name)?.code === "F-LAW" || isMet(answer, name);
  const law = reply.laws?.find(({ name, level }) => level === "proven" && isBroken(name));
  if (law !== undefined) return problem(PROVE, "proves a law that a run breaks", law.name);
  const kept = declared.find(
    ({ name, claims }) => isMet(answer, name) && claims.some((c) => c.claim === `${name}#post` && c.level === "proven"),
  );
  if (kept !== undefined) return problem(PROVE, "proves a `@post` that a run breaks", kept.name);
  const wrong = readers.find((c) => c.isProven && c.isBroken);
  if (wrong !== undefined)
    return problem(PROVE, "proves a claim that a call for somebody who reads a part of the rows breaks", wrong.claim);
  // It holds its terms against runs itself, and says where they differ.
  const defect = reply.diagnostics?.find((d) => /^E-PROVE-(AUDIT|UNSOUND)$/.test(d.code ?? ""));
  return defect && problem(PROVE, `says ${defect.code}`, defect.message ?? "");
}

/** Some of them, from all over the program. */
const some = (all: string[], most = NAMES): string[] => all.filter((_, i) => i % Math.ceil(all.length / most) === 0);

/** What a command says of the program, to be pasted: rows that stand above the `fn` of that name, or a test. */
type Table = { name: string; table: string };

/** A test without parameters or a world of its own, and its statements. */
const TEST = /^test (t\d+) = \{\n([\s\S]*)\n\}$/;

function pasted(decls: string[], tables: Table[]): string[] {
  const all = [...decls];
  for (const { name, table } of tables) {
    const at = all.findIndex((d) => new RegExp(`^(?:@.*\\n)*(?:pub )?fn ${name}\\(`).test(d));
    if (/^test /m.test(table)) all.push(table);
    else if (at >= 0) all[at] = table + all[at];
  }
  return all;
}

/** Whether the program with these tables is one, and every row holds. */
async function rows(sides: Sides, decls: string[], tables: Table[], answer: Answer): Promise<Finding | undefined> {
  const { refused, checks } = await sides.written(pasted(decls, tables).join("\n"), (path) => sides.engine(path));
  const red = [...(checks ?? [])].find(([name, { status }]) => status !== "pass" && !answer.checks?.has(name));
  const why = refused?.[0]?.message ?? (red && `${red[1].status} ${red[1].code}`);
  if (why === undefined) return undefined;
  const said = [red?.[0] ?? "", ...tables.map((t) => t.table)].join("\n");
  return problem(VERBS, `edges, run: what it prints does not hold: ${why}`, said);
}

/** Whether each test that a broken check brought is one that is taken without a word, and is red where it is pasted. */
async function reds(sides: Sides, decls: string[], tests: string[], before: Answer): Promise<Finding | undefined> {
  const { refused, checks, warned = [] } = await sides.written([...decls, ...tests].join("\n"), (path) => sides.engine(path));
  const why = refused?.[0]?.message;
  if (why !== undefined) return problem(VERBS, `test: what a broken check brings is no test: ${why}`, tests.join("\n"));
  // What the text of the law is warned of already stands in its test as well.
  const more = warned.find((w) => !before.warned?.includes(w));
  if (more !== undefined) return problem(VERBS, `test: what a broken check brings is warned of: ${more}`, tests.join("\n"));
  const green = tests.find((t) => checks?.get(`m.${/^test (\w+)/m.exec(t)?.[1]}`)?.status === "pass");
  return green === undefined ? undefined : problem(VERBS, "test: what a broken check brings is green", green);
}

/** What is drawn by the name of the test: ids, numbers, and which goes first of several that may. */
const BY_NAME = /Id\.fresh|random\.|^(?:@.*\n)*(?:task|event) /m;

/** Whose calls `retrace` cannot follow: they draw, or go by a clock that the log would have to tell. */
const DRAWS = /Id\.fresh|random\.|now\(\)|^@on\(every|after: /m;

/**
 * What `retrace` has to say of a log: nothing, also where it begins with its `store`, and what is wrong with it once another
 * reply stands in its last line.
 */
async function retraced(ask: Ask, path: string, log: string[], store?: string): Promise<{ finding?: Finding; test?: string }> {
  const from = join(dirname(path), "calls.jsonl");
  const said = async (lines: string[]) => {
    await Bun.write(from, `${lines.join("\n")}\n`);
    return ask([0, 1, 3], ["retrace", from, path, "--json"]);
  };
  for (const lines of [log, ...(store === undefined ? [] : [[store, ...log]])]) {
    const { differs: [first] = [], gaps = [] } = (await said(lines)) ?? {};
    // The text of a value does not say whether it is a `Float` or a `Decimal` of any scale, which no store holds.
    const wrong = first ?? (lines === log ? undefined : gaps.find((g) => !g.why.includes("no store holds")));
    if (wrong !== undefined)
      return {
        finding: problem(VERBS, "retrace: a reply is not the program's, and it is", `${JSON.stringify(wrong)}\n${lines.join("\n")}`),
      };
  }
  const other = (log.at(-1) ?? "").replace(/,"(?:ok|fails)":.*$/s, ',"fails":"Never"}');
  const now = await said([...log.slice(0, -1), other]);
  if (now === undefined) return {};
  const found = now.differs?.find((d) => d.line === log.length);
  if (found === undefined && now.gaps?.length === 0)
    return { finding: problem(VERBS, "retrace: another reply is not noticed", [...log, other].join("\n")) };
  return { test: found?.test?.edits?.[0]?.with };
}

/** Makes a repository of the folder, with one commit that holds all of it. */
export function committed(dir: string): void {
  const git = [
    "git",
    "-C",
    dir,
    "-c",
    "user.name=hunt",
    "-c",
    "user.email=hunt@localhost",
    "-c",
    "commit.gpgsign=false",
    "-c",
    "maintenance.auto=false",
  ];
  for (const args of [
    ["init", "-q"],
    ["add", "."],
    ["commit", "-q", "--no-verify", "-m", "as it was"],
  ])
    Bun.spawnSync([...git, ...args]);
}

type Weaker = { decl?: string; what?: string[]; passesNow?: unknown[] };

/**
 * Whether nobody can tell of `w` that it does the same: where it has a `let` more, comes to a `foreign` body, stops wherever it is
 * called, or no world is one that the laws let be. And so few traces meet a premise by luck, which another text has at other
 * seeds. One reason besides, or a call that passes now, is a weakening all the same.
 */
export function isUntold({ what = [], passesNow = [] }: Weaker): boolean {
  const gap = /only a backend runs it$|^not compared: (?:stops: |a law rules the world out)|^E-VACUOUS: .* in sampled\(/;
  // Where it comes from is no reason, nor is what makes the gap cost a word (`untold` in verbs/src/land/weaker.rs).
  const beside = /^(?:it leans on |on it hangs |it is `pub`: others may hang on it$|it is a check$)/;
  const reasons = what.filter((said) => !beside.test(said));
  return passesNow.length === 0 && reasons.length > 0 && reasons.every((said) => gap.test(said));
}

/** Whether `land` calls something weaker in the program that only looks another. */
async function landed(ask: Ask, dir: string, decls: string[]): Promise<Finding | undefined> {
  const file = join(dir, "m.slg");
  await Bun.write(file, decls.join("\n"));
  committed(dir);
  await Bun.write(file, lookingOther(decls));
  const { weaker = [] } = (await ask([0, 1, 3], ["land", "HEAD", dir, "--json", "--jobs", "1", ...FEW])) ?? {};
  const first = weaker.find((w) => !isUntold(w));
  return first && problem(VERBS, "land: something is weaker in a program that only looks another", JSON.stringify(first).slice(0, 800));
}

/** What a command replies, when it ends with one of these codes; nothing when it was given no more time. */
type Ask = (codes: number[], args: string[]) => Promise<Reply | undefined>;

/** The first thing that one of the commands does wrong with a program that the engine has taken. */
export async function verbs(sides: Sides, tree: Node, answer: Answer): Promise<Finding | undefined> {
  if (!isList(tree)) return undefined;
  const decls = tree.items.map(render);
  const tables: Table[] = [];
  const tests: string[] = [];
  const finding = await sides.written(decls.join("\n"), async (path) => {
    let finding: Finding | undefined;
    const ask: Ask = async (codes, args) => {
      if (finding !== undefined) return undefined;
      const ran = await sides.run(args);
      if (isSpent(ran)) return undefined;
      const what = args.filter((a) => a !== path && !a.includes(";")).join(" ");
      const reply = replyOf(ran);
      // `run` ends where a contract breaks, as a test does.
      if (ran.code === 1 && (reply?.why !== undefined || (reply !== undefined && args[0] === "run"))) return undefined;
      if (!codes.includes(ran.code)) finding = problem(VERBS, `${what}: ends with ${ran.code}: ${died(ran)}`, ran.err || ran.out);
      if (reply === undefined && args.includes("--json")) finding ??= problem(VERBS, `${what}: gives no reply`, ran.out);
      return reply;
    };

    const listed = (await ask([0], ["view", path, "--json"]))?.decls ?? [];
    const called = listed.filter((d) => d.kind === "fn" || d.kind === "rule").map((d) => d.decl);
    for (const name of some(listed.map((d) => d.decl))) await ask([0], ["view", path, name, "--json"]);
    await ask([0], ["view", path, "--as", "pseudo"]);
    for (const kind of DIAGRAMS) await ask([0], ["view", path, "--as", "diagram", "--kind", kind]);
    for (const name of some(called, WITH_EDGES)) {
      const { table = [] } = (await ask([0], ["edges", path, name, "--json", ...FEW])) ?? {};
      tables.push(...table.map((t) => ({ name: name.replace(/^m\./, ""), table: t })));
    }
    // What a label hides `run` does not say.
    const states = decls.some((d) => d.includes("@pii")) ? [] : decls.flatMap((d) => /^state (\w+)/.exec(d)?.[1] ?? []);
    const passes = (test?: string) => answer.checks?.get(`m.${test}`)?.status === "pass";
    const bodies = decls.map((d) => TEST.exec(d)).flatMap((d) => (passes(d?.[1]) ? [d?.[2] ?? ""] : []));
    // The one with the most calls says the most.
    const done = bodies.sort((a, b) => b.split("\n").length - a.split("\n").length)[0];
    if (done !== undefined && states.length > 0) {
      const { did = [] } = (await ask([0], ["run", path, [done, ...states.map((s) => `${s};`)].join("\n"), "--json"])) ?? {};
      const are = did.slice(-states.length).map(({ answer }, i) => `assert ${states[i]} == ${answer};`);
      if (did.length > 0 && !BY_NAME.test(decls.join("\n")))
        tables.push({ name: "", table: ["test after_a_run = {", done, ...are, "}"].join("\n") });
      const log = DRAWS.test(decls.join("\n")) ? undefined : logOf(decls, did.slice(0, -states.length));
      if (log !== undefined && log.length > 0) {
        const { did: first = [] } = (await ask([0], ["run", path, states.map((s) => `${s};`).join("\n"), "--json"])) ?? {};
        const said = await retraced(ask, path, log, storeOf(decls, states, first));
        finding ??= said.finding;
        if (said.test !== undefined) tables.push({ name: "", table: said.test });
      }
    }
    const broken = await ask([0, 1], ["test", path, "--json", "--no-cache", "--no-mends", "--jobs", "1", ...FEW]);
    tests.push(...(broken?.diagnostics ?? []).flatMap((d) => d.counterexample?.test ?? []));
    // The checks of a program may be red, and then it says so.
    for (const name of some([...(answer.checks?.keys() ?? [])])) await ask([0, 1], ["story", path, name, ...FEW]);
    await ask([0, 1], ["test", path, "--coverage", "--no-cache", "--no-mends", "--jobs", "1", ...FEW]);

    // In a module of the same name: only the order is another.
    const turned = join(dirname(path), "turned", "m.slg");
    await Bun.write(turned, inOtherOrder(decls).join("\n"));
    const compared = await ask([0], ["diff", path, turned, "--json", "--no-cache", "--jobs", "1", ...FEW]);
    const { changed = [], added = [], gone = [], renamed = [] } = compared ?? {};
    const [differs] = [...changed, ...added, ...gone, ...renamed];
    if (differs !== undefined)
      finding ??= problem(
        VERBS,
        "diff: finds something between a program and the same in another order",
        JSON.stringify(differs).slice(0, 600),
      );
    finding ??= await landed(ask, join(dirname(path), "before"), decls);
    return finding;
  });
  const held = finding ?? (tables.length === 0 ? undefined : await rows(sides, decls, tables, answer));
  return held ?? (tests.length === 0 ? undefined : reds(sides, decls, tests, answer));
}
