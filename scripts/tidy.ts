// Says what the project holds on the disk and can build again, and frees it. Usage: bin/tidy --help
import { existsSync, lstatSync, readdirSync, rmSync } from "node:fs";
import { basename, dirname, isAbsolute, join, relative } from "node:path";
import { parseArgs } from "node:util";
import { ROOT } from "./lib/files.ts";
import { takeFile } from "./lib/flock.ts";
import { tryLock } from "./lib/lock.ts";

const HELP = `Usage: bin/tidy [--minutes N] [--dry-run]
       bin/tidy --all [--dry-run]

Says what this project holds on the disk and can build again: here, in the queue (tmp/queue) and in the worktrees of agents (.claude/worktrees).
Then it frees what nothing reads any more. Cargo keeps every unit it ever built, and after a change of a profile or of
Rust each stands there twice; tests leave their folders in src/target/tmp. The newest of each product stays, and all that was
written in the last N minutes (default 45).

  --all        frees all of it: build folders, node_modules, what the printed projects built, and the results of tests
               that spec-lang keeps for every project of yours. The next build and the next tests start from nothing
  --dry-run    only says it

Only folders that git ignores are touched, and of tmp/ only what was built in it. A folder where cargo builds, or where
a landing is checked, is left as it is.`;

/** A folder that cargo made for one product with one set of flags. `of`: what names the product. */
export type Unit = { path: string; of: string; newest: number; bytes: number };

/** All but the newest unit of each product, without those written since. */
export function superseded(units: Unit[], since: number): Unit[] {
  const newest = new Map<string, Unit>();
  for (const u of units) if (u.newest > (newest.get(u.of)?.newest ?? -1)) newest.set(u.of, u);
  return units.filter((u) => newest.get(u.of) !== u && u.newest < since);
}

const HASH = /[-.][0-9a-z]{13,}/g;

function unit(path: string, of?: string): Unit {
  let [newest, bytes] = [0, 0];
  const names = new Set<string>();
  for (const entry of readdirSync(path, { recursive: true, withFileTypes: true })) {
    if (entry.isDirectory()) continue;
    const stat = lstatSync(join(entry.parentPath, entry.name), { throwIfNoEntry: false });
    if (!stat) continue; // a build that runs takes files away
    newest = Math.max(newest, stat.mtimeMs);
    bytes += stat.blocks * 512;
    names.add(entry.name.replace(HASH, ""));
  }
  return { path, of: of ?? `${dirname(path)} ${[...names].sort().join(" ")}`, newest, bytes };
}

const folders = (dir: string): string[] =>
  existsSync(dir)
    ? readdirSync(dir, { withFileTypes: true })
        .filter((e) => e.isDirectory())
        .map((e) => join(dir, e.name))
    : [];

/** Takes every lock that a cargo takes to build in the folder, so that none does and one that starts waits; or none of them. */
function takeCargos(profile: string): (() => void) | undefined {
  const taken: (() => void)[] = [];
  const release = () => {
    for (const r of taken) r();
  };
  for (const name of new Set([".cargo-lock", ...readdirSync(profile).filter((f) => /^\.cargo.*lock$/.test(f))])) {
    const one = takeFile(join(profile, name));
    if (!one) {
      release();
      return undefined;
    }
    taken.push(one);
  }
  return release;
}

/** What a target folder was freed of, in bytes, and the folders in it where a cargo builds: those stay as they are. */
export type Tidied = { freed: number; busy: string[] };
export type How = { minutes?: number; dryRun?: boolean };

const isProfile = (dir: string): boolean => existsSync(join(dir, "build"));

/** Target folders that tests made for cargos of their own. */
const nested = (dir: string, depth = 2): string[] =>
  folders(dir).flatMap((d) => (basename(d) === "target" && folders(d).some(isProfile) ? [d] : depth > 0 ? nested(d, depth - 1) : []));

