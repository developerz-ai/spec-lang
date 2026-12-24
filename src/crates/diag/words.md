# Words

What `spec-lang explain <word>` says of a word of the language: the line of the [card](../../../docs/idea/01-language-card.md) that says it, word for word, and one small program that uses it. A section names every word it is for; what a program cannot show stands between the two, a line that begins with `- ` for each. `tests/lessons.rs` holds this file to what it holds [`lessons.md`](lessons.md) to, and each form to its words.

## `fn` `->` `=` `@cases`

> table test on a `fn` or parameterised `test`

```slg
@cases(1 -> 3, 2 -> 6)
fn price(cups: Int) -> Int = cups * 3;
```

## `type` `|` `..=` `..<` `range` `record` `sum`

> a set of values: range, record, sum (`A \| B(x: T)`), or `T where claim`

- nothing lists the values of a sum: say them once, `const sizes: List[Size] = [Small, Large];`. A `match` without one of them is an error, a list is not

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

## `@memo`

> the last results are kept, so a recurrence takes each step once

```slg
@memo(size: 100)
@cases(1 -> 1, 10 -> 55, 90 -> 2880067194370816120)
fn fib(n: 0..=180) -> Int = if n < 2 then n else fib(n - 1) + fib(n - 2);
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

## `@fails`

> errors the body can raise beyond its guards, the edges of a `flow` and `Missing`

```slg
state balance: Map[Text, Int];

@fails(NoAccount)
pub fn of(who: Text) -> Int = balance[who] else fail NoAccount;

@fails(NoAccount)
@why("a debt is written down")
@uses(balance[who].write)
@guard(n > 0 else Nothing)
pub rule pay(who: Text, n: Int) = {
  balance[who] = of(who) - n;
}

test only_who_has_an_account_pays = {
  pay("ana", n: 1) -> fail NoAccount;
  pay("ana", n: 0) -> fail Nothing;
}
```

## `try_call`

> `match try_call(f) { Ok(v) => ...; Err(e) => ...; }` handles a failure here

```slg
state left: Int = 1;

@guard(left > 0 else SoldOut)
rule take() -> Int = {
  left = left - 1;
  return left;
}

rule ask() -> Text = {
  match try_call(take()) {
    Ok(n) => { return "yes, and {n} left"; }
    Err(_) => { return "none left"; }
  }
}

