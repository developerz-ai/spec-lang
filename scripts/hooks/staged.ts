// What a commit is asked before it is made: the tools that need a file and nothing else, each on the staged files it reads, all
// at once. It takes about a second, so it proves little: bin/check does. It reads the files as they stand, not as they are staged.
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { privateIn } from "../docs/private.ts";
import { ROOT } from "../lib/files.ts";

export type Ask = { what: string; command: string[]; cwd?: string };

/** The nearest folder above a file that has its own Biome, or none. */
function biomeOf(file: string, has: (path: string) => boolean): string | undefined {
  for (let dir = dirname(file); dir !== "."; dir = dirname(dir))
    if (has(`${dir}/biome.json`)) return has(`${dir}/node_modules/.bin/biome`) ? dir : undefined;
  return undefined;
}

/** The commands for these files. `slg`: a toolchain that is built, to read the layout of programs with. */
export function asks(files: string[], has: (path: string) => boolean, slg?: string): Ask[] {
  const of = (test: RegExp): string[] => files.filter((f) => test.test(f));
  const all: Ask[] = [];
  const add = (some: string[], ask: (some: string[]) => Ask): void => {
    if (some.length > 0) all.push(ask(some));
  };
  add(of(/^src\/crates\/.*\.rs$/), (some) => ({
    what: "rustfmt",
    command: ["rustfmt", "--check", "--quiet", "--edition", "2024", ...some],
  }));
  add(of(/^((src|editors|play|pocs\/[^/]+)\/)?bin\/|\.sh$/), (some) => ({ what: "shellcheck", command: ["shellcheck", "-x", ...some] }));
  const byFolder = Map.groupBy(of(/^(?!pocs\/[^/]+\/(gen|out)\/).*\.(ts|json)$/), (f) => biomeOf(f, has));
  for (const [dir, some] of byFolder) {
    if (dir === undefined) continue;
    const inside = some.map((f) => f.slice(dir.length + 1));
    all.push({
      what: `biome in ${dir}`,
      command: [process.execPath, "node_modules/.bin/biome", "check", "--error-on-warnings", "--no-errors-on-unmatched", ...inside],
      cwd: dir,
    });
  }
  const programs = of(/^(libs|docs\/learn|src\/corpus|play\/examples|pocs\/[^/]+\/src)\/.*\.slg$/);
  if (slg) add(programs, (some) => ({ what: "spec-lang fmt", command: [slg, "fmt", "--check", ...some] }));
  return all;
}

/** The toolchain that was built last, of whatever sources: a layout changes seldom, and nothing is built here. */
function built(): string | undefined {
  const store = join(ROOT, "tmp/toolchain");
  const all = existsSync(store) ? readdirSync(store).map((key) => join(store, key, "spec-lang")) : [];
  return all.filter((f) => existsSync(f)).sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs)[0];
}

if (import.meta.main) {
  const staged = Bun.spawnSync(["git", "diff", "--cached", "--name-only", "-z", "--diff-filter=d"], { cwd: ROOT });
  const files = staged.stdout
    .toString()
    .split("\0")
    .filter((f) => f !== "" && existsSync(join(ROOT, f)));
  const has = (path: string): boolean => existsSync(join(ROOT, path));
  const red = files.flatMap((f) => (statSync(join(ROOT, f)).isFile() ? privateIn(f, readFileSync(join(ROOT, f))) : []));
  for (const line of red) console.error(line);
  const ended = await Promise.all(
    asks(files, has, built()).map(async ({ what, command, cwd = "." }) => {
      const child = Bun.spawn(command, { cwd: join(ROOT, cwd), stdout: "pipe", stderr: "pipe" });
      const [out, err, code] = await Promise.all([new Response(child.stdout).text(), new Response(child.stderr).text(), child.exited]);
      if (code !== 0) console.error(`✗ ${what}\n${`${out}${err}`.trimEnd()}`);
      return code === 0;
    }),
  );
  if (red.length === 0 && ended.every(Boolean)) process.exit(0);
  console.error("\nnot committed. bin/check --fix mends layouts; git commit --no-verify goes past this");
  process.exit(1);
}
