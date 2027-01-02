// Three processes on one folder: one makes one edit after the other, another adds to a module of its own, and the third asks
// `test` all the while. Every program that is written checks, so whoever tests never sees one that does not, and at the end
// nothing that was said to be written is lost.
import { mkdirSync, rmSync } from "node:fs";
import { type Diagnostic, replyOf } from "../../corpus/reply.ts";
import { type Finding, problem } from "../sides.ts";
import type { Files, Step } from "./draw.ts";
import { another, EMPTY_LOCK, FEW, type Next, STEPS, stands } from "./play.ts";
import { type Env, filesIn, LOCK, put, run } from "./ways.ts";

const SIDE = "beside.slg";
const LOST = "an edit that was written is lost";
/** All but what the other writer has a hand in. */
const ownOf = (files: Files): Files => new Map([...files].filter(([path]) => path !== SIDE && path !== LOCK));

/** `asked`: how often `test` had an answer while somebody edited. A project may have no lock file yet: the first edit makes it. */
export async function both(
  env: Env,
  work: string,
  start: Files,
  next: Next,
  hasLock: boolean,
): Promise<{ steps: Step[]; asked: number; finding?: Finding }> {
  const calm = `${work}-calm`;
  for (const dir of [work, calm]) {
    mkdirSync(dir, { recursive: true });
    put(dir, new Map([...(hasLock ? [[LOCK, EMPTY_LOCK] as const] : []), ...start, [SIDE, "pub const Side: Int = 0;\n"]]));
  }
  const steps: Step[] = [];
  const written: Step[] = [];
  const added: string[] = [];
  let [isOver, asked] = [false, 0];
  let finding: Finding | undefined;
  const edit = async (step: Step, dir = work): Promise<boolean> => {
    const ran = await run(env, ["edit", dir, "-", "--json", ...FEW], JSON.stringify({ edits: step }));
    const reply = replyOf(ran.out) as { result: { written?: boolean } } | undefined;
    if (reply === undefined) finding = problem(STEPS, `an edit ends with ${ran.code} beside others`, ran.err || ran.out);
    return reply?.result.written === true;
  };
  const ask = async (): Promise<void> => {
    while (!isOver && finding === undefined) {
      const ran = await run(env, ["test", work, "--json", "--no-mends", ...FEW]);
      const reply = replyOf(ran.out);
      asked++;
      const error = reply?.diagnostics.find((d: Diagnostic) => d.severity === "error");
      if (reply === undefined) finding = problem(STEPS, `test ends with ${ran.code} beside an edit`, ran.err || ran.out);
      else if (reply.result.checks === undefined)
        finding = problem(
          STEPS,
          `test sees half an edit: ${error?.message}`,
          `${JSON.stringify(steps.at(-1))}\n${error?.code} ${error?.message}`,
        );
    }
  };
  const change = async (): Promise<void> => {
    for (let i = 0; !isOver && finding === undefined; i++) {
      const step = next(new Map([...filesIn(work)].filter(([path]) => path !== SIDE)), i);
      if (step === undefined) break;
      steps.push(step);
      if (await edit(step)) written.push(step);
    }
  };
  const add = async (): Promise<void> => {
    for (let i = 0; !isOver && finding === undefined; i++)
      if (await edit([{ op: "add", target: "beside", with: `const Side${i}: Int = ${i};` }])) added.push(`Side${i}`);
  };
  try {
    // Whoever ends early ends the others: nobody may still write when the folder goes.
    const all = [ask(), change(), add()].map((one) => one.finally(() => (isOver = true)));
    for (const one of await Promise.allSettled(all)) if (one.status === "rejected") throw one.reason;
    const left = filesIn(work).get(SIDE) ?? "";
    const lost = added.find((name) => !left.includes(`const ${name}:`));
    if (lost !== undefined) finding ??= problem(STEPS, LOST, lost);
    // Where nobody adds anything meanwhile, the same edits leave the same.
    for (const step of finding === undefined ? written : []) await edit(step, calm);
    const other = another(ownOf(filesIn(calm)), ownOf(filesIn(work)));
    if (other !== undefined) finding ??= problem(STEPS, LOST, other);
    return { steps, asked, finding: finding ?? (await stands(env, work, new Set())) };
  } finally {
    for (const dir of [work, calm]) rmSync(dir, { recursive: true, force: true });
  }
}
