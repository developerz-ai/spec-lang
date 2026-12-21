// Runs a command now and after every change to a file git does not ignore. A change while it runs starts it again.
// Usage: bin/watch [command]...
import { watch } from "node:fs";
import { ROOT } from "./lib/files.ts";

const command = process.argv.length > 2 ? process.argv.slice(2) : ["bin/check"];
const SETTLE_MS = 200; // an editor or a formatter writes several files at once

const ignored = (file: string): boolean =>
  file.startsWith(".git/") || Bun.spawnSync(["git", "check-ignore", "-q", "--", file], { cwd: ROOT }).exitCode === 0;

let running: Bun.Subprocess | undefined;
let timer: Timer | undefined;

async function run(why: string): Promise<void> {
  running?.kill();
  await running?.exited;
  console.log(`\x1b[2J\x1b[H${why}: ${command.join(" ")}`);
  const started = performance.now();
  const child = Bun.spawn(command, { cwd: ROOT, stdin: "ignore", stdout: "inherit", stderr: "inherit" });
  running = child;
  const code = await child.exited;
  if (running !== child) return;
  running = undefined;
  console.log(`${code === 0 ? "✔" : "✗"} ${((performance.now() - started) / 1000).toFixed(1)}s, waiting for a change`);
}

watch(ROOT, { recursive: true }, (_, file) => {
  if (file === null || ignored(file)) return;
  clearTimeout(timer);
  timer = setTimeout(() => run(file), SETTLE_MS);
});
await run("start");
