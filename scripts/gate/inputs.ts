// The content hash of what a leg reads. Same hash, same verdict: nothing outside it may decide a leg.
import { readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { ROOT, treeFiles } from "../lib/files.ts";
import { COMMON_INPUTS, COMPILER_INPUTS, type Leg } from "./legs.ts";

/** The files globs name; a glob that starts with `!` takes files out, and order does not matter. */
export function matching(globs: string[], files: string[]): string[] {
  const include = globs.filter((g) => !g.startsWith("!")).map((g) => new Bun.Glob(g));
  const exclude = globs.filter((g) => g.startsWith("!")).map((g) => new Bun.Glob(g.slice(1)));
  return files.filter((f) => include.some((g) => g.match(f)) && !exclude.some((g) => g.match(f)));
}

/** The globs of everything that may decide a leg. */
export const reads = (leg: Leg): string[] => [...leg.inputs, ...COMMON_INPUTS];

/** Hashes files once per run of the gate, however many legs read them. */
export class Tree {
  private readonly contents = new Map<string, string>();
  constructor(
    readonly files: string[] = treeFiles(),
    private readonly root = ROOT,
  ) {}

  private content(file: string): string {
    let hash = this.contents.get(file);
    if (hash === undefined) {
      const path = join(this.root, file);
      const mode = statSync(path).mode & 0o111 ? "x" : "-";
      hash = `${mode}${new Bun.CryptoHasher("sha256").update(readFileSync(path)).digest("hex")}`;
      this.contents.set(file, hash);
    }
    return hash;
  }

  /** The hash of every file, or of those the globs name. */
  hashes(globs = ["**"]): Record<string, string> {
    return Object.fromEntries(matching(globs, this.files).map((f) => [f, this.content(f)]));
  }

  hash(globs: string[], salt: string[] = []): string {
    const h = new Bun.CryptoHasher("sha256");
    for (const s of salt) h.update(`${s}\0`);
    for (const f of matching(globs, this.files)) h.update(`${f}\0${this.content(f)}\0`);
    return h.digest("hex").slice(0, 20);
  }

  leg(leg: Leg): string {
    return this.hash(reads(leg), [leg.name, ...leg.run]);
  }

  compiler(): string {
    return this.hash(COMPILER_INPUTS);
  }
}
