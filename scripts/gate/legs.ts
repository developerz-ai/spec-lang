// The gate, as data: every check this repository has, what it reads and what it needs.
// `bin/check` runs these legs on a laptop, and .github/workflows/ci.yml builds its matrix from the same table,
// so the two cannot drift. A leg is skipped when nothing it reads changed since it was last green (verdicts.ts).
// A proof of concept is found by its folder: pocs/<name>/poc.json names its tools, and nothing here names it.
import { WITHOUT_EMPTY_REFUSED } from "../corpus/refused.ts";
import { type Poc, pocs } from "../lib/pocs.ts";
import { packages, testInputs } from "./crates.ts";
import { wholeOf } from "./inputs.ts";
import { keptOf } from "./numbers.ts";
import { APART, COMPILER_INPUTS, compilerWithout, PRINTERS, READMES, SERVERS } from "./sources.ts";

/** What a leg needs installed beyond bun and uv. CI's leg action installs exactly these. */
export const TOOLS = [
  "compiler", // a built `spec-lang` binary (toolchain.ts); the leg gets its path in SPEC_LANG
  "rust",
  "target", // builds the crates of src/, so CI keeps what it built for the next run (target.ts)
  "ruby",
  "cpp", // cmake, a C++23 compiler, the pinned clang-format
  "strace", // ends a program before one of its writes (scripts/corpus/every-kill.ts)
  "curl", // the headers of libcurl, for a C++ app that calls other machines, and openssl, which makes certificates
  "clang", // Clang beside GCC, one that knows std::expected
  "raylib", // raylib in pocs/platformer/vendor, a virtual X server, software GL
  "docker",
  "valgrind", // counts the instructions of a run (scripts/speed/)
  "chrome", // Chrome or Chromium without a screen; the image of CI has it
] as const;
export type Tool = (typeof TOOLS)[number];

/** What a machine has on its PATH when it has the tool; of two with a bar between them, one. bin/setup looks for the same. */
export const COMMANDS: Partial<Record<Tool, string[]>> = {
  compiler: ["cargo", "cc"],
  rust: ["cargo", "cc"],
  target: ["cargo-nextest"],
  ruby: ["ruby"],
  cpp: ["cmake", "c++", "clang-format"],
  raylib: ["Xvfb"],
  docker: ["docker"],
  strace: ["strace"],
  valgrind: ["valgrind"],
  chrome: ["google-chrome|chromium"],
  curl: ["curl-config"],
};

/** The first command that a leg asks and this machine lacks: bin/check leaves the leg to CI then, unless it is asked for by its name. */
export function lacking(
  { tools, calls = [] }: Pick<Leg, "tools" | "calls">,
  has: (command: string) => unknown = Bun.which,
): string | undefined {
  const wanted = [...calls, ...tools.flatMap((tool) => COMMANDS[tool] ?? [])];
  return wanted.find((command) => !command.split("|").some(has))?.split("|")[0];
}

export type Leg = {
  name: string;
  /** `bin/check <area>` runs every leg of the area. */
  area: "docs" | "scripts" | "queue" | "src" | "pocs" | "editors" | "play" | "site";
  /** One line for `bin/check --list`. */
  about: string;
  /** Globs over tracked and new files, from the repository root. A leading `!` takes files out again. */
  inputs: string[];
  /** Markdown files that the leg reads for their `slg` fences alone: a change of the prose around them asks nothing of it. */
  fences?: string[];
  tools: Tool[];
  /** What it calls beside, which every runner of CI has and not every machine: `lacking` asks for it. */
  calls?: ("uv" | "shellcheck" | "cc" | "clang-format")[];
  /** Shell commands, run in order from the repository root; the first failure ends the leg. FIX is set under `bin/check --fix`. */
  run: string[];
  /** Commands that put right what the leg would refuse and a tool can mend: a layout, printed code. `bin/check --fix`. */
  fix?: string[];
  /** The files that `run` itself mends under FIX. What else is written into the repository while legs run, the queue leaves out. */
  mends?: string[];
  /** The queue asks this leg before a landing (scripts/queue/), or only before one that changes these files; CI asks every leg. */
  landing?: true | string[];
  /** About how long the commands take on a runner of CI: what scope.ts packs jobs by. */
  seconds: number;
  /** Its tests, when it is nothing else: those of several legs run as one (together.ts). */
  tests?: Tests;
  /** CI runs the leg in so many parts at once: `<name>.1of3`, whose commands get SHARD=1/3. */
  shards?: number;
};

/** The tests of crates; `only` the test program of that name, or all `but` it. */
export type Tests = { crates: string[]; only?: string; but?: string };

const GRAMMAR = "docs/idea/25-grammar.md";

/** Before 1.0 each of these gave another answer to who asked twice: `edges` an order by address, `laws` steps that threads
 * shared, `--coverage` runs that one thread would not have made. */
const DIFFERED = ["functions-that-are-kept", "notes-memo", "layouts-that-do-not-fit"];

/** Every language of the judge is cut in as many parts, by the same rule: scope.ts puts those of one number in one job. */
const JUDGES = 12;

type Language = keyof typeof PRINTERS;
const othersThan = (target: Language): string[] => Object.values(PRINTERS).filter((crate) => crate !== PRINTERS[target]);

