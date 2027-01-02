// What stands behind every verdict: the files that decide how a leg is run, and those a `spec-lang` binary is built from.

/**
 * A change of these is a change to every leg. The table is none of them: a leg's hash holds its own row (inputs.ts), so a new
 * leg asks nothing of the others. Nor is ci.yml, which says when a leg runs; what it finds installed says .github/actions/leg.
 */
export const COMMON_INPUTS = [
  "scripts/gate/{run,again,each,inputs,numbers,scratch,sources,target,together,toolchain}.ts",
  "bin/{check,toolchain}",
  "scripts/setup/bun",
  "scripts/lib/files.ts",
  ".github/actions/{leg,rust}/**",
  ".bun-version",
];

/** No binary comes from them, but pages do. */
export const READMES = "!src/crates/*/README.md";

/** What a `spec-lang` binary is built from: the key of toolchain.ts. */
export const COMPILER_INPUTS = [
  "src/crates/**",
  "!src/crates/*/tests/**",
  READMES,
  "libs/**",
  "docs/learn/*.slg",
  "docs/idea/01-language-card.md",
  "src/golden/**/*.slg",
  "src/golden/**/edit.json",
  "src/Cargo.toml",
  "src/.cargo/**",
  "src/Cargo.lock",
  "rust-toolchain.toml",
];

export const PRINTERS = { rust: "emit-rust", ts: "emit-ts", ruby: "emit-ruby", cpp: "emit-cpp" };

/** Crates that only serve what the others say: to an editor, to a model, to a page. */
export const SERVERS = ["lsp", "mcp", "play"];

/** The crates that no answer of `test`, `lir` and `build` comes from: what they do has commands of its own. */
export const APART = [...SERVERS, "view", "prove", "proof"];

/**
 * The compiler for a leg that asks nothing of some crates: the binary is the whole toolchain, but what it answers there
 * does not come from them, nor from the examples that `explain` shows. Without a printer the runtimes of its language count for
 * nothing either, but for its settings, `runtime.conf`: `test` says what a build would refuse, and reads them for that.
 */
export function compilerWithout(crates: string[]): string[] {
  const languages = Object.entries(PRINTERS).flatMap(([language, crate]) => (crates.includes(crate) ? [language] : []));
  return [
    ...COMPILER_INPUTS,
    "!src/golden/**",
    ...crates.map((c) => `!src/crates/${c}/**`),
    ...languages.map((language) => `!libs/*/real/${language}/{*/**,*.{rs,ts,rb,c,cpp,hpp,cmake,sh}}`),
  ];
}
