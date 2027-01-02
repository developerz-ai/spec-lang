# spec-lang toolchain

> **Status `As of 2026-12-23`.** What runs: the parser, name resolution into a typed IR, a type checker that gives every expression its type before anything runs, a check stage, a lint stage, an interpreter (`foreign` bodies included: a check that reaches one is blocked, not run), libraries loaded from `libs/<name>/` (the toolchain knows none by name), a test engine for `@cases`, scenarios, properties and laws, and `spec-lang build`, which lowers a program to the LIR and hands it to the printer a target names (each printer's own `README.md` describes it). Which forms of the language that covers, one row each: [the status](../docs/idea/README.md#what-runs). `spec-lang prove` reports claims of values as `proven`; no law is.

The engine exists to **check, lint and test** a spec, never to run it as a program (`docs/decisions/006-interpreter-first-in-rust.md`).

## Run it

```bash
bin/check src                                    # the gate; CI runs the same legs (wrap in `heavy` locally)
cd src && cargo build --release -p spec-lang-cli
target/release/spec-lang parse ../docs ../pocs/todo-app/src ../README.md
target/release/spec-lang fmt --check ../pocs/todo-app/src     # name the files not in the one layout; without --check, rewrite them
target/release/spec-lang explain 1                            # the language: ten lessons, each a program that runs
target/release/spec-lang explain E-NAME-PRIVATE               # a code: a wrong program, what is said of it, a right one
target/release/spec-lang test ../pocs/todo-app/src            # parse, check, lint, test
target/release/spec-lang run ../pocs/todo-app/src TodoRust add milk  # what a call answers, changes and tells
target/release/spec-lang test ../pocs/todo-app/src --json     # the same as one JSON object: The reply, below
target/release/spec-lang view ../pocs/todo-app/src board.done # one declaration and every check that reaches it
target/release/spec-lang build ../pocs/todo-app/src --out gen [--app TodoRust]  # check, then print each app
src/bin/corpus [name...] [--target rust]         # the judge: engine, LIR and printers on every program
src/bin/lark-diff 1 5000                         # differential fuzz against the Lark grammar (needs uv)
target/release/spec-lang lir ../pocs/todo-app/src [--json] [--eval]  # the LIR (crates/lir/README.md); --eval runs every check on it
```

A command that names no project means the nearest directory upward that holds a `spec-lang.lock`, else the current one. A first word that is a directory, a path or a `.slg` file is the project. A flag a command does not have is a usage error.

`spec-lang help <command>` says what one takes, with examples. One table, [`crates/cli/src/commands.rs`](crates/cli/src/commands.rs), is what the binary runs, what help lists and what `spec-lang completions bash|zsh|fish` prints; its tests hold a help text to the flags its command takes, and `crates/cli/tests/help.rs` runs every example. A command, a flag, a declaration or an app that is not there is answered with the nearest that is.

On a terminal reports have colours; with `NO_COLOR` set, with `TERM=dumb` and in a file or a pipe they have none. The words are the same.

`spec-lang test [<project>] [<name>]...` runs every check, or those the names mean: a check (`"todo.board.tag case[1]"`), a module or a directory of modules, or a declaration, which stands for every check that reaches it through what is named. A name that means no check is an error.

| Option | Does |
|---|---|
| `--seed N` (0) `--runs N` (100) `--traces N` (200) `--steps N` (40) | how much is sampled: runs per property and per law over values, traces per law, choices per trace, and none more once it has 2,000 steps. No run and no trace at all is a usage error |
| `--jobs N` (every core) | worker threads; the report does not depend on it |
| `--since <commit>` | only the checks that could read something that is not as in that commit. Library files count when they are in the same repository |
| `--seeds 0..=19` | the checks under one seed after another, up to the first that turns red; the report is that of the last seed |
| `--on <target>` | then the same checks as that language's code: which are the `same`, which `diverge`, which are `not transferable` ([11](../docs/idea/11-backends-and-parity.md)). The target's toolchain builds in the cache directory |
| `--mutate` | then the program with one thing changed, many times over, and what no check notices: [below](#what-no-check-notices). The names say what is changed |
| `--coverage` | every check is run, and what of the program none of them came to is said: [below](#what-no-check-came-to) |
| `--find '<Bool over t>'` `[--in <module>]` | no checks: calls of the module's rules, from the initial world on, after which this is true of the trace `t`, as short as they get, or `none in 200 traces of up to 40 steps`. Where the question has no value, as `t.states[9]` of a shorter trace, it is not true. The exit code is 0 when there are some. `--in` can be left out where one module has rules |
| `--replay c:<digits>` | no checks: the counterexample with that handle, on the program as it is. The exit code is 1 when it breaks its check still. A report gives the handle; the case is in the cache |
| `--watch` | again at every save, until it is stopped: [below](#again-at-every-save) |
| `--fail-fast` | the run ends with the first check that fails, [the nearest to what was changed](#which-check-runs-first), with what it shows; the exit code is 1, and a line says how many checks were not run (`counts.notRun`). What passed until then is kept, so the next run begins where this one ended. A check that a `?hole` blocks does not end it: that is not finished, and no mistake. For whoever mends something: what was not run is not green, so before a change is handed in all of them run. Not with `--coverage` or `--on`, which need every check |
| `--no-cache` | run every check and keep nothing. Whoever compares two toolchains or two seeds needs it: a counterexample of the one would be tried by the other |
| `--deny warnings` | a warning fails the run, of the lint or that a check [asked nothing](#a-check-that-asked-nothing). The last line says which: `red: 2 warnings are denied (--deny warnings): E-VACUOUS, W-LINT-WHY`; `--json` has it as `says` |
| `--json` | the answer as [one object](#the-reply) |
| `--stream` | with `--json`: before the reply one object for each check, `{event: "check", check, kind, status, vacuous?, diagnostic?}`, a red one the moment it is known, [the nearest to what was changed first](#which-check-runs-first), and the green ones at the end. Before one that takes long to make small stands `{event: "red", check, kind, on, calls?}`: which run broke it, and how many calls that had. A line with `verb` is a reply, any other has `event`. A diagnostic has no mends yet, the reply has them. As text the lines always come so, and what mends the red ones stands under `mends` after them |
| `--digests` | for our own tests, and not promised. With `--json`: a passing check also gives `digest`, a hash of the arguments, replies and worlds it saw, which `src/bin/corpus` compares ([definition](../scripts/corpus/README.md#the-digest)); nothing is kept |

Exit 0 when every stage is green and nothing diverges, 1 when a check fails or a stage has errors, 2 on usage. A check blocked by a `foreign` body (`B-FOREIGN`) is counted and listed as `blocked` and does not make the run red; one blocked by a `?hole` or a failing `@given` parent does.

### Again at every save

`spec-lang test --watch` runs whenever a file of the program says something else than before: a source, `spec-lang.lock`, a file of a library that it could `use` from a disk. [What passed and reads nothing that changed](#what-is-not-run-again) does not run again; [what was red comes first](#which-check-runs-first).

| Where it goes | What a run is |
|---|---|
| a terminal | the checks that are not green, each with what mends it, from the top of the screen on. The report of the run before stands until there is something else to say, so a mistake that is there still does not move; the title says which files changed, that a run goes on, and how it ended. What does not fit is counted, and nothing scrolls |
| a file or a pipe | `run 2 (shop.slg)`, the same checks, and last a line with the counts, or with how many errors the program has. No line is written over and none has an escape in it |
| `--json` | one reply a line, a run each |
| `--json --stream` | `{"event":"run","number":2,"changed":["shop.slg"]}` where a run begins, a line for each check, the reply |

| Rule | Means |
|---|---|
| The system says that something changed | inotify, FSEvents, `ReadDirectoryChangesW`, by the directories that hold sources, never one below `out`, `target` or `node_modules`. Where it does not, for want of a watch or of support, the files are read every 250 ms |
| A save is over when nothing is written for 15 ms | or after 250 ms, whatever still comes. A file that is read half written gives the errors it has, and the next run is of the rest |
| The files decide, not the events | what was read is compared with what was read before: a save that changes nothing is no run |
| A save ends the run that goes on | when a file says something else, no other trace is begun, no other edit is tried that may mend a check, and that run says no more: no reply, no counts. In a stream the next line begins the next run. What a check that had ended showed is kept |
| A file may be replaced | by a rename, as many editors save; a folder too, or the project as a whole. A project that is not there is waited for |
| It ends | when somebody ends it, or nobody reads its output any more |

A disk of the network, or of Windows seen from WSL, may keep its changes to itself: then nothing runs until something else is saved.

### What is not run again

A check that passed is not run again until something it could read changes: a declaration it reaches through what is named, a rule, state or law that is drawn on without a name (a law over a trace reads every state, the rules beside those it traces, and the laws that say where its traces may start), a library, a setting its kind samples by, the toolchain. A pass is kept for the one binary that got it: another build, though of the same sources, runs every check. Layout, a comment, a `@why`, a local's name and another declaration's `@cases` are read by nobody. Nor is what a `fn`, a constant or a rule is called, once `edit` has renamed it. A check runs again only where it can see the name: a type's in a text, a state's in a law (`w.tasks` is looked up in the world), a rule's in a law that makes a text of a step, and the check's own. `test` ends with `2 run; 88 unchanged since they passed`, and a check that is not run again has the report a run would give. Which branches are special (`E-SPECIAL`) is tried once for a program as it stands and kept too, until any declaration of it or a setting that samples changes.

A check that failed runs every time. What broke it is tried first, whichever build or seed found it, and shrunk again if the program has changed: when it breaks the check still, that is the report; when it does not, the check runs as if nothing were known. A failure on a case that this run's own draws need not show has `earlier` in the reply, `kept from an earlier run` in its last note, and a line at the end. Whoever measures what sampling finds passes `--no-cache`.

The results are files of the user's: in `$SPEC_LANG_CACHE`, else `spec-lang` in `$XDG_CACHE_HOME`, else in `~/.cache`, on Windows in `%LOCALAPPDATA%`. Nothing is written into a project. Any number of processes may share them, a damaged file is a result that is not there, and they are bounded: 256 directories of at most 64 files a kind, the oldest leaving first. What a target's toolchain built for `--on` is there too, one directory a project and target. Deleting all of it costs a run.

What is left of a run in which nothing changed is reading, typing and hashing the program, and looking each check up. The hashing and the looking up, about half of it, are shared by the cores (`world::parallel::each`), whatever `--jobs` says. Measured on 2026-12-24 on a runner of GitHub with four threads of the processor, development build, medians of 30 runs by the clock, before that and after: sheet 92 and 77 ms, chess 56 and 45, platformer 49 and 40, todo-app 16 and 16. The instructions are the same to half a percent; the seconds of the processor grow by about a third. The binary as it is released takes 35 ms there for sheet, 22 for chess, 20 for platformer and 8 for todo-app; with a mistake planted in a rule of sheet `test --no-mends` tells the first red check after 38 ms, the median of three runs, and ends after 0.8 s.

`crates/cache/tests/sound.rs` compares: it edits every program of the corpus and both POCs at random, step after step, and after each step the kept results must say what a run without them says, down to the digest of what a check saw.

### What no check notices

`test --mutate` asks what the checks say about the program, on a program that is green. It makes one small mistake at a time (`crates/mutate`: `<` for `<=`, `or` for `and`, another number, variant or function of the same form, a guard or a statement that is not there) in each `fn` and `rule`, and runs the checks that could read it, up to the first that turns red. The first report of a project that is green after a red one ends with one line that names this command, under `--watch` before the count, and no later one does (`cache/src/turned.rs`).

| A mutant is | When |
|---|---|
| `noticed` | a check turned red; it is counted under that check |
| `refused` | it is no program |
| `undecided` | a run took 20 times the evaluation steps of the longest without a change, but a million at most, or twice those of the longest if that is more; or all of them a hundred million, or twice what they take without a change: it may never end. It is counted under the check that took them |
| `unnoticed` | every check passes. `seenBy` names the checks that saw another reply, argument or world and said nothing: one more thing asked for there would notice it. Without any, no run came to a difference, or there is none |

`denials` are tests, laws and claims that ask for the opposite. One that passes as well was never asked: its step is not reached, or its premise is not met by any draw.

A mutant that no check notices is a question and not a failure: which of the two is meant? It does not change the exit code.

### A check that asked nothing

What a passing check waited for in vain is said without being asked for, as the warning `E-VACUOUS`; under `--deny warnings` the program is red for it.

| It waited for | Said when |
|---|---|
| a call of a rule its `Trace` names | every call of that rule was refused, in all traces; the note counts the refusals by the guard whose error they gave |
| the left of an `implies` | it was true in no run |
| an `assert`, or a step with `->` | no run came to it |
| a time to pass: a comparison like `now() >= since + 4d`, in the law or in a rule that writes what it reads, or an `@edge(.., after: 7d)` | it is longer than any trace of the law lasted, and went the same way each time. Laws that miss the same in the rules are told in one warning, and a time in a rule is not told once the traces of any law get there |

The last one comes with a timer: beside `every(1min)` the clock of a trace gets some hours far and not four days. The note names the timer, and the test to write: one that does what has to wait, ends just before the time is over and is the `@given` of the law.

A law that asks nothing of a rule has thin starts more often than a wrong guard. So it is started at the end of each test of the program, and where one lets a call of the rule in, `@given(<that test>)` is offered as an edit, with how many calls were let in; a trace from there that breaks the law comes first. Where no test was a start for a law, another that lacks the same rules and calls no others is told the same and does not try them again. `--no-mends` leaves that out (`crates/verbs/src/test/given.rs`).

What stands behind one of these is not said again, so an `implies` or an `assert` inside something that was always empty is said where it stands. An `.all(..)` over nothing with a plain claim inside is not found. When nothing else was asked either, the check is **vacuous**: every call of its trace was refused, or no premise led to a claim. Its line says `vacuous` in place of `pass`, the last line counts it, and in `--json` the check has `"vacuous": true` and `counts` has `vacuous`. The `status` stays `pass`, because nothing was found false. The LIR evaluator works the same out for itself (`lir --eval`), and `crates/lir/tests/agree.rs` compares the two.

A parameter whose claims no draw meets is no vacuous check but a red one, `E-GEN`, and of a law it is red alone: where it would say from which worlds the laws beside it start, it says nothing.

A branch on a value that only an example names is a warning too, `E-SPECIAL`. All of this is found by running, so it can be wrong: more runs may meet the premise, and the value may matter.

A test may end while a task it started waits for its next try. When it neither calls `tasks.drain()` nor reads `tasks`, the warning `E-PENDING` names the task, the step that started it and when the next try comes, and offers `tasks.drain();`; the check has the same as data under `pending`. It changes neither the verdict nor the digest. A timer is no started task, and a law's trace ends where it ends. Only the engine says it: the LIR takes no program with a `task` yet, and the printed tests report no warnings.

### What no law runs

A law that leaves a rule out is green whatever that rule does. When every check has run and is green, the last line names the rules that a user, a timer or an event calls, that write a state, and that no law runs: none names them in its `Trace[..]`, or calls, starts or causes them (`noLawRuns` in `--json`; `laws::without_a_law`). It is no warning and changes no verdict. The `Trace[..]` that the line offers is of the states that the named rules write, few of them, and of what a law asks about already where a rule writes such a one.

A law that calls a rule which refuses nearly every time is green as well. A second line names the rules that were accepted less than once a trace, and less than 200 times, in every law that calls them, with how often in the law that saw them most (`seldomAccepted`: `rule`, `accepted`, `traces`). One that was never accepted has its `E-VACUOUS`; one that a timer or an event calls is not drawn, and not counted.

A third line names what is answered one way in every trace: ``in the traces of the laws every `http.call` is answered `Reply(200, body: "")`: a law with `@given(http.reply(status))` asks what happens else`` (`alwaysAnswered`: `asked`, `answer`, `given`). It goes by the declaration of the pretend and by no name (`ir/src/one_answer.rs`): the arm of an operation that gives something reads what only an operation of a test changes, or what the pretend is told where a test names it, `Bank(refuses: true)`. It says nothing where a law that comes to that operation starts with such a word, itself or by a test that it names. The answer is written where it does not depend on what is asked.

### What no check came to

`test --coverage` lists the ways through the program's own `fn`s and rules, and through the laws that were asked, that no run of any check went:

| In `uncovered` | `what` | `missing` |
|---|---|---|
| `bodies` | `body` | `run`: nobody called it as far as its body. A hole in there is reported by no check |
| `guards` | `guard` | `accepted` or `refused`: a clause that never let anybody pass, or everybody |
| | `edge` | `last that holds`, `first that does not`: a comparison of two `Int`s in a clause was never asked on that side of where it turns; `nearest` says by how much |
| `branches` | `if`, `while` | `true` or `false` |
| | `arm` | `taken` |

`derivedOnly` names the refusals that only drawn values came to: no example says that they are right. A choice nobody stood at is not listed when another that is listed kept them from it. That a way was gone says nothing of whether somebody looked: that is what `--mutate` asks.

### What mends it

For the first three red checks with causes of their own, `test` looks for a mend: it makes one small edit at a time (`mutate::repairs`: one sign, number, name or order for another, or a clause of `@guard` that keeps two arguments of one type apart) in the `fn`s and rules they came to, and runs them. First come the edits that could change all of them, and of these the ones in what the first check came to last. An `edit` that leaves a check red is looked at only in the declarations it changed, up to the first fix that holds; when the next one ends with the same error, everywhere. What costs less is asked first:

1. An edit that could not change the run which broke the check is left out: one in a branch or an arm that it did not take, and `<=` for `<` where it compared no two equal numbers. With such an edit that run breaks the check as before.
2. When the check is a long one, the `@cases` rows and tests that pass and are short, those that come to the place of the edit: one that turns red ends it.
3. The case that broke the check.
4. All of the check.

An edit with which it passes is held against every check that could read it, those with a tenth of the samples: whoever makes the edit runs them all.

| Field of the diagnostic | Holds |
|---|---|
| `fixes` | up to three edits with which this check passes and none fails that passed before, those first after which the most is green. `checked` counts what was run. `effect` is `unknown`: nobody asked what else the edit changes. Whether it is what was meant is for the author to say |
| `refused` | the edit that asks for less: the example as the program gives it |
| `related` | the other red checks the first fix mends |
| `cost` | of the search, which is one for all three: checks `ran` and `cached`, evaluation `steps`, edits `dropped` because they mend nothing or break something, and `untried`: the edits left over, and those whose checks had too few steps to say |

A law that passes because a rule refuses everybody is not mended: that edit is dropped. No edit is offered in an `@access`, in an `@edge` or in a `fn` that one of them comes to: a check that turns green because somebody may do more is no mend. The search ends when each check has 3 mends that hold, when each has one and as much again has been spent on others, or after 5 million evaluation steps for all checks of a report together, where loading a program counts as 20,000 and 4 for each byte of it. The first edit that mends a check may still be held against the others then, until as much again is spent. When no mend was found, the reply says how many edits were not tried. An edit may take 5 million steps, and in one run 20 times those of the longest run without it. The bounds count and do not measure time, so the answer is the same on every machine, with any `--jobs` and whatever the cache holds: a pass it knows counts the steps it took; `untried` counts what that left open.

`--no-mends` leaves the search out: a red check of a big program is said as soon as it has run, and not when the search has ended. The search is short beside the checks of a big program and not beside those of a small one, which take next to nothing.

Before all these, where a law breaks from a drawn start, comes the law that would rule the start out (`testing/src/missing.rs`). It is a guess, so the line of the check has none; here it is run. With it the red law is green: then it is the fix. The red law is red with it: then it is offered to nobody, and a note says that it was tried. Only where nobody ran it, under `--no-mends`, of a fourth red check or when the steps ran out, it is an option among the others.

An edit that a diagnostic offers for an error or a warning (`edits`, `alternatives`) is not run when it is offered: `crates/verbs/tests/offered.rs` tries each one that the programs of `golden/` get.

### What two programs do differently

A reviewer reads text and has to judge behaviour. `diff` shows the behaviour: for each declaration that says something else now, the smallest input, or the shortest run, on which the two programs answer differently.

```bash
spec-lang diff HEAD                       # the project as it is against its last commit
spec-lang diff main feature --markdown    # two commits, as a comment for a pull request
spec-lang diff HEAD --story               # told as given, when and then, each with its test
spec-lang diff old/ new/ --only board.done
```

```text
changed
  shop.refund  rule  ./shop.slg:6:1
    refund(1, today: 21): ok -> fail Expired
      after shop.place(1, day: 0)
      orders[1]: nothing -> Order(0, paid: true)

whole programs: 200 traces of up to 40 calls on both, seed 0
```

| Kind | What both are asked | Shown when |
|---|---|---|
| `fn`, `rule` | the calls that the examples of either program make: `@cases`, scenarios, the first runs of a property and of a law over values; up to 2,000 of them. Then the same call with drawn arguments: after up to 10 drawn calls from the beginning, in a drawn world that no law of either program rules out, or one or two changes beside an example | the replies differ, or a state both have, or what was sent (`out.sent`) |
| `law` | the same trace, also from worlds nobody can reach, where the rules of both make the same steps; a law over values the same values | one says true and the other does not |
| `type`, and what a `state` may hold | a drawn value | only one of them takes it |
| `const`, and what a `state` begins as | what it is | it is another value |
| whole programs | the same drawn calls of all rules from the beginning | they come apart; the call at which they do is the rule's. It finds a rule that counts in a state only one of the programs has |

| Rule | Means |
|---|---|
| It never says that two do the same | `no difference found in 400 runs` is a sample. What could not be asked says why: a `foreign` body, a type parameter, a value nobody can draw |
| So is the time | a rule that reads the clock is asked at the beginning of the world or at a time near one that either program names, after calls that were made at the beginning: `when it is 31d`. In whole programs and between the calls of a trace no time passes |
| Who answers is part of the question | the pretends that a test names, `@given(bell.Broken(after: 3))`, come with its calls; of what is drawn every other question names one of a handler it reaches, told something drawn. The witness says `given bell.Broken(3)`. A law, and whole programs, are asked with those that answer unasked |
| Drawn on both sides | every other question comes from the old program, so an input that only the old one took is asked too; both lean on the numbers and texts that either is written with |
| Two lists | `changed`: its own text is another. `the same, and what they lean on changed`: a `fn` or rule that answers differently for something it calls. One that leans on a change and shows nothing is counted |
| A use of a kind is one change | `counter seats = 4` stands for a state, rules and laws. The use is what changed; a part of it is shown with the second list when it answers otherwise, `hall.seats.most`, and counted when it does not |
| A promise is told by itself | what a declaration says it may write and use (`@uses`) and how it may fail (`@fails`), where that is another: ``may write any entry of `seats`; before, only `seats[Seat(org, user: user)]` ``, ``may fail `Odd` too``. It is there whether or not a run shows it, and says nothing of a private declaration without the note, which promises nothing |
| A rename is no difference | a declaration keeps its identity through `spec-lang.lock`; one that somebody renamed by hand is recognised when it says the same and nothing else could be meant. A field, variant or parameter with another name at the same place and of the same type is taken to be renamed, and `shape` says so |
| A type of another shape | a value goes to the other program when that has a place for all of it: a new field takes its default. Answers are compared by what both have a place for |
| As small as it gets | calls are left out, the world comes nearer to the initial one, arguments get smaller, as long as the two still come apart in the same way: `ok` against `fail Expired` stays that. Up to three witnesses of a declaration, each of another kind |
| How hard it looked | lots of `--runs` questions a declaration (100), at most four, and none after one that found something; `--traces` of `--steps` calls for whole programs. A question may take 200,000 evaluation steps; one that takes all of them where the other needs less than a twentieth has `no end`. After 5 million steps no more is asked about a declaration, and the number of runs is the smaller for it |

**`--story` tells each of them** as given, when and then, and writes the test that says what the new program does: whoever changes behaviour on purpose has to write that test, and `diff` has its smallest input already.

```text
      when   somebody places 1, with day 0
      when   somebody refunds 1, with today 21
      now    it is refused: expired
      before it goes through
      test   add to shop
               test refund_fails_expired = {
                 place(1, day: 0);
                 refund(1, today: 21) -> fail Expired;
               }
```

| Rule | Means |
|---|---|
| Both answers were run | the test is run in the new program and passes there; what was `before` is the same question as a test of the old program, run there. It is told as far as such a test says it: `it goes through` where nothing comes back. A `before` that no test of the old program can say is left out |
| The test is a request | in the JSON it is what `edit` takes: a row for the table of a `fn`, else a test of its module. Rows for one table go in one after another. Where the table has that row already, there is no `test` |
| What has no story is counted | a run of a law, a value or a type that only one of them takes, a body with no end, and all that would show a `@pii` or a `@secret` value: `untold`, and in the text `2 shown without a story` |

A commit is read as `git` has it, and so are the libraries of the same repository; others are as they are on disk now. The exit code is 0 whatever is found, and 1 when one of the programs has errors. `crates/verbs/src/diff/` is a function of two loaded programs, for whoever has them from elsewhere.

`crates/verbs/tests/diff_mutants.rs` plants the mistakes of `--mutate` in the programs of the corpus and both POCs: each that a check notices must have a witness. A run takes about one in 97 of them, `DIFF_EVERY=1` all. All of them, on 2026-12-22 with 60 runs and 60 traces of 20 steps: 3,467 mistakes, 2,533 noticed by a check. Of 6 of those `diff` says that it does not compare the declaration, for its type parameters or a `foreign` body; all the others have a witness. The other 934 are refused by the type checker, noticed by no check, or took too many steps. Renamed and moved declarations must have none.

### Whether a change may go in

`land` is the gate of a pull request: every check passes, and nothing that the program guaranteed before is weaker without a word.

```bash
spec-lang land main                       # the change since the history left `main`, and what is not committed yet
spec-lang land main --markdown > comment.md
```

```text
weaker, and no commit says why
  shop.refund  rule  ./shop.slg:9:1
    `@guard(not late(today - orders[no].day) else Expired)` is `@guard(today - orders[no].day <= 60 else Expired)` now
    passes now, and did not: refund(1, today: 31): fail Expired -> ok
      after shop.place(1, day: 0)
      orders[1]: Order(0, paid: true) -> nothing
```

Every declaration that differs from the one of before, or that something it leans on makes answer otherwise, has one of these lines. What no other line covers is "not compared", so a change that nobody thought of when this was written is named too.

| It | The report says | Code |
|---|---|---|
| refuses less: an input that was refused passes now | weaker, with the smallest such input | 3 |
| refuses more, and nothing less: a guard that is tighter, or one more | refuses more, with the smallest input that is refused now, and in how many runs nobody got in who was refused: four times as many as elsewhere are tried for that. One more that refused nobody in any run who got in before is written otherwise, with that sentence: it may do nothing, or what it calls refuses the same | 0 |
| answers otherwise and refuses the same | answers otherwise, with one input. That is what a change is for, and the checks have passed | 0 |
| was asked the same and showed no difference: a guard that is a `fn` now, a `fn` in two | written otherwise, and no difference found, with both texts of a clause or a claim, and how many runs there were: that is no proof, and the last line says to look at it | 0 |
| is a law, a test or a row of `@cases` that is gone or another, and is not seen in its text to ask for all it did; or one that passed and asks nothing any more, or that nobody can run | weaker, with both texts | 3 |
| is read by a check or a clause to say what it asks for: a `fn` or a constant that only laws, tests, `@post`, `@cases` and pretends use, or that an `@access`, a `@guard`, a `@pre` or the claim of a type asks by; the states that a law of traces reads | weaker, with the name of whoever asks by it. So is a check that compares two parts of the program of which the one comes to the other now: it holds the program against itself | 3 |
| has a promise or a label less: a clause of `@access` on a state, `@post`, `@within`, `@alloc`, `@idempotent`, `@pii`, `@secret` or `@tenant`, a claim in the type of a field or a result, a variant, a rule of a set of rules, an `@edge` that time takes, `after: 1d`, or the last one of a flow, a clause or a check in the template of a kind. Or it has an `@edge` or an `@assume` more, or a body that is `foreign` now | weaker, also where something else came in beside it | 3 |
| cannot be asked, or not where the two part: a `foreign` body, type parameters, an `app`, a trigger or a note of a library, a limit that no run came to | not compared, with the reason | 3 where a check or a `pub` declaration of before leans on it, else 0 |
| is as it was, and the file of a library that runs for its `foreign` body is another | not compared, with the name of the file. No check here runs it, so nobody can say what it lets through now: the last line says to look at it, and a gate that has to stop there reads `notCompared` | 0, whoever leans on it |
| is gone, and had one of these clauses, a claim or `pub`, or is a flow | weaker, with what it held | 3 |
| is new or another, and `E-VACUOUS` or `E-SPECIAL` is said of it | weaker: it asks for nothing, or a branch is there for an example alone | 3 |

| Rule | Means |
|---|---|
| A check of before is asked again | a law, a test or a row that is gone or another is put into the program as it is, and run: either the program does what it asked for still, as far as was looked, or here is the run on which it does not |
| A test asks for as much | when every step it had is there still, as deep as it was, and what is new between them changes nothing: a `let` or an `assert` that calls no rule that writes, a call that is refused; when it draws more beside what it drew; when the steps are the same and another value is expected where a value was; when each step stands behind the same steps in other tests now. More steps at its end are more, unless another check starts from there. Another value where a value stood asks the same; a value for what the program was held against, `assert sold == paid`, or a refusal without its data asks for less. A law, when it only speaks of the traces of more rules. A constant that is a number or a text is its value, and any other name what it leads to: `use b.shop;` for `use a.shop;` is another question, and of what is no check another text, told with both names |
| How much is asked belongs to the question | the list of a `for`, the condition of an `if`, an argument, a constant that a test or a law reads. A list that has every item it had and more asks for more where each item is asked by itself: the steps of the `for` write nothing and do not `return`, and an `.all(..)` stands where it has to be true, not under a `not` |
| A limit is looked for | texts and lists are tried of the size that one of the two compares with, up to 100,000 characters and 10,000 items, also where the number stands in a `fn` that is called. Where only one of the two has a limit and no input turned on it, it is not compared. What a parameter takes is seen at its type, whatever the guards say of such a call. Of a type and of a state every word and whole number that one of the two texts names is tried, and the numbers beside it: 60 at most |
| What is new is drawn too | a state, a field with a default or a parameter that only one of the two has: somebody may get in by it, `or by in helpers`. A variant that is new cannot be asked of the old program, so a clause that names one is not compared |
| Without an `app` nobody says what is open | a `fn` or a rule that a test calls and holds against a value may be what the test is there for: that it answers otherwise is said with the names of the tests, and is no weakness. One that is not `pub` and says itself whether something is right, `assert is_fine(x);`, is a piece of that test, and so is the one side of `price(n) == wanted(n)` that nothing else calls |
| A word lets it in | a line `Weakens: shop.refund: <why>` at the end of a message of a commit of the change, once for each declaration; one for a module is for all that is gone from it. The report prints the command. It is about what stood there at that commit: when that, something it leans on, or a rule that writes what it refuses by, is another one since, somebody has to say it again. One without a reason lets nothing in, and is named: with the `<why>` of that command left in it, or the name once more. A word for something that is not weaker is said to be, since a name in it may be mistyped. Nobody checks who wrote a word: the report shows it to whoever approves |
| Renamed is not weaker | the program of before is given the names of today first, by the edits that give them: declarations, fields, variants, parameters. What the lock file says was renamed, and what says the same under another name, is one declaration. Something new that has the name of before is held against it as well |
| A guess is said | what is gone and what is new are taken for one when they are of one kind, take the same and have three quarters of their words in common; so a `@guard` that went out with the old name is missed at the new one. What says the same word for word is one without that, also where something else new looks like it. `edit --renamed` writes down that it is so. Where several fit, nobody chooses: it is held against each, and what is lost against any is lost |
| Who may see what is a guarantee | an answer that is another one is counted in the last line where a caller gets it: of what has an `@access`, a trigger or a parameter `by`, and reads a state; of an `@access` or a `by` also what is sent, `out.line(..)` |
| More is said | an effect that a rule or a `fn` has and did not have, a rule that an `app` opens or opens no more, a `pub` that is gone, a trigger that is new, a rule that is new, or that others can call now than could, or that time or an event starts now, and writes what another one writes behind a clause that it has not, or a state by which another one refuses, or gives to read what another one gives behind an `@access`; a file that is judged as it is on disk where the last commit has it otherwise: a line each, and no weaker for it. Effects are compared as the sets that the program has, whatever `@uses` says |
| A part that is gone is weaker by its text | of a `@guard`, an `@access`, a `@pre`, an `assert` in the body of a `fn` or a rule, or the claim of a type, a field, a parameter or a state: a part of an `and` that is gone, or one more of an `or`, whatever runs show. What went with it may be two words that have to come together, `a == "root" and b == "admin"`, and those are drawn on some seeds only. Read are `and`, `or`, `implies`, `not` and a chain, for up to 16 parts; what stands between them is a text, but that `n > 5` says `n > 0` as well. Not where something new stands in the place: another clause or claim, a `fail` or an `assert` more in the body, or an `assert` in what it calls now |
| `n >= 6` and `n > 5` are one of whole numbers | where the type of `n` has no others, `Int`, its ranges, `u8` and the like, a `.size`, and a literal stands on the other side in both: a guard so written otherwise is told with both texts, and a law or a test asks for as much. Of a `Decimal`, a time and a constant it is another number |
| What is left to look at is counted | the last line ends with "and nothing was found weaker" only where nothing is left that nobody could compare, and nothing of which runs alone say that it refuses as much: what reads otherwise and showed no difference, what refuses more by another text, and what answers otherwise and fails, asserts or gives a `Bool`, or is what something else refuses by that reads as it did, a clause, a `fail` or an `assert` in a body: a `fn` or a constant that gives the limit, the default of a field or a parameter, what a state begins with, a rule that writes something else into it or announces the event that did. So is the default that a law or a test goes by, and a timer or a listener that an `app` has no more. So is a new way round a guard: a rule, a listener or a timer that is new, or a rule that somebody can call or that starts by itself only now, and writes what another one writes behind a clause that it has not, or a state by which another one refuses; or that gives to read what another one gives behind an `@access`. Else it ends "nothing was found weaker, and 1 is written otherwise and 1 new way round a guard: look at them" |
| A library of the same repository is part of the program | it is read as the commit of before has it. One from another place is as it is on disk now, on both sides |
| Nothing kept is believed | every check runs, without the cache: whoever made the change could have written that too |
| What says the same is told once | what refuses more or answers otherwise for one reason, a field that is shorter now, and what was only asked the same: the first is told, and the others are named in a line, `and 5 more like it`. The parts of a use of a kind are one with it. Each that is weaker is told by itself. The JSON has each, but for the parts of a use |
| A line is short | the text and the comment leave out what both sides have, with a `..`; `passesNow` and `refusedNow` of the JSON have all of it |
| It writes nothing | not in git, and no file. The base is where the history left the branch, `git merge-base`; a clone needs all of it (`fetch-depth: 0` of `actions/checkout`) |

| Exit code | Is |
|---|---|
| 0 | it may go in |
| 1 | a check is red, or a program has errors |
| 2 | the command line is wrong |
| 3 | the checks pass, and something is weaker that no commit says a word of: a person has to |

A program at the base that does not check, for an error or for a stricter toolchain, cannot be compared: that is one thing more to say a word of, `Weakens: all: <why>`.

### A check in plain words

Whoever approves a program need not read it. `story` tells a check as given, when, then: of a scenario its steps, of a law or a property that breaks the smallest run that breaks it.

```bash
spec-lang story invites.accepted_once
spec-lang story invites --markdown    # every check of a module, each with who calls what as a diagram
```

```text
Accepted once  (test invites.accepted_once)
  accept: "a wrong token and a missing invite give the same answer"
  revoke: "an admin takes back an invite nobody has used"
  Given    what "invited" ends with
      Given    the time is 0s
      And      admins is exactly boss
      And      invite i1 has email "ana@example.com" and token link
  When     ana accepts i1, with token link
  And      eve accepts i1, with token link
  Then     it is refused: gone
  When     boss revokes i1
  Then     it is refused: gone
  And      members is [i1: ana]
  It holds.
```

| Rule | Means |
|---|---|
| Nothing is made up | a word is a name of the program, a reason is its `@why`. The parameter `by` is who acts, unless the rule counts with it; without one it is `somebody`. A rule that a use of a kind or a type has acts on that: `somebody refills seats`. An id goes by what it is of, `user 1` for an `Id[User]`. An expression that has no plain words here is quoted as it is written |
| A scenario is told from its text | so a constant goes by its name, `ana` and not `2`. It is run too: the last line says how it ended, `<- here` marks the step that went wrong. The diagram is what the test expects |
| A counterexample is told from its run | what the world held, each call, what changed, and the time that passed before. What an event or a timer caused `runs by itself`. Where the run begins in a drawn world, it says that nobody looked whether calls lead there |
| One that holds is no proof | `It held in all 200 runs of up to 40 steps that were tried. That is no proof.` |

The exit code is 0 whether the check holds or not.

### The edges of a rule

Most mistakes are one off. `edges` finds, for each guard and branch of a `fn` or a rule, the last call for which it holds and the first for which it does not, and prints them as rows.

```bash
spec-lang edges shop.refund
```

```text
shop.refund  rule  ./shop.slg:8:1
  guard `no in orders`  ./shop.slg:6:8
    last that holds      refund(1, today: 0) -> ok  where orders = Map(1 -> Order(0, paid: false))
    first that does not  refund(2, today: 0) -> fail Unknown  where orders = Map(1 -> Order(0, paid: false))
  guard `today - orders[no].day <= 30`  ./shop.slg:7:8
    last that holds      refund(1, today: 30) -> ok  where orders = Map(1 -> Order(0, paid: false))
    first that does not  refund(1, today: 31) -> fail Expired  where orders = Map(1 -> Order(0, paid: false))
```

```slg
@given(orders -> Map(1 -> Order(0, paid: false)))
@cases(
  (1, today: 0) -> (),
  (2, today: 0) -> fail Unknown,
  (1, today: 30) -> (),
  (1, today: 31) -> fail Expired,
)
test refund_at_its_edges(no: 1..=9, today: 0..=2000) = {
  refund(no, today: today);
}
```

| Rule | Means |
|---|---|
| The rows say what it does, not what it should | read each answer before pasting: a table of a wrong rule pins the mistake |
| An edge is found, not computed | a call on one side, from an example or drawn, is moved by one of its numbers until the choice goes the other way, then halved to where the two are one step apart: one, a cent of an amount in dollars, the last digit of a decimal, a nanosecond of a time. So a guard that calls a `fn` has its edge too |
| Without a number to move | so it is with a `Float`, and with a decimal nobody rounded: the two sides are `holds` and `does not`, one call each, made as small as it gets. `no call found` says that no question reached that side |
| What is asked | the calls of the examples, then `--runs` drawn ones, half of them in a drawn world that no law rules out. A rule that reads the clock is called at the beginning or at a time near one that the program names; the time is moved like any other number, and its row stands under `@given(clock.at(20min))`. A handler answers as it does unasked |
| `a and b`, `a or b`, `a < b < c` | each part is shown by itself, a call for which it holds and one for which it does not; one that no call asked says `no call found`. A comparison that no branch asks is shown too, unless it goes both ways in every call, as in a loop |
| A `fn` gets rows for its own `@cases`, without those it has; a rule gets a test for each world | the world is as small as it gets, and one no law rules out. A `@given` sets the states of its own module only: a call that needs another's is shown and not in the table |

### What nobody has said

A mistake that no check notices is a question that nobody has answered. `ask` makes the small mistakes of `--mutate`, finds for each that stays unnoticed the smallest input on which it shows, and asks a person whether what the program does there today is right.

```bash
spec-lang ask seats.remove
```

```text
1. who may: m.remove
   given  seat 1 is member
   when   user 1 removes user 1
   today  it is refused: not found. Is that right?
   yes    add to m
            @given(seats -> Map(1 -> Member))
            test remove_fails_not_found = {
              remove(1, user: 1) -> fail NotFound;
            }
   no     it goes through, without `owns(by)`: m.slg:5:8
```

| Rule | Means |
|---|---|
| Nothing is asked that was not run | the check for yes passes on the program and fails on the changed one, the check for no the other way round. The question is the [story](#a-check-in-plain-words) of the first, so its words are names of the program and values that were there. A change that shows in no way a test can say is counted, not asked |
| No secret is shown | what shows only with a `@pii` or a `@secret` value is named without it, behind the questions and in their order: the rule, how it ends today and how otherwise, the change, what a check has to look at and which values are private. Whoever knows the program writes that check. A private field or argument that has its default hides nothing, for the text of the program says what it is, and the question leaves it out |
| An answer is an edit | yes is a row or a test that is green now; no is a test that is red until the program does the other. With `--json` both are requests that `spec-lang edit -` takes, and so is `mend`, the change with which no is green. Nothing is written by `ask` |
| Asked once | a change that the answer to an earlier question would notice is no question of its own: `settles` counts them. What a check answers is not asked again |
| What a wrong answer costs says the order | who may (a guard that names `by`, `@access`, the `by:` of an `@edge`, or a `fn` one of them calls), money, what is kept, what is sent, any other answer; last, which of two refusals somebody gets |
| Ten at a time | what can cost most is tried first, 40 changes at once, until ten questions are found that nothing untried can go before. The last line says how many changes were tried and how many wait |
| Of a `fn` | first the rules that come to it are asked, up to four, for that is what somebody does; then the `fn` itself |
| A program with a red check | has another question to answer first: `ask` names the check and stops |

It is a search, as `diff` is: `answer alike as far as was looked` may mean the same or hide a difference. Only small changes are tried, so a rule that is missing altogether is no question here.

### A body for a hole

Types, `@cases` and laws come first, and often they leave little to write. `fill` looks for the short bodies that pass every check. No model is asked, and nothing is written unless somebody says which.

```slg
@cases((3, 5) -> 5)
fn top(a: Int, b: Int) -> Int = ?top;
```

```bash
spec-lang fill top
```

```text
?top: Int in shop.top  shop.slg:2:33
  locals   a: Int, b: Int

1. b
   1 check passes: 1 example
2. b.abs()
   1 check passes: 1 example
3. a.max(b)
   1 check passes: 1 example
4. b.max(0)
   1 check passes: 1 example
5. b.max(1)
   1 check passes: 1 example

what is meant? shop.top
   where  a is 0
   where  b is -1
   top is -1: that is 1; add to the `@cases` of shop.top
            (0, b: -1) -> -1
   top is 1: that is 2 and 5; add to the `@cases` of shop.top
            (0, b: -1) -> 1
   top is 0: that is 3 and 4; add to the `@cases` of shop.top
            (0, b: -1) -> 0

what is meant? shop.top
   where  a is 0
   where  b is 0
   top is 0: that is 1, 2, 3 and 4; add to the `@cases` of shop.top
            (0, b: 0) -> 0
   top is 1: that is 5; add to the `@cases` of shop.top
            (0, b: 0) -> 1

what is meant? shop.top
   where  a is 1
   where  b is 0
   top is 1: that is 3 and 5; add to the `@cases` of shop.top
            (1, b: 0) -> 1
   top is 0: that is 1, 2 and 4; add to the `@cases` of shop.top
            (1, b: 0) -> 0

every body of up to 3 words was looked at, 60 that give something else, in 8,181 steps; 3 more pass and answer like one of these as far as was looked
to take one: spec-lang fill top --write 1
```

`--write 1` puts the first one there, as an edit by name. A row that answers a question leaves fewer bodies, so the next `fill` asks something else, or nothing.

| Rule | Means |
|---|---|
| What is made | every term of the hole's type from the names in scope, the operations and members of the core library, the program's own `fn`s, and the numbers and texts that it names; the lightest first, a name, a number and an operation each weighing one. Of those that give the same wherever a check comes to the hole, and in some drawn calls, one is kept |
| What is put together | `if`, `and`, `or` and `match`, from terms that are right for a part of the examples; a record from its fields, a sum or a product from its terms and a text from the values it shows, each looked for by itself. One `sum`, `filter`, `map`, `any` or `all` over a list, with a function of its item |
| What a row says | is held against the terms at once, and so is what the steps of a test say of the condition of a `@guard`: a call that goes through wants it true, one that is refused with its error wants it false, one that an earlier clause refuses says nothing. What only a test, a property or a law says is asked by running it with the body in the hole's place, a tenth of the samples first and all of them for what is shown. A body that is refused can bring a run further than any before it: what is found there is an example from then on |
| `no check looks at it` | the body has the right type, and nothing says more |
| Another hole, or a `foreign` body | a check that comes to one says nothing, and is not among those that pass. So the holes of a program are filled one after the other, in any order |
| `it has a value in it that only an example names` | it may have learned the example by heart. A body that reads nothing and is the answer of the only row comes last |
| Two that differ are a question | the smallest input on which they do, and a row for each answer, made and tried as [`ask`](#what-nobody-has-said) does it. What answers like a shorter one as far as was looked is counted and not shown |
| It gives up | after `--budget` steps of the search, not after a time, so the answer is the same on every machine and for every `--jobs`; or when eight bodies passed the rows and each failed another check, for then a row more says more than going on. The whole checks of the bodies that passed the rows are counted apart: when they took ten times the budget together no other body is looked at. It says how far it looked, and shows the body that came nearest with the check that it fails |

How often it finds what somebody wrote was tried on the [corpus](corpus/README.md), the proofs of concept and [the examples](../docs/idea/24-examples.md): the body of every `fn` with `@cases`, and the condition of every `@guard` of a rule that a test or a law comes to, is cut out, `fill` looks for one with its usual budget, and `diff` compares what it offers with what was there. On 2026-12-24, on a runner of CI, built as the gate builds it and four searches beside each other, the whole of `fill` timed with its questions:

| Cut out of | How many | The first one offered does the same | Another one offered does | Something else passes | Nothing passes | Half of them took at most | Nine of ten at most |
|---|---|---|---|---|---|---|---|
| `fn`s of the corpus | 362 | 146 | 18 | 101 | 97 | 1.1 s | 3.7 s |
| `fn`s of the proofs of concept | 82 | 5 | 0 | 7 | 70 | 1.5 s | 3.8 s |
| `fn`s of the examples | 1 | 0 | 0 | 0 | 1 | 2.8 s | 2.8 s |
| guards of the corpus | 218 | 68 | 19 | 70 | 61 | 2.7 s | 5.9 s |
| guards of the proofs of concept | 33 | 9 | 1 | 19 | 4 | 5.7 s | 11.8 s |
| guards of the examples | 20 | 1 | 0 | 9 | 10 | 2.5 s | 4.4 s |

So it writes the small helpers and not yet the program: of what the corpus tries one form at a time it finds 164 of 362, of the bodies of real programs 5 of 82, `"{letters(at.col)}{at.row}"` and `n * (wood.b + 4)` among them. Of the 70 where nothing passes 43 have a `let`, a loop or a call of themselves, which it does not write; 27 are one expression that it does not come to within the budget. Where the first body is the one that was cut, it took 0.8 s and 300,550 steps in half the cases, and 2.5 s and 435,564 steps for a guard. For one version of a program the steps are the same on every machine and the seconds are not: a count an hour before took about two thirds of these.

Where something else passes the program says too little. For a `fn` there was a question too 92 of 108 times, for a guard 58 of 98. **The other 56 times nothing was asked, and what was offered was not what was cut**: then only a reader can tell. `is_tag(t.take(2))` passes for `todo.model.is_title`, and `(n - (t - n).abs()).abs()` for `hop.geom.triangle`, which is right from `-n` to `3 * n` and wrong beyond.

Guards are where it shows most. For 44 of those 98 `true` or `false` passes: no check notices that the clause is gone, or that it refuses every call. `false` passes for `buy` of the example `seats`, where no test buys a seat. `true` does for ten guards of the proofs of concept: `edit`, `undo`, `redo`, `bring` and `bring_again` of `together.room`, `together.page.pointed`, `shop.place`, `sheet.book.redo`, and `begin` and `step` in a test of `chess`.

Not in the table: five functions of a type parameter, for which `fill` refuses to look; four guards that bind a name for what stands behind them; eight in modules made from one text, where one hole is several; the example `webhooks`, which does not check by itself; and `app-store`, where a rule nests a value as deep as it is told and to compare two programs takes minutes. A body counts as the same when `diff` finds no difference in 200 drawn calls.

`crates/verbs/tests/fill_again.rs` prints the list with `FILL_EVERY=1 FILL_ALL=1`; the gate tries one of nineteen from the corpus and two of the proofs of concept, and fails when it finds fewer than 45 of a hundred again or needs more than a million and a half steps for each on the average.

### What was always so

A law is worth most where nobody thought of it. `laws` reads the types of the states and functions, makes every law that has one of the forms below, and drops each that a trace or a draw makes false. It then holds what is left against small mistakes, and asks a person of the five that catch most whether that is meant. No model is in it, and nothing is written unasked.

<!-- quote src/crates/cli/quoted/balance.slg "type Person" "}" -->
```slg
type Person = Ana | Bob;

state balance: Map[Person, Int] = Map(Ana -> 10, Bob -> 5);

rule transfer(from: Person, to: Person, amount: 1..=20) = {
  balance[from] = balance[from] - amount;
  balance[to] = balance[to] + amount;
}
```

`spec-lang laws balance.slg` says:

<!-- quote src/crates/cli/quoted/laws.txt "1. The sum" "a law that is written may be shown for every run: spec-lang prove balance.slg balance.balance_is_conserved" -->
```text
1. The sum of balance never changes.
     law balance_is_conserved(t: Trace[balance]) =
       t.steps.all(s => s.after.balance.values.sum() == s.before.balance.values.sum());
   tried    sampled(17300 traces of up to 200 steps, 8650 from lawful worlds), lists, sets and maps of up to 2 items: it held there, which is no proof; of larger ones nothing is known
   catches  4 of the small mistakes that were tried, 4 of them noticed by nothing else
   as       without `balance[from] = balance[from] - amount;`: balance.slg:6:3; no check of the program notices it
              start    balance.balance = Map(Ana -> 10, Bob -> 5)
              reached  the initial world
              call 1   balance.transfer(Bob, to: Bob, amount: 1);   <- broke here
              changed  balance.balance[Bob]: 5 -> 6
   Is this meant?
   yes      spec-lang laws balance.slg --write 1
   no       add to balance
              test balance_is_conserved_may_fail = {
                // the trace starts here
                let before_balance = balance;
                transfer(Bob, to: Bob, amount: 1);
                assert not (balance.values.sum() == before_balance.values.sum());
              }

15 guesses, 4 never false, 3 would catch no small mistake. 4 small mistakes tried
a law that is written may be shown for every run: spec-lang prove balance.slg balance.balance_is_conserved
```

With `--write 1` it stands in the file, and `prove` then shows it for every run there is.

| Form | The law says |
|---|---|
| A sum | what a list or a map adds up to, or two or three such numbers together, never changes; or a call changes it by what an argument says |
| An end | an entry in one of its variants stays as it is, or becomes one other and nothing else; where one of several with the same owner is in such a way, one always is |
| One way | a number never falls, or never rises; nothing is taken away; a list is only ever added to; a field never changes; a call changes no other entry than the one that it names |
| Two states agree | what stands in one is a key of the other, whose entry is in such a way; both have the same keys; an entry says itself under which key it is; one place is in such a way exactly when another is, or only then |
| A limit | a number is never below 0, nor above a constant or another number; no more entries with one owner than a constant, or a field of the owner, says; no two entries have the same in a field |
| A function | done twice it gives what it gives once, or what it was given; another function gives back what it was given; it gives the same whichever argument comes first, in whatever order the items of a list come; of one item it gives that item, of two what a function of two gives; it is never more than an argument, and more never makes it less |

| Rule | Means |
|---|---|
| A law that held may be false | `sampled(n)` counts the traces or draws, and the offer says how long the longest text and list among them were: of larger ones nothing is known. Every offer says that it is no proof. `spec-lang prove <law>` may show it for every run, once it is written |
| It is tried harder than `test` tries it | alone in the program: first the check that `test` would run; then five more of a trace or twenty more of values, each with another seed and with every text, list and whole number of an argument doubled up to five times, up to 4,096 characters and 512 items; then traces five times as long; then 16,000 short ones, for what is false of one step is false in a world that is rare, and each trace begins in another. Where the program is slow it is fewer of them, and the offer says how many |
| Nobody was there, so nobody knows | a law that held, though no run came to a branch, an arm or the body behind a guard that it leans on, is not offered: `not offered: a guess that held, though ... was never true`, with the place. Nor is one that was hardly asked: the order does not matter to a function that says no of whatever is drawn. And where something else stops a run, a claim of a type or a `@pre`, that says nothing for the law and nothing against it: `though ... stopped a run with E-CLAIM` |
| A law that catches nothing teaches nothing | the mistakes are those of `--mutate`, in what the law speaks of first. Out is a law that none of them breaks, and one that breaks only where a law of the program breaks too. What catches most that no check notices comes first, then what catches most, then what speaks of a state or a function that no offer above speaks of; of two alike the plainer |
| At most five | the last line counts the rest: guesses, those never false, and why they are not shown |
| An answer is an edit | yes is the law, and `--write <n>` puts it in, with `--why <text>` as its `@why`. No is a test of a case in which the law does not hold: green on the mistake, red until the program does so. With `--json` both are requests that `spec-lang edit -` takes |
| The first one soon | each offer is written when it stands, the best first. The answer is a function of the program and the seed, whatever `--jobs` says: it stops trying mistakes after a number of steps, not of seconds, one mistake of each rule and function before a second of any, and says how many wait |
| A program with a red check | has another question to answer first: `laws` names the check and stops |

How often it finds what somebody wrote was tried on the programs that are there: [`play/examples`](../play/examples), [the examples](../docs/idea/24-examples.md), the [designs](../docs/pocs/README.md), their twins `p01` to `p05` in [the corpus](corpus/README.md) and the proofs of concept, 35 programs with 110 laws. All laws of one program at a time were taken out, and `laws` was asked with its usual seed. On 2026-12-24, on a runner of CI with four cores and nothing else to do, built as the gate builds it:

| Laws were taken out of | Laws | Offered again | Offers | The first after | The last after |
|---|---|---|---|---|---|
| `seats`, examples | 2 | `sold_is_final`, `vip_never_pays_more` | 3 | 0.6 s | 0.7 s |
| `leader-lease`, examples | 2 | `it_ends_after_it_began` | 2 | 0.6 s | 1.1 s |
| the design of seat limits, and `p01` | 2, 2 | `never_over`, `always_owned`, both times | 3, 3 | 1.1 s, 1.0 s | 2.3 s, 2.1 s |
| the design of the ledger, and `p02` | 2, 4 | `conserved`, both times; `opened_is_written_down` | 1, 3 | 0.9 s, 1.1 s | 0.9 s, 2.6 s |
| the design of the task lifecycle, and `p04` | 4, 5 | `one_live_task_per_box`, both times; nearly `ended_holds_nothing`, both times | 4, 4 | 3.0 s, 3.7 s | 7.1 s, 7.0 s |
| `feature-flag`, `shopping-cart`, examples | 1, 1 | nearly `who_has_it_keeps_it`; nearly `every_piece_is_somewhere` | 1, 1 | 1.1 s, 0.8 s | 1.1 s, 0.8 s |
| `seats`, playground | 2 | `sold_is_final` | 1 | 0.8 s | 0.8 s |
| the todo app | 7 | `next_only_grows` | 1 | 2.2 s | 6.0 s |
| the sheet, the platformer, the consensus, `together`, the shop | 4, 12, 6, 14, 3 | none | 5, 5, 4, 5, 3 | 5.0 s, 2.9 s, 3.7 s, 11.2 s, 6.2 s | 7.2 s, 5.4 s, 4.5 s, 14.5 s, 15.5 s |
| chess; `booking-calendar`, `game-movement`, `todo`; the ledger of the playground; the elevator, its design and `p05` | 1; 1, 1, 0; 1; 2, 3 | none | 2; 1, 1, 1; 1; 1, 1 | 7.2 s; 1.7 s, 0.7 s, 2.6 s; 0.6 s; 0.1 s, 0.1 s | the same, or 0.1 s more |
| the other eleven | 28 | none | 0 | | 3.7 s at most |

Runners differ: on another one it took up to twice as long, and offered the same.

| Of the 110 laws | |
|---|---|
| 14 are offered again | the same law, or one that it follows from |
| 4 are nearly offered | an entry stays so for as long as it is there, where the law said too that it stays there; all pieces together, where the law said each kind by itself |
| 11 held and are not offered | no small mistake that was tried breaks them, or it stops the program before they are asked |
| 1 is hardly ever asked | what the shop is paid leaves a card: among drawn calls one in a thousand traces pays, for it has to name an open order of the one who asks |
| 3 fall with the other laws | without what the platformer says of its worlds a drawn one begins beyond the edge and `step` stops: these laws alone are red there too |
| 2 are said already | `@uses(tasks[no].write)` lets a rule touch no other task, and a refused call changes nothing |
| 1 is false | in the ledger of the playground whoever pays themselves makes money, and the law is there to show it |
| 74 have no form here | what a function of the program makes of a state, what steps far apart have to do with each other, what is so within a time |

The 57 offers were read one by one, and each was written into its program and asked of 8,000 traces or 20,000 draws with three other seeds. None was false. The first time, after 1,300 traces, two were: that the `since` of what a node was told never rises, whatever `renew` does, is so of every world that calls lead to, and not of every one that a trace may begin in. That is why the short traces are there. 9 of the 57 are true and say little, as that `promote` changes no number of seats. Among the rest is what nobody had written: that `total` of two numbers is their sum, that reading gives back what was written, that the owner of a task is a user, that nothing takes back the speed of a fall, not even the ground, which `game-movement` does not say.

And twelve programs were written of each of which one law is false that has a form here: for a few arguments among tens of thousands, or of a list, a set or a text past a size between 64 and 900. The first hundred traces or draws do not show it. None of the twelve laws is offered, and each is as soon as what makes it false is taken out (`crates/verbs/tests/laws.rs`).

### The same error again

A [session](#editing) counts how many edits in a row ended with one error: the same code, declaration and place, and a counterexample that calls the same rules. Another counterexample is progress and starts the count again.

| Time | The diagnostic of a red check has also |
|---|---|
| 2 | `whole`: the declaration with the first of the `fixes` made |
| 3 | `steps`: the run that fails, line by line: each call with what it was given and gave, in it what each statement bound, wrote or decided, 200 lines at most. Without a fix, a note with the smallest expression for which a constant makes the check pass: there, or in what it is made of, is the wrong value |
| 4 | a note to stop and ask whoever says what the check is to hold, with the handle of the run |

### A member that does not exist

`xs.length()`, `t.strip()`: when this is the one mistake of a program, `test` and `edit` put each member of the type in its place, with the arguments as they stand and, where there are none, with and without the parentheses. What does not check is out. Of the rest those are offered with which the `@cases` rows and tests that reach the declaration pass: one is an edit, several are options, none is said to be none. Without such a check the types alone speak, and the message says that nothing says which. With a second mistake the edit goes by spelling. The checks have a million evaluation steps for each member, and a run a hundred thousand.

What a library has as a function is offered too, with the `use` that brings it: `t.ends_with("?")` becomes `text.ends_with(t, end: "?")`. The functions are those the libraries' `contract.slg` declare, and one is offered when the program checks with it (`crates/verbs/src/repair/call.rs`).

`m[k]`, `xs[i]` and `xs.first` where an `Option` is wanted are answered with the member that gives one: `m.get(k)`, `xs.get(i)`, `xs.find(p)`.

### A word that is not of this language, or not here

`def`, `String`, `null`, `!done`, `{}` for an empty map: what other languages call it is answered with what it is here, as an edit where one word stands for the other. One table has these words, [`elsewhere.rs`](crates/diag/src/elsewhere.rs), for the compiler and for `explain`. A name that a used module or a library almost has is offered by its spelling. A word of a library that no `use` of the module names, `out.line` or `@bin`, comes with the line that brings it: each library is put in, and those with which the error is gone are offered (`crates/verbs/tests/offered.rs` makes every edit of every golden program and looks whether the error is gone). The name of a module is for others: `locker.put()` inside `locker` is told that a name stands alone there, with the edit.

## What a call does: `run` and `repl`

`spec-lang run <name> [<argument>]...` calls a rule or a `fn`, or asks for a state or a constant, in the interpreter: nothing is built. An argument is written as a shell has it: a text without quotes, a variant by its name or in small letters, as a printed app reads it; anything else as in the source. `spec-lang run <app> <command> ...` goes by the commands of a `cli` app. A single word that is no name is statements of a test: `'buy(Ana); buy(Bob) -> 1; cards'`.

Each statement is shown with its answer, the entries of the states it changed, and what the pretend of a handler was told (`out.sent: "Ana has 1"`). A refusal is an answer, and what stands behind it runs. It begins at the initial world, or `@given` of nothing, every time, and nothing is kept: a look at the program, no way to put it to work ([decision 006](../docs/decisions/006-interpreter-first-in-rust.md)).

`spec-lang repl` takes the same line after line, each behind those before it, and reads the program anew for each. `:undo` takes the last back, `:test` prints the lines as a test, `:again` tries all once more. A line with a mistake is not kept.

## `retrace`: the calls of an app, made again

`test` tries calls that nobody made yet. `spec-lang retrace <log>` makes those that somebody made: it reads what an app wrote down, makes each call in the interpreter, from the same store and at the same time, and says where the app replied something else than the program does, and which law the calls break.

```text
line 6: take("Ann", by: 3)
  app    2
  here   1
  test   add to bank
         test take_works = {
           open("Ann");
           put("Ann", by: 4);
           take("Ann", by: 3) -> 1;
         }
```

A log is a file of JSON lines, one for each call, in the order in which the store saw them. Values are written as [the store](../libs/cli/real/README.md#the-store) has them.

| Key | Holds |
|---|---|
| `rule` | the whole name of the rule that was called: `"todo.board.add"` |
| `args` | its arguments, an object by the names of the parameters. One that was left out, for it has a default, is not in it |
| `ok`, or `fails` | what it replied, `null` for nothing; or the name of the error it failed with, `"NotFound"` |
| `at` | the `now()` of the call, as the store writes a `Time`. Absent where the program reads no clock |
| `from` | the hash of the store that the call read: FNV-1a, 64 bits, over its bytes, as 16 digits; `"cbf29ce484222325"`, that of no bytes, where there was no file. May be absent, and is where a state is hidden: a short value could be tried until the hash is right |
| `hidden` | the names of the parameters whose arguments are not shown, for they are `@pii` or `@secret`, and `"reply"` where the reply is. May be absent |
| `world` | on a line without a `rule`: the store before the next call, or `null` where a state in it is hidden. The first line is one, also where there was no file yet |

| Rule | Means |
|---|---|
| The program is right | the interpreter is what the source means, so a reply that differs is a mistake of a printer or a runtime, or the app was built from another source. The `test` says what the program does, with as few of the calls before it as lead there. It has been run; there is one for the first such call of each rule |
| A law is asked of the calls as they were | of up to 100 that follow each other, each such piece half over the next. Shown are the fewest that break it, with the values they had, and the calls before them that lead there, where the log begins with an empty store and at most 100 calls do; `line` is the call after which it was false. A law that compares two runs, one with a `@given` and one without a trace is not asked, and counted |
| What cannot be followed is said | at an argument that is hidden, a store that is not the one the program has, a call at which the program stops, the calls end, up to the next line with a `world`, or with a `from` that is the hash of the store the program has: what was not made has changed nothing. The reply says at which line, why, and how many calls were not made. Where a store has a state with a label no line ever says what is in it, so its log is followed from a new store on, up to the first call with something hidden, and no further |
| A line without an end is left out | the app was stopped while it wrote it, or writes it still |

| Exit code | Is |
|---|---|
| 0 | every call was made again, every reply is the program's, no law is broken |
| 1 | a reply differs, a law is broken, or the program has errors |
| 3 | nothing is wrong in the calls that were made again, and some were not |

A printed app of `cli` [writes such a log](../libs/cli/README.md#a-log-of-its-calls) where the variable `<BIN>_LOG` says, if it has a store, no server, and nothing in it waits, reads the clock or draws. Whoever writes a log in another way may have calls with an `at`. A program that draws (`Id.fresh()`, `random.int(..)`) gives other values here than it gave there, so its calls are followed up to the first store that shows one.

## `explain` and the lessons

`spec-lang explain` lists what there is: the ten lessons of [`docs/learn/`](../docs/learn/README.md), the words of the language, the libraries and the codes.

| It is asked | It gives |
|---|---|
| `7`, `language` | a lesson, or all ten in one go, which is what a model reads first; `--write` puts the programs of a lesson into the current directory |
| `E-NAME-PRIVATE`, `E-NAME-PRIVATE/<case>` | what people mostly meet the code by, in a sentence, the program that shows it (the case `usual` of [`golden/`](golden/README.md), else the shortest), what the toolchain says of it now, a right one from [`lessons.md`](crates/diag/lessons.md), and what else gets the code |
| `law`, `@guard`, `..=` | a program that uses the word, from [`words.md`](crates/diag/words.md), the lines of the card about it, and the lessons that have it. Every core note of the card has a page (`crates/diag/tests/lessons.rs`). A form this toolchain refuses is said to be missing |
| `errors` | a library: what its first comment says, and its words, each with its `@why` |
| `class`, `try`, `deadline`, `toLowerCase` | a word of another language: what it is here, and the page of that |
| `error`, `@status`, `cli.out`, `slice` | a word of a library: its `@why`, its declaration without what is behind it, the smallest program that uses it, and the `use` that brings it. A word that two libraries have is answered for both. For the shape of an app, `http.Http`, it is a whole program with such an app |

Of a library nothing is written down for this: its `vocab.slg` and `contract.slg` are read, and its suite in `tests/` for the program. So a library in the `libs/` of a project is explained like one of the toolchain.

The answers are made by checking the programs when they are asked for, so none can be out of date: `crates/cli/tests/explain.rs` asks for each code, each word and each word of every library, `crates/cli/tests/learn.rs` runs each lesson against its marks. The tool `explain` of `spec-lang mcp` takes the same topics.

## `doctor`

`spec-lang doctor` asks each compiler that printed code is built with for its version, and for Rust the linker too, and says whether the apps of the project can be built on this machine: exit 1 when not. One that gives no answer in 20 s is `silent`, as `cargo` where rustup waits for the network. Printed apps run on Linux and macOS; on Windows it says so, and `test`, `view`, `edit` and `run` work there.

## `bench`

`spec-lang bench <project>` times the checks of a program in the interpreter and in each printed language, in one table: what was left to build, what a run takes, and which part of the interpreter's time that is. Each side runs all checks with one seed, one after another in one process, in turn with the others; the numbers are processor seconds as `times` of bash counts them, the median of `--times` runs. A side that answers any check otherwise than the interpreter, digest included, has no time and the exit code is 1; one that the printer refuses, or whose compiler is not here, is said to be `not run`. A program with a check that does not pass is not compared.

## `spec-lang parse` and `spec-lang fmt`

Every command reports every syntax error of a file: after one the parser goes on at the next declaration, statement or arm. An error carries an edit only when the file reads without that error once the edit is made. Nesting stops at 1,000 levels with an error, never an abort.

`fmt` writes the one layout and changes nothing else: same tokens, same comments, same order. In a `.md` file it touches the `slg` fences alone, and only when the file is named: of a folder it checks them with `--check`, for prose may lay out its own examples.

| Choice | Is |
|---|---|
| a declaration's block | always opens over lines, one statement each |
| past 100 columns | one item per line: `@cases` rows, arguments, `and` operands; short list literals and `@uses` fill lines |
| a trailing comma | keeps a list vertical |
| notes and `use` lines | stay in the order written |
| a text longer than the line | stays whole |

## Stages of `spec-lang test`

| Stage | Does | Fails on | Codes |
|---|---|---|---|
| parse | the grammar of `docs/idea/25-grammar.md`, exactly | text not in the grammar | `E-PARSE*`, `E-LOAD` |
| check | modules by path, `use` (no cycles), every name resolved, another module's names `pub` (tests and states excepted), every note known and in its place, `@guard` clauses are `cond else Error`, a rule that a trigger or an app opens to the outside and that takes `by` says in `@access` who may call it, a clause of which only reads, every move of a `flow` that a rule writes out has an `@edge`, call and `@cases` arity, state written only by its own module's rules, `@given` setting only its own module's state, a core free name not called where a local has taken it, every expression, pattern and place of the type its place needs ([Types](#types)), a written `@uses` covers the effects inferred from the body (transitively), also of a private rule and when it lists nothing, and where it names entries of a state every write is seen to go to one of them, or is asked when it runs ([011](../docs/decisions/011-writes-name-their-entries.md)), and names only effects there are; a `pub` rule with an effect and a `pub fn` with a world effect write one, a `fn` never writes the world, a `foreign` declaration states only effects a loaded library declares, a library note or trigger has arguments of the types its library declares, an app with a library's shape names a declaration of the right kind for each parameter and the trigger the shape asks for, defaults and constants of their declared types, a `@pii` or `@secret` value goes only where its label is written, what is made of a row with `@tenant` goes only to whoever the row is of, no alias, constant or type that needs itself, no `match` arm that never runs. A mistake in a body, or a type in a signature that nobody knows, ends neither that body nor the stage: what does not follow from it is said in the same run | any error; the pipeline stops | `E-NAME-*`, `E-DECL-CYCLE`, `E-MATCH-DEAD`, `E-NOTE-*`, `E-TYPE-*`, `E-LIB-FORM`, `E-STATE-FOREIGN`, `E-EFFECT-*`, `E-LABEL-FLOW`, `E-APP-TRIGGER`, `E-GUARD-FORM`, `E-ACCESS-*`, `E-FLOW-*`, `E-UNSUPPORTED` |
| lint | `pub` rule without `@why`, unused `use` and private declarations, a `let`, a `var`, a name in a pattern or a parameter nothing reads, a condition or a loop that decides nothing, two arguments of one type without names, a test with no `assert` and no `->`, an `@uses` effect the body never has or could name by its entries, a law whose trace names rules that write none of the states it reads | only with `--deny warnings` | `W-LINT-*` |
| test | every `@cases` row, scenario, property and law | any failure; a check blocked by a `foreign` body is listed, not failed | `F-*`, `B-FOREIGN`, `E-CLAIM`, `E-RUNTIME`, `E-OPEN`, `E-GEN` |

Every code is in [`crates/diag/codes.md`](crates/diag/codes.md) with what it enforces; a unit test fails if code uses one that is not registered.

## Libraries

`use cli;` that names no module of the project loads the library `cli`: the first `cli/vocab.slg` or `cli/contract.slg` found in the `libs/` directories beside the project and above it (nearest first), then in each directory of `SPEC_LANG_LIBS` (separated like `PATH`), then in the toolchain itself: `crates/ir/build.rs` puts the files `use` reads into the binary, `crates/emit/build.rs` the runtimes a printed project gets. `test` and `build` say so when a library comes from a directory and the toolchain has another of that name: "`cli` comes from ../libs/cli, not from this toolchain". `../libs/README.md` has the layout. `crates/ir/src/lower/library/` reads it:

| File | Becomes |
|---|---|
| `vocab.slg` | `Module.words`: `notes` (`NoteSig`: where it may stand, typed parameters with defaults, its meaning; a trigger has `@allows(on)`), `handlers` (name, effect labels, operations with kind `rule`/`fn`/`task`/`test`, their parameters and `@uses`, triggers), `decls` (the types and functions these are made of), `app` (a shape); `use lib.handler;` offers another library's handler |
| `contract.slg` | the module `<name>` (`Module.library` set), when it declares anything; its own `use` loads its libraries |
| `pretend.slg` | `words.pretends`, tabled in `Program.pretends`: what each is told, its state with start values, one arm per operation, lowered like any body |

A module of the project declares notes, triggers, handlers and pretends too. There is one mechanism: the declarations of both go through `lower/decl/note.rs` and `lower/decl/handler.rs`, and `Module.words` of either answers for whoever `use`s it (`lower/library/uses.rs`). A program's words are declarations of it as well (`Program::own`), a library's are not (`Program::is_word`).

Everything the check stage, lint and engine know about a word comes from that data: which notes exist and where (`lower/note/`), what stands in their parentheses (`lower/note/args.rs`, the one place that reads the text of a note, and `check/src/note_args.rs` for constants and their claims), app shapes (`lower/decl/app.rs`), which effects exist and who may use them (`effect_of`), effect inference (`check/src/effects.rs`: an operation has its declared `@uses`; a `foreign` declaration may state any label a loaded handler declares), and what a test runs (`engine/src/interp/effect.rs`, `run_effect`: the arm of the pretend that `Interp::install` put in force, over its state, which a rule called from outside commits or rolls back with the world). `grep -rnE '"(cli|game|raylib|tick|window|bin|store|screen|out)"|"[a-z]+\.(line|text|write|read)"|vocab::|GAME|OutLine|OutText|\.bin\b|\.store\b|\.window\b' crates/{syntax,ir,check,engine,testing,verbs,cli}/src` finds one line, the directory `out` the loader does not read. One place still names a library's note: a printer reads `bin` for the executable's name. `crates/view` draws every library effect as the one outside target `out` (`out.line`).

## For agents

One read of a diagnostic says where, what and what to do:

| Field | Example |
|---|---|
| `code`, `family` | `E-EFFECT-UNDECLARED`, stable; `E-TYPE`, the row of [the families](../docs/idea/07-agent-loop.md#codes) that holds it |
| `span` | `todo/board.slg:47:10-47:14`, start and end |
| `decl`, `at` | `todo.board.done`, `guard[1]` / `body.stmt[2]` / `case[0]` / `given[0]` |
| `expected`, `found` | in source terms: `@uses(n.write, log.write)`, `Title`, `2` |
| `saw` | of an `assert`, what made it false: [below](#what-a-red-assert-saw) |
| `edits` | span plus replacement text, when the fix is mechanical (a misspelt name, a missing `@why`) |
| `alternatives` | each possible fix when two exist (`E-OPEN`: `/` on `Int` floors or truncates) |
| `lesson` | the line of the card that applies and one minimal correct form; the first diagnostic of each code in a reply has it |
| `counterexample` | of a law: `start` and the calls that lead there, `trace`, the call it broke at, the state entries that call changed, `shrunk` from how many calls to how many, a `test` to paste or why there is none (`noTest`), and the handle `replay`, or `kept` that is false where a value in it is not shown |
| `fixes`, `refused`, `related`, `cost` | what was tried to mend it: [above](#what-mends-it) |
| `whole`, `steps` | what an error says when it comes [again](#the-same-error-again) |
| `notes` | the arguments that break a property, the run and its seed; of a program that stops in a trace of a law, the shortest calls found that stop it at the same place |

Human output is rustc-style with the source line and carets; an edit says what it replaces, and where only when that is not the line shown. `spec-lang view` lists what the program declares, a line each, `spec-lang view <module>` what a module does. `spec-lang view <decl>` prints a declaration, what it names, what names it, and every case, test and law that reaches it; it runs none of them. `view --as pseudo|diagram` forwards to `crates/view`.

### What a red assert saw

The values are those the condition was judged on: nothing is evaluated a second time. An `==` that is the whole condition has `expected` and `found`; everything else is in `saw`, a list:

| The condition | An entry | In text |
|---|---|---|
| `n < 2`, or a link of `0 < n < 2` | `left`, `sign`, `right` | `found 2 < 2` |
| `tasks.all(it.title.size > 0)`; under a `not` also `any` | `item`, where it stopped, and `holds`, what the function said of it | `false for Task(2, title: "")` |
| `found.is(Some(_))` | `value`, what it looked at | `found none` |
| `a and b`, `a or b`, `a implies b`, `not a` | the entries of the operands that decided, each with its text in `part` | `n > 5: 2 > 5` |
| anything else | `holds`, only for a part | `even(n + 1): false` |

A value of more than 200 characters is cut and says its size; of two that begin alike the cut begins shortly before they part. `expected` and `found` are whole. The printed programs say only that an `assert` is false: their code hands the runtime one Bool, and to say more it would have to be longer for every `assert`.

### What is not shown

A value with a label is the hole `?pii` or `?secret` wherever a value is said: in a report and its `--json`, a counterexample, the steps of a run, what `prove`, `diff`, `story`, `edges` and `run` say, the editor and the playground. `display::show` hides by the declaration: a field, a parameter, a state, a type. What an expression gives is hidden by `Labels`, which `spec_lang_types::labels` infers: `Interp::told(span, value)` asks it. `display::exact` says all of a value; only `"{x}"`, a digest and a seed are made of it. Where both sides of a check then read alike, the report says that they differ in what is not shown.

A counterexample with such a value is written into no file, so it has no handle for `--replay`, and the report says so where the handle would stand. The next run finds it again by its seed. `crates/cli/tests/hidden.rs` runs every verb on programs that make labelled values only when they run, and looks for them in all that is said and kept.

A printed program that has a label anywhere says of a check that failed only its code. A claim that broke while it runs is named without the value, and an error that ends a command by its name.

A drawn value is told by its own place, so it must not repeat what another place hides: a draw takes again, or draws near, only values under no label that its place is not under (`crates/lir/README.md`, Generation).

### The reply

With `--json`, `test`, `run`, `prove`, `view`, `edit`, `build`, `bench`, `diff`, `land`, `retrace`, `story`, `edges`, `fill`, `ask` and `laws` answer with one JSON object on one line, whatever they find, and write nothing else to either output. It is a function of the program and the question, but for a build's `changed`, which counts the files that were not on disk as printed, and the times of `bench`: it does not depend on `--jobs`, nor on the system. A path has `/` between its parts on Windows too, in a message as in a reply, and a command takes it back as it stands; what somebody types there may have either sign. A usage error (exit 2) has no reply, only its message on standard error.

```json
{"verb": "test", "ok": false, "program": "g:ee86b7b640c8",
 "result": {"stage": "test",
            "settings": {"seed": 0, "runs": 100, "traces": 200, "steps": 40, "denyWarnings": false},
            "counts": {"passed": 1, "failed": 1, "blocked": 0},
            "cost": {"ran": 2, "cached": 0},
            "checks": [{"check": "main.positive case[0]", "kind": "case", "decl": "main.positive", "label": "(1) -> 1", "status": "pass", "evidence": "example"},
                       {"check": "main.positive case[1]", "kind": "case", "decl": "main.positive", "label": "(0) -> 0", "status": "fail", "evidence": "example", "diagnostic": 0}]},
 "diagnostics": [{"severity": "failure", "code": "F-CASE", "family": "E-CASE", "message": "the case gave fail Zero", "decl": "main.positive", "at": "case[1]"}]}
```

| Key | Is |
|---|---|
| `verb` | the command |
| `ok` | whether the exit code is 0 |
| `program` | the handle of the program's hash: it changes when a declaration or a library does, not with layout or comments; `null` when the texts are no program |
| `result` | what this verb says, below |
| `diagnostics` | every diagnostic, whole (the example leaves out keys). In a `test` that ran, lint warnings come first, then what the checks found. An error that several checks come to is there once, and its `related` names the other checks; a claim that is false (`F-`) is always its own |

| Answer | `result` |
|---|---|
| any verb, on a program with errors | `stage`: `parse` or `check`, the one the errors stop; of `diff` and `land` also the `side` that has them |
| `test` | `stage`: `test`; `settings`; `counts`; `checks`, in the order the text lists them; `cost`: how many checks were `ran` and `cached`. A check has its name (`check`), `kind`, `decl`, the row or the reason it stands for (`label`), `status` (`pass`, `fail`, `blocked`) and `evidence` in words; its `diagnostic` is a place in `diagnostics`, from 0, absent when it passed; `vacuous` is `true` when it [asked nothing](#a-check-that-asked-nothing), and `counts.vacuous` how many did; `earlier` is `true` when it failed on a case an earlier run found; a law's `traces` counts the traces `judged`, their `steps` and those from a `lawful` drawn world, and names the laws that narrow where a trace starts (`restsOn`) and those that left no drawn world (`closedBy`). It also has how many traces had something go wrong with a task (`faults`), `fair` when the law asks what comes after a trace, `given` when each starts in that world, and, of a law that compares two, `pairs` and in how many the left side of an `implies` was `met`; `pending`: the tasks that wait when a test ends, each `task` with the `step` that started it, which `try` comes next, when it is `due` and when the test had its `end`; `digest` is there with `--digests`; `cache` when results could not be kept or read: why it is `off`, how many were `damaged`, why one was `unwritten`; `notRead`: directories of the project left out for their names (`out`, `target`, `node_modules`); `ownLibraries`: each library that was taken from a directory though the toolchain has another of that name, by `name` and `from`; `says` when `--deny warnings` makes the run red: the last line of the text; `counts.notChosen` when names or `--since` left checks out, `counts.notRun` when `--fail-fast` did; `noLawRuns`: the rules [no law runs](#what-no-law-runs), and `seldomAccepted`: each `rule` that accepted few calls, in how many `traces` it was `accepted`; `alwaysAnswered`: each operation that was `asked` of a handler and answered one way in every trace of a law, with that `answer`, where it is one, and what a `@given` can say otherwise (`given`); `assumed` and `stated`: each `decl` with its `reason`, or the `claim` that nothing here measures; `settings.denyWarnings`. Asked for: `on`, the `target`, the `dir` of what was printed, how many checks are the `same`, the `check` that `diverges` with what is said `here` and `there`, and those that are `notTransferable`, or `why` it could not be compared; `mutants`, of `changes` to the program and of `denials` of what a check asks: how many were `tried` and `refused`, how many each check `noticed` or left `undecided`, and the `unnoticed`: `decl`, `at`, `op`, `was`, `is`, and the checks it was `seenBy`; `uncovered`, the `bodies`, `guards` and `branches` that no check comes to: `decl`, `what`, `at`, `text`, the side that is `missing`, and the `nearest` that a call came to it; `derivedOnly`, the refusals that only a drawn call came to |
| `test --find` | `find`: the question; `found`; the `run`, in the form of a `counterexample`, or how many `traces` of how many `steps` were tried; `notCalled`: rules that only a backend runs. A rule that only other rules call is called by them |
| `test --replay` | `replay`: the handle; `check`: the name of what it broke; `breaks`: whether it does still |
| `run` | `module`; `did`, of each statement: what `ran`, its `answer`, `why` where it was refused by an error with a sentence, and what it `changed` |
| `prove` | `counts`: how many claims are `proven`, `refuted`, `unknown`; `trusts`; `declarations`, each with its `name`, who can call it (`caller`: `user`, `code` or `module`), how many `runs` it was held against, how many facts none of them tried (`untried`), the pieces it did not look into (`notSeen`; beside `declarations`, those that are of none), and its `claims`: the name (`claim`), `kind`, whether the program has `promised` it, where it is (`at`), `level`, how many runs `reached` it, the steps of its `certificate`, `neverReached` when no run comes there, `why` it is not known, and the `run` that breaks it: `call`, `world`, `says`, and `own`, how many calls of the program's tests get past the claim; `refused`, the error of a write that an `@access` may refuse though the row is there; what it `rests` on, each `claim` with its `level`, `why`, and the `call` that breaks it; `untested`, the places of the facts that its proof needs and no run was held against; `laws`, each with its `name`, `at`, `level`, the `rules` whose steps were asked about, whether a proof was looked for (`looked`; without it a law may still be `bounded`), `why` it is not known, what `helps`, the `run` that breaks it (`calls`, whether the last one `fails`, `world`, `with`, whether the start was `reached`), what else writes what it speaks of (`beside`: `says`, and the `writers`, each with its `name` and what it `writes`), its `untested`, and its `trusts`; `ledger`: `written`, `unchanged`, or `null`; when written, `lost`: what the file said was proven and is not any more, each a `claim` and `why`, `mayBeNew` where the claim may not have stood there, and `unread`, why nobody can tell at all |
| `view <decl>` | `decl`, `kind`, `pub`, `at`, `handle` (of the source to the letter: the `base` of an edit), `why`, `source`, `foreign`, `names`, `namedBy`; `checks` that reach it: `check`, `kind`, and the `row` of a table. `why` and `foreign` are absent when the declaration has none |
| `view`, `view <module>` | `decls`, in the order written: `decl`, `kind`, `pub`, `form` (its label and its text up to the body, at most 80 characters and then ` ..`), `why` |
| `view --as ...` | `text`: the page, the diagram or the pseudocode |
| `edit` | `written`; `changed`: `decl`, `handle` and, when a part of it was changed, its whole `text`; `moved`: `from`, `to`; `removed`; `follow`: those that only call something by its new name; `taken`: when a sum has a new `variant`, each `arm` that takes it without naming it, with its `decl` and where it is; `checks`: how many were `affected`, `passed`, `failed`, `blocked`, the `red` ones each with its `diagnostic`, and what is known of the `others`. Refused: `current`, the texts that have to be read again, and `instead`, a request that does what this one meant. Stopped by an error: `stage` |
| `build` | `outputs`, one per project written: `app` or `tests`, `dir`, `files`, `changed`; of an app the command that `starts` it, the one by which it `serves`, where it listens, and its gate, `checks`; of one that keeps nothing the states that it `forgets` when it ends, with the note that would keep them, `keptBy`; `ownLibraries` as of `test`, also where only the runtime is another |
| `bench` | `checks`: how many; `settings`; `sides`, the interpreter first: `side`, `seconds`, the median of its `runs`, and what it took until it was `built`; or `not`, why it could not be, or `wrong`, what it answered otherwise |
| `diff` | `old`, `new`: `name` and `program` of each; `changed` and `through`, the declarations that say something else and those that only answer differently: `decl`, `kind`, `at`, `through` (what they lean on that changed), `shape` (fields, variants and parameters that are new, gone or taken to be renamed, and what it promises otherwise), `witnesses`, how many `runs` there were, how many were `silent` and `why`; `leaning`, how many others lean on a change and showed nothing; `renamed`, `added`, `gone`; `whole`: the `traces` and `steps` of whole programs. A witness: what it `asks` (`was`, where the old program writes that otherwise), the answers `old` and `new`, the `start` as in a counterexample, the `trace` of a law, what `differs` in the world after it, and with `--story` its `story`: `lines`, what happens `now`, what `was`, and the `test` for `edit`; `untold` counts those without one. On a program with errors `side` says which |
| `land` | `verdict`: `lands`, `weaker` or `red`; `says`: the last line of the text, which has what is left to look at; `base`: `name`, and `program`, `null` where there is none that checks; `weaker`, of each declaration `decl`, `kind`, `at`, whether it is `gone`, `what` is not as it was in words, the witnesses `passesNow` and `refusedNow` as in a `diff`, how hard anybody `looked` where there is none, and what was `said`: `commit`, `of`, `why`, or `null`; `tighter`, the same without `gone` and `said`, of what refuses more, with who is `refusedNow`; `answers`, of what answers otherwise, `same`, of what is written otherwise and showed no difference, and `stronger`, of what is asked for that was not: `how`; `taken`, what is guessed to be one declaration under two names: `from`, `to`, whether it is the `only` one that fits, and the `command` that writes it down; `wider`, of each that is another and no weaker for it: `how`; `notCompared`: `why`; `renamed`: `from`, `to`, by the lock file; `uncommitted`: the files that the last commit has otherwise; `unheard`: words about nothing that is weaker, or about something that is another since, which `old` says; the `counts` of a `test`; `red`: the names of the checks that do not pass; `redBefore`: those of them that did not at the base either, a row of `@cases` by what it says |
| `retrace` | `verdict`: `agrees`, `wrong` or `partly`; how many `calls` the log has, and how many were `made` again; `differs`: `line`, `call`, what the `app` replied and what the `program` does, `test`, a request to `edit`, absent where none can say it; `laws`: how many were `asked` and `unasked`; `broken`: `law`, `line`, `call`, `null` where the store of the line breaks it, and the diagnostic of each beside; `gaps`: `line`, `why`, how many `calls` were not made for it; whether the last line was `cut`, and whether the laws `ranOut` of steps |
| `story` | `stories`, of each check: `check`, `kind`, `title`, `whys` (`of`, `why`), `claims`, `lines` (`word`, `text`, `depth`, and `broke` on the one that went wrong), `status`, `ends` in words, `diagram` in Mermaid |
| `fill` | `hole`: `hole` as it is written, `name` that means it alone, `decl`, `at`, `type`, and what a body may use, each with its type: `locals`, `names`, `members`; `checks`, how many read the declaration. `bodies`: `body`, `passed` in words, `checks` (`check`, `evidence`), `special` when a value in it stands in an example alone, `edit`, a request. `questions`: `decl`, `lines`, `choices` (`then`, `bodies` by their number, `check`, a request). `alike`, `looked` (`words`, `terms`, `steps`, `budget`, `ended`: `enough`, `budget`, `refused` after eight that passed the rows alone, or `all` when there is no other body), `nearest` without a body (`body`, `passes`, `of`, `fails`), `written` after `--write`; or `holes`, when no one of several is named |
| `edges` | `decl`, `kind`, `at`; `partOf`, the use of a kind that it is a part of; `choices`: `kind` (`access`, `guard`, `if`, `while`, `arm`, `compare`), `asks` as it is written, `at`, `holds` and `fails` (`asks`, `gives`, `world`: absent when no call was found), `edge` when nothing is between the two; `table`, the texts to paste; `drawn`: there is none, since what it does hangs on numbers or ids that it draws, and a test draws others; `outOfReach`, the states of other modules that some calls need; `hidden`, how many calls are not in the table for a value that is not shown or that the module has no name for; `runs`, `seed` |
| `ask` | `questions`: `about` (what a wrong answer costs), `decl`, `lines` as in a story, `today`, `otherwise`, the change (`op`, `at`, `was`, `is`), `yes`, `no` and `mend` as requests to `edit`, `settles`; how many changes were `tried`, are `waiting`, were `unnoticed`, and of those `alike` and `unsaid`; the `hidden`, which show only in a value that is not shown; how many were `undecided`, for the steps they took |
| `laws` | `offers`: `law` (the name it gets), `says`, `text`, `evidence`, the `largest` `text` and collection (`items`) that it was asked of, how many small mistakes it `catches`, how many of those that were asked about it catches `alone`, a `mistake` (`at`, `was`, `is`, the `run` that shows it, and the check it is `noticedBy`, or `null`), `yes` and `no` as requests to `edit`; how many `guesses` were asked, were never false (`held`), say what is `said` already, are `idle`, `beside` the ones above, or `broke` when they were tried harder; `unseen`: what no run came to, or hardly any, or what stopped one (`at`, `what`, `how`), with what is not offered for it (`says`); how many small mistakes were `tried` and are `waiting`. With `--write`: `written`, the name of the law |
| `view`, `build`, `diff`, `land`, `story`, `edges`, `fill`, `ask`, `laws`, asked for what the program does not have; `ask` or `laws` of a program with a red check | `why` |

What several answers have:

| Is | Keys |
|---|---|
| a diagnostic | `severity` (`error`, `warning`, `failure`, `blocked`), `code`, its `family`, `message`; `limit`, of a run that did not end by itself: what there was too much of (`steps`, `depth`, `turns`, `size` of a value, `kept` steps of a trace); `span`, a place in a file or `null`; `decl` and where in it (`at`); `input`, `expected`, `found`; [what a red `assert` saw](#what-a-red-assert-saw) (`saw`: `part`, with `left`, `sign` and `right`, or an `item` and whether it `holds`, or a `value`); `counterexample`; `edits`, the one mend; `alternatives`, several, each with what it `does` and its `edits`; [`fixes`](#what-mends-it) that were run, with their `effect` (`strengthens`, `preserves`, `weakens`, `unknown`) and what was `checked`: how many checks are `green` and `red`, and what it `breaks`; `refused`, a fix that asks for less; `lesson`: the line of the `card` and a minimal `form`; `related`; `notes` |
| a place in a file | `file`, `start` and `end`, each a `line` and a `col`, from 1. An edit of a diagnostic has a place (`at`) and the `text` that comes there |
| a counterexample | `replay`, its handle, or `kept`: `false` when it has a value that is not shown; `start`: the `world`, and the calls that `reached` it, or in words that none were found; `trace`, the calls with their replies; `brokeAt`, after how many of them, 0 for the start; what the last one `changed`; `with`, the other parameters of the law; `shrunk`, from how many calls to how many; the same as a `test`, or in its place `noTest`: whether [none can say it](#the-test-engine) or none is written for it yet |
| a request to `edit` | `edits` and `reads`: [Editing](#editing) |

With `--stream`, an object has its `event`: `check`, `red`, or `run` with its `number` and the files that `changed`. `doctor` and `explain` say nothing of a program, so their answer is one object of its own: `ok`, the `tools`, each `tool` with its `target`, `ok`, and its `version` or what it `lacks`, and the `apps`, each with its `target`; and `topic`, what it `says`, the `programs`, each with `title`, `source` and `answer`, `also`, what gets a code besides, and `more`.

**What is promised** of all this is [the list](../scripts/release/promised.json) that a release keeps ([stability](../docs/STABILITY.md)). Not promised is what the toolchain's own tests compare: the `digest` of a check, which `test` has with `--digests` and `--on`. Nor is how hard something was looked for and by which way it was found, for the next search or proof goes another: `cost` of a diagnostic; of `ask` `alike`, `unsaid`, `hidden`, `undecided`; of `fill` `alike` and `looked`; of `laws` `guesses`, `held`, `said`, `idle`, `beside`, `broke`; of `prove` the `runs`, `untried`, `notSeen` and `branches` of a declaration, the `reached`, `certificate`, `neverReached`, `untested`, `over` and `run.own` of a claim, and `untested`, `by`, `certificate`, `held`, `branches`, `bound`, `leans` and `open` of a law.

`lir --eval --json` and `build --batch` print one object per check and per program instead, not promised either: they are sides of [the judge](../scripts/corpus/README.md#what-a-side-reports).

### Editing

`spec-lang edit` changes a program by the names of what it changes, never by lines. All edits of a request are made together or none is; the result is laid out as `fmt` does; the reply has what changed, the errors, and the outcome of every check whose inputs are different now.

```bash
spec-lang edit --rename board.tasks --to items
spec-lang edit --replace board.done --at 'guard[1]' --with 'tasks[no].status == Open else AlreadyDone'
echo '{"edits": [{"op": "replace", "target": "board.done", "with": "@why(\"once is enough\")"}]}' | spec-lang edit -
```

| `op` | Takes | Does |
|---|---|---|
| `replace` | `target`, `at`?, `with` | a declaration, or the part `at`, becomes the text. Without `at`, a text of notes replaces the notes of those names, and other declarations in the text go beside it |
| `add` | `target`, `at`, `before` or `after`?, `with` | into a module a declaration; into a declaration a note, a statement at the top of its body, or something at the end of the row `at` or beside a part |
| `create` | `target`, `with` | a module |
| `remove` | `target`, `at`? | a module, a declaration or a part, with the comments about it |
| `move` | `target`, `to`, or `at`? with `before` or `after` | a declaration into another module, created when it is not there, and every `use` and every word for it follows; or a part beside its like |
| `rename` | `target`, `at`?, `to` | a declaration, or with `at` the variant, field, parameter or local it binds: every word that means it, in bodies, notes, tests and `w.tasks` of a trace |
| `renamed` | `target`, `to` | nothing in the program: another tool gave what was `target`, by its whole name, the name `to`, and `spec-lang.lock` says so now |

| Rule | Means |
|---|---|
| A target is a name | `todo.board.done`, or an end of it that no other declaration has |
| A place is a part | `@why`, `guard[0]`, `case[2]`, `given[0]`, `param[title]`, `body`, `body.stmt[1]`, `body.arm[0]`, `body.stmt[1].then.stmt[0]`; or the part's own words, when no other part has them. A place that is not there gets the list of those that are |
| One time | targets and places are those of the program as it was read; the texts are for the program as it will be. Renames and moves are made first |
| `base`, `reads` | the handles of what the author went by: `base` of the target, `reads` of others by name. When one is another now, the edit is `E-STALE` and the reply has the text as it is |
| Nothing by accident | a new name that some word would then mean by mistake is refused, and so is an edit after which a declaration it does not name says something else |
| What is written | a result that passes the check stage, red checks or not, since the check may be what is wrong. With an error, or with `--dry-run`, no byte is |
| Identity | a rename or a move is recorded in `spec-lang.lock`, so the declaration stays the one it was |

`crates/verbs/src/edit/tests/random.rs` makes random requests on every program of the corpus and the two POCs, bare and with comments all over them, and compares the texts before and after word by word: an accepted request parses, checks, is laid out and changes nothing but what it names.

### Tools for an agent

`spec-lang mcp [<project>]` serves the verbs as tools of the [Model Context Protocol](https://modelcontextprotocol.io/specification/2026-07-28) over standard input and output, until the input ends. `spec-lang init` writes what makes the common agents start it; another client is told `{"command": "spec-lang", "args": ["mcp", "<project>"]}`.

| Tool | When |
|---|---|
| `explain` | before the first line, `topic: "language"`; then for a word or a code that is not known |
| `view` | instead of reading files |
| `edit` | to change declarations by name, or to take the `fix` of a reply |
| `test` | after a file was written; with `fail_fast: true` while something is mended, and without it before that is handed in |
| `fill` | before a small `fn` is written: its types and `@cases` are there, and `= ?name` for its body |
| `edges`, `ask`, `laws` | when a rule works: the rows at its limits, what nobody has decided, and what was always so and stands nowhere |
| `diff`, `story` | to review a change, and to show a check to somebody who does not read code |
| `land` | before saying that it is done: whether the change may go into `base`, and what it guarantees less |
| `build` | to print the software |

| Beside the tools | Are |
|---|---|
| Resources | `spec-lang://card`, `spec-lang://explain/language`, `spec-lang://program`; and as templates `spec-lang://explain/{topic}` and `spec-lang://program/{name}` |
| Prompts | `write` a program that does `what`; make `law` `hold`; `review` what changed `since` a commit |

| It | Does |
|---|---|
| Protocol | `2026-07-28`, in which each request says its version, and `2025-11-25`, which begins with `initialize`. A request that is taken back has no answer; one that is worked on is finished first |
| A result | text for a model, once: no `structuredContent`, which many clients would show beside it. A program that wants the parts asks a command with [`--json`](#the-reply). `isError` is a call that could not be carried out: wrong arguments, a refused edit, a name the program does not have. A red check is a result |
| Its order | what came of it in a line; the errors, each cause once with every place that has it; the warnings; the rest. A check that passed is counted and not named |
| A fix | is a call: `edit {"fix":"o:.."}`. The handle stands for the texts before and after, so it is refused when somebody wrote the file since, and it means nothing in another process. What leaves something to write, a `@why`, is said and has none |
| A long text | ends after 8 KiB with the call that gives the next page: `view {"more":"o:..@8192"}` |
| `edit` with `session` | the edits of all calls under one name build on each other and wait: `undo: n` takes back the last calls, `write: true` puts everything on disk once it checks. One that brings an error stays too, so the next call can mend a part of it. Every tool with the same `session` sees its edits |
| What a session remembers | what it has shown of each declaration, which is the `base` of an edit that names none; which lessons it gave; how many edits in a row ended with the same error, which it says from the second on |
| Somebody else writes a file the session changed | its edits are made again on the file as it is when each declaration they change still says what it said; else every call is `E-STALE` with the text as it is, until `undo` takes the edit back |
| Its end | sessions live in the process. What was not written ends with it |
| What did not change | is not checked again: a call reads and checks the forms and types of the program, and takes the outcome of every check that reads nothing new from the [cache](#what-is-not-run-again). One session over the platformer, 986 lines: an unchanged `test` answered after 0.1 to 0.2 s and an `edit` of a session after 0.3 s, with a debug build on a loaded laptop (2026-12-23, one run) |

`spec-lang init [<dir>]` makes a directory a project: `spec-lang.lock`, a small program `cards.slg` unless there is a source file, `AGENTS.md` for a model, with the loop and the names of the program that is there, the files from which Claude Code, Copilot, Cursor, Codex and Gemini CLI start `spec-lang mcp`, and `out/` in `.gitignore`. What is there stays, and is said to, so given again it adds what a project lacks. `--app cli --target ts|rust|ruby|cpp` adds an app whose commands a shell starts, called after the directory. `build` says how the printed app is built and started. `--ci github` adds a workflow at the root of the repository that installs the release of this binary with [the setup action](../scripts/release/README.md#in-somebody-elses-workflow) and runs `fmt --check` and `test`.

What `init` prints as the next step is true: without the guard it names, the law of `cards.slg` turns red and the test stays green (`crates/cli/tests/init.rs`).

## Architecture

```text
.slg ──► syntax ──► ir ──► check (errors, warnings)
                     │
                     ├─► engine ──► testing (cases, scenarios, properties, laws) ──► report
                     ├─► view   (projections)
                     └─► lir ──► emit-* (one printer per language)
          diag: one diagnostic shape for every stage        verbs: a project and what is done with it; cli: the `spec-lang` binary
```

| Crate | Concern |
|---|---|
| `syntax` | text to AST; no meaning. `unicode` holds Python's `re` tables |
| `wire` | what crosses a process boundary: one JSON type with its reader and writer, the JSON-RPC loop of a server, and SHA-256. No dependencies |
| `diag` | the diagnostic shape; human and JSON renderings; the code registry, [`codes.md`](crates/diag/codes.md) |
| `ir` | path modules, `use`, name resolution, libraries, lowering to the resolved program, what each word of the text means (`names`), what each declaration refers to (`refs`); **the public API emitters and views read** |
| `types` | the type of every expression by its number, what a member names, what is left to show; `Checked`, a program that passed the check stage, which `engine`, `testing` and `lir` take. It types nothing yet: whoever asks keeps the answer it has without |
| `check` | effects inferred against `@uses`; defaults; lint |
| `ident` | whether a declaration changed, whatever it is called now: hashes of its body, interface and text, what they reach, and the handles (`b:41f0`) that stand for them. A reply's `program` is one |
| `ledger` | what a project commits beside its source: `spec-lang.lock`, the first name of each declaration that has another today, which `edit` writes, and `spec-lang.ledger`, how each claim is known, which `prove` writes |
| `world` | what a run draws on: seeds, sample counts, threads, the evaluation stack; the table of a `Regex` and the draws of its texts. Shared by `testing` and the LIR evaluator, so both draw the same numbers |
| `engine` | values, worlds, evaluation, atomic rules, claims, the core library |
| `testing` | generation, shrinking, scenarios, properties, traces, laws, missing-law offers, the report |
| `cache` | which checks need no run: the hash of all a check could read, the kept results, and running the rest |
| `mutate` | small changes of a declaration, each as a piece of text in place of another |
| `fill` | bodies for a hole: every term of a type by its size, one for each way to answer the examples, what an `if` and a `match` make of them, and the checks run with one of them in the hole's place |
| `lir` | the typed, language-neutral lowering printers read, app manifests, and an evaluator of it judged against the engine (decision 009): [`README`](crates/lir/README.md) |
| `emit` | what is the same for every printer: printed text with its precedence, names that must differ, the locals of a body |
| `emit-rust` `emit-ts` `emit-ruby` `emit-cpp` | one printer per language over the LIR; each reads library runtimes from `libs/<name>/real/<lang>/`; each has a `README.md` |
| `view` | projections over `ir`: diagrams, graphs, pseudocode, a static explorer: [`README`](crates/view/README.md) |
| `proof` | the proof kernel: replays a certificate and says whether it holds |
| `prove` | what a body claims of its values as terms of the kernel, the search for certificates, and the audit that holds the terms against runs of the LIR evaluator |
| `verbs` | a project on disk with edits laid over it, and `test`, `prove`, `view`, `edit`, `build`, `diff`, `land`, `retrace`, `story`, `edges`, `fill`, `ask`, `laws` on it: each gives an answer, and the answer one reply. `Project::commit` writes the edits |
| `mcp` | the verbs as tools of the Model Context Protocol; what a reply leaves out for a model |
| `lsp` | the language server of the editors: the open documents over the files, what is asked about a place in one. What it gives: [`editors/README.md`](../editors/README.md#the-language-server) |
| `cli` | the binary: arguments, text for a person, and `parse`, `fmt`, `lir` |

`ir` entry point: `spec_lang_ir::load_project(&Path) -> Result<Program, LoadFailure>`. Loading takes a search path: `load_project_with(dir, &LibPath)`, `load_sources_with(sources, &LibPath)`; `load_project` and `load_sources` build one (`LibPath::for_project`, `LibPath::from_env`). A project's hidden entries and its directories `out`, `node_modules` and `target` are not read.

| `Program` | Holds |
|---|---|
| `types` `states` `consts` `fns` `rules` `tests` `laws` `apps` `lambdas` | typed tables addressed by ids |
| a rule or `fn` | `uses`; `foreign: Option<Foreign { lang, symbol, span }>`, whose `body` is then the hole `?foreign`. A rule also `guards: Vec<Guard { cond, error }>` in written order, and `triggers: Vec<Trigger>`, each a `NoteUse` (`cli("add")`: library `cli`, arg `command`; `tick(60Hz)`: arg `rate`, `NoteValue::Num { value: 60, unit: "Hz" }`) |
| an app | `rules`, `target`, `notes: Vec<NoteUse>` (`note(name)`, `arg(param)`, `text(param)`), `shape: Option<String>`, `fields: Vec<AppField { name, decl, span }>` (`field(name)`), `named()` |
| `names` | per word of the text, what it was resolved to: a declaration, a variant, a module, a local, a handler, a library's note. `name_at(file, offset)` finds one; `ast_of(decl)` gives the tree a declaration was read from |
| `libraries` `handlers` | `library(name)`, `handler(id)`, `effect_op(e)`, `effect_name(e)` (`out.line`), `world_labels()`; `Module.library` is set on a library's module |
| an expression | what it names: `Local`, `State`, `Const`, `Variant`, `Call { callee: Fn, Rule, Record, Variant or Effect, args in parameter order }`, `EffectRead(Effect)` (`out.text`). What the name after a dot is (`Prop`, `Method`) is in the types of the program, not here |

### Types

`spec_lang_check::check(program)` types the program before anything else reads it, and gives `Checked { prog, typed, labels }`: what the engine, the tests, the LIR and the editor take. `spec_lang_types::infer(&prog)` is the typing alone, `labels(&prog, &typed)` the flow of `@pii` and `@secret` through a program that types, and `tenants(&prog, &typed)` that of rows with `@tenant` ([05](../docs/idea/05-effects-and-trust.md#confidentiality-labels)). Neither changes what runs.

| `Typed` | Says |
|---|---|
| `ty(e)` | the type of an expression, claims left out; `None` inside a mistake |
| `member(e)` | what the name after a dot is: a field, a row of [`libs/core/members.slg`](../libs/core/members.slg), a state of a world, an argument of an event |
| `else_kind(e)` | what `x else y` does with a `none`: gives `y` for it, or leaves it |
| `results` | the result of each declaration that writes none |
| `inst(e)` | what the type parameters of the `fn` that a call names stand for there; those of a record or a variant are in `ty(e)` |
| `members_of(prog, type)` | what may stand after a dot, each with its form: `get(k: Int) -> Option[Text]` |

| Rule | Means |
|---|---|
| The smallest place | the mistake is reported at the smallest expression, pattern or place that is wrong, with what belongs there, what is there, and an edit where one change repairs it |
| Once | a value found wrong fits everywhere after that, and so does a `let` without a type whose use is wrong: one mistake is one diagnostic |
| Never a guess | what nothing determines is `E-TYPE-AMBIG` |

## What the engine runs

`type` (alias, range, record with defaults, sum, `T where claim`, rule set), `const`, `state`, `fn`, type parameters of a `type` and a `fn`, `rule`, `test`, `law`, `app`; `use` of a module, of a declaration (a sum type brings its variants), of a library; `@why @guard @fails @pre @post` with `result` and `old(..)`, `@uses @on(<a library's trigger>) @cases @given @memo @target`, a library's or a module's notes on any kind, `@uses` on a `fn`; `note`, `handler` and pretends declared by a program, `@given(Late(by: 3))`; calls and reads of a library handler's operations, run by its pretend; `foreign` bodies on `fn` and `rule` (accepted, kept for printers, never run: a check that reaches one is blocked with `B-FOREIGN` and evidence `assumed`); apps with a library's shape (`game`: `app A(start: .., tick: .., input: .., frame: .., dump: .., report: ..)`); `let var = for while if match return assert`, `x else v`, `x else fail E`, `fail E`, `try_call(f(x))` and `Err(E)` in a pattern, lambdas with `it` and with patterns as parameters, a call of what an expression gives, text interpolation and escapes, `== != < <= > >= in and or not implies`, `+ - * mod ^ band bor bxor shl shr`, ranges, tuples, `List Set Map Option`, `.is(pattern)`, `.with(...)`, and the library names `size bytes first last keys values entries list get filter map flat_map fold sum min max all any find position contains distinct sort reversed take drop zip group_by join trim lower starts_with split replace abs clamp push insert remove`. A trace gives `t.steps` (`event`, `reply`, `before`, `after`) and `t.states`; `s.event.no` reads an argument by name.

`@pii` and `@secret` stand on a type, a state, a field or a parameter: [what is not shown](#what-is-not-shown).

Anything else is refused at `file:line`, never answered silently, by the code of the mistake it is; `E-RESERVED` is a form that a later version may give a meaning, and `E-OPEN` is one with two, as `/` on `Int`. `E-UNSUPPORTED` is what one target or one kind of check does not do of a program that is well: the README of each `crates/emit-*` says what its printer lacks. No form of the language gets it, so [`golden/`](golden/README.md) has no program for it. What a target refuses of a program of the [corpus](corpus/README.md) stands in a file `refused` beside that program, and there is none today.

`Int` is `i128`, and `Time` as many nanoseconds; leaving it stops evaluation with `E-RUNTIME` rather than wrapping. `Text.size` counts code points; `trim` removes exactly Unicode `White_Space` (Rust's `char::is_whitespace`, 25 code points, checked by a unit test). `Map` and `Set` iterate in ascending order; values order as `docs/idea/28-standard-library.md` fixes. A rule called from outside is atomic: on a failure the world and every library pretend's state (the lines `out.line` sent) are restored.

## The test engine

| Form | Run as | Evidence printed |
|---|---|---|
| `@cases` row | one call | `example` |
| `test` with no parameters | `@given` world, then the steps; a `@given` test's end world is reused, and a failing parent blocks its children | `example` |
| `test` with parameters | 100 runs, parameters generated from their types and claims, seeded per test; failures shrunk | `sampled(100)` |
| any check that reaches a `foreign` body | stops there, `blocked` with `B-FOREIGN`; a test whose `@given` parent is blocked that way is too | `assumed (foreign c "raylib#X": runs only on a backend)` |
| `law` over a `Trace` | 200 traces, and up to 800 more while every call of some traced rule was refused. Even ones start from a world reached by up to 10 random calls of the rules of the traced rules' modules, but of none that only rules call (not `pub`, no trigger, in no app) and the law does not trace: its callers say what it is called with. Of rules that call one another, where no other rule comes to them, each may be the first call; odd ones from a **random lawful world**: every state drawn from its type, claims included, and rejected when a law that may narrow this one's starts is false of it (up to 200 tries, from the second on with half of the states as they are at first, else the trace starts reached). A rule that can reach a `foreign` body never builds a start world. Then 40 random calls of the traced rules, or fewer where the trace has 2,000 steps before, in two traces of every four [close](crates/lir/README.md#close-traces) to a few things and to the moments that the world keeps, and eight sets of the law's other parameters. With each set the law must hold of every prefix of the trace, the empty one included; where a set refutes a drawn start that the law assumes, the whole trace is dropped | `sampled(200 traces of up to 40 steps, n from lawful worlds)`: what was judged, counted; or, when no drawn world was left, `judged only from reached worlds: no drawn one satisfies` and the laws that rejected them |
| `law` over two traces of the same rules | 200 pairs. `a` is drawn as the trace of any law is. `b` begins in the same world and makes the same choices, but for one to four places where it leaves one out (half of them), changes one argument of a call or makes a choice of its own before it. The law must hold of the two as far as they had come after each choice, with each of the eight sets of its other parameters. Where the program draws numbers or makes ids, a call does it from a row of its own, given by the call and by how many like it came before: the same in both. The premise is counted from where the two part | `sampled(200 pairs of traces of up to 43 steps, the premise held of n, m from lawful worlds)` |

**Which laws narrow the starts of another** (`crates/ir/src/laws.rs`, one answer for the engine and every backend): a law `t.states.all(..)`, or some joined by `and`, that traces a rule of a module the judged law traces too, and whose `Trace` names every rule that writes a state it reads. Two do not count: a rule that only other rules or tasks call (not `pub`, no trigger, in no app), for what it writes they write, and each of them counts itself; and one that writes the state only by calling a traced rule, when what it writes besides is nothing that the law or those rules look at. A law of that form is also assumed of its own starts. Only a clean `false` rejects a world: a law that stops there rejects nothing, and is itself reported at that world.

**One look or every prefix** (same file): for `t.steps.all(..)` and `t.states.all(..)` joined by `and`, with no mention of the trace inside, the whole trace decides for its prefixes and is looked at once. Any other law is asked about each prefix. `crates/testing/src/law/verdict.rs` tests that both ways of asking agree on such laws.

**A law without a `Trace`** is a property that is one claim: `--runs` runs, each with its parameters drawn as those of a `test` are, evaluated in the initial world, shrunk and kept the same way; `sampled(n)`, or `example` when it has no parameter and runs once. `crates/testing/src/property.rs` runs both.

**What a draw leans on.** A program breaks near the values it is written with, near those its world holds, and where two values are equal. So a number is often one the check or anything it reaches mentions, one of the world, or one beside or a multiple of such a number; a text is one near a text; a record, a key or a text is often taken again from the world, the call before, the constants or the values drawn a moment ago, a record sometimes with one field changed; and collections go from none to 40 items. The exact draws are a contract every printed runner keeps: [`crates/lir/README.md`](crates/lir/README.md), Generation; `corpus/draws-of-a-seed` pins them with digests from a program that shares no code with any side.

No check reports `proven`: that is what `spec-lang prove` says of claims (below). Seeds derive from `--seed` and the check's name (FNV-1a, SplitMix64), so adding a check never changes another's inputs, and every run is reproducible. A law counterexample is shrunk by dropping calls, then a smaller start world, then smaller arguments, and printed as a `test` with the start-building calls above `// the trace starts here`, or with the start world as `@given`. The message says which start found it (`from a reached world` or `from a random lawful world`). A drawn start has each state as the program begins, where the law breaks from there too, so what is left is what it breaks on; where nothing is left, the start is the initial world. From another one no rule may lead there, so the diagnostic says what the program does not rule out and offers both answers (`E-OPEN` style): a state law that excludes the world, with the edit that adds it, or a wrong rule. A law is offered only when it is false on the start world and held on every world of 40 reached traces that it says something of; the table of the shapes is in `crates/testing/src/missing.rs`. It is then tried like any mend, with up to two more where the next start lacks another, and is a `fix` when the program is green with it (`crates/verbs/src/repair/offered.rs`).

**The test it is printed as is one.** Pasted under the law it is taken without a word, and red at its `assert` until the law holds of that run (`crates/testing/src/law/paste.rs`):

- What asks nothing beside the rest of the claim is left out. Of `n < 5 and n < 5` it asks `n < 5` once, of `p implies q` it asks `q` where `p` holds of that run, and what the claim still names of the law, a parameter or what `p` bound (`by` of `s.event.is(put(by, _))`), stands before it as a `let`. A law over a trace is only warned of such a word, an `assert` that has it is refused.
- Its calls are made before it is printed, as a test makes them: behind each call all it caused happens, and time moves for every rule that waits for it. Where the claim is not false of the world they come to, no test is offered.
- A rule that the module of the law has no name for, the entry of an app above all, stands in it as the calls that it makes. Where the law breaks from these alone, the trace is made of them too: an entry that only passes on says nothing more than the rule.
- Its name is the next one that is free: `kept_counterexample`, then `kept_counterexample_2`.

Some runs no test can say: two runs that are compared, a delivery that came late or twice, a rule that the module of the law has no name for and that calls none it has one for, a state of another module that does not begin as the program does, a value that nobody is shown or that the module has no name for, a claim about what comes after the trace. Others one could say, and none is written so far: calls alone, and a claim about the whole trace, about its first or its last state, about the reply or the arguments of a call. The report says which of the two it is, and how to have the run again: `--replay` with its handle, or the same seed.

**One world per worker thread** (decision 006). The traces of a law and the runs of a property are spread over `--jobs` threads, each with its own interpreter and world. Each run is a pure function of the base seed, the check's name and the run's number; results are merged by number, never by thread, so the report is byte-identical for any `--jobs` (`crates/cli/tests/jobs.rs` compares 1 and 16 workers on the todo program and on a failing law). Runs numbered above a known failure are skipped; the failing run is then replayed on the calling thread and shrunk there.

**Measured** (method: `hyperfine -N -r 10` of `target/release/spec-lang test ../pocs/todo-app/src`, release build, 16 hardware threads; caveat: one machine, one program, no other load controlled): 35 checks (18 `@cases` rows, 9 scenarios, 1 property, 7 laws), all green.

| Build | Wall time, mean ± σ | User time |
|---|---|---|
| one thread | 1.121 s ± 0.033 s | 1.120 s |
| `--jobs` = 16 (default here) | 180.2 ms ± 15.8 ms | 1.835 s |

The extra user time is the cost of a fresh interpreter per run and of threads; it was not profiled. A world is a vector of shared roots, so copying one per step costs a few pointer copies; that was left as is.

### Which check runs first

Whoever has just saved a file wants to know the first thing that is wrong with it. All open checks share the `--jobs` threads (`crates/testing/src/pool.rs`), and no thread waits for a check to end:

1. what a kept case broke is tried on that case, for it tells at once whether an edit has helped;
2. rows and tests, which run once;
3. the first eight runs of each property and each law: most of what is wrong shows there;
4. their other runs.

In each part the check nearest to the change comes first: the one from which the fewest names lead to a declaration that is not as it was when the project was last green (`crates/cache/src/near.rs`). A check that is red is told when what broke it is as small as it gets, a row or a test in its turn; the green ones are told when all have ended, in the order of the report. The report and the time it stands for hang on none of this: each run is a function of its number.

Making a trace small takes up to 400 runs, and where one of them is long, so is the wait for the report. Then it is said before that the check is red, on which trace and with how many calls: in a line of its own that is no verdict, as `red` in a stream, and in an editor at the law, until the smaller case takes its place. The report comes next, with nothing of another check between the two. It is said where a run of the case takes 10,000 evaluation steps (`SLOW` in `testing/src/counterexample.rs`): a count and no time, so it hangs on no clock. Near that number it may hang on the threads whether the line is there, as the order of the red ones does; what the report says does not. Of the 108 red checks that 62 planted mistakes gave in sheet, chess and consensus, the 15 below that were made small in at most 0.1 s, the 93 others in 0.7 s in the middle and 21 s at most; 15 of those took less than 0.1 s too, and said it for nothing. Measured on 2026-12-24 with a development build on a machine that was busy with other things: the seconds are too high, the order of them is not.

With `--fail-fast` the threads begin no other run once a check is known to fail, and all there is to do is to make small what broke it. Which one is first may hang on the threads where two samples break at the same time; that there is one, and what it shows, does not.

How long the wait is, measured on 2026-12-24 with a binary built with `--release` on a runner of GitHub with four threads that did nothing else: 63 mistakes, one after another, planted in sheet, chess and consensus (the tables in `pocs/sheet/mistakes`, `pocs/chess/mistakes` and `pocs/consensus/mistakes`), each after a green run that kept its results, with `--no-mends`. Seconds by the clock; before is without the early word and with the search for a library that loaded the program for each. One run each, so the hundredths mean nothing, and three programs are not all programs: a law whose first false trace is late is late here too. The traces were drawn without [close ones](crates/lir/README.md#close-traces) then, which half of them are now: how soon a law breaks is another number since, and nobody has measured it.

| | Before | Now | With `--fail-fast` |
|---|---|---|---|
| until something says what is wrong: the middle one, one in ten above, the longest | 0.04, 0.29, 0.47 | 0.04, 0.16, 0.19 | 0.04, 0.16, 0.19 |
| until the run ends: the middle one, the longest | 0.36, 2.50 | 0.37, 2.52 | 0.07, 0.31 |
| a name that nothing has, in each of the eight programs of `pocs/` | 0.059 to 0.287 | 0.005 to 0.018 | |

`run_heard` of the crate `cache` asks its caller between two runs whether anybody still wants the answers. Where nobody does it begins no other run, and says that it was stopped (`Tested::stopped`). The language server asks so too: a key ends the checks of the text before it.

**What evaluation does not do twice.** Nobody can tell any of it: each takes the evaluation steps and the depth of the long way, so a run comes to the end of its budget at the same place, and the digests are the same.

| Where | Instead of |
|---|---|
| a local, a state, a field, an argument of an event and what is reached through them is read where it stands (`engine/src/eval/glance.rs`) | a copy of each value on the way |
| the function written in `xs.all(..)`, `map`, `filter` and the like runs among the locals that are there (`engine/src/stdlib/each.rs`) | a value made of it that holds a copy of every local, and a call of that for each item |
| the arguments of a call are evaluated into the locals of its body (`engine/src/eval/call.rs`) | a list by parameter, and a second one by name |
| a value of a plain type, a range of whole numbers or a record is checked by a look (`engine/src/conform.rs`) | the walk that a claim needs |
| what a member of an expression names stands in a table by the expression's number (`types/src/by_expr.rs`) | a search in a tree |
| a draw goes only into those parts of a world whose type can hold what it looks for (`testing/src/reach.rs`) | a walk through all of it |
| in the runs of a property or a law, a call of a `fn` that looks at nothing but its arguments gets the answer of the last call with the same ones (`engine/src/interp/recall.rs`): a law asks one thing of every world of a trace, and most differ in little from the one before | the call |
| a timer that found nothing to do is not run again when it rings, while the states are the same and none of its comparisons with `now()` can go another way: `it.until <= now()` turns at a time that is known (`engine/src/machine/still.rs`). `every(1h)` rings a thousand times in six weeks, and in most of those hours no hold has ended. A rule that does anything else with the time, as `late(at: now())`, runs each time | the call of its rule |
| when a timer rings next is kept for all traces of a law, by the time before it: it hangs on nothing else, since a timer that reads a state is refused (`engine/src/machine/still.rs`) | the call of the `fn` behind `every`, `tick` or `cron` |
| how a call of the rule ended for which `edges` looks, and whether the laws allow a world, is kept while it looks (`verbs/src/edges/look.rs`) | the call: to halve, and to make smaller what was found, comes to the same ones again and again |
| what the checks of a mutant saw is asked for in the run in which they pass (`verbs/src/test/mutants.rs`) | a second run of all of them, for `seenBy` |
| a record, a variant or a tuple is one piece of memory, and the locals of a call stand where an earlier call had its own | two pieces for each of them, and one for each call |
| values that share what they hold are equal (`engine/src/value.rs`) | a comparison of all of it |
| the worlds of a trace share the parts of a list that none of them has changed, and the deliveries that may come once more (`world/src/list.rs`, `world/src/table.rs`). A list of up to 128 items is one part, and as fast to read as before | a copy of all of it in every world |
| in the runs of a property or a law, the body of a `fn` that only looks, a claim and an expression of a rule are made into closures once they were evaluated twelve times (`engine/src/interp/code/`): a local is a place, a whole number stays one, and the steps are spent many at a time | a walk of the tree, with a look at each name. A body with one form that has no closure is the tree's as a whole. Where the closures come to anything but a value or a failure of the language, all is put back and the tree works it out from the start. So nothing that may write is made into closures, it would be done twice, and a function that is not written in the body may write |

Measured on 2026-12-24, processor seconds of `spec-lang test pocs/<name>/src --no-cache --jobs 1`, development build, before all of it and after: sheet 26.8 and 14.4, platformer 15.9 and 6.5, chess 4.6 and 2.4. One run each on a busy machine; `src/bin/same` shows that the replies are the same. The leg `rust-closures` asks every program of the corpus, of `golden/` and of `pocs/` with closures and memory from the first call (`Config::closures_after`) and by the tree alone, which runs every call and every ring of a timer again, and compares the whole reports. A trace that breaks a law is run again to be shown; should the law hold then, the check is red with `E-RUNTIME`, which says that this is a bug of the interpreter.

The two rows on timers, measured apart on 2026-12-24: `spec-lang test --no-cache --no-mends` of a program of 456 lines with a timer that rings each hour and holds of two days took 4.29 processor seconds before and 1.32 after, one of 170 lines 0.52 and 0.23. Released binary, medians of three runs on a runner of GitHub with four cores. A program without a timer, or whose timers do something each time, gains nothing by them.

## `spec-lang prove`

```bash
target/release/spec-lang prove <project> [<declaration>...] [--all] [--check] [--json]     # spec-lang help prove
```

Every function and rule of the program with a body is looked at alone: its arguments and the states have any value of their types. A **claim** is a place in it where something is asked for:

| Kind | Asks | A run that breaks it |
|---|---|---|
| `type` | an argument, a result, a field, a write or a typed `let` is of the declared type: ranges, lengths, `where` | an error, `E-CLAIM` |
| `need` | an operation gets what it needs: `lo <= hi` of `clamp`, an exponent from 0 up | an error, `E-CLAIM` |
| `pre` | a call meets the `@pre` of what it calls | an error, `E-CLAIM-PRE` |
| `post` | the body keeps `@post`; an `old(..)` in it has a value | an error, `E-CLAIM-POST` |
| `arm` | some arm of a `match` takes the value | an error, `E-CLAIM` |
| `key` | `m[k]`, `xs[i]`, `xs.first` is there; not asked where an `else` handles it | told: a refusal is an answer |
| `divisor` | a divisor is not 0; the same | told |
| `fits` | a number stays within 2^120, inside the 128 bits of the interpreter and of every backend | told: an `Int` has no bound |
| `room` | a range that is made a list has ten million numbers at most | told |

**An answer begins with what there is to have of it.** How many claims hold for every input and how many runs were held against them; how many laws are proven, how many are bounded, and how many were not run here at all, which `spec-lang test` alone searches, with the number of its traces. Those stand together, each reason once. No proof is looked for of a law of a trace as a whole either, but it may be bounded. Behind the reason why a law has no proof stands what helps, or that nobody can prove it today. Every reason is in words of the program (`src/words.rs`): an operation as a program writes it, `.flat_map` and not `list.flat_map`, and what the compiler makes by the declaration that it makes it for, with the line. The ledger keeps the shorter names, so its lines stay as they are.

**`proven` takes three things.** The kernel accepted a certificate (decision 010). The audit found no difference: drawn runs of the LIR evaluator, 100 a declaration, end as the terms say, with their value and their world. And at least one run came to the claim, and none breaks it; where the proof is that no run can come there, every run is held against that. Then the audit goes where no draw came: the next paragraph. While still no run has come to a claim with a proof, the calls that the program's own tests make are tried, up to 200 a declaration, and then up to 1,900 more draws; of a declaration that does not end, none after 100 runs that took all their 20,000 steps. Anything else is `unknown`, with what was missing.

**A run comes to every branch, or the report says that none did.** A branch is a side of an `if`, an arm, a guard that refuses, an operation or a call that can fail, what goes on behind one of these, what an `and` or an `if` skips, or a member that a `filter` leaves out, in the declaration and in what it calls, or in what a law says. Of each that no drawn run came to, the search is asked what the inputs are there, as of each claim that it left open: `if key * 7 + 1000 == lock * 3` gives a `key` and a `lock`, a record its fields, a map its keys, a list some members (`src/fill.rs`). What the search does not say is drawn, four times for a branch. The run that comes out is held against the terms like any other, so a term that is wrong behind a rare condition differs from the first run that meets it. A branch that the kernel accepts no run comes to is not counted. The others are, each once, though it is tried in every call that its text is unfolded for, and so are several failures of one operation: in `rows[a].xs[b] = 3` a run whose `b` is out of range came to the side that fails, and nobody says that none had an `a` without a row. The report says `41 branches: no run came to 2`, with their places under `--all`, `shop.slg:47:8 (fails)`, and in `--json`, `branches`: what the terms say there was held against nothing. The search does not look into sizes, products and how a number is written, and nobody into a `foreign` body or a function that is handed in. Of some branches no run can come to, that is not shown, and they count as missed. Of others nobody can tell: there is a run of which the terms do not say whether it was there, as in a round of a loop or for a member of a list, and nothing stands there that has a value then and no other time, which the evaluator would have noted. A guard has a value for whoever passes it and for whoever it refuses. The count names them beside the others, `nobody can tell whether a run came to 5`, and `--json` as `untold`.

**A proof on what no run tried says so.** Of what they cannot work out the terms still state something, as of a state behind a loop that it has a value of its type, or of a number in a round that it is in the range. A run that comes there is held against these facts too, where the terms have a value for them. One that no run was held against, for all went another way or the terms cannot say, may be wrong and nobody would find it. A proof that needs it is marked, claims and laws alike: `untested, what is known at shop.slg:47:8`, in `--json` `untested`, and the last lines have the number. It stays `proven`, for the kernel accepted it and no run differs. Only facts that the proof uses count, not all that stood there (`audit::untested`).

**A size is known to fit of what a run begins with.** No memory holds 2^64 members, so `xs.size + 1` fits for an argument, for a state as the run finds it, for a field of such a record, and for what is put together from these. Every run has them. Of a list or a text that is made on the way, of an item, and of what an `Option` or a variant holds this is not known, for the terms speak of them also where no run has one, and whatever is false there would prove everything. Such a `fits` stays `unknown` until the program says how long it may be: `type Row = List[Int] where self.size <= 1000`, `Text[0..=200]`, or `if xs.size <= 1000` around it. A filtered set is a new set to the terms, a filtered list a view of the one it is taken from: `of.filter(p).size * 2` of a set `of` is `unknown`, `of.list.filter(p).size * 2` is `proven` (`counts` in `src/encode/types.rs`).

**A run that a claim stops counts against it.** Where a run ends at a claim that only the text of the declaration makes, a call broke it, whatever the terms say and whatever else was not looked into: the claim is not proven. One that has a proof all the same is a defect of the prover, `E-PROVE-UNSOUND`, unless the same text may have run again in a piece that nobody looked into, as a function that is handed to one that calls itself: then it is a mistake of the program like any other. Behind a loop the terms do not always say which claim it was. Then the run is held against each that it may have been, and where all of these have a proof, one is wrong and none counts. Many operations fail with the same error, so a failure is held against what stands at its place in the declaration's own text alone: one in a function that is called is none of its claims, nor is a `fail`, said in the text or by an `@access` that refuses a write.

How much of that catches a wrong encoder by itself: `tests/writes.rs` has 43 ways to write a state without saying so where it stands, each behind a condition no draw meets. With what `src/encode/writes.rs` knows of functions taken out, `prove` called these false claims proven:

| Of 43 each, the encoder knowing nothing of what functions write | Drawn runs alone | With the search's inputs |
|---|---|---|
| laws that say the state stays | 4 proven | 0 |
| `@post` that says so | 28 proven | 0 |
| processor time of `prove` on the corpus, with the encoder as it is | 65.4 s | 82.0 s |
| steps of the search there | 138,305 | 263,839 |
| branches there that no run came to | 750 of 6,615 | 193 of 6,040 |
| branches there of which nobody can tell | 801 | 703 |

Runs came to 5,144 branches instead of 5,064. Most of the difference are branches of which the kernel accepts that no run comes to them, and which are not counted then. Of the 193, 29 are what an `and`, an `or` or an `if` skips; 40 are something that may fail, as a step of a state that could be refused or a library that could say no; 27 are what goes on behind one of these; 97 have a text of their own. The time and the steps were measured on 2026-12-25 over the corpus and the todo app, the 253 programs that `prove` answers, each alone with `--jobs 1`, with a release build on idle runners of GitHub, the time as the median of three rounds; the steps are the same in every round, the time is not. The branches were counted on 2026-12-26, over the 275 programs that it answered by then: one for each declaration and each law it is looked at for, and the failures of one operation as one. The todo app costs the most: 12.6 s without the inputs, 19.4 s with them.

**`refuted` is a run**, made smaller, from the world the program starts from. Who can make its call is said with it, because that is the difference between a bug and a signature that promises too much:

| Who | When | What a refuted claim says |
|---|---|---|
| a user | a trigger somebody pulls (`@on(cli("add"))`) or an app opens the declaration, `pub` or not | a user can break it today |
| code | it is `pub`, and nothing opens it | no user can make the call; the next code that calls it can, because its types allow it |
| its module | it is private | not refuted: the run is shown and the claim is `unknown`, as is one that a run breaks from another world. Whether the program ever makes that call is not asked |

**A rule with `@idempotent` is one rule**, though the LIR keeps its replies in a second one: the claims of its body are its own, whoever calls it owes its `@pre`, and a call that comes again moves nothing and gives any reply that was kept.

**A contract is shown once and used everywhere.** In the body `@pre` is known, and `@post` is owed at every way out that gives a value. A caller owes `@pre`, and knows `@post` of what it gets, also of a call that is only a name, as one that recurses: so `@post(result == n)` of `if n == 0 then 0 else f(n - 1) + 1` is shown with the promise of the call within. That says nothing of whether `f` ends: a claim is of the runs that do. What a contract says of a call of the same function is not looked into any further, and is listed. A `@pre` that no run met makes nothing of the declaration `proven`.

**A `fn` over rows with an `@access` promises over some of them too.** Called by a `fn` that says who asks, it runs over the rows that they may read, and the LIR has it once more for that (`Func.copy_of`). A claim of it is proven when it is proven for every row and for these; where it is not, the report says over whose rows: `over the rows that `mine` may read`. Known of these rows is that each stands in the state as it is, and that they are no more (`Encoder::some_rows_of`): what holds of each row and `self.size <= 9` follow, `self.size >= 1` does not. The same is known in the one that says who asks and reads the rows itself (`Func.view_of`). A run starts from who asks, half of the time somebody that a row names, and sees what the program lets them see: a call that breaks a claim there is one that somebody can make (`src/copies.rs`).

**In the toolchain's own tests, a run that somebody else's promise stops is held against the ruling on it.** So is an operation that fails, also where that is handled, and the runs that are made for a law. Where the promise, or that the operation does not fail, is called proven, one of the two is wrong: `E-PROVE-UNSOUND`, with both names (`src/stops.rs`). With what the prover knows of such copies taken out, that alone is red on each of the 15 shapes in `tests/views.rs`. Only `prove --self-check` asks for it, as the prover's tests, its fuzzers and the hunt do: what stopped a run is known by its place in the text, and one place may stand for two claims. The default of a parameter is worked out for each caller, and a lambda is called twice. So this alarm may ring for a correct program (`tests/stops.rs`), and nobody's gate is to be red for that. A `fail` that is said is held against no claim, for no operation failed: such is the refusal of a write by an `@access`, which stands at the place of the write and has the error of a key that is not there.

**A proof names what it does not cover.** A run that breaks a promise is stopped there, so a proof that leans on one holds whether or not it is kept. Where the promise is not proven, the proof names it, with how it is known and why. It is one of what is called, or one of the declaration itself that a run gets past first; one that another proof leans on is named too (`src/rests.rs`).

| Behind `trusts` | The proof leans on |
|---|---|
| `m.g#post (sampled: not proven)` | a promise that held on every run that came to it; `stated` when none did |
| `m.fast#post (assumed: a foreign body)` | what is written of a body that nobody here can look into |
| `m.put (stated: a `machine` body)` | that what a call writes is of its type where nobody follows the call: any promise in that body that is not proven, and any piece of it that was not looked into |
| `m.hear#pre (stated: nobody looks into the event `m.rung`, which calls it)` | what callers owe the declaration itself, where one of them has no ruling: also `all of `m.r``, when `m.r` calls it in a piece that nobody looked into, as a `machine` body or a task |
| `m.g#post (stated: nobody looked into it)` | a promise of a library, of a declaration that was not asked about, or one that the looks ended before |
| `m.later?name (stated: a hole)` | that a run does not come to this hole: what will stand there is no part of the proof |

It stands under the claim, without `--all` where it is of another declaration, in `--json` as `rests`, and in the ledger among the `trusts` of the declaration. That an argument, a state or a variable of a loop is of its type is not named: whoever wrote it answers for that.

**A proof on a promise that a call breaks is not called one.** Such a call never gets past the promise, so what the proof says of the runs that do is true and says nothing of what the program does. The claim is `unknown`, also by way of other proofs, and the report names the call: `leans on `m.count#post`, which a call breaks: count() for by = 0`. Of 1,910 proofs in the corpus and five POCs 81 were of this kind when it was counted, 18 of them on a call that perhaps nobody can make: one of a private declaration, or from a world that no call was seen to lead to. (2026-12-25; one run with the standard budget; `chess`, `consensus`, `sheet` and two programs of the corpus are not in it.)

**What nobody ruled on is named.** A `@pre` and the type of an argument are owed by whoever calls. Where the text calls, that is a claim there. Some callers have no text, and no report (`src/unasked.rs`):

| Who calls | Listed under the declaration that is called, as not looked into |
|---|---|
| what the compiler makes, as the questions of an `@access` about a row | `its `@pre`, where what runs for `m.notes` calls it` |
| the arm of a handler | `the type of its `k`, where the arm of `Real` for `scale.by` calls it` |
| an event or a timer | `its `@pre`, where a timer calls it`; also the type of a parameter that the event leaves to its default |
| a user, by a trigger or an app | `its `@pre`, where a user by `@on(..)` calls it`: a value of the types may still break it |

It asks every body of the LIR that stands for none of the text, so one that the lowering learns to make later is named and not silent; `tests/unasked.rs` holds that over the corpus. A rule that writes rows with an `@access` without saying who asks is called through one that the compiler makes: what it is owed is a claim of the rule in the text. A `machine` body, a `foreign` one and a generic declaration that nothing calls have a report that says so, and the arms of each handler of the program are named as a whole, for tests run them and nobody rules on what they promise. No law is `proven` whose calls can come to such a promise or such a body.

**A row that is there may still be refused.** Over rows with an `@access`, `key` at `notes[id].text = 3` says that the row is there. Who may not write it is refused with `Missing`, which is no fault of the program, as a guard is none; the report says it under the claim, unless it is shown that no call comes there, as behind `if notes[id].owner == by`. Whatever takes a call as done, as a law that says that every call succeeds, counts that refusal.

**A law is shown by its steps.** What a law asks has to be of each state or of each step, `t.states.all(p)` and `t.steps.all(q)`, or of values alone:

| Law | Is `proven` when |
|---|---|
| over values | it holds of all values of its parameters' types |
| `t.states.all(p)` | by induction: `p` holds of the world the program starts with, and every step of every rule that a trace makes, or that a caller may have called before it, leads from a world where `p` holds to one where it does. And `p` has an answer in every world: a trace of `test` may start in any that no law is false of, and a law that fails rules nothing out |
| `t.steps.all(q)` | `q` holds of every step of every traced rule, from every world that no law rules out |

**No law is shown while a call may vanish.** A step is a call that ended, with a value or with a refusal; also one that a timer makes, where the law traces its rule, and one that comes again to a rule with `@idempotent` and gets the first reply. One that is stopped makes none, so nothing that is shown of steps is shown of it, and `test` is red or blocked there. So a law is `proven` only where every call of its rules ends in a step (`src/law/ends.rs`): none of them comes to a `?hole` or a `foreign` body, every promise of whatever they call is proven too, and nothing in it recurses or has a `while`, of which nobody shows that it ends. Otherwise the law is `unknown`, with what is missing. A number that leaves the 128 bits of the interpreter stops a run too, and is not asked about: an `Int` has no bound, and `fits` says it of the rule. Nor is a text of more than 64 MiB or a collection of more than ten million items, though calls that double one come there soon, and `test` is red then; of a range that is made such a list it is, for two numbers of ordinary types are enough for one. So every proven law trusts `room (assumed)`: that no call of it is stopped for want of room. The report says it once, `--json` and the ledger at each law. A law that comes to a hole itself has no answer, and none leans on it.

Laws over states may lean on each other. All that say where the traces of a law start are asked together, of each rule that this law has steps of, or that somebody may call and that writes what one of the others reads, in whatever module it is; one that is not kept, or not looked into itself, is dropped, and what leaned on it is asked again. The report names those that a proof leans on.

**What a law leaves out is said.** A law speaks of the rules it traces, and `test` reads it the same way. Where something else writes a state that a law with an answer speaks of, a rule of another module, a timer, a rule with a `foreign` body or a deadline of a flow, `prove` names it under the law, also without `--all`, and in the law's row of the ledger, `"beside":{"m.tick":["n"]}`: nothing is said of what that does.

A law with a run that breaks it is `refuted`, an error, `F-LAW`. It is made as small as it gets, and it is one that a trace of the law can have: from a drawn world only the rules it traces are called, any other only from the first world on. Either calls lead to the world it starts from, or the report says that nobody has seen any that do: then the laws allow a world the program may never be in, and the law that rules it out is what is missing. `test` starts traces there, too. A law that is neither says which rule is open, how its step ended where it is (`it is refused with Taken`), and from which other laws it would follow that are not kept themselves. Where the search ran out it names the budget that has twice as many steps, if there is one; no answer depends on which other laws are asked with it.

**`bounded(n steps, k values)` is not a proof.** A law without one is run over everything there is, where that is little: every trace of up to `n` calls from `k` starts, each start with each value of the law's other parameters. Both numbers are counted while it runs. It takes types with few values, for every state that the law or a rule it traces reads or writes, for every parameter of those rules and of the law: ranges, `Bool`, sums and records of these, and sets, maps and sized lists of them. A number without an end, an `Id`, a text, the clock, chance or a call to the outside, and nothing is said of a bound. A trace grows while the looks last, to 16 calls at most; a length that was covered in part does not count. A law that asks of each state or each step alone needs no world twice, and where no call leads to a new one the report says that longer traces add nothing. A trace that breaks the law refutes it, with all its calls. A world that a law rules out is a start all the same where calls lead to it, also those of a rule that may break that law and that this one does not trace. Where a call is stopped, also one that would only build a start, and of a law that asks for the time of a step, nothing is said of a bound: in a trace of calls no time passes, in the program it does.

**What a body becomes.** Calls are unfolded, up to 400 for a declaration; one that recurses is a name for what the function gives, and a default that leaves itself out in a call of its own function has any value. Of a loop one round is looked at, any one: what the loop writes, in its body or in the condition of a `while`, has any value of its type before it and after it. So a claim that holds because of what the rounds have in common is `unknown`; a `@post` of the loop's function still tells its callers. A form with no terms (`Float`, bytes, a decimal nobody has rounded, arithmetic that gives a machine word, `fold`, tasks, events) leaves any value behind, and is listed as not looked into, because claims inside it are not. So is a `?hole`: what is proven around it is proven of the runs that do not come there, and names it.

**What nobody follows may have written.** A loop, an operation that calls a function for each member, and a form without terms each write more than stands there: a function value runs a text that stands where it was made. `src/encode/writes.rs` says it for all of them, on the side of too much. A piece that has a function to call or to hand on, held in a local, a list or a map, or given to it, may write what any function of the program writes, and all of that has any value from there on. Such a call is a name for its value only while nothing it comes to asks a library, chance or a `foreign` body: of one that does, two calls are two values. So an operation whose function asks one is not looked into: a list may have a member twice. A `@pre` or `@post` that calls a function it was given writes what that writes. A sum is added up one member after the other, so `fits` of `xs.sum()` asks that what is gained and what is lost each fit alone.

**It ends after counted looks.** A look is a term that the search or the audit looks at, or a step of a run of the evaluator. A declaration has 5,000 looks for each step of `--budget`, 20 million when that is left out: once for the search, of which one claim gets an eighth at most, and once for the audit. No clock is read, so every machine ends at the same claim. A claim the search had no looks left for is listed as not looked into, with the budget that gives twice as many, unless a run breaks it. An audit without looks makes no more runs, and `runs` says how many it made. What is known of a state is not looked at for a declaration that has nothing to do with it.

**The ledger.** Without an error and without a declaration named, the evidence of every promised claim and of every law goes into `spec-lang.ledger`: one line for what is proven of a declaration, one for each claim that is not, `sampled` with the runs that came to it, or `stated`, and one for each law, `bounded` with its two numbers among them. `--check` compares and writes nothing. The first line has the number of the format and the version of spec-lang that wrote the file. A file of another format is refused with both, and so is a key that nobody knows, with its line; a new version alone makes no file stale, and `prove` leaves one that says the same as it is. Two kinds of rows are no claims: `unseen`, what nobody looked into of a declaration, and `access`, where a write may be refused though its row is there.

**What a ledger loses is said.** `prove` writes the file anew, and first names each claim that stood there as proven and is not any more, with the reason: another encoder or kernel wrote the file, the text is another or that of something it reaches, or a call breaks it. In `--json` that is `lost`. The exit code stays as it is, and `--check` is red. The file has the number of the proven claims of a declaration and not their names. So every open claim of it that has no line there is named, and where more are gone than are open, as when a promise is deleted, the declaration is, with both numbers. Of an open claim nobody can tell whether it was proven or is new, unless the text and the number of claims are the same: `not proven, perhaps only new`, in `--json` `mayBeNew`. Of a file that nobody can read, `prove` says so and writes it anew; one of a later version, by its format, its kernel or its encoder, is refused with `E-LEDGER` and stays as it is.

`crates/prove/tests/corpus.tsv` has the counts of every program of the corpus that lowers, and of the todo app; `BLESS=1` writes it, and with `ONLY=<program>,..` the rows of these alone, in seconds. Its test fails when a program has other counts than its row, or no row, or a row has no program, and for every program on a difference between the terms and a run, on a proven claim that a run breaks, and on a certificate the kernel refuses. `tests/planted.rs` has false claims beside true ones that differ in a word; `tests/writes.rs` has every way in which a piece writes what does not stand there, each behind a condition that no draw meets, with a law and a `@post` that it breaks, and that the audit alone finds each where the terms forget it; `tests/terms.rs` holds what the encoder works out by itself against the kernel's reference model. `tests/version.rs` holds a digest of all that the encoder makes of `tests/encoding.slg`, a program with each form once, beside the number in `encode@n`: with other terms the number has to be another. `tests/laws.rs` does the same for laws. `tests/laws.tsv` has how each law of the corpus is known, a row for each and none besides, and no row makes up for a law that is shown and that `test` does not pass: its test runs both. `tests/fuzz.rs` writes random programs with contracts and runs whatever is proven of one on 1,000 more drawn inputs of each declaration; `tests/fuzz_laws.rs` writes programs with laws over small worlds, and holds what is said of each law against `test` and against every trace there is.

**Slow, and not in that table:** chess, consensus, platformer and sheet. The steps of a question are counted, but what one step costs grows with the declaration, so a program with large bodies takes minutes.

## Corpus

`src/corpus/` is what "any program" means for the compiler of [decision 009](../docs/decisions/009-one-compiler-any-language.md): one small program per feature of the card the engine runs, and the five design POCs ported to what the engine runs, each with the list of forms it had to cut. [`corpus/README.md`](corpus/README.md) says what each pins.

`src/bin/corpus` is the judge, a leg of `bin/check` per target: it runs every check of those programs and of every POC on the engine, on the LIR evaluator and as each printer's code, and prints the first check that differs. [`scripts/corpus/README.md`](../scripts/corpus/README.md) holds the contract a side meets.

`scripts/printed/` plants mistakes in a printed app and [asks the app's own gate](../scripts/printed/README.md) whether it sees them.

`src/bin/strangers` has [an app that calls other machines](../scripts/strangers/README.md) meet some that answer as they like, in every language.

## Generated programs

`src/bin/hunt` asks the sides about programs that nobody would write. It makes them from a seed (`scripts/hunt/program.ts`): types of types, types without fields, sums inside themselves, claims, generics, lambdas in lambdas, functions kept in lists, Options and tuples and called when what they were made of is gone, patterns in patterns, writes to parts of parts, what a part was before it was written over, rules that fail in the middle, rules that write a place they are lent, functions that are called often, with contracts that one value of many breaks, local functions that write a state, layouts in memory, with parts that another counts, places of every width read and written in one step, also in a record that is not there, events, timers, tasks that call tasks, handlers with their pretend, bodies that only a backend has, values with a label, rows of tenants and rows that a state guards, with a flow that says who moves them, and laws, with numbers near the ends of 128 bits and texts beyond the BMP. What each gives is kept in the world, so the [digest](../scripts/corpus/README.md#the-digest) of a check has it.

| It asks | A finding is |
|---|---|
| the engine and the LIR evaluator, of every program | another status, digest or code; no answer; a type error that only a run meets |
| the engine, laws that hold of every program with rows of somebody: two histories that look the same to one tenant give them the same answers, whoever changes a row has it | a run that breaks one: the checker has taken what it must refuse |
| `prove`, of each program with a write behind an equation of two arguments, a claim that nothing is written, and a test with the call that solves it | a law or a `@post` that is `proven` and that this call or another run breaks; terms that are not what a run does |
| `prove`, of each `fn` with one claim that follows from what a type says of all the rows of a guarded state, and a call of it for somebody who reads a part of them | a claim that is `proven` and that this call breaks |
| the engine with `--coverage`, of every program: then nothing is made into closures | another answer |
| every side, of the other half of them once more, when their locals share a few names (`again.ts`): then a pattern binds what one before it bound, or compares | as above |
| `fmt`, of every program | a second layout of the first, or another meaning |
| the engine, of every fourth program with other names, its declarations the other way round, in two modules, with a state nobody uses, with a `let` for each result, with what a `fn` gives for its call | another answer; two modules that are refused, once each `fn` says how it fails as the checker offers to write it |
| the engine with many jobs, and from a cache that a program nearly the same has filled | another answer |
| `edit`, a rename and another value in one declaration | a rename that changes an answer, a check that breaks and is not named |
| `view`, `edges`, `run`, `story`, `diff` and `test --coverage`, of another fourth of them | no answer, or none about a name that `view` lists; a row that `edges` prints or a state that `run` shows and that does not hold as a test; a test that a broken law brings and that is none, or green; a difference that `diff` finds to the same program in another order |
| the engine and the LIR evaluator, of every fourth program two traces of up to 400 calls for each law | as above, or more memory than 4 GB |
| `retrace`, the calls of a test of these and what they gave, written down as an app does, also with the store that an app begins with, then with another reply in the last line | a reply that is said to be wrong and is not, or the wrong one not noticed; a test it brings that is not green |
| `land`, one of these against itself in another order, with a state nobody uses and a `let` for each result | something that is said to be weaker |
| with `--target`, the printed code of a sample, many programs in one project | what the judge of the corpus calls a disagreement, a program that does not compile, or one that its own printed gate would refuse ([what a strict reader says](../scripts/corpus/README.md#what-a-strict-reader-says)). C++ is built with ASan and UBSan: a read of what is gone ends the run, though the answer may have looked right |
| with `--texts`, every command, `lsp` and `mcp`, of programs of this repository with a few tokens changed, 10,000 levels of nesting, a megabyte in one line, bytes that are no text | a panic, a hang, a question without an answer |

A program that the checker refuses is cut where the diagnostics point until it is taken (`mend.ts`), so nearly every one is asked about. A finding is cut down by the tree (`shrink.ts`): parts go, a value becomes a part of itself or the least of its type. It prints the seed, the number and the smallest program; `--seed S --only N` makes the same one again. What it finds goes into `corpus/`, or into `golden/` when it should have been refused, and then it is fixed.

`src/bin/hunt-tries` asks the check of repeated steps, `E-OPEN` ([023](../docs/decisions/023-a-call-is-known-by-its-number.md)). It draws shops whose task reads a place, asks somebody outside and books what it read, and runs each that the check lets through in the engine: once without a fault, then with lost answers: each of the first seven alone, each two of these, and as many in a row as there are tries, from each of the first four on, after which somebody starts it again. A run that lost answers and ended well has to leave the states of the run that lost none, and to have asked for the same things; and no try may fail for another reason than a lost answer. This needs no list of mistakes. The kinds that the decision names as not claimed are no findings (`UNCLAIMED` in `scripts/hunt/tries/world.ts`): they are printed with their numbers and with what somebody has to look at to be sure that one is of its kind, so a red Sunday is something new. It does not see an eighth answer that is lost alone, one thing that is asked for under two keys in every run, an answer that comes late, a crash, a rule of somebody else in between, or a task that catches a failure and does something else, and [`scripts/hunt/README.md`](../scripts/hunt/README.md#limits) names the forms that no shop has; and what the check refuses is asked only with `--refused`: of 811 refused shops of seed 0, on 2026-12-26, 404 left another world, so the judge sees one where there is one, 337 did not, or only in a text, and 70 had no run to compare. These are drawn shops, and no measure of what people write.

The leg `hunt` of the gate asks both about a fixed seed. `.github/workflows/hunt.yml` asks about another one every Sunday: `hunt-tries` about 20,000 shops on one machine, and `hunt` on four: the engine and the LIR of 5,000 programs, each printer of 180 to 500, and of these also what the printed gate asks. Beside it two machines ask the prover's own fuzzers about 5,000 programs each (`scripts/weekly/fuzz.sh`), and one holds the tables of `libs/http`, which say what host everybody reaches, against the registries of IANA they were made from (`scripts/weekly/registries.ts`). One builds an app, a server and a program without an app with the oldest tools that `spec-lang doctor` takes, and runs their gates (`scripts/weekly/oldest.ts`). One asks the printed servers of all four languages for [what takes minutes](../scripts/strangers/README.md), and one on macOS plays `src/bin/strangers` and an app that is killed, in Rust and TypeScript. The fuzzers and the tables are red as well when they had nothing to ask, and so is every hunt: when the engine, the LIR, `prove`, a named printer or the texts gave no answer at all, or fewer than `--least` needs; on Sunday that is half of what they gave before. The last line of a run, with `--json` one object, says for the engine, the LIR, `prove` and each printer how many programs it was asked about, how many got no answer, how many of the others have a write that only a rare call meets, and in how many of these that call breaks a claim. With `--forms` it prints for every form of the language with which others it met, in one declaration or in two of which one names the other, in how many programs, and of how many of these `prove` was asked; and with which it never did: there nobody has looked. What is found by none is not shown to be right: the sides share the parser, the names and the types, so an error there is the same on every side.

`.github/workflows/windows.yml` runs the tests of these crates on Windows every Saturday and with the rehearsal of a release, but for those of the four printers, which run what they print.

## Proof that the tests can fail

`crates/cli/tests/mutations.rs` applies one edit at a time to `pocs/todo-app/src` in memory, runs its checks with the default seed and counts, and records which failed:

| Mutant | Caught by |
|---|---|
| `next_no = no + 1` → `next_no = no` | law `numbers_below_next`, tests `numbers_start_at_one`, `numbers_are_never_reused` |
| `done`'s two guards swapped | property `unknown_numbers_are_refused` |
| `t.status == Open` → `true` in `list` | test `list_ranks_urgent_first` |
| `tasks.remove(t.no)` dropped from `clear` | law `clear_keeps_every_open_task`, test `clear_removes_only_done` |
| `reopen` guard checks `Open` | test `done_and_reopen_move_once` |
| `done` sets `Open` | test `done_and_reopen_move_once` |
| `rename` keeps the old title | test `rename_keeps_the_rest` |
| `remove` without its guard | property `unknown_numbers_are_refused` |
| `tasks.remove(no)` dropped from `remove` | test `numbers_are_never_reused` |
| `stats` counts everything as done | test `clear_removes_only_done` |
| `has_tag`: `none => false` | test `list_ranks_urgent_first` |
| `rank` by number first | test `list_ranks_urgent_first` |
| `!high` badge misspelt | case `line`, tests `list_ranks_urgent_first`, `list_all_and_by_tag` |
| tags accept `_` instead of `-` | case `is_tag` |
| titles up to 2000 code points | test `the_shortest_and_the_longest_that_fit` |
| `add` stores `Normal` whatever the priority | test `add_keeps_what_was_said` |

The test fails if a mutant's fate changes. None of these survives; one that did would stand here with the reason until a test or a law catches it.

## Agreement with the reference parser

- Every `slg` fence in `docs/` and `README.md` and every `.slg` of the POCs, the corpus and `libs/` parses (leg `parser-diff` of the gate), as with `scripts/slg/check.py`.
- `src/bin/lark-diff` mutates those texts and compares which mutants each parser rejects. After the last parser change: 8 seeds × 5,000 mutants plus 1 × 3,000, identical rejected sets every time. Earlier runs found three disagreements, each now reproduced (see `crates/syntax/src/parser/mod.rs`): `pub` is a keyword right after any path; statement keywords are keywords right after a value; lexing restarts after a split keyword (`else100%`). Caveat: random token edits, not a proof of equal languages.
- The lexer uses Python `re` character classes for `\w`, `\d` and `\s`, generated from CPython 3.15.2 (Unicode 17.0.0) into `crates/syntax/src/unicode_tables.rs`. A reference checker on another Python can differ on letters new to Unicode.

## Findings in the todo program

- Traces from random lawful worlds find a missing state law: without `stored_under_its_number`, `clear_keeps_every_open_task` is false after `board.done(47); board.clear()`, from a world where `tasks[47]` holds `Task(1, ...)`: `clear` removes by `t.no`, not by key. No rule reaches that world, and nothing else excludes it. The engine then offers `t.states.all(w => w.tasks.keys.all(k => w.tasks[k].no == k))`, which is that law.

## Findings in the platformer program

- `hop.screen.present` calls `world.view()`, so it reads seven states of `hop.world`, and a `pub` rule writes all of them in `@uses` ([30](../docs/idea/30-type-rules.md#8-effects-and-failures)); the check stage refuses the program without them and offers the line.
- One check is blocked: `hop.tests.edge.touch_matches_raylib` reaches `raylib#CheckCollisionBoxes`.
- A drawn world whose stage is a real level showed what the program left unsaid: seven laws stopped or were false from a crawler whose beat ended outside the world, and from a hero in the air at the edge of it. The beat ends where a coordinate can, by its type, and three laws of `hop.world` say the rest: where a fall may be, where a jump may start, where a crawler is. The laws that say what every world is trace every rule that writes what they read, the private `lose` too, so they stand in the module that owns it; and of the 100 traces of each law that start from a drawn world, all find a lawful one (seed 0).

## Settled in the card

Questions this engine raised that `docs/idea/01-language-card.md` now answers, implemented as written there: a step's `reply` is `Ok(v)` or `Err(e)` (`fail(...)` is no pattern; the diagnostic offers the `Err(...)` edit); `event` is the call (`s.event.no`, `s.event.is(board.clear())`, unwritten arguments match anything); a rule's name is its event type, so `type Change = a | b;` names a set of events; a failure while evaluating a guard's condition gives that guard's error; core free names are not reserved, but a body whose local took one cannot call it; traces also start from any world the types and laws allow; `pub` is enforced across modules (`E-NAME-PRIVATE`); `@given` sets only its own module's state, and another module's world is named as that module's test.

## Open choices the engine made

Each is a place where the docs allow two behaviours, or decide one the engine does not have. The engine picked one.

1. **What needs `pub`.** [30](../docs/idea/30-type-rules.md#2-names-and-use) says another module's name must be `pub`. Chosen: types, constants, `fn`s and rules need it; tests (named by `@given`) and states (read by tests and laws, written only by their own rules) do not, because the grammar gives no way to read a world otherwise and the program reads `board.tasks` from its scenarios (`scenarios.slg`).
2. **The name of a check.** No doc gives one. Chosen: the declaration's path, and `<path> case[<i>]` for row `i`, from 0, of a `@cases` table; the judge compares checks by it.
3. **`out` without `use cli`.** `scenarios.slg` reads `out.text` and its module has no `use cli`. Chosen: a library handler's `test` operation (`out.text`) is available to every test of a program that loads the library; any other operation (`out.line`) needs a `use` of a library that offers the handler in the caller's module (`crates/ir/src/lower/library/uses.rs`, `effect_of`).
4. **`out.text` in a test started from another test.** Chosen: it starts empty in every test, for it is a record. What a pretend holds goes on where a test starts from another (26) but for state that only operations of a test read and none of them changes, and to which the calls of a program can do nothing that is refused for what it holds (`ir/src/records.rs`). So no program can tell that it began anew, a test asserts what it has said itself, and two tests that both print can start a third. `http.calls` is one beside `http.reply`, which is none, in one pretend. A state that an operation of a test clears is none either: what a test did to it goes on. The LIR carries it (`Pretend.records`), so no side finds it out by itself.
5. **Which laws a lawful world must meet.** The card says "the laws". [06](../docs/idea/06-logic-and-tests.md) narrows it to the modules of the traced rules. Chosen: a module's laws are those that trace a rule of it, wherever they are written, and of them only the state laws whose `Trace` names every rule that may be called from outside and writes what they read; other law parameters are generated once for each world drawn.
6. **An item that is an Option.** [28](../docs/idea/28-standard-library.md) says that `else` behind an item is for the failure alone. Chosen: an item is what an index gives, and every member of a core type that fails with `Missing` (`crates/types/src/infer/expr.rs`, `is_item`); a field `first` of a record is none.
7. **Claims are monitored, not only obligations.** The engine checks claims, fields of records and variants included, on every argument and result of a `fn` and rule, every record or variant built, every state write and every `@given` value; a broken claim is `E-CLAIM`, never a refusal.
8. **Evidence of one example.** The card's ladder has no level for a single run; cases and scenarios print `example`.
9. **Defaults in generated calls.** Traces and properties generate every parameter, defaults included.
10. **Printing data in text.** [28](../docs/idea/28-standard-library.md) says `"{x}"` prints any data without a format. Chosen: Text raw, anything else as spec-lang source (`Some("a")`, `Set(1, 2)`).
11. **`Int`.** The language says unbounded. Chosen: 128 bits, checked, in the engine, the LIR evaluator and all four printers, stopping with `E-RUNTIME` outside them (`corpus/overflow-everywhere`).
12. **Order of `Option` and `Result`.** Declared order: `Some(_) < none`, `Ok(_) < Err(_)`.
13. **`it` binds to the nearest library call that takes a function** (`filter`, `map`, `sort`, `all`, ...), found by name, before anything is typed: in `sort(rank(it))` the lambda is `sort`'s argument, not `rank`'s.
14. **`spec-lang build` runs parse and check, not the tests.** `spec-lang test` is the gate before a build; a build of a red program is allowed.
15. **A check blocked by a `foreign` body does not make the run red**. The card says foreign evidence starts at `assumed` and a hole runs until reached, then Blocked; neither says whether blocked fails a gate. Chosen: `B-FOREIGN` is counted (`N checks: P passed, F failed, B blocked`), listed with its diagnostic, and exit stays 0, also under `--deny warnings`; `F-BLOCKED` (a hole, a failing parent) still fails.
16. **`keys.read` on a `fn`.** E-Kind in [30](../docs/idea/30-type-rules.md#8-effects-and-failures) allows a `fn` only `s.read`; `pocs/platformer/src/hop/screen.slg` puts `@uses(keys.read)` on `fn`s. Chosen: a `fn` may read the world (`.read` world effects) and never write it (`E-EFFECT-KIND`, `crates/check/src/effects.rs`, `check_uses`).
17. **Which `fn`s must write `@uses`.** [30](../docs/idea/30-type-rules.md#8-effects-and-failures) says every `pub` declaration; the todo program's `pub fn`s read state with no `@uses`. Chosen (`crates/check/src/effects.rs`, `check_uses`): whatever writes `@uses`, a private rule too, must list every effect, state reads included, and `@uses()` says there is none; a `pub fn` without it must write one only for a world effect.
18. **A foreign declaration's effects are its `@uses`, taken as written**: a foreign body never writes spec-lang state (`crates/check/src/effects.rs`, `foreign_uses`). Any label begins with a state or a handler that is loaded: one of a loaded library the module does not use, or of nothing, is `E-NAME-UNKNOWN`, with no hint at libraries not loaded, since those are never read.
19. **Start worlds never come from a rule that can reach a `foreign` body** (`crates/testing/src/trace.rs`, `prefix_rules`): a law over rules that never reach one is not blocked by a sibling rule of its module that does; a traced rule that reaches one still blocks the law.
20. **Which apps have a library's shape.** Chosen: the shape whose parameters the app names, among those of the libraries its module uses; an app that names none of any has the one shape that asks for something (`crates/ir/src/lower/decl/app.rs`, `app_signature`). An app with the parameters of two shapes is `E-KIND-FORM`. A module that uses `cli` and `game` cannot write `@bin`, which both declare (`E-NOTE-AMBIG`), and says which it means with `use cli.bin;`. `out` is `cli`'s handler, which `game` offers (`use cli.out;`), so `out.line` is one effect with one pretend whichever library brings it.
21. **Rates.** `game` declares `tick(rate: 1Hz..=1000Hz)`: a whole number with that unit, in that range (`libs/game/vocab.slg`); `tick(5s)`, `tick(60)` or `tick(0Hz)` is `E-NOTE-ARG`. Units are compared by spelling, never converted.
22. **A default or constant that reaches a `foreign` body is not checked by the check stage** (`crates/check/src/defaults.rs`); each check that uses it is blocked.
23. **A foreign rule runs its `@guard` clauses before it blocks** (`crates/engine/src/interp/rule.rs`, `rule_body`); a refusal by a guard is an ordinary refusal.
24. **A note's body.** [09](../docs/idea/09-vocabularies.md) writes `note page(...) = page_policy;`. Chosen: `= name` is for a trigger and names the `fn` that says when it falls due; `= foreign engine "..."` is for a library, whose meaning the toolchain knows; `{ ... }`, a note that stands for declarations, is `E-UNSUPPORTED`. A note without one is data for a runtime.
25. **Where a note stands.** Chosen: on the kinds its `@allows` lists, a trigger only in `@on` of a `rule`. The arguments are kept as data on whatever carries it (`DeclInfo.words`, `AppDecl.notes`); a printer reads those of an `app`.
26. **What a pretend is told, and what it remembers.** `handler Late(by: Int, all: mut List[Text] = []) = { ... }`: a parameter written `mut T = start` is its state, any other is configuration, which `@given(Late(by: 3))` gives. In an arm, `handler.op(params) -> x;` binds the operation's parameters; for a `rule` operation `x` is a statement (`sent.push(text)`), for any other the reply. It changes what the pretend remembers and no `state` of the program, which only rules write (`E-STATE-FOREIGN`). Which pretend answers when a test names none must not hang on the order of declarations: it is the only one of the handler's own module that needs to be told nothing; where there are two, a test names one (`E-NAME-AMBIG`). A test that starts from another has that test's pretends as they were at its end, told and holding what they did there but for their records (4), and the faults that were still to come; those it names itself begin anew in their place. Before 1.0.0 they all began anew, for no reason that was written down, and a test that only told a handler something, `test refuses = { http.reply(402); }`, gave nothing to who started from it.
27. **Which project a command means**, when it names none: the nearest directory upward with a `spec-lang.lock` (`crates/verbs/src/project.rs`, `Project::nearest`). A single word that is both a directory and a name is the directory (`crates/cli/src/args.rs`, `project`): `view --as pseudo . todo` names the module.

28. **A check whose runs end differently.** One that failed decides (refuted, an error or a spent budget, the lowest number first), then one that met a `?hole` or a failing parent, then one that met a `foreign` body (`crates/world/src/outcome.rs`). A trace that stops part way is judged on the calls before.
29. **What a kept counterexample may do.** Chosen: a check fails when a case of an earlier run still breaks it, though this seed would not draw that case. `--no-cache` asks what this seed draws.

30. **What a name means to `test`** (`crates/verbs/src/test/choice.rs`): a module and all below it, before a declaration of that name; a declaration stands for the checks that name it, as in `view`, and not for the laws that would draw on it.
31. **What nobody exercised.** Chosen: `bodies`, `guards` with their edges, and `branches`, of the program's own `fn`s and rules; the edges of flows, `assumptions` and `refusals` of [06](../docs/idea/06-logic-and-tests.md) are not listed. A way that a drawn value went counts as gone, and `derivedOnly` names the refusals no example came to.
32. **Where `--find` starts.** Chosen: at worlds that calls have reached. A drawn world would answer "how can this come about" with itself.
33. **When a mend is one.** Chosen: the check passes and nothing fails that passed before. An edit is never offered for what it says, only for what the checks say of it, and `effect` stays `unknown`.
34. **Who may emit and who may listen.** [26](../docs/idea/26-program-structure.md) listens to another module's event that is not `pub`. Chosen: any module listens to any event; only a `pub` event is emitted outside its module (`E-NAME-PRIVATE`), and only a `rule` emits (`E-EFFECT-KIND`; `crates/ir/src/lower/decl/event.rs`).
35. **When a test has settled.** Chosen: after each call a test makes, everything it caused has run before the next step, the order of what may overtake drawn from the seed, the test's name and its arguments. A listener's refusal does not fail the test; a test that fails names it (`crates/engine/src/machine/`). More than 100,000 turns after one call, or in one `tasks.drain()`, are `E-RUNTIME`, which names who in the last 1,000 of them left as much under way as there was (`crates/world/src/turns.rs`).
36. **What a trace does with events.** Chosen: deliveries are steps of the trace, late, again and overtaken; a rule that listens to an event the trace emits is not called by itself; nothing is under way where a trace starts (`crates/testing/src/trace.rs`). A counterexample shows deliveries as what `runs by itself`, and as a test only where one that delivers all behind each call breaks the law too, since no test decides their order.
37. **Several items in one `@given`.** Chosen: a test gives the modules whose states it left other than they began, compared by value, so one that lit a lamp and put it out gives nothing; two items that disagree about a module are `E-WORLD` (`crates/testing/src/given.rs`), and so are two tests that ran another pretend for one handler, unless the test names its own. The LIR refuses a test after another item: its evaluator and the printed runtimes would let the last one win.
38. **What a world draws from.** Chosen: a seed made of the base seed, the test's name and its arguments, or the law's name and the trace's number; a test that starts from another one goes on with that one's. `random.int(r)` takes two words of it whatever the range is. A rule that fails gives back what it drew, so `roll() else roll()` rolls the same number twice (`crates/engine/src/machine/random.rs`).
39. **How often a commit may lose.** The card says "its retry bound". Chosen: the fifth loss in a row fails `Contended` (`crates/engine/src/machine/commit.rs`).
40. **When `@idempotent` takes its key.** Chosen: once, before the guards and the body, so a body that changes what the key is made of does not move its reply; every argument counts, defaults and `by` included (`crates/engine/src/machine/replay.rs`).
41. **What falls due at the same instant.** In a test the one that stands first in the source comes first, as the card says; in a trace any of them, and a call may come between, so no law leans on the order. A counterexample names the ones that were due together (`crates/engine/src/machine/clock.rs`, `crates/testing/src/law/render.rs`).
42. **When time passes in a trace.** Chosen: when a timer calls a rule of the trace, or something that runs in it reads the clock; by the times the program itself writes, one nanosecond more or less, or any length up to twice the longest; one such move ends once 100 things have fallen due, or a timer of a second beside a time of a week would never be done. A timer's rule that changes no state, refuses nothing and makes nothing run is no step, and counts among the 100; one that only emits to a listener is a step (`crates/testing/src/trace.rs`).
43. **Setting the clock.** Chosen: `clock.at(t)` jumps, also back, and what lies between does not happen; each timer is due next at its first time after `t`. Two items of one `@given` that set it to different times are `E-WORLD` (`crates/testing/src/given.rs`).
44. **Several `@on` on one rule.** Chosen: each of them calls it; the same trigger twice is `E-NOTE-DUP` (`crates/ir/src/lower/note/trigger.rs`).
45. **What `@access` reads.** [30](../docs/idea/30-type-rules.md) joins the effects of all parts, and every program of the design leaves out of `@uses` what `@access` reads. Chosen: it is not in `@uses`, and a clause may read states and the time and do nothing else, where a guard may also read what a handler answers (`crates/check/src/effects.rs`). **Whose rows a rule writes.** The rows of a state with `@access(who -> what)` that a statement names are written whatever they held: a write that changes nothing is refused like any other, for its answer would tell what the row holds. A statement on the whole state writes the rows that differ after it. The refusal is `Missing`, for a new row too. A rule without `by` writes for whoever called the rule that calls it; the listener of an event, a timer and a deadline write for nobody, and so does a test's `@given` (`crates/engine/src/machine/rows.rs`).
46. **Which rule must say who may call it.** The card asks for `@access` where someone can call in; whoever uses a command line is no caller. No library says yet which of its triggers have one. Chosen: a rule that a trigger or an app opens to the outside and that has a parameter `by`; one with neither has nobody to ask about. A call in a test asks `@access` as any other and needs none.
47. **What a refusal tells.** The caller gets the error alone. The report of a test that fails names the clause that refused, since `NotFound` can come from any of them (`crates/engine/src/machine/access.rs`).
48. **Which writes are moves.** Every statement that writes is looked at by itself. One to the field of the flow is a move, also to the variant it holds; one around it, of a record or a map, moves each record whose variant differs after it; one that appears or goes has not moved. The move is of the innermost rule whose body has the write (`crates/engine/src/machine/flow.rs`), as the LIR means it ([README](crates/lir/README.md#flows)). **When a record leaves by itself.** `after: 7d` counts from when the record took its variant. A rule that writes the field, also with the variant it has, a record that appears and a `@given` begin the time; a call that is refused does not. What falls due is a commit that nobody called: no `by:` is asked, and the claims around the record hold after it as after any write, else the check stops with `E-CLAIM`. Of two times out of one variant the longer is never reached, so the second is `E-FLOW-EDGE`, as are no time at all and a variant that holds data. `clock.at` makes nothing happen: what it passed over is late, and happens when time next passes. `tasks.drain()` takes the deadlines that come before its last run (`crates/engine/src/machine/clock.rs`, `flow.rs`). A law sees one as a step, `Life(1, to: Expired)`, which no pattern can name.
49. **When `by:` of an edge is asked.** Chosen: before the guards where the parameters name the place and the body certainly writes it, else at the write, of the record and the world as they were before it. A subject that fails says no. A move that is not legal is no question of who: `IllegalMove`, asked of nobody.
50. **What the check stage says of a move.** Chosen: `E-FLOW-MOVE` for a variant that is written out and that no edge of the rule leads to, from whatever the field holds, and for a rule that writes the field and has no edge. What only the run knows is asked then.
51. **What a second try may do.** `@retry` does every step again. Chosen: `E-OPEN` for a rule that is a step and, without `@idempotent`, emits, starts, adds to what is there, writes under the clock or a drawn number, or reads a state that a step of the task writes; also for a start of a task without a key (`crates/check/src/repeat/`). `@assume("why")` on the task answers it, and every report lists that. **What a step is called with** is looked at where it says which thing is meant: `E-OPEN` too for a key of `@idempotent` and the key of an entry that the step writes, where it is made of chance or of the clock; `each_try(n, attempt: run.attempt)` says itself that each try is another. **A call to the outside**, by `@known_by` of a library, has a key of its own or the number of its step, and that stays so ([023](../docs/decisions/023-a-call-is-known-by-its-number.md)): `E-OPEN` unless it is known that the next try has the same. Known is what is made of arguments, constants, states that no rule writes and the kept replies of rules with `@idempotent`; a state that only others write is not, nor is what somebody outside answered. An item of a list that stands in a state is known by itself where it is a number, a text or an id, and a record by its fields of type `Id`. Without a key of its own a call is not asked with what is chosen out of such a thing, `due.first`, or with a number that a step of the same task writes: the number of the step is then of another order. **What a step is given** that hangs on a place which it or a later step writes, `until[m]`, is another in the next try, and is `E-OPEN` where something behind the step may fail (`crates/check/src/repeat/last.rs`); not so an item by itself, and a record that is saved with other fields changed, where it goes back to the entry that it was read from (`crates/check/src/repeat/tries/entry.rs`): anywhere else each field of it is written. A step that writes what an `if`, a `match`, a loop around it or a guard of the task hangs on is asked too whether that way is done with it (`crates/check/src/repeat/tries/skips.rs`), and one with a key whether a step before it, without one, writes at the same place and undoes it in the next try. This asks each task with `@retry` or `@idempotent`, however its try ended, for whoever starts it after a failure begins again; that a call asks again in the same try, or for two things under one key, is asked of every task, and there two keys of its own are refused as well where the first call had no answer.
52. **What a test sees of a run.** Chosen: a call of a task is one try, and its failure is the reply, but where the run of its key lives the call joins that and has its end; a run that was started fails for nobody, and `tasks.dead` has it. A test may end while a run waits for its next try, with the warning `E-PENDING` when it does not ask about its tasks; one that starts from it goes on with that run.
53. **`@within` of a task.** Counted for each try, from its first turn, and asked before each new step; `over: stop` ends a task without a result. The default only reports. In a test no time passes within an attempt and in a trace any does, so neither says whether the limit is kept: `spec-lang test` lists it as `stated`, with `@assume`, and warns of nothing.
54. **The numbers of runs.** A run without a key is called `#n` in `tasks.dead`, by the number of its start among all starts, those of calls in a test included.
55. **What a fair end is.** The card says that `eventually` and `within` assume fair scheduling. Chosen: after the last step nobody calls, no fault comes and of several things the first runs; the watch ends when nothing can change, after 1000 things that fell due, or 10,000 where the law says for how long it asks, or once the worlds that came hold 512 MB (`crates/testing/src/tail.rs`). A law that is open then is `F-BLOCKED`. It is asked of the whole trace and not of each prefix, so its traces are drawn with any length up to `--steps`. Under `within` the clock is fair too, before the last step: time passes only while nothing waits (`laws::is_prompt`), and the evidence says "each with a fair clock and a fair end".
56. **Which faults are derived.** Doc 06 asks for a crash, a lost reply and a second trigger for every task. Chosen: four runs of the traced rules, each followed alone and then again with one fault at each of its first eight calls to the outside, an outage from each on among them; `crash` only where the law traces it (`crates/testing/src/faults.rs`). They are counted apart from the drawn traces.
57. **What stands in the braces of a type.** Chosen: `fn`, `rule`, `law` and `test`, of a record, by one name each; a program's own come before those of the language, so a type with a rule `insert` has that one. The typer finds the member and writes the call into the program (`crates/types/src/settle.rs`), so nobody behind it asks what stands after a dot.
58. **When a lent place changes.** Chosen: when the call has succeeded, one place after the other; `E-PLACE-ALIAS` keeps anybody from seeing the difference to a change in place (`crates/check/src/places.rs`). Two indexes are two places only where both are literals that differ. A rule with a `mut` parameter is in no trace and behind no `@on` or `@idempotent`.
59. **What a `machine` body means to the interpreter.** Chosen: what its text means as a block, on values: every width, claim and index is checked, and no address is ever read. What a chip adds stays `assumed`.
60. **When a value is owned.** Chosen: from the `return` of a plain value in a rule that gives `own T`, which the world counts by type and content (`World::live`); two with one content are two. In a `machine` body, what reads an owned local ends it; above, reading does not, and a value may stay with nobody. A call that fails gives back what it was handed. A trace hands on only what is owned in its world, and a rule that wants more than there is is not called (`crates/check/src/own.rs`, `crates/testing/src/owned.rs`).
61. **What allocates.** Chosen: whatever makes, grows or keeps a second one of a value of any size: a text put together, a collection with something in it, `push`, `insert`, a key that may be new, a member whose result is one, a copy into a `var`, a state, another value or the result; and an event, a started task, a function that is kept. A text that is written out, a constant and what is only looked at do not. What nobody can look into counts as if it did, until its own `@alloc(none)` says otherwise, which `test` lists as stated. It speaks of the body: what a backend adds, an undo for a rule that may fail, is for the backend to keep: a printed check carries the note as data, and an app that comes to one is refused (`crates/check/src/budget.rs`, `crates/lir/src/plan.rs`).
62. **How many items an array has.** Chosen: its type says so, and `Array(fill: x)` and a list literal take the number from where they stand, else `E-TYPE-AMBIG`. A size computed from a value parameter tells nobody that parameter: it has to follow from another argument or be written, `twice[3](7)`. An array is read as a list; an index outside is `E-CLAIM`, which no `else` handles. A `state` without a value starts at zeros, at `false`, and at the defaults of a record that has one for every field (`crates/ir/src/lower/decl/data.rs`). At most 2^20 items.
63. **Who reads an atomic place as it is.** Chosen: a law and a test, beside which nobody else runs; elsewhere a read names its order in a `machine` body, a copy of a record that holds one is refused, and `=` is no `store` (`crates/types/src/infer/atomic.rs`). To the interpreter one core runs, one step after the other, so each order gives the same: what a chip may reorder no law here sees.
64. **What a device does in a test.** Chosen: its registers begin at 0; what a rule writes stands in the register until the device, a statement of the test, puts something else there; reading clears nothing. In a trace each register that can be read is changed before a call, every other time, to any value of its type. What was written is part of how a world came to be and not of what it is, as time is (`crates/engine/src/world.rs`).
65. **What may stand behind an access.** Chosen: nothing that can fail, wherever the rule or one it calls may have accessed a device before (`crates/check/src/devices.rs`); what an `else` handles does not count, and what stops a check, such as a broken claim, is no failure.
66. **`-> fail Full;` of an error with data.** The card shows a test that names the error and no data. Chosen: a bare name asks for that error whatever it carries; with parentheses every field is compared, as `Full(3)`.
67. **Which `http` of two.** A library may have a task and a test handler of one name. Chosen: in `@given(..)` the handler is asked first, everywhere else the module.
68. **Whose a row is, and who may have it.** Chosen: `@tenant` stands on a record alone. Whoever has a parameter `by` is answered, a `fn` and a private rule too, by the reply and by whether the call ends, for whatever reason: a contract that is broken after the body and a value that is none of its type count as a guard does; what has none and no `@access`, and no trigger or app opens, hands its rows to whoever calls it. A row by a key that is not known to be the caller's is refused where it is read, for that it is there is told. A state in which rows stand in anything but a `Map` to them may give rows of anybody. Two records with a field of one type and one `of:` have the same tenants. Where in the text a declaration stands changes neither the verdict nor the message (`crates/check/tests/orders.rs`). Under an id that `Id.fresh()` made just now nothing stands, so a row put there moves nothing of a `flow`. That a row stands under the `id` it has is taken as known where every write of the program keeps it (`crates/types/src/tenants/`; [018](../docs/decisions/018-a-tenant-is-checked-never-filtered.md)).
69. **What the numbers of `bounded(n steps, k values)` count.** [04](../docs/idea/04-evidence.md) has `bounded(k)` for any scope. Chosen, for a law over traces: `n` calls in the longest trace, `k` starts times the values of its other parameters, both counted while they run (`crates/prove/src/law/bounded.rs`). A law over values has 0 steps.
70. **What a law without a proof makes of a world nobody has seen.** Chosen: what `test` does. A step that breaks the law from a world that no law rules out refutes it, though no call may lead there; the report says so, and the law that is missing is the way out (`crates/prove/src/law/trial.rs`).
71. **What a layout says of its bytes.** Chosen: the fields one behind the other, and nothing between them; `@at` and `@size` say what that comes to and move nothing, so a build that comes to another number is `E-LAYOUT`. Without `@size` a layout is as long as its parts. Bits fill from the lowest one of a byte with `@endian(little)` and from the highest with `@endian(big)`, and a run of them ends with a byte. A name that begins with `_` is no field: it is written as 0, and `decode` does not look at it (`crates/ir/src/lower/decl/layout`).
72. **What `decode` refuses.** Chosen: another length, a `Bool` that is neither 0 nor 1 and a part that breaks its claim, all with `BadLayout`, a failure, for the bytes come from outside. A record whose parts do not say how many they are is made by no outside: that is `E-CLAIM`, where it is made, so parts that depend on each other change in one `.with(..)`.
73. **How many a layout may count.** Chosen: `Array[T, n]` and `Bytes[n]` take an unsigned word that stands before them, by its name, and a list has no other bound than that word; one inside another layout is refused, for the outer one would not know where it ends.
74. **Whose note a name is.** Chosen: the language's where that may stand, as `@size` on a `layout`; on any other kind a program's own note of the name counts, so a language with one more note takes no word from anybody (`E-NOTE-ARG/over-parameters`).
75. **When a law gets more traces than it was given.** Chosen: when all of them passed and every call of some traced rule was refused; then as many again, up to four times, until a call of each such rule was accepted (`crates/lir/README.md`, Going on). Every backend does it, for a counterexample found there counts as any other; the digest is of the first ones alone. The alternatives, a warning at once or more traces for every law, leave an honest program red or make each run slower.
76. **A constant that comes to a hole.** Chosen: it is no error of the check stage, like one that comes to a `foreign` body; each check that reads it is blocked. Else a program with a hole in a `fn` that a constant calls would not check, and nobody could ask what fits there.
77. **When two bodies for a hole are the same.** Nothing decides it. Chosen: when `diff` finds no drawn call on which they differ, the longer one is counted and not shown; it can still differ on a call that was not drawn.
78. **What a member pays that makes many values.** Chosen: a step for each before they are made, for the parts of `split` and for a range that becomes a list, as for `.list` and `.sum()`. A `for`, a `fold` and a method with a function written there take the numbers of a range one by one and pay for their rounds alone. So the limit of steps holds for all of them.
79. **What a trace is about.** Chosen: of every four traces two are drawn from all there is, as ever, and two are *close*: some of the rules, one to three things of each type that a state is kept by, and mostly the next moment that is due or kept (`crates/lir/README.md`, Close traces). Measured on planted mistakes, 20 seeds each: a rate limit that lets one too many in is found in one of 4 traces, before in one of 38; a library that calls a copy held when the hold is over and the timer has not come yet in one of about 1,200, before by one seed alone, in 20,000 traces; none is found clearly less often (the shop of the Limits below in one of 423, before in one of 357: 20 seeds do not tell these two apart). With eight traces of each law `spec-lang test` of the sheet takes 11 % fewer instructions, of the platformer 1 %. All traces close would lose what only strangers to each other show. A refused call that is made once more finds that library's more often still, and was left out: it costs the sheet a tenth more, and a calendar with more bookings took several times as long.
80. **How long a trace gets.** The card leaves it open. Chosen: up to `--steps` choices, and a trace that has 2,000 steps gets no further one (`crates/world/src/choice.rs`), and the law is asked of what is there, so nobody's trace is too long to pass. It is counted in steps, for every side knows those, a printed test too, and none its memory. What one choice causes beyond 256 MB ends the check: that is a chain without an end or one of tens of thousands of steps, or a state that grows too large to be kept once for each step (`crates/world/src/kept.rs`).

## Limits

- While checks run, a text of more than 64 MiB, a collection of more than ten million items and a value of a type that holds itself with more than ten million parts, each counted as often as it is reached, are `E-RUNTIME`, and making a large one costs steps by its size (`crates/world/src/room.rs`). A printed program has the memory of its machine.
- A trace keeps the world after each of its steps. What two worlds share is in memory once, but a map or a set that a step changes is copied whole, and so is a text. So a trace of 2,000 steps, each with one entry more in a map, holds 370 MB, and every thread has a trace of its own. A single call that causes a chain of steps ends with `E-RUNTIME` after some 1,600 such steps, or after some 32,000 where nothing grows. Give such a law fewer things to do in one turn, or run it with `--jobs 1`. What `t.within(..)` and `t.eventually(..)` ask for is kept as well, up to 512 MB: a law that asks for an hour of a timer that writes to one of 3,000 entries each second is blocked.
- **These limits are for each thread, and nothing bounds all threads together.** `spec-lang test` takes as many as the machine has, up to eight for each check, and what a trace has given back its thread keeps: that law with 3,000 entries took 4.4 to 4.6 GB on eight threads (2026-12-25, the build of the tests, with the allocator of glibc and with that of the release, one run each). So a machine with 32 threads may need four times as much where four such laws run at once. With `--jobs 4` it took 2.4 GB. What shows only after more than 2,000 steps no trace finds; a test goes as far as its `clock.advance` says.
- **Beside a quick timer the traces of a law see hours and not days**: a move of the clock ends once 100 things have fallen due, and a timer that finds nothing to do is one of them. What a rule does after four days is then in a trace only where a drawn start holds something as old, else a mistake in it leaves the law green. `spec-lang test` says so (`E-VACUOUS`), but not of everything: not where the length is no literal and no constant but comes out of a state or a parameter, not where a `==` asks for the time, not of a longer time in a law whose rules have come to all of theirs, and not of a rule that another law sees get there, nor, in a run of some checks, of any rule. An old moment in the world of a `@given` counts as seen, whatever it is of.
- A trace of 2,000 steps and 100,000 turns of what one call causes are the end in the checks of a printed project too. What bounds memory is the interpreter's alone, the size of a value and what the steps of a trace hold: on 2026-12-25 a list that was doubled for ever took 3.0 GB in TypeScript before the run failed, and more than 3 GB in Ruby, where it was ended from outside. They also watch what comes after a trace to its end, whatever that holds: a law that is blocked here for it may be answered there.
- The step budget counts what is evaluated, and not all that an operation looks at: a comparison, a search, a sum or an `insert(0, x)` of 10,000 items is as dear as one of ten. On 2026-12-25 an endless loop over one of 24 such operations did not come to the end of the budget in 12 s.
- That the arms of a `match` leave no value out is checked against the type that is written: a claim `where` narrows nothing, so a value it rules out needs an arm too, and so does each number of a range that was bound to a name on the way.
- A type is spelled out wherever it is stored, so a text that nests pairs of pairs of pairs takes twice the time for each level. Written types and lists do not.
- Sampling, not proof: 200 traces of 40 steps found every mutant above that a law can see, and nothing says they would find a deeper one. The two surviving mutants show what the suite does not cover.
- What a trace hardly finds, measured on planted mistakes with 20 seeds each (2026-12-24). One that shows only at a kept moment plus a length, to the nanosecond: a shop in which an unpaid order lapses after more than 48 hours, not after 48, is found by one of about 400 traces, so 200 miss it more often than not. And one that needs several calls about the same thing, in one order and within a short time: a library that lets a member wait again in the hour between the end of a hold and the timer that clears it, and so loses a copy of the book, was found by no seed, neither with 200 traces nor with 2,000. From a test in which a copy is held already (`@given`), 2 of the 20 found it with 2,000. `spec-lang edges <rule>` prints the call behind each, the last that is let in and the first that is not, but somebody has to read it; `test --mutate` names the comparison of the first as one that no check notices. What is found is worth a test of that moment.
- A drawn start world has no owned values, so a law that counts them admits only worlds that owe nobody any.
- Not every red law prints a test to keep. Of 1,021 that a planted mistake turned red, 421 did, each taken as it was pasted and red. 443 print none because calls and an `assert` cannot say it: most are about time, a delivery or what comes after the trace. 157 could be said and are not written yet. Measured 2026-12-25 with `crates/verbs/tests/pasted.rs`, two of six parts of all its mutants. They are mutants of the corpus, which tries every form of the language, and of two proofs of concept; the share in ordinary programs was not measured.
- Lawful worlds come from rejection sampling: a law that few random worlds meet leaves most odd traces starting reached (the count is in the evidence, and the laws that rejected them all when it is 0). The missing-law offer knows one shape of law.
- A library is offered for a word that nobody knows only when the program loads with it, so each that has the word costs a load. In sheet, the largest example, a word of two libraries is answered after 43 ms, one that no library has after 17 ms (built with `--release`, the least of seven runs on an idle runner of GitHub with four threads, 2026-12-24).
- Checks that a kept case broke are tried one after another before the others share the threads. Tests that start from the end of another test are run by one thread.
- Property reports do not count runs that returned early (`unknown_numbers_are_refused` returns for `no <= 4`).
- Name resolution of `NAME` characters follows Python's tables only as of Unicode 17.0.0.
- The effect inference covers state reads and writes, the `@uses` a library declares on a handler's operation (`out.line` has `out.write`), and the effects a `foreign` declaration states (`screen.write`, `keys.read`), taken on trust; other effects are not modelled.
- An evaluation nests 30,000 deep at most. Past that it is `E-RUNTIME`, with the calls that go round, also for a deep recursion that would have ended.
- `--mutate` leaves the conditions of `@pre` and `@post` as they are, and `--coverage` lists none of them.
- `Ok(v)` and `Err(e)` are matched on a step's `reply`, not built: `Ok(1)` is `E-CLAIM`.
- A library is read from whatever directory the search path finds first; the lock file pins none, so two checkouts can load different libraries under one name. The `program` of their replies differs.
- A `foreign` body is never run: what rests on it is `assumed` until a backend linked to the symbol runs it. The interpreter checks the arguments' types before it blocks, never the result.
- `spec-lang view <decl>` says which checks reach a declaration, not how they end: `view` runs nothing.
- A pass is kept by what a check could read, not by what it did read: an edit of any state runs every law again, and an edit of a rule every law that traces a rule of its module.
- A mutant tells what the drawn runs notice, not what is right: an unnoticed one can be the same program in other words.
- `--find` answers from sampled traces: none among them is not none at all. It searches from the initial world on, with one module's rules.
- `--coverage` sees no choice in an `and` or `or`, in a loop over nothing or in a lambda nobody calls, and does not list what stands behind one. It lists an edge only where both sides of the comparison are `Int`. An edge that no value can come nearer to is listed all the same.
- A mend is one edit of a known kind in one place. What needs two, or a new clause, is not found, but for `@guard(a != b else ..)` of two parameters of one type. With all its samples a check can still break a mend that held with a tenth of them.
- `laws` offers only what has one of its forms. A law about what a function of the program makes of a state (`balance == opened + moved(history)`), about two steps apart or about time is none of them. A law that held is a sample, and may be false: a mistake that shows on one trace of ten thousand is not seen. A rule that hardly any trace gets through, for it asks for a token or for an entry of the one who calls, is hardly looked at: `laws` does not begin in the worlds that the tests of the program begin in.
- `fill` finds short bodies. It writes no loop, no `let`, no `fail` but behind an `else` and no recursion, and no statement of a rule: there it finds the condition of a `@guard` and the value of a write, `left = ?next;`, where the author has said which state is written. Whether a body is what was meant it cannot say: with few rows many are right, and a question is asked only where the drawn calls show a difference.
- The note that says where a wrong value is made tries only the constants that the check spells out and a few common ones, so a value that is neither is not found.
- A run under `--watch` with `--seeds`, `--coverage`, `--mutate` or `--on` goes to its end, whatever is saved meanwhile.
- `retrace` keeps the log, its calls and a few stores, not a store for each call. But each call that changes a state copies the entries of that state, compares them and hashes the store again from the first change on, so its time grows with the calls times the entries. Over a map that gets an entry with every second call, 1,000 calls took 0.05 s of processor time and 16 MB, 4,000 took 0.9 s and 20 MB, 16,000 took 22 s and 38 MB; with two laws, 4,000 took 11 s and 47 MB (a release build, the median of three runs, with laws one run, on a machine busy with other work, 2026-12-24).
- Numbers about speed come from one machine and one program.
