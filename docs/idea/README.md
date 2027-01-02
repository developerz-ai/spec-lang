# The idea

Read [`00-thesis.md`](00-thesis.md), then [`01-language-card.md`](01-language-card.md). Everything else expands one axiom.

> **Design.** Every `slg` block here parses. What of it runs: [the status](#what-runs), form by form.

| Doc | Hook |
|---|---|
| [`00-thesis.md`](00-thesis.md) | The AI writes logic and tests, the interpreter runs them, the compiler generates the software. Ten axioms, where it fits and where not, and what would prove it wrong. |
| [`01-language-card.md`](01-language-card.md) | The whole language on one page. What a model gets before it writes. The charter: it wins over every other doc. |
| [`02-syntax.md`](02-syntax.md) | Why it looks like this: token counts on nine tokenizers, fault probes, blind-author trials. |
| [`03-types-and-claims.md`](03-types-and-claims.md) | A type is a kind of value plus claims. Units, money, states and budgets from one mechanism. |
| [`04-evidence.md`](04-evidence.md) | How each claim is known, what it trusts, how that survives calls, foreign code and backends. |
| [`05-effects-and-trust.md`](05-effects-and-trust.md) | Effects, capabilities, secrets, tenants, and model output as an untrusted type. |
| [`06-logic-and-tests.md`](06-logic-and-tests.md) | The centrepiece: idea, logic, test, counterexample, fix. Scenarios without step definitions. |
| [`07-agent-loop.md`](07-agent-loop.md) | The verbs, diagnostics that carry the edit, token-budgeted slices, many agents on one checkout. |
| [`08-approval-and-anti-cheating.md`](08-approval-and-anti-cheating.md) | What a human approves without reading source, and how an agent is kept from weakening a law to go green. |
| [`09-vocabularies.md`](09-vocabularies.md) | What a domain module is: kinds, notes, laws, expansion. Terminating, hygienic, composable. |
| [`10-compiler-and-ir.md`](10-compiler-and-ir.md) | Interpreter first, then one typed tree that every printer reads. No model and no guess in the build. |
| [`11-backends-and-parity.md`](11-backends-and-parity.md) | A backend claims, proves parity by running the same tests, or refuses. |
| [`12-frameworks.md`](12-frameworks.md) | [Ultimate](https://github.com/developerz-ai/ultimate) as the first framework, one feature measured, an ordinary Tuesday. |
| [`13-games.md`](13-games.md) | Deterministic simulation logic over an existing C++ simulation today and [anygame](https://github.com/developerz-ai/anygame-engine) later. |
| [`14-systems.md`](14-systems.md) | A kernel, a database, and the compiler in itself: what is gained, what stays by hand. |
| [`15-domain-tour.md`](15-domain-tour.md) | One short program per domain, web to robotics. |
| [`16-corpus.md`](16-corpus.md) | Where small ideas became large code, counted, and eight cases where a language would not help. |
| [`17-inspirations.md`](17-inspirations.md) | What other languages do best and regret: each idea, what became of it here, and what was turned away. |
| [`18-prior-art.md`](18-prior-art.md) | Who tried, what happened, and the parts nobody seems to be doing. |
| [`19-density-and-experiments.md`](19-density-and-experiments.md) | The metric, what is measured so far, the control arms and the kill criteria. |
| [`20-roadmap.md`](20-roadmap.md) | Cheapest disproof first. |
| [`21-risks.md`](21-risks.md) | Twelve ways this dies, each with a trip-wire. |
| [`22-lifecycle.md`](22-lifecycle.md) | Schema evolution, migration, production feedback, adopting it in an existing app. |
| [`23-memory-concurrency-distribution.md`](23-memory-concurrency-distribution.md) | Immutable by default, compile time for free, no async colouring, parallel by purity, places and replicas in the types. |
| [`24-examples.md`](24-examples.md) | Whole programs, all designer-written, all parsing. |
| [`25-grammar.md`](25-grammar.md) | The grammar, exactly as the parser and the reference checker read it. |
| [`26-program-structure.md`](26-program-structure.md) | How to lay out a program, from one file to a fleet: modules, ownership, boundaries, apps. |
| [`27-authorization.md`](27-authorization.md) | One model for who may do what, on every surface. |
| [`28-standard-library.md`](28-standard-library.md) | Every core name with its signature. |
| [`29-first-vocabularies.md`](29-first-vocabularies.md) | The exact kinds and notes of `web`, `jobs`, `errors`, `game` and `storage`. |
| [`30-type-rules.md`](30-type-rules.md) | Typing, effects and evaluation, precise enough to build one checker twice. |
| [`31-dropping-down.md`](31-dropping-down.md) | A little backend code behind a contract, as C keeps a little assembly. |
| [`32-build-layout.md`](32-build-layout.md) | Where generated software goes, compared with TypeScript. |
| [`33-data-structures-and-algorithms.md`](33-data-structures-and-algorithms.md) | The collection is meaning, its storage is a plan; cost as a tested claim; what stands in the place of a monad. |
| [`34-hygiene.md`](34-hygiene.md) | RAII and the other habits of healthy programs: impossible to break, checked, derived, or still yours. |
| [`35-packages.md`](35-packages.md) | Sharing ideas: source with laws, over git, and adding one runs none of its code. |
| [`36-extending.md`](36-extending.md) | Words, policies, worlds and targets can be added; grammar cannot. What replaces macros and code generators. |
| [`37-optimizer.md`](37-optimizer.md) | How generated code beats hand-written code: strategies borrowed from gcc, LLVM, the JVM, JITs and databases, each licensed by a fact the source states. |

## What runs

> `As of 2026-12-23`. The only dated status in the design docs. `bun scripts/docs/status.ts` fails on a row that names no evidence, and on a refused form without a row.

A `yes` is shown by programs of [`src/corpus/`](../../src/corpus/README.md) and `pocs/` that are green on the engine; a `refused` by a case of [`src/golden/`](../../src/golden/README.md), which holds the program and the code it gets, or by a command `spec-lang` does not have. A form in no row is not claimed. `E-UNSUPPORTED` is what one target or one kind of check does not do; any other code says that the language has no such form, or keeps it ([020](../decisions/020-the-language-of-1-0-is-closed.md)).

A fence in the colours of the language is a program in every page here: it checks and its tests and laws pass, by itself or with the few lines that a comment above it holds, or it shows the error that the comment names (`bun scripts/docs/fences.ts <page>`; the pages that still have one that does not are in [`fences.txt`](../../scripts/docs/fences.txt)). A sketch of something that is not built stands as plain text.

| Form | Runs | Shown by |
|---|---|---|
| **Kinds** | | |
| `type`: record, sum, alias, range, `T where claim` | yes | f01-records, f02-sums, f03-ranges-claims |
| the end of a range in a type: a literal, a constant, whole numbers computed from those | yes | num-sizes |
| `Text[1..=500]`, `Text[6]`: a text by its size in code points, `Bytes[16]` by its bytes; a literal of another size is an error before the run | yes | types-sized, types-sized-bytes |
| `type` with a range end that a call gives, a union of types, a `state` or a `type` inside its braces, a `law` or a `test` inside those of a generic one | refused | E-TYPE-MISMATCH/type-range-bound, E-TYPE-UNION/type-union, E-TYPE-UNION/of-the-language, E-KIND-FORM/nested-declarations |
| a value of `Bytes` or of `Bytes[16]` drawn for a parameter of a test or a law | yes | machine-layouts, draws-of-bytes |
| type parameters of a `type` and a `fn`: `Tree[T]`, `first[Int](xs)`; a function given to a `fn`, held by its locals, or its result | yes | types-generics |
| an argument of either that has a claim, `Page[Score]` with `type Score = 0..=100`: asked of what is written, built and drawn | yes | types-generics-claimed |
| `@cases` of a generic `fn`: each row at the types of its own arguments | yes | types-generics-rows |
| a call of what an expression gives: `adder(2)(n)`, `(x => x + 1)(n)`, `steps[i](n)` | yes | types-called-results |
| a bound on a type parameter, one on a `rule`, a function type outside a `fn`, a recursion at ever other types | refused | E-KIND-FORM/generic-bound, E-TYPE-MISMATCH/type-function-stored, E-DECL-CYCLE/generic-growing |
| `fn` `rule` `law` `test` in the braces of a type: `s.end()`, `Span.until(3)` | yes | types-members |
| `Atomic[T]` in a `machine` body: `load` `store` `replace_if` `fetch_add` with their orders; tests and laws read the value itself. Every check runs them one after the other, Rust and C++ print the orders, TypeScript and Ruby the value | yes | machine-ring |
| `[n: Int]` on a `type` and a `fn`, `Array[T, n]`, `Array(fill: x)`, `fn` and `rule` in the braces of a generic type; Rust and C++ refuse an array of more than 64 KiB, which would lie on the stack | yes | machine-arrays |
| `const` `state` `fn` `rule` | yes | f33-modules-consts, f26-state-ownership, f19-loops-var-return, f24-rule-atomic |
| `test`, and `law` over one `Trace` or over values alone | yes | f28-scenarios, f29-properties, f30-laws-traces, laws-over-values, traces-in-vain, draws-of-close-traces |
| `app` | yes | pocs/todo-app, pocs/platformer |
| `task`: its steps, `start`, `all`, `race` with `timeout` | yes | world-task-steps, world-all-race |
| a task that calls one with a key, with tries or with a budget that ends it, and waits for how that run ends; every app refuses it | yes | world-called |
| a call of a `task` in a test while the run of its key waits for its next try: it joins that run | yes | world-called |
| a task that waits for its own run | refused | E-DECL-CYCLE/a-task-that-waits-for-itself |
| two runs that wait for each other, by keys that are computed: only a run finds them, and says who waits for whom | yes | F-BLOCKED/two-runs-that-wait |
| `event`: `emit`, delivery after the commit, late, again and overtaken in a trace | yes | world-events |
| `kind`: a library's, or of a module of the program | yes | vocab-errors, vocab-own-kind |
| `flow` with `@edge`, `via:` and `by:` | yes | access-flow-edges |
| `after:` on an `@edge`, a length of time or a constant that is one: the record takes the edge by itself | yes | access-flow-deadline |
| an `after:` of a record in an `Option`, a variant or a tuple; a flow of a record in a list, a set or a key | refused | E-FLOW-EDGE/after-inside-an-option, E-FLOW-EDGE/flow-in-a-list |
| in the template of a `kind`: a type and a state of one name; `@each`, copies of a child for the items of a list; kinds and notes of the modules it uses; locals of its own beside those of a use | yes | vocab-type-and-state, vocab-lists, vocab-nested, vocab-locals |
| in the template of a `kind`: a `handler`, type parameters, copies of copies | refused | E-LIB-FORM/parts-of-a-template, E-LIB-FORM/copies-of-copies |
| a `by:` that only the write can ask about, also in a rule that is asked about one move at its start and makes others | yes | access-flow-asked |
| in the template of a `kind`: `@each` on a parameter, `this.kept.f`, `f.lent`; `@requires` on a kind | yes | vocab-remembers, vocab-systems, vocab-lent |
| `@mmio(addr) layout` of `use kernel;`, a kind that the toolchain opens (`foreign expand "layout"`): registers, `.read()`, `.write(x)`, `@ro` `@wo` `@at`, `Uart.writes` in a test; no check reaches an address, so in the tests of a printed program a device is what its registers hold and what was written; every app refuses it | yes | machine-uart |
| a `layout` in memory, `use storage.layout;`: `x.encode()`, `Page.decode(b)`, words by `@endian`, `Bit` `Bits[n]` `Bytes[n]` `Array[T, n]`, `@size` `@at` | yes | machine-layouts |
| in a `layout`: `Bytes[n]` and `Array[T, n]` of a field `n` before them, `Rest` | yes | machine-measured |
| a note that stands for declarations beside the one it is on, a use of a kind too | yes | vocab-notes, vocab-systems |
| a library's notes, triggers, handlers and app shape | yes | f32-effects-out, pocs/todo-app, pocs/platformer |
| a `note`, a trigger, a `handler` and its pretends, declared by the program itself | yes | vocab-note-values, vocab-handler |
| `entity`, `query` and `page` of `libs/web`, `payments.charge`; no browser shows a page | yes | vocab-web-order, vocab-web-todo |
| `@on(http.get("/orders/{id}"))` and its like on a rule or a `fn`: an app answers there over a socket, `<bin> serve` | yes | pocs/shop-api |
| `http.call` of `libs/http`, from a `task`, and in a test `http.reply` and `http.calls`; an app asks the other machine, over TLS and by a proxy where one is named | yes | vocab-http-hooks, app-hooks |
| a kind of a library that the module does not use | refused | E-KIND-UNKNOWN/domain-kind |
| **Bodies** | | |
| an expression or a block | yes | f18-lambdas, f19-loops-var-return |
| `foreign`: a check that reaches one is blocked | yes | f31-foreign |
| `?hole`: runs until reached | yes | F-BLOCKED/hole |
| `machine`; an app that comes to one is refused | yes | machine-members |
| declared only, `fn f(n: Int) -> Int;`: kept for a later version | refused | E-RESERVED/body-declared |
| **Notes** | | |
| `@why` on every kind of declaration, `@guard`, `@uses` | yes | f23-rule-guards, f24-rule-atomic, access-flow-edges, machine-uart |
| `@cases` on a `fn` or a `test` | yes | f20-conditions-logic, f29-properties |
| `@given` a state or a test | yes | f27-given-chains |
| `@given` several tests, a test after a state, one entry of a map, `clock.at(9h)` | yes | world-given, world-clock |
| `@given` a pretend, told how to behave; what a test told a handler goes on in those that start from it | yes | vocab-handler, given-what-was-told, records-begin-anew |
| `@on` a library's trigger, `@target` | yes | pocs/todo-app, pocs/platformer |
| an app in which something waits: each command does what fell due, `serve` stays | yes | app-remind, app-starts, app-offers, app-parcels |
| an app whose tasks call the outside: ready calls at once, none while the store is locked, each reply kept; a library makes them that has a runtime for it; a server makes them as a command does | yes | app-calls, app-serves |
| an app that takes or stores a `Date`, a `Url` or a `Time`, an `Id`, a `Token`, a `Decimal`, `Money`, a `u8`, a `Text[1..=80]`: the text of a literal without its frame | yes | app-visits, app-bills |
| `@on` an event, its parameters by name | yes | world-events |
| `@on(every(..))`, `@on(tick(..))` without a library | yes | world-timers |
| `@on` a trigger of a library that says when it is due, `daily(3h)`, `cron("0 9 * * 1")` | yes | vocab-jobs-calendar |
| a timer whose next time hangs on a state, `every(hours * 1h)`: it rings as often as it ever may, and its rule asks the state | refused | E-EFFECT-KIND/timer-reads-state, E-EFFECT-KIND/timer-argument-reads-state |
| `{name}` inside a `@why` | refused | E-NOTE-ARG/why-interpolated |
| `@pre` `@post`, `result`, `old(..)` | yes | contracts |
| `@pre` `@post` of a `task` | refused | E-RESERVED/contract-on-a-task |
| `@within(d, over: stop)`, `over: refuse`, on a `task` | yes | world-crash |
| `@within(d)` on a `task`, which only reports: `test` lists it as stated, since no run here measures a time | yes | world-crash |
| `@within(d)` on a `rule` or a `fn`, `@within(d, per: 10_000)` for so many calls together: stated as well; `@alloc(none)`: checked against the body and all it calls, stated for a `foreign` one. An app that comes to any of them is refused, for no target measures it | yes | notes-budgets |
| `over:` on a `rule` or a `fn`; `@alloc(none)` on a `task` | refused | E-NOTE-ARG/within-of-a-rule, E-NOTE-PLACE/alloc-of-a-task |
| `@retry` on a `task` | yes | world-retry |
| `@idempotent`, on a `rule` and on a `task` | yes | world-idempotent, world-retry |
| `@retry` on a `rule` | refused | E-RESERVED/note-retry |
| `run.attempt`, `run.due`, `run.key` of `jobs` in the body of a `task` | yes | world-run-facts |
| `@assume` on a `task`: its steps may be done twice | yes | world-retry |
| `@access` on a `rule`, over `by`, the parameters, states and `fn`s | yes | access-rules |
| `@fails(Err, ...)` on a `fn`, a `rule` and a `task`; what a `pub` one can fail with is in it | yes | types-fails, world-task-steps |
| `@access(owner -> all)` on a `state` of rows: who may write one, and what a `fn` with an `@access` sees; a rule that gives them all to whoever calls is a warning | yes | access-rows |
| a `task` that asks a `fn` with an `@access` | refused | E-ACCESS-ORPHAN/query-in-a-task |
| `@access` on a `task`, asked at each start and call | yes | access-task |
| `@memo(size: n)` on a `fn` that reads no state | yes | notes-memo |
| `@assume` on anything else, `@place` | refused | E-RESERVED/note-assume, E-RESERVED/note-place |
| `@pii` `@secret` on a type, a state, a field, a parameter; the reply of a rule may still have one | yes | types-labels, draws-of-labels |
| `@tenant(x)`, `@tenant(x, of: f)` on a record or an `entity`: a check before anything runs, which refuses a row that goes to somebody else and offers the filter | yes | types-tenants |
| a note on a parameter of an `app` | refused | E-NOTE-PLACE/note-on-parameter |
| **Data** | | |
| `Bool` `Int` `Text` `List` `Map` `Set` `Option`, tuples, ranges as values | yes | f04-int-edges, f11-list-access, f14-set, f15-map, f16-option-else, f21-tuples, f22-range-values |
| construct, defaults, `.with`, `m[k] = v`, `m[k].f = v` | yes | f01-records, f15-map |
| structural `==`, one order of values | yes | f17-equality-order |
| the core library on these types, but for the row below | yes | f05-int-mod, f07-text-size, f08-text-trim, f10-text-ops, f12-list-transform, f13-list-order |
| `a.div(b, floor)` of whole numbers | yes | num-rounding |
| `entries` of a `Map` | yes | map-entries |
| `/` on `Int` | refused | E-OPEN/division |
| `now()`, `clock.at`, `clock.advance` | yes | world-clock |
| `Id[T]`, `Id(1)` in tests and constants | yes | types-ids, draws-of-ids |
| `Id.fresh()` | yes | world-ids |
| `random.token` | yes | world-token |
| `random.int`, `random.seed`, and in a test `store.conflict` | yes | world-random |
| `Decimal` `Decimal[2]` `Money[USD]`, `split`, `round(half_even)`, `19%` | yes | num-money |
| `Float`, `sqrt` | yes | num-float |
| `u8 ... i64`: `5u8`, `u8(n)`, `u8.wrap(n)`, arithmetic that wraps | yes | num-words |
| `Bytes`, `b"a\x00"`, `b[i]`, `x.to_bytes(little)`, `u16.of_bytes(b, big)` | yes | num-bytes |
| `Token`, `Token("t1")` in tests and constants | yes | types-token, draws-of-tokens |
| `Replicated[T, how]`: kept for a later version, also as a name | refused | E-RESERVED/type-replicated, E-RESERVED/names |
| **Expressions** | | |
| `if`, `match`, `and or not implies`, chained comparison, `in` | yes | f02-sums, f20-conditions-logic |
| `let var for while return assert` | yes | f19-loops-var-return |
| `return` in an arm of a statement `match` | yes | types-match-return |
| `+ - * ^ mod`, `band bor bxor shl shr` | yes | f04-int-edges, f05-int-mod, f06-bits |
| an error with data in a guard: `else Full(cap)`; in a test `-> fail Full;` asks for it whatever its data | yes | errors-with-data |
| `fail E`, `x else v`, `x else fail E` | yes | f16-option-else, f25-rules-in-rules |
| `try_call`, and an error's name in `Err(..)` | yes | types-try-call |
| the sentence of an `error` in a printed app: at a shell behind its name, from a server as `why`; left out where it stops | yes | app-refusals, app-seats |
| that sentence reading a state | refused | E-EFFECT-KIND/sentence-reads-state |
| a label in that sentence, a `@secret` in the data of an error | refused | E-LABEL-FLOW/into-a-sentence, E-LABEL-FLOW/a-secret-in-an-error |
| an error of another module by its path: `fail desk.Held(1)`, `@fails(desk.Held)`, `Err(desk.Held(by))` | yes | types-errors-by-path |
| the data of an error that no `type` declares, in a pattern | refused | E-TYPE-ARITY/error-data-in-a-pattern |
| a world that stands for the one state of its module: `s.before[k]` | yes | types-single-world |
| lambdas: `it`, `x => ...`, a block | yes | f18-lambdas |
| patterns: literal, variant, tuple, name, `_` | yes | f02-sums, f21-tuples |
| a `.is(...)` that binds a name | yes | types-is-bindings |
| patterns: a range of `Int`, a record; every value has an arm and every arm a value | yes | types-patterns |
| alternatives in a pattern, `0 \| 10 => ..`, `Some(1 \| 2) => ..`, `n.is(0 \| 1)`; a constant as an end of its range | yes | types-pattern-sides |
| a pattern as a parameter of a lambda: `((a, b), n) => ..`, `Line(sku, qty) => ..` | yes | types-patterns-in-lambdas |
| a pattern that is a range of another type | refused | E-TYPE-MISMATCH/pattern-range-of-text |
| `"hi {name}"` | yes | f09-text-interpolation |
| `Time`: `90s`, `1.5h`, `t in 9h..<17h`, `t.div(1min, floor)` | yes | num-time |
| `Float[m/s²]`, `3kg`, `9.81[m/s²]`, `4KiB`, `x ± 2%` | yes | num-units |
| `Date`: `date"2026-12-23"`, `due + 3`, `late - due`, `<`, `due.weekday` | yes | types-date, draws-of-dates |
| `Url`: `url"https://a.example/x"`, `u.host`, `u.port`, `u.query` | yes | types-url, draws-of-urls |
| a `Url` whose host is not ASCII or has `xn--`, or with a `\` in it | refused | E-CLAIM/url-host, E-CLAIM/url-backslash |
| `Regex`: `re"[a-z]+"`, `t.matches(r)`, a type that claims one and is drawn from it | yes | types-patterns-of-text, draws-of-patterns |
| a class of Unicode in a pattern, `re"\p{L}"` | refused | E-CLAIM/regex-unicode-class |
| `f"n is {n}"`, any other word before a text | refused | E-PARSE-LEX/theirs |
| an escape that no text and no `Bytes` has: `"\q"`, `b"\q"` | refused | E-PARSE-LEX/bytes-escape |
| `Int[m]` | refused | E-TYPE-MISMATCH/type-int-unit |
| `grid[1, 2]`, `xs[a:b]`, `(x: 1, y: 2)`: the edit writes a tuple, `drop` and `take`, or the record | refused | E-TYPE-ARITY/index-several, E-TYPE-ARITY/group-named, E-TYPE-ARITY/group-of-a-record |
| `mut` on a parameter of a rule, `mut place` at the call, `ref` into a `machine` body | yes | machine-members, machine-lent, access-flow-lent |
| `own T` into and out of a `machine` rule, `s.live(T)` in a law | yes | machine-own |
| **Modules** | | |
| path is the module, `use`, `pub`, a module owns its `state` | yes | f26-state-ownership, f33-modules-consts |
| **Tests** | | |
| table, property, scenario, nested context | yes | f20-conditions-logic, f29-properties, f28-scenarios, f27-given-chains |
| trace: `t.steps` with `event reply before after`, `t.states`, a set of events | yes | f30-laws-traces |
| a `law` over `Trace[lines]` of a state: every rule that writes it | yes | laws-of-a-state, vocab-table |
| `Trace[..]` that is no parameter of a law or a `fn`, as in a `test`; a state in a named set of rules | refused | E-TYPE-MISMATCH/trace-of-a-state, E-TYPE-MISMATCH/trace-in-a-test, E-NAME-KIND/state-in-a-rule-set |
| `tasks.drain`, `tasks.dead` | yes | world-retry |
| `crash`, `net.drop`, `net.duplicate` | yes | world-crash |
| a `law` over two traces of the same rules, also where time passes and events are heard | yes | laws-over-two-traces, laws-over-two-traces-that-draw, laws-over-two-traces-in-a-world |
| time that passes in a trace, `at` of a step | yes | world-clock, world-timers |
| `@given` on a law: every trace starts in that world | yes | laws-given-a-world, draws-from-a-given |
| faults that no test lists: a law whose trace has a task that calls out is asked of a lost reply, a lost request, an outage and a crash at each call, and of a start that comes twice | yes | world-faults |
| `t.eventually`, `t.within`; `at` of a state of a trace | yes | world-liveness, within-a-task |
| `t.eventually` in a `fn`, for something made of the steps, or in a law over two traces | refused | E-OPEN/liveness-in-a-fn, E-OPEN/liveness-of-an-index, E-OPEN/liveness-of-two-traces |
| **Verbs** | | |
| `test`; with `--watch` again at every save, what is red first | yes | spec-lang test |
| `parse`: every syntax error of a file; `fmt`: the one layout | yes | spec-lang parse, spec-lang fmt |
| `build` into Rust, TypeScript, Ruby and C++ | yes | spec-lang build |
| `bench`: the time of the checks in the interpreter and in each printed language, where the answers are equal | yes | spec-lang bench |
| `view` of a declaration, as pseudocode, as a diagram | yes | spec-lang view |
| `--json`: one reply of one form | yes | spec-lang test, spec-lang view, spec-lang edit, spec-lang build, spec-lang diff, spec-lang land, spec-lang story, spec-lang edges, spec-lang fill, spec-lang ask, spec-lang laws |
| `edit`: a change by name, several at once or none, with the outcome of every check it touches | yes | spec-lang edit |
| `diff`: what two folders, files or commits do differently, by the smallest input or the shortest run that shows it; as text, Markdown or JSON; `--story` tells each as given, when and then, with the test that says it | yes | spec-lang diff |
| `run`, `repl`: what a call answers and changes, from the initial world on | yes | spec-lang run, spec-lang repl |
| `explain`: ten lessons, each word with a program, each code with a wrong one and a right one, each word of a library with its form and the `use` that brings it, a word of another language with what it is here; `doctor`: the compilers a build needs | yes | spec-lang explain, spec-lang doctor |
| `story`: a check, or the run that breaks a law, as given, when, then in plain words; `--markdown` with a sequence diagram | yes | spec-lang story |
| `lsp`: diagnostics while somebody types, the edits that mend them, hover, definition, references, rename, formatting, outline, completion by type, signatures, colours by meaning, hints, who calls whom, each check run from its line, the run that breaks a law as a story | yes | spec-lang lsp |
| `edges`: of each guard and branch of a `fn` or a rule the two calls beside it, and the `@cases` rows that pin them | yes | spec-lang edges |
| `fill`: the short bodies that the types, the `@cases`, the tests and the laws leave for a hole: of a `fn`, of the condition of a `@guard`, of a value inside a body, each with the checks it passes; where two differ the smallest input on which they do, with a row for each answer; nothing is written unasked | yes | spec-lang fill |
| `ask`: each small mistake that no check notices as a question to a person, with the smallest input and the answers as edits | yes | spec-lang ask |
| `laws`: what was always true of the states and functions and stands nowhere, as at most five questions, each with its law, how hard it was tried and a small mistake that it would catch | yes | spec-lang laws |
| `land`: whether a change may go in: every check passes, and what is weaker than where the change left its branch is said in words, with the smallest input that passes now and did not, and needs a line `Weakens:` in a commit; no policy, no signature, no attestation | yes | spec-lang land |
| `init`: a project with what an agent needs, and with `--ci github` its checks on each pull request; `mcp`: `explain`, `view`, `edit`, `test`, `edges`, `fill`, `ask`, `laws`, `diff`, `land`, `story` and `build` as tools of a Model Context Protocol server, with resources and prompts | yes | spec-lang init, spec-lang mcp |
| `prove`: the claims of types, operations, indexes, `@pre` and `@post` in the bodies of functions and rules, each looked at alone; laws over values, and laws that ask something of every state or every step, by induction | yes | spec-lang prove |
| `prove`: a law whose starts, calls and parameters are few, by every trace up to a length: `bounded(n steps, k values)` | yes | spec-lang prove |
| `retrace`: the calls that an app wrote down, made again: where it replied something else than the program does, and which law they break, each with a test to paste; an app of `cli` with a store, no server, and nothing that waits, reads the clock or draws writes such a log where `<BIN>_LOG` says | yes | spec-lang retrace |

A check prints `example`, `sampled(n)` or `assumed`. `proven` is printed by `prove` alone, of a claim whose certificate the kernel accepted; `prove` alone prints `bounded(n steps, k values)` too, of a law with every trace of up to n calls run. Of a law over a trace as a whole, or from a `@given`, it says `bounded` at most; of one over two traces, with a crash, or in a program where a deadline, a task or an event makes something happen that nobody calls, `unknown`, with the reason. A mistyped expression is refused before anything runs, and so are two units or two currencies that do not agree. What each printer lacks is in its own README under [`src/crates/`](../../src/README.md#architecture).

## Reading paths

| You are | Read |
|---|---|
| Deciding if this is worth it | `00`, `16`, `18`, `19`, `21` |
| A model about to write it | `01`, [24](24-examples.md), `28`, `26` |
| Here for the dev cycle | `06`, `22`, `32` |
| Building the interpreter | `01`, `25`, `30`, `28`, `06` |
| Building a backend | `11`, `10`, `37`, `29`, `32` |
| Using it in an Ultimate app | `12`, `26`, `31`, `22` |
| Here for security | `27`, `05`, `08` |
| Here for games | `13`, `33`, `31` |
| Here for the OS and database | `14`, `03`, `23`, `04` |
| Working on the language | `17`, `18`, `02`, [decisions](../decisions/README.md) |

## Limits

- The gate asks that each row names a program that is green or a code that is given, not that the row's words say all of it. A form with a limit of its own has it in the page of that form, or in the README of the printer.
- A row is about the forms of the language and the commands. How well a design holds for a program of your kind is in [where it fits](00-thesis.md#where-it-fits), a prediction.