function corpus(target: Language, tools: Tool[], seconds: number): Leg {
  return {
    name: `corpus-${target}`,
    area: "src",
    about: `every corpus program and POC: ${target} output agrees with the engine, check by check`,
    inputs: [
      ...compilerWithout([...othersThan(target), ...APART]),
      "src/bin/corpus",
      "scripts/corpus/**",
      "scripts/lib/{asked,lock,flock}.ts",
      "src/{corpus,kept}/**",
      "src/libs/**",
      "pocs/*/{src,libs}/**",
    ],
    tools: ["compiler", ...tools],
    run: [`src/bin/corpus --target ${target} --times \${SHARD:+--shard "$SHARD"} \${FIX:+--fix}`],
    fix: [WITHOUT_EMPTY_REFUSED],
    mends: ["{src/corpus,libs}/**/refused"],
    // A program whose text is printed as before is not run again, so this costs what the landing has changed.
    landing: true,
    seconds,
    shards: JUDGES,
  };
}

/** The gates that printed projects bring along, with mistakes planted in what is printed; `landing`: the queue asks it, too. */
function printed(name: string, languages: Language[], tools: Tool[], seconds: number, landing = false): Leg {
  const printers = languages.map((l) => PRINTERS[l]);
  return {
    name,
    area: "src",
    about: `a mistake in an app that is printed as ${languages.join(" or ")} turns the app's own bin/check red, which says where; apps of several shapes are green as they are printed, and go by one name`,
    inputs: [
      ...compilerWithout([...Object.values(PRINTERS).filter((crate) => !printers.includes(crate)), ...APART]),
      "scripts/printed/**",
      "scripts/lib/{asked.ts,files.ts,help.sh}",
      "src/corpus/{app-store,f02-sums}/**",
    ],
    tools: ["compiler", ...tools],
    run: [`bun scripts/printed/run.ts ${languages.join(" ")}`, `bun scripts/printed/apps.ts ${languages.join(" ")}`],
    // Where a gate is written, and what it asks.
    ...(landing && { landing: [`src/crates/{emit,${printers.join(",")}}/**`, "libs/cli/**", "scripts/printed/**"] }),
    seconds,
  };
}

export const nextest = (crates: string[], more = ""): string => `cd src && cargo nextest run --no-fail-fast ${packages(crates)}${more}`;
const PART = ` \${SHARD:+--partition "hash:$SHARD"}`;

/**
 * The tests of some crates. `reads`: what they open beyond the sources they are built from. Each part in CI builds the
 * crates for itself, a minute, so it takes tests of more than that to be worth a second one.
 */
function tests(part: string, crates: string[], reads: string[], tools: Tool[], seconds: number, shards?: number): Leg {
  return {
    name: `rust-${part}`,
    area: "src",
    about: `the tests of ${crates.join(", ")}`,
    inputs: [...testInputs(crates), ...reads],
    tools: ["rust", "target", ...tools],
    tests: { crates },
    run: [nextest(crates, shards ? PART : "")],
    landing: true,
    seconds,
    shards,
  };
}

const ENGINE = ["types", "check", "engine", "testing", "fill"];

/** The tests about the files a printer carries into every app, some of them under sanitizers: a binary of its own in each crate. */
const RUNTIMES = ["emit-rust", "emit-cpp"];

/** The tests of a printer, but for those of its runtime. What only the other languages' projects get is nothing to them. */
function printer(target: Language, crates: string[], tools: Tool[], seconds: number, shards?: number): Leg {
  // Only what leaving the others out adds: what no compiler reads, the tests of a crate, is what this leg is about.
  const others = crates.includes("emit") ? [] : compilerWithout(othersThan(target)).filter((glob) => !compilerWithout([]).includes(glob));
  return {
    // The lints of clippy.toml are asked of what is printed as Rust, too.
    ...tests(`emit-${target}`, crates, [...PROGRAMS, "src/clippy.toml", ...others], tools, seconds, shards),
    tests: { crates, but: "runtime" },
    run: [nextest(crates, ` -E 'not binary(runtime)'${shards ? PART : ""}`)],
  };
}

/** The programs that the tests of nearly every crate read; those of `src/golden/` few do. */
const PROGRAMS = ["src/corpus/**", "src/libs/**", "libs/**/*.slg", "pocs/{todo-app,platformer}/src/**"];
const GOLDEN = "src/golden/**";

/** What a poc.json may name: the gates of a printed program ask nothing of src/. */
const POC_TOOLS = TOOLS.filter((t) => !["compiler", "target", "docker", "valgrind"].includes(t));

