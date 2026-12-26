# Diagnostic codes

One line per code: what it means and the rule it enforces. The first sentence is what people mostly meet it by; behind each `<br>` stands what else gets it. A code is stable: tools and agents match on it. `docs/idea/01-language-card.md` is "the card"; `30` is `docs/idea/30-type-rules.md`.

## Parse

| Code | Means | Enforces |
|---|---|---|
| `E-PARSE` | the text is not in the grammar | `docs/idea/25-grammar.md` |
| `E-PARSE-LEX` | a character or text literal no terminal matches | `25`, terminals |
| `E-LOAD` | a file or directory cannot be read, its path is no name for a module, as that of `a-list.slg`, or two files make one module | card, Names: the path is the module |

## Check

| Code | Means | Enforces |
|---|---|---|
| `E-NAME-UNKNOWN` | a name resolves to nothing; a `use` names no module and no library on the search path; an effect or label of a library the module does not `use` | `30` section 2 |
| `E-NAME-AMBIG` | a name means two things: it is declared twice, or is bound both here and by a `use`<br>two fields of a record or two variants of one name<br>a handler that two libraries offer; a handler that more than one pretend, or none, could answer for, and the test names none | `30` section 2 |
| `E-NAME-SHADOW` | a new name is one that is in scope already: nothing shadows, so pick another<br>`it`, `self`, `result`, `old` or `by` where the language gives it a meaning, and the module calls something else so<br>a call of a core function whose name a local has taken | card, Expressions: no shadowing; words with a meaning in one place; core free names |
| `E-NAME-PRIVATE` | a name of another module that is not `pub` (tests and states excepted) | `30` section 2 |
| `E-NAME-KIND` | a name is used as something it is not (a type as a value, a rule as a type, `fail(...)` as a pattern)<br>a variant whose first letter is that of a name a pattern binds | `30` section 2 |
| `E-UNIT-ROUND` | what has more digits than its place keeps: a literal (`0.5ns`, `0.125USD`), or a product or quotient nobody has rounded | `30` section 5, units; `28`, Time |
| `E-UNIT-MISMATCH` | two units or currencies that do not agree | `30` section 5, units |
| `E-USE-CYCLE` | modules `use` each other in a cycle | card, Names: `use` has no cycles |
| `E-DECL-CYCLE` | a declaration needs itself: an alias or a rule set of itself, a constant whose value reads it, a type that no finite value has<br>a task that waits for its own run<br>rows whose `@access` asks a `fn` that sees only those rows itself | `30` section 2 |
| `E-KIND-UNKNOWN` | a declaration's kind is neither core nor from a used library | card, One declaration shape |
| `E-KIND-FORM` | a declaration has a part that its kind has no use for: a `const` with parameters, a `law` with a result, an `app` with a body<br>a parameter of an `app` that is given twice over: `rules: [a] = [b]`<br>a `flow` that is not about one field: `flow Name(at: Record.field);`<br>a use of a library's kind without a part that its header asks for, or with one more | card, One declaration shape |
| `E-KIND-LOCAL` | a kind used in the module that declares it: it is for the modules that `use` that one | `docs/idea/09-vocabularies.md`, A kind is a template |
| `E-LIB-FORM` | a word (a note, a kind, a handler, a pretend) is declared in a form that says nothing<br>a note without `@allows`; an operation with a body; a pretend arm that is not `handler.op(params) -> reply;`; a template that asks for what a use does not have; a note or a kind that the language has already<br>a declaration in a file of a library that does not hold such: a `rule` in `vocab.slg` | card, One declaration shape: a word is declared with the one shape; `docs/idea/09-vocabularies.md` |
| `E-NOTE-UNKNOWN` | a note that no core rule or used library defines | card, Core notes: an unknown note is an error |
| `E-NOTE-AMBIG` | a note or trigger two libraries the module uses both declare | `docs/idea/09-vocabularies.md`, Notes are closed and typed: one meaning |
| `E-RESERVED` | a form that is not part of 1.0, and that a later 1.x may give a meaning<br>`@place`, `Replicated[T, how]`, a declaration without a body, `@pre` and `@post` on a task, `@retry` on a rule, `@assume` beyond a task<br>a declaration that takes such a name | `docs/decisions/020-the-language-of-1-0-is-closed.md` |
| `E-NOTE-PLACE` | a known note on a kind it does not belong to | card, Core notes: a misplaced note is an error |
| `E-NOTE-ARG` | what stands in the parentheses of a note or a trigger: an argument that is missing, given twice, of no parameter or not of its type, claims included<br>a clause of a core note in another form | `30` section 9 |
| `E-NOTE-DUP` | a note that may appear once appears twice | `30` section 9, N-Once |
| `E-NOTE-CLASH` | two notes that exclude each other: `@memo` keeps results, `@alloc(none)` takes no memory | `30` section 9, N-Clash |
| `E-TYPE-ARITY` | a call or case gives too many, too few, unknown or repeated arguments; an item of a tuple, or an argument of a type, has a name | `30` section 4, T-Call |
| `E-LABEL-FLOW` | a value that is `@pii` or `@secret`, or made of one, goes to a place that does not say so<br>such a place: a state, a field, a parameter of an event, of a task or of a library, the data of an error, a text<br>a `@secret` value in the data of an error at all, or one with any label in its sentence<br>a parameter has the labels of its default for everybody who leaves it out: a command, a request, the clock, an event<br>a text says all that is in a value, also where a `fn` has a type parameter for its type, and in what a `try_call` came to<br>a write that runs only under a condition made of such a value<br>what is made of a row with `@tenant` goes to somebody who may not have the row: in a reply, by whether a call is refused, into a row of another, to a place that does not say whose it is<br>what goes too far inside a library is told at the argument, or the call, that brought it there, with the line of the library as a note | `05` Confidentiality labels |
| `E-MATCH-DEAD` | an arm of a `match`, or a statement, that never runs<br>an arm: those before it take all its values; `_` or a new name, which may be a misspelt variant, takes every value; no value of the type is like that<br>a statement: what stands before it always leaves | `30` section 4, T-Match |
| `E-MATCH-MISSING` | a value that no arm of a `match` takes; the arms to write are the edit | `30` section 6 |
| `E-TYPE-UNION` | a `type` that is one of several types or values: `Int \| Text`, `"small" \| "large"`, `1..=3 \| 7..=9`; between the `\|` stand variants, so the edit writes a sum or a claim | card, One declaration shape; `docs/decisions/020-the-language-of-1-0-is-closed.md` |
| `E-TYPE-MISMATCH` | a value, a pattern or an operand is of another type than belongs there<br>a member that values of the type do not have<br>a statement that does nothing: it gives a value, writes nothing, has no effect and cannot fail; in a test, one that says something and nothing asks whether it holds<br>`a -> b` where it is no step, case or entry | `30` sections 3 and 4 |
| `E-TYPE-AMBIG` | what is done with a value needs its type, and nothing says it: `[].first.size` | `30` section 3 |
| `E-HOLE-TYPE` | a hole where no type is expected and none is written | `30` section 4 |
| `E-STATE-FOREIGN` | a write to state of another module, or outside a rule, as in a pretend, or a `@given` setting another module's state | card, Names: a module owns its state |
| `E-PLACE-ASSIGN` | an assignment to something that is not a `var` or a `state` | `30` section 7 |
| `E-EFFECT-UNDECLARED` | a body has an effect that `@uses` does not list: a write of a state, or what a library does<br>written `@uses` count on every declaration, also one that lists nothing; a `pub` rule with an effect, and a `pub fn` with one of the world (`keys.read`), have to write one<br>a write to another entry than `@uses(s[k].write)` names: told at the write, or at the call | `30` section 8 |
| `E-PLACE-ALIAS` | two arguments of a call that may be one place, one of them `mut`; a place that is lent while the call, or another argument of it, changes it | `30` section 7 |
| `E-PLACE-ESCAPE` | a borrow outside the arguments of a call, or as its result<br>a rule called from where nobody has a place to lend, or would own what it gives: in a trace, an app, behind `@on` or `@idempotent` | `30` section 7 |
| `E-PLACE-CAPTURE` | a lambda writes a `var` around it or lends it to a call that does, which would be lost, or is kept and reads one, which would be an old value<br>a lambda ends an owned value, which ends once | `30` section 4, St-Var; section 7 |
| `E-PLACE-UNDO` | something in a rule can fail behind its first access of a device, itself or through a rule it calls | `14-systems.md`: a rule that fails changes nothing, and nobody takes back what a device was told |
| `E-LAYOUT` | the bytes of a layout do not come out: its parts are not its `@size`, or stand elsewhere than `@at` says<br>bits that fill no byte; a type that is no number of bytes; a layout inside itself<br>of a device: a register that is not 1, 2, 4 or 8 bytes wide, stands at no multiple of its width, or shares its bytes with another that is not the other half of a `@ro` and `@wo` pair | `29-first-vocabularies.md`, `layout` |
| `E-PLACE-MOVED` | an owned value is used after it was handed on, given back or read to its end; or is handed on in a loop that may run again | `30` section 7, M-Move |
| `E-PLACE-LEAK` | in a `machine` body an owned value has an owner still where the body, a block or one of several ways ends, or never had one | `30` section 7, M-Leak |
| `E-BUDGET` | a body under `@alloc(none)` makes, grows or copies a value of any size, a text or a collection, or calls what does or what nobody can look into | `30` section 5, O-Budget; card, Core notes |
| `E-ALTITUDE` | `own` or `ref` on a parameter of a body that is neither `machine` nor `foreign`; `own` as an expression | card, Machine altitude |
| `E-EFFECT-KIND` | an effect stands where its kind of declaration may have none: a `fn` only answers, and a rule or a task acts<br>an operation of a library's handler: a `rule` one outside a rule (`out.line` in a `fn`), a `test` one outside a test; a `fn` that reaches a `.write` effect (`screen.write`)<br>what has no effect at all and reads no state: a constant, a claim, the initial value of a state, the argument of a timer and the `fn` that says when it rings next<br>the body of a law, which has the worlds of its trace: a `fn` that it asks takes the value, `seen(w.orders, who)`<br>the sentence of an `error` that reads a state or asks a handler<br>a clause of `@access`, or a subject of an `@edge`, that does more than read states and the time; a `foreign` declaration whose `@uses` names a state | `30` section 8, E-Kind |
| `E-FAIL-UNDECLARED` | a `pub` declaration can fail with an error that its guards and its `@fails` do not name<br>by itself or by what it calls; `Missing` owes nothing<br>a pretend that fails with an error its operation does not name; only a `task` operation names one | `30` section 8; card, Libraries |
| `E-WORLD` | two items of a `@given` that leave one module, one place of a state or the clock different, or one handler: another pretend, or another state of it | `06-logic-and-tests.md`: what a test starts from |
| `E-APP-TRIGGER` | an app parameter names a rule without the trigger its library's app shape requires (`app Game(@on(tick) tick: rule, ...)`) | the library's `vocab.slg` |
| `E-GUARD-FORM` | a `@guard` clause is not `condition else Error`, or what stands behind the `else` is no error: a name, of a `@guard` also with data | card, Core notes: `@guard(p else Err)`, `@access(p else Err)` |
| `E-ACCESS-MISSING` | a rule that a trigger or an app lets the outside call and that takes the caller, `by`, without an `@access`<br>it offers the `fn`s of its module that ask about `by` | `27-authorization.md`; `30` section 9, N-Access |
| `E-ACCESS-ORPHAN` | an `@access` that names `by` on a declaration without that parameter, or on one that reaches rows whose `@access` asks who calls<br>a `task` that calls a `fn` with an `@access`, for a task goes on by itself and nobody calls it | `30` section 9, N-Access, N-Rows |
| `E-FLOW-EDGE` | an `@edge` of a `flow` is no move between two variants of its field, or is there twice<br>`via:` names no rule, or one that never writes the field; `by:` names no `fn` that is asked about the caller, or stands where there is none<br>`after:` is no length of time, leads into a variant that holds data, or stands beside another out of the same variant; the record has no key of its own by which the row would be found<br>a move that nothing takes; a second `flow` of one field | card, `@edge` |
| `E-FLOW-MOVE` | a rule that writes out a move no `@edge` of the flow lets it make, or that writes the field and has no edge at all | `30` section 5, O-Flow |
| `E-UNSUPPORTED` | what this target, or this check, does not do of a program that is well; never a silent wrong answer<br>as a warning of `spec-lang test`: what `spec-lang build` refuses of an app for what it names: a library without a runtime, a command that is taken, a `by` that nobody says | `src/README.md`, Limits |
| `E-OPEN` | two behaviours remain; the diagnostic lists both as alternatives. A chain of comparisons with `!=`, with `in` or of two directions is one<br>a step of a task with `@retry` that does something else the second time, or to something else: it adds, it draws, it is given a new id, or what hangs on a place that this try writes<br>a call to the outside that the next try may make under another key: one of the program's own, or the number of the step; and one that asks again in the same try | card, Minimal and sufficient |

