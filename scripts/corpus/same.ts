// Whether two binaries of the toolchain give one answer: the whole reply of `test` with digests, byte for byte, on every
// program of the corpus, every POC and every program of golden/, whose checks are red. A change that makes the
// interpreter faster shows with it that it changed nothing else, and that no answer hangs on the number of threads.
// Usage: src/bin/same --help.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import { dirname, join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { Tree } from "../gate/inputs.ts";
import { PRINTERS } from "../gate/sources.ts";
import { toolchain } from "../gate/toolchain.ts";
import { ROOT, treeFiles } from "../lib/files.ts";
import { Pool } from "./pool.ts";
import { capture, endAll } from "./process.ts";
import { programs } from "./programs.ts";

const HELP = `Usage: src/bin/same <binary> [program]... [--threads N]... [--full] [--jobs N]

Asks <binary>, one built before a change, and the toolchain as it is now to test every program, and compares what they
say byte for byte. A program is the end of a path: \`sheet/src\`, \`corpus/f02-sums\`.

  --threads N  how many threads the one of now uses for a program (repeatable; default: 1 and 4)
  --full       sample as much as \`test\` does; else a fifth of it, which takes about a minute on eight cores
  --jobs N     programs at once (default: every core)

SPEC_LANG=<binary> is the one of now. What <binary> said is kept in tmp/same. Exit 0 when nothing differs.`;

const FEW = ["--runs", "20", "--traces", "40"];

/** The directories that hold a program of golden/: every one with a source and no directory of the same program above. */
export function golden(files: string[]): string[] {
  const dirs = files.map((f) => /^(src\/golden\/[^/]+\/[^/]+)\/.*\.slg$/.exec(f)?.[1]).filter((d) => d !== undefined);
  return [...new Set(dirs)].sort();
}

/** Where two texts part, with what stands around it. */
export function parting(a: string, b: string): string {
  let i = 0;
  while (i < Math.min(a.length, b.length) && a[i] === b[i]) i++;
  const around = (s: string) => s.slice(Math.max(0, i - 60), i + 100).replaceAll("\n", "\\n");
  return `  was  ..${around(a)}..\n  now  ..${around(b)}..`;
}

async function said(binary: string, program: string, threads: number, few: string[]): Promise<string> {
  const command = [binary, "test", program, "--json", "--digests", "--no-mends", "--jobs", String(threads), ...few];
  const ran = await capture(command);
  if (ran.ended) throw new Error(`${program}: ${ran.err}`);
  return `exit ${ran.code}\n${ran.out}${ran.err}`;
}

async function main(): Promise<number> {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: {
      help: { type: "boolean", short: "h" },
      threads: { type: "string", multiple: true, default: ["1", "4"] },
      full: { type: "boolean", default: false },
      jobs: { type: "string", default: String(availableParallelism()) },
    },
  });
  const [given, ...names] = positionals;
  if (values.help || given === undefined) {
    console.log(HELP);
    return values.help ? 0 : 2;
  }
  const [before, now] = [resolve(given), await toolchain(new Tree())];
  const files = treeFiles();
  const all = [...programs(["lir", ...Object.keys(PRINTERS)]).map((p) => p.path), ...golden(files)];
  const chosen = names.length === 0 ? all : all.filter((p) => names.some((n) => p.endsWith(n)));
  if (chosen.length === 0) throw new Error(`no program is called ${names.join(" or ")}`);
  const few = values.full ? [] : FEW;
  const kept = join(ROOT, "tmp/same", `${Bun.hash(readFileSync(before)).toString(16)}${values.full ? "-full" : ""}`);
  const known = async (program: string) => {
    const [text, file] = [Bun.hash(sources(program, files)).toString(16), join(kept, program.replaceAll("/", "_"))];
    if (existsSync(file)) {
      const [of, ...reply] = readFileSync(file, "utf8").split("\n");
      if (of === text) return reply.join("\n");
    }
    const reply = await said(before, program, 1, few);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, `${text}\n${reply}`);
    return reply;
  };
  const pool = new Pool(Number(values.jobs));
  let differ = 0;
  await Promise.all(
    chosen.map(async (program) => {
      const was = await pool.run(1, () => known(program));
      for (const threads of values.threads.map(Number)) {
        const is = await pool.run(0, () => said(now, program, threads, few));
        if (is === was) continue;
        differ++;
        console.log(`${program}, ${threads} thread(s): not as before\n${parting(was, is)}`);
      }
    }),
  );
  console.log(
    `${chosen.length} programs, ${values.threads.join(" and ")} thread(s): ${differ === 0 ? "every reply is as before" : `${differ} differ`}`,
  );
  return differ === 0 ? 0 : 1;
}

/** What a program is: its files with their names. */
function sources(program: string, files: string[]): string {
  const own = files.filter((f) => f.startsWith(`${program}/`));
  return own.map((f) => `${f}\n${readFileSync(join(ROOT, f), "utf8")}`).join("\n");
}

if (import.meta.main) {
  process.on("SIGINT", () => {
    endAll();
    process.exit(130);
  });
  try {
    process.exitCode = await main();
  } catch (e) {
    console.error(`src/bin/same: ${(e as Error).message}`);
    process.exitCode = 2;
  }
}
