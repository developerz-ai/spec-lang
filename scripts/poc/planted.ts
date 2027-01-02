// Makes each known mistake of mistakes/table.json in a copy of the program, one at a time, and asks the checks that are there
// for it: every one of them has to be red. One whose text is not in the program, with which the checks do not run, or without
// which one of them is not green either, shows nothing: it is red here too, by its name. So is a law, or a test with parameters,
// that no row names: nothing shows that it can turn red. For one that no mistake is planted for, mistakes/unplanted.json says why.
// The program is that of the folder it is called in: a POC's src/, a library with its tests/, or modules as in src/corpus/.
// Usage, in that folder: bun <...>/scripts/poc/planted.ts [part of a name]... [--seeds 5]
//   --seeds n   asks seeds 0 to n-1 and says on how many of them each check was red; without it the seed is 0, as in the gate
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { asked } from "../lib/asked.ts";

/** A row of mistakes/table.json. A POC may keep more in it, which nothing here reads. */
export type Mistake = {
  name: string;
  /** What the program does wrong, where the name does not say it. */
  about?: string;
  /** The file in the program, below src/ where there is one, the text there, once, and what stands there instead. */
  file: string;
  from: string;
  to: string;
  /** The checks that are there for it, by their whole names. Of a table every row is asked, and one of them has to be red. */
  checks: string[];
  /** The law that it breaks, by its own name where no other has it, where seeds see that now and then only and the POC shows it in another way. */
  law?: string;
};

/** What is read of `spec-lang test --json`. */
export type Reply = {
  result: { checks?: { check: string; kind?: string; status: string; diagnostic?: number }[] };
  diagnostics: { message: string; expected?: string; found?: string; notes?: string[]; counterexample?: { trace: string[] } }[];
};

/** What of a folder is copied where, the place that the table's files are below, and what is tested. */
export function parts(folder: string): { copied: [from: string, to: string][]; files: string; tested: string } {
  if (existsSync(join(folder, "src"))) {
    const names = ["src", "libs"].filter((name) => existsSync(join(folder, name)));
    return { copied: names.map((name) => [join(folder, name), name]), files: "src", tested: "src" };
  }
  // A library is found by its name in a folder `libs`.
  const isLibrary = ["contract.slg", "vocab.slg"].some((name) => existsSync(join(folder, name)));
  const to = join(isLibrary ? "libs" : "", basename(folder));
  return { copied: [[folder, to]], files: to, tested: isLibrary ? join(to, "tests") : to };
}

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

/** The same of one that did not run, which is not green either. */
function redOrIdle(check: string, reply: Reply): string | undefined {
  try {
    return red(check, reply);
  } catch (e) {
    return (e as Error).message;
  }
}

const WANTED = "name it in a row of mistakes/table.json, or say in mistakes/unplanted.json why there is none";

/**
 * What is wrong with what a table and its reasons say of a program's laws and properties, which are asked of anything that is
 * drawn: one that no row names and no reason speaks of, and a reason for one that has a row, or that is not there.
 */
export function forgotten({ result, diagnostics }: Reply, table: Mistake[], reasons: Record<string, string>): string[] {
  // Of no checks none is forgotten, whatever the table says.
  if (!result.checks?.length) return [`no check ran, so nobody knows what is forgotten: ${diagnostics[0]?.message ?? "nothing says why"}`];
  const all = result.checks.filter((c) => c.kind === "law" || c.kind === "property").map((c) => c.check);
  const those = (law: string) => all.filter((c) => c === law || c.endsWith(`.${law}`));
  const broken = new Map(table.flatMap(({ law }) => (law ? [[law, those(law)] as const] : [])));
  const only = new Set([...broken.values()].flatMap((laws) => (laws.length === 1 ? laws : [])));
  const isNamed = (check: string) => only.has(check) || table.some((m) => m.checks.includes(check));
  return [
    ...[...broken].flatMap(([law, laws]) => {
      if (laws.length === 1) return [];
      return [
        `mistakes/table.json has the law ${law}, and ${laws.length === 0 ? "there is none" : `that is ${laws.join(" and ")}: say which`}`,
      ];
    }),
    ...all.filter((c) => !isNamed(c) && !(c in reasons)).map((c) => `no mistake shows that ${c} can turn red: ${WANTED}`),
    ...Object.keys(reasons).flatMap((c) => {
      if (!all.includes(c)) return [`mistakes/unplanted.json speaks of ${c}, which is no law and no property`];
      return isNamed(c) ? [`mistakes/unplanted.json speaks of ${c}, and a row names it`] : [];
    }),
  ];
}

