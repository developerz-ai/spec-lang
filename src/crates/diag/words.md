# Words

What `spec-lang explain <word>` says of a word of the language: the line of the [card](../../../docs/idea/01-language-card.md) that says it, word for word, and one small program that uses it. A section names every word it is for. `tests/lessons.rs` holds this file to what it holds [`lessons.md`](lessons.md) to, and each form to its words.

## `fn` `->` `=` `@cases`

> table test on a `fn` or parameterised `test`

```slg
@cases(1 -> 3, 2 -> 6)
fn price(cups: Int) -> Int = cups * 3;
```

## `type` `|` `..=` `..<` `range` `record` `sum`

> a set of values: range, record, sum (`A \| B(x: T)`), or `T where claim`

```slg
type Size = Small | Large;
type Cups = 1..=20;
type Shelf = 0..<8;
type Order(size: Size, cups: Cups = 1, shelf: Shelf = 0);

fn price(order: Order) -> Int = (if order.size == Large then 4 else 3) * order.cups;

test an_order_is_a_cup_if_nobody_says = {
  assert price(Order(Large)) == 4 and price(Order(Small, cups: 2)) == 6;
}
```

## `where` `self` `claim`

> claim; `self` is the value

```slg
type Even = Int where self mod 2 == 0;

fn half(n: Even) -> Int = (0..=n).filter(k => k + k == n).first;

test halves(n: 0..=9) = {
  assert half(n + n) == n;
}
```

## `with`

> copy with a change

```slg
type Task(title: Text, done: Bool = false);

fn finish(task: Task) -> Task = task.with(done: true);

test finishes = {
  assert finish(Task("rest")) == Task("rest", done: true);
}
```

## `const`

> a fixed value · a place that rules change

```slg
const most: Int = 3;

@cases(2 -> true, 3 -> true, 4 -> false)
fn fits(n: Int) -> Bool = n <= most;
```

## `state` `rule`

> **state + event -> new state + effects + reply.** Parameters are the event. Atomic; never waits on the outside world

```slg
state stamps: Int = 0;

rule buy(cups: Int) -> Int = {
  stamps = stamps + cups;
  return stamps;
}

test counts = {
  buy(2);
  buy(1) -> 3;
}
```

## `@guard`

> runtime refusal with a typed error, checked before the body

```slg
state left: Int = 1;

@guard(left > 0 else SoldOut)
rule take() = {
  left = left - 1;
}

test one_and_no_more = {
  take();
  take() -> fail SoldOut;
}
```

## `@access` `by`

> may this caller call at all: a Bool over `by` and the parameters, default `NotFound`

```slg
state owner: Int = 1;
state name: Text = "";

@access(by == owner)
rule rename(by: Int, to: Text) = {
  name = to;
}

test a_stranger_learns_nothing = {
  rename(2, to: "x") -> fail NotFound;
  rename(1, to: "y");
  assert name == "y";
}
```

## `@pre` `@post` `result` `old`

> caller's duty · promise; `result`, `old(x)` available in `@post`

```slg
state left: Int = 5;

@pre(n > 0)
@post(result == left, left == old(left) - n)
rule take(n: Int) -> Int = {
  left = left - n;
  return left;
}

test two_are_gone = {
  take(2) -> 3;
}
```

## `fail` `else`

> `fail Err`; `x else fail Err`; a failure passes up by itself

```slg
state balance: Map[Text, Int];

fn of(who: Text) -> Int = balance[who] else 0;

rule pay(who: Text, n: Int) = {
  let has = balance[who] else fail NoAccount;
  if has < n { fail Insufficient; }
  balance[who] = has - n;
}

@given(balance -> Map("ana" -> 5))
test pays_what_is_there = {
  pay("bob", n: 1) -> fail NoAccount;
  pay("ana", n: 6) -> fail Insufficient;
  pay("ana", n: 2);
  assert of("ana") == 3 and of("bob") == 0;
}
```

## `test` `assert` `property`

> parameters: values are generated from their types and shrunk

```slg
fn larger(a: Int, b: Int) -> Int = if a > b then a else b;

test of_two = {
  assert larger(2, b: 3) == 3;
}

test is_one_of_them(a: Int, b: Int) = {
  assert larger(a, b) in [a, b] and larger(a, b) >= a;
}
```

