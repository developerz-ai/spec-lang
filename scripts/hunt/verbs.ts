// The commands that read a whole program, besides `test`: each has to answer, whatever a program holds, and each takes the
// names that `view` lists. Five say what can be held against the engine: the rows that `edges` prints hold where they are
// pasted, `run` leaves the states as a test does, the test that a broken law brings is red, what `prove` proves no run
// breaks (asked of every program that has a claim made to be broken), and `diff` finds nothing between a program and the same in another order.
import { dirname, join } from "node:path";
import type { Ran } from "../corpus/process.ts";
import { inOtherOrder } from "./change.ts";
import { MET } from "./program.ts";
import { type Answer, died, FEW, type Finding, isSpent, problem, type Said, SILENT, type Sides } from "./sides.ts";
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
  declarations?: { name: string; claims: { claim: string; level: string }[] }[];
  table?: string[];
  did?: { answer?: string }[];
  changed?: unknown[];
  added?: unknown[];
  gone?: unknown[];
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

/** What `prove` proves no run breaks, neither one that is drawn nor the call made for it; and its terms are what runs do. */
export async function proofs(sides: Sides, path: string, answer: Answer): Promise<Said> {
  const ran = await sides.run(["prove", path, "--json", "--jobs", "1", "--runs", "10", "--budget", "500"]);
  if (isSpent(ran)) return SILENT;
  const reply = replyOf(ran);
  if (ran.code === 1 && reply?.why !== undefined) return SILENT;
  if (reply === undefined || ran.code > 1) return problem(PROVE, `ends with ${ran.code}: ${died(ran)}`, ran.err || ran.out);
  // It holds its terms against runs itself, and says where they differ.
  const defect = reply.diagnostics?.find((d) => /^E-PROVE-(AUDIT|UNSOUND)$/.test(d.code ?? ""));
  if (defect !== undefined) return problem(PROVE, `says ${defect.code}`, defect.message ?? "");
  const isBroken = (name: string) => answer.checks?.get(name)?.code === "F-LAW" || isMet(answer, name);
  const law = reply.laws?.find(({ name, level }) => level === "proven" && isBroken(name));
  if (law !== undefined) return problem(PROVE, "proves a law that a run breaks", law.name);
  const kept = reply.declarations?.find(
    ({ name, claims }) => isMet(answer, name) && claims.some((c) => c.claim === `${name}#post` && c.level === "proven"),
  );
  return kept && problem(PROVE, "proves a `@post` that a run breaks", kept.name);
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
    const at = all.findIndex((d) => new RegExp(`^(?:@.*\\n)*fn ${name}\\(`).test(d));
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

/** Whether each test that a broken check brought is one, and is red where it is pasted. */
async function reds(sides: Sides, decls: string[], tests: string[]): Promise<Finding | undefined> {
  const { refused, checks } = await sides.written([...decls, ...tests].join("\n"), (path) => sides.engine(path));
  const why = refused?.[0]?.message;
  if (why !== undefined) return problem(VERBS, `test: what a broken check brings is no test: ${why}`, tests.join("\n"));
  const green = tests.find((t) => checks?.get(`m.${/^test (\w+)/m.exec(t)?.[1]}`)?.status === "pass");
  return green === undefined ? undefined : problem(VERBS, "test: what a broken check brings is green", green);
}

/** The first thing that one of the commands does wrong with a program that the engine has taken. */
export async function verbs(sides: Sides, tree: Node, answer: Answer): Promise<Finding | undefined> {
  if (!isList(tree)) return undefined;
  const decls = tree.items.map(render);
  const tables: Table[] = [];
  const tests: string[] = [];
  const finding = await sides.written(decls.join("\n"), async (path) => {
    let finding: Finding | undefined;
    /** What a command replies, when it ends with one of these codes; nothing when it was given no more time. */
    const ask = async (codes: number[], args: string[]): Promise<Reply | undefined> => {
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
    const done = decls.map((d) => TEST.exec(d)).find((d) => passes(d?.[1]))?.[2];
    if (done !== undefined && states.length > 0) {
      const { did = [] } = (await ask([0], ["run", path, [done, ...states.map((s) => `${s};`)].join("\n"), "--json"])) ?? {};
      const are = did.slice(-states.length).map(({ answer }, i) => `assert ${states[i]} == ${answer};`);
      if (did.length > 0) tables.push({ name: "", table: ["test after_a_run = {", done, ...are, "}"].join("\n") });
    }
    // What a label hides is a hole in a test, and one says itself that it holds, or runs on otherwise.
    const broken = await ask([0, 1], ["test", path, "--json", "--no-cache", "--no-mends", "--jobs", "1", ...FEW]);
    const brought = (broken?.diagnostics ?? []).flatMap((d) => d.counterexample?.test ?? []);
    tests.push(...brought.filter((t) => !/\?pii|more wait to run|a test cannot say|Both hold/.test(t)));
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
    return finding;
  });
  const held = finding ?? (tables.length === 0 ? undefined : await rows(sides, decls, tables, answer));
  return held ?? (tests.length === 0 ? undefined : reds(sides, decls, tests));
}
