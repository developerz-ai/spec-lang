# spec-lang

A programming language for AI authors. **The AI writes logic and tests, the interpreter runs them at once, the compiler generates the software.** Existing languages and frameworks are the compiler's intermediate representation.

**Status `As of 2026-12-22`:** design, plus a toolchain in `src/`. `spec-lang test` checks and tests a program; `edit` changes it by the names of its parts and answers with what that broke; `build` prints it as Rust, TypeScript, Ruby and C++, judged on every program of `src/corpus` and every POC; `mcp` and `lsp` serve the same to a model and to an editor. Forms the engine does not run (`task`, `flow`, `event`, units, `@access`) are refused; [what runs](docs/idea/README.md#what-runs) lists every one. Describe nothing beyond what `bin/check` shows running.

## Response rules
Execute, no preamble. Read before speculating. Disagree when wrong. Terse. End summary: 2 sentences at most.

## Rules
| Rule | Means |
|---|---|
| The card is the charter | `docs/idea/01-language-card.md` wins; change it first, then the docs that use it |
| Every `slg` fence must parse | grammar in `docs/idea/25-grammar.md`; not source means another fence language |
| Grammar never grows per domain | a domain adds kinds and notes; a new form needs a decision record |
| Admission test | easier for a model to express or to check, and fits an existing form; else library, else rejected with the reason |
| Minimal and sufficient | two possible behaviours is a question, never a guess |
| Honesty | no invented number; a measured one carries method and caveat; every doc ends with Limits |
| Private stays private | no private repo, client, person, host or local path in any file; corpus cases stay generic |
| One path | no shims, no parallel syntaxes; replace completely |
| No worktrees | big work: a team in this checkout, disjoint file sets |

## Map
| Path | Holds |
|---|---|
| `docs/idea/` | the design; index in `docs/idea/README.md` |
| `docs/decisions/` | one record per one-way door |
| `scripts/`, `bin/` | the gate, the corpus judge, the pull request loop, what the POCs share (`scripts/poc/`, `scripts/lib/poc.sh`); `.dz/` configures the developerz.ai review |
| `docs/pocs/` | proofs of concept, one folder each, written for an agent with no other context |
| `src/` | the toolchain, Rust: parser, engine, LIR, and a printer each for Rust, TypeScript, Ruby, C++; own `CLAUDE.md` |
| `pocs/` | runnable proofs: spec-lang source, hand-projected backends, their gate; each has its own `CLAUDE.md` |
| `libs/` | libraries a program `use`s: `vocab.slg`, `contract.slg`, `pretend.slg`, `real/<lang>/` runtimes ([009](docs/decisions/009-one-compiler-any-language.md)) |
| `editors/` | colours, folding and snippets: a VS Code extension, a tree-sitter grammar for Neovim and Helix |
| `play/` | the playground: the interpreter as WebAssembly in one page, laws breaking as you type; `play/bin/build` writes it |

Markdown only, except `src/`, `pocs/`, `libs/`, `editors/`, `play/` and the repo tooling in `bin/` and `scripts/`: one gate, `bin/check`, runs all of it.

## Commands
```bash
bin/setup                 # toolchains, script deps, every code area
bin/check                 # the gate: every leg whose inputs changed since it was last green; CI runs the same legs
bin/check docs            # one area (docs, src, pocs, editors, play) or leg; `--list` names them, `--force` reruns green ones
bin/test engine atomic    # one crate's tests, filtered
bin/watch bin/test engine # any command again on every save
src/bin/corpus f02-sums   # engine, LIR and every printer agree on a program
bin/programs              # how far each example program of docs/ gets: what is left to build
bin/slg-check <path>      # parse .slg files and slg fences
bin/new-poc <name>        # a proof of concept in pocs/<name>/, green as written; the gate finds it by its folder
bin/try rust-lir docs     # the gate on GitHub for work that has not landed: published on try/<name>, scanned first
bin/pr wait               # CI and the developerz.ai review of this branch; then `failures`, `threads`, `reply`
bin/help                  # every command
```
Skill `slg` · commands `/decision`, `/poc`, `/fix-ci` · agent `doc-reviewer`. Run `bin/check` before every commit.

**The gate is a table**, `scripts/gate/legs.ts`: a leg's inputs, tools and commands. A new check is a row there, never a workflow; a POC is no row, its `poc.json` names its tools. A leg is trusted green by the hash of its `inputs`, so they must name everything its commands read: after a change of them, `bun scripts/gate/audit.ts <leg>` lists every file a leg opens and does not name.

Conventions: the `gold-standards-in-ai` repo.