## `@given`

> starting world of a test or a law; a test name starts from its end state

```slg
state stamps: 0..=10 = 0;

rule buy() = {
  stamps = stamps + 1;
}

@given(stamps -> 8)
test nine = {
  buy();
  assert stamps == 9;
}

@given(nine)
test ten = {
  buy();
  assert stamps == 10;
}
```

## `law` `Trace` `steps` `states` `before` `after` `reply` `implies` `Ok` `Err`

> a claim that must always hold; part of the interface

```slg
state n: Int = 0;

@guard(n < 5 else Full)
rule up() = {
  n = n + 1;
}

rule reset() = {
  n = 0;
}

law never_above_five(t: Trace[up | reset]) =
  t.states.all(w => w.n <= 5);

law up_adds_one(t: Trace[up | reset]) =
  t.steps.all(s => s.event.is(up()) and s.reply.is(Ok(_)) implies s.after.n == s.before.n + 1);

law only_the_last_is_refused(t: Trace[up | reset]) =
  t.steps.all(s => s.reply.is(Err(_)) implies s.before.n == 5);
```

## `match` `=>` `_` `is`

> in a pattern, a name already in scope compares, a new one binds (nothing shadows, so never both)

```slg
type Seat = Free | Held(by: Text) | Sold(to: Text);

fn owner(s: Seat) -> Text = match s {
  Free => "nobody";
  Held(by) => by;
  Sold(to) => to;
}

test knows_who = {
  assert owner(Held("ana")) == "ana" and not Free.is(Held(_));
}
```

## `if` `then` `let` `var` `for` `while` `return`

> A block's value is its `return`; there is no tail expression.

```slg
fn fizz(n: Int) -> Text = {
  let third = n mod 3 == 0;
  return if third then "fizz" else "{n}";
}

fn first_powers(up_to: Int) -> List[Int] = {
  var powers: List[Int] = [];
  var next = 1;
  while next <= up_to {
    powers.push(next);
    next = next + next;
  }
  return powers;
}

fn count_even(xs: List[Int]) -> Int = {
  var even = 0;
  for x in xs {
    if x mod 2 == 0 { even = even + 1; }
  }
  return even;
}

test step_by_step = {
  assert first_powers(9) == [1, 2, 4, 8] and count_even([1, 2, 4]) == 2;
  assert fizz(3) == "fizz" and fizz(4) == "4";
}
```

## `it` `lambda`

> `it` for one unnested argument, else `x => ...`

```slg
test asks_each = {
  assert [1, 2, 3].filter(it > 1) == [2, 3];
  assert [1, 2, 3].fold(0, (sum, x) => sum + x) == 6;
}
```

## `List` `Set` `[]`

> `1..=n` iterates; `[]`, `[1, 2]`, `Map()`, `Map(a -> 1)`, `Set(1, 2)`

```slg
state queue: List[Text] = [];
state seen: Set[Text];

rule arrive(who: Text) = {
  queue.push(who);
  seen.insert(who);
}

test in_order = {
  arrive("bob");
  arrive("ana");
  arrive("bob");
  queue -> ["bob", "ana", "bob"];
  assert seen == Set("ana", "bob") and queue.first == "bob" and queue.size == 3;
}
```

## `Map` `in`

> `m[k]` fails with `Missing`; `m[k] else v`, `m.get(k) -> Option`, `k in m`. Never a silent default

```slg
type Room(name: Text, seats: Int);
state rooms: Map[Int, Room];

rule open(no: Int, name: Text) = {
  rooms[no] = Room(name, seats: 4);
}

rule widen(no: Int) = {
  rooms[no].seats = rooms[no].seats + 2;
}

rule close(no: Int) = {
  rooms.remove(no);
}

test opens_and_closes = {
  open(7, name: "blue");
  widen(7);
  assert 7 in rooms and rooms[7].seats == 6 and rooms.values.map(it.name) == ["blue"];
  close(7);
  widen(7) -> fail Missing;
  assert rooms == Map();
}
```

## `Option` `Some` `none`

> `m[k]` fails with `Missing`; `m[k] else v`, `m.get(k) -> Option`, `k in m`. Never a silent default

