// Plants each mistake of planted/mistakes.json in the program and prints which laws and tests saw it, with the shortest
// history the toolchain found. Nothing is written: `spec-lang edit --dry-run` tries the edit and runs what it touches.
//
//   bun scripts/planted.ts [part of a name]     exits 1 when one is not seen by the law it is there for
import { join } from "node:path";
import { ROOT, toolchain } from "./slg.ts";

type Mistake = { name: string; seenBy: string; edits: { op: string; target: string; at?: string; with?: string }[] };
type Red = { check: string; diagnostic: number };
type Diagnostic = { message: string; counterexample?: { start: { reached: string[] | string }; trace: string[] } };
type Reply = { result: { checks?: { red: Red[] } }; diagnostics: Diagnostic[] };

const slg = toolchain();

function plant({ edits }: Mistake): string[] {
  const { stdout } = Bun.spawnSync([slg, "edit", "src", "-", "--dry-run", "--json"], {
    cwd: ROOT,
    stdin: Buffer.from(JSON.stringify({ edits })),
  });
  const { result, diagnostics } = JSON.parse(stdout.toString()) as Reply;
  if (!result.checks) throw new Error(`the edit does not check: ${diagnostics[0]?.message}`);
  return result.checks.red.map(({ check, diagnostic }) => {
    const found = diagnostics[diagnostic]?.counterexample;
    if (!found) return check;
    // A history starts with nothing, or from a world that was drawn and that the state laws allow.
    const { reached } = found.start;
    const calls = Array.isArray(reached) ? [...reached, ...found.trace] : ["(from a drawn world)", ...found.trace];
    return `${check}\n${calls.map((call) => `      ${call.replace(/;$/, "")}`).join("\n")}`;
  });
}

const all = (await Bun.file(join(ROOT, "planted/mistakes.json")).json()) as Mistake[];
let missed = 0;
for (const mistake of all.filter((m) => m.name.includes(process.argv[2] ?? ""))) {
  const seen = plant(mistake);
  const right = seen.some((s) => s.split("\n")[0]?.endsWith(`.${mistake.seenBy}`));
  if (!right) missed++;
  console.log(`${right ? "✔" : "✗"} ${mistake.name}${seen.map((s) => `\n    ${s}`).join("")}`);
  if (!right) console.log(`    not seen by ${mistake.seenBy}`);
}
process.exit(missed > 0 ? 1 : 0);
