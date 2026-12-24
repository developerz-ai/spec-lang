# Inspirations

> **Design.** What of it runs: [status](README.md#what-runs). What other languages do best, what their users regret, and what each became here.

**Admission rule.** An idea enters only if it makes logic easier for a model to **express** or easier to **check**, and fits a form the [language card](01-language-card.md) already has: a type, a rule, a note, a test, a member, a library. The grammar does not grow for it. An idea that passes the first half only becomes a library, or nothing.

Who tried to build the same thing, and what became of it, is in [18](18-prior-art.md). Here it goes idea by idea.

## The table

State is one of: `runs` or `refused`, with a program of `src/corpus/`, a case of `src/golden/` or a command that shows it; `designed`, with the doc; `taken`, one of the ten below; `no`, with the reason.

| Idea | From | Here | State |
|---|---|---|---|
| **What others regret, refused before anything runs** | | | |
| a condition is a `Bool`, and nothing else is true or false | JavaScript: `x \|\| 300` [replaces a 0, an empty text and `false`](https://github.com/tc39/proposal-nullish-coalescing) | `if 1 { }` is an error | refused: E-TYPE-MISMATCH/operand |
| no value becomes another type by itself | Lua: text becoming a number in arithmetic ["could have been omitted"](https://www.lua.org/doc/hopl.pdf). Excel turns `12/2` into a date, and there is [no way to turn this off](https://support.microsoft.com/en-us/office/stop-automatically-changing-numbers-to-dates-452bd2db-cc96-47d1-81e4-72cec11c4ed8) | `1 + "a"` is an error | refused: E-TYPE-MISMATCH/operand |
| `==` of two types that are never equal | Scala: comparing anything with anything is ["convenient. But it is also dangerous"](https://docs.scala-lang.org/scala3/reference/contextual/multiversal-equality.html) | an error, in `in`, `contains` and a law's premise too | refused: E-TYPE-MISMATCH/never-equal |
| whole numbers divide into a whole number | Python: `int/int returning int` is on its author's [list of regrets](https://legacy.python.org/doc/essays/ppt/regrets/PythonRegrets.pdf) | `/` on `Int` is a question with its answers as edits | refused: E-OPEN/division |
| a name means one thing in its scope | Elixir: `=` binds again, so a match needs a [pin operator](https://hexdocs.pm/elixir/pattern-matching.html) | no shadowing; in a pattern a known name compares and a new one binds | refused: E-NAME-SHADOW/let |
| what is imported is used | Go: ["not a warning, an error"](https://go.dev/talks/2012/splash.article) | a lint, and an error under `--deny warnings` | refused: W-LINT-UNUSED-USE |
| what a function does to the world is in its signature | [Koka](https://koka-lang.github.io/koka/doc/book.html), Haskell | `@uses`, required on `pub` | refused: E-EFFECT-UNDECLARED |
| a condition nothing meets checks nothing | QuickCheck's [`cover`](https://hackage-content.haskell.org/package/QuickCheck-2.19.0.0/docs/Test-QuickCheck.html), TLC's [action counts](https://tla.msr-inria.inria.fr/tlatoolbox/doc/model/profiling.html): an action never enabled is taken for an error of the spec | the left side of an `implies` that was never true is a warning | refused: E-VACUOUS/a-premise-nothing-meets |
| **What others do best, and runs here** | | | |
| absence is a value of its own type | [Dart](https://dart.dev/null-safety/understanding-null-safety), which moved a whole language to it; Kotlin, where Java's types [stay a hole](https://kotlinlang.org/docs/java-interop.html) | no null: `Option`, and a missing key fails `Missing`. `none == none` is true | runs: f16-option-else, f15-map |
| values are not places | Clojure: [identity, state and value](https://clojure.org/about/state) are three things. Python [creates a default once](https://docs.python.org/3/faq/programming.html) and shares it | `let` is a value, `state` a place; a copy is `.with(...)`, and nothing is shared | runs: f01-records, f24-rule-atomic |
| a place has a path, to read and to write | [jq](https://jqlang.org/manual/) | `floors[f][no].booked.hi = 5;` | runs: f37-place-claims |
| numbers that do not wrap | Rust wraps [in a release build](https://doc.rust-lang.org/book/ch03-02-data-types.html) and stops in a debug one | `Int` is exact, and a range is a claim asked at every write | runs: f04-int-edges, overflow-everywhere |
| one order for everything that can be listed | SQL: without `ORDER BY` it is [undefined](https://www.sqlite.org/lang_select.html) | sets and maps go in ascending order, on every target | runs: f14-set, f17-equality-order |
| equal means the same everywhere | OCaml: its built-in comparison [stops at functions, and calls two maps different](https://dev.realworldocaml.org/maps-and-hashtables.html) that hold the same and were built in another order | `==` is by what a value holds, for every type | runs: f17-equality-order |
| values go through a pipeline, not text | [PowerShell](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_pipelines); the list of [Bash pitfalls](https://mywiki.wooledge.org/BashPitfalls) has 65 entries and opens with word splitting | `xs.filter(it > 0).sort().take(3)` | runs: f12-list-transform |
| examples beside the code | Python's [doctest](https://docs.python.org/3/library/doctest.html), [Elixir's](https://hexdocs.pm/ex_unit/ExUnit.DocTest.html) | `@cases(5 -> 120)`, which compares values and not printed text | runs: f20-conditions-logic |
| properties over made-up input, shrunk | [QuickCheck](https://hackage.haskell.org/package/QuickCheck) | `test p(x: Int) = { ... }` | runs: f29-properties |
| a test that goes on where another ended | RSpec's [nested groups](https://rspec.info/features/3-13/rspec-core/example-groups/basic-structure/) | `@given(ana_holds) test ...`, without lazy names or shared contexts | runs: f27-given-chains |
| a system is states and the steps between them | [TLA+](https://lamport.azurewebsites.net/tla/high-level-view.html), and [ten large systems at Amazon](https://lamport.azurewebsites.net/tla/formal-methods-amazon.pdf) | `rule`, and `law p(t: Trace[hold \| buy])` over the program itself, not over a model beside it | runs: f30-laws-traces |
| show me a case where this is so | [Alloy](https://groups.csail.mit.edu/sdg/pubs/2019/alloy-cacm-18-feb-22-2019.pdf), which finds instances as well as counterexamples | `test --find '<Bool over t>'` answers with the shortest calls it found | runs: `spec-lang test` |
| what broke once is tried first | Go keeps failing input as a [corpus](https://go.dev/doc/security/fuzz/), Hypothesis in a [database](https://hypothesis.readthedocs.io/en/latest/reference/api.html) | the counterexample is kept, shrunk again when the program changed, and printed as a test | runs: `spec-lang test` |
| a check whose inputs did not change is not run again | [Unison](https://www.unison-lang.org/docs/the-big-idea/), by the hash of a definition | the same, by what the check can read | runs: `spec-lang test` |
| a program with a gap runs up to the gap | Lean's `sorry`, Idris' [holes](https://idris2.readthedocs.io/en/latest/tutorial/interactive.html), Gleam's [`todo`](https://tour.gleam.run/everything/) | `?hole` | runs: F-BLOCKED/hole |
| pieces that only fit where they make sense | [Scratch](https://web.media.mit.edu/~mres/papers/Scratch-CACM-final.pdf): blocks fit "only in ways that make syntactic sense" | `edit` changes a program by the names of its parts and refuses what does not parse | runs: `spec-lang edit` |
| one source, several languages | [Nim](https://nim-lang.org/docs/backends.html): C, C++, Objective-C, JavaScript, and calls in both directions | Rust, TypeScript, Ruby, C++; `foreign` | runs: `spec-lang build` |
| one tree, many renderings | [Grammatical Framework](https://en.wikipedia.org/wiki/Grammatical_Framework_(programming_language)) | a declaration as pseudocode or a diagram; prose is never parsed back | runs: `spec-lang view` |
| the outside world is a parameter | Koka's handlers, Roc's [platforms](https://www.roc-lang.org/platforms) | a library's `handler` is the model the tests run against | runs: f32-effects-out |
| a conserved sum is the cheapest strong check | [bookkeeping](https://hledger.org/dev/hledger.html) | a law over `t.steps`; an amount left out is never filled in | runs: p02-ledger |
| **Designed, not built** | | | |
| a number has its unit | [F#](https://learn.microsoft.com/en-us/dotnet/fsharp/language-reference/units-of-measure): checked, then erased | `9.81[m/s²]`, `19.99USD` | designed: [30](30-type-rules.md) |
| `0.1 + 0.2` is `0.3` | Raku: a number with a point is [a fraction](https://docs.raku.org/language/numerics), and `.1e0` asks for a float | `Decimal` and `Money` are exact, and what was rounded says how | designed: [30](30-type-rules.md) |
| the condition on a call is part of its interface | Eiffel: the Ariane 5 failure was ["a reuse error"](https://archive.eiffel.com/doc/manuals/technology/contract/ariane/), a limit nobody had written on the module | `@pre`, `@post`; what a type or a `@guard` can say runs today | designed: [03](03-types-and-claims.md) |
| a small checker for proofs found elsewhere | [Lean](https://lean-lang.org/). Dafny's guide has a chapter on [proofs that come and go](https://dafny.org/latest/VerificationOptimization/VerificationOptimization), F*'s tutorial [one on the solver](https://fstar-lang.org/tutorial/book/under_the_hood/uth_smt.html) | the kernel exists, the search does not | designed: [010](../decisions/010-built-in-prover.md) |
| the claims of the design, asked of production | P's [PObserve](https://p-org.github.io/P/advanced/pobserve/pobserve/) | a law that can be monitored is, and a violation becomes a test | designed: [22](22-lifecycle.md) |
| restart is structure, apart from the work | Erlang's [supervision](https://www.erlang.org/doc/system/design_principles.html) | `task` with `@retry(3, on: E, exhausted: rule)`; a wrong answer is not cured by a restart | designed: [05](05-effects-and-trust.md) |
| who waits owns whom it waits for | Kotlin's [structured concurrency](https://kotlinlang.org/docs/coroutines-basics.html) | `all(...)` and `race(...)` in a `task`; a losing branch is cancelled | designed: [card](01-language-card.md) |
| nobody may, until somebody says so | [Cedar](https://docs.cedarpolicy.com/auth/authorization.html): no policy is a denial | `@access`; without it, denied | designed: [27](27-authorization.md) |
| nothing allocates or leaves unseen | [Zig](https://ziglang.org/learn/overview/) | `@alloc(none)`, `@fails(...)` | designed: [05](05-effects-and-trust.md) |
| aliasing or change, never both | Rust; in its [2024 survey](https://blog.rust-lang.org/2025/02/13/2024-State-Of-Rust-Survey-results/) a top worry is that the language gets too complex | only in `machine` bodies; everywhere else values do not change | designed: [14](14-systems.md) |
| a build is named by what went into it | [Nix](https://edolstra.github.io/pubs/phd-thesis.pdf) | the lock file pins a commit and a content hash | designed: [35](35-packages.md) |
| a default that changes is a change | Go had to [change what a loop variable is](https://go.dev/blog/loopvar-preview), R to [retire `stringsAsFactors`](https://cran.r-project.org/doc/manuals/r-release/NEWS.html), Ruby still [wants frozen literals](https://bugs.ruby-lang.org/issues/20205) | the toolchain is pinned, and a changed default stands in the guarantee diff | designed: [08](08-approval-and-anti-cheating.md) |
| see what it would do | PowerShell's [`-WhatIf`](https://learn.microsoft.com/en-us/powershell/scripting/learn/deep-dives/everything-about-shouldprocess) | a handler, [below](#a-dry-run-nobody-can-forget) | designed: here |
| ask who reaches whom | Datalog: [every query ends, in any order of clauses](https://docs.racket-lang.org/datalog/Tutorial.html) | a library, `closure(edges)` | designed: here |
| formulas name data, not positions | [Improv](https://en.wikipedia.org/wiki/Lotus_Improv); a sheet's formulas could not be [abstracted over](https://www.microsoft.com/en-us/research/wp-content/uploads/2016/07/excel.pdf) until [`LAMBDA`](https://www.microsoft.com/en-us/research/blog/lambda-the-ultimatae-excel-worksheet-function/) | `@live query` | designed: [29](29-first-vocabularies.md) |
| **Taken: the ten below** | | | |
| a write names its entry | [Dafny](https://dafny.org/latest/DafnyRef/DafnyRef) `modifies`, [SPARK](https://docs.adacore.com/spark2014-docs/html/ug/en/source/subprogram_contracts.html) `Global` | `@uses(seats[k].write)` | taken: [1](#1-a-write-names-its-entry), decided in [011](../decisions/011-writes-name-their-entries.md) |
| find a function by what it does | Squeak's [Method Finder](https://wiki.squeak.org/squeak/1916), by example; [Hoogle](https://github.com/ndmitchell/hoogle), by type | a wrong name is answered by trying the right ones | taken: [2](#2-a-wrong-name-is-answered-by-trying) |
| what is computed is used | [Flix](https://doc.flix.dev/redundancy.html), [Swift](https://github.com/swiftlang/swift-evolution/blob/main/proposals/0047-nonvoid-warn.md), [Kotlin](https://kotlinlang.org/docs/unused-return-value-checker.html), Rust's [`must_use`](https://doc.rust-lang.org/reference/attributes/diagnostics.html) | a dropped result is an error, an unread name a warning | taken: [3](#3-what-is-computed-is-used) |
| a line reads one way | JavaScript refuses [`a \|\| b ?? c`](https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Operators/Nullish_coalescing); Python calls `x < y > z` ["perfectly legal"](https://docs.python.org/3/reference/expressions.html) | brackets after `else`; a chain runs one way | taken: [4](#4-a-line-reads-one-way) |
| a type lists its values | Swift's [`CaseIterable`](https://github.com/swiftlang/swift-evolution/blob/main/proposals/0194-derived-collection-of-enum-cases.md), Haskell's [`Bounded` and `Enum`](https://hackage.haskell.org/package/base/docs/Prelude.html) | `Func.values` | taken: [5](#5-a-type-lists-its-values) |
| a red assert shows what it saw | [Spock](https://spockframework.org/spock/docs/2.3/spock_primer.html), Kotlin's [power-assert](https://kotlinlang.org/docs/power-assert.html) | the values, and the item that broke an `.all` | taken: [6](#6-a-red-assert-shows-what-it-saw) |
| a new variant is asked about where a `_` takes it | Swift's [`@unknown default`](https://github.com/swiftlang/swift-evolution/blob/main/proposals/0192-non-exhaustive-enums.md), Clippy's [`wildcard_enum_match_arm`](https://rust-lang.github.io/rust-clippy/master/index.html) | `edit` names each such arm: [7](#7-a-new-variant-names-the-arms-that-take-it) | runs: `spec-lang edit` |
| the tool writes the missing cases | Idris' [`:casesplit`](https://idris2.readthedocs.io/en/latest/tutorial/interactive.html); [Elm](https://github.com/elm/compiler/blob/master/compiler/src/Reporting/Error/Pattern.hs) lists them | an edit adds each arm with a hole | taken: [8](#8-a-missing-arm-comes-with-its-edit) |
| two of one kind go by name | Swift: leave labels out only [when the arguments cannot be told apart in a useful way](https://www.swift.org/documentation/api-design-guidelines/) | neighbours of one type are passed by name | taken: [9](#9-neighbours-of-one-type-go-by-name) |
| a small set is tried in full | Alloy's small scope; Lean's [`decide`](https://lean-lang.org/doc/reference/latest/Tactic-Proofs/Tactic-Reference/) | a property over 25 cases runs 25 | taken: [10](#10-a-small-set-is-tried-in-full) |
| **Turned away** | | | |
| laziness | Haskell; its makers say the biggest benefit was that it ["kept us pure"](https://www.microsoft.com/en-us/research/wp-content/uploads/2016/07/history.pdf) | `@uses` keeps us pure, and the cost of a line stays where it stands | no |
| type classes, higher kinds | Haskell. [Gleam](https://gleam.run/frequently-asked-questions/) and [Roc](https://www.roc-lang.org/faq) leave them out, Roc because such inference is not decidable | pass the function: `xs.sort(it.due)` | no |
| values the compiler passes by itself | Scala's implicits, [taken apart and renamed](https://docs.scala-lang.org/scala3/reference/contextual/index.html) in Scala 3 | nothing enters a call that is not written there | no |
| the method is chosen by all argument types | Julia: [ambiguous calls](https://docs.julialang.org/en/v1/manual/methods/) fail when they are made, and a user left over [wrong results of parts that fit together](https://yuri.is/not-julia/) | no overloading | no |
| macros, a syntax per project | Clojure, [Racket](https://docs.racket-lang.org/rhombus/index.html), Nim | the grammar is fixed; a library adds kinds and notes | no |
| a number for `x / 0` | [Pony](https://tutorial.ponylang.io/gotchas/divide-by-zero.html) and [Gleam](https://gleam.run/frequently-asked-questions/) answer 0 | `mod` and `div` fail with `DivByZero`, and `else 0` says 0 where 0 is meant | no |
| a third truth value | SQL's `NULL`: engines [disagree about it](https://www.sqlite.org/nulls.html), and SQLite keeps [`NULL` in primary keys](https://www.sqlite.org/quirks.html) for old files | `Option` | no |
| no answer instead of an error | Rego: what refers to an [undefined value](https://www.openpolicyagent.org/docs/policy-language) is undefined too | a failure has a name and stops the rule | no |
| backtracking in the core | Prolog; Mercury counts [how many answers](https://mercurylang.org/information/doc-release/mercury_ref/Determinism-categories.html) a predicate has | the cost and the order of a rule stay visible | no |
| the program lives in a running image | [Smalltalk](https://worrydream.com/EarlyHistoryOfSmalltalk/), HyperCard | plain text, so that a change can be read, compared and sent; HyperCard's maker says of the box it lived in: ["I missed the mark"](https://www.wired.com/2002/08/hypercard-what-could-have-been/) | no |
| one sign per operation | APL, for [suggestion, detail out of sight, economy](https://www.eecg.utoronto.ca/~jzhu/csc326/readings/iverson.pdf); [BQN](https://mlochbaum.github.io/BQN/doc/rank.html) | whole collections at once, by name: `.sum()`, `.zip(ys)` | no |
| every text is a program | [Tree Notation](https://ar5iv.labs.arxiv.org/html/1703.01192): "parse errors do not exist" | the first error stands at the first wrong token | no |
| exceptions to rules by priority | [Catala](https://github.com/CatalaLang/catala), for statutes; [CUE](https://cuelang.org/docs/concept/the-logic-of-cue/) makes order not matter instead | an overlap is an error or a question | no |
| laws read off the program | [Daikon](https://plse.cs.washington.edu/daikon/), [QuickSpec](https://hackage.haskell.org/package/quickspec) | they agree with the bug as well. Only a law that a counterexample asks for is offered | no |
| a type system that knows it is wrong | TypeScript: soundness is a [non-goal](https://github.com/microsoft/TypeScript/wiki/TypeScript-Design-Goals) | what cannot be checked is refused, or says `assumed` | no |
| concurrency everywhere | Swift: a program with one thread is ["surprisingly difficult"](https://github.com/swiftlang/swift-evolution/blob/main/visions/approachable-concurrency.md) in Swift 6 mode. Pony has [a capability on every reference](https://tutorial.ponylang.io/reference-capabilities/index.html) | only a `task` waits; rules are atomic and share values | no |
| new code in a running system | Erlang; Gleam's authors [cannot type-check it](https://gleam.run/frequently-asked-questions/) | a new version starts beside the old one and the data is migrated ([22](22-lifecycle.md)) | no |
| the last value is the answer | [Ruby](https://docs.ruby-lang.org/en/master/syntax/methods_rdoc.html), [Nushell](https://www.nushell.sh/book/thinking_in_nu.html) | `return` in a block | no |
| arguments found by type or by name | PowerShell's pipeline | the argument is written | no |
| sentences matched to code | Cucumber's [step definitions](https://cucumber.io/docs/cucumber/step-definitions/) | a test calls the rules, and `view` writes the sentence | no |
| notes any tool may read its own way | Java: annotations ["have no direct effect"](https://docs.oracle.com/javase/tutorial/java/annotations/) | a note has one typed meaning; an unknown one is an error | no |

## The ten

Each was tried on programs of the corpus and `pocs/`, by hand or by a script, on 2026-12-22. None of them needs a new form of the grammar. In each fence the first half is what was written on that day and passed, or failed with less to say. 2, 3, 4, 7 and 8 are built since: the first half of 2, 3, 4 and 8 is refused, and the answer has the edit or the question.

### 1 A write names its entry

<!-- slg
type UserId = 1..=9;
type OrgId = 1..=9;
type Seat(org: OrgId, user: UserId);
type Role = Owner | Member;
state seats: Map[Seat, Role];
-->
```slg
@uses(seats.write)                               // today: any seat, and this body passes
pub rule promote(org: OrgId, user: UserId) = {
  for s in seats.keys { seats[s] = Owner; }
}

@uses(seats[Seat(org, user: user)].write)        // the same body is refused at its write
pub rule promote_one(org: OrgId, user: UserId) = {
  seats[Seat(org, user: user)] = Owner;
}
```

A loop that writes every entry was planted behind the right write in 22 rules, 24 times. The checks of their programs noticed 21; four of those only through a law written by hand for this very mistake. Nobody noticed `promote` that makes every member an owner. The note would refuse each of the 24 at the planted line. 24 of the 30 rules that write a map name their entries already, in the write itself, so an edit can write the note.

### 2 A wrong name is answered by trying

<!-- slg E-TYPE-MISMATCH -->
```slg
@cases("  a b " -> "a b")
fn clean(t: Text) -> Text = t.strip();           // there is no `strip`, and nothing is offered

@cases("  a b " -> "a b")
fn cleaned(t: Text) -> Text = t.trim();          // `trim` and `lower` have the type; with `trim` the case is green
```

Twenty names from other languages in the place of one of ours, each with a case or two beside it. Seventeen have a counterpart here. Today's answer, by spelling, is right for 9 of them, wrong for 1 (`some` for `any` offers `size`) and silent for 7. The members that fit the types always include the right one, and are only it in 2. Of those, the only one with which the cases are green is the right one in all 17. Three have no counterpart (`count`, `append`, `substring`): spelling offers a wrong one for 2 of them, trying offers none. The cases were written for the trial and tell the members apart; where nothing beside the code does, the list by type is the answer.

### 3 What is computed is used

<!-- slg E-TYPE-MISMATCH -->
```slg
fn cheapest(xs: List[Int]) -> List[Int] = {
  xs.sort();                                     // the sorted copy is lost, and nobody says so
  return xs.take(3);
}

fn cheapest_first(xs: List[Int]) -> List[Int] = xs.sort().take(3);
```

A dropped value has no hit in the POCs and only ones written on purpose in the corpus, so the rule costs nothing. An unread parameter was in two programs of these docs, and both times it was `by`: a caller who is asked for and never asked about. An unread loop variable is no mistake: all 29 count the turns of a loop.

### 4 A line reads one way

<!-- slg E-OPEN
state seen: Map[Text, Int];
-->
```slg
rule see(w: Text) = { seen[w] = seen[w] else 0 + 1; }       // adds 1 only to a word that is new
rule look(w: Text) = { seen[w] = (seen[w] else 0) + 1; }
```

`else` is used 410 times in the corpus, the POCs and these docs. An operator follows it without brackets twice, in the program that pins what it means. So the brackets cost no program anything. A chain with `!=` or in two directions stands nowhere.

### 5 A type lists its values

<!-- slg
fn func_text(f: Func) -> Text = match f { Sum => "sum"; Min => "min"; Max => "max"; }
-->
```slg
pub type Func = Sum | Min | Max;

pub const FUNCS: List[Func] = [Sum, Min];        // `Max` is missing, and no formula can name it
pub fn func_named(t: Text) -> Option[Func] = FUNCS.find(func_text(it) == t);

pub fn named(t: Text) -> Option[Func] = Func.values.find(func_text(it) == t);
```

`Median` was added to `Func` in a copy of the sheet POC, and to the `match` that writes its name, but not to the list beside it. The checks gave the same answers as without it, 206 of 207 green both times, and no formula could name it. The POCs keep five such lists by hand. It holds for a sum whose variants carry no data, in the order they are declared.

### 6 A red assert shows what it saw

<!-- slg F-TEST
type Task(title: Text);
fn tasks() -> List[Task] = [Task("a"), Task("")];
-->
```slg
test every_task_has_a_title = {
  assert tasks().all(it.title.size > 0);         // says: "is false"
}
```

`==` prints what was expected and what was found. Every other assert prints that it is false: 333 of the 989 in the corpus and 36 of the 125 in the POCs, `n < 3` among them. The answer is the value of each side, and for an `.all` the first item that broke it: `false for Task(2, title: "")`.

### 7 A new variant names the arms that take it

<!-- slg
type Seconds = Int where self >= 0;
const LEASE: Seconds = 60;
type Life = Waiting | Running(box: Int, until: Seconds);
-->
```slg
fn within_lease(l: Life, at: Seconds) -> Bool = match l {
  Running(_, until) => until <= at + LEASE;
  _ => true;                                     // a new `Paused(box, until)` is within its lease: is that so?
}
```

A `_` is no mistake: the POCs end 36 matches with one, 28 of them in the sheet, so there is no lint. The moment to ask is the edit that adds the variant: its reply names each arm that now decides about the new one, where it stands and what it says. `x.is(Running(_, until))` asks for one variant by name, so it is not in question.

### 8 A missing arm comes with its edit

<!-- slg E-MATCH-MISSING
type Light = Red | Amber | Green;
-->
```slg
fn go(l: Light) -> Bool = match l { Red => false; Green => true; }

fn may_go(l: Light) -> Bool = match l { Red => false; Amber => ?on_amber; Green => true; }
```

The first form passes until something reaches `Amber`. The edit writes the arm and leaves the answer open, so every other check runs and the ones that need it say they are blocked.

### 9 Neighbours of one type go by name

<!-- slg
type Doc(owner: Id[User]);
fn acts_for(by: Id[User], owner: Id[User]) -> Bool = by == owner;
-->
```slg
@access(acts_for(by, d.owner))                   // swapped, it hands out somebody else's rights
@access(acts_for(by, owner: d.owner))
rule open(by: Id[User], d: Doc) = { ?open; }
```

Of 43 calls that pass two neighbours of one type without a name, 35 are `Vec3(1, 2, 3)`, where a row of numbers is the clearest form. The warning leaves out a record built of literals, and 8 are left.

### 10 A small set is tried in full

<!-- slg
type Floor = 1..=5;
state calls: Set[Floor];
state at: Floor = 1;
rule call(f: Floor) = { calls.insert(f); }
rule move() = { at = at mod 5 + 1; calls.remove(at); }
-->
```slg
test two_calls_are_answered(f: Floor, g: Floor) = {         // 25 pairs, 100 draws: sampled(100)
  call(f);
  call(g);
  for n in 1..=40 { move(); }
  assert calls.size == 0;
}
```

Of 127 properties of the corpus and the POCs, 10 range over a finite set, 8 of them over 25 cases or fewer. Trying all of them is less work than 100 draws and lets the report say so. It found no mistake: a failure planted in one pair of the 25 was found by the draws with each of 40 seeds.

## Counted and left alone

A rule that is wrong as often as it is right teaches its reader to ignore it.

| Mistake | From | Count | So |
|---|---|---|---|
| `x == x` | Clippy and others refuse it | 32 in the corpus, all meant: a draw is compared with itself, a `foreign` function is asked twice | no rule |
| `find` where several match | SQL, Mercury | the 21 in the POCs were read: none hides a second answer | no rule |
| one `else` over two failures | any `catch` | about 1 in 410, and it is a pin | no rule |
| an `.all` over what was always empty | QuickCheck's `cover` | a script named 5, and all 5 were its own mistake | no rule |
| two units that are both a number | Ada makes them [two types](https://learn.adacore.com/courses/intro-to-ada/chapters/strongly_typed_language.html) | `Cents` and `Seconds` here are claims on `Int`, which name a subset | `Id`, units and `Money` do not mix; else a record with one field |
| a row is removed that others point at | SQL's [foreign keys](https://www.postgresql.org/docs/current/ddl-constraints.html), which SQLite [leaves off](https://www.sqlite.org/quirks.html) | no program here removes one | a law the tool can offer once `Id[T]` says what points where |

## A dry run nobody can forget

`-WhatIf` has a documented weakness: each author must support it, and the preference does not cross from one script module into another, which the guide in the table calls "very dangerous". The cause is that effects are not in the signature. Here they are, so a dry run is a handler that records them, and no rule has to support it:

```text
@given(clock.at(0s), seats[1] -> Free, plan)
test hold_changes_one_seat = {
  hold(ana, 1);
  assert plan.writes.size == 1;
  assert seats[1].is(Held(ana, _));
}
```

`plan` is a proposal for a library. Tests are a simulated world already; the point is to run the same rule against **live** state and see what it would write. Writes go to an overlay that later reads of the run see and that is then dropped. An effect whose reply nobody can know (a live payment provider, a `foreign` call) stops the plan at that step, like a hole. A dry run that invents the reply would be a lie.

## What the list shows

| Pattern | Seen in | Rule we keep |
|---|---|---|
| The safety net works when it is not optional | `-WhatIf`, foreign keys that are off, soundness as a non-goal | put it in the signature |
| What is silent is regretted | `int/int`, text that becomes a number, a loop variable that is shared, a result that is dropped | say it before it runs, with the edit |
| Position as meaning fails under edits | cells, arguments bound by type | names |
| Invisible priority is the bug | overload resolution, implicits, row order, legal exceptions | an overlap is an error or a question |
| A default is hard to take back | Go, R, Ruby, SQLite | decide late, and count before deciding |

## Limits

- The admission rule is a judgement until measured. Each row should be traceable to a blind-author result in [19](19-density-and-experiments.md); today none is.
- A row's source says what a language does, or what one of its makers or users said. That is no count of how many feel so.
- The counts of the ten are of this repository on one day: 86 files of the corpus, 64 of the POCs, 104 fences of these docs. Most were written by models that knew the card, so a slip that they do not make may still be common elsewhere. Those of 3, 4, 7 and 9 are by structure, without types.
- A pin of the corpus is written to hold a form on purpose, so hits there count neither for nor against a rule.
- J, Uiua and the documentation of Prolog systems were not opened; APL is represented by Iverson's paper and BQN's manual.
- `plan` depends on a richer `handler` than the one-line form the card shows, and on a way to point one at live state, which no verb names. Planning a flow that waits is unsolved: the overlay is only right if nothing else writes meanwhile.
- Catala's exceptions are more expressive than `match` for real statutes. A tax vocabulary may need its own kind.
