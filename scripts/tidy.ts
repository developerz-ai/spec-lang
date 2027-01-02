// Says what the project holds on the disk and can build again, and frees it. Usage: bin/tidy --help
import { existsSync, lstatSync, readdirSync, rmSync } from "node:fs";
import { basename, dirname, isAbsolute, join, relative } from "node:path";
import { parseArgs } from "node:util";
import { ROOT } from "./lib/files.ts";
import { takeFile } from "./lib/flock.ts";
import { tryLock } from "./lib/lock.ts";

/** The repository with all its worktrees, also when this is called in one of them: they share a disk. */
const PROJECT = (() => {
  const git = Bun.spawnSync(["git", "rev-parse", "--path-format=absolute", "--git-common-dir"], { cwd: ROOT });
  return git.exitCode === 0 ? dirname(git.stdout.toString().trim()) : ROOT;
})();

const HELP = `Usage: bin/tidy [--minutes N] [--dry-run]
       bin/tidy --all [--dry-run]

Frees what nothing reads any more in the whole project, wherever this is called: in the repository, in the queue (tmp/queue)
and in the worktrees of agents (.claude/worktrees), and says so folder by folder: whoever ends it early has what it has said. Cargo keeps every unit it ever built, and after a change of a profile or of
Rust each stands there twice; tests leave their folders in src/target/tmp. The newest of each product stays, and all that was
written in the last N minutes (default 45). In tmp/ the same goes for the programs that a judge has printed and built, and
for old toolchains; what it has learnt from them stays.

  --all        frees all of it: build folders, node_modules, toolchains, what printed projects built, and the results of
               tests that spec-lang keeps for every project of yours. The next build and the next tests start from nothing
  --dry-run    only says it, and with it what the project holds and can build again; that looks at every file of it, which
               takes minutes where many worktrees are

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

/** Whether something in the folder was written since: it looks no further than to the first such file. */
function isUsed(dir: string, since: number): boolean {
  const all = existsSync(dir) ? readdirSync(dir, { withFileTypes: true }) : [];
  const files = all.filter((e) => !e.isDirectory());
  return (
    files.some((e) => (lstatSync(join(dir, e.name), { throwIfNoEntry: false })?.mtimeMs ?? 0) >= since) ||
    all.some((e) => e.isDirectory() && isUsed(join(dir, e.name), since))
  );
}

/** Those that have another beside them, by what `of` says of a path: nothing can follow on one that is alone, and nobody looks into it. */
const several = (paths: string[], of: (path: string) => string): string[] =>
  [...Map.groupBy(paths, of).values()].filter((those) => those.length > 1).flat();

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
/** `goesOn` is asked before each folder: where it says no, the rest stays. */
export type How = { minutes?: number; dryRun?: boolean; goesOn?: () => boolean };

const isProfile = (dir: string): boolean => existsSync(join(dir, "build"));

/** Target folders that tests made for cargos of their own. */
const nested = (dir: string, depth = 2): string[] =>
  folders(dir).flatMap((d) => (basename(d) === "target" && folders(d).some(isProfile) ? [d] : depth > 0 ? nested(d, depth - 1) : []));

/** Takes out of a target folder what is superseded, and what tests left that has not been used since. */
export function tidy(target: string, { minutes = 45, dryRun = false, goesOn = () => true }: How = {}): Tidied {
  const since = Date.now() - minutes * 60_000;
  const all: Tidied = { freed: 0, busy: [] };
  const remove = ({ path, bytes }: Unit) => {
    if (!dryRun) rmSync(path, { recursive: true, force: true });
    all.freed += bytes;
  };
  for (const dir of folders(join(target, "tmp"))) {
    if (!goesOn()) return all;
    if (!isUsed(dir, since)) remove(unit(dir));
    else
      for (const own of nested(dir)) {
        const { freed, busy } = tidy(own, { minutes, dryRun, goesOn });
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
      const units = several(built.flatMap(folders), dirname).map((path) => unit(path));
      const product = (path: string): string => path.slice(0, path.lastIndexOf("-"));
      const incremental = several(folders(join(profile, "incremental")), product).map((path) => unit(path, product(path)));
      for (const old of [...superseded(units, since), ...superseded(incremental, since)]) {
        if (!goesOn()) return all;
        remove(old);
      }
    } finally {
      release();
    }
  }
  return all;
}

/**
 * What the judges of src/bin/corpus and src/bin/strangers print and build, a folder for each language, whose programs share a
 * build. They make it again. What they know, tmp/corpus/results, is small, saves whole runs, and is not among it, nor are the
 * locks of those that are at work.
 */
const judged = (root: string): string[] =>
  ["corpus/apps", "corpus/printed", "corpus/printed-apps", "corpus/projects", "strangers", "strangers-long"]
    .flatMap((dir) => folders(join(root, "tmp", dir)))
    .filter((dir) => basename(dir) !== LOCKS);
const LOCKS = "locks";
/** What programs are printed in, as PRINTERS of scripts/gate/sources.ts: the toy repositories of the queue have no gate. */
export const LANGUAGES = ["rust", "ts", "ruby", "cpp"];

/** Which folders of a worktree no judge is at work in; none begins there before `release`. */
type Judges = { isFree: (dir: string) => boolean; release: () => void };

/** Takes the lock of each language where a judge has it while it builds or runs what is there: scripts/corpus/target.ts, `alone`. */
async function takeJudges(root: string): Promise<Judges> {
  const taken: (() => void)[] = [];
  const busy: { work: string; language: string }[] = [];
  for (const work of ["corpus", "strangers", "strangers-long"].map((dir) => join(root, "tmp", dir)).filter((dir) => existsSync(dir)))
    for (const language of LANGUAGES) {
      const release = await tryLock(join(work, LOCKS, language));
      if (release) taken.push(release);
      else busy.push({ work, language });
    }
  // A folder that is of no one language is in use while any is; so is a toolchain, which prints for all of them.
  const isIn = (dir: string, { work, language }: (typeof busy)[number]): boolean =>
    basename(dirname(dir)) === "toolchain" ||
    (dir.startsWith(`${work}/`) && (basename(dir) === language || !LANGUAGES.includes(basename(dir))));
  return {
    isFree: (dir) => !busy.some((one) => isIn(dir, one)),
    release: () => {
      for (const release of taken.splice(0)) release();
    },
  };
}

/** The binaries of bin/toolchain, a folder each. */
const toolchains = (root: string): string[] => folders(join(root, "tmp/toolchain"));
/**
 * A run goes on with the binary that it began with, also when a newer one is there by now: none takes as long as this, but for a
 * judge, whose lock says that it is at work.
 */
const RUN_MINUTES = 240;

/** Takes out of the tmp/ of a worktree what judges left and have not used since, and the toolchains that others have followed. */
export async function tidyTmp(root: string, { minutes = 45, dryRun = false, goesOn = () => true }: How = {}): Promise<number> {
  const ago = (m: number): number => Date.now() - m * 60_000;
  // An app may run for longer than that without a new file in its folder.
  const judges = await takeJudges(root);
  if (dryRun) judges.release(); // whoever only looks keeps nobody waiting
  try {
    const old = judged(root).filter((dir) => judges.isFree(dir) && !isUsed(dir, ago(minutes)));
    const tools = several(toolchains(root), dirname).map((path) => unit(path, "toolchain"));
    const followed = superseded(tools, ago(Math.max(minutes, RUN_MINUTES))).filter(({ path }) => judges.isFree(path));
    let freed = 0;
    for (const { path, bytes } of [...old.map((path) => unit(path)), ...followed]) {
      if (!goesOn()) break;
      if (!dryRun) rmSync(path, { recursive: true, force: true });
      freed += bytes;
    }
    return freed;
  } finally {
    judges.release();
  }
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
  const [area = "", of = "", part = ""] = relative(root, path).split("/");
  const place = root === PROJECT ? "" : `${relative(PROJECT, root)}/`;
  if (relative(root, path) === "src/target") return `${place}src/target`;
  if (basename(path) === "node_modules") return `${place}**/node_modules`;
  if (area === "tmp" && of === "toolchain") return `${place}tmp/toolchain`;
  if (area === "tmp" && /^(corpus|strangers)/.test(of)) return `${place}tmp/{corpus,strangers}, programs that judges printed and built`;
  return area === "pocs" && /^(gen|out)$/.test(part)
    ? `${place}pocs/*/{gen,out}, what the printed projects built`
    : `${place}${relative(root, path)}`;
}

const building = (dir: string): string => `somebody builds in ${relative(PROJECT, dir)}`;

const QUEUE = join(PROJECT, "tmp/queue");
const GROUND = join(QUEUE, "ground");

/** Whether somebody waits to land: scripts/queue/queue.ts has a file for each. */
const isWaitedFor = (): boolean => {
  const dir = join(QUEUE, "tickets");
  return existsSync(dir) && readdirSync(dir).some((name) => name.endsWith(".json"));
};

