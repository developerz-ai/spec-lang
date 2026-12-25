// A task of the trials: what somebody wants, the calls that answer for it, and the checks that its author never sees.
// The checks are said once, in no language, so every arm is asked the same.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

export type Type = "Int" | "Text";
export type Value = number | string;
export type Step = { call: string; with: Value[]; gives?: Value; fails?: string } | { after: string };

export type Task = {
  name: string;
  /** The module that has the calls. */
  module: string;
  says: string[];
  calls: Record<string, { takes: Record<string, Type>; gives?: Type }>;
  hidden: Record<string, Step[]>;
};

const TASKS = join(import.meta.dir, "tasks");

export function taskNames(): string[] {
  return readdirSync(TASKS)
    .filter((f) => f.endsWith(".json"))
    .map((f) => f.slice(0, -".json".length))
    .sort();
}

export function readTask(name: string): Task {
  if (!taskNames().includes(name)) throw new Error(`no task ${name}: one of ${taskNames().join(", ")}`);
  const task = { name, ...JSON.parse(readFileSync(join(TASKS, `${name}.json`), "utf8")) } as Task;
  if (Object.keys(task.hidden).length === 0) throw new Error(`${name} has no hidden check: every answer would be correct`);
  for (const [check, steps] of Object.entries(task.hidden)) {
    if (steps.length === 0) throw new Error(`${name}.${check} calls nothing`);
    for (const step of steps) {
      if ("after" in step) milliseconds(step.after);
      else if (Object.keys(task.calls[step.call]?.takes ?? {}).length !== step.with.length)
        throw new Error(`${name}.${check}: ${step.call}(${step.with.join(", ")}) is no call of the task`);
    }
  }
  return task;
}

/** `15min` in milliseconds. */
export function milliseconds(time: string): number {
  const units: Record<string, number> = { ms: 1, s: 1000, min: 60_000, h: 3_600_000, d: 86_400_000 };
  const [, n, unit = ""] = /^(\d+)(ms|s|min|h|d)$/.exec(time) ?? [];
  const size = units[unit];
  if (n === undefined || size === undefined) throw new Error(`${time} is no time`);
  return Number(n) * size;
}
