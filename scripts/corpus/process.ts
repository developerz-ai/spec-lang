// Running a command and knowing what it cost. A command that gives no answer is killed with everything it started.
import type { Subprocess } from "bun";
import { ROOT } from "../lib/files.ts";
import { type Usage, usedByGroup } from "./usage.ts";

/** Seconds: `cpu` adds up every process of the command, and hardly moves with what else the machine does. */
export type Cost = { wall: number; cpu: number };

/**
 * What ends a command. In seconds: `cpu`, of the processor, by the command and all it started, so a busy machine takes no
 * answer away; `idle`, by the clock, in which it hardly used the processor: it waits for something that does not come;
 * `clock`, by the clock in all, for a machine so busy that nobody waits any longer. In GB: `memory`, which the command and
 * all it started hold at one time, or a program that keeps large worlds takes the machine from everybody.
 */
export type Limits = { cpu: number; idle: number; clock: number; memory?: number };
export type Ended = keyof Limits;
/** `ended`: which limit ended it, when one did; its exit code is 124 then, and its last error line says so. */
export type Ran = { code: number; out: string; err: string; cost: Cost; ended?: Ended };

export const BUILD_LIMITS: Limits = { cpu: 3600, idle: 300, clock: 7200 };
export const RUN_LIMITS: Limits = { cpu: 180, idle: 60, clock: 1800, memory: 8 };
/** Of an app at a shell, which answers in a tenth of a second: one that says the same for ever is known sooner. */
export const APP_LIMITS: Limits = { ...RUN_LIMITS, cpu: 20 };

/** Less than this in `Limits.idle` seconds is a runtime that wakes up now and then, not one that gets on. */
const IDLE_CPU = 0.1;
const SAMPLE_MS = 500;

type Watch = { limits: Limits; began: number; cpu: number; moved: { at: number; cpu: number }; ended?: Ended };
const running = new Map<number, Watch>();
let sampler: Timer | undefined;

const now = (): number => performance.now() / 1000;
const end = (pid: number): void => {
  try {
    process.kill(-pid, "SIGKILL");
  } catch {
    // It ended by itself a moment ago.
  }
};

/** End every command that still runs: they are not in this process's group, so an interrupt does not reach them. */
export const endAll = (): void => {
  for (const pid of running.keys()) end(pid);
};

/** The limit that a command has reached. Where the system does not say what it used, only the clock counts. */
function reached(w: Watch, at: number, used: Usage | undefined): Ended | undefined {
  if (used !== undefined) {
    if (used.bytes >= (w.limits.memory ?? Number.POSITIVE_INFINITY) * 1e9) return "memory";
    w.cpu = Math.max(w.cpu, used.seconds);
    if (w.cpu - w.moved.cpu >= IDLE_CPU) w.moved = { at, cpu: w.cpu };
    if (w.cpu >= w.limits.cpu) return "cpu";
    if (at - w.moved.at >= w.limits.idle) return "idle";
  }
  return at - w.began >= w.limits.clock ? "clock" : undefined;
}

/** One look at the system for all commands that run. */
function sample(): void {
  const used = usedByGroup();
  for (const [pid, w] of running) {
    w.ended ??= reached(w, now(), used === undefined ? undefined : (used.get(pid) ?? { seconds: 0, bytes: 0 }));
    if (w.ended !== undefined) end(pid);
  }
}

function why(ended: Ended, w: Watch): string {
  const { cpu, idle, clock, memory } = w.limits;
  if (ended === "memory") return `no answer in ${memory} GB of memory`;
  if (ended === "cpu") return `no answer in ${cpu} s of processor time`;
  if (ended === "idle") return `no answer, and ${idle} s without using the processor: it waits for what does not come`;
  return `the machine was busy: ${w.cpu.toFixed(1)} s of processor time in ${clock} s by the clock, which ended it`;
}

/** The exit code of one that is to end by itself. An app may say the same for ever: one that goes on so long is killed, and said. */
export async function endOf(child: Subprocess, what: string, seconds: number): Promise<number> {
  let isLate = false;
  const late = setTimeout(() => {
    isLate = true;
    child.kill("SIGKILL");
  }, seconds * 1000);
  const code = await child.exited;
  clearTimeout(late);
  if (isLate) throw new Error(`${what} goes on for ${seconds} s where it has to end`);
  return code;
}

/** Run a command to its end, or until it reaches a limit, or is to die: then its exit code is 137. */
export async function capture(
  command: string[],
  limits: Limits = RUN_LIMITS,
  env: Record<string, string> = {},
  cwd = ROOT,
  dies?: () => boolean,
): Promise<Ran> {
  const began = now();
  // Its own process group, so that a limit counts and ends the workers and the shells a runner starts as well.
  const child = Bun.spawn(command, {
    cwd,
    env: { ...process.env, ...env },
    stdin: "ignore",
    stdout: "pipe",
    stderr: "pipe",
    detached: true,
  });
  const watch: Watch = { limits, began, cpu: 0, moved: { at: began, cpu: 0 } };
  running.set(child.pid, watch);
  sampler ??= setInterval(sample, SAMPLE_MS);
  const killer = dies && setInterval(() => dies() && end(child.pid), 5);
  const [out, err, code] = await Promise.all([new Response(child.stdout).text(), new Response(child.stderr).text(), child.exited]);
  clearInterval(killer);
  running.delete(child.pid);
  if (running.size === 0) {
    clearInterval(sampler);
    sampler = undefined;
  }
  // What a killed command's children used is in no account of the system's: the last look knows it.
  const cpu = Math.max(Number(child.resourceUsage()?.cpuTime.total ?? 0) / 1e6, watch.cpu);
  const cost = { wall: now() - began, cpu };
  const { ended } = watch;
  if (ended === undefined) return { code, out, err, cost };
  return { code: 124, out, err: `${err}\n${why(ended, watch)}`.trimStart(), cost, ended };
}