/**
 * Does this in the folder where landings are checked, with the lock of the queue, which nobody has for longer. Nothing, and it
 * is not waited for, when the queue is at work or a landing waits: that goes first.
 */
async function inGround<T>(work: () => T | Promise<T>): Promise<T | undefined> {
  const release = isWaitedFor() ? undefined : await tryLock(join(QUEUE, "lock"));
  if (!release) {
    console.log(`left as it is: ${relative(PROJECT, GROUND)}, where a landing is checked`);
    return undefined;
  }
  try {
    return await work();
  } finally {
    release();
  }
}

/** What nothing reads any more, folder by folder: each is said when it is gone, for whoever ends this early. */
async function freeOld(roots: string[], how: How): Promise<Tidied> {
  const all: Tidied = { freed: 0, busy: [] };
  for (const root of roots) {
    const target = join(root, "src/target");
    // Whoever only looks takes nothing away from under a landing.
    const isShared = root === GROUND && !how.dryRun;
    const both = async (h: How) => ({ ...tidy(target, h), tmp: await tidyTmp(root, h) });
    const old = isShared ? await inGround(() => both({ ...how, goesOn: () => !isWaitedFor() })) : await both(how);
    if (old === undefined) continue;
    for (const [freed, dir] of [
      [old.freed, target],
      [old.tmp, join(root, "tmp")],
    ] as const)
      if (freed > 0) console.log(`${GB(freed).padStart(9)}  ${how.dryRun ? "would be freed" : "freed"} in ${relative(PROJECT, dir)}`);
    all.freed += old.freed + old.tmp;
    all.busy.push(...old.busy);
  }
  return all;
}

