// Mixed company: four people at one text, each with a program in another language, and nothing between them but lines
// of text. Plays company/*.story with four processes per step, then in every other seating, and compares what each reads
// with what every program says of the whole story when it plays all four parts itself.
//
//   bun scripts/company.ts [--print]     --print shows what each reads at the end, once
//
// The network is as bad as it may be: whoever hears somebody gets all that one ever heard, shuffled and partly twice.
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { asked } from "../../../scripts/lib/asked.ts";
import { readPoc } from "../../../scripts/lib/pocs.ts";
import { ROOT } from "./slg.ts";

const { programs } = readPoc(ROOT);
const names = Object.keys(programs);

function run(backend: string, args: string[], cwd: string): string {
  const { stdout, stderr, exitCode } = Bun.spawnSync([join(ROOT, programs[backend] ?? ""), ...args], { cwd });
  if (exitCode !== 0) throw new Error(`${backend} ${JSON.stringify(args)}: exit ${exitCode}, ${stderr.toString().trim()}`);
  return stdout.toString();
}

/** The same numbers in every run (mulberry32). */
function dice(seed: number): (below: number) => number {
  let a = seed;
  return (below) => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) % below;
  };
}

/** A line in three comes twice, and none where it was. */
export function mangled(lines: string[], roll: (below: number) => number): string[] {
  const out = lines.flatMap((l) => (roll(3) === 0 ? [l, l] : [l]));
  for (let i = out.length - 1; i > 0; i--) {
    const j = roll(i + 1);
    [out[i], out[j]] = [out[j] as string, out[i] as string];
  }
  return out;
}

const unfold = (t: string) => t.replace(/\\(.)/g, (_, c: string) => (c === "n" ? "\n" : c === "r" ? "\r" : c));

function inScratch<T>(act: (dir: string) => T): T {
  const dir = mkdtempSync(join(tmpdir(), "together-"));
  try {
    return act(dir);
  } finally {
    rmSync(dir, { recursive: true });
  }
}

/** What was read, each time somebody read, when person 1 has the first program, 2 the second and so on. */
export function perform(story: string, seating: string[]): string[] {
  const roll = dice(1);
  const backend = (who: string) => seating[Number(who) - 1] as string;
  return inScratch((dir) => {
    const act = (who: string, ...args: string[]) => run(backend(who), args, join(dir, who));
    for (const who of ["1", "2", "3", "4"]) {
      mkdirSync(join(dir, who));
      act(who, "open", who);
    }
    const read: string[] = [];
    for (const line of story.split("\n")) {
      const [who = "", verb, ...rest] = line.split(" ");
      if (verb === "edits") act(who, "edit", "--", rest[0] ?? "", rest[1] ?? "", unfold(rest.slice(2).join(" ")));
      else if (verb === "undoes") act(who, "undo");
      else if (verb === "redoes") act(who, "redo");
      else if (verb === "reads") read.push(act(who, "show").slice(0, -1));
      else if (verb === "hears") {
        for (const from of rest) act(who, "hear", "--", mangled(act(from, "say").slice(0, -1).split("\n"), roll).join("\n"));
      } else throw new Error(`no such step: ${line}`);
    }
    return read;
  });
}

if (import.meta.main) {
  let red = false;
  let reads = 0;
  for (const file of readdirSync(join(ROOT, "company")).filter((f) => f.endsWith(".story"))) {
    const story = readFileSync(join(ROOT, "company", file), "utf8").trimEnd();
    const alone = names.map((b) => inScratch((dir) => run(b, ["play", story], dir).slice(0, -1).split("\n").map(unfold)));
    const want = JSON.stringify(alone[0]);
    for (const [i, b] of names.entries()) {
      if (JSON.stringify(alone[i]) === want) continue;
      red = true;
      console.log(`  ✗ ${file}: ${b} alone reads ${JSON.stringify(alone[i])}\n    and ${names[0]} ${want}`);
    }
    for (const turn of names.keys()) {
      const seating = names.map((_, i) => names[(i + turn) % names.length] as string);
      const read = perform(story, seating);
      reads += read.length;
      const got = JSON.stringify(read);
      const right = got === want;
      red ||= !right;
      console.log(`  ${right ? "✔" : "✗"} ${file}, seated ${seating.join(", ")}`);
      if (!right) console.log(`    read ${got}\n    want ${want}`);
    }
    if (process.argv.includes("--print")) console.log(alone[0]?.at(-1));
  }
  asked(reads, "readings in company");
  process.exit(red ? 1 : 0);
}