/** The legs of a proof of concept; `assets`: it has models, sounds or pictures, with a gate of their own; `runtimes`: it has library runtimes of its own; `mistakes`: it has some to plant. An exclusion may name nothing: not every one has a hand-written out/. */
export function poc({ name, tools, assets, runtimes, mistakes }: Poc): Leg[] {
  const dir = `pocs/${name}`;
  const known = POC_TOOLS.filter((t) => tools.includes(t));
  const unknown = tools.filter((t) => !(known as string[]).includes(t));
  if (unknown.length > 0) throw new Error(`${dir}/poc.json: no tool ${unknown.join(", ")}: one of ${POC_TOOLS.join(", ")}`);
  return [
    {
      name: `${name}-spec`,
      area: "pocs",
      about: `${name}: the program parses, gen/ is what it builds to, its scripts lint and pass`,
      inputs: [
        ...compilerWithout(SERVERS),
        GRAMMAR,
        "bin/slg-check",
        "scripts/slg/**",
        "scripts/lib/{*.sh,asked.ts,pocs.ts}",
        `${dir}/**`,
        `!${dir}/out/**`,
      ],
      tools: ["compiler"],
      calls: ["uv", "clang-format"],
      run: [`${dir}/bin/check printed`],
      fix: [`${dir}/bin/regen`],
      landing: true,
      seconds: 8,
    },
    {
      name: `${name}-checks`,
      area: "pocs",
      about: `${name}: its checks are green, warn of nothing and take less than a minute of processor time`,
      inputs: [...compilerWithout([...Object.values(PRINTERS), ...SERVERS, "view"]), `${dir}/{src,libs,bin}/**`, "scripts/lib/*.sh"],
      tools: ["compiler"],
      run: [`${dir}/bin/check checks`],
      // The judge asks every program's checks, these too, when the toolchain changes.
      landing: [`${dir}/src/**`],
      seconds: 12,
    },
    ...(mistakes
      ? [
          {
            name: `${name}-planted`,
            area: "pocs" as const,
            about: `${name}: each known mistake is planted, and the checks that are there for it turn red`,
            inputs: [
              ...compilerWithout([...Object.values(PRINTERS), ...SERVERS, "view"]),
              `${dir}/{src,libs,mistakes,bin}/**`,
              "scripts/lib/{*.sh,asked.ts}",
              "scripts/poc/planted.ts",
            ],
            tools: ["compiler" as const],
            run: [`${dir}/bin/check planted`],
            landing: true as const,
            seconds: 10,
          },
        ]
      : []),
    {
      name: `${name}-apps`,
      area: "pocs",
      about: `${name}: every backend passes its own gate, and all of them give the same answers`,
      inputs: [`${dir}/**`, `!${dir}/*.md`, "rust-toolchain.toml", "scripts/lib/{*.sh,asked.ts,pocs.ts}", "scripts/poc/*.ts"],
      tools: known,
      run: [`${dir}/bin/check apps`],
      // Nothing else a landing asks builds an app that draws: the judge's have no window. A call that the libraries of the
      // window no longer take is seen here alone, in Rust and in Ruby.
      ...(known.includes("raylib") && { landing: ["libs/{game,raylib}/real/**", "src/crates/emit-{rust,ts,ruby,cpp}/**"] }),
      seconds: 80,
    },
    // Its own runtimes call those of libs/ by name, and no landing builds an app: without this, whoever changes a function
    // there hears of it from CI. The type checker of TypeScript is asked in `-spec`, and Ruby has none, so there the app is
    // called. Half a minute of processor time, and only when what is printed has changed.
    ...(runtimes
      ? [
          {
            name: `${name}-libs`,
            area: "pocs" as const,
            about: `${name}: with the runtimes of its own libraries its Rust and C++ pass the type checkers, its Ruby and TypeScript answer`,
            inputs: [
              `${dir}/{gen,vectors}/**`,
              `${dir}/{poc.json,bin/check}`,
              "rust-toolchain.toml",
              "scripts/lib/{*.sh,asked.ts,pocs.ts}",
              "scripts/poc/{vectors,transcript}.ts",
            ],
            tools: known.filter((t) => ["rust", "cpp", "ruby"].includes(t)),
            run: [`${dir}/bin/check libs`],
            landing: true as const,
            seconds: 15,
          },
        ]
      : []),
    ...(assets
      ? [
          {
            name: `${name}-assets`,
            area: "pocs" as const,
            about: `${name}: its assets are what their recipes make, and load`,
            inputs: [`${dir}/assets/**`, `${dir}/bin/**`, "scripts/lib/*.sh"],
            tools: known.filter((t) => t === "raylib"),
            run: [`${dir}/bin/check assets`],
            seconds: 20,
          },
        ]
      : []),
  ];
}

const TEMPLATE = [
  ...compilerWithout(SERVERS),
  GRAMMAR,
  "bin/{new-poc,slg-check}",
  "scripts/poc/**",
  "scripts/slg/**",
  "scripts/lib/{*.sh,asked.ts,pocs.ts}",
];

/** What has a table of known mistakes outside `pocs/`: a library, a program of the corpus. */
const MISTAKEN = [
  "libs/control",
  "libs/embedded",
  "libs/http",
  "libs/infra",
  "libs/kernel",
  "libs/ml",
  "libs/mobile",
  "libs/payments",
  "libs/science",
  "libs/storage",
  "libs/text",
  "libs/web",
  "src/corpus/p04-task-lifecycle",
];

/** The pages with quotes that scripts/docs/quotes.ts renews. */
const QUOTING = ["README.md", "src/README.md", "pocs/todo-app/README.md", "pocs/shop-api/README.md"];

/** Tests of the scripts that run whole landings and tries, and read nothing of this repository but the scripts. */
const ON_TOYS = ["queue/", "try/"];
/** Tests that ask a built compiler, or the leg would say nothing of half of them. */
const TRIALS = "trials/";

/** What src/bin/same reads, however many programs it is asked for. */
const ASKED_TWICE = [
  ...compilerWithout([...APART]),
  "src/bin/same",
  "scripts/corpus/**",
  "scripts/lib/{asked,lock,flock}.ts",
  "src/{corpus,golden,kept}/**",
  "src/libs/**",
  "pocs/*/{src,libs}/**",
];

