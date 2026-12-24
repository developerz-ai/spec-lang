// The crates of src/ and what each is built from, read off their manifests, so that a leg which tests some crates names
// their sources, those of every crate below them, and nothing else.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";

type Manifest = Partial<Record<"dependencies" | "build-dependencies" | "dev-dependencies", Record<string, unknown>>>;

const DIR = join(ROOT, "src/crates");
const PREFIX = "spec-lang-";

/** Every crate, by the name of its folder. */
export const CRATES: string[] = readdirSync(DIR)
  .filter((name) => existsSync(join(DIR, name, "Cargo.toml")))
  .sort();

function manifest(name: string): Manifest {
  return Bun.TOML.parse(readFileSync(join(DIR, name, "Cargo.toml"), "utf8")) as Manifest;
}

const ours = (table: Record<string, unknown> | undefined): string[] =>
  Object.keys(table ?? {}).flatMap((d) => (d.startsWith(PREFIX) ? [d.slice(PREFIX.length)] : []));

/** The crates that are compiled to build `names`; with `tests`, to build their tests. */
export function below(names: string[], tests = false): Set<string> {
  const all = new Set(names);
  const open = [...names];
  if (tests) for (const name of names) open.push(...ours(manifest(name)["dev-dependencies"]));
  for (let name = open.pop(); name !== undefined; name = open.pop()) {
    all.add(name);
    const m = manifest(name);
    open.push(...[...ours(m.dependencies), ...ours(m["build-dependencies"])].filter((d) => !all.has(d)));
  }
  return all;
}

/** What a build script puts into its crate from elsewhere. */
const EMBEDDED: Record<string, string[]> = {
  cache: ["libs/core/**"],
  ir: ["libs/*/*.slg"],
  emit: ["libs/*/real/**"],
  verbs: ["src/golden/**", "src/corpus/**/*.slg", "libs/*/tests/**", "docs/learn/*.slg"],
  mcp: ["docs/idea/01-language-card.md"],
};

/** What building the tests of `names` reads: all of those crates, and of the others below them what a build takes. */
export function testInputs(names: string[]): string[] {
  const all = [...below(names, true)];
  const others = all.filter((c) => !names.includes(c));
  return [
    ...names.map((c) => `src/crates/${c}/**`),
    ...others.flatMap((c) => [`src/crates/${c}/**`, `!src/crates/${c}/{tests/**/*.rs,README.md}`]),
    ...all.flatMap((c) => EMBEDDED[c] ?? []),
    "src/crates/*/Cargo.toml", // cargo reads the whole workspace's
    "src/Cargo.{toml,lock}",
    "src/.{cargo,config}/**",
    "rust-toolchain.toml",
  ].sort();
}

export const packages = (names: string[]): string => names.map((c) => `-p ${PREFIX}${c}`).join(" ");
