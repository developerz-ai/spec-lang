// What is known about the program at this moment: how far it got, and what each of its units came to.

import { isRed } from "../engine/checker.ts";
import type { Diagnostic, Fix, Opened, Ran, Replay, Unit } from "../engine/protocol.ts";

export type Verdict = {
  unit: Unit;
  index: number;
  /** Nothing yet, held on the first few traces only, or the last word. */
  state: "waiting" | "holding" | "done";
  ran: Ran | null;
  /** Of a broken one: the edits that were tried and mend it, once they were looked for. */
  mends?: Fix[];
};

export type Results = { opened: Opened; verdicts: Verdict[]; finished: boolean };

export function begin(opened: Opened): Results {
  const verdicts = opened.units.map((unit, index): Verdict => ({ unit, index, state: "waiting", ran: null }));
  return { opened, verdicts, finished: false };
}

export function broken(verdict: Verdict): boolean {
  return verdict.ran !== null && isRed(verdict.ran);
}

/** Laws first: a law speaks of every run, a test of one. */
const FIRST = ["law", "case", "property", "test"] as const;

/** The broken unit to show: `wanted` while it stays broken, else the one that says most. */
export function worst(results: Results, wanted: string | null): Verdict | null {
  const found = results.verdicts.filter(broken).sort((a, b) => FIRST.indexOf(a.unit.kind) - FIRST.indexOf(b.unit.kind));
  return found.find((v) => v.unit.decl === wanted) ?? found[0] ?? null;
}

export function diagnosticOf(verdict: Verdict): Diagnostic | null {
  return verdict.ran?.checks.find((c) => c.diagnostic)?.diagnostic ?? null;
}

/** How many calls of a trace it takes to break a law: the ones that lead to its start count. */
export function calls(replay: Replay): number {
  return replay.steps.length;
}

/** What the interpreter says of its search: the trace that broke the law, and how long it was before it was shrunk. */
export function search(diagnostic: Diagnostic): { trace: number; from: number } | null {
  const trace = diagnostic.notes.join("\n").match(/^trace (\d+) of \d+/m)?.[1];
  const from = diagnostic.counterexample?.shrunk[0];
  return trace && from !== undefined ? { trace: Number(trace) + 1, from } : null;
}
