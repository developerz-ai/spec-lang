// Does a leg read a file that its `inputs` do not name? Then a green verdict of it would outlive a change that turns it
// red. This runs a leg under strace and lists every file of the repository that any of its processes opened and that is
// not among the inputs. Linux only. Usage: bun scripts/gate/audit.ts <leg>... [-- <command>]
//
// It sees what is opened, not what is only asked for (a folder's listing, whether a file is there). Files that a cache
// kept from being opened, cargo's or the gate's own, are not seen either: audit a leg in a fresh checkout to know all.
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ROOT, treeFiles } from "../lib/files.ts";
import { matching, reads } from "./inputs.ts";
import { type Leg, select, shardOf, UsageError } from "./legs.ts";

/** The files a trace says were opened, by the name the system gives the descriptor: `openat(...) = 3</a/b>`. */
export function opened(trace: string, root: string): Set<string> {
  const files = new Set<string>();
  for (const [, path = ""] of trace.matchAll(/ = \d+<([^>\n]+)>$/gm))
    if (path.startsWith(`${root}/`)) files.add(path.slice(root.length + 1));
  return files;
}

/** What is opened to find files and settings, and decides nothing itself: git's, bun's and the gate's own reading. */
const FINDING = /(^|\/)\.gitignore$|^scripts\/(package|tsconfig)\.json$|^src\/crates\/[^/]+\/Cargo\.toml$|^pocs\/[^/]+\/poc\.json$/;

async function audit(leg: Leg, command: string | undefined, files: string[]): Promise<string[]> {
  const dir = mkdtempSync(join(tmpdir(), "audit-"));
  try {
    const trace = join(dir, "trace");
    const script = `set -euo pipefail; ${command ?? leg.run.map((command) => `(${command})`).join("\n")}`;
    const strace = ["strace", "-f", "-qq", "-y", "-e", "trace=open,openat", "-e", "signal=none", "-o", trace];
    const env = { ...process.env, SHARD: shardOf(leg) };
    const child = Bun.spawn([...strace, "bash", "-c", script], { cwd: ROOT, env, stdout: "ignore", stderr: "inherit" });
    if ((await child.exited) !== 0) console.error(`${leg.name}: its commands failed, so what they read may be less than usual`);
    const named = new Set(matching(reads(leg), files));
    const seen = opened(await Bun.file(trace).text(), ROOT);
    return files.filter((f) => seen.has(f) && !named.has(f) && !FINDING.test(f));
  } finally {
    rmSync(dir, { recursive: true });
  }
}

if (import.meta.main) {
  const args = process.argv.slice(2);
  const end = args.indexOf("--");
  const [names, command] = end < 0 ? [args, undefined] : [args.slice(0, end), args.slice(end + 1).join(" ")];
  try {
    if (names.length === 0) throw new UsageError("usage: bun scripts/gate/audit.ts <leg>... [-- <command>]");
    if (!Bun.which("strace")) throw new Error("strace is not installed");
    const files = treeFiles();
    let holes = 0;
    for (const leg of select(names)) {
      const outside = await audit(leg, command, files);
      holes += outside.length;
      console.log(
        `${leg.name}: ${outside.length === 0 ? "reads nothing but its inputs" : `reads ${outside.length} files it does not name`}`,
      );
      for (const f of outside) console.log(`  ${f}`);
    }
    process.exit(holes === 0 ? 0 : 1);
  } catch (e) {
    console.error(`audit: ${(e as Error).message}`);
    process.exit(2);
  }
}