/** A folder that was built; `root`: the repository or the worktree it is of; `what`: what it is to whoever reads the list. */
type Held = { root: string; path: string; what: string };

/** Says what they hold, and gives it in bytes. */
function list(held: Held[]): number {
  const bytes = sizes(held.map((h) => h.path));
  const rows = [...Map.groupBy(held, (h) => h.what)].map(([what, those]) => ({
    what: those.length > 1 ? `${what} (${those.length})` : what,
    bytes: sum(those.map((h) => bytes.get(h.path) ?? 0)),
  }));
  for (const row of rows.filter((r) => r.bytes >= 5e6).sort((a, b) => b.bytes - a.bytes))
    console.log(`${GB(row.bytes).padStart(9)}  ${row.what}`);
  return sum(bytes.values());
}

async function freeAll(held: Held[], bytes: number): Promise<Tidied> {
  const busy: string[] = [];
  for (const [root, those] of Map.groupBy(held, (h) => h.root)) {
    const goesOn = (): boolean => root !== GROUND || !isWaitedFor();
    const work = async (): Promise<string[]> => {
      const judges = await takeJudges(root);
      try {
        return those.flatMap(({ path }) => (!goesOn() ? [] : judges.isFree(path) ? empty(path) : [path]));
      } finally {
        judges.release();
      }
    };
    busy.push(...((root === GROUND ? await inGround(work) : await work()) ?? []));
  }
  return { busy, freed: bytes - sum(sizes(held.map((h) => h.path)).values()) };
}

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
  const all = [PROJECT, GROUND, ...folders(join(PROJECT, ".claude/worktrees")).sort()].filter((dir) => existsSync(join(dir, ".git")));
  // What is told would be freed is what could be now.
  const isTaken = dryRun && all.includes(GROUND) && !(await inGround(() => true));
  const roots = all.filter((root) => root !== GROUND || !isTaken);
  const old = values.all ? { freed: 0, busy: [] } : await freeOld(roots, how);
  if (!values.all && !dryRun) {
    for (const dir of old.busy) console.log(`left as it is: ${building(dir)}`);
    console.log(`${GB(old.freed)} freed; bin/tidy --all --dry-run says what else can be built again`);
    return 0;
  }
  const held = roots.flatMap((root) =>
    [...builtIn(root), ...judged(root), ...toolchains(root)].map((path) => ({ root, path, what: kind(root, path) })),
  );
  held.push(...results().map((path) => ({ root: PROJECT, path, what: `${path}, results of tests, of every project of yours` })));
  const bytes = list(held);
  const { freed, busy } = values.all && !dryRun ? await freeAll(held, bytes) : { freed: values.all ? bytes : old.freed, busy: old.busy };
  for (const dir of busy) console.log(`left as it is: ${building(dir)}`);
  const rest = values.all ? "" : `; --all frees ${GB(bytes - freed)} more, and the next build starts from nothing`;
  console.log(`${GB(freed)} ${dryRun ? "would be freed" : "freed"}${rest}`);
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
