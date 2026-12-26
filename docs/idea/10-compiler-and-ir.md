# Compiler and IR

> **Design.** What of it runs: [status](README.md#what-runs). The pipeline from source to generated software: IR layers, the claim ledger, strategies, caching, provenance and projections.

**Rule: meaning is kept as long as something can still use it.** The compiler expands a vocabulary kind into ordinary declarations, and the manifest still says which kind they came from, so a framework's runtime can take the kind whole.

## Pipeline

```text
source .slg
  -> tree          lossless, one canonical format, one hash per declaration
  -> IR            every declaration, resolved: notes, laws, tests, reasons; library kinds expanded, each with its origin
  -> LIR           the core language only: typed, every call named; rules as atomic transitions, tasks as keyed
                   step sequences, machine bodies with layout fixed
  -> strategies    LIR to LIR, each licensed by a stated fact (37)
  -> printer       one per language: LIR to source text

  manifest         each app as data: its rules, triggers, notes, and the kinds it used
  claim ledger     one row per claim
  interpreter      runs the IR directly; needs no plan, backend or lock file
```

| Layer | Still knows | Works here |
|---|---|---|
| IR | what must hold, and which kind a declaration came from | the interpreter, checks, policy defaults, projections |
| LIR | algorithms as pure functions over effects; each rule's read set (point and predicate reads); each `task` cut into steps at its rule calls, outside calls and effect reads, keyed by position; layout, borrows and orderings of `machine` bodies | the prover, strategies, `@alloc` and `@within` checks, its own evaluator |
| manifest | the app and its kinds, as plain data | a library's runtime |
| source text | one language's idiom | the target's own tools |

The LIR knows no vocabulary, app shape or target ([009](../decisions/009-one-compiler-any-language.md)).

## Retained kinds

Every vocabulary kind has an **expansion** (its meaning, [09](09-vocabularies.md)) and **laws**.

1. The interpreter, the prover and every printer use the expansion.
2. The manifest keeps each use of a kind: its library, name, notes, and the declarations it became.
3. A framework is reached through a library's runtime, which reads the manifest and may claim a kind: `entity` plus `@access` becomes one Ultimate entity and policy, not a hand-rolled table and checks.
4. A kind nobody claims is the ordinary code it expanded to.

This is how domain meaning reaches the highest-level target available ([11](11-backends-and-parity.md)) while the compiler has no list of kinds.

## Claim ledger

Every `@post`, `@guard`, `@within`, `@alloc`, `@access`, label and `law` becomes a ledger row.

```json
{"claim": "notes.Note.access",
 "from": "notes.slg:3",
 "static": "proven",
 "monitored": false,
 "trusts": ["kernel@2", "vocab:web@77ab", "backend:ultimate@31e0"],
 "carried_by": "ultimate, web.entity"}
```

| Rule | Mechanism |
|---|---|
| Nothing is dropped | a pass may discharge a row, restate it in the lower layer's terms, or forward it to a backend claim; a pass that loses a row is rejected |
| Evidence is the triple | static level, monitored or not, trust set, as defined in [04-evidence](04-evidence.md) |
| Backends are trusted by name | a row carried by a backend adds `backend:name@hash` to its trust set; that token has its own evidence, earned by parity |
| Start worlds | a trace claim is checked from `@given`, or from any world the types, flows and laws allow; a counterexample starting where no rule can reach is reported as such, with the law that would exclude it |
| Policy decides | `release` fails when any row is below the project's policy; `sketch` fails only on type errors and refutations |

The compiler reports "proven of the meaning, trusting `backend:ultimate@31e0`, which is `sampled`". It never shortens that to "proven".

## Planner

The planner is the part of the compiler that picks strategies: named, versioned rewrites of the LIR. It knows no kind, and the target is the author's `@target`. A **plan** maps each declaration to the strategies used on it. Candidates are ordered by a fixed key:

| Order | Key | Meaning |
|---|---|---|
| 1 | feasible | its precondition is a stated fact, and every ledger row on the declaration is carried at or above policy |
| 2 | static cost | closed-form estimate over declared sizes; measured profiles count only when committed as inputs |
| 3 | strategy name | lexical; there are never ties |

**Strategy catalogue.** The reads a kind expands to resolve through named, versioned strategies with preconditions and a cost formula: `page.keyset` for a page of a `sort` whose key is unique, `page.offset` otherwise; `index.btree`, `index.hash` when no range is asked. The compiler never invents code. If no strategy fits it stops:

```json
{"code": "E-NO-STRATEGY",
 "at": "ledger.slg:41",
 "need": "@index(at, as: hash) for the entries between two times",
 "tried": [{"strategy": "index.hash", "refused": "a range of `at` is asked"}],
 "fix": [{"edit": "@index(at, as: btree)"}]}
```

A hole fill is committed source. No model runs in the build.

**Rewriting.** Vocabulary laws drive equality saturation inside one declaration only: relational algebra, units, linear algebra, effect commutation. Fixed rule order, a node cap, an iteration cap, extraction by the key above. Reaching a cap is recorded in the plan as `capped`. Saturation is never used to choose between backends.

**Predictability.**

| Rule | Mechanism |
|---|---|
| Output never drifts | `spec-lang.lock` pins vocabulary hashes, backend hashes, toolchains and the plan per declaration |
| Upgrades are diffs | `spec-lang build --replan` prints "list_notes: page.offset to page.keyset, because keyset now accepts this order"; it lands like source |
| Cone rule | an edit may change plans only in the reverse-dependency cone of the edited declaration; global objectives that break this are forbidden |
| Pins are source | a note argument selects a strategy: `@page(50, by: offset)`, `@index(owner, as: btree)` |

## Incremental and content-addressed

The compiler is one memoised query engine, kept warm as a server ([07-agent-loop](07-agent-loop.md)).

| Thing | Key |
|---|---|
| Declaration | hash of its expanded, name-normalised form; reformatting and renaming a local invalidate nothing |
| Test result | test hash, the hashes of declarations it actually evaluated last run, handler script, seed |
| Proof result | claim hash, prover version, step budget |
| Emitted file | declaration hashes, vocabulary hashes, backend hash, plan |

A test re-runs only when something it evaluated changed, which is finer than the import graph. The prover is part of the toolchain, never an external solver, and counts steps, not seconds: a certificate it emits is stored and replayed; otherwise "unknown within limit L" is the cached answer and the claim sits at its lower level, in the open. Caches are shareable between machines and agents because the build reads nothing but its declared inputs.

## Provenance

Every node carries `origin = (declaration, path inside it, strategy chain)`. A printer writes one format for every target, `provenance.json`, mapping each emitted span to declaration, strategy and ledger rows, and naming every check that was printed; there are no source maps and no line directives. `view --from`, stack traces, logs, metrics and profiler frames read it to name declarations. Nobody needs to read target code to debug ([11](11-backends-and-parity.md)).

## Projections

Humans read projections; only source is edited. A projection is a pure query over IR, ledger and plan, cached like any other artefact, so it cannot be stale and is never an input.

| `spec-lang view --as` | Computed from |
|---|---|
| `expanded` | the IR after expansion |
| `guarantees`, and the guarantee diff between two commits | ledger rows |
| `explain` | the declaration, its `@why`, the vocabulary's `@explain` text |
| `diagram --kind class` | types, records, sums, claims as constraints, `Map`/`Set` state as associations |
| `diagram --kind state` | `flow` edges, and transitions read off rules that assign a sum-typed field, labelled with the rule and its guards |
| `diagram --kind sequence` | a `test`, or a law's counterexample trace: caller, rules, state, effects, in order |
| `diagram --kind modules` | the `use` graph, state ownership, events, and which `app` places what on which target |
| `diagram --kind effects` | each rule's read and write sets and outside effects; where they overlap, the rules that can race |
| `diagram --kind calls` | the declaration graph: who calls, reads, writes and constructs what, across modules |
| `diagram --kind impact` | for one declaration or a change: the tests, laws and generated files that depend on it |
| `site` | every view above as one static, linked page per project: click a declaration to see its source, diagrams, tests and emitted code |
| `policy` | every default in force and where it came from |
| `plan` | `spec-lang.lock` plus provenance: what was generated where and why |
| `ts`, `rust`, `pseudo` | the LIR through a printer, without strategies |

Diagrams print as Mermaid, which renders where Markdown does, and as PlantUML. Like prose, they are assembled deterministically: same source, same bytes, so a diagram can be committed and checked for staleness. Prose is assembled from templates, so it is deterministic. With dense source, the guarantee diff is the main surface a human approves ([08](08-approval-and-anti-cheating.md)).

## Implementation

The first compiler is written in Rust: it is a long-lived deterministic server with a latency-critical interpreter, it needs cheap hashing and one static binary, and it must later emit machine-altitude code. A small part stays in Rust for good, as the trusted base: core type checker, interpreter, ledger accounting, certificate checker, hashing, lock verifier. Everything else may move into spec-lang ([14-systems](14-systems.md), [20-roadmap](20-roadmap.md)).

## Limits

- **The interpreter is the authority.** A wrong expansion or a wrong core semantics is a wrong meaning that every later stage preserves faithfully.
- **Plan stability fights improvement.** Pins make upgrades a chore; without them output drifts. The cone rule also forbids some real whole-program optimisations.
- **Capped saturation is not monotone.** A small edit can change which rewrites are found before the cap. Recording `capped` exposes this; it does not prevent it.
- **Static cost models are crude.** Without committed profiles the planner will sometimes pick the slower strategy; the remedy is a pin, which is manual.
- **The prover's step budget lowers evidence.** Determinism is kept by accepting "unknown", so some true claims will report less than they deserve.
- **Performance of generated code is unmeasured.** Nothing here says how it compares with hand-written target code.
