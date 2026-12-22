// Frees the disk of what cargo built and will not read again. Usage: bin/tidy --help
import { existsSync, lstatSync, readdirSync, rmSync } from "node:fs";
import { basename, dirname, join, relative } from "node:path";
import { ROOT } from "./lib/files.ts";
import { takeFile } from "./lib/flock.ts";

const HELP = `Usage: bin/tidy [--minutes N]

Cargo keeps every unit it ever built: after a change of a profile or of Rust each stands there twice, and nothing reads the
older one. This keeps the newest of each product of our own crates, and all that was written in the last N minutes
(default 45). A folder where cargo builds is left as it is. What turns out to be missing is built again. It looks into src/target and
into those of the queue and its copies (tmp/queue, tmp/copies), and says how much it freed.`;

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

/** Takes what is superseded out of a target folder. */
export function tidy(target: string, minutes = 45): Tidied {
  const since = Date.now() - minutes * 60_000;
  const all: Tidied = { freed: 0, busy: [] };
  for (const profile of folders(target).filter((dir) => existsSync(join(dir, "build")))) {
    const release = takeCargos(profile);
    if (!release) {
      all.busy.push(profile);
      continue;
    }
    try {
      const built = folders(join(profile, "build")).filter((crate) => basename(crate).startsWith("spec-lang"));
      const units = built.flatMap(folders).map((path) => unit(path));
      const incremental = folders(join(profile, "incremental")).map((path) => unit(path, path.slice(0, path.lastIndexOf("-"))));
      for (const { path, bytes } of [...superseded(units, since), ...superseded(incremental, since)]) {
        rmSync(path, { recursive: true, force: true });
        all.freed += bytes;
      }
    } finally {
      release();
    }
  }
  return all;
}

if (import.meta.main) {
  const [flag, n = "", ...more] = process.argv.slice(2);
  if (flag === "--help" || flag === "-h") {
    console.log(HELP);
    process.exit(0);
  }
  if (flag !== undefined && (flag !== "--minutes" || !/^\d+$/.test(n) || more.length > 0)) {
    console.error(HELP);
    process.exit(2);
  }
  let all = 0;
  for (const root of [ROOT, join(ROOT, "tmp/queue/ground"), ...folders(join(ROOT, "tmp/copies"))]) {
    const target = join(root, "src/target");
    const { freed, busy } = tidy(target, flag ? Number(n) : undefined);
    for (const dir of busy) console.log(`left as it is, cargo builds there: ${relative(ROOT, dir)}`);
    if (freed > 0) console.log(`${(freed / 1e9).toFixed(2)} GB  ${relative(ROOT, target)}`);
    all += freed;
  }
  console.log(`${(all / 1e9).toFixed(2)} GB freed`);
}
