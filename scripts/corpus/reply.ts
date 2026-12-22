// What `spec-lang test --json` answers, as far as the scripts here read it: one object (src/README.md, "The reply").

export type Status = "pass" | "fail" | "blocked";
export type Diagnostic = { severity: string; code: string; message: string; span?: { start: { line: number } } | null };
/** `diagnostic` is the place of what the check found in the reply's `diagnostics`. */
export type Check = { check: string; status: Status; diagnostic?: number; digest?: string };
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

/** The diagnostics that keep a program from being green and that no check found: its errors, or warnings it denies. */
export function stoppedBy({ result, diagnostics }: Reply): Diagnostic[] {
  const found = new Set(result.checks?.map((c) => c.diagnostic));
  return result.checks && !result.settings?.denyWarnings ? [] : diagnostics.filter((_, i) => !found.has(i));
}
