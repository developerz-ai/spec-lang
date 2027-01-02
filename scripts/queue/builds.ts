// The builds and tests that somebody has started in a folder: with other files under it, cargo makes a program of both.
import { readdirSync, readFileSync, readlinkSync, realpathSync } from "node:fs";
import { basename, dirname, resolve } from "node:path";
import { commandOf } from "../lib/lock.ts";

type Process = { pid: number; parent: number; args: string[] };

function read(pid: number): Process | undefined {
  try {
    const stat = readFileSync(`/proc/${pid}/stat`, "utf8");
    const parent = Number(stat.slice(stat.lastIndexOf(")") + 2).split(" ")[1]);
    return { pid, parent, args: readFileSync(`/proc/${pid}/cmdline`, "utf8").split("\0") };
  } catch {
    return undefined; // it has ended, or is another user's
  }
}

const isCargo = ({ args }: Process): boolean => /^cargo(-\w+)?$/.test(basename(args[0] ?? ""));

/** An editor's own checks begin anew with every key: nobody waits for them. */
function isEditors(process: Process): boolean {
  for (let at: Process | undefined = process; at && at.pid > 1; at = read(at.parent))
    if (basename(at.args[0] ?? "").startsWith("rust-analyzer")) return true;
  return false;
}

/** The folder that a cargo builds: that of the manifest it is given, else the one it stands in. */
function isIn(folder: string, { pid, args }: Process): boolean {
  try {
    const cwd = readlinkSync(`/proc/${pid}/cwd`);
    const at = args.findIndex((a) => /^--manifest-path(=|$)/.test(a));
    const manifest = args[at]?.includes("=") ? args[at]?.slice("--manifest-path=".length) : args[at + 1];
    const built = at < 0 || !manifest ? cwd : realpathSync(dirname(resolve(cwd, manifest)));
    return `${built}/`.startsWith(`${folder}/`);
  } catch {
    return false;
  }
}

/** What cargo does in the folder now, a command each; nothing where the system has no /proc to say so. */
export function builds(folder: string): string[] {
  let all: string[];
  try {
    all = readdirSync("/proc").filter((name) => /^\d+$/.test(name));
  } catch {
    return [];
  }
  const at = realpathSync(folder);
  const cargos = all.flatMap((pid) => read(Number(pid)) ?? []).filter((p) => isCargo(p) && isIn(at, p) && !isEditors(p));
  // `cargo nextest` starts another cargo: the first of them is what somebody typed.
  return cargos.filter((p) => !cargos.some((other) => other.pid === p.parent)).map((p) => `\`${commandOf(p.pid)}\` (process ${p.pid})`);
}

/** Ends when nothing is built or tested in the folder. It says at once for what it waits, and every `each` ms that it still does. */
export async function untilBuilt(folder: string, say: (text: string) => void = console.log, each = 15_000): Promise<void> {
  const began = Date.now();
  for (let told = 0; ; await Bun.sleep(500)) {
    const [first, ...more] = builds(folder);
    if (first === undefined) return;
    if (Date.now() - began < told * each) continue;
    const others = more.length > 0 ? ` and ${more.length} more` : "";
    say(
      told === 0
        ? `waits with the files of others until ${first}${others} has ended in ${folder}; bin/take --now does not`
        : `still waits, ${Math.round((Date.now() - began) / 1000)} s: ${first}${others}`,
    );
    told++;
  }
}