/** Takes out of a target folder what is superseded, and what tests left that has not been used since. */
export function tidy(target: string, { minutes = 45, dryRun = false }: How = {}): Tidied {
  const since = Date.now() - minutes * 60_000;
  const all: Tidied = { freed: 0, busy: [] };
  const remove = ({ path, bytes }: Unit) => {
    if (!dryRun) rmSync(path, { recursive: true, force: true });
    all.freed += bytes;
  };
  for (const dir of folders(join(target, "tmp"))) {
    const left = unit(dir);
    if (left.newest < since) remove(left);
    else
      for (const own of nested(dir)) {
        const { freed, busy } = tidy(own, { minutes, dryRun });
        all.freed += freed;
        all.busy.push(...busy);
      }
  }
  for (const profile of folders(target).filter(isProfile)) {
    const release = takeCargos(profile);
    if (!release) {
      all.busy.push(profile);
      continue;
    }
    try {
      const built = folders(join(profile, "build")).filter((crate) => basename(crate).startsWith("spec-lang"));
      const units = built.flatMap(folders).map((path) => unit(path));
      const incremental = folders(join(profile, "incremental")).map((path) => unit(path, path.slice(0, path.lastIndexOf("-"))));
      for (const old of [...superseded(units, since), ...superseded(incremental, since)]) remove(old);
    } finally {
      release();
    }
  }
  return all;
}

/** Empties a folder of what was built in it; a folder where a cargo builds is left, and given back. */
function empty(built: string): string[] {
  const busy: string[] = [];
  for (const dir of basename(built) === "target" ? folders(built).filter(isProfile) : []) {
    const release = takeCargos(dir);
    if (!release) {
      busy.push(dir);
      continue;
    }
    // Its locks stay: a cargo that waits for one must not get it while another makes a new one.
    for (const name of readdirSync(dir).filter((f) => !/^\.cargo.*lock$/.test(f)))
      rmSync(join(dir, name), { recursive: true, force: true });
    release();
  }
  if (busy.length === 0) rmSync(built, { recursive: true, force: true });
  return busy;
}

/** Names of folders whose content a command of this repository makes; they count only where git ignores them. */
const BUILT = /^(target|node_modules|dist|build|vendor|cmake-build-.*)$/;

/** The folders of a repository that were built, and can be again. */
export function builtIn(root: string): string[] {
  const git = Bun.spawnSync(["git", "ls-files", "-z", "--others", "--ignored", "--exclude-standard", "--directory"], { cwd: root });
  if (git.exitCode !== 0) throw new Error(`git ls-files failed: ${git.stderr.toString().trim()}`);
  const ignored = git.stdout.toString().split("\0");
  return ignored.filter((p) => p.endsWith("/") && BUILT.test(basename(p))).map((p) => join(root, p.slice(0, -1)));
}

/** Where spec-lang keeps results: as src/crates/cache/src/store.rs finds it, and of that place only what it wrote. */
function results(env = process.env): string[] {
  const shared = [env.XDG_CACHE_HOME, env.HOME && join(env.HOME, ".cache")].find((dir) => dir && isAbsolute(dir));
  const dir = env.SPEC_LANG_CACHE || (shared && join(shared, "spec-lang"));
  return dir ? folders(dir).filter((d) => /^v\d+$/.test(basename(d))) : [];
}

/** What each of the folders holds; one that is gone holds nothing. */
function sizes(paths: string[]): Map<string, number> {
  const there = paths.filter((path) => existsSync(path));
  const du =
    there.length > 0
      ? Bun.spawnSync(["du", "-sk", ...there])
          .stdout.toString()
          .split("\n")
          .filter(Boolean)
      : [];
  return new Map(du.map((line) => [line.slice(line.indexOf("\t") + 1), 1024 * Number(line.split("\t")[0])]));
}
const sum = (bytes: Iterable<number>): number => [...bytes].reduce((a, b) => a + b, 0);

