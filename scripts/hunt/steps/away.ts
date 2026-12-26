// A program that got other names and places by a tool that knows nothing of `spec-lang.lock`, and the same with one thing less
// that it guaranteed. `land` calls nothing weaker in the first, and names what is gone from the second.
import { mkdirSync, rmSync } from "node:fs";
import { replyOf } from "../../corpus/reply.ts";
import type { Rng } from "../rng.ts";
import { type Finding, problem } from "../sides.ts";
import { committed } from "../verbs.ts";
import { type Decl, declsIn, drawn, type Files, type Step } from "./draw.ts";
import { EMPTY_LOCK, FEW, STEPS } from "./play.ts";
import { type Env, filesIn, LOCK, put, type Ran, run } from "./ways.ts";

/** What guarantees something above a declaration. */
const HOLDS = /^ *@(?:guard|access|pre|post|edge|idempotent|within|alloc|tenant)\b/gm;
/** How often a new name or place is drawn until one can be given. */
const TRIES = 12;

/** Where the clause ends that begins at `from`: behind its last bracket, and behind the line when nothing follows. */
function endOf(text: string, from: number): number {
  let [at, depth] = [text.indexOf("@", from), 0];
  for (; at < text.length; at++) {
    const c = text[at] ?? "";
    if (c === '"') while (text[++at] !== '"') if (text[at] === "\\") at++;
    if (c === "(" || c === "[" || c === "{") depth++;
    if (c === ")" || c === "]" || c === "}") depth--;
    if (depth === 0 && (c === ")" || c === "\n")) break;
  }
  const rest = /^\)? *\n/.exec(text.slice(at));
  return at + (rest?.[0].length ?? 1);
}

/** The texts that can go, each with what remains of its declaration: a clause, what a type claims, or all of a check. */
export function partsOf({ kind, text }: Decl): { gone: string; left: string }[] {
  const without = (from: number, to: number) => ({ gone: text.slice(from, to), left: text.slice(0, from) + text.slice(to) });
  // Those of its members are theirs.
  const own = /^.*(?<!=(?: \w+)? )\{$/m.exec(text);
  const head = own === null ? text : text.slice(0, own.index);
  const all = [...head.matchAll(HOLDS)].map((m) => without(m.index, endOf(text, m.index)));
  const claim = kind === "type" ? /\swhere [^;{]+?(?=;| \{)/.exec(text) : null;
  if (claim !== null) all.push(without(claim.index, claim.index + claim[0].length));
  if (kind === "law" || kind === "test") all.push(without(0, text.length));
  return all;
}

type Told = { decl: string; gone?: boolean; what: string[] }[];
/** `tighter`: what refuses more. An edge lets something be, so without one its flow does. */
type Landed = { weaker?: Told; tighter?: Told };

/** Whether a declaration got another name, and then one of its parameters or it once more. */
export function isNamedTwice(steps: Step[]): boolean {
  const named = new Set<string>();
  return steps.flat().some(({ op, target, at, to }) => {
    if (named.has(target)) return true;
    if (op === "rename") named.add(at === undefined ? target.replace(/[^.]*$/, () => to ?? "") : target);
    return false;
  });
}

/** What `land` replied. One that is none says nothing of what is weaker. */
export function landedOf({ code, out, err }: Ran): Landed | Finding {
  const reply = replyOf(out) as { result: Landed } | undefined;
  return reply?.result ?? problem(STEPS, `land ends with ${code} and gives no reply`, err || out);
}

/** `isAsked`: whether something was there to be taken away, and the program is one without it. */
export async function away(env: Env, work: string, start: Files, r: Rng): Promise<{ steps: Step[]; isAsked: boolean; finding?: Finding }> {
  const steps: Step[] = [];
  const landed = async (): Promise<Landed | Finding> => landedOf(await run(env, ["land", "HEAD", work, "--json", ...FEW]));
  mkdirSync(work, { recursive: true });
  try {
    put(work, new Map([[LOCK, EMPTY_LOCK], ...start]));
    committed(work);
    const own = () => new Map([...filesIn(work)].filter(([path]) => path.endsWith(".slg")));
    for (let [i, most] = [0, r.int(0, 3)]; i < TRIES && steps.length < most; i++) {
      const step = drawn(r, own(), i);
      if (!step.every((e) => e.op === "rename" || e.op === "move")) continue;
      const ran = await run(env, ["edit", work, "-", "--json", ...FEW], JSON.stringify({ edits: step }));
      if (ran.out.includes('"written":true')) steps.push(step);
    }
    // Whoever has `edit` has the names written down. What has another name and other parameters too is a guess without.
    if (r.chance(0.8) && !isNamedTwice(steps)) put(work, new Map([[LOCK, EMPTY_LOCK]]));
    const before = await landed();
    if ("side" in before) return { steps, isAsked: false, finding: before };
    const [first] = before.weaker ?? [];
    if (first !== undefined)
      return { steps, isAsked: false, finding: problem(STEPS, "land: something is weaker for a new name", JSON.stringify(first)) };
    const files = own();
    const parts = declsIn(files).flatMap((d) => partsOf(d).map((part) => ({ ...d, ...part })));
    if (parts.length === 0) return { steps, isAsked: false };
    const { path, module, name, text, gone, left } = r.one(parts);
    const isInTemplate = declsIn(files).some(
      (d) => (d.kind === "note" || d.kind === "kind") && d.module === module && name.startsWith(`${d.name}.`),
    );
    put(work, new Map([[path, (files.get(path) ?? "").replace(text, () => left)]]));
    if ((await run(env, ["lir", work])).code !== 0) return { steps, isAsked: false };
    const after = await landed();
    if ("side" in after) return { steps, isAsked: true, finding: after };
    const { weaker = [], tighter = [] } = after;
    const found = gone.trimStart().startsWith("@edge") ? [...weaker, ...tighter] : weaker;
    // Of what a kind or a note stands for, each declaration that uses it is told.
    const isNamed = found.some((w) => isInTemplate || w.gone || w.decl === `${module}.${name}`);
    const said = `${path}, ${name}: without\n${gone}\n${JSON.stringify(found)}`;
    return { steps, isAsked: true, finding: isNamed ? undefined : problem(STEPS, "land: nobody is told what is gone", said) };
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}