## Lint (warnings; errors under `--deny warnings`)

| Code | Means | Enforces |
|---|---|---|
| `W-LINT-WHY` | a `pub` rule without `@why` | card, Core notes: `@why` is the reason |
| `W-LINT-UNUSED-USE` | a `use` whose name is never used | `34-hygiene.md`: nothing unused |
| `W-LINT-UNUSED-DECL` | a non-`pub` `fn`, `type` or `const` nothing refers to, a `state` nothing reads, or an `event` no rule emits or, when it is not `pub`, nobody hears | `34-hygiene.md` |
| `W-LINT-UNUSED-LOCAL` | a `let`, a `var` or a name in a pattern that nothing reads: what is only written is not read. Not the variable of a `for`, which may only count, and nothing in a body with a hole | `34-hygiene.md`: nothing unused |
| `W-LINT-UNUSED-PARAM` | a parameter of a `fn` or a `rule` that neither its notes, nor a later default, nor its body reads. Not of a `foreign` body, nor of one with a hole | `34-hygiene.md`: nothing unused |
| `W-LINT-UNNAMED-ARG` | two arguments side by side for parameters of one type, neither with its name: a swap would not show. Not in a record or a variant built of literals | card, Expressions: name arguments after the first |
| `W-LINT-EFFECT-UNUSED` | `@uses` lists an effect the body never has: also every entry of a state where each write is seen to go to one that can be named (the edit is that note), or an entry that no write goes to | `30` section 8 |
| `W-LINT-FAIL-UNUSED` | `@fails` names an error the body never gives | `30` section 8 |
| `W-LINT-DEAD-ELSE` | an `else` behind what cannot fail and is no `Option` | `30` T-Else |
| `W-LINT-IDLE` | a part of a body decides or changes nothing<br>a condition that is always so, or never; an `else if` that asks what one above it asked; `a - a`, `a * 0`; a loop that its first turn always leaves; a value of a `var` that nothing reads<br>what a named constant holds is a switch, and no condition that is always so | `30` section 8 |
| `W-LINT-NO-EXPECT` | a test with no `assert` and no `->` step (and not used by `@given`) | card, Tests |
| `W-LINT-NO-CHECK` | a program without a `@cases` row, a test or a law, also one that declares nothing yet<br>modules of which no check runs a `fn` or a rule, all in one warning; what only a backend can run is not asked for<br>only `spec-lang test` says it, and stays green | card, Tests |
| `W-LINT-LAW-INERT` | a law's trace names a rule that writes no state the law reads | `06-logic-and-tests.md`: a law checks what rules change |
| `W-LINT-EVERY-ROW` | a rule that somebody outside or another module may call reads the rows of a state with `@access(owner -> ..)` and gives them to whoever that is, in its reply, in the data of an error or outside (`out.line`)<br>or it gives one row, or a part of one, by a key that whoever calls may say, `orders[no]`, and nothing asks whose it is<br>also a `fn` that the outside asks and that has no `@access` itself | `27-authorization.md`, Access on rows and fields: only a `fn` with an `@access` reads as its caller |