/** What these checks say of a program with this seed. */
async function told(slg: string, program: string, checks: string[], seed: number): Promise<Reply> {
  const command = [slg, "test", program, ...checks, "--seed", `${seed}`, "--json", "--no-cache", "--no-mends"];
  const child = Bun.spawn(command, { stdout: "pipe", stderr: "pipe" });
  const [stdout, stderr] = await Promise.all([new Response(child.stdout).text(), new Response(child.stderr).text()]);
  if (stdout === "") throw new Error(`no reply: ${stderr}`);
  return JSON.parse(stdout) as Reply;
}

/** Where a folder has the program that is tested, as it is. */
function itself(folder: string): string {
  const { copied, tested } = parts(folder);
  const [[from, to]] = copied as [[string, string]];
  return tested.replace(to, from);
}

/** Those of these checks that are not green in the program as it is, with what they say: what is red anyway shows no mistake. */
async function redAnyway(folder: string, slg: string, checks: string[], seeds: number): Promise<Map<string, string>> {
  const all = new Map<string, string>();
  for (let seed = 0; seed < seeds && checks.length > 0; seed++) {
    const reply = await told(slg, itself(folder), checks, seed);
    for (const check of checks) {
      const says = redOrIdle(check, reply);
      if (says !== undefined) all.set(check, says);
    }
  }
  return all;
}

/** Plants one, and gives the lines to show and whether every check saw it on every seed. `anyway`: those that are red without it. */
async function ask(
  folder: string,
  slg: string,
  m: Mistake,
  seeds: number,
  anyway: Map<string, string>,
): Promise<{ seen: boolean; says: string[] }> {
  const copy = mkdtempSync(join(tmpdir(), "planted-"));
  try {
    const { copied, files, tested } = parts(folder);
    // Not the runtimes that a library has for printed programs: no check reads them.
    const isAsked = (path: string) => basename(path) !== "real";
    for (const [from, to] of copied) cpSync(from, join(copy, to), { recursive: true, filter: isAsked });
    const file = join(copy, files, m.file);
    writeFileSync(file, planted(m, readFileSync(file, "utf8")));
    if (m.checks.length === 0) throw new Error("it names no check");

    const found = m.checks.map((check) => ({ check, times: 0, says: "" }));
    for (let seed = 0; seed < seeds; seed++) {
      const reply = await told(slg, join(copy, tested), m.checks, seed);
      for (const f of found) {
        const says = red(f.check, reply);
        if (says === undefined) continue;
        f.times += 1;
        f.says ||= says;
      }
    }
    const other = m.checks.find((check) => anyway.has(check));
    if (other !== undefined) throw new Error(`${other} is not green without it either: ${anyway.get(other)}`);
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

/** The checks there are, each asked as little as can be: only their names are wanted. */
function listed(folder: string, slg: string): Reply {
  const command = [slg, "test", itself(folder), "--runs", "1", "--traces", "1", "--json", "--no-cache", "--no-mends"];
  const { stdout, stderr } = Bun.spawnSync(command, { stdout: "pipe", stderr: "pipe" });
  if (stdout.length === 0) throw new Error(`no reply: ${stderr}`);
  return JSON.parse(stdout.toString()) as Reply;
}

if (import.meta.main) {
  const { values, positionals } = parseArgs({ options: { seeds: { type: "string", default: "1" } }, allowPositionals: true });
  const seeds = Number(values.seeds);
  if (!Number.isInteger(seeds) || seeds < 1) throw new Error(`--seeds ${values.seeds}: a whole number from 1`);
  const folder = resolve(".");
  const table = JSON.parse(readFileSync(join(folder, "mistakes/table.json"), "utf8")) as Mistake[];
  const wanted = table.filter((m) => positionals.length === 0 || positionals.some((part) => m.name.includes(part)));
  const built = Bun.spawnSync([join(import.meta.dir, "../../bin/toolchain")]);
  if (!built.success) throw new Error(built.stderr.toString());
  const slg = built.stdout.toString().trim();

  const anyway = await redAnyway(folder, slg, [...new Set(wanted.flatMap((m) => m.checks))], seeds);
  const missed: string[] = [];
  for (const m of wanted) {
    const { seen, says } = await ask(folder, slg, m, seeds, anyway);
    if (!seen) missed.push(m.name);
    console.log([`${seen ? "✔" : "✗"} ${m.name}${m.about ? `: ${m.about}` : ""}`, ...says.map((l) => `    ${l}`.trimEnd())].join("\n"));
  }
  const reasons = join(folder, "mistakes/unplanted.json");
  const said: Record<string, string> = existsSync(reasons) ? JSON.parse(readFileSync(reasons, "utf8")) : {};
  const wrong = positionals.length > 0 ? [] : forgotten(listed(folder, slg), table, said);
  asked(wanted.length, "planted mistakes");
  console.log(`seen: ${wanted.length - missed.length} of ${wanted.length}`);
  if (missed.length > 0) console.error(`not seen: ${missed.join("; ")}`);
  for (const line of wrong) console.error(line);
  process.exit(missed.length > 0 || wrong.length > 0 ? 1 : 0);
}
