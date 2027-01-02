import { afterEach, beforeEach, expect, it } from "bun:test";
import { chmodSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ROOT } from "./lib/files.ts";

let dir: string;
beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), "slot-"));
});
afterEach(() => rmSync(dir, { recursive: true }));

/** Starts bin/slot with one place of its own, in a folder of its own. */
function slot(...command: string[]) {
  const { SLOT_HELD: _, ...env } = process.env;
  const PATH = `${dir}/bin:${env.PATH}`;
  return Bun.spawn([join(ROOT, "bin/slot"), ...command], {
    env: { ...env, PATH, SLOT_DIR: `${dir}/slots`, SLOT_PLACES: "1" },
    stdin: "ignore",
    stdout: "pipe",
    stderr: "pipe",
  });
}
const waiting = (line: string): number => readdirSync(`${dir}/slots`).filter((f) => f.startsWith(`${line}.`)).length;
const until = async (true_: () => boolean): Promise<void> => {
  for (let i = 0; i < 200 && !true_(); i++) await Bun.sleep(25);
  expect(true_()).toBe(true);
};
const log = (): string => readFileSync(`${dir}/log`, "utf8");
const say = (text: string): string[] => ["bash", "-c", `echo ${text} >> ${dir}/log`];

it("gives the command's own exit code, and leaves nothing behind", async () => {
  expect(await slot("bash", "-c", "exit 7").exited).toBe(7);
  expect(waiting("long")).toBe(0);
});

it("lets callers in by the order they came in, and goes past one that was killed", async () => {
  writeFileSync(`${dir}/log`, "");
  const holder = slot("bash", "-c", `until [ -e ${dir}/go ]; do sleep 0.05; done`);
  await until(() => readdirSync(dir).includes("slots") && readdirSync(`${dir}/slots`).includes("place-long-1") && waiting("long") === 0);
  const callers = [];
  for (const [i, name] of ["dead", "a", "b", "c"].entries()) {
    callers.push(slot(...say(name)));
    await until(() => waiting("long") === i + 1);
  }
  callers[0]?.kill("SIGKILL");
  writeFileSync(`${dir}/go`, "");
  await Promise.all([holder, ...callers].map((c) => c.exited));
  expect(log()).toBe("a\nb\nc\n");
  expect(waiting("long")).toBe(0);
}, 30_000);

it("says who has a place and who waits, to whoever asks and to whoever waits longer than a moment", async () => {
  const holder = slot("bash", "-c", `until [ -e ${dir}/go ]; do sleep 0.05; done`);
  await until(() => readdirSync(dir).includes("slots") && readdirSync(`${dir}/slots`).includes("held-long-1") && waiting("long") === 0);
  const waits = slot("bash", "-c", "echo mine");
  await until(() => waiting("long") === 1);
  writeFileSync(`${dir}/slots/quick.000000001`, `${process.pid}\n`); // as an older bin/slot has it
  const status = await new Response(slot("--status").stdout).text();
  rmSync(`${dir}/slots/quick.000000001`);
  expect(status).toMatch(/^long 1: 0 min, [^:]+: bash\nlong, waits: 0 min, [^:]+: bash\nquick 1: free\nquick, waits: process \d+\n$/);
  await Bun.sleep(7000);
  writeFileSync(`${dir}/go`, "");
  expect(await holder.exited).toBe(0);
  expect(await new Response(waits.stderr).text()).toMatch(/^slot: waits; before it:\n {2}long 1: 0 min, [^:]+: bash\nslot: waited \d+s\n$/);
}, 30_000);

it("answers a quick check while a long build holds the place", async () => {
  writeFileSync(`${dir}/log`, "");
  await Bun.write(`${dir}/bin/cargo`, `#!/bin/sh\necho "$1" >> ${dir}/log\n`);
  Bun.spawnSync(["chmod", "+x", `${dir}/bin/cargo`]);
  const holder = slot("sleep", "20");
  await until(() => readdirSync(dir).includes("slots") && readdirSync(`${dir}/slots`).includes("place-long-1") && waiting("long") === 0);
  expect(await slot("cargo", "check").exited).toBe(0);
  expect(log()).toBe("check\n");
  expect(holder.exitCode).toBeNull();
  holder.kill();
  await holder.exited;
}, 30_000);

it("keeps what it knows from others: in a folder of its owner alone, and of a program that may have been given a key only the name", async () => {
  mkdirSync(`${dir}/slots`);
  chmodSync(`${dir}/slots`, 0o755); // as an older bin/slot has left it
  const holder = slot("env", `until=${dir}/go`, "bash", "-c", 'until [ -e "$until" ]; do sleep 0.05; done', "app", "--key", "hunter2");
  await until(() => readdirSync(`${dir}/slots`).includes("held-long-1") && waiting("long") === 0);
  const waits = slot("./app", "--key", "hunter2");
  await until(() => waiting("long") === 1);
  const files = readdirSync(`${dir}/slots`).map((file) => readFileSync(`${dir}/slots/${file}`, "utf8"));
  const status = await new Response(slot("--status").stdout).text();
  expect([files.length > 3, [...files, status].filter((text) => text.includes("hunter2"))]).toEqual([true, []]);
  expect(status).toMatch(/^long 1: 0 min, [^:]+: env\nlong, waits: 0 min, [^:]+: app\n/);
  expect(statSync(`${dir}/slots`).mode & 0o777).toBe(0o700);
  waits.kill();
  writeFileSync(`${dir}/go`, "");
  await Promise.all([holder.exited, waits.exited]);
  // What this repository's own commands are asked is no secret, and says whose turn it is.
  for (const [asked, says] of [
    [["bin/no-such-command", "engine", "timer"], "bin/no-such-command engine timer"],
    [["cargo", "no-such", "--key", "hunter2"], "cargo no-such"],
  ] as const) {
    await slot(...asked).exited;
    expect(readFileSync(`${dir}/slots/held-long-1`, "utf8")).toEndWith(`\t${says}\n`);
  }
}, 30_000);