## Test

| Code | Means | Enforces |
|---|---|---|
| `F-CASE` | a `@cases` row, on a `fn` or on a test, gave another value or refusal than it states, the data of the refusal included when the row writes data | card, Tests: table |
| `F-TEST` | a scenario step, `assert` or expectation did not hold; in a property, for a generated input (shrunk) | card, Tests: scenario, property |
| `F-LAW` | a law was false in a run: the counterexample is the shortest one found, with the calls that lead to it<br>of a law over a trace: any part of the trace from its start counts, the empty one too; it says whether the run began in a world that the rules reach, or in one drawn from those the types allow<br>where it was drawn: what in the program does not rule that world out, and the law of a state that does, when one fits | card, How it runs 2; Traces |
| `F-BLOCKED` | a test did not run: its `@given` parent failed, or it reached a `?hole`; unlike `B-FOREIGN`, it fails the run<br>a law asks of the time after a trace what no end of it shows or rules out | `06-logic-and-tests.md` |
| `E-CLAIM` | a value is outside of what its type allows: a range (`1..=5`), a size (`Text[1..=80]`) or a `where`<br>where: an argument, a result, a field, an initial value, a `@given`, a `var`, or a write to a state or to a part of one, and then every type around the part is asked again<br>a value that a member or an operator of the core does not take: `xs.take(-1)`, `5.clamp(7, 3)`<br>a map key of the wrong type; a write or a call whose entry only the run can tell, and that `@uses` does not name<br>before anything runs: a type that no value has, by its ends or because its patterns and its size leave no text; a literal text that does not have the size or the pattern written for it<br>a literal that is none: a `date".."`, `url".."` or `re".."` that says nothing; a number with a width that is not whole or does not fit (`300u8`)<br>`spec-lang prove` reports with it every promise that a run breaks | `30` section 5, O-Sub; section 8 |
| `E-CLAIM-PRE` | a call whose `@pre` is false or fails: the caller owes it, so no `else` handles it<br>in a trace whoever generates a call is its caller, and does not make this one<br>where the `@pre` is a library's, the error stands at the call in the program | `30` sections 5 and 10 |
| `E-CLAIM-POST` | a body gave what its own `@post` rules out, or an `old(..)` of it fails | `30` sections 5 and 10 |
| `E-CLAIM-NEXT` | the `fn` that says when a trigger rings next counts from the moment it is asked, or leaves out a time<br>asked again on the way to the first time, it gives another one (`note daily(at: Time) = next_daily;`), so when the timer rings would hang on when somebody looked | `30` section 10, Tm-Next |
| `E-RUNTIME` | evaluation stopped: a type error found by running, an overflow beyond the engine's integers, a step budget, turns that follow one call without an end, a trace whose steps hold too much memory, an evaluation nested too deep (a recursion that does not end) | `src/README.md`, Limits |
| `E-GEN` | no value of a parameter's type could be generated | `06-logic-and-tests.md`: tight claims are an error, not a skip |
| `E-SPECIAL` | a branch on a value that no type, constant, state or law names, and without which only the examples with that value fail; a warning of `spec-lang test` | `08-approval-and-anti-cheating.md` |
| `E-VACUOUS` | a check says nothing: it holds whatever the program does, or it waited in all its runs for something that never came<br>an `assert`, a law, a note or a `where` whose condition is so whatever the values are: an error of the check<br>a rule of a trace that refused every call, with the test it could start from where one lets a call in; the left of an `implies` that was never true; an `assert` that was never reached: a warning of `spec-lang test`<br>a time that a law or a rule of its trace asks about, and that none of its traces came to: a warning of `spec-lang test`<br>an `if` whose two sides are one; a write of what is there already, or one that the next write replaces before anything reads it, but where a `flow` judges the write; a `Trace[lines]` of a state that no rule writes | `08-approval-and-anti-cheating.md` |
| `E-PENDING` | a started task that waits for its next try when a test ends which neither calls `tasks.drain()` nor reads `tasks`; a warning of `spec-lang test` | `29-first-vocabularies.md`, Jobs and schedules |

