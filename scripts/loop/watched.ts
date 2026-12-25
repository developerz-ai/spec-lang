// What `bin/loop` times, and how: a command after a save, until the first line that says what is wrong and until its end.
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";

export type Step = string[];

export const COPIES = join(ROOT, "tmp/loop");

/** A line of `spec-lang test` that says what is wrong, the early word before a case is made small among them. */
export const SAYS = /^\s*(error\[|FAIL\b|red: )/;

/** Seconds: until the first line that says what is wrong, until the end, and of the processor. */
export type Took = { first?: number; end: number; cpu: number; line?: string; code: number };

/** Runs `steps` up to the first that fails, and watches for a line that `says` what is wrong. */
export async function watched(steps: Step[], cwd: string, says: RegExp, env: Record<string, string> = {}): Promise<Took> {
  const began = performance.now();
  const now = () => (performance.now() - began) / 1000;
  const took: Took = { end: 0, cpu: 0, code: 0 };
  const read = async (stream: ReadableStream<Uint8Array>) => {
    const text = new TextDecoder();
    let rest = "";
    for await (const part of stream) {
      const lines = (rest + text.decode(part, { stream: true })).split("\n");
      rest = lines.pop() ?? "";
      const line = took.line === undefined ? lines.find((l) => says.test(l)) : undefined;
      if (line !== undefined) Object.assign(took, { first: now(), line: line.trim() });
    }
    if (took.line === undefined && says.test(rest)) Object.assign(took, { first: now(), line: rest.trim() });
  };
  for (const command of steps) {
    const child = Bun.spawn(command, {
      cwd,
      env: { ...process.env, NO_COLOR: "1", ...env },
      stdin: "ignore",
      stdout: "pipe",
      stderr: "pipe",
    });
    await Promise.all([read(child.stdout), read(child.stderr)]);
    took.code = await child.exited;
    took.cpu += Number(child.resourceUsage()?.cpuTime.total ?? 0) / 1e6;
    if (took.code !== 0) break;
  }
  took.end = now();
  return took;
}

export const median = (xs: number[]): number => xs.toSorted((a, b) => a - b)[Math.floor(xs.length / 2)] ?? Number.NaN;

export const seconds = (n: number): string => (Number.isFinite(n) ? n.toFixed(3) : "missed");
