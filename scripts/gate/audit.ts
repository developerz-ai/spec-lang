// Does a leg read a file that its `inputs` do not name? Then a green verdict of it would outlive a change that turns it
// red. This runs a leg under strace and lists every file of the repository that any of its processes opened and that is
// not among the inputs. Linux only. Usage: bun scripts/gate/audit.ts <leg>... [-- <command>]
//
// It sees what is opened, not what is only asked for: a folder's listing, or whether a file is there, which may be there
// tomorrow. For the marks of a program, which the judge looks for in every one, gate.test.ts holds the inputs. Files that a
// cache kept from being opened, cargo's or the gate's own, are not seen either: audit a leg in a fresh checkout to know all.
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { asked } from "../lib/asked.ts";
import { ROOT, treeFiles } from "../lib/files.ts";
import { matching, reads, shardOf, Tree } from "./inputs.ts";
import { type Leg, select, UsageError } from "./legs.ts";
import { COMPILER_INPUTS } from "./sources.ts";
import { toolchain } from "./toolchain.ts";

/** The files a trace says were opened, by the name the system gives the descriptor: `openat(...) = 3</a/b>`. */
export function opened(trace: string, root: string): Set<string> {
  const files = new Set<string>();
  for (const [, path = ""] of trace.matchAll(/ = \d+<([^>\n]+)>$/gm))
    if (path.startsWith(`${root}/`)) files.add(path.slice(root.length + 1));
  return files;
}

/**
 * What a leg opens and rightly does not name, with the reason: a change of it cannot turn this leg red, or another leg says so.
 * Whoever adds one says why.
 */
const KNOWN: { legs: RegExp; files: string[]; why: string }[] = [
  {
    legs: /^rust-(emit-(rust|ruby|cpp)|runtimes)$/,
    files: ["libs/*/real/**"],
    why: "the library holds the runtimes of every language, and the tests of a printer ask for those of their own",
  },
  {
    legs: /^rust-lint$/,
    files: ["libs/**", "docs/**", "src/{golden,corpus}/**", "src/README.md", "README.md"],
    why: "build scripts and tests put these texts into the code, and no lint reads them",
  },
  {
    legs: /^rust-cache$/,
    files: ["src/crates/**", "libs/**"],
    why: "a test copies the workspace whole, to build in the copy the one crate that it asks",
  },
  {
    legs: /^(corpus-.*|one-store|strangers)$/,
    files: COMPILER_INPUTS.filter((glob) => !glob.startsWith("!")),
    why: "the judge hashes what a compiler is built from, to know which answers of before still count",
  },
  {
    legs: /^strangers$/,
    files: ["src/corpus/**"],
    why: "it finds its two programs by name among all, whose marks are read for it, and judges no other",
  },
  {
    legs: /^site(-lint)?$/,
    files: ["scripts/gate/{legs,crates}.ts", "scripts/lib/pocs.ts", "scripts/corpus/refused.ts"],
    why: "the compiler follows types to them, and scripts-lint asks them",
  },
];

/** The name of a leg without its part. */
const whole = (name: string): string => name.replace(/\.\d+of\d+$/, "");
const isKnown = (leg: string, file: string): boolean =>
  KNOWN.some(({ legs, files }) => legs.test(whole(leg)) && files.some((glob) => new Bun.Glob(glob).match(file)));

/** What is opened to find files and settings, and decides nothing itself: git's, bun's and the gate's own reading. */
const FINDING = /(^|\/)\.gitignore$|^scripts\/(package|tsconfig)\.json$|^src\/crates\/[^/]+\/Cargo\.toml$|^pocs\/[^/]+\/poc\.json$/;

async function audit(leg: Leg, command: string | undefined, files: string[]): Promise<string[]> {
  const dir = mkdtempSync(join(tmpdir(), "audit-"));
  try {
    const trace = join(dir, "trace");
    const script = `set -euo pipefail; ${command ?? leg.run.map((command) => `(${command})`).join("\n")}`;
    const strace = ["strace", "-f", "-qq", "-y", "-e", "trace=open,openat", "-e", "signal=none", "-o", trace];
    // The binary is there before the trace begins: finding out whether it is the one of these sources reads them all.
    const binary = leg.tools.includes("compiler") ? { SPEC_LANG: await toolchain(new Tree()) } : {};
    const env = { ...process.env, SHARD: shardOf(leg), ...binary };
    const child = Bun.spawn([...strace, "bash", "-c", script], { cwd: ROOT, env, stdout: "ignore", stderr: "inherit" });
    if ((await child.exited) !== 0) throw new Error(`${leg.name}: its commands failed, so what they read is not all`);
    const named = new Set(matching(reads(leg), files));
    const seen = opened(await Bun.file(trace).text(), ROOT);
    asked(files.filter((f) => seen.has(f)).length, "files that were opened");
    return files.filter((f) => seen.has(f) && !named.has(f) && !FINDING.test(f) && !isKnown(leg.name, f));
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
