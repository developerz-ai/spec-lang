# Thesis

> **Design.** What of it runs: [status](README.md#what-runs). Why the language exists, what it locks down, what would prove it wrong.

**Executable pseudocode for AIs.** The AI writes logic and tests. The interpreter runs them at once. The compiler generates the software.

Pseudocode is how models and people already think about a program: no plumbing, only what happens. Its two faults are that it is vague and that it does not run. spec-lang keeps the form and removes the faults: every program has exactly one meaning, and it is tested the moment it is written.

**An executable whiteboard.** A spec-lang program is theory: it never runs as software. The engine only checks it, by types, laws, tests and traces in a world held in memory, and draws it, as diagrams and pseudocode. What runs is what `build` emits, in languages that already run. The whiteboard is where a design is argued over and proven wrong cheaply; the compiler is how it leaves the room.

Every program is logic: something is true, something happens, something else becomes true. The rest is plumbing between that logic and a machine. In a corpus of ten private repositories, one opinion per person per item (set, clear, list) took about 2k lines in about 50 files, and one reader judged 10 to 20% of its production code essential ([16-corpus](16-corpus.md)). spec-lang is a programming language in which the plumbing is not written.

**The aim is a shorter dev cycle.** Define logic fast, test it at once, find out early whose fault a failure is. Less code, cheaper review and safer software follow from that, and where they conflict with it the cycle wins, except for safety.

## Who it is for

| Reader | Needs | Consequence |
|---|---|---|
| **The author: a model** | little context, one way per thing, instant truth, no guessing | dense regular source, tests beside logic, errors with the failing input and the edit |
| **The approver: a human** | to know what changed in meaning | compiler-rendered projections and a guarantee diff; source may be hard for humans ([08](08-approval-and-anti-cheating.md)) |

The language is made by its user. Ties are settled by what helps a model write it, and model opinion counts as a hypothesis until a trial measures it ([02-syntax](02-syntax.md)).

## The axioms

| # | Axiom | Means |
|---|---|---|
| 1 | **Logic first** | a module runs and tests in the interpreter before a target, framework or database is chosen; holes run too |
| 2 | **It is a programming language** | step-by-step code is always available; every declaration is shorthand for an ordinary program you can view |
| 3 | **One core form** | state + event -> new state + effects + reply, from a tap to a syscall |
| 4 | **Minimal and sufficient** | drop a word only if one visible rule recovers it; two possible behaviours is a question, never a guess |
| 5 | **Languages are intermediate** | TypeScript, Rust, C++, Swift, SQL, and frameworks above them, are build output; nobody edits it |
| 6 | **No model in the build** | models write source; compilation is deterministic, hermetic, replayable |
| 7 | **Highest target that keeps the guarantee** | lower to a framework when it preserves what was declared; refuse when nothing can |
| 8 | **Always a way down** | declare, define, machine, foreign: one type system, so no wall at the edge of an abstraction |
| 9 | **Evidence is never rounded up** | every claim says how it is known and what it trusts |
| 10 | **Small core, open vocabularies** | a domain adds kinds and notes in one fixed shape; the grammar never grows |

## What is written, what is derived

| Written | Derived |
|---|---|
| types and what they mean | schema, migrations, parsing, validation, wire formats |
| rules, flows, algorithms | transactions, races, retries, error mapping, jobs |
| who may do what | checks on every surface |
| examples, properties, laws | suites for the interpreter and every backend, monitors |
| what a screen or API shows | routes, clients, pagination, caching, loading and error states |
| budgets and deadlines | layout choices, alarms, deploy configuration |

Each derived item is a named policy with a default the author can override. Anything else would be a cage the first time a default is wrong.

## Where it sits

```text
idea (human or AI) -> spec-lang (AI) -> software                -> machine code, or an
many meanings         one meaning       TS, Ruby, Python, Rust,    interpreter such as
                                        Swift, SQL, frameworks     Ruby, Python or a browser
```

The aim is the highest level that still has exactly one meaning. The first arrow is where guessing happens, so tests, laws, the compiler's questions and human approval all sit there. The later arrows are deterministic. A backend may be compiled or interpreted; either way it runs the same tests and refuses what it cannot keep.

| Name | Is |
|---|---|
| **spec-lang** | the language |
| **spec engine** | an engine for ideas: the interpreter that runs logic and tests in memory, with no real sleep, file, network or database. Time, faults and chance are inputs it controls ([06](06-logic-and-tests.md), [decision 006](../decisions/006-interpreter-first-in-rust.md)) |
| **backends** | what turns a tested module into real software |

TypeScript is a front end whose back end is JavaScript. spec-lang is meant to be a front end with many back ends, frameworks included, and the logic and the tests live in the front end. One difference makes it harder: TypeScript's meaning is JavaScript's, while every spec-lang backend has to match spec-lang's meaning and is tested against it.

## The dev cycle

| Today | Designed here |
|---|---|
| spread a rule over schema, service, route, client, job, tests | write it once |
| compile, boot, migrate, seed, click | run the logic; nothing is started |
| `sleep`, poll, retry flaky tests | simulated time; same seed, same result |
| agents queue for one database, one compiler, one port | every test has its own world, on any core, in any order |
| "something failed in CI" | the stage says whose fault it is: logic, backend or world |
| an error message | the failing input and a checked edit |
| format, lint, guard scripts | one format; most rules are types |

```text
 agent's machine            CI                           production
 one binary            ->   toolchains, databases,  ->   the built software
 logic + tests              devices, browsers
 no services                same tests, real systems
      ^                          |                            |
      |   a replay, run locally  |    a candidate test        |
      +--------------------------+----------------------------+
```

No package install, container, database, browser or compiler where the agent works. The agent gets the logic right in a short loop and moves on; CI checks that the real thing agrees. When it does not, CI sends back a replay: the failing input and what the real system answered, as a red test the agent runs locally.

**The bet:** the bugs worth an agent's time are mostly in the logic: a missed edge, a wrong guard, two things racing, a rule nobody wrote down. If so, most are found before anything is built. Backend, hardware and look-and-feel bugs remain, and how the two divide is the first thing to measure ([19](19-density-and-experiments.md)). A model's own thinking time will still be most of the wait, and real databases, devices and screens stay as slow as they are ([06](06-logic-and-tests.md), [22](22-lifecycle.md)).

## One meaning on every platform

A module names no language, framework, database, operating system or chip. Integers, text, time, order and rounding mean the same everywhere, so the logic and its tests run unchanged in the interpreter on any machine, and on every backend that keeps the meaning. Only three places may know a platform:

| Place | Knows |
|---|---|
| `app` | which targets, places and handlers |
| `foreign` | one symbol in one language, behind a contract |
| `machine` | layout, memory order, registers |

The same goes for the author's machine: macOS, Linux or Windows, one binary and the source. Tests use no real files or clock, so paths, line endings and time zones cannot change a result. Building for a platform still needs that platform's tools, such as a Mac for iOS, and those live in the build pool.

Independent meaning does not promise equal speed or equal reach: a backend that cannot keep a guarantee refuses to build, and a phone screen is still not a console screen.

## Where it fits

A prediction from the [corpus](16-corpus.md) and the trials, not a result.

| Fit | Where | Why |
|---|---|---|
| **Best** | money, ledgers, orders, inventory | conservation, idempotency and races are the hard part |
| **Best** | lifecycles: invites, approvals, subscriptions | one flow, with actors and deadlines |
| **Best** | records with permissions across storage, API, UI and agents | the same rule is repeated in every layer today |
| **Best** | webhooks, retries, jobs | webhooks, the one feature measured, took 2.6x fewer tokens ([19](19-density-and-experiments.md#what-is-known-so-far)) |
| **Good** | many scheduled jobs | the wiring repeats; a single retention job is easier in SQL |
| **Good** | game rules, simulations, protocols | not much shorter; logic runs without building the engine, with determinism and units checked |
| **Good** | one domain, many targets | no hand-synced types; pays only with a second backend |
| **Later** | device control, drivers, storage engines, kernels | safety and crash testing; about the size of Rust |
| **Weak** | one-off queries and scripts, plain algorithms | SQL and Python are already short |
| **Weak** | integrations with odd third-party APIs | the quirks are the work |
| **Not for** | visual design, data exploration, model training | taste is not a law; those ecosystems win, behind `foreign` |
| **Not for** | SIMD kernels, boot code, lock-free internals | hand-written behind a contract |
| **Not for** | a small app that already works | rewriting costs more than it saves |

Rule of thumb: if the same rule would be written in three or more places, or getting it wrong costs money, data or safety, use it.

## What it is not

- **Not shorter spelling.** One published model-oriented grammar saved [10 to 14%](https://arxiv.org/abs/2404.16333) of tokens, and our own count of one program shows symbols costing tokens, not saving them. The gain must come from meaning ([18-prior-art](18-prior-art.md), [02-syntax](02-syntax.md)).
- **Not a prompt format.** A program has exactly one behaviour, or the compiler reports the open choice.
- **Not a configuration language.** Those end at the wall their authors built. Wasp's web language, the nearest relative, was [retired for TypeScript](https://wasp.sh/blog/2026/05/13/new-language-for-web-dev-was-a-mistake) in 2026 ([18-prior-art](18-prior-art.md)).
- **Not equally dense everywhere.** Kernels, codecs and simulations are already mostly logic. There the gain is checking, not size.

## What would prove it wrong

The same semantics embedded in TypeScript, with the same server and tests, is the control. If spec-lang does not beat it on tokens and escaped defects per accepted change, we ship the embedded form and drop the bespoke syntax. The experiment has not run, and the engine and printers that exist are no evidence for the syntax ([19-density-and-experiments](19-density-and-experiments.md)).

## Limits

- Specification independence: if one model writes the logic, the laws and the tests, all three can miss the same idea. Tooling exposes ambiguity; it cannot invent a requirement nobody asked for.
- "Proven" is proven of the meaning. A framework's fidelity to it is tested, not proven ([04-evidence](04-evidence.md)).
- No training corpus exists. The card, the errors and the trials have to carry that.