## Blocked (counted apart; not a failure)

| Code | Means | Enforces |
|---|---|---|
| `B-FOREIGN` | a check reached a `foreign` body, which only a backend runs; the check is `blocked`, its evidence `assumed (foreign <lang> "<symbol>": runs only on a backend)`, and the run stays green | card, Altitude is the form of the body: foreign evidence starts at assumed |

## Edit (a request that `spec-lang edit` does not carry out)

| Code | Means | Enforces |
|---|---|---|
| `E-EDIT` | an edit that cannot be made: its target or place is not there, its text is of another kind, the new name is no name, two edits change one text | 07 The verbs |
| `E-STALE` | a declaration changed since the author read it; the reply has it as it is | 07 The verbs |

## Prove (`spec-lang prove`)

| Code | Means | Enforces |
|---|---|---|
| `E-LEDGER` | under `--check`: the committed `spec-lang.ledger` cannot be read, or is not what the program earns | `04-evidence.md`, Policy, admission, ledger |
| `E-PROVE-AUDIT` | a run of a declaration differs from the terms its claims are proved in: a defect of this toolchain; nothing of the declaration is proven | `docs/decisions/010-built-in-prover.md` |
| `E-PROVE-UNSOUND` | a run breaks a claim that has a proof the kernel accepted: a defect of this toolchain; the claim is not proven | `docs/decisions/010-built-in-prover.md` |

