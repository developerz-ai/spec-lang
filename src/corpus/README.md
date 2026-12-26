# The corpus

> **Status `As of 2026-12-22`.** The judge, `src/bin/corpus`, runs every program here, the suites in `libs/` and the proofs of concept. What a target refuses with a code, the `refused` of the program names; every other check must end on the LIR evaluator, Rust, TypeScript, Ruby and C++ as it does in the engine, and a passing one must compute the same values.

What "any program" means for the compiler of [decision 009](../../docs/decisions/009-one-compiler-any-language.md): the programs whose every check the LIR evaluator and each printer's output must report as the engine does. The engine says what a program means; the corpus says which programs.

## The judge

```bash
src/bin/corpus                               # every program here, the suites in libs/, todo-app and platformer
src/bin/corpus f05-int-mod --target ruby     # some programs, one printer; --help has the rest
```

| Side | Command |
|---|---|
| engine | `spec-lang test <p> --json` (`--deny warnings` for the programs here) |
| `lir` | `spec-lang lir <p> --eval --json` |
| `rust` `ts` `ruby` `cpp` | `spec-lang build <p> --target T --tests --out <dir>`, then `<dir>/bin/test` |

The engine says what a check answers; a side agrees or the run exits 1. What a side reports, how a check is named and when an answer is kept is the judge's contract: [`scripts/corpus/README.md`](../../scripts/corpus/README.md). A new target is one entry there.

## Feature programs

One per feature of the card the engine runs. Each file starts with a comment that says what it pins; this table is the index. A check that must not be green is named, with its code, in the program's `expected.tsv`. What the prover knows of each program and of each law is a row in `src/crates/prove/tests/*.tsv`.

**A new program** is a folder here with its `.slg`. Two commands write the rows, and a landing without them is red:

```bash
src/bin/corpus --index my-program            # its row in this index, from its first sentence and its checks
cd src && ONLY=my-program BLESS=1 cargo test -p spec-lang-prove --test corpus -- table   # its rows in the prover's tables
```

