// The built programs the suites ask, and the environment each is asked in.

import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";

export const ROOT = resolve(import.meta.dir, "../..");
export type Backend = { name: string; exe: string };

/** Those of poc.json, or the ones `--only a,b` names. One that is not built is an error: nobody would miss its answers. */
export function backends(argv: string[]): Backend[] {
  const i = argv.indexOf("--only");
  const only = i >= 0 ? argv[i + 1] : undefined;
  const { programs }: { programs: Record<string, string> } = JSON.parse(readFileSync(join(ROOT, "poc.json"), "utf8"));
  return (only?.split(",") ?? Object.keys(programs)).map((name) => {
    const program = programs[name];
    if (program === undefined) throw new Error(`no backend ${name}: one of ${Object.keys(programs).join(", ")}`);
    const exe = join(ROOT, program);
    if (!existsSync(exe)) throw new Error(`${name} is not built: run its bin/build, or name the others behind --only`);
    return { name, exe };
  });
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
