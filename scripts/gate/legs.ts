// The gate, as data: every check this repository has, what it reads and what it needs.
// `bin/check` runs these legs on a laptop, and .github/workflows/ci.yml builds its matrix from the same table,
// so the two cannot drift. A leg is skipped when nothing it reads changed since it was last green (verdicts.ts).
// A proof of concept is found by its folder: pocs/<name>/poc.json names its tools, and nothing here names it.
import { type Poc, pocs } from "../lib/pocs.ts";

/** What a leg needs installed beyond bun and uv. CI's leg action installs exactly these. */
export const TOOLS = [
  "compiler", // a built `spec-lang` binary (toolchain.ts); the leg gets its path in SPEC_LANG
  "rust",
  "ruby",
  "cpp", // cmake, a C++23 compiler, the pinned clang-format
  "raylib", // raylib in pocs/platformer/vendor, a virtual X server, software GL
] as const;
export type Tool = (typeof TOOLS)[number];

export type Leg = {
  name: string;
  /** `bin/check <area>` runs every leg of the area. */
  area: "docs" | "src" | "pocs" | "editors" | "play";
  /** One line for `bin/check --list`. */
  about: string;
  /** Globs over tracked and new files, from the repository root. A leading `!` takes files out again. */
  inputs: string[];
  tools: Tool[];
  /** Shell commands, run in order from the repository root; the first failure ends the leg. */
  run: string[];
};

/** Changing how the gate runs is a change to every leg. */
export const COMMON_INPUTS = [
  "scripts/gate/**",
  "scripts/lib/{files,pocs}.ts",
  ".github/workflows/ci.yml",
  ".github/actions/**",
  ".bun-version",
];

/** What a `spec-lang` binary is built from: the key of toolchain.ts. */
export const COMPILER_INPUTS = [
  "src/crates/**",
  "!src/crates/*/tests/**",
  "!src/crates/*/README.md",
  "libs/**",
  "src/Cargo.toml",
  "src/Cargo.lock",
  "rust-toolchain.toml",
];

const GRAMMAR = "docs/idea/25-grammar.md";

function corpus(target: string, tools: Tool[]): Leg {
  return {
    name: `corpus-${target}`,
    area: "src",
    about: `every corpus program and POC: ${target} output agrees with the engine, check by check`,
    inputs: [...COMPILER_INPUTS, "src/bin/corpus", "scripts/corpus/**", "src/corpus/**", "pocs/*/src/**"],
    tools: ["compiler", ...tools],
    run: [`src/bin/corpus --target ${target}`],
  };
}

/** The two legs of a proof of concept. An exclusion may name nothing: not every one has docs/ or a hand-written out/. */
export function poc({ name, tools }: Poc): Leg[] {
  const dir = `pocs/${name}`;
  const known = tools.filter((t): t is Tool => (TOOLS as readonly string[]).includes(t) && t !== "compiler");
  const unknown = tools.filter((t) => !(known as string[]).includes(t));
  if (unknown.length > 0) throw new Error(`${dir}/poc.json: no tool ${unknown.join(", ")}: one of ${TOOLS.slice(1).join(", ")}`);
  return [
    {
      name: `${name}-spec`,
      area: "pocs",
      about: `${name}: the program parses, checks and tests green; gen/ is current; its scripts lint and pass`,
      inputs: [...COMPILER_INPUTS, GRAMMAR, "scripts/slg/**", "scripts/lib/*.sh", `${dir}/**`, `!${dir}/out/**`],
      tools: ["compiler"],
      run: [`${dir}/bin/check spec`],
    },
    {
      name: `${name}-apps`,
      area: "pocs",
      about: `${name}: every backend passes its own gate, and all of them give the same answers`,
      inputs: [`${dir}/**`, `!${dir}/docs/**`, `!${dir}/*.md`, "rust-toolchain.toml", "scripts/lib/*.sh", "scripts/poc/*.ts"],
      tools: known,
      run: [`${dir}/bin/check apps`],
    },
  ];
}

