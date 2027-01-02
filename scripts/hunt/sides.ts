// Asking the sides about generated programs. The engine and the LIR evaluator are asked program by program, a target
// about many at once: its answers come from the judge of the corpus (../corpus/target.ts).
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { type Checks, differences, engineChecks, lastLines, sideChecks } from "../corpus/judge.ts";
import { Pool } from "../corpus/pool.ts";
import { capture, type Limits, type Ran } from "../corpus/process.ts";
import type { Program } from "../corpus/programs.ts";
import { type Diagnostic, replyOf } from "../corpus/reply.ts";
import { judgeTarget, type Run, type Side, TARGETS, versionsOf } from "../corpus/target.ts";
import { Times } from "../corpus/times.ts";
import { ROOT } from "../lib/files.ts";
import type { Placed } from "./mend.ts";
import { filesOf } from "./modules.ts";
import { offsets } from "./tree.ts";

/** What is wrong with a program: `kind` says it without names and numbers, so that two of one kind are one finding.
 *  `change`: which one of those that must not matter showed it. */
export type Finding = { side: string; kind: string; said: string; change?: string };
/** A side that was asked and came to no answer: out of time or memory, or without a form for something in the program. */
export const SILENT = "silent";
/** What a side says of a program: something wrong, nothing, or no answer at all. */
export type Said = Finding | typeof SILENT | undefined;
export type Answer = {
  checks?: Checks;
  /** The declaration that is to blame for each check that is red. */
  blamed?: Map<string, string>;
  /** The errors of a program that never ran, which says nothing against anybody. */
  refused?: Placed[];
  /** What the checker warned of, a line each. */
  warned?: string[];
  finding?: Finding;
  /** A check came to the end of its steps or its memory, which printed code has none of. */
  bounded?: boolean;
};

/** Kilobytes of memory that the toolchain gets for one program: more is a value that grows without end. */
const MEMORY = 4 << 20;

/** A program of a few hundred lines answers in a hundredth of this. */
export const LIMITS: Limits = { cpu: 20, idle: 60, clock: 600 };
/** How much is sampled: by the engine and the evaluator, and by the targets, whose judge asks for the defaults. */
export const FEW = ["--runs", "10", "--traces", "10", "--steps", "12"];
const LEAST = ["--runs", "1", "--traces", "1", "--steps", "1"];
/** Two traces of hundreds of calls: what a world and a list of steps become on the way. */
const LONG = ["--runs", "1", "--traces", "2", "--steps", "400"];