| Program | Checks | Pins |
|---|---|---|
| `f01-records` | 21 | construction, defaults (also computed), nested records, `.with` as a copy, field-by-field equality |
| `f02-sums` | 32 | sums with and without data, `match` with literal, binding, wildcard and nested patterns, first arm wins, `.is` |
| `f03-ranges-claims` | 28 | range types, `T where claim` on Int, Text and records, generated values inside every claim, a guard refusing before a narrow place is written |
| `f04-int-edges` | 45 | exact `+ - * ^` past 2^53, 2^63 and 2^64 up to 2^127 - 1, sign and precedence, hex and `_` literals |
| `f05-int-mod` | 54 | floored `mod` for every sign pair and past a word, `mod 0` fails `DivByZero`, `abs min max clamp` |
| `f06-bits` | 59 | `band bor bxor shl shr` past 32 and 64 bits, shift counts beyond the word, their precedence |
| `f07-text-size` | 57 | `size` in code points, `bytes` in UTF-8, `take` and `drop` by code point, no normalisation, `<` by code point |
| `f08-text-trim` | 21 | `trim` removes exactly the 25 `White_Space` code points; the code points where host languages differ |
| `f09-text-interpolation` | 35 | `"{expr}"`, Text raw and data as source (defaults printed, sets and maps ascending), the six escapes, a NUL beside a hole, a text of one hole |
| `f10-text-ops` | 72 | `split join lower starts_with contains replace`, empty pieces, final sigma, a `lower` that grows |
| `f11-list-access` | 55 | `size first last get [i] contains find position take drop reversed +`, `push insert remove`, `Missing` |
| `f12-list-transform` | 50 | `filter map flat_map fold sum min max all any`, order kept, ties to the earliest, empty lists |
| `f13-list-order` | 37 | stable `sort`, `desc: true` against `.reversed()`, `distinct`, `zip` and `Uneven`, `group_by` |
| `f14-set` | 31 | one of each, ascending iteration, `+ -`, `insert` and `remove` quiet, the function names on a Set |
| `f15-map` | 32 | ascending keys, in a map of 700 too that is written from its last key to its first, `filter` and `sort` over the values, `Missing` and `else`, `m[k] = v`, `m[k].f = v`, record and tuple keys, maps in maps |
| `f16-option-else` | 30 | `Some` and `none`, `x else v` on a failure and on an Option, `else fail E`, the right side run only when needed |
| `f17-equality-order` | 16 | structural `==`; the one order of Bool, Int, Text, records, sums, lists, tuples, options, sets |
| `f18-lambdas` | 23 | `it`, also in the holes of a text, named and two-argument lambdas, block bodies, captured locals, parameters and state, nesting |
| `functions-that-write` | 9 (2 fail) | a function value that writes a state writes once for each call: beside a call that fails, given to a method, in a list, calling a rule, making an id, before a claim that breaks |
| `writes-no-draw-comes-to` | 4 | a law that every trace keeps and one call breaks: a function that writes behind a condition that no draw meets, called in a loop, and before a failure that is handled |
| `f19-loops-var-return` | 52 | `let var for while`, the looped collection read once, `return` from nested loops, `return;` in a rule, recursion, a `Bool` of a loop in a closure |
| `f20-conditions-logic` | 59 | `if then else` as a value, `and or not implies` precedence and short circuit, chained comparisons, `in` |
| `f21-tuples` | 30 | tuples as values, keys and sort keys, `match` on a tuple, nested tuples, `()` |
| `f22-range-values` | 54 | `a..=b`, `a..<b`, empty when reversed, `size list map filter all any sum fold`, bounds past a word |
| `contracts` | 26 (8 fail) | `@pre` before the guards and behind a kept reply, `@post` with `result` and `old(..)`, both of a place that is lent; a broken one stops, a drawn call that owes one is not made |
| `errors-with-data` | 12 (4 fail) | a guard's error with data, asked for with its data and by its name alone, in the scope of the clauses before it; data that fails, data that breaks what the error's type claims, and which of these comes first; a field that nobody gives has its default |
| `f23-rule-guards` | 10 | guards in written order across and inside notes, a failing condition gives its guard's error, replies |
| `f24-rule-atomic` | 11 | a failure mid-body undoes every write and drops the buffered `out.line` lines; earlier calls stay |
| `f25-rules-in-rules` | 12 | an inner refusal fails and undoes the outer rule, three levels deep; `inner() else fail E`; a handled guard refusal; a handled failure after writes leaves nothing |
| `f26-state-ownership` | 9 | three modules: state written only by its own rules, read across modules, one atomic move over two modules |
| `f27-given-chains` | 9 | `@given(state -> value)`, `@given(test)` four deep, siblings apart, a parent then places on top |
| `f28-scenarios` | 5 | `call;`, `call -> value;`, `call -> fail E;` for guards, `fail`, `Missing`, `Uneven`, `DivByZero` |
| `f29-properties` | 14 | generation from every type form, early return, a fresh world per run, `@given` and `@cases` on a test |
| `f30-laws-traces` | 15 | `t.states`, `t.steps` with `before after event reply`, `s.event.n`, `s.event.is(rule(..))`, event sets, a law parameter |
| `types-tenants` | 5 | `@tenant` changes nothing that runs: a filter and an `@access` by the caller, by the caller's own row and by a set, through a loop, a `fn`, a rule and a lent place; two histories that look alike to one organisation give it the same replies |
| `laws-over-two-traces` | 8 (4 fail) | a law that compares two runs: what each organisation is told hangs on its own calls alone; a count of the others' is found out; one start for both, the empty pair asked too, and the second run does part from the first; a call that ends in an error is one of the law |
| `ledger` | 4 | the program of the playground and of the [front page](../../site/README.md): two guards, a rule that reads before it writes, and the law that no money is made |
| `laws-over-two-traces-that-draw` | 4 (1 fails) | the numbers a call draws and the ids it makes are the same in both runs, whatever was called before it, and no two ids are one |
| `laws-over-two-traces-in-a-world` | 7 (3 fail) | two runs where more happens than calls: a delivery, one that comes again, a timer, a deadline, a run that waits for its next try and a crash are left out or added like a call, and what is not there to happen in the second run does not |
| `laws-over-two-timers` | 2 | two runs of a program whose laws trace a timer alone, so there is no call to change |
| `laws-over-values` | 16 (5 fail, 2 blocked) | a law without a `Trace`: its values are drawn as those of a property are; false in one run of many, without an answer, at a hole, at a `foreign` body, and without a parameter |
| `laws-with-a-premise-that-fails` | 14 (5 fail, 1 blocked) | in a law what stands left of `implies` and fails is false, with the names it binds; not in a test, not on the right side, not a hole |
| `laws-on-prefixes` | 11 (6 fail) | a law is asked of every prefix of a trace, the empty one included: a size that only the whole trace has, a first or last step without a guard, something that is undone again |
| `rules-that-call-each-other` | 5 (1 fails) | which of the rules that call one another are steps: each, where nobody else calls one; none, where another rule comes to them |
| `laws-where-they-start` | 14 (4 fail) | which laws keep a trace from starting in a drawn world: not one that leaves out a rule that writes what it reads, not one of another module's rules, not one that stops; a law that is not over each state is refuted by a drawn start it is false of; a rule that only rules call leads to no start, and is no writer that a law has to trace |
| `laws-of-a-state` | 3 | `Trace[lines]` of a state: a rule that writes it, one that does so through a private rule, one that emits what a listener writes, and the listener |
| `laws-beside-claims` | 6 | laws without a trace before and between laws over traces: each law has the calls, the timers and the time of its own traces |
| `laws-of-a-hundred-beats` | 2 | how much falls due in one advance of a trace: a hundred, and the clock stays at the last |
| `laws-of-a-long-trace` | 3 | how long a trace gets: with 2,000 steps it gets no further call, alone and as the first of two |
| `laws-of-a-run-that-stops` | 2 (2 fail) | two timers due at once, one of which breaks a contract: a law is asked of what the run was until then, with the same parameters on every side |
| `list-of-bools` | 6 | a `Bool` read out of a list stays what it was, whatever is written to the list behind it: in a `let`, a tuple, a closure, before an `else` |
| `map-entries` | 12 | `m.entries`: records of the core in key order, sorted, looped over, after `group_by` |
| `laws-given-a-world` | 19 (8 fail) | a `@given` on a law: every trace starts there and none elsewhere, with a seed of its own, with the clock it sets and the runs it left waiting; false there without a step; not asked where a run waits that it does not trace; it keeps no trace of another law from starting where it is false; the laws beside it are asked about that world with what it mentions |
| `laws-that-stop` | 11 (6 fail, 1 blocked) | a law without an answer on a drawn world, or with a parameter no value is drawn of, is red by itself and hides no world from the laws beside it |
| `runs-of-a-check` | 13 (8 fail, 5 blocked) | what a property or a law says when some of its runs fail and others meet a hole or a `foreign` body; a trace that a call stops half way |
| `f31-foreign` | 20 (8 blocked) | a check that reaches a `foreign` body is blocked, one that does not runs; guards first; blocked parents and laws |
| `f32-effects-out` | 7 | `out.line`: one `\n` per call, call order, raw text, nothing from a refused call |
| `f33-modules-consts` | 24 | path is the module, `use` of a module and of a declaration, a sum's variants, constants of every shape |
| `f34-host-names` | 5 | modules, functions, types, fields, variants, states and a rule named like host-language and C-library names |
| `f35-recursive-types` | 27 | types that hold themselves in a field, a list, an Option, a map or through one another: folded, compared, sorted, printed, drawn |
| `f36-test-rows` | 45 (14 fail) | a `@cases` row on a test is one run: its world, its arguments, its steps, then the value the body returns or the refusal that ended it |
| `f37-place-claims` | 27 (17 fail) | a write to a part keeps the claims of every type around it; a `var` with a written type keeps it at every write |
| `test-rows-in-a-world` | 10 (2 fail) | a row on a test evaluates its arguments in the `@given` world, a parent's included; what it expects reads the world the run ended in |
| `state-claims` | 21 (14 fail) | a write or a constructor that breaks a range, a claim on a record around the written place, or a map's key is refused, for a state and for a `var` |
| `state-write-order` | 7 (3 fail) | a write takes its value, then its keys, when either changes state; a removal keeps the claims on what is left |
| `app-store` | 5 | what an app stores: the states of the modules whose rules it reaches, their keys and order, what is escaped, wrapped or paired in the file, and what refuses a file without writing over it. `runs.txt` plays the app of every target against the same bytes |
| `app-beats` | 1 | a task that sleeps and starts itself again for as long as the app lives: `runs.txt` lets half a day pass in which nobody looked, and what is made up for is more than would follow one call of a test |
| `app-remind` | 5 | an app in which something waits: reminders that ring by a timer and are said by the listener of an event. `runs.txt` has the bytes of its file, catching up and a clock that goes back; `kills.txt` kills it at drawn moments and asks the engine for the same world. |
| `app-calls` | 4 | what the runs of an app ask of somebody outside who takes their time ([`slow`](../libs/slow/README.md)): ten at once, one after the other, whoever is first, nobody in time, a call that is lost and asked again, a branch that refuses beside one that is out. `runs.txt` has the file while calls are out, the journal of a run in every form, who goes on when a maker was killed and with which key; `kills.txt` as below |
| `app-serves` | 2 | an app that listens, and whose tasks ask somebody outside: its server answers requests, makes those calls and does what falls due, beside commands on the same store. `kills.txt` draws from both, kills the server while it answers, and asks it to end while calls are out |
| `app-grows` | 1 | the next version of an app on the file that another one left: `runs.txt` has a timer more, one less, one with another name, one with another span, the first one, and what is refused |
| `app-offers` | 3 | what an app keeps of a deadline and of `@idempotent`: since when an offer is open, and what was answered to which key. An offer lapses at its time though nothing ran then; one that is there from the beginning is open since the app began. `runs.txt` and `kills.txt` as above |
| `app-defaults` | 1 | the queue of an app has a delivery that cannot begin, for a default of its listener fails: whoever caused it hears nothing of that, and what waits behind it runs. A caller whose own default fails is told. `runs.txt` as above |
| `app-starts` | 1 | each way in which something of an app begins that nobody at the shell asked for: a rule and a task that listen, a task that hears what a task has told, a task that a task starts, a task that a timer starts; what was heard twice is done once. `runs.txt` as above, also from a store that was left in the middle of it |
| `app-parcels` | 2 | a run of a task that sleeps between two attempts lives in the app's file: a parcel is brought again until somebody is at home, and goes back after the fourth try. A run that another version of the task began is refused by name. `runs.txt` and `kills.txt` as above |
| `writes-name-entries` | 8 (4 fail) | `@uses(cells[no].write)`: which writes the text tells to be to the named entry, and which the run has to ask about, at the write, at a call, for an item of a set, after the state the key is read from has moved |
| `writes-that-read-their-place` | 13 | a place in a collection gets a value that reads the same place, or asks how much stands there; on a local, on what is lent and on a state, against the value worked out first |
| `matched-parts` | 5 | an arm changes the place that the `match` was asked of, an item, a field, an entry, on a local, on what is lent and on a state: the name of the pattern holds what stood there. A number worked out in the `match` itself is an `Int` when it is shown or refused. A text or a number in a tuple is compared with one that it cannot be. What is folded from a part in its arm is of the whole type, and a `none` or an empty list says nothing of one |
| `app-visits` | 2 | what a shell and a store have as one word: days, addresses, lengths of time, numbers, a yes, a variant, each as in a literal without its frame. `runs.txt` has what is one and what is none, 40 addresses and 46 texts that are no address among them, and what the log has of them |
| `app-accounts` | 1 | the log that an app writes of its calls while `<BIN>_LOG` says where. `runs.txt` has its lines: arguments and replies as the file has them, what is left out for its label or its size, the store it begins with, and a default that reads the argument before it |
| `app-labels` | 3 | a value with a label is in no line of the log and in no error of an app, whichever way it came there: a generic made concrete, a type argument, `@memo`, a member, a kind, a lent place, a caller's view of guarded rows, the bytes of a layout, a pattern, a condition, the data of an error. What nobody labelled is shown, also of the same types. `runs.txt` calls each way once |
| `app-bills` | 2 | the rest of what is one word there: ids, tokens, decimals, amounts of money, words of a machine, texts of a size; an amount has the digits of its currency, and a number beyond 2^53 is not written. `runs.txt` has what is one and what is none |
| `app-without-store` | 1 | an app that names no `@store`: each run begins at the first value of every state, and `<BIN>_STORE` makes no store. `runs.txt` plays it in every target |
| `app-hooks` | 3 | an app that calls another service over HTTP: what it sends, what a refusal or a slow answer comes to |
| `app-hush` | 1 | an app whose values have a label wherever one can stand, for src/bin/strangers, which gives each of them one word and looks for it in all that the app writes by itself: what a shell reads, the lines of the server, its files but the store |
| `app-refusals` | 1 | whoever is refused reads the name of the error, and behind it the sentence that the program has for it, made of the data |
| `app-seats` | 6 | a server: a request for each way in which a rule answers or refuses, and what its document says of them |
| `app-pays` | 6 | One app, once for each language |
| `names-that-collide` | 10 | names a target language reserves, beside names that are what those become; states called as what a printer holds for a moment; words that a target reads in one place only: `async` as a member, `it` in a block, `BEGIN`, a macro of C, `_1`, a module `mutex`; letters beyond ASCII; tasks called as what a printer puts beside another one, `step_given` |
| `world-no-call` | 10 (3 fail) | a call has all its arguments, a default among them: where one of them fails there is no call and no step of a trace, whoever would have made it, and the failure is that caller's; an answer from a kept reply has its defaults |
| `world-defaults` | 7 | a default is worked out of the arguments of its own call: each way of calling once, from a caller whose locals have the names of what it calls and other values in them; one that hands a function to a `fn`, to which another caller hands one that writes |
| `world-no-end` | 4 (3 fail) | tasks and listeners that start each other, tasks that do so with a new key each time, and runs that begin again under `tasks.drain()`, stop after 100,000 turns; 3,000 starts in a row end |
| `limits-no-end` | 7 (4 fail) | a loop and a recursion without end stop, also one that calls itself last; a long loop and values of recursive types finish |
| `types-ids` | 10 | ids of a type, of a name and of a parameter: as keys, drawn, printed |
| `draws-of-a-seed` | 14 | what a seed draws, value by value: every way there is to draw one. `digests.tsv` and `lines.txt` are worked out by `vectors.py`, which shares no code with the engine, the evaluator or a printer, from the rules in [`crates/lir/README.md`](../crates/lir/README.md) |
| `draws-in-named-collections` | 3 | what a list, a map or an option holds is in reach of a draw also where that collection has a name of its own: as a state, a field, a constant, and under a name for a name |
| `draws-of-time` | 4 | what a seed draws of a `Time` and of ranges of one; its digests are worked out by `times.py` beside it |
| `num-sizes` | 13 | the ends of a range type from constants: declared later, of another module, below zero, computed; the same constant in a type and in a body |
| `draws-of-numbers` | 7 | what a seed draws of `Decimal`, `Decimal[s]`, `Money`, `Float`, ranges of the last two and machine words; its digests are worked out by `amounts.py` beside it |
| `types-url` | 255 | a `Url`: its scheme, host, port, path, query and fragment, for the addresses of the URL standard's own test data that can be one; the host behind an `@`; as a text and as source, equality, a key; a guard and a claim over its parts; a hook that goes over `https` alone |
| `types-date` | 109 | a `Date`: days after a day and between two, its year, month, day and weekday, by Python's calendar, above all around a February that is long, is not, or would be without the rule of 100; `<`, `sort`, a key; as a text and as source; a loan that is late |
| `types-token` | 4 | a `Token`: made of a text in a test and a constant, kept in a state and in a record, given to a rule and compared, its text and its source, a key of a map; an invitation that takes the right one once and says the same of a wrong one as of none |
| `types-patterns-of-text` | 195 | `re".."` is a set of texts that `matches` asks the whole of: 175 rows of what Python says of random patterns, code points, no line feed for `.`, patterns as values, types that claim one, a law |
| `draws-of-patterns` | 5 | what a seed draws of a text with a pattern; its digests are worked out by `patterns.py` beside it, which makes its tables another way |
| `draws-of-urls` | 3 | what a seed draws of a `Url`; its digests are worked out by `urls.py` beside it |
| `draws-of-constants` | 6 | a draw takes a constant again and what it holds, also where no check draws a value of the constant's type |
| `draws-of-dates` | 3 | what a seed draws of a `Date`; its digests are worked out by `dates.py` beside it |
| `draws-of-tokens` | 3 | what a seed draws of a `Token`; its digests are worked out by `tokens.py` beside it |
| `draws-of-bytes` | 4 | what a seed draws of `Bytes`, of any size, of one and of one between two; its digests are worked out by `bytes.py` beside it |
| `draws-from-a-given` | 4 | what a seed draws of a law with a `@given`: nothing for the start, every trace is in that world, and what the law mentions leaves the start rules out; its digests are worked out by `given.py` beside it |
| `draws-of-ids` | 5 | what a seed draws of an `Id`: one that is there, of its own kind alone, and one that `Id.fresh()` made; its digests are worked out by `ids.py` beside it |
| `traces-in-vain` | 5 (2 fail) | a law whose rule was only refused gets more traces on every side: one passes in the second round with the digest of the first, two false ones are refuted only there, one of them behind the traces with planned faults, one stays in vain and says so (`E-VACUOUS`), and a timer that is always refused asks for no more |
| `draws-of-close-traces` | 3 | what a close trace is about, of every four the last two: some of the rules, a few of the things by which two states are kept and of which a third is a set, never one under a label, and the moments that a state keeps and at which a timer is due; its digests are worked out by `close.py` beside it |
| `draws-of-labels` | 7 | what a seed draws where values have labels: one under `@pii` or `@secret` comes again, or has another drawn near it, only for a place that is under its label too; its digests are worked out by `labels.py` beside it |
| `num-money` | 51 | `Money` and `Decimal`: digits and text by currency, products and quotients that keep every digit until they are rounded, the six roundings, `split`, percents, a price as a range, a pattern, a key and state, and a law that no cent is lost |
| `num-float` | 47 | `Float`: its text, arithmetic to the last bit, NaN and the infinities in one order, `round`, `sqrt`, the tree a sum is added up in, a range and a law, a literal and an array inside a constructor |
| `num-bytes` | 43 | bytes: literals, joining, order, an index, UTF-8, a word as bytes in both orders and back, a frame written and read, bytes as a key, a claim and state |
| `num-rounding` | 177 | `a.div(b, mode)` of whole numbers: six roundings, every pair of signs, ties, zero, past 64 bits, beside `mod` |
| `num-exact-keys` | 3 | a `Decimal` without digits as a key: `1.50` and `1.5` are one, in the order of numbers |
| `num-words` | 45 | machine words: what wraps and what does not, bits, shifts, an Int made of one and back, a word as an index, a key, a claim and state, a checksum |
| `num-units` | 38 | quantities: literals in any unit, products, quotients and roots of units, a `Time` beside one, a rate between currencies, byte sizes, `±`, a quantity as a range, a field and state |
| `num-time` | 46 | `Time`: literals in every unit and their text, sums, multiples, order, the members, `div` beside a state that is called `floor`, ranges, a pattern, a key, a state, a law |
| `machine-members` | 6 | `machine` bodies and `mut` parameters: a local, a field, an item is changed where it stands, lent on from rule to rule, as it was when the call fails; members that change their value |
| `machine-lent` | 11 (2 fail) | when a call that changes places does what: arguments as they are written, a key worked out once, the writes behind the call, a reply from the middle of a loop, `ref`; a claim of the place and an entry that `@uses` does not name stop the run |
| `machine-arrays` | 8 | `Array[T, n]` and value parameters: zeros at the start, items as places, read as a list, sizes computed in the type of a field, a bitmap whose rules and functions stand in the braces of its type |
| `machine-own` | 12 | owned values: handed on, given back, read to their end, given back by a refused call; `s.live(T)` in laws whose traces call with what somebody owns, two runs side by side and two given worlds among them |
| `notes-budgets` | 3 | `@alloc(none)` on a `fn` and a rule that look at collections, write places and read the clock, and keep nothing of unknown size; `@within` of both, of one call and of many together, stated |
| `notes-memo` | 18 | `@memo(size: n)`: recurrences that would never end without it, a size of one, a failure that is worked out again, records, texts, a type parameter and a default as arguments, a body that hands a function on |
| `machine-pages` | 5 | the page allocator of a kernel, on `kernel.Bitmap`: a page has one owner from `alloc` to `release`, and no two owners ever hold one |
| `machine-ring` | 7 | `Atomic[T]` in a state, in a record and lent: `load` `store` `replace_if` `fetch_add` in their orders, past the largest number, a queue between a writer and a reader, `s.head` in laws |
| `machine-widths` | 3 | `fetch_add` on `i8` to `u64`, past the largest number of each; an argument that fails beside a place that is not there |
| `machine-uart` | 9 (1 fails) | a device: registers at their places, each access once and in order, a test that plays the device, a trace in which it changes what can be read, and a law that breaks for it |
| `machine-layouts` | 13 | `layout` in memory: words in both byte orders, bits that share bytes, `Bytes[n]`, arrays, one layout inside another, `@size` and `@at`; the bytes of each written out, `decode` takes back what `encode` gives, and fails on another length and on a part that is no value of its type |
| `layouts-that-do-not-fit` | 17 (15 fail) | a record of a layout whose parts say how large others are comes to what it says, or is `E-CLAIM`: made by place, by name, changed with `.with`, and by a write to a part of a `var` with or without a type, of one in a list, in a map or lent to a rule |
| `machine-measured` | 14 | a `layout` whose parts say how large others are: `Array[T, n]` and `Bytes[n]` of a field before them, `Rest`; a page drawn as large as it says, cells one behind the other, numbers of bits beside a part of any size, a page that grows until it is full; as many as anybody says of a part that takes no bytes |
| `types-in-circles` | 3 | types that reach themselves through a default: built, compared, drawn |
| `defaults-that-end` | 9 (3 fail) | a default or a constant that is refused or passes 128 bits, and what `else` can handle of it |
| `names-of-a-runtime` | 1 | names C++ or a printed runtime owns, beside the names they become |
| `names-of-rust` | 4 | names that Rust, its prelude and a printed runtime own, for a module, types, variants, constants, functions, what a traced rule takes and what stands for a handler in tests |
| `literals-and-blocks` | 9 | what a printed language reads otherwise when it stands alone: numbers worked out of literals, shown, chosen and past 32 bits; a `match`, an `if` or a block before an operator; a cast that is lent; a fallback for what cannot be refused; a fold that begins with a function; a part of a type that holds itself, given out of a `match` |
| `lists-looked-at` | 9 (1 fails) | a loop goes over a state's list as it was when the loop began, also where its body adds to it or is undone; what a filter picked stays what it was when its list changes; numbers of a declared range at both ends of 64 bits, and one past the end; what is picked from a list of no name, and from a state that changes before anybody looks |
| `lists-longer` | 7 | lists of up to 400 items, around the sizes 128 and 256 at which the engine cuts what copies share: whoever writes to a copy, at an end or in the middle, changes that one and no other, a rule that is undone and each world of a trace included; `take drop + sort zip distinct join` find the items in their order |
| `holes-in-lambdas` | 3 (1 blocked) | a lambda whose whole body is a hole or a failure: it has no type of its own to give. `holes.reaches` is `F-BLOCKED` |
| `patterns-name-twice` | 3 | a name twice in one pattern, of a tuple, of a variant and across both: the second place must hold what the first does |
| `names-bound-again` | 12 (7 fail) | a name that patterns bind in two places of one body, the second where the first is out of scope: behind a `let`, in the other way of an `if`, in a function, in a `@pre` and a `@post`, behind a premise and an event; each is what its own pattern matched |
| `patterns-error-data` | 1 | what an error carries is matched as any value is: an Option, a List, a tuple, a literal beside a name |
| `patterns-call-args` | 3 | what a traced call was given is matched as any value is: an Option, a tuple, a range, a literal beside a name |
| `order-of-ends` | 4 (2 fail) | which of two ends is reached, left to right: a refusal, an overflow, a recursion without end |
| `state-undeclared-writes` | 3 | a rule that writes without saying so is undone like any other when it ends without a value |
| `overflow-everywhere` | 26 (24 fail) | an `Int` that passes 128 bits stops where it is computed, in every position a value can stand, before what follows it can refuse |
| `claims-that-loop` | 4 | an initial value, a constant and the claim of a type run a loop or a recursion: before any world is there, and again at every write |
| `functions-that-are-kept` | 14 | a function in a list, a tuple or an option, also beside a value that is asked whether it is of its type, given back by a call it was handed to, made of another by a fold, one for each item, one in an answer of a handler: it has what its locals were when it was made, also when they are gone; one that nobody calls, one that writes a state each time it is called, and one with a local inside that is called as itself |
| `counts-past-a-word` | 9 (2 fail) | a count or an index wider than a machine's sizes: `take` and `drop` give what there is, `get`, `[i]`, `insert` and `remove` find nothing there, a shift leaves 0, below zero stops |
| `narrowed-comparisons` | 22 | comparisons that a guard, a `match` or an `if` has already decided, and a state that a call changed since; a choice that a literal has made; two names in two blocks, each made of the other; what a literal, a choice or a known name gives on in a tuple, an option and a `let` |
| `narrowed-parts` | 18 | what TypeScript knows of the parts of a value, by the way it is written or by what was asked before, and a pattern may ask for something else: of every kind, in a tuple, a tuple in a tuple and an option, held by a `let`, chosen, given on |
| `evaluation-order` | 60 (40 fail) | in every position, which of two ends comes first: one that stops the check, or a refusal that `else` handles |
| `contracts-asked-each-time` | 5 (3 fail) | `@pre` and `@post` of a `fn` that is called often: asked at the hundredth call as at the first, in a property, in a trace and in a fold |
| `arguments-as-written` | 4 | arguments run in the order they are written, not in that of the parameters: of a call, an event, the start of a task, a constructor |
| `else-and-none` | 9 | `x else v` where `none` is a value: an item that is `none` stays it, any other `none` takes the `v`; a `match` on `none` and on `[]`, which say no type |
| `values-nobody-takes` | 11 (10 fail) | what a member or an operator of the core library takes no value of stops the run, and no `else` handles it |
| `names-of-the-core` | 6 | what the program calls so goes before a name of the core library: `type Text(..)`, `type Array[T](..)`, `fn max`, `type Option = Some(..)`, an event `every`, a parameter `race` that is called; and `xs.size`, `1.max(2)` and `tick(1Hz)` are still those of core. A kind whose template says `it`, for a use with a field of that name |
| `conditions-decided` | 14 | a condition whose answer is known where it stands: written out as `true` or `false`, come to one by its parts, or asked a second time, also by the name that a `let` gives it and in the next turn of a loop; a negative number and a word are as known as a number, one of several literals may be asked for another, a part of a part is known in a fallback too, and a pattern that takes everything is no question |
| `lines-that-decide-nothing` | 7 | what an author may write and a linter of a target takes for a slip: a place set to itself, a condition on constants, an `else if` that asks the same again, a comparison that never holds, a number near π and one with many digits; the printed code passes its own gate |
| `constants-nobody-reads` | 4 (1 fails) | a constant that has no value: only a check that reads it fails, and no draw takes it |
| `types-generics` | 7 | types and functions with type parameters, each used at several types: a tree, a pair, claims, defaults and an alias on a parameter, functions as arguments, writes inside a generic record |
| `types-generics-claimed` | 16 (12 fail) | `Page[Score]` with `type Score = 0..=100`: the claim is asked at a write, of a state and of a local, inside it, under a key, of a value inside another, of one that is added to a list, under an alias, of an argument and where the value is built; a law draws a box, a chain and a pair from the claims of their arguments |
| `types-generics-rows` | 27 | `@cases` of a generic `fn`: each row at the types of its own arguments, an empty list, a refusal, a default, two parameters, a type that holds itself |
| `types-generics-names` | 5 | what an instance is called meets a declared name (`Pair[Int, Text]` beside a `PairIntText`, `twice[Int]` beside a `twice_int`), arguments of every kind; `show` writes the name in the source |
| `types-generics-lent` | 1 | a function whose result is another module's generic type over one of its own module |
| `types-generics-titles` | 3 (2 fail) | `Box[Title]` with `type Title = Text`: a law draws the same value again where the same type is written, by its name, also as an argument |
| `types-patterns-in-lambdas` | 16 | a tuple, a record and `_` as a parameter of a lambda, at any depth, beside names, before an expression and a block; the same as a `match` in it |
| `types-pattern-sides` | 24 | an arm with `\|`, at the top and inside a variant, a record and a tuple, each side with the same names; `.is(a \| b)`; an end of a range that is a constant |
| `types-called-results` | 19 | a call of what an expression gives: a call once and twice, a lambda in parentheses, an `if`, an item of a list; the function before its arguments |
| `types-errors-by-path` | 1 | an error that another module declares, named behind it: after `fail`, in a guard, in `@fails`, in a pattern, in what a test expects |
| `types-fails` | 4 | `@fails` of a `pub` declaration: its own errors, those of what it calls, not `Missing`, not what `else` handles |
| `types-is-bindings` | 13 | names that `.is(..)` binds: in scope of the rest of an `and`, of what an `implies`, an `if` or a `while` decides, of later guards and the body; they keep their value when the place they came from is written; the left side runs once |
| `types-match-arms` | 3 | the arms of a statement `match` give values of several types, or none |
| `types-without-fields` | 2 | a record that has nothing in it: made, compared, matched, a key, a default, a constant, in a sum and in a list; an error without data that is declared |
| `types-members` | 9 | `fn` `rule` `law` `test` in the braces of a type: called on a value, by the name of the type, beside each other; named and absent arguments; a member rule in a trace |
| `types-match-return` | 6 | a `return` in an arm of a statement `match`, and in an `if` or a `while` whose condition binds, leaves the function, the rule or the loop |
| `types-labels` | 11 (4 fail) | `@pii` and `@secret` on fields, parameters, states and types change no value: kept, compared, sorted, put into a text, drawn; checks that fail on one fail everywhere |
| `types-patterns` | 6 | patterns that are a range or a record, alone and inside others; a `match` over a range that is written needs no `_` |
| `types-single-world` | 8 (2 fail) | a world seen from a module with one state stands for that state, by index, by member and by method, and in a law over single states; beside another module that has several |
| `types-sized` | 16 (5 fail) | `Text[1..=8]`, `Text[3]`, `Text[0..<3]`: a size in code points, of an accent of its own, an emoji and a family of three; the empty text; asked of an argument, a field, a result, a key and a write; draws reach both ends |
| `types-sized-bytes` | 10 (3 fail) | `Bytes[4]`, `Bytes[1..=8]`, `Bytes[0..<3]`: a size in bytes, with ends that are constants; asked of an argument, a field, a result, a key and a write |
| `types-try-call` | 9 (1 fails) | `try_call`: the writes of the call that failed are undone and the caller's stay; an error by its name and with its data in `Err(..)`, of a call and of a step's reply |
| `types-values` | 5 | `T.values`: every value of a sum without data, in the order it is declared |
| `unused-values` | 9 (2 fail) | a `let`, a parameter, a loop variable or a `match` subject nobody reads is still evaluated |
| `values-lent` | 38 | what a function gives another, what a loop or a library function is asked about, and a constant stay what they are, whatever is done to a copy: items of items, a part given while the world changes, texts in order beside an item, another name for the whole of a parameter, a part of what the next argument takes |
| `values-that-grow` | 7 | a list, a set or a map that a `var` holds and a loop changes, for that `var` alone: handed out at each turn, put into another list and begun anew, started from a parameter, a constant or a state, gone through while it grows, written at an index and in a part, emptied from the front, in order whatever order its keys came in; what was done before a failure stays |
| `defaults-that-map` | 3 | a constant and a default that take a function of their own: read by another constant, last among the parameters, before others, in a field |
| `defaults-before-checks` | 6 (5 fail) | a default is worked out before any argument is checked: a call and an arithmetic in it keep the checks that the declared range of a parameter would make needless, in a `fn`, a rule and a default that reads another one |
| `defaults-in-circles` | 7 | a default that leans on what leans on it: through another function, through its own with itself left out, through a value of its field's type |
| `defaults-that-read` | 4 | a default that reads a state, as one may that is a function or names another parameter: what the state is at each call, also where something waits and a trace fills the defaults of a rule |
| `defaults-from-elsewhere` | 2 | a default that no header can hold is written where a call leaves it out, in a module that uses nothing of what it names |
| `world-given-away` | 13 | what a rule is given out of the world is what stood there when it was called, whatever it writes; the same of a function, a loop, a tuple, a map and a text that read the world before a rule beside them writes it; a loop over an item of a value that has no place |
| `verbs-edges` | 7 | every body, both sides of every guard and of its edges, every branch and arm is gone by an example, so `test --coverage` lists nothing |
| `verbs-premises` | 9 | what a check waits for and seldom gets, but does get, so `E-VACUOUS` is not said: the left of an `implies`, an `assert` behind an `if`, a test that was run for its child |
| `rule-sets-anywhere` | 6 (3 fail) | a rule set used before it is declared: alone, beside a rule, in another set, from a module read later; the two laws that must fail say no rule is lost |
| `patterns-two-errors` | 3 | three modules each declare the data of an error by the same name: a pattern goes by the record its own module sees |
| `names-left-out` | 6 | a `_` leaves something out as often as it stands there: two and three in the parameters of a lambda, a function, a rule, a law and an operation, in a pattern of a sum and of a tuple |
| `unread-names` | 8 | names nothing reads, in every place that gives one, claims and lambdas included: no target refuses the program for them |
| `world-given` | 18 | a `@given` with several items: tests about different modules put together in either order, with the replies their rules have kept and the pretends they ran; parents that agree; a module left as it began |
| `world-idempotent` | 14 (1 fails) | the first reply under a key, kept with its arguments: it comes back before the guards and to nobody whom `@access` denies, `KeyReused` for other arguments, nothing kept of a refusal or of a caller that failed, the key from before the body; what is kept is no part of a world, compared or shown |
| `access-by-a-pattern` | 2 | an `@access` that only a pattern on an `Option` asks, in a program where something waits |
| `access-rules` | 11 | `@access` before every guard: a clause that is false or fails gives `NotFound` or the error it names, the first that says no; a rule inside a rule is asked too; what a clause binds is its own; a law that only who may changes a row |
| `access-rows` | 14 | `@access(owner -> all, admin -> read)` on a state: a row that the caller may not write is `Missing`, also for a write that changes nothing, in a rule without a caller that a rule with one calls, and in one that writes the whole state; an answer of a `fn` with an `@access` has the rows that its caller may read and no others; the note on the use of a kind stands on the state that the kind makes |
| `access-asks-rows` | 10 | an `@access` reads rows whose own `@access` asks the `fn` that is called: the clause is asked of every row, and the body sees those of its caller |
| `access-rows-contracts` | 2 (1 fails) | `@pre` and `@post` of a `fn` with an `@access`, and of one that it calls, are asked of the rows that its caller may read |
| `access-rows-steps` | 2 | a task writes rows for whoever called it, also in a step that names no caller; a place in a row is lent by who may write it |
| `access-flow-edges` | 11 | a `flow`: a move that no `@edge` allows is `IllegalMove`, one to the same variant needs an edge too, a whole record moves where its variant differs, one that appears has not moved; `by:` is asked before the guards; the rule that writes is the one that moves |
| `access-flow-asked` | 14 | `by:` where only the run knows what moves, in a loop, behind a `return`, in a whole record: asked at each write, of the record and the world as they were before it; one no undoes all; also behind two keys, in an `Option`, and of several that one write moves, up to the first that no edge allows; a rule that is asked about one move before its body, about its others where it makes them |
| `access-flow-deadline` | 13 | `after:` on an `@edge`: a record takes it by itself, at the nanosecond, counted from when it took its variant; a move to the same variant, a new record and a `@given` begin the time anew, a refusal does not; what the clock was put past happens as soon as time passes; in a trace between the calls |
| `access-flow-elsewhere` | 2 | a flow over a type of another module: its edges name the variants alone or whole, `states.Open` |
| `access-flow-keys` | 3 | the deadline of a place that is found by an `Id`, a `Date` or a tuple with a `Time`: a step of a trace that shows its key as a value of that type |
| `access-flow-lent` | 2 | a move that a call makes in a place it is lent, `mut gate.door`, is one of the rule that lent it, and what a `machine` body writes is asked as any other write |
| `access-task` | 5 | Who may call a task: asked before anything else of it, before a kept reply too, by a call and by a start |
| `world-random` | 14 (1 fails) | `random.int` under a seed as a model of SplitMix64 gives it, a failed rule that gives back what it drew, a child that goes on; `store.conflict`: a lost commit runs again, the fifth is `Contended`, two of them add up |
| `world-ids` | 11 | `Id.fresh()`: no two of a world are equal, whatever the seed, and none is one a test writes by hand; what it is of, the place says; a refused rule leaves none, a lost commit runs again, a child goes on |
| `world-token` | 6 | `random.token()` under a seed as a model of SplitMix64 gives it: 32 digits whatever they begin with, one row with `random.int`, a failed rule that gives back what it drew |
| `world-events` | 18 (1 fails) | an event reaches its listeners after the commit and in the order one rule emitted, each in a commit of its own; a refused rule emitted nothing; a listener's refusal stops nobody; a law that only a late delivery breaks |
| `world-clock` | 22 (2 fail) | a world begins at `0s`; `now()` is one value in a whole rule; `clock.at` and `clock.advance`, also as an item of `@given`; a guard that nothing but the clock refuses, which a trace finds |
| `world-timers` | 21 (6 fail) | `every(d)` at the multiples of `d` since the world began, `tick(r)` without drift, both for a rule that is due at the end too; what a timer causes comes before the next one, and a timer that only causes something is a step; `clock.at` jumps over; two that fall due together in either order in a trace, with a call in between; `at` of a step |
| `world-task-steps` | 13 (2 fail) | each step of a `task` is a commit of its own; a start waits for the commit it stands in; one run for a key, also of a listener; a body that reads what its steps wrote; a task in a task; two runs whose steps mix, which a trace finds |
| `world-task-entries` | 3 (1 fails) | a task whose `@uses` names an entry by a state: the key is read before the first step and stays that while the body runs again; a call for another entry stops |
| `world-retry` | 19 (2 fail) | `@retry` after a wait, fixed or doubled, with a clause for each failure; the rule after the last try, which takes a default for what the task has no argument for; `tasks.drain` and `tasks.dead`, where a key that is a text has its quotes; one run through all tries of a key |
| `world-runs` | 10 | a run costs the same however many came before it, and a delivery however many wait beside it: two thousand runs that begin at once, three thousand deliveries of one commit, a thousand that wait for each other, three hundred that sleep among a thousand that have ended, two that wait for one, a key that failed and begins again; a rule that emits or starts, handled by an `else` and under a claim |
| `world-all-race` | 13 (2 fail) | `all` gives what each gave or the first failure of the text, and is shown with the names of its parts, `race` the first that ends well, `timeout` when none did in time; one inside the other |
| `world-race-limits` | 10 | a `race` whose `timeout` reads a state, there or in a `fn`: the limit is what the state held when the race was reached, whatever is written later and wherever the process stops; the next attempt reads it again |
| `world-crash` | 20 (4 fail) | a call to the outside that is lost on its way there or back, or made twice, also from the world of a `@given`; a run that goes on after a crash and does no finished step again; `@within` |
| `world-called` | 13 (1 fails) | a task that a task calls: the caller waits for the end of its run, one run for each key, a kept reply, `KeyReused`, the last failure, `all`, a `timeout`, a budget, a crash; and a call of a key whose run waits for its next try. One law is false, since the end of the run and what follows are two commits |
| `world-run-facts` | 7 | `run.attempt`, `run.due` and `run.key` in the body of a task: through its tries, calls and starts, for a timer, without a key, and `@idempotent(run.due)` |
| `world-faults` | 6 (4 fail) | what goes wrong with a task and nobody listed: a lost reply, a lost request, an outage and a crash at each call to the outside, and a start that comes twice |
| `within-a-task` | 13 (4 fail) | `t.within` of what a task, a listener or a task behind one does: no time passes while it waits, also after a crash; what is late by its tries, by a timer or because nobody does it is found |
| `world-liveness` | 14 (6 fail) | `t.eventually` and `t.within`: from the step or the state they are written in; what still waits after the last step, a timer that turns idle, one that reads the clock, a run after a crash, a deadline; `at` of a state |
| `vocab-handler` | 8 | a handler and its pretends that a module declares: configuration in order, by name and by default, a start that reads it, which pretend answers, a parent's pretend and one in its place, a refused rule that takes back what it sent |
| `vocab-note-values` | 2 | notes and triggers that a module declares, one parameter of each type, its arguments in order, by name and left out: a note is data and changes nothing that runs |
| `vocab-pretend-told` | 7 (1 fails) | what a pretend is told is held to its claims, a default reads what stands before it, what a refused rule changed in a pretend goes back, two pretends in one `@given` |
| `vocab-who-answers` | 5 (3 fail) | who answers for a handler when a test names nobody and two could, when there is nobody, and when the one named has no arm for it; what a pretend is told stays with it, also from a parent |
| `vocab-own-kind` | 9 | kinds that a module declares: a state with rules and a law, a function of the use's own result type; notes that decide which parts a use has, names that template and use both have, parts reached from another module |
| `vocab-type-and-state` | 5 | a use of a kind that is a type and a state of one name: which of them is meant in each place, from another module, in `@given`, in a trace and in a law of the template |
| `vocab-task` | 2 | a task as a part of a use of a kind, called by a test and by another task |
| `vocab-notes` | 7 | notes that stand for declarations beside a state and a function: their arguments by name, a part of the note's own, a note that adds one, two uses side by side, from another module |
| `vocab-nested` | 8 | a kind made of the kinds and the notes of another module: parts of parts, each use with its own, laws of an inner template |
| `vocab-locals` | 4 | a template and a use that call their locals alike, `sum`, `x`, `value`: a `var`, a `for`, a lambda, a pattern and a `let` each read their own |
| `vocab-remembers` | 4 | a rule of a kind that takes some of the fields as its parameters, and a state for each of the others, which it reads by the name of the field |
| `vocab-systems` | 3 | a kind whose use is a rule, which calls a part of its own for each key that all of the named states have; a note on the use stands for a rule that calls it |
| `vocab-lent` | 4 (1 fails) | the same, and the rows that the use says are `mut` are lent to that part, whose contract is the one that the use states |
| `vocab-table` | 4 | a kind whose laws ask of every rule that writes its rows: each under its own number, and no two alike in what `@unique` names |
| `vocab-lists` | 6 | what a template makes of the lists of a use: a part for each field and each note, a condition over them, their names and types, a note that stands on a use more than once |
| `vocab-errors` | 4 | `error` of `libs/errors`: raised by a guard and by `fail` with data, its code, cause, fix and status, the default status by where it is raised |
| `vocab-ml-hash` | 13 | which of 10,000 parts a key is in, and on which side of a share: `ml.bucket` and `ml.is_for_training`, held to values of another program |
| `vocab-ml-gate` | 6 | `dataset` of `libs/ml`: sides by a field and by a computed key, one without `@split`, `accuracy` in a guard that lets a model in only if it is better, and a law that nothing worse goes live |
| `vocab-ml-train` | 2 (1 blocked) | a task that trains on `Data`, which `foreign python` performs with the effect `gpu` |
| `vocab-control` | 9 | `controller` and `simulate` of `libs/control`: a motor whose speed a PID controller holds, in units, for every motor of a series; it settles, does not overshoot and is off when hot, and its speed is that of a model outside whose motor moves by the exact exponential; its rule `sample` keeps what it remembers |
| `vocab-science` | 6 | `solve`, `verlet`, `sin` and `cos` of `libs/science`: a pendulum in units, let go at an angle that is not small; its energy stays, a run backwards leads to where it began, and its period is the closed form's |
| `vocab-game` | 3 | `component` of `libs/game`: a type and its rows under one name, keyed by an `Id[Entity]`; a rule moves what has a place and a speed, a law that nothing passes through the ground, a fall of 60 steps against its closed form |
| `vocab-game-systems` | 4 | `system` of `libs/game`: what falls has a weight and what moves a speed, and each is done to the things that have every component of it, in one tick by a rule; a law over traces of ticks, one thing without a world |
| `vocab-jobs-calendar` | 3 | `daily` and `cron` of `libs/jobs`: when they are due in a week, in other zones and over months, each time once, in one step of the clock or in many |
| `vocab-infra-drill` | 7 | `database` of `libs/infra`: a backup that the clock takes holds what was there then, one that is spoilt is found when it is read back, every one that is kept can be, and no copy stays when calls get lost |
| `vocab-infra-cluster` | 9 | `service` and `network` of `libs/infra`: how many pods a load asks for, what fails when a node dies and for how long, whether `@slo` bears that, what one that is retired may still end, and which ways lead to the database |
| `vocab-storage-log` | 4 | `log` of `libs/storage`: an order is told as done only when it is on the disk, and after a power cut the balances are worked out from the log alone |
| `vocab-http-hooks` | 6 | `http.call` of `libs/http`: a reply that is no success, an answer and a request that are lost, a signature, each try heard of once by its `run.attempt`; a task and a test handler of one name |
| `vocab-storage-pages` | 13 | `layout` and `log` of `libs/storage` as one program: a page of slots and cells changed where it lies in a state, its bytes on the disk, the log ahead of the page, and after a power cut the pages the log says |
| `vocab-web-order` | 7 | `entity`, `http.post` and `payments.charge` of `libs/`: an order is told as paid only when money was taken, two orders are two payments, and a receipt that fails after the order is settled does not settle it twice |
| `vocab-web-todo` | 6 | `entity`, `query` and `page` of `libs/web`: a page is a value and so is what is pressed on it; what a page offers can be done by whoever sees it, and what it hides is refused by the rule |
| `given-what-was-told` | 31 (5 fail) | Where a test ends, its handlers end too: who answers, what they were told and what they hold, and what is still to go wrong |
| `given-told-by-a-rule` | 5 | What an item of `@given` is told may be worked out by a rule of the program: that is a call from outside, as in a test |
| `task-asks-a-handler` | 6 (1 fails) | A question of a task to a handler is a step of its run: asked once, and its answer is written down |
| `records-begin-anew` | 19 (1 fails) | What a handler has only written down for the test begins anew where a test starts from another, so a test reads what it has said itself |
| `nothing-has-a-type` | 1 | of what type nothing is, its surroundings alone say, and at many places they say nothing to a compiler that reads from the inside out |
| `steps-that-give-ids` | 2 | a task keeps what each step gave: ids of two types and options of them, which a target may not tell apart |

