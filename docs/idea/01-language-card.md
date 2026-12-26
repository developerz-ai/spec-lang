# Language card

> **Design.** What of it runs: [status](README.md#what-runs). Every `slg` block in this repo parses with [the grammar](25-grammar.md), and [the gate checks and tests](README.md#what-runs) those of these docs.

The whole language on one page: what a model is given before it writes spec-lang. Everything else in `docs/idea/` explains why. Where another doc disagrees with this one, this one wins.

**The AI writes logic and tests. The interpreter runs them at once. The compiler generates the software.** Programming languages and frameworks are the compiler's intermediate representation. No model runs inside the build.

## One declaration shape

```text
{@note(args)} [pub] kind Name[generics](data) -> Result = body
```

| Part | Holds | Rule |
|---|---|---|
| `kind` | what is declared | core kind, or one a `use`d vocabulary defines; never a keyword |
| `( )` | names you invent: fields, event parameters, quantified variables | data only, never policy |
| `@note(args)` | every claim, policy, trigger and budget | closed set; one typed meaning; an unknown, misplaced or contradictory note is an error |
| `= body` | how | its form is the altitude |

Grammar never grows per domain. A library adds kinds, notes, handlers and an app shape, nothing else ([Libraries](#libraries)).

## Core kinds

| Kind | Is |
|---|---|
| `type` | a set of values: range, record, sum (`A \| B(x: T)`), or `T where claim` |
| `const` `state` | a fixed value · a place that rules change |
| `fn` | writes nothing; may read state. Pure, for `@memo` and the build, means it reads none |
| `rule` | **state + event -> new state + effects + reply.** Parameters are the event. Atomic; never waits on the outside world |
| `task` | steps over many commits: each rule it calls commits alone; may call out and use the reply; resumes after a crash |
| `event` | a fact a rule emits and `@on` listens to |
| `flow` | a state machine every writer of that place must obey |
| `test` | an example, table, property, trace or scenario |
| `law` | a claim that must always hold; part of the interface |
| `note` `kind` `handler` `app` | extend the vocabulary · declare or implement an effect · compose and pick targets |

Every program is rules: a request, a game tick, an interrupt, a syscall, a tap, a reconcile. Domain kinds (`entity`, `query`, `page`, `system`, `service`, `controller`, `layout`) are shorthand for ordinary declarations; `spec-lang view --as expanded` shows them.

## Altitude is the form of the body

```slg
@post(result > x) fn a(x: Int) -> Int = x + 1;                    // define: an expression or a block
@post(result > x) fn b(x: Int) -> Int = machine { return x + 1; } // machine: memory, layout, interrupts
@post(result > x) fn c(x: Int) -> Int = foreign c "fast_inc";     // foreign: evidence starts at assumed
@post(result > x) fn d(x: Int) -> Int = ?d;                       // hole: runs until reached, then Blocked
```

Callers never change when the body does.

## Core notes

| Note | Means |
|---|---|
| `@why("...")` | the reason; tracked to laws and tests, never itself "proven" |
| `@pre(p)` `@post(p)` | of a `fn` or a `rule`: caller's duty · promise; `result`, `old(x)` available in `@post`; a broken one stops the run, no `else` handles it |
| `@guard(p else Err)` | runtime refusal with a typed error, checked before the body; names bound by a pattern in it are usable in the body |
| `@uses(store.write, clock.read)` | effects; inferred when private, written when `pub`. `seats[k].write` is the entry `k` alone, read before the rule: a write to another is refused, or stops where only the run can tell |
| `@fails(Err, ...)` | errors the body can raise beyond its guards, the edges of a `flow` and `Missing` |
| `@on(trigger)` | what calls it: an `event`, `tick(60Hz)`, `every(6h)`, or a library's trigger: `http.post("/x/{id}")`, whose `id` is a parameter, `irq(5)`. What a timer is given reads no state and no clock: its rule asks whether it is time. A `fn` or `query` answers what only asks: `http.get("/x")` |
| `@within(limit)` `@alloc(none)` | time and memory budgets; `@within(0.5ms, per: 10_000)`: so many calls together |
| `@cases(args -> value, ...)` | table test on a `fn` or parameterised `test` |
| `@given(state -> value, handler, other_test)` | starting world of a test or a law; a test name starts where that test ended. What a handler was told or holds goes on; what it has only written down for the test, as `out.text` and `http.calls`, begins empty. A handler named here begins anew |
| `@retry(n, on: E, exhausted: rule)` `@idempotent(key)` | delivery policy, `@retry` of a `task` alone; `exhausted` runs when the last try fails |
| `@pii` `@secret` | labels on a type, state, field or parameter: a value keeps them, and goes only where they are written |
| `@tenant(x)` | on a record: each is of whoever its field `x` names, and what is made of it goes to them alone. It filters nothing: a reply to `by` that may have a row of somebody else is an error, and the filter is the edit. Theirs is `x == by`, or the one field of that type in the caller's row, or `x in f(by)` with `of: f` |
| `@access(p else Err)` | may this caller call at all: a Bool over `by` and the parameters, default `NotFound`. On a `state` of rows, or an entity: `@access(owner -> all, admin -> read)`; a row the caller may not write is `Missing`, one they may not read is in no answer of a `fn` with `@access`; a `rule` reads every row. Absent where someone can call in: **denied**. What it reads is not in `@uses`. Whether the call is legal now is a `@guard` |
| `@edge(A -> B, via: rule, by: who, after: t)` | one legal move of a `flow`; any other fails `IllegalMove`; a self-move restarts `after`; `by` names a subject `fn` and adds to `@access` |
| `@assume("reason")` | on a `task`: its steps may be done twice, for a reason nobody proves; always listed in reports |
| `@target(x)` | choose a backend |
| `@memo` `@mmio` `@allows` | see below; `@allows` says where a new note may go: kinds, or `on` for a trigger |

## Data

```slg
type Currency = USD | EUR;                                 // sum
type Key(user: Id[User], message: Id[Message]);            // record
type Cents = Int where self >= 0;                          // claim; `self` is the value
type Account(currency: Currency, balance: Cents = 0);      // default; it reads no state
state accounts: Map[Id[Account], Account];                 // starts empty
state floor: Int = 0;                                      // initial value

fn demo(a: Account, by: Id[User], m: Id[Message]) -> Account = {
  let k = Key(by, message: m);                             // construct
  let b = a.with(balance: a.balance + 5);                  // copy with a change
  return b;
}

rule pay(id: Id[Account], n: Cents) = {
  let x = accounts[id] else fail NoAccount;                // missing key: fails unless handled
  accounts[id].balance = x.balance + n;                    // assign inside an entry
  accounts.remove(id);
}
```

| Question | Answer |
|---|---|
| Missing map key | `m[k]` fails with `Missing`; `m[k] else v`, `m.get(k) -> Option`, `k in m`. Never a silent default |
| Empty, literal | `1..=n` iterates; `[]`, `[1, 2]`, `Map()`, `Map(a -> 1)`, `Set(1, 2)` |
| Equality | `==` is structural on every type |
| `Time` or `Duration` | one type, `Time`; `now()` is time since the world began, `10min` is the same unit. A moment is a `Time` too: there is no `Instant` |
| Dates | `date"2026-12-23"` is a `Date`: a day of the calendar, without a time and without a zone. `due + 3` is three days later, `later - earlier` an `Int` of days. None is made from a `Time`: which day it is depends on where, so whoever calls says it |
| Addresses | `url"https://a.example/x?y=1"` is a `Url`: an address with a host, in the one form that the URL standard gives it, so equal ones are one text. `u.scheme`, `u.host` and `u.path` are `Text`; `u.port`, `u.query` and `u.fragment` are there or `none`. It is no `Text`, `"{u}"` is |
| Patterns | `re"[a-z]+"` is a `Regex`, a set of texts. `t.matches(r)` asks the whole of `t`, so there is no `^` and no `$`; for one that has it somewhere write `.*x.*`. A type that claims one, `Text where self.matches(re"[a-z-]+")`, is drawn from it |
| Arithmetic | `+ - * /`; `Time / Time` is a number, `Int * Time` is a `Time`; on `Int` use `a.div(b, floor)`, because `/` on `Int` is an open choice; `/` on `Money` and `Decimal` gives an unrounded `Decimal` |
| Ids, random | `Id.fresh()`, `random.token()`, `random.int(1..=6)`: effects, seeded and replayable in tests |
| Errors | a name after `fail` or `else` declares itself; give it data with `type Held(by: Id[User]);`, or data and a sentence with `use errors;` and `error Held(seat: Int) = "seat {seat} is held";`. Whoever is refused gets both: no `@secret` stands in the data, and the sentence is made of the data and constants alone, nothing with a label in it |
| Integers | `Int` is exact and unbounded; `u8 ... u64`, `i8 ... i64` wrap and belong to layouts. `.round(half_even)` is how `Decimal` and `Money` come back to their scale |

**Core library.** Collections: `size filter map flat_map fold sum min max all any find position distinct sort(key) reversed take drop zip group_by first last get contains push insert remove keys values entries`. Where nothing is there, `first last min max xs[i]` fail with `Missing` and `get find position` give `none`; a `Map` goes over its values. Text: `size split join trim lower starts_with replace bytes`. Numbers: `abs min max clamp div round`. Option: `Some none else is`. A name that changes a place (`push insert remove`) is a statement and returns nothing; every other name returns a new value. Signatures: [28](28-standard-library.md). Anything not listed comes from a `use`d vocabulary.

## How it runs

1. **A rule is atomic**: all its writes happen or none; a failure leaves the world unchanged. A store that cannot order it within its retry bound fails it with `Contended`. A rule called inside a rule joins it.
2. Rules interleave; traces explore every order the triggers allow. A trace starts from `@given`, or from any world its types, flows and laws allow; a counterexample that starts where no rule can reach says so and offers the missing law.
3. Guards run before the body, top to bottom. The first that fails gives the error; a failure while evaluating a guard's condition gives that guard's error. Names a guard pattern binds are in scope after it.
   A failing call fails its caller and shows in `@fails`; `x else v` handles any failure of `x`, and its `none` where it has one, but for an item (`m[k]`, `xs.first`), which may be `none` itself; `x else fail E` replaces the error; `match try_call(f) { Ok(v) => ...; Err(e) => ...; }` handles a failure here.
4. `by` is the caller; a test passes it as an ordinary argument. `@access` is required where someone can call in (http, client, agent tool), as `@access(true)` if there is no `by`. Timers, events, interrupts and the local user of a script have no caller. A direct call in a test checks it too.
5. Replies may be omitted; `return;` leaves early.
6. `@idempotent(key)`: same key and payload replays the first reply; same key, different payload is `fail KeyReused`. Decided after `@access` and before the guards.
7. In a test, `clock.advance(d)` fires every `every`, `tick`, flow deadline and retry backoff that falls due, in time order, each seeing its own due time. `@on` rules can also be called directly.
8. In a `rule`, outside effects (mail, http) are sent after commit, at least once, and have no reply. A reply needs a `task`, started by `@on` or by `name.start(...)` after the caller commits.
   A run has one key. After a crash, finished steps of the attempt are not run again; `now()`, ids and random values are steps. How long that survives is the backend's claim. `@retry` starts a new attempt, which does every step again. What the text shows to be unsafe then is `E-OPEN`: a rule that would add, emit or start once more, and a call to the outside that may go out under another key, or ask for something else under the same one. Whether a key of one's own names the right thing is the author's word. A task may call another as a step. One with `@idempotent`, `@retry`, or a `@within` that ends it has a run of its own: the call starts it, or joins the one with its key, and waits for how it ends. The steps of any other are the caller's. A task that waits for itself is an error. A direct call in a test is one attempt; where the run of its key lives, it joins that and time passes until its end. `@idempotent` replays successes only, also across attempts. Exactly once across a third party is `assumed`.
   Events reach each listener after commit, at least once, in its own commit, in the order one rule emitted them.
9. `@within` is a claim, checked where it can be and monitored where it cannot; `over: stop` or `over: refuse` acts on overrun, the default only reports.
10. On an exposed rule, `Missing` and a denied `@access` give the same `NotFound`, so existence does not leak. A direct call in a test sees `Missing`.
11. The local disk, clock and device registers are part of the world; another machine or person is outside.

**Traces.** `t.steps` gives `event`, `reply`, `at`, `before`, `after`; with one state in the module `it.before[k]` reads it, with several write `it.before.accounts[k]`. In a `law`, a failure on the left of `implies` makes that implication true. `event` is the call: `s.event.no` reads an argument, `s.event.is(board.clear())` matches one; `reply` is `Ok(v)` or `Err(e)`. A call has all its arguments: one of which an argument fails, or a default, is no step, and its caller fails. A rule's name is also its event type, so `type Change = board.add | board.done;` names a set of events for `Trace[Change]`. `Trace[lines]` of a state is every rule that writes it, one added later too. `t.states` gives whole states, each with `at`, where no state has that name. A law with two, `a: Trace[R], b: Trace[R]`, compares two runs of the same rules from one start: `b` is `a` with a few calls left out, changed or added. It is sampled, never proven. Liveness: `t.eventually(p)`, `t.within(5s, p)`; they assume fair scheduling and say so. Where a law says `within`, time passes only while nothing waits: it does not see a queue that is behind.

## Each remaining form, once

<!-- slg card.slg -->
```slg
use web;
use http;

@edge(Open -> Accepted, via: accept)
@edge(Open -> Revoked, via: revoke, by: admin)
@edge(Open -> Expired, after: 7d)
flow InviteLife(at: Invite.status);

event published(post: Id[Post]);

@access(posts[id].author == by)
rule publish(by: Id[User], id: Id[Post]) = {
  posts[id].live = true;
  published.emit(id);
}

@allows(rule, query)
note page(size: 1..=500);

rule purge(n: Int) = {
  for x in notes.values.filter(it.at + 90d <= now()).take(n) { notes.remove(x.id); }
}

@on(every(6h))
@within(30s, over: stop)
task sweep() = {
  while notes.values.any(it.at + 90d <= now()) { purge(500); }
}

@on(published)
rule fan_out(post: Id[Post]) = {
  for e in endpoints.values { deliver.start(post, endpoint: e); }
}

@retry(5, backoff: 2s, on: Unreachable)
@idempotent((post, endpoint.id))
@uses(http.call, sent.write)
task deliver(post: Id[Post], endpoint: Endpoint) = {
  let reply = http.call(endpoint.url, body: "{post}") else fail Unreachable;
  if reply.status >= 500 { fail Unreachable; }
  record_sent(post, endpoint: endpoint.id);
}

@access(owner -> all, admin -> read)
entity Note(owner: Id[User], @pii text: Text[1..=500]);

@cases((1, 2) -> 3, (0, 0) -> 0)
fn add(a: Int, b: Int) -> Int = a + b;

@given(http.reply(503), clock.at(0s))
test retries_then_stops(n: 1..=3) = {
  for i in 1..=n { deliver(Id(1), endpoint: hook) -> fail Unreachable; }
  assert http.calls.size == n;
}

@on(irq(5))
@alloc(none)
@within(20us)
rule uart_rx() = machine {
  let h = ring.head.load(relaxed);
  if h - ring.tail.load(acquire) < 64 {
    ring.slots[h band 63] = Uart.data.read();
    ring.head.store(h + 1, release);
  }
}

handler Offline() = { http.send(_) -> fail Unreachable; }

@target(ultimate)
app Site(rules: [deliver, sweep]);
```

What comes from outside, a command, a request or a turn of the clock, begins only what the `app` names; an event reaches every listener.

## Expressions

| Want | Write |
|---|---|
| Type arguments, index | `List[Int]`, `seats[n]` (`<` is only comparison) |
| Ranges | `1..=200`, `0..<n` (bare `..` is illegal); a range is also a type; `Text[1..=200]`, `Text[6]`: a text by its size, which counts code points; `Bytes[16]` counts bytes |
| Lambda | `it` for one unnested argument, else `x => ...`; `(sum, x) => ...` takes two; `((a, b)) => ...` and `Line(sku, qty) => ...` take one and give its parts names |
| Choice | `if c then a else if d then b else e` as a value; `if c { } else { }` as a statement; `match x { A => 1; B(n) => n; C | D => 0; }`, where each side of `|` binds the same names; an arm with statements is a block: `A => { assert ok; }` |
| Test a variant | `x.is(Held(by, _))`: in a pattern, a name already in scope compares, a new one binds (nothing shadows, so never both). Variants begin with a capital letter, names that a pattern binds with a small one |
| Fail | `fail Err`; `x else fail Err`; a failure passes up by itself. What stands right of `x else` is one value or a `fail`; an operator there needs brackets: `(m[k] else 0) + 1` |
| Logic | `and or not implies`; `a <= b <= c` means both, and a chain runs one way, without `!=`; a guard's clauses `@guard(p else X, q else Y)` run in order; `s.all(p)`, `s.any(p)`, `s.sum()`, `s.sum(f)` |
| Modulo, bits | `mod`, `band bor bxor shl shr` (`%` is only percent) |
| Units | `10ms 60Hz 4KiB 80°C 70% 19.99USD 5u64`; compound `9.81[m/s²]`; `5m ± 0.1m` |
| Text | `"hi {name}"`, `date"2026-11-24"`, `url"..."`, `b"..."`; `t.matches(re"a+")` asks the whole text |
| Step by step | `let`, `var`, `=`, `for x in xs { }`, `while c { }`, `return`, `assert` |
| Ownership | `mut` on a parameter anywhere; `own` in `machine` only; `ref` there and as an argument of a `foreign` function |
| Reserved words | no name anywhere, not of a field or a parameter either: `and assert band bor bxor else fail false for foreign if implies in let machine match mod mut not or own pub ref return shl shr then true use var where while` |
| Words with a meaning in one place | `it` in an argument, `self` in a claim, `result` and `old` in a `@post`, `by` in an `@access`. They name what you like elsewhere; where one means something and the module calls something else so, it is an error, never a guess |

A block's value is its `return`; there is no tail expression. A `return` in a statement `if`, `for`, `while` or `match` leaves the declaration. A statement does something: it writes, has an effect, can fail or gives `()`; any other is E-TYPE-MISMATCH. Statements end in `;` or a closing `}`. Name arguments after the first unless the type makes order obvious. No overloading, shadowing, wildcard import, user operator, implicit conversion, null, exception, `+=` or `? :`. No name of the core library is reserved: what a program or a parameter calls so goes before it, everywhere (`now`, `max`, `Some`, `Option`), and that body then cannot call the free one.

**Maths symbols** `≤ ≥ ≠ ∈ ∧ ∨ ¬ ⇒ → × ÷ µs` are accepted; the formatter prints ASCII, which measured no worse. `² ³ ± °C` stay.

## Memory, time and place

| Fact | Write |
|---|---|
| Immutable | the default; `var` a local, `state` a place; `mut` marks a parameter a rule may change, and is a borrow in `machine` |
| Compile time | nothing: pure with constant inputs is computed in the build, within a counted step budget; host-dependent facts are excluded |
| Cache | `@memo(size: 1000) fn`: the last results are kept, so a recurrence takes each step once (pure only, no function as an argument; an error with `@alloc(none)`) |
| Hardware place | `@mmio(0x4000_0000) layout Uart(...)`: every access kept, in order |
| Waiting | no async or await; only a `task` waits, and a rule cannot call one: `all(a(), b())`, `race(a(), timeout(5s))`, which fails `Timeout` when the time ends first. A losing branch is cancelled, not undone: rules it committed stay |
| Parallel | nothing: pure maps may run in any order, rules stay atomic, no locks. `Float` `sum` uses one fixed tree, `fold` runs left to right, the first failure in source order is the one reported |
| Where it lives | one place: a state is one, and atomic means within it. What crosses a network is a library's, can be `Unreachable`, and its reply needs a `task` |
| Kept for later | `@place`, `Replicated`, a declaration without a body: not part of 1.0, and no name of a program ([020](../decisions/020-the-language-of-1-0-is-closed.md)) |

## Tests

| Want | Write |
|---|---|
| table | `@cases(...)`; on a `test` a row's value is what the body returns |
| property | parameters: values are generated from their types and shrunk |
| scenario | `@given(world)` then steps: `call;` is *when*; `call -> value;` is *when + then*; `call -> fail Err;` is a refusal |
| nested context | `@given(other_test)` |
| trace | a parameter of a `law`, `t: Trace[put \| crash]`, or `Trace[lines]` of a state; use `t.steps`, `t.states` |
| time, network, crash | handlers: `clock.advance(10min);`, `net.drop(1);` No mocks |

No step definitions: scenarios call rules directly. Given/when/then English is a rendering for human approval.

## Evidence

`refuted` is always an error. Otherwise every claim reports how it is known: **proven > bounded(k) > sampled > assumed > stated**, plus whether it is monitored at runtime and what it trusts. The compiler never rounds up. A `sketch` profile blocks only on type errors and refutations; `release` enforces the project's policy. Evidence is about the meaning; a backend's own fidelity is reported next to it.

## Minimal and sufficient

Leave a word out only if one visible rule recovers it: a type, inference, a named default policy. If two behaviours remain, the compiler asks (`E-OPEN`) and never guesses. Plumbing is never written: storage, routes, clients, parsing, pagination, retries, error mapping, wiring.

## A whole module

```slg
type Seat = Free | Held(by: Id[User], until: Time) | Sold(to: Id[User]);
type SeatNo = 1..=200;
state seats: Map[SeatNo, Seat];
const ana: Id[User] = Id(1);
const bob: Id[User] = Id(2);

fn open(s: Seat, t: Time) -> Bool = match s {
  Free => true;
  Held(_, until) => t >= until;
  Sold(_) => false;
}

@why("a buyer gets ten minutes to pay")
@uses(seats[n].write, clock.read)
@guard(open(seats[n], now()) else Taken)
pub rule hold(by: Id[User], n: SeatNo) -> Time = {
  let until = now() + 10min;
  seats[n] = Held(by, until);
  return until;
}

law sold_is_final(t: Trace[hold], n: SeatNo) =
  t.steps.all(it.before[n].is(Sold(_)) implies it.after[n] == it.before[n]);

@given(clock.at(0s), seats[1] -> Free)
test ana_holds = {
  hold(ana, 1) -> 10min;
  hold(bob, 1) -> fail Taken;
}
```

Full programs: [24](24-examples.md) (seats, todo, webhooks, movement, k8s service, PID, page allocator, B-tree + WAL).

## Libraries

`use cli;` that names no module loads the library `libs/cli/`. It is written in this grammar, in three files; the toolchain knows no library by name.

<!-- slg library.slg -->
```slg
// vocab.slg: what the library adds; a note without a body means what its runtime says
@allows(on) note cli(command: Text);                  // a trigger: @on(cli("add"))
@allows(app) note bin(name: Text);                    // an app note: @bin("todo")

@uses(out.write)
handler out {                                         // effects; the kind says who may use one
  @uses(out.write) rule line(text: Text);             // a rule sends it: out.line("hi")
  test text -> Text;                                  // a test reads it: out.text
}

app Tool(start: rule, @on(cli) other: rule);          // the parameters an app takes where it is used

// pretend.slg: what tests run; its state commits and rolls back with the rule
handler PretendOut(sent: mut List[Text] = []) = {
  out.line(text) -> sent.push(text);
  out.text -> sent.map(line => "{line}\n").join("");
}
```

What a rule sends leaves when it commits, so nobody is there for it to fail to. A call that waits for its reply is a `task` operation, and only that can fail: `@fails(Lost) task ask(n: Int) -> Int;`. A pretend fails with that error and no other.

A `kind` is the declarations that a use of it stands for, written as they would stand in the module:

```slg
use vocab;                                            // given, path, when

@allows(error) note status(code: 400..=599);

@allows(module)
kind error(data: List[Field]) -> Text {               // error Taken(seat: Int) = "seat {seat} is held";
  pub type this(data);                                // this: Taken; data: its fields
  pub const status: Int = if given(status) then status.code else 500;    // Taken.status
  pub fn cause(data) -> Text = body;                  // body: what stands behind the = of the use
}
```

A library declares no kind or note that the language has. A child named `this` is what the use declares; any other is `Taken.status`. A type and a state may both be `this`: `Seat` is the type where a type or a pattern stands and where it is called, the state elsewhere. `@each(f in data)` copies a child for each item of a list of the use: `column` is `Seat.column_row` for the field `row`; on a parameter, `rule ask(@each(f in data) f: f.type)`, it takes those fields. `@requires(p, "..")` on a kind says what a use must have (`E-KIND-FORM`). A note may have children too: `note retain(by: Name) { rule purge() = ..; }` on `state lines` gives `lines.purge`. A child may be of another library's kind: with `switch lamp;` in `kind room`, `Kitchen.lamp.flip()`. A name in the kind means what it means there, a name in the use what it means in the program.

`contract.slg` holds ordinary declarations, `foreign` ones for a C library, and becomes the module `cli`. `use cli.out;` in a vocabulary offers another library's handler, note or kind. A note's arguments are checked against its declared types; a `foreign` declaration may state only effects a loaded library declares. Where libraries are found: [`libs/README.md`](../../libs/README.md).

## Names

Language and CLI `spec-lang`, files `.slg`, code fence `slg`. Path is the module: `seats/core.slg` is `seats.core`, so each part of it is a name, `a_list.slg` and not `a-list.slg`. `use seats.core;` gives `core.hold`; `use seats.core.hold;` gives `hold`; `use web;` gives a library's kinds, notes and handlers. No core name is reserved: one of the program or of a `use` wins over it. Where the language binds `it`, `self`, `result`, `old` or `by`, a state, constant or function so called is `E-NAME-SHADOW`. A module owns its `state`: only its rules write it, in tests too. `use` has no cycles; an `event` breaks one. Only an `app` names targets and handlers and says which target a place is. The verbs: `view edit test diff story edges prove build land`.

## Limits

- This page says what the language is, not what runs: [the status](README.md#what-runs) has each form, and one that does not run is refused with a code.
- It is short. The exact rules are in [the type rules](30-type-rules.md), the names of the core in [the core library](28-standard-library.md), the forms in [the grammar](25-grammar.md).
