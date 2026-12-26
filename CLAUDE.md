# spec-lang

A programming language for AI authors. **The AI writes logic and tests, the interpreter runs them at once, the compiler generates the software.** Existing languages and frameworks are the compiler's intermediate representation.

**Status `As of 2026-12-22`:** design, plus a toolchain in `src/`. `spec-lang test` checks and tests a program; `edit` changes it by the names of its parts and answers with what that broke; `build` prints it as Rust, TypeScript, Ruby and C++, judged on every program of `src/corpus` and every POC; `prove` proves claims of values; `mcp` and `lsp` serve the same to a model and to an editor. Forms the engine does not run are refused; [what runs](docs/idea/README.md#what-runs) lists every one. Describe nothing beyond what `bin/check` shows running.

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
| Always worktrees | whoever writes, one agent or twenty, has [a git worktree of its own](#many-agents) in `.claude/worktrees/`; nobody writes in the checkout |

## Map
| Path | Holds |
|---|---|
| `docs/idea/` | the design; index in `docs/idea/README.md` |
| `docs/decisions/` | one record per one-way door |
| `scripts/`, `bin/` | the gate, the corpus judge, the pull request loop, what the POCs share (`scripts/poc/`, `scripts/lib/poc.sh`); `.dz/` configures the developerz.ai review, `.github/` CI and the issue forms |
| `llms.txt`, `CONTRIBUTING.md` | what a stranger's agent reads, in order; from a clone to a merged change |
| `docs/pocs/` | proofs of concept, one folder each, written for an agent with no other context |
| `src/` | the toolchain, Rust: parser, engine, LIR, and a printer each for Rust, TypeScript, Ruby, C++; own `CLAUDE.md` |
| `pocs/` | runnable proofs: spec-lang source, hand-projected backends, their gate; each has its own `CLAUDE.md` |
| `libs/` | libraries a program `use`s: `vocab.slg`, `contract.slg`, `pretend.slg`, `real/<lang>/` runtimes ([009](docs/decisions/009-one-compiler-any-language.md)) |
| `editors/` | a VS Code extension with test explorer and diagrams, a tree-sitter grammar, and what Neovim, Helix and Zed need for it |
| `plugins/spec-lang/` | the Claude Code plugin; its skill is the one source, `.claude/skills/slg` and `.agents/skills/slg` are links to it |
| `play/` | the playground: the interpreter as WebAssembly in one page, laws breaking as you type; `play/bin/build` writes it |
| `site/` | the public site: a program to break, the lessons, these docs, a page for every message; `site/bin/build` writes it from the repository alone |

Markdown only, except `src/`, `pocs/`, `libs/`, `editors/`, `plugins/`, `play/`, `site/` and the repo tooling in `bin/` and `scripts/`: one gate, `bin/check`, runs all of it.

## Finding code: ulsp

Ask the `ulsp` MCP server before a grep and read loop: `explore` for where something is and how it works, `relations` for who calls it. Before you change a symbol run `impact`, and fix the cause its callers share. Grep stays right for strings, comments and config.

## Commands
```bash
bin/setup                 # are the tools there, and what the scripts need; builds nothing. `--hooks`: a second of lint before each commit
bin/check                 # the gate: every leg whose inputs changed since it was last green, or since `main`; CI runs the same legs
bin/check --fix --list    # mends what a tool can, printed code and layouts among it, and asks no leg: after a change of a printer, for one
bin/check docs            # one area (docs, scripts, queue, src, pocs, editors, play, site) or leg; `--list` names them, `--force` reruns green ones
bin/test engine timer     # one crate's tests, filtered
bin/watch                 # on every save the legs that read the file, the shortest first; or a command: bin/watch bin/test engine
src/bin/corpus f02-sums   # engine, LIR and every printer agree on a program
bin/programs              # how far each example program of docs/ gets: what is left to build
bin/slg-check <path>      # parse .slg files and slg fences
bin/new-poc <name>        # a proof of concept in pocs/<name>/, green as written; the gate finds it by its folder
bin/loop                  # from a save to the first error, for the same mistake in the to-do app here and written by hand in four languages
bin/tidy                  # frees what nothing reads any more, and says where, by itself when the disk gets tight; `--dry-run` also what the project holds, `--all` all that can be built again
bin/trial --model <cmd>   # a model writes programs from the card alone, checked by tests it never sees (scripts/trials/)
bin/try rust-lir docs     # the gate on GitHub for work that has not landed: published on try/<name>, scanned first; `--release` rehearses one, `--status` says what runs there
bin/try --run "<command>"  # one command there, on linux, macos or windows: its output and exit code here, `--keep` brings files back
bin/take, bin/land        # a worktree for an agent, and handing it in: Many agents, below
bin/slot bin/test engine  # a build or a test in line with those of the other agents on this machine; `--status` says whose
bin/pr wait               # CI and the developerz.ai review of this branch; then `failures`, `threads`, `reply`
bin/help                  # every command
```
Before you write spec-lang read `.claude/skills/slg/SKILL.md`; `.claude/commands/` has the steps of a new form, a wrong answer, a decision, a POC, a red CI and a round with many agents, `.claude/agents/` the checklists of three reviewers: of the toolchain, of prose, and one who has never seen the language. Claude Code has them as skill `slg`, `/form`, `/wrong-answer`, `/decision`, `/poc`, `/fix-ci`, `/hive` and the agents. Run `bin/check` before every commit.

**Hooks** for Claude Code (`.claude/settings.json`, `scripts/claude/`): a saved file is put in its layout and parsed at once; a command that has hung agents or printed keys is refused, with what to do instead; a session begins with where the work stands.

**The gate is a table**, `scripts/gate/legs.ts`: a leg's inputs, tools and commands. A new check is a row there, never a workflow; a POC is no row, its `poc.json` names its tools. A leg is trusted green by the hash of its own row and its `inputs`, so they must name everything its commands read: after a change of them, `bun scripts/gate/audit.ts <leg>` lists every file a leg opens and does not name. A leg has a `TMPDIR` of its own and is red when something is left in it.

## Many agents
Agents writing into one checkout keep it red for each other. Each gets a git worktree and a name:

```bash
bin/take ana                    # in the repository: makes .claude/worktrees/ana/, which stands on the head of `queue`
bin/land "fix(x): what and why" # in the worktree: hands it in as it is and waits; lands as one commit, or says what is red
bin/take                        # in the worktree: merges what others have landed; conflicts are marked in the files and listed
bin/land --status               # who is being checked, who waits, and whose landing was dropped, for its `bin/land` had ended
bin/land --withdraw             # in the worktree: takes back what it handed in, also while it is checked
bin/land --reserve              # others land faster than you can merge: for 15 minutes nobody lands what would conflict with you
```

- Every build and test goes through `bin/slot`, one command a call; whole legs go to GitHub with `bin/try`, and a command of your own with `bin/try --run`: nobody changes `legs.ts` or a workflow to run something once.
- Land whole: a step with its tests and docs, and what was tested together in one landing. Go on working in the worktree while it waits; what you write then stays yours.
- `git status` and `git diff` in a worktree show what its agent has changed since it last took. Never bring files over from an older one by hand: that takes back what others landed, and is refused. Done with it: `bin/take` there once more, then `git worktree remove .claude/worktrees/ana` refuses while something has not landed; without the first it takes along what was committed there.
- What waits together is checked in one run, with the legs that have `landing` in `legs.ts`; layouts and printed code (`fix`) the queue mends itself. Whoever makes the run red is told, the others land. CI asks the rest.
- With `git config queue.where github` the merged tree is checked on GitHub's machines, in public: scanned first, one commit on the branch `try/queue`, deleted at the end. What takes seconds stays here, and so does everything for a quarter of an hour after GitHub gave no answer; `bin/land --status` has the link or the reason. Unset, or `here`: all of it on this machine. How it goes, and what a landing takes: [scripts/queue/README.md](scripts/queue/README.md).
- Nobody commits to `queue` by hand (`git config queue.branch` names another), and nobody has it checked out. Whoever leads merges it and pushes: the queue never touches the checkout, and of the remote only branches under `try/`.
- What git does not ignore is handed in: notes and logs go under `tmp/`.

Conventions: the `gold-standards-in-ai` repo.
