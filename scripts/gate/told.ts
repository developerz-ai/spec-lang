// What a job of the queue's run tells it: what is red with its log, what was green only when repeated, and what the judge took
// out of a program's `refused`, in one file that the job uploads. Usage, in GitHub Actions: bun scripts/gate/told.ts <file of --result>
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";

/** `log`: the text; `mended`: a file as it is now, null where it is gone. */
export type Told = {
  red: { leg: string; failed: string[]; log: string }[];
  flaky: string[];
  mended: Record<string, string | null>;
};

const FILE = "tmp/gate/told.json";

const text = (file: string): string | null => (existsSync(file) ? readFileSync(file, "utf8") : null);

/** Nothing when the job is green and has changed nothing: its colour says that. */
export function told(result: string, root = ROOT): Told | undefined {
  const said = JSON.parse(readFileSync(result, "utf8")) as { red: Told["red"]; flaky: string[]; mended: string[] };
  if (said.red.length + said.flaky.length + said.mended.length === 0) return undefined;
  return {
    red: said.red.map((r) => ({ ...r, log: text(r.log) ?? "" })),
    flaky: said.flaky,
    mended: Object.fromEntries(said.mended.map((file) => [file, text(join(root, file))])),
  };
}

if (import.meta.main) {
  const [result = ""] = process.argv.slice(2);
  // Without one bin/check stopped before it could say what is red; the red job says that.
  const says = existsSync(result) ? told(result) : undefined;
  if (says) writeFileSync(join(ROOT, FILE), JSON.stringify(says));
  console.log(`file=${says ? FILE : ""}`);
}
