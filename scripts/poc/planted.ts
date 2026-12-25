// Makes each known mistake of mistakes/table.json in a copy of the program, one at a time, and asks the checks that are there
// for it: every one of them has to be red. One whose text is not in the program, or with which the checks do not run, shows
// nothing: it is red here too, by its name.
// Usage, in the POC's folder: bun ../../scripts/poc/planted.ts [part of a name]... [--seeds 5]
//   --seeds n   asks seeds 0 to n-1 and says on how many of them each check was red; without it the seed is 0, as in the gate
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { asked } from "../lib/asked.ts";

/** A row of mistakes/table.json. A POC may keep more in it, which nothing here reads. */
export type Mistake = {
  name: string;
  /** What the program does wrong, where the name does not say it. */
  about?: string;
  /** The file below src/, the text there, once, and what stands there instead. */
  file: string;
  from: string;
  to: string;
  /** The checks that are there for it, by their whole names. Of a table every row is asked, and one of them has to be red. */
  checks: string[];
};

/** What is read of `spec-lang test --json`. */
export type Reply = {
  result: { checks?: { check: string; status: string; diagnostic?: number }[] };
  diagnostics: { message: string; expected?: string; found?: string; notes?: string[]; counterexample?: { trace: string[] } }[];
};

/** The text with the mistake in it. */
export function planted({ file, from, to }: Mistake, text: string): string {
  const parts = text.split(from);
  if (parts.length !== 2) throw new Error(`its text stands ${parts.length - 1} times in ${file}, not once`);
  return parts.join(to);
}

/** What the red check says, or undefined when it is not red. A check that did not run is an error, whatever the reason. */
export function red(check: string, { result, diagnostics }: Reply): string | undefined {
  // A table has a check for each row, `name (row)` or `name case[1]`.
  const rows = (result.checks ?? []).filter((c) => c.check === check || c.check.startsWith(`${check} `));
  const idle = rows.find((c) => c.status !== "pass" && c.status !== "fail");
  if (rows.length === 0 || idle)
    throw new Error(`${check} ${idle ? `is ${idle.status}` : "did not run"}: ${diagnostics[0]?.message ?? "nothing says why"}`);
  const failed = rows.find((c) => c.status === "fail");
  if (!failed) return undefined;
  const { message, expected, found, notes = [], counterexample } = diagnostics[failed.diagnostic ?? -1] ?? { message: "red" };
  if (counterexample) return counterexample.trace.join("\n");
  return notes.find((n) => n.startsWith("counterexample: ")) ?? (expected ? `expected ${expected}, found ${found}` : message);
}

/** Plants one, and gives the lines to show and whether every check saw it on every seed. */
async function ask(poc: string, slg: string, m: Mistake, seeds: number): Promise<{ seen: boolean; says: string[] }> {
  const copy = mkdtempSync(join(tmpdir(), "planted-"));
  try {
    cpSync(join(poc, "src"), join(copy, "src"), { recursive: true });
    if (existsSync(join(poc, "libs"))) cpSync(join(poc, "libs"), join(copy, "libs"), { recursive: true });
    const file = join(copy, "src", m.file);
    writeFileSync(file, planted(m, readFileSync(file, "utf8")));
    if (m.checks.length === 0) throw new Error("it names no check");

    const found = m.checks.map((check) => ({ check, times: 0, says: "" }));
    for (let seed = 0; seed < seeds; seed++) {
      const command = [slg, "test", join(copy, "src"), ...m.checks, "--seed", `${seed}`, "--json", "--no-cache", "--no-mends"];
      const child = Bun.spawn(command, { stdout: "pipe", stderr: "pipe" });
      const [stdout, stderr] = await Promise.all([new Response(child.stdout).text(), new Response(child.stderr).text()]);
      if (stdout === "") throw new Error(`no reply: ${stderr}`);
      const reply = JSON.parse(stdout) as Reply;
      for (const f of found) {
        const says = red(f.check, reply);
        if (says === undefined) continue;
        f.times += 1;
        f.says ||= says;
      }
    }
    const of = seeds > 1 ? (times: number) => ` on ${times} of ${seeds} seeds` : () => "";
    return {
      seen: found.every((f) => f.times === seeds),
      says: found.flatMap((f) => [
        `${f.times > 0 ? "red" : "NOT RED"}${of(f.times)}: ${f.check}`,
        ...f.says.split("\n").map((l) => `  ${l}`),
      ]),
    };
  } catch (e) {
    return { seen: false, says: [`SHOWS NOTHING: ${e instanceof Error ? e.message : e}`] };
  } finally {
    rmSync(copy, { recursive: true });
  }
}

if (import.meta.main) {
  const { values, positionals } = parseArgs({ options: { seeds: { type: "string", default: "1" } }, allowPositionals: true });
  const seeds = Number(values.seeds);
  if (!Number.isInteger(seeds) || seeds < 1) throw new Error(`--seeds ${values.seeds}: a whole number from 1`);
  const poc = resolve(".");
  const table = JSON.parse(readFileSync(join(poc, "mistakes/table.json"), "utf8")) as Mistake[];
  const wanted = table.filter((m) => positionals.length === 0 || positionals.some((part) => m.name.includes(part)));
  const built = Bun.spawnSync([join(import.meta.dir, "../../bin/toolchain")]);
  if (!built.success) throw new Error(built.stderr.toString());

  const missed: string[] = [];
  for (const m of wanted) {
    const { seen, says } = await ask(poc, built.stdout.toString().trim(), m, seeds);
    if (!seen) missed.push(m.name);
    console.log([`${seen ? "✔" : "✗"} ${m.name}${m.about ? `: ${m.about}` : ""}`, ...says.map((l) => `    ${l}`.trimEnd())].join("\n"));
  }
  asked(wanted.length, "planted mistakes");
  console.log(`seen: ${wanted.length - missed.length} of ${wanted.length}`);
  if (missed.length > 0) console.error(`not seen: ${missed.join("; ")}`);
  process.exit(missed.length > 0 ? 1 : 0);
}
