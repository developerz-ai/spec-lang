// Runs a command at once and again after every change to a file git does not ignore; a change while it runs starts it
// anew. Without a command: the legs of the gate that read what changed, the shortest first. Usage: bin/watch --help
import { watch } from "node:fs";
import { matching } from "./gate/inputs.ts";
import { LEGS, type Leg } from "./gate/legs.ts";
import { ROOT } from "./lib/files.ts";

const HELP = `Usage: bin/watch [command]...

Runs a command now and again on every save: bin/watch bin/test engine, bin/watch src/bin/corpus f02-sums.
Without a command it waits for a change and runs the legs of bin/check that read the files which changed, the shortest
first, up to the first that is red.`;

const SETTLE_MS = 200; // an editor or a formatter writes several files at once

/** The legs that read one of the files, the shortest first. */
export function legsFor(files: string[], legs: Leg[] = LEGS): string[] {
  return legs
    .filter((l) => matching([...l.inputs, ...(l.fences ?? [])], files).length > 0)
    .sort((a, b) => a.seconds - b.seconds)
    .map((l) => l.name);
}

const ignored = (file: string): boolean =>
  file.startsWith(".git/") || Bun.spawnSync(["git", "check-ignore", "-q", "--", file], { cwd: ROOT }).exitCode === 0;

async function main(given: string[]): Promise<void> {
  const changed = new Set<string>();
  let running: Bun.Subprocess | undefined;
  let timer: Timer | undefined;

  const run = async (why: string, commands: string[][]): Promise<void> => {
    running?.kill();
    await running?.exited;
    console.log(`\x1b[2J\x1b[H${why}`);
    const started = performance.now();
    let code = 0;
    for (const command of commands) {
      const child = Bun.spawn(command, { cwd: ROOT, stdin: "ignore", stdout: "inherit", stderr: "inherit" });
      running = child;
      code = await child.exited;
      if (running !== child) return; // a later change took over
      if (code !== 0) break;
    }
    running = undefined;
    changed.clear();
    console.log(`${code === 0 ? "✔" : "✗"} ${((performance.now() - started) / 1000).toFixed(1)}s, waiting for a change`);
  };
  const start = (): void => {
    const files = [...changed];
    const what = files.length > 3 ? `${files.length} files` : files.join(", ");
    if (given.length > 0) run(`${what}: ${given.join(" ")}`, [given]);
    else {
      const legs = legsFor(files);
      run(
        `${what}: ${legs.join(", ") || "no leg reads it"}`,
        legs.map((l) => ["bin/check", l]),
      );
    }
  };

  watch(ROOT, { recursive: true }, (_, file) => {
    if (file === null || ignored(file)) return;
    changed.add(file);
    clearTimeout(timer);
    timer = setTimeout(start, SETTLE_MS);
  });
  if (given.length > 0) await run(given.join(" "), [given]);
  else console.log("waiting for a change");
}

if (import.meta.main) {
  const given = process.argv.slice(2);
  if (given[0] === "--help" || given[0] === "-h") console.log(HELP);
  else await main(given);
}