```slg
type Task(title: Text, owner: Option[Text] = none);

fn who(task: Task) -> Text = match task.owner {
  Some(name) => name;
  none => "nobody";
}

test has_an_owner_or_none = {
  assert who(Task("rest")) == "nobody";
  assert who(Task("work", owner: Some("ana"))) == "ana";
}
```

## `Text` `{}` `interpolation`

> No overloading, shadowing, wildcard import, user operator, implicit conversion, null, exception, `+=` or `? :`.

```slg
fn greet(name: Text, visits: Int) -> Text = "Hello {name.trim()}, visit {visits + 1}";

test greets = {
  assert greet(" Ana ", visits: 2) == "Hello Ana, visit 3";
  assert "a,b".split(",").size == 2 and "abc".starts_with("ab");
}
```

## `Int` `mod` `band` `bor` `bxor` `shl` `shr` `^`

> `mod`, `band bor bxor shl shr` (`%` is only percent)

```slg
const lap: Int = 17;

test counts = {
  assert lap mod 5 == 2 and 1 shl 4 == 2 ^ 4 and 16 shr 3 == 2;
  assert (6 band 3) == 2 and (6 bor 3) == 7 and (6 bxor 3) == 5;
  assert (0 - 3).abs() == 3 and 12.clamp(0, hi: 9) == 9;
}
```

## `Bool` `and` `or` `not`

> `and or not implies`; `a <= b <= c` means both

```slg
fn closed(hour: Int, holiday: Bool) -> Bool = holiday or not (9 <= hour < 17);

test nobody_is_there = {
  assert closed(17, holiday: false) and closed(12, holiday: true);
  assert not closed(9, holiday: false);
}
```

## `@why` `pub` `@uses`

> effects; inferred when private, written when `pub`

```slg
state visits: Int = 0;

@why("a visit is counted once")
@uses(visits.write)
pub rule visit() = {
  visits = visits + 1;
}

test counts = {
  visit();
  assert visits == 1;
}
```

## `use` `module`

> `use seats.core;` gives `core.hold`; `use seats.core.hold;` gives `hold`; `use web;` gives a library's kinds, notes and handlers.

```slg
use cli;

state visits: Int = 0;

rule visit() = {
  visits = visits + 1;
  out.line("{visits} so far");
}

test says_how_many = {
  visit();
  assert out.text == "1 so far\n";
}
```

## `app` `@on` `@target`

> Only an `app` names targets and handlers and says which target a place is.

```slg
use cli;

state visits: Int = 0;

@on(cli("visit"))
rule visit() = {
  visits = visits + 1;
  out.line("{visits} so far");
}

@target(ts)
@bin("visits")
@store(file(".visits.json"))
app Visits(rules: [visit]);

test says_how_many = {
  visit();
  assert out.text == "1 so far\n";
}
```

## `event` `emit`

> a fact a rule emits and `@on` listens to

```slg
event sold(cups: Int);
state stamps: Int = 0;

rule sell(cups: 1..=9) = {
  sold.emit(cups);
}

@on(sold)
rule stamp(cups: Int) = {
  stamps = stamps + cups;
}

test a_sale_is_heard = {
  sell(3);
  assert stamps == 3;
}
```

## `clock` `now` `every`

> `now()` is time since the world began

```slg
state rang: List[Time];

@on(every(10min))
rule ring() = {
  rang.push(now());
}

test twice_in_twenty_minutes = {
  clock.advance(20min);
  assert rang == [10min, 20min];
}
```

## `random`

> effects, seeded and replayable in tests

```slg
state rolled: 1..=6 = 1;

rule roll() = {
  rolled = random.int(1..=6);
}

test a_seed_is_one_story = {
  random.seed(7);
  roll();
  let first = rolled;
  random.seed(7);
  roll();
  assert rolled == first;
}
```

## `@idempotent`

> same key and payload replays the first reply; same key, different payload is `fail KeyReused`

```slg
state stamps: Int = 0;

@idempotent(order)
rule stamp(order: Int) -> Int = {
  stamps = stamps + 1;
  return stamps;
}

test twice_is_once = {
  stamp(7) -> 1;
  stamp(7) -> 1;
  assert stamps == 1;
}
```