/** A message without what is of one program: names in quotes, numbers and texts. */
const general = (text: string): string =>
  text
    .replace(/`[^`]*`/g, "`..`")
    .replace(/"[^"]*"/g, '".."')
    .replace(/-?\d[\w.]*/g, "n")
    .slice(0, 160);

export const problem = (side: string, kind: string, said: string): Finding => ({
  side,
  kind: general(kind),
  // Who says nothing still ended with a number, which the name of the kind leaves out.
  said: said.trim() === "" ? kind : said,
});

/** Whether a process was stopped for the time or the memory it took, and not by what it found. */
export const isSpent = (ran: Ran): boolean => ran.ended !== undefined || /memory allocation of \d+ bytes failed/.test(ran.err);

/** How a process that answered nothing ended. */
export function died(ran: Ran): string {
  if (ran.ended !== undefined) return "gives no answer in time";
  const panic = /panicked at ([^\n]*?):\d+:\d+:\n([^\n]*)/.exec(ran.err);
  if (panic !== null) return `panics at ${panic[1]?.replaceAll("/", " ")}: ${panic[2]}`;
  return `ends with ${ran.code} and no answer: ${lastLines(ran.err, 1).join("")}`;
}

/** Codes that no run of a checked program may end with: the checker has let through what it must refuse. */
const LATE = new Set(["E-TYPE-MISMATCH", "E-TYPE-ARITY", "E-TYPE-AMBIG", "E-TYPE-MEMBER", "E-NAME-UNKNOWN", "E-INTERNAL"]);

export class Sides {
  readonly pool: Pool;
  private readonly times = new Times();
  private readonly versions = new Map<string, string>();
  private readonly own: string;
  private asked = 0;
  /** Why the targets gave no answer, once for each program that one gave none of. */
  readonly whySilent: string[] = [];

  constructor(
    readonly spec: string,
    readonly work: string,
    readonly slots: number,
  ) {
    this.pool = new Pool(slots);
    // Two hunts may go on at once.
    mkdirSync(join(work, "one"), { recursive: true });
    this.own = mkdtempSync(join(work, "one/"));
    process.on("exit", () => rmSync(this.own, { recursive: true, force: true }));
  }

  /** Writes a program down for as long as `ask` takes: `path` is its file, or the folder of its files. */
  async written<T>(text: string | Uint8Array, ask: (path: string) => Promise<T>): Promise<T> {
    const dir = join(this.own, String(this.asked++));
    const files = typeof text === "string" ? filesOf(text) : [["m.slg", text] as const];
    const program = join(dir, "program");
    mkdirSync(program, { recursive: true });
    for (const [name, of] of files) writeFileSync(join(program, name), of);
    const path = files.length === 1 ? join(program, "m.slg") : program;
    try {
      return await this.pool.run(1, () => ask(path));
    } finally {
      rmSync(dir, { recursive: true });
    }
  }

  /** Runs the toolchain with `args`; `input`: a file it reads as its standard input; `jobs`: how many share the memory. */
  run(args: string[], env: Record<string, string> = {}, input = "/dev/null", jobs = 1): Promise<Ran> {
    const bounded = `ulimit -v ${MEMORY * jobs}; from=$1; shift; exec "$@" < "$from"`;
    return capture(["bash", "-c", bounded, "_", input, this.spec, ...args], LIMITS, env);
  }

  private spoken(path: string, few: string[], jobs: string, more: string[]): Promise<Ran> {
    const args = ["test", path, "--json", "--digests", "--no-cache", "--no-mends", "--jobs", jobs, ...few, ...more];
    return this.run(args, {}, undefined, Number(jobs));
  }

  /** The engine's answer to a program. */
  async engine(path: string, few = FEW, jobs = "1", more: string[] = []): Promise<Answer> {
    const ran = await this.spoken(path, few, jobs, more);
    const reply = replyOf(ran.out);
    if (reply === undefined) {
      // As long as that, a program may well take all of its time; the memory is bounded in the engine.
      if (ran.ended !== undefined && few === LONG) return { refused: [] };
      // A timer of seconds and a step of days is work for minutes, and worlds for gigabytes: then a run of one step ends.
      if (isSpent(ran) && few === FEW && (await this.engine(path, LEAST, jobs, more)).finding === undefined) return { refused: [] };
      return { finding: problem("engine", died(ran), ran.err) };
    }
    if (reply.result.checks === undefined)
      return { refused: reply.diagnostics.filter((d: Diagnostic) => d.severity === "error") as Placed[] };
    const checks = engineChecks(reply);
    for (const [name, { code }] of checks) {
      if (code === undefined || !LATE.has(code)) continue;
      const said = reply.diagnostics.find((d) => d.code === code)?.message ?? "";
      return { checks, finding: problem("engine", `a run ends with ${code}: ${said}`, `${name}: ${said}`) };
    }
    const blamed = new Map<string, string>();
    for (const { check, diagnostic } of reply.result.checks) {
      const decl = diagnostic === undefined ? undefined : reply.diagnostics[diagnostic]?.decl;
      if (decl !== undefined) blamed.set(check, decl);
    }
    const warned = reply.diagnostics.filter((d) => /^W-/.test(d.code)).map((d) => `${d.code} ${d.message}`);
    const bounded = reply.diagnostics.some((d) => d.limit === "steps" || d.limit === "size" || d.limit === "kept");
    return { checks, blamed, warned, bounded };
  }

  /** A program in which each `fn` that another module uses says how it fails, as the checker offers to write it. */
  async declared(text: string): Promise<string> {
    const { refused = [] } = await this.written(text, (path) => this.engine(path));
    const edits = refused.flatMap((d) => (d.code === "E-FAIL-UNDECLARED" ? (d.edits ?? []) : []));
    if (edits.length === 0) return text;
    const files = filesOf(text).map(([name, of]) => {
      const offset = offsets(of);
      const here = edits.filter((e) => basename(e.at.file) === name).map((e) => ({ at: offset(e.at.start), text: e.text }));
      return [name, here.sort((a, b) => b.at - a.at).reduce((t, e) => t.slice(0, e.at) + e.text + t.slice(e.at), of)] as const;
    });
    return files.length === 1 ? (files[0]?.[1] ?? "") : files.map(([name, of]) => `// file ${name}\n${of}`).join("");
  }

  /** Whether the engine says the same with checks run at once. */
  atOnce(path: string, alone: Checks): Promise<Said> {
    return this.engineToo("jobs", "with `--jobs 4` it says something else", alone, this.engine(path, FEW, "4"));
  }

  /** Whether it says the same where nothing is made into closures: a run that notes what was reached goes by the tree. */
  byTree(path: string, alone: Checks): Promise<Said> {
    return this.engineToo("tree", "with `--coverage` it says something else", alone, this.engine(path, FEW, "1", ["--coverage"]));
  }

  /** Whether the engine and the evaluator say the same of long traces. */
  async long(path: string): Promise<Said> {
    const answer = await this.engine(path, LONG);
    if (answer.checks === undefined || answer.finding !== undefined) return askedAs("long", answer.finding ?? SILENT);
    return askedAs("long", await this.lir(path, answer.checks, LONG));
  }

  private async engineToo(side: string, kind: string, alone: Checks, asked: Promise<Answer>): Promise<Said> {
    const answer = await asked;
    // Four at once share the time, and a run that is out of it has said nothing.
    if (answer.checks === undefined) return askedAs(side, answer.finding ?? SILENT);
    return askedAs(side, answer.finding ?? sameChecks(side, kind, alone, answer.checks));
  }

  /** What the evaluator of the LIR says of a program that the engine has taken. */
  async lir(path: string, engine: Checks, counts = FEW): Promise<Said> {
    const ask = (few: string[]) => this.run(["lir", path, "--eval", "--json", "--digests", "--jobs", "1", ...few]);
    const ran = await ask(counts);
    const answered = sideChecks(ran.out);
    if (engine.size === 0 && ran.code === 0) return undefined;
    // The two count their steps each in its own way, so a run near the end of them may end in one alone.
    if (/"limit":"steps"/.test(ran.out)) return SILENT;
    // As with the engine: what is only long ends when it is asked for little.
    if (isSpent(ran) && !isSpent(await ask(LEAST))) return SILENT;
    if (answered.size === 0) {
      const refusal = /"code":"([A-Z-]+)","family":"[^"]*","message":"((?:[^"\\]|\\.)*)"/.exec(ran.out);
      if (refusal === null) return problem("lir", died(ran), ran.err);
      // What the engine says of one check, the lowering may say of the program.
      const isSaid = refusal[1] === "E-UNSUPPORTED" || [...engine.values()].some(({ code }) => code === refusal[1]);
      return isSaid ? SILENT : problem("lir", `refuses with ${refusal[1]}: ${refusal[2]}`, ran.out);
    }
    return apart(engine, answered, "lir") ?? otherCodes(engine, answered);
  }

  /** What a target says of programs that the engine has taken, of each in turn. */
  async target(target: string, texts: string[]): Promise<Said[]> {
    // Of no program the judge has no answer, and none has no halves.
    if (texts.length === 0) return [];
    const dir = join(this.own, target);
    rmSync(dir, { recursive: true, force: true });
    const programs = texts.map((text, i): Program => {
      const path = join(dir, `p${i}`);
      mkdirSync(path, { recursive: true });
      for (const [name, of] of filesOf(text)) writeFileSync(join(path, name), of);
      return { name: `p${i}`, path, expected: new Map(), refused: new Map(), warns: new Set() };
    });
    const run: Run = {
      spec: this.spec,
      work: this.work,
      force: false,
      pool: this.pool,
      slots: this.slots,
      times: this.times,
      warnings: false,
      sanitized: true,
      counts: FEW,
      lastTime: () => undefined,
      engine: async (p) => (await this.engine(p.path)).checks,
    };
    // What is kept of an answer goes by the versions, so the counts are one of them.
    const versions = this.versions.get(target) ?? `${await versionsOf(TARGETS[target] ?? [])}${FEW.join(" ")}`;
    this.versions.set(target, versions);
    const ask = (some: Program[]) => judgeTarget(run, target, some, versions);
    let sides: Map<string, Side>;
    try {
      sides = await ask(programs);
    } catch (e) {
      // One program that a printer dies of takes the answers of all others with it.
      if (programs.length === 1) return [problem(target, `does not print: ${(e as Error).message}`, (e as Error).message)];
      const half = Math.ceil(texts.length / 2);
      return [...(await this.target(target, texts.slice(0, half))), ...(await this.target(target, texts.slice(half)))];
    }
    return programs.map((p) => {
      const side = sides.get(p.name);
      const said = ofSide(target, side);
      if (said === SILENT) this.whySilent.push(whyOf(side));
      return said;
    });
  }
}

/** What was found by asking in the way that `side` does: whoever cuts it down has to ask in that way again. */
const askedAs = (side: string, said: Said): Said => (said === undefined || said === SILENT ? said : { ...said, side });

/** A finding when the engine says other things of a program than it did before `side` changed what must not matter. */
export function sameChecks(side: string, what: string, before: Checks, after: Checks): Finding | undefined {
  const [first] = differences(before, after, "then");
  return first === undefined ? undefined : problem(side, what, first);
}

/** The first difference of a side to the engine. */
function apart(engine: Checks, side: Checks, name: string): Finding | undefined {
  const [first] = differences(engine, side, name);
  return first === undefined ? undefined : problem(name, first.replace(/^[^:]*: /, "").replace(/digest.*/, ""), first);
}

/** The evaluator is a second reading of the rules, so a check that is stopped is stopped for one reason in both. */
function otherCodes(engine: Checks, side: Checks): Finding | undefined {
  for (const [name, { code }] of engine) {
    const other = side.get(name)?.code;
    // Which of two forms that nobody runs yet comes first is no answer.
    if (code !== other && code !== "E-UNSUPPORTED" && other !== "E-UNSUPPORTED")
      return problem("lir", `engine stops with ${code}, lir with ${other}`, `${name}: ${code}, ${other}`);
  }
  return undefined;
}

/** Whether the printer has no form for something in the program. */
const isRefused = (side: Side): boolean => side.problems[0] === "does not print" && side.problems.join("\n").includes("E-UNSUPPORTED");

/** Why there is no answer: what the printer has no form for, or how the clock ended it. */
export function whyOf(side: Side | undefined): string {
  const said = (side?.problems ?? ["the judge names no such program"]).join("\n");
  const [, form] = /E-UNSUPPORTED\W*(?:unsupported: )?([^\n]*)/.exec(said) ?? [];
  return form === undefined ? said.split("\n").slice(0, 2).join(": ") : `E-UNSUPPORTED: ${form}`;
}

/** What a target's side of the judge says. */
function ofSide(target: string, side: Side | undefined): Said {
  if (side === undefined || side.outcome === "unjudged" || isRefused(side)) return SILENT;
  const [first = "", ...rest] = side.problems;
  if (first === "") return undefined;
  const all = [first, ...rest].join("\n");
  const differs = /^[^:]*: (.*)$/.exec(first);
  // A build that fails has its warnings said first.
  const error = rest.find((l) => /error|Error/.test(l)) ?? rest[0] ?? "";
  return problem(target, differs === null ? `${first}: ${error}` : (differs[1] ?? "").replace(/digest.*/, ""), all);
}

export const WORK = join(ROOT, "tmp/hunt");
