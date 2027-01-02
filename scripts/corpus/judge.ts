// Comparing two sides of one program, check by check (README.md: what a side reports). Pure: the other files here do
// the work of producing the sides.

import { asked } from "../lib/asked.ts";
import type { Reply, Status } from "./reply.ts";

/** What a side says of one check. `code` is why it did not pass; `digest` is what a passing one saw. */
export type Answer = { status: Status; code?: string; digest?: string };
/** Check name to answer, in the order the side reported them. */
export type Checks = Map<string, Answer>;

const isStatus = (s: unknown): s is Status => s === "pass" || s === "fail" || s === "blocked";

/** The JSON objects of an output that may have other lines between them. */
export function objects(jsonl: string): Record<string, unknown>[] {
  return jsonl.split("\n").flatMap((line) => {
    if (!line.startsWith("{")) return [];
    try {
      return [JSON.parse(line) as Record<string, unknown>];
    } catch {
      return [];
    }
  });
}

function collect(pairs: [string, Answer][]): Checks {
  const checks: Checks = new Map();
  for (const [name, answer] of pairs) {
    if (checks.has(name)) throw new Error(`${name}: named twice`);
    checks.set(name, answer);
  }
  return checks;
}

function answer(status: Status, code: unknown, digest: unknown): Answer {
  return {
    status,
    ...(typeof code === "string" ? { code } : {}),
    ...(typeof digest === "string" ? { digest } : {}),
  };
}

/** The engine's side: what `spec-lang test --json` answers. */
export function engineChecks({ result, diagnostics }: Reply): Checks {
  const code = (at?: number) => (at === undefined ? undefined : diagnostics[at]?.code);
  return collect((result.checks ?? []).map((c) => [c.check, answer(c.status, code(c.diagnostic), c.digest)]));
}

/** Every other side: `{"check": "<name>", "status": "..."}` per line. */
export function sideChecks(jsonl: string): Checks {
  const code = (o: Record<string, unknown>) => (o.diagnostic as { code?: unknown } | null | undefined)?.code;
  return collect(
    objects(jsonl).flatMap((o): [string, Answer][] =>
      typeof o.check === "string" && isStatus(o.status) ? [[o.check, answer(o.status, code(o), o.digest)]] : [],
    ),
  );
}

/** Where a side differs from the engine, first difference first; empty when they agree. */
export function differences(engine: Checks, side: Checks, sideName: string): string[] {
  const out: string[] = [];
  for (const [name, wanted] of engine) {
    const other = side.get(name);
    if (other === undefined) out.push(`${name}: engine ${wanted.status}, ${sideName} missing`);
    else if (other.status !== wanted.status) out.push(`${name}: engine ${wanted.status}, ${sideName} ${other.status}`);
    else if (wanted.digest !== other.digest)
      out.push(`${name}: both ${wanted.status}, on other values: digest ${wanted.digest ?? "none"}, ${sideName} ${other.digest ?? "none"}`);
  }
  for (const [name, { status }] of side) if (!engine.has(name)) out.push(`${name}: engine missing, ${sideName} ${status}`);
  return out;
}

const ran = (a: Answer | undefined): boolean => a !== undefined && a.status !== "blocked";

/** How many checks came to an end, not blocked by what only a backend has. */
export const runs = (engine: Checks): number => [...engine.values()].filter(ran).length;

/** How many checks ran on both sides. One that is blocked on both is alike, and nothing was compared. */
export const compared = (engine: Checks, side: Checks): number =>
  [...engine].filter(([name, answer]) => ran(answer) && ran(side.get(name))).length;

/** The checks of a program the engine must not find green, by name: `expected.tsv`. */
export type Expected = Map<string, { status: Status; code: string }>;

const said = (a: Answer): string => (a.code === undefined ? a.status : `${a.status} ${a.code}`);

/** Where the engine is not as the program says: green, but for the checks `expected.tsv` names. */
export function unexpected(engine: Checks, expected: Expected): string[] {
  const out: string[] = [];
  for (const [name, wanted] of expected) {
    const found = engine.get(name);
    if (found === undefined) out.push(`${name}: expected.tsv names no check of the program`);
    else if (found.status !== wanted.status || found.code !== wanted.code)
      out.push(`${name}: expected ${said(wanted)}, engine ${said(found)}`);
  }
  for (const [name, found] of engine) {
    // Only a backend runs a foreign body, so a check blocked by one is as green as the engine can make it.
    const green = found.status === "pass" || (found.status === "blocked" && found.code === "B-FOREIGN");
    if (!green && !expected.has(name)) out.push(`${name}: expected pass, engine ${said(found)}`);
  }
  return out;
}

/** The codes of the diagnostics of an output, each once. */
export function codesOf(jsonl: string): string[] {
  return [...new Set(objects(jsonl).flatMap((o) => (typeof o.code === "string" ? [o.code] : [])))];
}

/** What a side that prints nothing says: the codes of its diagnostics, and their text. */
export type Refusal = { codes: string[]; why: string };

/** How a side is said to run what it must refuse. */
export const takes = (code: string): string => `must refuse this program with ${code}, and takes it`;

/** Where a side that must refuse the program with `code` does something else; empty when it refuses as it must. */
export function refusalProblems(code: string, refusal: Refusal | undefined): string[] {
  if (refusal === undefined) return [takes(code)];
  if (refusal.codes.length === 1 && refusal.codes[0] === code) return [];
  return [
    `must refuse this program with ${code}, and refuses it with ${refusal.codes.join(", ") || "no code"}`,
    ...lastLines(refusal.why, 15),
  ];
}

export const lastLines = (text: string, n: number): string[] => text.trimEnd().split("\n").slice(-n);

/** What a compiler said from its first error on: warnings may stand before it, and hide it where many follow. */
export function errorLines(text: string, n: number): string[] {
  const lines = text.trimEnd().split("\n");
  const at = lines.findIndex((l) => /^error\b|: (fatal )?error\b/.test(l));
  return at < 0 ? lastLines(text, n) : lines.slice(at, at + n);
}

/** Codes in `warns` that the program does not warn of: what it pinned is gone, and so is the line. */
export function warnsOfNothing(warns: ReadonlySet<string>, codes: string[]): string[] {
  return [...warns].filter((code) => !codes.includes(code)).map((code) => `${code}: warns names it, and the program does not warn of it`);
}

/**
 * Says how many checks were compared on a side, `here` and by the parts that run `elsewhere`. A program that is `refused` as it
 * says it is has answered and has no check to compare: where there is nothing else, those are what was asked.
 */
export function askedOn(side: string, here: number, elsewhere: number, refused: number): void {
  const what = `checks compared on ${side}`;
  if (here > 0 || refused === 0) asked(here, what, here + elsewhere);
  else if (elsewhere > 0) console.log(`asked: ${elsewhere} ${what}, 0 of them here`);
  else asked(refused, `programs refused on ${side}`);
}
