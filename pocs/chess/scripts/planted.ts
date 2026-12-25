// Plants each mistake of planted/mistakes.json in a copy of the program, one at a time, and counts with how many seeds a
// check goes red that is there for it.
//
//   bun scripts/planted.ts [part of a name] [--seeds 5]     exits 1 when a seed misses a mistake
import { spawn } from "node:child_process";
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { parseArgs } from "node:util";
import mistakes from "../planted/mistakes.json";

type Mistake = (typeof mistakes)[number];
type Diagnostic = {
  code: string;
  message: string;
  expected?: string;
  found?: string;
  notes: string[];
  counterexample?: { trace: string[] };
};
/** A line of `--stream`: one check that has ended, or is red and will end (`red`), or at the end the reply. */
type Said = { event?: string; check?: string; status?: string; diagnostic?: Diagnostic; diagnostics?: Diagnostic[] };

const root = resolve(import.meta.dir, "..");
const found = Bun.spawnSync([join(root, "../../bin/toolchain")]);
if (!found.success) throw new Error(found.stderr.toString());
const slg = found.stdout.toString().trim();

/** Writes the program with the mistake in it to `dir`. */
function plant({ name, in: module, edits }: Mistake, dir: string): void {
  cpSync(join(root, "src"), dir, { recursive: true });
  const file = join(dir, "chess", `${module}.slg`);
  let text = readFileSync(file, "utf8");
  for (const [old = "", now = ""] of edits) {
    if (!text.includes(old)) throw new Error(`${name}: ${module}.slg has no such text: ${old}`);
    text = text.replace(old, () => now);
  }
  writeFileSync(file, text);
}

/** What the toolchain found: the calls of a law, the arguments of a property, or what an example gave. */
function shown({ code, message, expected, found, notes, counterexample }: Diagnostic): string {
  const drawn = notes.find((n) => n.startsWith("counterexample: "));
  if (counterexample) return counterexample.trace.join(" ");
  if (drawn) return drawn.replace(/^counterexample: \w+/, "");
  return expected ? `expected ${expected}, found ${found}` : `${code}, ${message}`;
}

/** The first check that is red with this seed and what it found, or undefined. The process ends there: the search for a mend is not asked for. */
async function firstRed(
  dir: string,
  { name, seenBy }: Mistake,
  seed: number,
): Promise<{ check: string; found: string } | undefined> {
  const checks = seenBy.map((c) => `chess.${c}`);
  const args = ["test", dir, ...checks, "--no-cache", "--seed", `${seed}`, "--json", "--stream"];
  const child = spawn(slg, args, { stdio: ["ignore", "pipe", "inherit"] });
  try {
    let green = 0;
    for await (const line of createInterface({ input: child.stdout })) {
      const { event, check, status, diagnostic, diagnostics } = JSON.parse(line) as Said;
      if (event === "red") continue;
      if (check === undefined) {
        // The reply, which is the last line. Without a check before it the program was refused.
        const [refused] = diagnostics ?? [];
        if (green === 0 && !refused) throw new Error(`${name}: no check ran, and nothing says why`);
        return green === 0 && refused ? { check: "no check runs", found: shown(refused) } : undefined;
      }
      if (status === "fail" && diagnostic) return { check, found: shown(diagnostic) };
      if (status !== "pass") throw new Error(`${name}: ${check} is ${status}`);
      green++;
    }
    throw new Error(`${name}: spec-lang gave no reply`);
  } finally {
    child.kill();
  }
}

const { values, positionals } = parseArgs({
  options: { seeds: { type: "string", default: "5" } },
  allowPositionals: true,
});
let missed = 0;
for (const mistake of mistakes.filter((m) => m.name.includes(positionals[0] ?? ""))) {
  const dir = mkdtempSync(join(tmpdir(), "chess-planted-"));
  try {
    plant(mistake, dir);
    const seen: { check: string; found: string }[] = [];
    // An example says the same with every seed.
    const seeds = mistake.seenBy.some((c) => c.startsWith("laws.") || c === "tests.reach") ? Number(values.seeds) : 1;
    for (let seed = 0; seed < seeds; seed++) {
      const red = await firstRed(dir, mistake, seed);
      if (red) seen.push(red);
    }
    if (seen.length < seeds) missed++;
    console.log(
      `${seen.length === seeds ? "✔" : "✗"} ${seen.length} of ${seeds}  ${mistake.name}: ${[...new Set(seen.map((s) => s.check))].join(", ")}`,
    );
    if (seen[0]) console.log(`    ${seen[0].found}`);
  } finally {
    rmSync(dir, { recursive: true });
  }
}
process.exit(missed === 0 ? 0 : 1);
