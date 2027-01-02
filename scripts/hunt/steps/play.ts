// One program and many changes of it in a row, by three ways at once. After each: the three have the same bytes, a refused one
// has left no trace, the text is laid out, the kept results are what a run without them gives, and the lock file says of each
// declaration what it was called first.
import { mkdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { type Diagnostic, replyOf } from "../../corpus/reply.ts";
import type { Rng } from "../rng.ts";
import { type Finding, problem } from "../sides.ts";
import { declsIn, drawn, type Files, type Step } from "./draw.ts";
import { Evidence } from "./ledger.ts";
import { Agent, type Came, Editor, type Env, filesIn, GONE, LOCK, put, run } from "./ways.ts";

/** The side of these findings. */
export const STEPS = "steps";
export const FEW = ["--runs", "10", "--traces", "10", "--steps", "12", "--jobs", "1"];
export const EMPTY_LOCK = '{\n  "format": 1,\n  "moves": {}\n}\n';

type Reply = {
  result: { written?: boolean; checks?: { red?: { check: string }[] }; moved?: { from: string; to: string }[] };
  diagnostics: Diagnostic[];
};
type Check = { check: string; status: string; earlier?: boolean };

const wrong = (kind: string, said: string): Finding => problem(STEPS, kind, said);

/** The first file that is another. */
export function another(one: Files, other: Files): string | undefined {
  for (const path of new Set([...one.keys(), ...other.keys()])) {
    const [a, b] = [one.get(path), other.get(path)];
    if (a !== b) return `${path}\n--- one\n${a ?? "(is not there)"}\n--- other\n${b ?? "(is not there)"}`;
  }
  return undefined;
}

/** What `test` says of a folder: each check and each diagnostic, without what it cost. */
async function tested(env: Env, dir: string, more: string[]): Promise<{ checks: Check[]; errors: string[]; died?: string }> {
  const ran = await run(env, ["test", dir, "--json", "--no-mends", ...FEW, ...more]);
  const reply = replyOf(ran.out) as { result: { checks?: Check[] }; diagnostics: Diagnostic[] } | undefined;
  if (reply === undefined) return { checks: [], errors: [], died: `${ran.code}: ${ran.err || ran.out}` };
  const errors = reply.diagnostics.filter((d) => d.severity === "error").map((d) => `${d.code} ${d.message}`);
  return { checks: reply.result.checks ?? [], errors };
}

const statuses = (checks: Check[]): string => checks.map((c) => `${c.check} ${c.status}`).join("\n");

/** What is wrong with the project as it stands in `dir`. */
export async function stands(env: Env, dir: string, red: Set<string>): Promise<Finding | undefined> {
  const laid = await run(env, ["fmt", dir, "--check"]);
  if (laid.code !== 0) return wrong("what an edit wrote is not laid out", laid.out + laid.err);
  const [warm, cold] = [await tested(env, dir, []), await tested(env, dir, ["--no-cache"])];
  if (cold.died ?? warm.died) return wrong("`test` gives no answer", cold.died ?? warm.died ?? "");
  if (cold.errors.length > 0 && cold.checks.length === 0)
    return wrong(`what an edit wrote does not check: ${cold.errors[0]}`, cold.errors.join("\n"));
  // A case that an earlier run found still decides, though this seed draws others.
  const earlier = new Set(warm.checks.filter((c) => c.earlier).map((c) => c.check));
  const [kept, fresh] = [warm.checks, cold.checks].map((all) => statuses(all.filter((c) => !earlier.has(c.check))));
  if (kept !== fresh) return wrong("a kept result is not what a run gives", `kept\n${kept}\nfresh\n${fresh}`);
  const now = new Set(cold.checks.filter((c) => c.status !== "pass").map((c) => c.check));
  const unsaid = [...red].find((check) => !now.has(check) && !earlier.has(check));
  return unsaid === undefined ? undefined : wrong("an edit calls a check red that is not", unsaid);
}

/** What the lock file has to say when each declaration has these first names. */
const lockOf = (first: Map<string, string>): string => {
  const moves = Object.fromEntries([...first].filter(([now, was]) => now !== was).sort(([a], [b]) => (a < b ? -1 : 1)));
  return `${JSON.stringify({ format: 1, moves }, null, 2)}\n`;
};

/** `next` gives the step for the program as it is, or none when it is over. */
export type Next = (files: Files, i: number) => Step | undefined;

/** How a sequence goes: `r` decides what is tried first and what waits in a session. `isProven`: `prove` is asked too. */
export async function play(
  env: Env,
  work: string,
  start: Files,
  next: Next,
  r: Rng,
  isProven = false,
): Promise<{ steps: Step[]; finding?: Finding }> {
  const [cli, mcp, lsp] = ["cli", "mcp", "lsp"].map((way) => join(work, way)) as [string, string, string];
  for (const dir of [cli, mcp, lsp]) {
    mkdirSync(dir, { recursive: true });
    put(dir, new Map([[LOCK, EMPTY_LOCK], ...start]));
  }
  const [agent, editor] = [new Agent(env, mcp), new Editor(env, lsp)];
  const steps: Step[] = [];
  const first = new Map(declsIn(filesIn(cli)).map((d) => [`${d.module}.${d.name}`, `${d.module}.${d.name}`]));
  const evidence = isProven ? new Evidence(env, join(work, "proven"), STEPS) : undefined;
  try {
    await Promise.all([agent.begin(), editor.begin()]);
    for (let i = 0; ; i++) {
      const before = filesIn(cli);
      const step = next(before, i);
      if (step === undefined) break;
      steps.push(step);
      const finding = (await one({ env, cli, agent, editor, r, first }, before, step)) ?? (await evidence?.fits(filesIn(cli)));
      if (finding !== undefined) return { steps, finding };
    }
    if (agent.waits > 0) {
      const finding = await wrote(agent, cli);
      if (finding !== undefined) return { steps, finding };
    }
    return { steps };
  } finally {
    agent.end();
    editor.end();
    rmSync(work, { recursive: true, force: true });
  }
}

type At = { env: Env; cli: string; agent: Agent; editor: Editor; r: Rng; first: Map<string, string> };

/** Puts on disk what the session of the agent has, and holds it against the folder that had every step at once. */
async function wrote(agent: Agent, cli: string): Promise<Finding | undefined> {
  const said = await agent.edit({ session: agent.session, write: true });
  if (!said.wrote) return wrong("a session of mcp is not written though each step of it is", said.why);
  const other = another(filesIn(cli), filesIn(agent.dir));
  return other === undefined ? undefined : wrong("a session of mcp leaves other files than edit step by step", other);
}

async function one({ env, cli, agent, editor, r, first }: At, before: Files, step: Step): Promise<Finding | undefined> {
  const given = JSON.stringify({ edits: step });
  const edit = async (more: string[]) => {
    const ran = await run(env, ["edit", cli, "-", "--json", ...FEW, ...more], given);
    return { ran, reply: replyOf(ran.out) as Reply | undefined };
  };
  const isTried = r.chance(0.3);
  const tried = isTried ? await edit(["--dry-run"]) : undefined;
  if (tried !== undefined) {
    const trace = another(before, filesIn(cli));
    if (trace !== undefined) return wrong("`--dry-run` leaves a trace", trace);
  }
  const { ran, reply } = await edit([]);
  if (reply === undefined || ran.code > 1) return wrong(`\`edit\` ends with ${ran.code}`, ran.err || ran.out);
  const after = filesIn(cli);
  const isWritten = reply.result.written === true;
  const errors = reply.diagnostics.filter((d) => d.severity === "error").map((d) => `${d.code} ${d.message}`);
  if (!isWritten && errors.length === 0) return wrong("`edit` writes nothing and does not say why", ran.out);
  if (tried?.reply !== undefined) {
    const [then, now] = [tried.reply, reply].map((of) =>
      JSON.stringify([of.result.checks?.red ?? [], of.diagnostics.map((d) => d.message)]),
    );
    if (then !== now) return wrong("`--dry-run` says something else than the edit", `${then}\n${now}`);
  }
  const trace = isWritten ? undefined : another(before, after);
  if (trace !== undefined) return wrong("a refused edit leaves a trace", trace);

  const finding =
    (await byAgent({ agent, r, cli }, before, step, isWritten, errors)) ?? (await byEditor(editor, step, after, isWritten, errors));
  if (finding !== undefined || !isWritten) return finding;

  // What is written inside of it goes with it.
  for (const { from, to } of reply.result.moved ?? [])
    for (const [name, was] of [...first].filter(([name]) => name === from || name.startsWith(`${from}.`))) {
      first.delete(name);
      first.set(to + name.slice(from.length), was);
    }
  const there = new Set(declsIn(after).map((d) => `${d.module}.${d.name}`));
  for (const name of [...first.keys()]) if (!there.has(name)) first.delete(name);
  for (const name of there) if (!first.has(name)) first.set(name, name);
  const lock = lockOf(first);
  if (after.get(LOCK) !== lock)
    return wrong("the lock file does not say what each was called first", `${after.get(LOCK)}\nand not\n${lock}`);
  return stands(env, cli, new Set((reply.result.checks?.red ?? []).map((c) => c.check)));
}

/** The same step as a call of the tool: at once, or in a session that is written some steps later. */
async function byAgent(
  { agent, r, cli }: Pick<At, "agent" | "r" | "cli">,
  before: Files,
  step: Step,
  isWritten: boolean,
  errors: string[],
): Promise<Finding | undefined> {
  const inSession = agent.waits > 0 || r.chance(0.4);
  // What is written beside a session is somebody else's to it: whoever does that goes on in a new one.
  if (!inSession) agent.session += "'";
  const disk = filesIn(agent.dir);
  // Now and then something that is taken back at once.
  if (inSession && r.chance(0.3)) {
    const waited = agent.waits;
    await agent.edit({
      session: agent.session,
      edits: [{ op: "add", target: declsIn(before)[0]?.module ?? "m", with: "const Undone: Int = 1;" }],
    });
    if (agent.waits > waited) await agent.edit({ session: agent.session, undo: 1, write: false });
    if (agent.waits !== waited) return wrong("undo of mcp does not take back the last call", `${agent.waits} wait, and ${waited} did`);
  }
  const waited = agent.waits;
  const said: Came = await agent.edit(inSession ? { session: agent.session, edits: step } : { edits: step });
  if (said.why.includes(GONE)) return wrong("mcp ends", said.why);
  if (said.wrote !== isWritten)
    return wrong(`mcp ${said.wrote ? "takes what edit refuses" : "refuses what edit takes"}`, `${said.why}\n${errors.join("\n")}`);
  // One that brings an error stays in a session, so that the next call can mend it.
  if (!said.wrote && agent.waits > waited) await agent.edit({ session: agent.session, undo: agent.waits - waited });
  if (inSession) {
    const early = another(disk, filesIn(agent.dir));
    if (early !== undefined) return wrong("a session of mcp writes before it is told to", early);
    return agent.waits > 0 && r.chance(0.4) ? wrote(agent, cli) : undefined;
  }
  const other = another(filesIn(cli), filesIn(agent.dir));
  return other === undefined ? undefined : wrong("mcp leaves other files than edit", other);
}

/** The same step in an editor. */
async function byEditor(editor: Editor, step: Step, after: Files, isWritten: boolean, errors: string[]): Promise<Finding | undefined> {
  const said = await editor.make(step);
  if (said === undefined) {
    editor.type(after);
    return undefined;
  }
  if (said.why.includes(GONE)) return wrong("lsp ends", said.why);
  if (said.wrote !== isWritten)
    return wrong(`lsp ${said.wrote ? "takes what edit refuses" : "refuses what edit takes"}`, `${said.why}\n${errors.join("\n")}`);
  const other = another(after, filesIn(editor.dir));
  return other === undefined ? undefined : wrong("lsp leaves other files than edit", other);
}

/** A sequence that is drawn as it goes. */
export const drawing =
  (r: Rng, most: number): Next =>
  (files, i) =>
    i >= most || declsIn(files).length === 0 ? undefined : drawn(r, files, i);

/** The same steps once more, whatever the program has become. */
export const again =
  (steps: Step[]): Next =>
  (_, i) =>
    steps[i];
