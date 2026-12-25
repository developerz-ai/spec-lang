// The built programs the suites ask, and the environment each is asked in.

import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";

export const ROOT = resolve(import.meta.dir, "../..");
export type Backend = { name: string; exe: string };

/** Those of poc.json that are built, or the ones `--only a,b` names. */
export function backends(argv: string[]): Backend[] {
  const i = argv.indexOf("--only");
  const only = i >= 0 ? argv[i + 1] : undefined;
  const { programs }: { programs: Record<string, string> } = JSON.parse(readFileSync(join(ROOT, "poc.json"), "utf8"));
  const all = Object.entries(programs).map(([name, exe]) => ({ name, exe: join(ROOT, exe) }));
  const wanted = only ? all.filter((b) => only.split(",").includes(b.name)) : all;
  const missing = wanted.filter((b) => !existsSync(b.exe));
  for (const b of missing) console.error(`skip ${b.name}: ${b.exe} not built (run its bin/build)`);
  return wanted.filter((b) => !missing.includes(b));
}

export function baseEnv(display: string | null): Record<string, string> {
  const env: Record<string, string> = {
    PATH: process.env.PATH ?? "/usr/bin:/bin",
    HOME: process.env.HOME ?? "/tmp",
    LANG: "C.UTF-8",
    SKYHOP_RAYLIB: join(ROOT, "vendor/raylib/lib/libraylib.so"),
    SKYHOP_ASSETS: join(ROOT, "assets"),
  };
  if (display) env.DISPLAY = display;
  return env;
}
