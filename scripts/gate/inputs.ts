// The content hash of what a leg reads. Same hash, same verdict: nothing outside it may decide a leg.
import { readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { ROOT, treeFiles } from "../lib/files.ts";
import type { Leg } from "./legs.ts";
import { COMMON_INPUTS, COMPILER_INPUTS } from "./sources.ts";

/** The files globs name; a glob that starts with `!` takes files out, and order does not matter. */
export function matching(globs: string[], files: string[]): string[] {
  const include = globs.filter((g) => !g.startsWith("!")).map((g) => new Bun.Glob(g));
  const exclude = globs.filter((g) => g.startsWith("!")).map((g) => new Bun.Glob(g.slice(1)));
  return files.filter((f) => include.some((g) => g.match(f)) && !exclude.some((g) => g.match(f)));
}

const whole = (leg: Leg): string[] => [...leg.inputs, ...COMMON_INPUTS];

/** The globs of everything that may decide a leg. */
export const reads = (leg: Leg): string[] => [...whole(leg), ...(leg.fences ?? [])];

/** What a leg's commands get as SHARD: `2/3` for `<name>.2of3`, nothing for a whole leg. */
export const shardOf = (leg: Leg): string | undefined => /\.(\d+)of(\d+)$/.exec(leg.name)?.slice(1).join("/");

/** The name of the leg that this one is, or is a part of. */
export const wholeOf = (leg: Leg): string => leg.name.replace(/\.\d+of\d+$/, "");

/** What of a leg's row in legs.ts decides its verdict, beside the files it names: not what it is for, takes or waits for. */
const row = (leg: Leg): string[] => [leg.name, shardOf(leg) ?? "", ...leg.tools, ...leg.run, JSON.stringify(leg.tests ?? {})];

/** The `slg` fences of a Markdown text, as the parser, the reference checker and the editors' tests all find them. */
export const fencesOf = (text: string): string[] =>
  [...text.replaceAll("\r\n", "\n").matchAll(/^```slg\n(.*?)^```/gms)].map(([, body = ""]) => body);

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

  private fences(file: string): string | undefined {
    const fences = fencesOf(readFileSync(join(this.root, file), "utf8"));
    return fences.length > 0 ? new Bun.CryptoHasher("sha256").update(JSON.stringify(fences)).digest("hex") : undefined;
  }

  /** The hash of every file, or of those the globs name. */
  hashes(globs = ["**"]): Record<string, string> {
    return Object.fromEntries(matching(globs, this.files).map((f) => [f, this.content(f)]));
  }

  /** The hash of what the leg reads of every file it reads. */
  of(leg: Leg): Record<string, string> {
    const fences = matching(leg.fences ?? [], this.files).flatMap((f) => {
      const hash = this.fences(f);
      return hash ? [[f, hash]] : [];
    });
    return { ...Object.fromEntries(fences), ...this.hashes(whole(leg)) };
  }

  private digest(files: Record<string, string>, salt: string[]): string {
    const h = new Bun.CryptoHasher("sha256");
    for (const s of salt) h.update(`${s}\0`);
    for (const [f, hash] of Object.entries(files)) h.update(`${f}\0${hash}\0`);
    return h.digest("hex").slice(0, 20);
  }

  hash(globs: string[], salt: string[] = []): string {
    return this.digest(this.hashes(globs), salt);
  }

  leg(leg: Leg): string {
    return this.digest(this.of(leg), row(leg));
  }

  compiler(): string {
    return this.hash(COMPILER_INPUTS);
  }
}
