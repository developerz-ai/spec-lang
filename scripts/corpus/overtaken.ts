// `--fix`: a line of `refused` whose side runs the program by now is good news and no fault. The line goes, and the side is
// judged like any other. Whoever wrote the line may not know of the work that has overtaken it: the queue lands both.
import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { lock } from "../lib/lock.ts";
import { takes } from "./judge.ts";
import type { Program } from "./programs.ts";
import type { Side } from "./target.ts";

type Line = { program: string; path: string; side: string };
type Judged = { program: Pick<Program, "name" | "path">; red: string[]; sides: Pick<Side, "name" | "problems">[] };

const TAKES = new RegExp(`^${takes("\\S+")}$`);

/** The lines that the sides have overtaken; none when anything else is wrong too, which somebody has to look at first. */
export function overtaken(verdicts: Judged[]): Line[] {
  const lines: Line[] = [];
  for (const { program, red, sides } of verdicts) {
    if (red.length > 0) return [];
    for (const { name: side, problems } of sides.filter((s) => s.problems.length > 0)) {
      if (problems.length > 1 || !TAKES.test(problems[0] as string)) return [];
      lines.push({ program: program.name, path: program.path, side });
    }
  }
  return lines;
}

/** Takes them out, and a file with its last one. The judge of another language may be at the same file. */
export async function takeOut(lines: Line[], root = ROOT): Promise<void> {
  const release = await lock(join(root, "tmp/corpus/refused.lock"), () => {});
  try {
    for (const { path, side } of lines) {
      const file = join(root, path, "refused");
      const left = readFileSync(file, "utf8").replace(new RegExp(`^${side}\\s.*\\n?`, "m"), "");
      if (/^[a-z]/m.test(left)) writeFileSync(file, left);
      else rmSync(file);
    }
  } finally {
    release();
  }
}