export const LEGS: Leg[] = [
  {
    name: "docs",
    area: "docs",
    about: "every slg fence parses; links, Limits, llms.txt, nothing private",
    inputs: ["**"],
    tools: [],
    calls: ["uv"],
    // The short ones first: whoever wrote one page reads of a dead link before 700 fences are parsed.
    run: [
      "bun scripts/docs/links.ts",
      "bun scripts/docs/limits.ts",
      "bun scripts/docs/llms.ts",
      "bin/slg-check docs pocs libs src/corpus src/libs README.md",
      "bun scripts/docs/private.ts",
    ],
    fix: ["bun scripts/docs/llms.ts --write"],
    landing: true,
    seconds: 4,
  },
  {
    name: "queue",
    area: "queue",
    about: "bin/take, bin/land and bin/try, each on a repository made for the test",
    inputs: [
      "scripts/{queue,try,pr,lib}/**",
      "scripts/{tidy.ts,package.json,bun.lock,docs/private.ts,gate/{again,told}.ts,corpus/refused.ts,claude/saved.ts}",
      "src/crates/ir/vectors/urltestdata.json", // a file that names addresses and may
      "bin/{take,land,try}",
      "src/.config/nextest.toml",
    ],
    tools: [],
    run: [`cd scripts && bun install --frozen-lockfile --silent && bun test --parallel=4 --timeout 120000 ${ON_TOYS.join(" ")}`],
    landing: true,
    seconds: 36,
  },
  {
    name: "scripts-lint",
    area: "scripts",
    about: "the scripts and commands: shell and TypeScript lint, types",
    inputs: [
      "scripts/**",
      "!scripts/gate/asked/**",
      "{bin,src/bin,editors/bin,play/bin}/**",
      "pocs/*/{bin,scripts}/**",
      "plugins/*/scripts/**",
      ".devcontainer/check",
      ".bun-version",
    ],
    tools: [],
    calls: ["shellcheck"],
    run: [
      "cd scripts && bun install --frozen-lockfile --silent && bunx biome check --error-on-warnings . && bunx tsc -p .",
      "shellcheck -x bin/* src/bin/* pocs/*/bin/* editors/bin/* play/bin/* scripts/{lib,release,docs,gate,setup}/*.sh scripts/setup/bun plugins/*/scripts/*.sh scripts/poc/template/bin/* scripts/hooks/pre-commit .devcontainer/check",
    ],
    fix: ["cd scripts && bun install --frozen-lockfile --silent && bunx biome check --write ."],
    landing: true,
    seconds: 5,
  },
  {
    name: "scripts-tests",
    area: "scripts",
    about: "the tests of the scripts, which hold the tables of the gate against the files that are there",
    inputs: ["**", "!scripts/gate/asked/**"],
    tools: [],
    calls: ["uv"],
    run: [
      "cd scripts && bun install --frozen-lockfile --silent && bun test --parallel=4 --timeout 60000 " +
        [...ON_TOYS, TRIALS].map((dir) => `--path-ignore-patterns '${dir}**'`).join(" "),
    ],
    landing: true,
    seconds: 12,
  },
  {
    name: "trials",
    area: "scripts",
    about: "the harness of the author trials, with a scripted model: each task has an answer in both languages (scripts/trials/)",
    inputs: [
      ...compilerWithout([...Object.values(PRINTERS), ...SERVERS]),
      "scripts/trials/**",
      "scripts/{package.json,bun.lock}",
      "scripts/lib/help.sh",
      "bin/trial",
      "docs/idea/01-language-card.md",
    ],
    tools: ["compiler"],
    run: [`cd scripts && bun install --frozen-lockfile --silent && bun test --timeout 60000 ${TRIALS}`],
    seconds: 15,
  },
  {
    name: "workflows",
    area: "scripts",
    about: "the workflows and actions of .github/: their syntax and shell (actionlint), and what an attacker could do with them (zizmor)",
    inputs: [".github/**", "scripts/lib/asked.sh"],
    tools: [],
    calls: ["uv", "shellcheck"],
    // What uv builds of the first leaves a lock behind in TMPDIR.
    run: [
      "(unset TMPDIR && uvx -q --from actionlint-py==1.7.12.25 actionlint)",
      "uvx -q zizmor==1.33.1 --offline --quiet --persona pedantic .github",
      'source scripts/lib/asked.sh; asked "$(ls .github/workflows/*.yml .github/actions/*/action.yml | wc -l)" "workflows and actions"',
    ],
    landing: [".github/**"],
    seconds: 5,
  },
  {
    name: "programs",
    area: "src",
    about: "the example programs of the design that were green once still are (scripts/programs/green.txt)",
    inputs: [
      ...compilerWithout([...Object.values(PRINTERS), ...APART]),
      "docs/idea/{15-domain-tour,24-examples}.md",
      "docs/pocs/*/program.md",
      "scripts/programs/**",
      "scripts/corpus/reply.ts",
      "scripts/lib/{asked.ts,markdown.ts,help.sh}",
      "bin/programs",
    ],
    tools: ["compiler"],
    run: ["bin/programs --floor"],
    landing: true,
    seconds: 3,
  },
  {
    name: "planted",
    area: "src",
    about: "each known mistake of a library and of a program of the corpus is planted, and the checks that are there for it turn red",
    inputs: [
      ...compilerWithout([...Object.values(PRINTERS), ...SERVERS, "view"]),
      ...MISTAKEN.map((dir) => `${dir}/**`),
      "scripts/lib/{asked.ts,help.sh}",
      "scripts/poc/planted.ts",
    ],
    tools: ["compiler"],
    run: MISTAKEN.map((dir) => `cd ${dir} && bun ${dir.replace(/[^/]+/g, "..")}/scripts/poc/planted.ts`),
    landing: true,
    seconds: 25,
  },
  {
    name: "fences",
    area: "src",
    about: "every slg fence of README.md and docs/ checks and passes, by itself or with what the comment above it holds",
    inputs: [
      ...compilerWithout([...Object.values(PRINTERS), ...SERVERS]),
      "README.md",
      "docs/**/*.md",
      "scripts/docs/{fences.*,around/**}",
      "scripts/programs/board.ts",
      "scripts/corpus/reply.ts",
      "scripts/lib/{asked,markdown}.ts",
    ],
    tools: ["compiler"],
    run: ["bun scripts/docs/fences.ts"],
    landing: true,
    seconds: 15,
  },
  {
    name: "rust-lint",
    area: "src",
    about: "rustfmt, clippy with warnings denied",
    inputs: ["src/crates/**", "src/*.toml", "src/.cargo/**", "src/Cargo.lock", "rust-toolchain.toml", "scripts/lib/asked.sh"],
    tools: ["rust"],
    run: [
      "cd src && cargo fmt --all --check",
      "cd src && cargo clippy --workspace --all-targets -- -D warnings",
      'source scripts/lib/asked.sh; asked "$(cd src && cargo tree --workspace --depth 0 --prefix none | grep -c ^spec-lang)" crates',
    ],
    fix: ["cd src && cargo fmt --all"],
    landing: true,
    seconds: 11,
  },
  {
    name: "speed",
    area: "src",
    about: "what `test` costs on two proofs of concept, in instructions of the processor, is inside its budget (scripts/speed/budget.json)",
    inputs: [
      ...compilerWithout([...Object.values(PRINTERS), ...APART]),
      "scripts/speed/**",
      "scripts/corpus/{process,usage}.ts",
      "scripts/lib/asked.ts",
      "pocs/{platformer,sheet}/{src,libs}/**",
    ],
    tools: ["compiler", "valgrind"],
    run: ["bun scripts/speed/run.ts"],
    seconds: 40,
  },
  {
    name: "room",
    area: "src",
    about: "a trace that never ends is stopped for what its steps hold, within 4 GB and on every thread (scripts/room/)",
    inputs: [
      ...compilerWithout([...Object.values(PRINTERS), ...APART]),
      "scripts/room/{run.ts,programs/**}",
      "scripts/corpus/{process,usage}.ts",
      "scripts/lib/asked.ts",
    ],
    tools: ["compiler"],
    run: ["bun scripts/room/run.ts"],
    seconds: 60,
  },
  {
    name: "deny",
    area: "src",
    // An advisory comes without a commit: the run from scratch of every week asks again, and Dependabot does each day.
    about:
      "the crates of others in the toolchain and in printed apps: their licences, where they come from, and what is known against them",
    inputs: [
      "src/deny.toml",
      "src/Cargo.lock",
      "src/Cargo.toml",
      "src/crates/*/Cargo.toml",
      "libs/*/real/rust/*/Cargo.{toml,lock}",
      "src/.cargo/config.toml",
      "rust-toolchain.toml",
      "scripts/gate/deny.sh",
      "scripts/lib/asked.sh",
    ],
    tools: ["rust"],
    run: ["scripts/gate/deny.sh"],
    // A licence comes with a crate, so it is said before the crate lands.
    landing: [
      "src/deny.toml",
      "src/Cargo.lock",
      "src/Cargo.toml",
      "src/crates/*/Cargo.toml",
      "libs/*/real/rust/*/Cargo.{toml,lock}",
      "scripts/gate/deny.sh",
    ],
    seconds: 5,
  },
  {
    name: "devcontainer",
    area: "scripts",
    about: "the machine of .devcontainer/ builds, and has all that bin/setup looks for",
    inputs: [
      ".devcontainer/**",
      "bin/setup",
      "scripts/lib/{help,asked}.sh",
      "scripts/setup/tools.sh",
      "**/{package.json,bun.lock}",
      "rust-toolchain.toml",
    ],
    tools: ["docker"],
    run: [".devcontainer/check"],
    seconds: 100,
  },
  // The programs these tests read are named, so a proof of concept that no test knows of asks nothing of them.
  // Two crates whose tests go through the texts of the whole repository.
  {
    ...tests("texts", ["syntax", "diag"], [], [], 30),
    inputs: [
      "src/**",
      "!src/bin/**",
      "libs/**/*.slg",
      "docs/**/*.slg",
      "docs/idea/{01-language-card,07-agent-loop,25-grammar}.md",
      "pocs/{todo-app,platformer}/src/**",
      "rust-toolchain.toml",
    ],
    fences: ["README.md", "{docs,libs}/**/*.md"],
  },
  tests(
    "ir",
    ["wire", "world", "ir", "ident", "ledger", "mutate", "view"],
    [...PROGRAMS, GOLDEN, GRAMMAR, "src/kept/**", "pocs/todo-app/docs/views/**", "pocs/todo-app/gen/*/provenance.json"],
    [],
    60,
  ),
  {
    ...tests("engine", ENGINE, PROGRAMS, [], 60),
    tests: { crates: ENGINE, but: "closures" },
    run: [nextest(ENGINE, " -E 'not binary(closures)'")],
  },
  {
    ...tests("closures", ["testing"], [...PROGRAMS, GOLDEN, "pocs/*/{src,libs}/**"], [], 120),
    about: "the interpreter answers the same by closures and from memory as by the tree, on every program",
    tests: { crates: ["testing"], only: "closures" },
    run: [nextest(["testing"], " --test closures")],
  },
  tests("lir", ["lir"], [...PROGRAMS, GOLDEN, "pocs/*/{src,libs}/**"], [], 200, 2),
  // Its tables have a row for every program of the corpus.
  { ...tests("proof", ["proof", "prove"], PROGRAMS, [], 45), landing: ["src/crates/{proof,prove,wire}/**", "src/corpus/**"] },
  // `emit` is what the printers share: with one of them, for its own tests take no second.
  printer("rust", ["emit-rust"], [], 80),
  printer("ts", ["emit", "emit-ts"], [], 65),
  printer("ruby", ["emit-ruby"], ["ruby"], 65),
  {
    ...printer("cpp", ["emit-cpp"], ["cpp", "clang"], 180, 2),
    fix: ["find src/crates/emit-cpp/runtime -name '*.?pp' -exec clang-format -i --style=file:pocs/todo-app/gen/cpp/.clang-format {} +"],
  },
  {
    ...tests("runtimes", RUNTIMES, ["!libs/*/real/{ts,ruby}/**"], ["cpp"], 60),
    about: `what the printers of ${RUNTIMES.join(" and ")} carry into every app, by itself`,
    tests: { crates: RUNTIMES, only: "runtime" },
    run: [nextest(RUNTIMES, " --test runtime")],
    landing: RUNTIMES.map((crate) => `src/crates/${crate}/**`),
  },
  {
    ...tests("cache", ["cache"], [...PROGRAMS, "src/crates/cli/tests/support/**"], [], 240, 3),
    landing: ["src/crates/{cache,ident,verbs}/**"],
  },
  tests("verbs", ["verbs"], [...PROGRAMS, GOLDEN, "src/README.md", "docs/idea/24-examples.md"], ["ruby"], 200, 2),
  tests("cli", ["cli", "mcp", "lsp", "play"], [...PROGRAMS, GOLDEN, "docs/learn/**", "pocs/chess/src/**", "src/README.md"], ["ruby"], 95),
  {
    name: "parser-diff",
    area: "src",
    about: "every slg fence and .slg file parses, and parser and reference grammar reject the same 2,000 mutated ones",
    // The binary is the whole toolchain; what it answers here comes from these crates alone.
    inputs: [
      "src/crates/{syntax,diag,cli}/src/**",
      GRAMMAR,
      "scripts/slg/**",
      "src/bin/lark-diff",
      "scripts/lib/{asked,help}.sh",
      "{docs,libs,src/libs,src/corpus,pocs/*/src,pocs/*/libs}/**/*.slg",
    ],
    fences: ["README.md", "{docs,libs,src/libs,src/corpus}/**/*.md"],
    tools: ["compiler"],
    calls: ["uv"],
    run: ['"$(bin/toolchain)" parse README.md docs libs src/corpus src/libs pocs/*/{src,libs}', "src/bin/lark-diff"],
    seconds: 10,
  },
  {
    name: "slg-fmt",
    area: "src",
    about: "every program of the repository is in the one layout; `spec-lang fmt <path>` puts it there",
    inputs: [
      "src/crates/{syntax,diag,cli}/src/**",
      "{libs,docs/learn,src/corpus,src/libs,play/examples,pocs/*/src,pocs/*/libs}/**/*.{slg,md}",
      "scripts/lib/{asked,help}.sh",
    ],
    tools: ["compiler"],
    // Not src/golden, whose marks belong to a line, nor editors/fixtures, which hold odd layouts on purpose.
    run: [
      '"$(bin/toolchain)" fmt --check libs docs/learn pocs/*/{src,libs} src/corpus src/libs play/examples',
      `source scripts/lib/asked.sh; asked "$(find libs docs/learn pocs/*/{src,libs} src/corpus src/libs play/examples -name '*.slg' | wc -l)" "programs for their layout"`,
    ],
    // A page is written only when it is named.
    fix: [
      '"$(bin/toolchain)" fmt libs docs/learn pocs/*/{src,libs} src/corpus src/libs play/examples $(find libs docs/learn pocs/*/{src,libs} src/corpus src/libs play/examples -name "*.md")',
    ],
    landing: true,
    seconds: 1,
  },
  {
    name: "hunt",
    area: "src",
    about:
      "programs and texts made from a fixed seed: engine, LIR and layout agree on each, no command dies of one, and a task that is tried again leaves the world of one that never failed",
    inputs: [
      ...compilerWithout(Object.values(PRINTERS)),
      "src/bin/{hunt,hunt-tries}",
      "scripts/{hunt,corpus}/**",
      "{src/corpus,src/golden,docs/learn,libs,pocs/*/src}/**/*.slg",
    ],
    tools: ["compiler"],
    run: [
      "src/bin/hunt --programs 150 --texts 60 --jobs 4",
      "src/bin/hunt-tries --seed 1 --programs 1000 --least 100",
      "src/bin/hunt-tries --refused --programs 100 --least 20",
    ],
    seconds: 80,
  },
  {
    name: "same",
    area: "src",
    about: "every verb that only looks at a program says the same to who asks twice, in two processes, on 1 thread and on 4",
    inputs: ASKED_TWICE,
    tools: ["compiler"],
    run: [`src/bin/same itself --verbs \${SHARD:+--shard "$SHARD"}`],
    seconds: 1700,
    shards: 8,
  },
  {
    name: "same-few",
    area: "src",
    about: "the same of the three programs that have shown such a difference, on 2, 4 and 8 threads: what a landing can wait for",
    inputs: ASKED_TWICE,
    tools: ["compiler"],
    run: [`src/bin/same itself --verbs --threads 2 --threads 4 --threads 8 ${DIFFERED.map((p) => `corpus/${p}`).join(" ")}`],
    // Where runs are made, put together and asked for.
    landing: ["src/crates/{cache,engine,lir,testing,verbs,world}/**", "scripts/corpus/**"],
    seconds: 30,
  },
  {
    name: "promises",
    area: "src",
    about: "what a release promises is there still: codes, words, names, notes, options, tools, and each key of --json, which is described",
    inputs: [
      ...compilerWithout(SERVERS),
      "scripts/release/**",
      "scripts/corpus/**",
      "scripts/lib/{asked,lock,flock}.ts",
      "src/{corpus,golden}/**",
      "src/libs/**",
      "src/README.md",
    ],
    tools: ["compiler"],
    run: ["bun scripts/release/promised.ts"],
    landing: true,
    seconds: 30,
  },
  corpus("rust", ["rust"], 160),
  corpus("ts", [], 80),
  corpus("ruby", ["ruby"], 80),
  corpus("cpp", ["cpp", "curl"], 120),
  printed("printed", ["ts", "ruby"], ["ruby"], 60, true),
  // Each mistake is compiled.
  printed("printed-built", ["rust", "cpp"], ["rust", "cpp"], 100),
  {
    name: "strangers",
    area: "src",
    about:
      "an app that calls other machines, one that listens and one with a label on every value, in every language, and strangers who do as they like",
    inputs: [
      ...compilerWithout(SERVERS),
      "src/bin/strangers",
      "scripts/{strangers,corpus}/**",
      "scripts/hunt/rng.ts",
      "src/corpus/app-{hooks,hush,pays,seats}/**",
      "scripts/lib/{asked,lock,flock}.ts",
    ],
    tools: ["compiler", "rust", "ruby", "cpp", "curl"],
    run: ["src/bin/strangers"],
    seconds: 200,
  },
  {
    name: "one-store",
    area: "src",
    about: "the apps in which something waits: every language in turn on one store, each killed before each of its writes",
    inputs: [
      ...compilerWithout(SERVERS),
      "src/bin/corpus",
      "scripts/corpus/**",
      // An app that says how it is killed may lie in any program.
      "src/{corpus,kept}/**",
      "src/libs/**",
      "pocs/*/{src,libs}/**",
      "scripts/lib/{asked,lock,flock}.ts",
    ],
    tools: ["compiler", "rust", "ruby", "cpp", "strace"],
    run: ["src/bin/corpus --target mixed --times"],
    seconds: 200,
  },
  ...pocs().flatMap(poc),
  // After the programs, whose printed code it quotes: `--fix` mends in this order.
  {
    name: "quotes",
    area: "src",
    about: "what a README quotes is what the tool prints and the files hold; the programs in those of libs/ are green",
    inputs: [
      ...compilerWithout([...Object.values(PRINTERS), ...SERVERS]),
      ...QUOTING,
      "scripts/docs/{quotes,whole}.ts",
      "scripts/lib/asked.ts",
      "play/examples/*.slg",
      "pocs/{todo-app,shop-api}/{src,gen}/**",
    ],
    tools: ["compiler"],
    run: [`bun scripts/docs/quotes.ts ${QUOTING.join(" ")}`, "bun scripts/docs/whole.ts libs/*/README.md"],
    fix: [`bun scripts/docs/quotes.ts --write ${QUOTING.join(" ")}`],
    landing: true,
    seconds: 3,
  },
  {
    name: "try-it",
    area: "src",
    about: 'what README.md says under "Try it" works, down to the printed app that is built and started',
    inputs: [
      ...compilerWithout([...othersThan("ts"), ...APART]),
      "libs/cli/**",
      "README.md",
      "scripts/docs/try-it.sh",
      "scripts/lib/{asked,help}.sh",
    ],
    tools: ["compiler"],
    run: ["scripts/docs/try-it.sh"],
    seconds: 5,
  },
  // As poc() has it for the ones that are there: a change of the language that the template does not follow is seen before it lands.
  {
    name: "poc-template-spec",
    area: "pocs",
    about: "what bin/new-poc writes checks, tests and prints before a word of it is changed",
    inputs: TEMPLATE,
    tools: ["compiler"],
    calls: ["uv", "clang-format"],
    run: ["bin/new-poc --try spec"],
    landing: true,
    seconds: 5,
  },
  {
    name: "poc-template-apps",
    area: "pocs",
    about: "every backend of what bin/new-poc writes passes its own gate and gives the known answers",
    inputs: TEMPLATE,
    tools: ["compiler", "rust", "ruby", "cpp"],
    run: ["bin/new-poc --try apps"],
    seconds: 45,
  },
  {
    name: "editors",
    area: "editors",
    about: "the grammars colour and parse every .slg file and slg fence of the repository; the extension and what other editors read fit",
    inputs: [
      "editors/**",
      "**/*.slg",
      "bin/slg-check",
      "scripts/slg/**",
      "scripts/lib/*.sh",
      // The extension's tests hold it against the server's commands, the reports of the toolchain and a program's diagrams.
      "src/crates/lsp/src/*.rs",
      "src/golden/**/*.txt",
      "pocs/todo-app/docs/views/*.json",
      "LICENSE", // goes into the extension
    ],
    fences: ["**/*.md"],
    tools: [],
    calls: ["uv", "cc"],
    run: ["editors/bin/check"],
    landing: true,
    seconds: 14,
  },
  {
    name: "play",
    area: "play",
    about: "the playground builds to WebAssembly, and every example ends there as in the native binary, check by check",
    inputs: [
      ...compilerWithout([...Object.values(PRINTERS), ...APART.filter((crate) => crate !== "play")]),
      "play/**",
      "pocs/todo-app/src/**",
      "src/corpus/ledger/**",
      "scripts/lib/*.sh",
      "scripts/setup/tools.sh",
      "scripts/release/licenses.ts",
      "LICENSE",
    ],
    tools: ["rust", "target", "compiler"],
    run: ["play/bin/check"],
    seconds: 37,
  },
  {
    name: "site",
    area: "site",
    about:
      "the public site builds from the repository alone; no dead link, every program as its page says, light enough, and it works in Chrome",
    inputs: [
      // The interpreter it runs is that of `play`; its pages are the Markdown, also of the crates, with its pictures, and
      // the programs of everything else.
      ...COMPILER_INPUTS.filter((glob) => glob !== READMES),
      "!src/crates/{emit*,lsp,mcp,view,prove,proof}/{src,runtime}/**",
      "site/**",
      "play/**",
      "editors/vscode/syntaxes/slg.tmLanguage.json",
      "pocs/todo-app/src/**",
      "src/{golden,corpus}/**",
      "llms.txt",
      "docs/assets/**",
      "**/*.md",
      "pocs/**/*.{png,svg}",
      "scripts/lib/{asked,markdown}.ts",
      "scripts/docs/{fences.ts,around/**}",
      "scripts/{programs/board,corpus/reply,release/licenses}.ts",
      "scripts/lib/{help,steps}.sh",
      "scripts/setup/tools.sh",
      "LICENSE",
    ],
    tools: ["rust", "target", "chrome"],
    calls: ["shellcheck"],
    run: ["site/bin/check"],
    seconds: 80,
  },
  {
    // `site` needs a build and a browser, so no landing asks it: this is what a change of its code breaks most.
    name: "site-lint",
    area: "scripts",
    about: "the code of the site: lint, types",
    inputs: [
      "site/**",
      "!site/{README.md,printed/**}",
      // The compiler reads what the site calls, too.
      "play/{src,scripts}/**/*.ts",
      "play/package.json",
      "scripts/lib/**/*.ts",
      "scripts/docs/fences.ts",
      "scripts/{programs/board,corpus/reply,release/licenses}.ts",
    ],
    tools: [],
    run: ["cd site && bun install --frozen-lockfile --silent && bunx biome check --error-on-warnings . && bunx tsc -p ."],
    fix: ["cd site && bun install --frozen-lockfile --silent && bunx biome check --write ."],
    landing: true,
    seconds: 5,
  },
  {
    name: "site-printed",
    area: "src",
    about: "the ledger on the front page is what the toolchain prints it as, in every language",
    inputs: [
      ...compilerWithout(SERVERS),
      "src/corpus/ledger/**",
      "site/bin/print",
      "site/printed/**",
      "site/{package,tsconfig}.json",
      "scripts/lib/{help,asked}.sh",
    ],
    tools: ["compiler"],
    calls: ["clang-format"],
    run: ["site/bin/print --check"],
    fix: ["site/bin/print"],
    landing: true,
    seconds: 3,
  },
];