const GB = (bytes: number): string => `${(bytes / 1e9).toFixed(2)} GB`;

/** What the folders are to whoever reads the list. */
function kind(root: string, path: string): string {
  const [area = "", , part = ""] = relative(root, path).split("/");
  const place = root === ROOT ? "" : `${relative(ROOT, root)}/`;
  if (relative(root, path) === "src/target") return `${place}src/target`;
  if (basename(path) === "node_modules") return `${place}**/node_modules`;
  return area === "pocs" && /^(gen|out)$/.test(part)
    ? `${place}pocs/*/{gen,out}, what the printed projects built`
    : `${place}${relative(root, path)}`;
}

const building = (dir: string): string => `cargo builds in ${relative(ROOT, dir)}`;

async function main(): Promise<number> {
  const { values } = parseArgs({
    options: {
      help: { type: "boolean", short: "h" },
      all: { type: "boolean" },
      "dry-run": { type: "boolean" },
      minutes: { type: "string" },
    },
  });
  if (values.help) {
    console.log(HELP);
    return 0;
  }
  if (values.minutes !== undefined && (values.all || !/^\d+$/.test(values.minutes))) {
    console.error(HELP);
    return 2;
  }
  const dryRun = values["dry-run"] ?? false;
  const how: How = { dryRun, ...(values.minutes ? { minutes: Number(values.minutes) } : {}) };
  const ground = join(ROOT, "tmp/queue/ground");
  const roots = [ROOT, ground, ...folders(join(ROOT, ".claude/worktrees"))].filter((dir) => existsSync(join(dir, ".git")));
  const release = existsSync(ground) ? await tryLock(join(ROOT, "tmp/queue/lock")) : undefined;
  const busy: string[] = [];
  let freed = 0;
  try {
    const checked = existsSync(ground) && !release;
    if (checked) busy.push(`a landing is checked in ${relative(ROOT, ground)}`);
    if (!values.all)
      for (const root of roots.filter((dir) => !(checked && dir === ground))) {
        const old = tidy(join(root, "src/target"), how);
        freed += old.freed;
        busy.push(...old.busy.map(building));
      }

    const held = roots.flatMap((root) =>
      builtIn(root).map((path) => ({ path, what: kind(root, path), free: !(checked && root === ground) })),
    );
    held.push(...results().map((path) => ({ path, what: `${path}, results of tests, of every project of yours`, free: true })));
    const bytes = sizes(held.map((h) => h.path));
    const rows = [...Map.groupBy(held, (h) => h.what)].map(([what, those]) => ({
      what: those.length > 1 ? `${what} (${those.length})` : what,
      bytes: sum(those.map((h) => bytes.get(h.path) ?? 0)),
    }));
    for (const row of rows.filter((r) => r.bytes >= 5e6).sort((a, b) => b.bytes - a.bytes))
      console.log(`${GB(row.bytes).padStart(9)}  ${row.what}`);

    const free = held.filter((h) => h.free).map((h) => h.path);
    const all = sum(free.map((path) => bytes.get(path) ?? 0));
    if (values.all) {
      if (!dryRun) busy.push(...free.flatMap(empty).map(building));
      freed = dryRun ? all : all - sum(sizes(free).values());
    }
    for (const why of busy) console.log(`left as it is: ${why}`);
    const more = dryRun ? all - freed : all;
    const rest = values.all ? "" : `; --all frees ${GB(more)} more, and the next build starts from nothing`;
    console.log(`${GB(freed)} ${dryRun ? "would be freed" : "freed"}${rest}`);
  } finally {
    release?.();
  }
  return 0;
}

if (import.meta.main) {
  try {
    process.exit(await main());
  } catch (e) {
    const error = e as Error & { code?: string };
    console.error(`bin/tidy: ${error.message}`);
    process.exit(error.code?.startsWith("ERR_PARSE_ARGS") ? 2 : 1);
  }
}