No program is known that gets one of the last two: it would show the defect, which is then mended.

## Reserved

Codes the design gives and no stage reports. The owner is the area whose work reports it first: that change moves the row up to its stage, with what the code enforces, and adds a case under `src/golden/`. A reserved code in the Rust sources fails `every_code_is_registered`.

| Code | Means | Owner |
|---|---|---|
| `E-HOLE` | a hole in something that is built or landed | verbs |
| `W-LINT-CONTAINS` | `xs.contains(x)` where `x in xs` is the one spelling | types |
| `E-PLACE-SPAN` | a rule that touches two places, or waits for another | machine |
| `W-LINT-WITHIN` | the limits of the callees add up to more than the caller's | machine |
| `E-PLAN-REFUSED` | the target cannot keep a claim, a place or a budget; one per need | LIR |
| `E-VOCAB-OVERLAP` | two libraries that give one declaration two meanings | vocab |
| `E-PKG-MISSING` | a `use` of a package that is not in the lock or not in the store | vocab |
| `E-PKG-CONFLICT` | two versions of one package | vocab |
| `E-PKG-FORM` | a package that is not one: no version, a symlink, a submodule | vocab |
| `E-LOCK-HASH` | bytes that differ from the lock | vocab |
| `E-WEAKER` | a guarantee that got weaker without an approval | verbs |