/** The command line asked for something that does not exist. */
export class UsageError extends Error {}

/** A leg that takes seconds: nothing is compiled for it. */
export const isQuick = (leg: Leg): boolean => leg.seconds <= 5 && leg.tools.length === 0;

/** A leg that takes longer than a quarter of an hour: `bin/check` without a name leaves it to CI. */
export const isLong = (leg: Leg): boolean => leg.seconds > 900;

/**
 * Whether the queue asks the leg before a landing that changes these files; not knowing them, it does. One that is written
 * down nowhere with how much it asks is red in a whole gate, so the next landing asks it, whatever it changes.
 */
export const asked = (leg: Leg, changed?: string[]): boolean =>
  leg.landing === true ||
  (leg.landing !== undefined && (changed === undefined || matchingAny(leg.landing, changed))) ||
  Object.keys(keptOf(wholeOf(leg))).length === 0;
const matchingAny = (globs: string[], files: string[]): boolean => globs.some((g) => files.some((f) => new Bun.Glob(g).match(f)));

/** The parts CI runs a leg in, each with a name and so a verdict of its own; the leg itself when it has one part. */
export function parts(leg: Leg): Leg[] {
  const { shards = 1, ...rest } = leg;
  if (shards === 1) return [rest];
  return Array.from({ length: shards }, (_, i) => ({ ...rest, name: `${leg.name}.${i + 1}of${shards}`, seconds: leg.seconds / shards }));
}

/** Legs named by a leg name, one part of it, an area or how names begin (`corpus`); every leg, whole, when nothing is named. */
export function select(wanted: string[], legs: Leg[] = LEGS): Leg[] {
  if (wanted.length === 0) return legs;
  const named = [...legs, ...legs.filter((l) => (l.shards ?? 1) > 1).flatMap(parts)];
  const exact = (w: string) => named.some((l) => l.name === w || l.area === w);
  const begins = wanted.filter((w) => !exact(w)).map((w) => `${w}-`);
  const unknown = wanted.filter((w) => !exact(w) && !legs.some((l) => l.name.startsWith(`${w}-`)));
  if (unknown.length > 0) {
    const names = [...new Set(legs.map((l) => l.area)), ...legs.map((l) => l.name)];
    throw new UsageError(`no leg or area named ${unknown.join(", ")}: one of ${names.join(", ")}`);
  }
  return named.filter(
    (l) => wanted.includes(l.name) || (legs.includes(l) && (wanted.includes(l.area) || begins.some((b) => l.name.startsWith(b)))),
  );
}