## `task` `start` `tasks`

> steps over many commits: each rule it calls commits alone; may call out and use the reply; resumes after a crash

```slg
state sent: List[Text];

rule send(what: Text) = {
  sent.push(what);
}

task greet() = {
  send("hello");
  send("goodbye");
}

test each_step_commits = {
  greet.start();
  tasks.drain();
  assert sent == ["hello", "goodbye"];
}
```

## `@retry` `backoff` `exhausted`

> delivery policy; `exhausted` runs when the last try fails

```slg
state given_up: Bool = false;

rule knock() = {
  fail Nobody;
}

rule give_up() = {
  given_up = true;
}

@retry(3, backoff: 5s, exhausted: give_up)
task visit() = {
  knock();
}

test the_third_try_is_the_last = {
  visit.start();
  clock.advance(9s);
  assert not given_up;
  clock.advance(1s);
  assert given_up;
}
```

## `@within`

> `over: stop` or `over: refuse` acts on overrun

```slg
state steps: Int = 0;

rule step() = {
  steps = steps + 1;
}

@within(5s, over: refuse)
task walk() = {
  step();
  step();
}

test in_time = {
  walk();
  assert steps == 2;
}
```

## `race` `timeout`

> no async or await; only a `task` waits

```slg
task ask(price: Int) -> Int = {
  return price;
}

task both() -> Int = {
  let prices = all(near: ask(3), far: ask(4));
  return prices.near + prices.far;
}

task soon() -> Int = {
  return race(ask(3), timeout(5s));
}

test all_waits_for_each_and_race_for_one = {
  both() -> 7;
  soon() -> 3;
}
```

## `eventually` `within`

> Liveness: `t.eventually(p)`, `t.within(5s, p)`; they assume fair scheduling and say so

```slg
state is_lit: Bool = false;

rule light() = {
  is_lit = true;
}

@on(every(10s))
rule turn_off() = {
  is_lit = false;
}

law it_goes_out(t: Trace[light | turn_off]) =
  t.steps.all(s => s.event.is(light()) implies t.within(10s, not it.is_lit))
  and t.eventually(not it.is_lit);
```

## `crash`

> After a crash, finished steps of the attempt are not run again

```slg
state steps: Int = 0;

rule step() = {
  steps = steps + 1;
}

task walk() = {
  step();
  step();
}

law a_crash_undoes_nothing(t: Trace[walk | crash]) =
  t.steps.all(s => s.event.is(crash()) implies s.after.steps == s.before.steps);
```

## `flow` `@edge` `via`

> a state machine every writer of that place must obey

```slg
type Status = Open | Done;
type Task(status: Status = Open);
state tasks: Map[Int, Task];

@edge(Open -> Done, via: close)
flow Life(at: Task.status);

rule close(id: Int) = {
  tasks[id].status = Done;
}

@given(tasks -> Map(1 -> Task()))
test what_is_done_stays_done = {
  close(1);
  close(1) -> fail IllegalMove;
}
```

## `kind`

> A `kind` is the declarations that a use of it stands for, written as they would stand in the module:

```slg
use errors;

state held: Map[Int, Text];

// A use of the kind `error`: `Taken`, `Taken.status`, `Taken.cause` and more.
@status(409)
error Taken(seat: Int) = "seat {seat} is held";

rule hold(seat: Int, who: Text) = {
  if seat in held { fail Taken(seat); }
  held[seat] = who;
}

test a_refusal_says_what_it_is = {
  hold(7, who: "ana");
  hold(7, who: "bob") -> fail Taken(7);
  assert Taken.status == 409 and Taken.cause(7) == "seat 7 is held";
}
```

## `foreign`

> foreign: evidence starts at assumed

```slg
fn hash(n: Int) -> Int = foreign c "fast_hash";

fn bucket(h: Int) -> Int = h mod 8;

test buckets(h: Int) = {
  assert bucket(h) in 0..=7;
}
```

## `?` `hole`

> hole: runs until reached, then Blocked

```slg
fn price(cups: Int) -> Int = if cups == 0 then 0 else ?price;

test nothing_costs_nothing = {
  assert price(0) == 0;
}
```
