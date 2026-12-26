# Logic and tests

> **Design.** What of it runs: [status](README.md#what-runs). The inner loop: idea, logic, test, counterexample, fix, with no target chosen and no test glue.

**Rule.** The shortest path from an idea to a verdict is the product. Everything else in this repository serves it.

```text
idea -> types + rules (holes allowed) -> tests -> interpreter -> counterexample or open question -> edit -> again
                                                                  green -> prove -> build -> software
```

## One turn of the loop

The idea: move money between accounts, never create any.

<!-- slg F-LAW -->
```slg
type Cents = Int where self >= 0;
state accounts: Map[Id[Account], Cents];

rule deposit(to: Id[Account], amount: Cents) = {
  accounts[to] = (accounts[to] else 0) + amount;
}

@guard(amount <= accounts[from] else Insufficient)
rule transfer(from: Id[Account], to: Id[Account], amount: Cents) = {
  let a = accounts[from];
  let b = accounts[to];
  accounts[from] = a - amount;
  accounts[to] = b + amount;
}

law conserved(t: Trace[transfer]) =
  t.steps.all(it.after.values.sum() == it.before.values.sum());
```

The edit that added `transfer` returns, in the same response:

```json
{"code":"F-LAW","law":"conserved","decl":"transfer@b:41f0",
 "counterexample":{"replay":"c:7d","shrunk":[9,1],
  "start":{"world":{"accounts":{"#1":1}},"reached":["deposit(#1, amount: 1)"]},
  "trace":["transfer(#1, to: #1, amount: 1) -> ok"],"after":{"accounts":{"#1":2}}},
 "question":{"code":"E-OPEN","ask":"a transfer to the same account",
  "options":[{"does":"refuses","edit":"@guard(from != to else SameAccount)"},
             {"does":"changes nothing","edit":"if from == to { return; }"}]}}
```

The law found a bug nobody wrote a case for. Two fixes satisfy it, so the compiler **asks**. The author answers with one guard:

<!-- slg
type Cents = Int where self >= 0;
state accounts: Map[Id[Account], Cents];
-->
```slg
@guard(from != to else SameAccount)
@guard(amount <= accounts[from] else Insufficient)
rule transfer(from: Id[Account], to: Id[Account], amount: Cents) = {
  accounts[from] = accounts[from] - amount;
  accounts[to] = accounts[to] + amount;
}

@given(accounts[Id(1)] -> 5)
test no_self_transfer = {
  transfer(Id(1), to: Id(1), amount: 1) -> fail SameAccount;
}
```

## How a trace goes on

Up to 40 choices, drawn one after another: a call of a rule that the law traces; something that waits, runs; time passes, where the law has to do with time; a delivery comes once more; the process stops, where the law names `crash`. Arguments are often values that the world holds already, and time often goes just to what is due next, or for a length that the program names.

Half of the traces are **close**, two of every four: each calls some of the rules alone, is about one to three things of each type that a state is kept by, and goes mostly to the next moment that is due or that a state keeps, 1 ns before it or 1 ns after it. A mistake in a program that keeps a deadline, a hold or a window shows there. The draws are a contract of every printed runner too: [the LIR's README](../../src/crates/lir/README.md#close-traces).

## Where a trace starts

From the law's `@given`: then every trace starts in that world, none is drawn, and the evidence names it, ``200 traces of up to 40 steps from three_servers``, because the law says nothing of any other start. So it narrows no other law, and binds no stored world. Several items mean what they mean on a test. A world on which another state law is false is `E-WORLD`.

A law without one is told nothing by a test, so a handler that answers one way until a test says otherwise answers that in every trace: `http.call` always 200. What a rule does with a refusal, no such law sees. `spec-lang test` says so in a line under a green run, and `@given(ready, http.reply(503))` on a law asks it. A call that `net.drop` lost there is the first of each trace; what is drawn to go wrong comes after it.

Without one, from **any world its types, flows and laws allow**. So `Trace[transfer]` needs no `deposit` to be worth checking. The start is drawn from the modules of the traced rules, under the laws of those modules, and no others. A law is one of a module when its `Trace` names a rule of it, whatever file the law is written in.

A world that calls lead to is reached the way a caller of the program reaches it. A private rule without a trigger that other rules call is called with what they give it, so it leads to no start of its own, unless the law's `Trace` names it.

| Law is about | At the start | Checked |
|---|---|---|
| single states: `t.states.all(...)`, or some joined by `and` | assumed, and so is every other state law of those modules whose `Trace` names **every** rule that writes what it reads. A rule that writes it only by calling one that is named need not be, nor one that nothing but other rules or tasks call: its callers write what it writes, so an unnamed `pub` rule or task that calls it is an unnamed writer | the initial world satisfies it, and every step of every rule its trace names keeps it: induction |
| steps (`t.steps.all(...)`) | nothing | every step from every allowed world |
| anything else (`t.states.last.n < 9`, a `fn` of the trace) | nothing | every allowed world, before any step too: false there is false |

**A law speaks of every finite trace.** The empty one is a trace, and so is every prefix of a longer one: `t.steps.size == 40` is false, and `t.steps.first` without a guard has no answer on the trace without steps.

**A law may ask what comes after a trace.** `t.eventually(p)`: some state from here on satisfies `p`; `t.within(d, p)`: one no later than `d`. Here is the step or the state in whose function it is written, else the start, and the state there counts. A trace has a last step, and what it led to may still be on its way. So such a trace gets a fair end: nobody calls any more, no call to the outside is lost, no delivery repeated and the process does not stop; what waits runs, and what falls due happens at its time, until nothing can change. The evidence says that the law rests on it. Only these two see that end; `t.steps` and `t.states` stop with the trace. **`within` asks for a fair clock too**: in the traces of such a law time passes only while nothing waits, as in `clock.advance` of a test. A task that was started, a listener and what a crash left to do have their turn first, so what comes late is late by the program: by its tries, its timers, its deadlines. In the traces of every other law a queue may be behind by any time, and by no `d` would anything be done. Where a timer never rests, `eventually` may be neither shown nor ruled out: the law is then blocked, which is not green, and `within` says by when.

**A law without a trace speaks of values.** `law undo_restores(t: Text, e: Edit) = ...` is a property in one claim: it holds of every value its parameters may have, and it is drawn, shrunk and reported as a `test` with parameters is. It reads no state. One without a parameter says something of constants, and is asked once.

**A law about a state asks of whoever writes it.** `Trace[lines]` is the trace of every rule that writes the state `lines`: itself, or through what it calls, starts or emits. A private rule that others call counts through them. So the law holds the rule that is written next month to the same, and its author need not know the law ([014](../decisions/014-a-trace-of-a-state.md)). A state that no rule writes is `E-VACUOUS`.

**A law over two traces compares two runs.** `law isolated(a: Trace[bill | open], b: Trace[bill | open], o: Org) = ... implies ...` says what holds of any two runs of the same rules from one start. `a` is a trace like any other, and `b` is `a` with one to four of its choices left out, changed or added, because two traces drawn apart look alike to nobody. The report counts in how many pairs the left side of `implies` held, and the counterexample is the two side by side ([013](../decisions/013-a-law-over-two-traces-is-searched.md)). It narrows no start and binds no stored world.

**A false law makes no other pass.** Only a clean `false` of a state law keeps a trace from starting somewhere, and only when no rule outside that law's trace could have led there. A law that stops with an error on a start world is red by itself, at that world, and excludes it for nobody.

**A law that met no case is not one that holds.** When every call of a rule in its trace was refused, the tool goes on with up to four times as many traces, and the report counts them. If that rule is still refused, or no trace met the premise of the claim, the report says so (`E-VACUOUS`) and names the guards that refused, with their counts, and the test from whose end the rule lets a call in, `@given(<test>)`, where the program has one. It is a warning, and red where warnings are denied: nothing was found false, and nothing was asked. The same is said of a law that asks about four days when none of its traces lasted that long, which a timer of a minute brings about: a law that starts where a test has let nearly all of that time pass, `@given(<test>)`, sees the rest.

`reached` above names calls that lead from the initial world to the start. When search finds none, the counterexample says so and offers the missing law:

<!-- slg F-LAW -->
```slg
type Count = Int where self >= 0;
state held: Count = 0;
state sold: Count = 0;

@guard(held + sold < 200 else Full)
rule hold() = { held = held + 1; }

@guard(held > 0 else NotHeld)
rule buy() = {
  held = held - 1;
  sold = sold + 1;
}

law never_oversold(t: Trace[hold | buy]) = t.steps.all(it.after.sold <= 200);
```

```json
{"code":"F-LAW","law":"never_oversold",
 "start":{"world":{"held":1,"sold":200},"reached":"none found, bounded(6)"},
 "trace":["buy() -> ok"],"after":{"held":0,"sold":201},
 "missingLaw":"law fits(t: Trace[hold | buy]) = t.states.all(s => s.held + s.sold <= 200);",
 "missingLawHolds":"initially, and kept by hold and buy: proven"}
```

It stays red either way: the law is false in a world the program allows. Either a rule can get there, which is a bug, or the module never said it cannot, which is a missing law. A missing law is **not free**: it must hold of the initial world and be kept by every rule its trace names, or it is refuted itself, and another law may lean on it only when that trace names every rule that writes what it reads ([30](30-type-rules.md)). So the offer names them all. "None found" is search, not proof. The offer is tried before it is made: where the red law stays red with it, it is not what is missing, and the report offers nothing.

## Three things to test

| Subject | Question | Derived by the interpreter | Written by the author |
|---|---|---|---|
| **logic** | is the new state right? | values from types, shrinking | scenarios, properties, laws |
| **guards** | is each refusal reached, and where is its edge? | last accepted and first refused value of every comparison; for `@access`, one caller on each side of every clause | which error, and why the line is there |
| **assumptions** | what breaks if the world is not as assumed? | a fault per effect the code uses | what must still hold |

Plumbing is not on the list. It is generated, and its backend has a conformance suite. Because guards, flows and claims are data, the interpreter knows what nobody exercised:

```json
{"uncovered":{
  "guards":[{"rule":"accept","guard":"now() < until","edge":{"lastAccepted":"7d - 1ms","firstRefused":"7d"},"missing":"firstRefused"}],
  "branches":[],
  "edges":[{"flow":"InviteLife","edge":"Open -> Revoked"}],
  "assumptions":[{"task":"capture","fact":"the provider dedupes by key","fault":"reply lost","run":false}],
  "refusals":[{"rule":"transfer","error":"Missing"}]},
 "derivedOnly":["transfer.Insufficient"]}
```

A derived case shows **where** the line is, never that it is right, so `derivedOnly` adds no independent evidence ([08](08-approval-and-anti-cheating.md)). `1ms` is the clock handler's grain.

## Five forms, no framework

| Form | Asks | Written as |
|---|---|---|
| table | do these inputs give these values? | `@cases(...)` on a `fn`, or on a `test` with parameters: a row's value is what the body returns |
| scenario | does this story go this way? | `@given(world)` then calls with `->` |
| context | and from there? | `@given(other_test)` |
| property | for all inputs of these types? | parameters on the test |
| trace | in every order, with faults? | a `Trace[...]` parameter of a `law` |

A law is a property or a trace that is part of the interface. One claim is a test oracle, an input generator, a proof obligation and, where asked for, a monitor ([04](04-evidence.md)).

## Cucumber without glue, RSpec without setup

Cucumber's good idea is a story a non-programmer can approve. Its cost is a second program: a regex and a step function for each sentence. Here the steps are calls:

```slg
type Invite = Pending(until: Time) | Accepted(by: Id[User]);
state invites: Map[Token, Invite];
state members: Set[Id[User]];
const ana: Id[User] = Id(1);
const bob: Id[User] = Id(2);
const t1: Token = Token("t1");

@guard(not (t in invites) else Exists)
rule invite(t: Token) = { invites[t] = Pending(now() + 7d); }

@why("an invite works once, for seven days")
@guard(invites[t].is(Pending(until)) and now() < until else Gone)
rule accept(by: Id[User], t: Token) = {
  invites[t] = Accepted(by);
  members.insert(by);
}

@given(clock.at(0s), invites[t1] -> Pending(7d))
test ana_accepts = {
  clock.advance(6d);
  accept(ana, t: t1);
  members -> Set(ana);
}

@given(ana_accepts)
test second_use_is_refused = {
  accept(bob, t: t1) -> fail Gone;
  members -> Set(ana);
}

@given(clock.at(0s), invites[t1] -> Pending(7d))
test closed_from_day_seven(late: 7d..=30d) = {
  clock.advance(late);
  accept(ana, t: t1) -> fail Gone;
}

law joined_by_invite(t: Trace[invite | accept | crash]) =
  t.states.all(s => s.members.all(m => s.invites.values.contains(Accepted(m))));
```

| Taken | Rule here |
|---|---|
| Cucumber: the readable story | the English is **rendered** from the calls, never parsed: `spec-lang story` ([07](07-agent-loop.md)) |
| RSpec: nested context | `@given(test)` starts where that test ended, replayed, never shared. A cycle is an error |
| RSpec: one fact per expectation | each `->` is reported by itself |
| property testing: shrinking | on the trace: drop steps, then faults, then values |

If a parent fails, its children report `blocked by ana_accepts`: one cause, one failure.

A `@given` world that breaks a law or flow is an error (`E-WORLD`). It sets its own module's state only; another module's world is one of that module's tests, named in `@given(stock.ten_left)`.

The items of one `@given` are put together, left to right. A test gives every module it left other than it began; a state stands on top of a test before it. Two items that leave one module different are `E-WORLD`: neither is overruled without a word.

What a test told the handlers is part of its end: who answers, what they were told and what they hold, and the calls that are still to go wrong. After `test refuses = { http.reply(402); }` every test and law with `@given(refuses)` is answered 402, and after `net.drop(1)` the first call there is lost. Two tests that leave one handler different are `E-WORLD` too. A handler that the `@given` names itself, `@given(refuses, Answers())`, begins anew, whatever the tests before it did.

What a handler has only written down for the test is no part of it: `out.text` and `http.calls` begin empty, so a test asserts what was said and asked in it, and two tests that both print something start a third together. That is told by the declaration of the pretend and by no name. A state of it is such a record when only operations of a test read it, no operation of a test changes it, and what the calls do to it goes well whatever is in it: `push`, `insert`, an entry of a map. One that a test may clear is therefore none: what the test did to it goes on.

The approval rendering of the two scenarios:

```text
accept: "an invite works once, for seven days"
  Given the time is 0 and invite t1 is Pending until day 7
  When 6 days pass and ana accepts t1
  Then members are exactly {ana}
    From there: when bob accepts t1, it is refused: Gone. Members are exactly {ana}
```

## The world is handlers, so nothing is mocked

| Handler | Controls | Faults it can inject |
|---|---|---|
| `clock` | `at`, `advance`; fires what falls due: `tick`, `every`, flow deadlines, retry backoff | skew, pause |
| store (derived from `state` and `entity`) | contents | conflict, crash at any commit boundary |
| `net`, `http` | `reply`, `calls` | drop, delay, duplicate, reorder, partition |
| `disk` | durable and volatile contents | torn write, lost flush |
| scheduler | which enabled rule or task step runs next | every order the triggers allow |
| events | delivery to each listener, in its own commit | twice, late; never out of order within one rule |
| `crash` | where execution stops and restarts | between any two steps, inside any outside call |
| `random`, `Id` | seed | none |

A flow deadline needs no job and no test plumbing:

<!-- slg
const t1: Token = Token("t1");
-->
```slg
type Status = Open | Accepted | Expired;
type Offer(status: Status = Open);
state offers: Map[Token, Offer];

rule take_offer(t: Token) = { offers[t].status = Accepted; }

@edge(Open -> Accepted, via: take_offer)
@edge(Open -> Expired, after: 7d)
flow OfferLife(at: Offer.status);

@given(clock.at(0s), offers[t1] -> Offer(Open))
test lapses_by_itself = {
  clock.advance(7d);
  offers[t1].status -> Expired;
  take_offer(t1) -> fail IllegalMove;
}
```

Every edge of a flow is in the coverage report, the deadline included.

The default world is simulated and seeded, so every run replays. A handler is **an assumption about the real thing**. Each ships traces to replay against it; until they pass, results resting on it say `sampled, sim: unconformed`.

## Testing a task

A `rule` is atomic: nothing to interrupt. A `task` is a **run** with one key, made of **attempts** made of steps. The interpreter enumerates faults for every task that calls out, with nothing written: a lost reply, a lost request, an outage from each call on, a crash inside each call where the law traces `crash`, a duplicate trigger. A crash between two steps loses nothing, so the drawn traces are enough for it. The author writes what must survive.

| Event | Finished steps | Key |
|---|---|---|
| crash inside an attempt | not run again; the step cut off mid-call is | same |
| `@retry` after a failure | a new attempt **repeats every step** | same |
| the trigger delivered twice | `@idempotent` replays a success; a failure runs again | same |

A task that a task calls keeps its promises: with a key, tries or a budget that ends it, it has a run of its own. The call starts that run or joins the one with its key, and the caller waits, sees how it ended, and after a crash waits on. So `deliver` can say `let r = charge(order) else fail Unpaid;`, and `charge` is tried five times, two seconds apart, and once for each order, whoever asks. Two tasks that wait for each other would never end: `E-DECL-CYCLE` where the text shows it, `F-BLOCKED` where only a run does. In a test, a call of a key whose run waits for its next try joins that run: time passes until it has ended ([016](../decisions/016-a-called-task-has-its-own-run.md)).

Two tasks, rules or tries that start each other again and again would keep a test running for ever. **At most 100,000 turns follow one call of a test**; one more stops the check with `E-RUNTIME`, which names who starts whom. A turn is one delivery to a listener, or one attempt of a run. While a call waits for its run, and during one `tasks.drain()`, each sleep and each deadline that is over is a turn too. What a timer causes is counted from its ring, and in `clock.advance` everything that falls due begins a new count. The number is a choice, and it is about tests alone: an app does one thing after another for as long as it lives, and nobody counts them.

A law may ask of every world of its trace, so a trace keeps the world after each of its steps. A trace is bounded by its calls and by its steps: **one that has 2,000 steps gets no further call**, and the law is asked of what is there. That happens to a timer that rings every second beside a time of days. And **what a single call or turn of the clock causes in a trace holds at most 256 MB**. What comes to more hardly ever ends: the check stops with `E-RUNTIME`, which says after which call, who starts whom, and which state grows. What a step holds is counted from the program alone, 8 KB for each and what is new in its world, so it ends at the same step on every machine and with any number of threads. What comes after a trace is no single turn: each thing that falls due there counts by itself, and all of it together is watched until it holds 512 MB. Both numbers are for one trace, and each thread has one. A law that has its answer by then has it; one that has none is blocked, and the report says that this is why.

A run that came to a limit is not run some hundred times more to make it smaller, and no mend is looked for: nearly every one of those runs would come to the limit too.

So a step under `@retry` has to do the same the second time. `record` is (an order is captured or not). A rule that is not, and has no `@idempotent`, is `E-OPEN`. Charging a card is safe only if the provider deduplicates: the call carries its key, and the report lists that as `assumed`. `@assume` says it in the author's words.

The key has to be the same in each try. One of your own is made of the arguments, `"charge-{order}"`; one with `random.token()`, `now()`, `run.attempt` or a state that a rule writes in it may take the money again, and is `E-OPEN`. Without one of your own the call is known by its number among the steps of the try. So it is `E-OPEN` too wherever it cannot be told that the next try does as many steps before it, as in "look for the customer, make them if they are not there, then charge", or that a loop goes over the same items, and where it would ask for something else under the same number, for `due.first` ([023](../decisions/023-a-call-is-known-by-its-number.md)).

```slg
use http;

const provider: Url = url"https://pay.example.com/";
event ordered(order: Id[Order]);
state captured: Set[Id[Order]];
state failed: Set[Id[Order]];

rule record(order: Id[Order]) = { captured.insert(order); }

rule give_up(order: Id[Order]) = { failed.insert(order); }

@on(ordered)
@assume("the provider treats one key as one charge")
@retry(5, backoff: 2s, on: Unreachable, exhausted: give_up)
@idempotent(order)
@uses(http.call, captured.write, failed.write)
task capture(order: Id[Order]) = {
  let reply = http.call(provider, headers: Map("key" -> "{order}")) else fail Unreachable;
  if reply.status != 200 { fail Unreachable; }
  record(order);
}

law settles(t: Trace[capture | crash], o: Id[Order]) =
  t.steps.any(it.event.is(capture(o))) implies t.eventually(o in it.captured or o in it.failed);

@given(http.reply(200), net.drop(1))
test reply_lost_after_charging = {
  capture(Id(1)) -> fail Unreachable;  // a direct call is one attempt
  capture(Id(1));
  assert http.calls.map(it.headers["key"]) == ["Id(1)", "Id(1)"];
  assert captured == Set(Id(1));
}

@given(http.reply(200))
test duplicate_trigger = {
  capture(Id(1));
  capture(Id(1));
  assert http.calls.size == 1;
}
```

| Fault | Derived run | Reported when the law holds only because |
|---|---|---|
| crash after the call, before `record` | restart; the call repeats with the same key | the provider is assumed to dedupe by key |
| lost reply | a second attempt, every step again, same key | the same |
| duplicate event (delivery is at least once) | second run replays the first reply | `@idempotent`; without it, the second charge is the counterexample |
| crash between two rules | the state between them is visible to other rules | no law forbids that state |
| `all` or `race` in a task | every completion order | no reply depends on which finished first |

In a trace, `capture` is a whole run, retries included. What is enumerated is one fault at each of the first eight calls of four runs, each run alone. The evidence counts these traces apart from the drawn ones, `16 more with a planned fault`, and calls neither `bounded`. The `@assume` stays `assumed`, listed in every report. Without `exhausted: give_up` the law is refuted by five unreachable replies: an order that is neither captured nor failed.

## Holes run

`?name` type-checks, runs until reached, then yields `Blocked` with what was known. A blocked test is never green, and never hides the others.

The seats of [24](24-examples.md) with one rule left to write, and what is said of it:

<!-- slg
type SeatNo = 1..=200;
-->
```slg
rule release(n: SeatNo) = { ?release; }
```

```json
{"hole":"release.?release","type":"()","uses":[],
 "reached":[{"by":"lapsed_hold_is_released","live":{"n":1,"seats[1]":"Held(#1, 10min)","now":"10min"},
   "needs":"seats[1] == Free","how":"solved"}],
 "notReached":["sold_is_final: 2 of 3 branches"],"base":"b:9c1"}
```

Where the later expectations are finite or solvable, the runtime works backwards to the value or write that would make each test pass. So the failing tests *are* the hole's specification. Where it cannot, it says `needs: unknown`.

This splits the work by strength. A strong model or a person writes types, guards, laws and tests and leaves holes. A small, cheap model fills them: each is one expression, with a type, allowed effects, live values, the required result, and an error that carries the edit ([07](07-agent-loop.md)). For the shortest ones no model is needed: [`fill`](../../src/README.md#a-body-for-a-hole) finds them by trying. Filling is an ordinary edit, the filler's role cannot touch laws or tests ([08](08-approval-and-anti-cheating.md)), and the compiler never calls a model. Whether it pays is an arm of the experiments ([19](19-density-and-experiments.md)).

## Nothing to wait for

A logic test touches no database, file, network, browser, port or real clock. The world is values in memory, so what usually makes a suite slow or flaky is absent.

| Cost today | Here |
|---|---|
| start a database, migrate, truncate between tests | the world is a value; each test gets its own copy at no cost |
| one shared fixture, so tests take turns | nothing shared: any number of cores, any order |
| several agents on one checkout clear each other's data | each has its own worlds; no lock, no port, no build folder |
| `sleep(2)` and poll until it happens | `clock.advance(7d)` happens at once |
| timeouts tuned for a slow machine | time moves only when the test says |
| a failure that comes and goes | same seed, same order, same result; retrying tells nothing new |
| start a browser or an engine | not needed until the parity stage ([22](22-lifecycle.md)) |
| compile and link first | the interpreter reads source |

<!-- slg
type Invite = Pending(until: Time) | Accepted(by: Id[User]);
state invites: Map[Token, Invite];
const t1: Token = Token("t1");
const bob: Id[User] = Id(2);
@guard(invites[t].is(Pending(until)) and now() < until else Gone)
rule accept(by: Id[User], t: Token) = { invites[t] = Accepted(by); }
-->
```slg
@given(clock.at(0s), invites[t1] -> Pending(7d))
test a_week_passes = {
  clock.advance(7d);
  accept(bob, t: t1) -> fail Gone;
  clock.advance(400d);
  accept(bob, t: t1) -> fail Gone;
}
```

Over a year of simulated time, no waiting.

**Linting mostly disappears.** There is one format, so nothing to argue about. Unused names, missing cases, unit mistakes, unlisted effects, floats for money and writes to another module's state are type errors. House rules are notes in a vocabulary, checked in the same pass as types, per declaration and in parallel.

| Check | Runs on | Parallel by |
|---|---|---|
| format | one file | file |
| names, types, effects, house rules | one declaration and the contracts it uses | declaration |
| tests | one world each | test |
| property cases | seeds | seed range |
| bounded search | starting states | state range |
| proof | one claim | claim |

A failing case found by any core is the same case on every core, because results do not depend on which finished first: the smallest by a fixed order is reported.

## The whole world is a value

State, clock, random source, disk, network and queues live in memory. The interpreter has no way to open a real file or socket.

| Because it is a value | You get |
|---|---|
| copy | try several bodies from the same moment, and see where they differ |
| rewind | step back to before the failure and change one thing |
| fork | `@given(other_test)` starts from where another test ended |
| save | a failure is a small file that replays the same anywhere |
| no reach | running logic an agent has just written cannot touch the machine |
| faults are data | a full disk, a torn write or a lost reply is one line, at every step |

<!-- slg
use storage;
type TxId = 1..=9;
type Record = Put(tx: TxId, value: Text) | Commit(tx: TxId);
log Wal(record: Record);
state acked: Set[TxId];
@guard(not (tx in acked) else Finished)
rule put(tx: TxId, value: Text) = { Wal.push(Put(tx, value: value)); }
@guard(not (tx in acked) else Finished)
rule commit(tx: TxId) = {
  Wal.push(Commit(tx));
  Wal.sync();
  acked.insert(tx);
}
fn recover(disk: List[Record]) -> List[Record] =
  disk.filter(r => r.is(Commit(_)) or r.is(Put(tx, _)) and disk.contains(Commit(tx)));
-->
```slg
law survives_power_loss(t: Trace[put | commit | Wal.power_off]) =
  t.states.all(s => s.acked.all(tx => recover(s.Wal.synced.map(it.record)).contains(Commit(tx))));
```

A program that uses files still says so: `@uses(disk.write)`. While testing, a handler answers; after compiling, the real disk does. A fake disk that never fails would make everything look safe, so a handler states its faults, and what real hardware shows in CI goes back into it ([22](22-lifecycle.md)).

## Small machines

Agents need big machines today mostly for the tools around the logic: compilers, databases, browsers, containers, package folders, build caches. Writing and testing logic needs none of them.

| Where | Runs | Needs |
|---|---|---|
| the agent's machine | interpreter, tests, checker | memory for the program and its worlds; no services |
| a shared build pool | generate, compile, parity | the heavy tools, once, for everyone |
| CI | the same pool | as today |

**Slim locally.** One binary and the source. No package install, database, container, browser, SDK or target compiler; vocabularies and contracts are data, fetched by hash. A fresh machine is ready when the binary is there.

| | Local | CI | Production |
|---|---|---|---|
| Installed | one binary | every toolchain and service | the built software |
| Runs | logic | generate, compile, parity, load | the real thing |
| Finds | wrong logic | wrong backend, wrong simulator | wrong idea of the world |
| Sends back | - | a local replay | a candidate test |

The exception is work that needs eyes or hardware: screens, games, devices. Then the one target being looked at is installed, or watched from a preview the build pool serves.

So many agents can share one small machine, and the heavy tools are provisioned for landings and not for every agent. Proofs and deep searches are the exception: they use all the memory and cores they get, so they run in the pool, under a counted budget.

## Ask the logic

Prolog runs a rule backwards: given the answer, it finds what would produce it. That is too unpredictable for program code and exactly right for checking. So the language has no backtracking, and the tools do.

```text
$ spec-lang test --find "buy(a, n) and buy(b, n) both succeed, a != b"
none in 4 steps from any allowed world        bounded(4)

$ spec-lang test --find "buy(u, n) fails NotHeld after hold(u, n) succeeded"
found   hold(ana, 1) at 0s;  clock.advance(10min);  buy(ana, 1)
        keep as test?   edit: add test hold_can_lapse
```

| Question | Answered by |
|---|---|
| how can this state be reached | search over traces |
| which input makes this true | the prover, else generated cases |
| which value at `?hole` passes these tests | the same, from the failing side |
| who can call this, and why | `@access` as rules over facts, in the manner of Datalog: it always finishes |
| what else fits the laws | two worlds the laws allow and the author may not have meant ([08](08-approval-and-anti-cheating.md)) |

"None" always says how far it looked. The question is written in the language's own expressions; the sentences above are its rendering. `--find` is a proposal.

## Run almost nothing

Goal, unmeasured: verdicts in milliseconds for a module. The mechanism is not a fast evaluator:

```text
key = hash(test, interpreter, seed, handlers, every declaration it evaluated,
           every lookup that found nothing)
```

A result is reused when its key is unchanged. The last line matters: a new declaration can change what a failed lookup now finds. Determinism makes reuse sound. A property stores which seeds it has tried; idle time tries new ones. Every shrunk counterexample is kept and replayed first.

## Tests that are not written

In the [corpus](16-corpus.md), test code outweighed production code in every case that has tests, from about even to nearly four times. Most assertions read were meaningful; what repeated was the harness and **the same rule at every layer**.

| Today | Here |
|---|---|
| the rule in the domain, service, route and client tests | one scenario; each surface of the rule runs it through its own door |
| fakes, fixtures, builders, wiring | handlers and `@given` |
| serialise, parse, paginate, retry tests | the backend's own suite |
| race and crash tests by hand | trace parameter; task faults derived |

## The same tests on every backend

A test yields an observation: replies plus effects. It is generated for each target and compared: `same`, `diverges` (a backend bug, by definition) or `not transferable` (the target cannot script a needed fault, so evidence there drops visibly). Detail in [11](11-backends-and-parity.md).

## Limits

- **Small machines are a design argument.** The interpreter's memory has not been weighed. Worlds with much data cost memory, and a model running locally would dwarf all of this.
- **Fast checks do not make the model faster.** Most of an agent's time is its own turns ([07](07-agent-loop.md)). Instant tests help by allowing more tries per turn and by never queueing agents behind one another; how much is unmeasured.
- **What is simulated can be wrong.** A real database locks, a real disk lies, a real network stalls. Those bugs wait for the parity stage, which keeps its database, files and browser, and stays slow.
- **`within` does not see a queue that is behind.** Its traces let time pass only while nothing waits. That a task had to wait an hour for its turn, a law over `t.states` shows, and no law says how long is allowed.
- **Search grows faster than cores.** Interleavings multiply; twelve cores buy about one more step of depth, not a different class of answer.
- **Same author, same blind spot.** Law, test and logic can share one missing idea. [08](08-approval-and-anti-cheating.md) raises ambiguity; nothing invents the requirement nobody asked for.
- Exploring all orders explodes. Traces are bounded, and reported as `bounded(k)` or `sampled`. Starting from every allowed world finds more bugs and more false alarms: expect to write state laws that only describe where a module can be. A private rule that writes a state cannot be named by a law in another file, so such a law is assumed only of its own traces.
- Working backwards through a hole is a proof search: expect `unknown` beyond small state.
- A simulated service can be wrong in the same way as the author's idea of it. Assumption coverage counts faults the handlers know; an unimagined fault is not uncovered, it is absent.
- Handler controls beyond `clock.advance`, `net.drop` and `http.reply` are proposals.
- One endless loop is not stopped by [the 100,000 turns](#testing-a-task) in a printed program: `clock.advance` over a long time with something due every nanosecond. Each thing that falls due begins a new count, so the program goes on to the end of that time. The interpreter ends it by its budget of steps.
- A loop without an end over large collections can take long until its budget of steps ends it, for some operations take as many steps over ten thousand items as over ten: comparing, searching, adding up, writing to a list that somebody else holds too. Of 52 such loops, each with one operation over 10,000 items, 24 had no end yet when they were stopped after some 12 s of processor time (measured once, on a busy machine).
- A printed test is bounded by its turns, not by memory. A list that a loop doubles took 3.0 GB in TypeScript before the test failed, and more than 3 GB in Ruby, where it was ended from outside; the interpreter stops it at ten million items, having held 1.2 GB (measured once; Rust and C++ were not).
- Generators for tight claims can find no values; that is an error, not a skip.
- How much test mass this removes is a judgement until the corpus cases are ported.