test a_refusal_is_answered = {
  ask() -> "yes, and 0 left";
  ask() -> "none left";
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

- before a law it is for a world that calls hardly come to. All traces start there, so nothing is found that begins elsewhere: a start that cannot be is better ruled out by one more law, `t.states.all(w => ..)`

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

## `law` `Trace` `steps` `states` `before` `after` `at` `reply` `implies` `Ok` `Err`

> a claim that must always hold; part of the interface

- `Trace[up | reset]` makes calls of these rules alone; `Trace[n]`, of a state, of every rule that writes it
- a trace starts where the program begins, after some calls, or in any drawn world that the types allow and no law of the form `t.states.all(w => ..)` says cannot be; `@given(<a test>)` before a law starts them all where that test ends, and what goes wrong from any other start is not found
- time passes in a trace where it traces the rule of a timer, or a rule in it reads the clock: by a length that the program writes, a little less or more, or any up to twice the longest. A timer that is not in the `Trace[..]` never goes off there
- of a step `s`: `s.event` is the call, `s.reply` is `Ok(value)` or `Err(error)`, `s.before` and `s.after` are the worlds around it, `s.at` is its time; a world `w` has `w.at`
- `after: 30min` in `@edge(Open -> Late, after: 30min)` is how long a value may stay as it is: `spec-lang explain @edge`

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

test two = {
  up();
  up();
  assert n == 2;
}

@given(two)
law two_stay(t: Trace[up]) =
  t.states.all(w => w.n >= 2);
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

> Collections: `size filter map flat_map fold sum min max all any find position distinct sort(key) reversed take drop zip group_by first last get contains push insert remove keys values entries`.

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
  assert rooms.entries.filter(e => e.value.seats > 4).map(e => e.key) == [7];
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

> Text: `size split join trim lower starts_with replace bytes`.

```slg
fn greet(name: Text, visits: Int) -> Text = "Hello {name.trim()}, visit {visits + 1}";

test greets = {
  assert greet(" Ana ", visits: 2) == "Hello Ana, visit 3";
  assert "a,b".split(",").size == 2 and "abc".starts_with("ab");
}
```

## `Regex` `matches`

> `t.matches(re"a+")` asks the whole text

```slg
type Slug = Text where self.matches(re"[a-z0-9]+(-[a-z0-9]+)*");

fn home(of: Slug) -> Text = "/{of}/";

// What may stand around a part is written too. `.` takes any character but a line feed.
const urgent: Regex = re".*URGENT.*";
fn is_urgent(line: Text) -> Bool = line.matches(urgent);

test the_whole_text_is_asked = {
  assert is_urgent("re: URGENT!") and not "re: URGENT!".matches(re"URGENT");
  assert "two\nlines".contains("lines") and not "two\nlines".matches(re".*lines.*");
  assert "7".matches(re"\d") and "7".matches(re"[0-9]") and re"\d" != re"[0-9]";
}

test a_slug_is_drawn_from_its_pattern(s: Slug) = {
  assert home(s).size == s.size + 2 and not s.contains("--");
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

## `Time` `1min` `9h`

> one type, `Time`; `now()` is time since the world began, `10min` is the same unit

- a test begins at `0s`, where `now() - placed` and `now() + placed` are the same for what is placed at once: `@given(clock.at(9h))` begins it later

```slg
state until: Time = 0s;

@guard(until <= now() else Taken)
rule hold(minutes: 1..=10) = {
  until = now() + minutes * 1min;
}

@given(clock.at(9h))
test a_hold_ends = {
  hold(10);
  clock.advance(9min);
  hold(1) -> fail Taken;
  clock.advance(1min);
  hold(1);
  assert until == 9h + 11min;
}
```

## `Money` `Decimal` `EUR` `split` `round` `half_even`

> `.round(half_even)` is how `Decimal` and `Money` come back to their scale

```slg
const vat: Decimal = 0.19;

@cases((10.00EUR) -> 11.90EUR, (0.99EUR) -> 1.18EUR)
fn with_vat(net: Money[EUR]) -> Money[EUR] = (net * (1 + vat)).round(half_even);

test three_share_a_bill = {
  assert 10.00EUR.split(3) == [3.34EUR, 3.33EUR, 3.33EUR];
}
```

## `Bytes` `to_bytes` `of_bytes`

> `b"..."`

```slg
const magic: Bytes = b"\x7fS";

// A word becomes bytes and back in an order that is named: the lowest byte first is `little`.
fn head(size: u16) -> Bytes = magic + size.to_bytes(little);

fn size_of(b: Bytes) -> u16 = u16.of_bytes(b.drop(2), little);

test there_and_back = {
  assert head(258) == b"\x7fS\x02\x01";
  assert head(258)[2] == 2;
  assert size_of(head(258)) == 258;
}
```

## `Date`

> `date"2026-12-23"` is a `Date`: a day of the calendar, without a time and without a zone. `due + 3` is three days later, `later - earlier` an `Int` of days.

```slg
type Loan(book: Text, due: Date);

fn lend(book: Text, today: Date) -> Loan = Loan(book, due: today + 21);
fn days_late(loan: Loan, today: Date) -> Int = (today - loan.due).max(0);

test three_weeks = {
  let loan = lend("Emma", today: date"2026-12-23");
  assert loan.due == date"2027-01-13" and loan.due.weekday == 3;
  assert days_late(loan, today: date"2027-01-15") == 2;
  assert date"2024-03-01" - date"2024-02-28" == 2;
}
```

## `Url`

> `url"https://a.example/x?y=1"` is a `Url`: an address with a host, in the one form that the URL standard gives it, so equal ones are one text. `u.scheme`, `u.host` and `u.path` are `Text`; `u.port`, `u.query` and `u.fragment` are there or `none`.

```slg
type Hook(to: Url, seen: Int = 0);

const home: Url = url"https://hooks.example.com/shop/1";

fn is_safe(to: Url) -> Bool = to.scheme == "https" and to.host != "localhost" and to.port == none;

test goes_where_it_says = {
  assert is_safe(home) and Hook(home).to.path == "/shop/1";
  assert not is_safe(url"https://localhost/") and not is_safe(url"https://a.example:8443/");
  assert url"https://shop.example@other.example/".host == "other.example";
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

## `Id`

> `Id.fresh()`, `random.token()`, `random.int(1..=6)`: effects, seeded and replayable in tests

```slg
type User(name: Text);
type Room(seats: Int);

state users: Map[Id[User], User];
state guests: Map[Id[Room], Id[User]];

// An id that nobody has; what it is an id of, the place says that it goes to.
rule join(name: Text) -> Id[User] = {
  let who: Id[User] = Id.fresh();
  users[who] = User(name);
  return who;
}

// `take(who, room: who)` does not check: an id of a user is none of a room.
rule take(who: Id[User], room: Id[Room]) = {
  guests[room] = who;
}

// A test may write an id by hand.
test a_room_knows_its_guest = {
  let ana = join("Ana");
  take(ana, room: Id(7));
  assert users[guests[Id(7)]].name == "Ana";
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

- in a test time passes by `clock.advance(20min);` alone, and what falls due on the way happens at its time; in the trace of a law it passes by itself: `spec-lang explain Trace`
- a test begins at `0s`; `@given(clock.at(9h))` begins it later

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

> delivery policy, `@retry` of a `task` alone; `exhausted` runs when the last try fails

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

- `flow Life(at: Task.status)`: `at` names the field that the flow is about
- `after: 1d` makes the move when the value has stayed so long: in a test by `clock.advance(1d);`, in the trace of a law by itself

```slg
type Status = Open | Done | Late;
type Task(status: Status = Open);
state tasks: Map[Int, Task];

@edge(Open -> Done, via: close)
@edge(Open -> Late, after: 1d)
flow Life(at: Task.status);

rule add(id: Int) = {
  tasks[id] = Task();
}

rule close(id: Int) = {
  tasks[id].status = Done;
}

test in_time_or_late = {
  add(1);
  add(2);
  close(1);
  close(1) -> fail IllegalMove;
  clock.advance(1d);
  assert tasks[1].status == Done and tasks[2].status == Late;
}
```

## `note` `@allows`

> `@allows` says where a new note may go: kinds, or `on` for a trigger

```slg
@why("how long a rule may be reviewed after it changed")
@allows(rule)
note reviewed(by: Text, days: 1..=90 = 30);

state open: Bool = false;

@reviewed("ana", days: 7)
rule unlock() = {
  open = true;
}

test unlocks = {
  unlock();
  assert open;
}
```

## `handler`

> extend the vocabulary · declare or implement an effect · compose and pick targets

```slg
@why("letters that leave the house")
@uses(post.write)
handler post {
  @uses(post.write)
  rule send(to: Text);

  test sent -> List[Text];
}

// What a test runs instead of a postman.
handler Pretend(all: mut List[Text] = []) = {
  post.send(to) -> all.push(to);
  post.sent -> all;
}

rule invite(who: Text) = {
  post.send(who);
}

test an_invitation_is_a_letter = {
  invite("ana");
  assert post.sent == ["ana"];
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

## `machine`

> machine: memory, layout, interrupts

```slg
type Marks(bits: u64 = 0) {
  fn has(m: Marks, i: 0..<64) -> Bool = m.bits band (1u64 shl i) != 0;

  // What is lent by `mut` is changed where it stands.
  rule set(m: mut Marks, i: 0..<64) = machine {
    m.bits = m.bits bor (1u64 shl i);
  }
}

state seen: Marks = Marks();

rule mark(i: 0..<64) = {
  seen.set(i);
}

test only_what_was_marked = {
  mark(3);
  assert seen.has(3) and not seen.has(4);
}
```

## `mut` `own`

> `mut` on a parameter anywhere; `own` in `machine` only

```slg
type Ticket(no: Int);

state next: Int = 1;
state back: List[Int];

rule raise(n: mut Int, by: Int) = {
  n = n + by;
}

// What is given as `own` has one owner, who gives it on or gives it back, once.
rule take() -> own Ticket = machine {
  let no = next;
  raise(mut next, by: 1);
  return Ticket(no);
}

rule give_back(t: own Ticket) = machine {
  back.push(t.no);
}

test there_and_back = {
  let first = take();
  let second = take();
  give_back(first);
  assert second.no == 2 and back == [1];
}
```

## `laws` `conserved`

> a claim that must always hold; part of the interface

```slg
type Person = Ana | Bob;

state balance: Map[Person, Int] = Map(Ana -> 10, Bob -> 5);

rule transfer(from: Person, to: Person, amount: 1..=20) = {
  balance[from] = balance[from] - amount;
  balance[to] = balance[to] + amount;
}

// Nobody has to think of this one: `spec-lang laws` watches the traces of a program and offers what was always true of
// them and stands nowhere, each with a small mistake that it would catch.
law balance_is_conserved(t: Trace[transfer]) =
  t.steps.all(s => s.after.balance.values.sum() == s.before.balance.values.sum());
```

## `proven` `sampled` `prove`

> **proven > bounded(k) > sampled > assumed > stated**

```slg
type Percent = 0..=100;

// `spec-lang test` draws a hundred values of `n` for the test: sampled. `spec-lang prove` shows of every `n` that what
// `rest` gives is a `Percent` again: proven.
fn rest(n: Percent) -> Percent = 100 - n;

test nothing_is_lost(n: Percent) = {
  assert n + rest(n) == 100;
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
