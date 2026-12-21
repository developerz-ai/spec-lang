# Diagnostic codes

One line per code: what it means and the rule it enforces. A code is stable: tools and agents match on it. `docs/idea/01-language-card.md` is "the card"; `30` is `docs/idea/30-type-rules.md`.

## Parse

| Code | Means | Enforces |
|---|---|---|
| `E-PARSE` | the text is not in the grammar | `docs/idea/25-grammar.md` |
| `E-PARSE-LEX` | a character or text literal no terminal matches | `25`, terminals |
| `E-LOAD` | a file or directory cannot be read, or two files make one module | card, Names: the path is the module |

## Check

| Code | Means | Enforces |
|---|---|---|
| `E-NAME-UNKNOWN` | a name resolves to nothing; a `use` names no module and no library on the search path; an effect or label of a library the module does not `use` | `30` section 2 |
| `E-NAME-AMBIG` | a name is declared twice (a field of one record or variant too), is bound both here and by `use` (in an expression, a pattern or a place), or names a handler two libraries offer | `30` section 2 |
| `E-NAME-SHADOW` | a local reuses a name already in scope, or a body calls a core free name its local has taken | card, Expressions: no shadowing; core free names |
| `E-NAME-PRIVATE` | a name of another module that is not `pub` (tests and states excepted) | `30` section 2 |
| `E-NAME-KIND` | a name is used as something it is not (a type as a value, a rule as a type, `fail(...)` as a pattern) | `30` section 2 |
| `E-USE-CYCLE` | modules `use` each other in a cycle | card, Names: `use` has no cycles |
| `E-DECL-CYCLE` | a declaration needs itself: an alias of itself, a constant whose value reads it, a type no finite value has | `30` section 2 |
| `E-KIND-UNKNOWN` | a declaration's kind is neither core nor from a used library | card, One declaration shape |
| `E-LIB-FORM` | a library's `vocab.slg` or `pretend.slg` declares something a library cannot add, or in a form the toolchain cannot read as data (a note with a body, an operation with a body, a pretend arm that is not `handler.op(params) -> reply;`) | card, One declaration shape: a library adds notes and handlers, never grammar; `docs/idea/09-vocabularies.md` |
| `E-NOTE-UNKNOWN` | a note that no core rule or used library defines | card, Core notes: an unknown note is an error |
| `E-NOTE-AMBIG` | a note or trigger two libraries the module uses both declare | `docs/idea/09-vocabularies.md`, Notes are closed and typed: one meaning |
| `E-NOTE-PLACE` | a known note on a kind it does not belong to | card, Core notes: a misplaced note is an error |
| `E-NOTE-ARG` | a note's or trigger's arguments have the wrong form, or are not of the types its library declares | `30` section 9 |
| `E-NOTE-DUP` | a note that may appear once appears twice | `30` section 9, N-Once |
| `E-TYPE-ARITY` | a call or case gives too many, too few, unknown or repeated arguments; an item of a tuple, or an argument of a type, has a name | `30` section 4, T-Call |
| `E-MATCH-DEAD` | an arm of a `match` never runs: the one before it is `_`, or a new name, which binds every value (a misspelt variant) | `30` section 4, T-Match |
| `E-TYPE-MISMATCH` | a value is not of the type written | `30` section 3 |
| `E-STATE-FOREIGN` | a write to state of another module, or outside a rule, or a `@given` setting another module's state | card, Names: a module owns its state |
| `E-PLACE-ASSIGN` | an assignment to something that is not a `var` or a `state` | `30` section 7 |
| `E-EFFECT-UNDECLARED` | a `pub` rule's body has an effect its `@uses` does not list; a `fn` with `@uses` has one it does not list; a `pub fn` has a world effect (`keys.read`) and no `@uses` | `30` section 8 |
| `E-EFFECT-KIND` | an effect where the kind forbids it: a library handler's `rule` operation outside a rule (`out.line` in a `fn`), its `test` operation outside a test, a `fn` that reaches a `.write` effect (`screen.write`); a constant, a claim, or the initial value of a state that reads a state or has an effect | `30` section 8, E-Kind |
| `E-APP-TRIGGER` | an app parameter names a rule without the trigger its library's app shape requires (`app Game(@on(tick) tick: rule, ...)`) | the library's `vocab.slg` |
| `E-GUARD-FORM` | a `@guard` clause is not `condition else Error` | card, Core notes: `@guard(p else Err)` |
| `E-UNSUPPORTED` | a form this toolchain does not implement yet; never a silent wrong answer | `src/README.md`, Limits |
| `E-OPEN` | two behaviours remain; the diagnostic lists both as alternatives | card, Minimal and sufficient |

## Lint (warnings; errors under `--deny warnings`)

| Code | Means | Enforces |
|---|---|---|
| `W-LINT-WHY` | a `pub` rule without `@why` | card, Core notes: `@why` is the reason |
| `W-LINT-UNUSED-USE` | a `use` whose name is never used | `34-hygiene.md`: nothing unused |
| `W-LINT-UNUSED-DECL` | a non-`pub` `fn`, `type`, `const` or `state` nothing refers to | `34-hygiene.md` |
| `W-LINT-EFFECT-UNUSED` | `@uses` lists an effect the body never has | `30` section 8 |
| `W-LINT-NO-EXPECT` | a test with no `assert` and no `->` step (and not used by `@given`) | card, Tests |
| `W-LINT-LAW-INERT` | a law's trace names a rule that writes no state the law reads | `06-logic-and-tests.md`: a law checks what rules change |

## Test

| Code | Means | Enforces |
|---|---|---|
| `F-CASE` | a `@cases` row, on a `fn` or on a test, gave another value or refusal than it states, the data of the refusal included when the row writes data | card, Tests: table |
| `F-TEST` | a scenario step, `assert` or expectation did not hold; in a property, for a generated input (shrunk) | card, Tests: scenario, property |
| `F-LAW` | a law was false on a generated trace (shrunk counterexample; says whether it started from a reached or a random lawful world, and offers a missing state law when one fits) | card, How it runs 2; Traces |
| `F-BLOCKED` | a test did not run: its `@given` parent failed, or it reached a `?hole`; unlike `B-FOREIGN`, it fails the run | `06-logic-and-tests.md` |
| `E-CLAIM` | a value broke a range or a `where` claim: an argument, a result, a field, an initial value, a `@given`, or a write: to a state or a `var`, to a part of one (the claims of every type around the part are asked again), under a map key of the wrong type | `30` section 5, O-Sub |
| `E-RUNTIME` | evaluation stopped: a type error found by running, an overflow beyond the engine's integers, a step budget, an evaluation nested too deep (a recursion that does not end) | `src/README.md`, Limits |
| `E-GEN` | no value of a parameter's type could be generated | `06-logic-and-tests.md`: tight claims are an error, not a skip |

## Blocked (counted apart; not a failure)

| Code | Means | Enforces |
|---|---|---|
| `B-FOREIGN` | a check reached a `foreign` body, which only a backend runs; the check is `blocked`, its evidence `assumed (foreign <lang> "<symbol>": runs only on a backend)`, and the run stays green | card, Altitude is the form of the body: foreign evidence starts at assumed |
