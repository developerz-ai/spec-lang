// What `spec-lang test --json` answers, as far as the scripts here read it: one object (src/README.md, "The reply").

export type Status = "pass" | "fail" | "blocked";
export type Diagnostic = {
  severity: string;
  code: string;
  message: string;
  /** Which limit of the toolchain ended the run: how it would have ended nobody knows. */
  limit?: "steps" | "depth" | "turns" | "size" | "kept";
  decl?: string;
  span?: { start: { line: number } } | null;
  /** What should stand there, as source where it is some. */
  expected?: string;
  /** What would mend it: a text in place of another. */
  edits?: { at: { file: string; start: Place; end: Place }; text: string }[];
};
type Place = { line: number; col: number };
/** `diagnostic` is the place of what the check found in the reply's `diagnostics`; `earlier`: an earlier run had found it. */
export type Check = { check: string; status: Status; diagnostic?: number; digest?: string; earlier?: boolean };
/** A program with errors has a `stage` and nothing more. */
export type Result = {
  stage: "parse" | "check" | "test";
  settings?: { denyWarnings: boolean };
  counts?: { passed: number; failed: number; blocked: number };
  checks?: Check[];
};
export type Reply = { ok: boolean; result: Result; diagnostics: Diagnostic[] };

/** The reply an output is; none when the process ended before it gave a whole one. */
export function replyOf(output: string): Reply | undefined {
  try {
    return JSON.parse(output) as Reply;
  } catch {
    return undefined;
  }
}

/**
 * The diagnostics that keep a program from being green and that no check found: its errors, or warnings it denies.
 * `warns` are the codes of warnings it carries on purpose.
 */
export function stoppedBy({ result, diagnostics }: Reply, warns: ReadonlySet<string> = new Set()): Diagnostic[] {
  const found = new Set(result.checks?.map((c) => c.diagnostic));
  if (result.checks && !result.settings?.denyWarnings) return [];
  return diagnostics.filter((d, i) => !found.has(i) && !(d.severity === "warning" && warns.has(d.code)));
}
