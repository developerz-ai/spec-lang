# src/: the spec-lang toolchain

Rust workspace: parser, IR, check, lint, interpreter, test engine, CLI. Read `README.md` here first; the language is `../docs/idea/01-language-card.md`, the grammar `../docs/idea/25-grammar.md`.

## Rules
| Rule | Means |
|---|---|
| The grammar is the reference | the parser accepts exactly what the Lark grammar accepts; a parser change runs `bin/lark-diff` on several seeds |
| Never a silent wrong answer | a form the engine does not implement is `E-UNSUPPORTED` at `file:line`; never skip, never guess |
| Two behaviours is a question | when docs or the program allow two meanings, pick one, then list it in `README.md` "Open choices" with `file:line`; never edit `../docs` or `../pocs` from here |
| Every diagnostic is a `Diag` | stable code registered in `crates/diag/codes.md`, span, declaration path, `at`, expected/found, edits; the registry test fails on an unregistered code |
| Honest evidence | examples print `example`, sampling prints `sampled(n)`; only `prove` prints `proven`, of a claim whose certificate the kernel accepted, that drawn runs came to and none broke |
| Determinism | no hash order (BTreeMap/BTreeSet), no clock, own RNG; a seed reproduces a run; output never depends on `--jobs` (runs merge by number, `tests/jobs.rs`) |
| One concern per module | small files; library code does not `unwrap`, `expect` or `panic` (workspace lints deny them) |
| A failing program is a finding | if the todo POC fails a check, suspect the engine first; if the program is wrong, report it, do not edit it |
| Mutants stay listed | `crates/cli/tests/mutations.rs`: a mutant's fate changing fails the test; update its list and the README table together |
| The LIR is the printers' API | `crates/emit-*` read only `crates/lir`; change it additively, and judge with `bin/corpus` |

## Commands
```bash
heavy ../bin/check src                            # the gate: fmt, clippy -D warnings, all tests, the corpus on every target
../bin/test syntax                                # one crate
../bin/test cli mutations --no-capture            # the mutation table
bin/corpus f02-sums --target rust                 # one program on one target
cargo build --release -p spec-lang-cli
target/release/spec-lang parse ../docs ../pocs/todo-app/src ../README.md   # every syntax error
target/release/spec-lang fmt [--check] <path>...   # the one layout; never over golden/, it moves the //~ marks
target/release/spec-lang test ../pocs/todo-app/src [--json] [--seed N] [--deny warnings]
target/release/spec-lang view ../pocs/todo-app/src board.done [--json]
target/release/spec-lang edit <project> --rename board.tasks --to items [--dry-run] [--json]   # README, Editing
target/release/spec-lang init <dir>                # a new project
target/release/spec-lang mcp <project>             # view, edit, test, build as tools (README, Tools for an agent)
target/release/spec-lang lsp                       # the language server; tests that talk to it: ../bin/test lsp
target/release/spec-lang build ../pocs/todo-app/src --out <dir> [--app <name>]
bin/lark-diff <seed> <count>                      # parser against Lark on mutated inputs (needs uv)
```

## Where things are
| Want to change | File |
|---|---|
| a token or a reserved word | `crates/syntax/src/{lexer,token}.rs`, the [grammar](../docs/idea/25-grammar.md) and the card |
| a precedence level | `crates/syntax/src/parser/expr.rs` (one function per grammar level) |
| what a name means | `crates/ir/src/lower/names.rs`, `scope.rs`; what a `use` binds: `uses.rs` |
| what a declaration becomes | `crates/ir/src/lower/decl/<kind>.rs`, into the tables of `crates/ir/src/program/` |
| what an expression becomes | `crates/ir/src/lower/expr/<form>.rs` |
| which notes exist, where, and what one means | `crates/ir/src/lower/note/<group>.rs`, one row per note |
| what a word (a note, trigger, handler, pretend) is, declared by a library or a program | `crates/ir/src/lower/decl/{note,handler}.rs`; who may use it: `crates/ir/src/lower/library/`; its arguments: `crates/ir/src/lower/note/args.rs` |
| how `use` finds a library, and those in the binary | `crates/ir/src/library.rs`, `crates/{ir,emit}/build.rs`; never a library's name in Rust |
| a form that is refused, and what it is called when it is | `crates/ir/src/form.rs`; the arm that refuses it is one call into the file that will run it |
| a library method | `crates/engine/src/stdlib/<receiver>.rs`; `seq.rs` holds what List, Set and ranges share |
| arithmetic of numbers beyond `Int` | `crates/ir/src/num/`; in the interpreter `crates/engine/src/eval/number.rs` |
| the clock, the queue, tasks, chance, faults, who may call | `crates/engine/src/machine/<concern>.rs`; what a step remembers of them: `StepRecord` |
| rule atomicity, claims | `crates/engine/src/interp/rule.rs`, `conform.rs`; a write to a place: `eval/place.rs` |
| generation, traces, laws | `crates/testing/src/generate.rs`, `trace.rs`, `law/` |
| what a check reads that it does not name (a new kind of declaration, a new thing laws draw) | `crates/testing/src/reads.rs`: what it leaves out is a stale pass |
| which bodies `fill` can find | an operation: `crates/fill/src/ops.rs`; a constant: `literals.rs`; what is made of several terms: `split.rs`; what is offered and asked: `crates/verbs/src/fill/` |
| which run decides when runs end differently | `crates/world/src/outcome.rs` |
| a lint | `crates/check/src/lint.rs` |
| a node, type or primitive of the LIR | `crates/lir/src/{node,ty,prim,program}.rs`; what a printer does not have yet: its `src/pending.rs`, forms in `crates/lir/src/pending.rs` |
| what a target must keep of a program | `crates/lir/src/plan.rs` |
| the type of an expression, what a member names | `crates/types/src/` |
| where a value with a label, or a row with `@tenant`, may go | `crates/types/src/labels/`, `crates/types/src/tenants/` |
| a diagnostic code | `crates/diag/codes.md`, and a case in `golden/<CODE>/<name>/` that shows it ([README](golden/README.md)) |
| the family of a code, the lesson it teaches | `crates/diag/families.md`, `crates/diag/lessons.md` |
| what a word means, what refers to what | `crates/ir/src/names.rs`, `crates/ir/src/refs.rs` |
| what an edit can say, where a part of a declaration is | `crates/verbs/src/edit/`: `request.rs`, `part.rs` |
| a verb (`test`, `view`, `edit`, `build`), or the reply of `--json` | `crates/verbs/src/`; the command line only is `crates/cli/src/` |
| what a word at a place means, and everywhere it stands | `crates/verbs/src/names.rs`; what an editor is told: `crates/lsp/src/` |
| a tool of `spec-lang mcp`: what it takes, what it says | `crates/mcp/src/tools.json`, `tools.rs`; how a session works: `crates/verbs/src/session.rs` |
| what a declaration is after a rename or an edit | `crates/ident/src/` |
| which mistakes `test --mutate` makes | `crates/mutate/src/changes.rs` |
| when a check runs again, where results are kept | `crates/cache/src/`: `key.rs`, `store.rs` |