Expected values in the number and text programs were computed outside the engine (Python's integers, `str` methods and Unicode data) before they were written down. Where the engine and that oracle differed the row was wrong, never the engine.

## The five design programs

The programs of `docs/pocs/01` to `05`, with what a rule or a law of theirs needs beside it. Each has a `README.md` that says what was added and which changes of it no check notices.

| Program | Checks | Pins |
|---|---|---|
| [`p01-seat-limits`](p01-seat-limits/README.md) | 10 | a record of two ids as a key, `@access` before guards, the entries of a map, a chain of scenarios over three modules |
| [`p02-ledger`](p02-ledger/README.md) | 10 | `@idempotent`, sums over a history, laws that start where they hold |
| [`p03-invites-and-webhooks`](p03-invites-and-webhooks/README.md) | 10 | a flow with a deadline and with who may do what, labels, a drawn token, an event |
| [`p04-task-lifecycle`](p04-task-lifecycle/README.md) | 12 | a lease on the clock, a timer, crashes in a trace, an answer within a time |
| [`p05-elevator`](p05-elevator/README.md) | 14 | a rule on a tick, a claim watched on arithmetic, every call answered within 40 s |

## Where the engine stops short

- `0 shl 500` stops with `E-RUNTIME` (an Int beyond 128 bits) though the answer is 0; `(0..=18446744073709551616).list` stops with `E-RUNTIME` (a range of more than ten million numbers), though `.size` of that range and `x in` it answer. Neither is a wrong answer.

## Limits

- **One behaviour is not pinned:** a compile-time refusal such as writing another module's state, which [`golden/`](../golden/README.md) pins for the engine.
- **Properties and laws that pass say little about the generator.** Where a side reports no digest, the judge compares statuses alone, and a backend with another generator agrees wherever the claim is true for every value.
- **No mutation run on the feature programs.** That their tests "would catch a wrong translation" rests on exact expected values and on rows chosen where host languages are known to differ, not on a measured kill rate. The five design programs say theirs, counted by `spec-lang test --mutate`.
- The expected values from Python depend on its Unicode version for `lower` and on nothing else; the 25 white-space code points were written from the Unicode property list, not from Python's `isspace` (which differs).