export const LEGS: Leg[] = [
  {
    name: "docs",
    area: "docs",
    about: "every slg fence parses; links, Limits, nothing private; shell and TypeScript lint and pass",
    inputs: ["**"],
    tools: [],
    run: [
      "bin/slg-check docs pocs libs src/corpus README.md",
      "cd scripts && bun install --frozen-lockfile --silent && bunx biome check . && bunx tsc -p . && bun test",
      "shellcheck -x bin/* src/bin/* pocs/*/bin/* editors/bin/* play/bin/* scripts/lib/*.sh scripts/poc/template/bin/*",
      "bun scripts/docs/links.ts",
      "bun scripts/docs/limits.ts",
      "bun scripts/docs/private.ts",
    ],
  },
  {
    name: "rust-lint",
    area: "src",
    about: "rustfmt, clippy with warnings denied",
    inputs: ["src/crates/**", "src/*.toml", "src/Cargo.lock", "rust-toolchain.toml"],
    tools: ["rust"],
    run: ["cd src && cargo fmt --all --check", "cd src && cargo clippy --workspace --all-targets -- -D warnings"],
  },
  {
    name: "rust-test",
    area: "src",
    about: "every test of the toolchain's crates",
    inputs: ["src/**", "rust-toolchain.toml", "libs/**", "docs/**", "pocs/*/src/**", "README.md"],
    tools: ["rust", "ruby", "cpp"],
    run: ["cd src && cargo nextest run --workspace --no-fail-fast"],
  },
  {
    name: "parser-diff",
    area: "src",
    about: "the parser and the reference grammar reject the same 2,000 mutated programs",
    // The binary is the whole toolchain; what it answers here comes from these crates alone.
    inputs: [
      "src/crates/{syntax,diag,cli}/src/**",
      GRAMMAR,
      "scripts/slg/**",
      "src/bin/lark-diff",
      "{docs,libs,src/corpus}/**/*.md",
      "{libs,src/corpus,pocs/*/src}/**/*.slg",
      "README.md",
    ],
    tools: ["compiler"],
    run: ["src/bin/lark-diff"],
  },
  {
    name: "slg-fmt",
    area: "src",
    about: "every program of the repository is in the one layout; `spec-lang fmt <path>` puts it there",
    inputs: ["src/crates/{syntax,diag,cli}/src/**", "{libs,src/corpus,play/examples,pocs/*/src}/**/*.slg"],
    tools: ["compiler"],
    // Not src/golden, whose marks belong to a line, nor editors/fixtures, which hold odd layouts on purpose.
    run: ['"$(bin/toolchain)" fmt --check libs pocs/*/src src/corpus play/examples'],
  },
  corpus("rust", ["rust"]),
  corpus("ts", []),
  corpus("ruby", ["ruby"]),
  corpus("cpp", ["cpp"]),
  ...pocs().flatMap(poc),
  {
    name: "poc-template",
    area: "pocs",
    about: "what bin/new-poc writes is green before a word of it is changed",
    inputs: [...COMPILER_INPUTS, GRAMMAR, "bin/new-poc", "scripts/poc/**", "scripts/slg/**", "scripts/lib/*.sh"],
    tools: ["compiler", "rust", "ruby", "cpp"],
    run: ["bin/new-poc --try"],
  },
  {
    name: "editors",
    area: "editors",
    about: "the TextMate and tree-sitter grammars colour and parse every .slg file and slg fence of the repository",
    inputs: ["editors/**", "**/*.slg", "**/*.md", "bin/slg-check", "scripts/slg/**", "scripts/lib/*.sh"],
    tools: [],
    run: ["editors/bin/check"],
  },
  {
    name: "play",
    area: "play",
    about: "the playground builds to WebAssembly, and every example ends there as in the native binary, check by check",
    inputs: [...COMPILER_INPUTS, "play/**", "pocs/todo-app/src/**", "scripts/lib/*.sh"],
    tools: ["rust", "compiler"],
    run: ["play/bin/check"],
  },
];

/** The command line asked for something that does not exist. */
export class UsageError extends Error {}

/** Legs named by a leg name or an area; every leg when nothing is named. */
export function select(wanted: string[], legs: Leg[] = LEGS): Leg[] {
  if (wanted.length === 0) return legs;
  const unknown = wanted.filter((w) => !legs.some((l) => l.name === w || l.area === w));
  if (unknown.length > 0) {
    const names = [...new Set(legs.map((l) => l.area)), ...legs.map((l) => l.name)];
    throw new UsageError(`no leg or area named ${unknown.join(", ")}: one of ${names.join(", ")}`);
  }
  return legs.filter((l) => wanted.includes(l.name) || wanted.includes(l.area));
}
