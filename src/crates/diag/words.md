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

- on a `state` of rows it says who may do what with a row, `@access(owner -> all, admin -> read)`. That hides rows in a `fn` with an `@access`, and in a rule none: `spec-lang explain row`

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

## `row` `owner` `admin` `subject`

> On a `state` of rows, or an entity: `@access(owner -> all, admin -> read)`; a row the caller may not write is `Missing`, one they may not read is in no answer of a `fn` with `@access`; a `rule` reads every row

- before `->` stands who: a field of the row, which is the caller's then, or a `fn` over `by`, or over `by` and the row. `owner` and `admin` are names of this program and no words of the language
- behind it stands what: `read`, `create`, `update`, `remove`, `write` for the last three, `all`, or several, `(read, remove)`
- it hides rows in a `fn` with an `@access`, and in what that calls. A rule that gives rows to its caller asks such a `fn`, or says itself which, `notes.values.filter(it.owner == by)`: of one that does neither `spec-lang test` says W-LINT-EVERY-ROW
- who may call is another question: each rule and `fn` that somebody outside can call has an `@access` of its own

```slg
type Note(owner: Int, text: Text);

state admins: Set[Int] = Set(9);

@access(owner -> all, admin -> read)
state notes: Map[Int, Note];

fn admin(by: Int) -> Bool = by in admins;

@access(true)
rule write(by: Int, id: Int, text: Text) = {
  notes[id] = Note(by, text);
}

@access(true)
fn texts(by: Int) -> List[Text] = notes.values.map(it.text);

// A rule: it counts the rows of everybody.
@access(true)
rule count(by: Int) -> Int = notes.size;

test each_sees_their_own = {
  write(1, id: 1, text: "milk");
  write(2, id: 2, text: "bread");
  write(2, id: 1, text: "salt") -> fail Missing;
  assert texts(1) == ["milk"] and texts(2) == ["bread"];
  assert texts(9) == ["milk", "bread"];
  count(1) -> 2;
}
```

## `@pii` `@secret`

> labels on a type, state, field or parameter: a value keeps them, and goes only where they are written

- whoever calls a rule gets its reply as it is, a `@secret` in it too: that is how a key reaches the one it is for
- a label does not hide a value on the disk: the store is a file of its owner alone (mode 0600), in clear

```slg
type Guest(name: Text, @pii mail: Text);

state guests: List[Guest];

@secret
state code: Text = "k7";

// Whoever is refused learns that the code was wrong, and nothing else of it.
@guard(given == code else WrongCode)
rule come(guest: Guest, @secret given: Text) = {
  guests.push(guest);
}

test only_with_the_code = {
  come(Guest("Ana", mail: "ana@example.org"), given: "k7");
  come(Guest("Bo", mail: "bo@example.org"), given: "k8") -> fail WrongCode;
  assert guests.map(it.name) == ["Ana"];
}
```

## `@tenant`

> on a record: each is of whoever its field `x` names, and what is made of it goes to them alone

- one fact of a private row that is for all, as that a door is in use, is a `state` of its own

```slg
type Person(name: Text);
type Door = 1..=3;

@tenant(to)
type Parcel(to: Id[Person], note: Text);

state parcels: Map[Door, Parcel];
// Whose parcel a door holds is private. That it is in use is for all, so it is a fact of its own.
state used: Set[Door];

@guard(not door in used else DoorInUse)
rule put(to: Id[Person], door: Door, note: Text) = {
  parcels[door] = Parcel(to, note);
  used.insert(door);
}

fn mine(by: Id[Person]) -> List[Parcel] = parcels.values.filter(it.to == by);

fn free() -> List[Door] = (1..=3).filter(not it in used);

test each_sees_their_own = {
  let ana = Id.fresh();
  let bo = Id.fresh();
  put(ana, door: 1, note: "books");
  put(bo, door: 1, note: "shoes") -> fail DoorInUse;
  assert mine(ana).map(it.note) == ["books"] and mine(bo) == [];
  assert free() == [2, 3];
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

> starting world of a test or a law; a test name starts where that test ended. What a handler was told or holds goes on; what it has only written down for the test, as `out.text` and `http.calls`, begins empty

- a handler that the `@given` names, `@given(refused, Answers())`, begins anew: what the other test told it is gone
- before a law it is for a world that calls hardly come to. All traces start there, so nothing is found that begins elsewhere: a start that cannot be is better ruled out by one more law, `t.states.all(w => ..)`

```slg
use cli;
use http;

state stamps: 0..=10 = 0;

rule stamp() = {
  stamps = stamps + 1;
  out.line("{stamps}");
}

@assume("to ask twice does no harm")
task buy() = {
  let reply = http.call(url"https://bank.example/pay") else fail Lost;
  if not reply.ok() { fail Refused; }
  stamp();
}

@given(stamps -> 8)
test nine = {
  buy();
  assert stamps == 9 and out.text == "9\n";
}

@given(nine)
test refused = {
  assert stamps == 9 and out.text == "";
  http.reply(402);
  buy() -> fail Refused;
}

@given(refused)
test refused_still = {
  assert http.calls == [];
  buy() -> fail Refused;
}
```

## `law` `Trace` `steps` `states` `before` `after` `at` `reply` `implies` `Ok` `Err`

> a claim that must always hold; part of the interface

- `Trace[up | reset]` makes calls of these rules alone; `Trace[n]`, of a state, of every rule that writes it
- a trace starts where the program begins, after some calls, or in any drawn world that the types allow and no law of the form `t.states.all(w => ..)` says cannot be; `@given(<a test>)` before a law starts them all where that test ends, and what goes wrong from any other start is not found
- time passes in a trace where it traces the rule of a timer, or a rule in it reads the clock: by a length that the program writes, a little less or more, or any up to twice the longest. A timer that is not in the `Trace[..]` never goes off there
- of a step `s`: `s.event` is the call, `s.reply` is `Ok(value)` or `Err(error)`, `s.before` and `s.after` are the worlds around it, `s.at` is its time; a world `w` has `w.at`
- a law reads no state: a `fn` that it asks takes the value, `seen(w.orders, who)`: `spec-lang explain world`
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

## `world`

> A trace starts from `@given`, or from any world its types, flows and laws allow

- a world `w` of `t.states`, and `s.before` and `s.after` of a step, has the states, `w.orders`, and its time, `w.at`. It has no `fn`, and nothing that was printed or sent: a test reads that, `out.text`
- a law reads no state, so it cannot call a `fn` that does: neither `w.seen(who)` nor `seen(who)`. A `fn` over the value is asked by both, by the law with `w.orders` and by everybody else with `orders`
- what a rule answered is in a step: `s.event.is(look(who)) and s.reply.is(Ok(found)) implies ..`

```slg
type Order(owner: Text, sum: Int);

state orders: Map[Int, Order];

// It takes the orders and reads none, so that a law can ask it too.
fn seen(all: Map[Int, Order], who: Text) -> List[Order] = all.values.filter(it.owner == who);

rule put(by: Text, no: Int, sum: Int) = {
  orders[no] = Order(by, sum);
}

fn mine(by: Text) -> List[Order] = seen(orders, who: by);

law nobody_sees_more(t: Trace[put], who: Text) =
  t.states.all(w => seen(w.orders, who).all(it.owner == who));

test each_sees_their_own = {
  put("ana", no: 1, sum: 5);
  put("bo", no: 2, sum: 7);
  assert mine("ana").map(it.sum) == [5];
}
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

## `Entry`

> a `Map` goes over its values

- its parts are `e.key` and `e.value`. A small function takes it apart too, `Entry(k, v) => ..`, and a `for` does not
- no program makes one or writes its type: what `m.entries` gives is a list of them

```slg
state stock: Map[Text, Int] = Map("tea" -> 3, "milk" -> 0);

fn gone() -> List[Text] = stock.entries.filter(Entry(_, n) => n == 0).map(e => e.key);

rule count_all() -> Int = {
  var sum = 0;
  for e in stock.entries { sum = sum + e.value; }
  return sum;
}

test milk_is_gone = {
  assert gone() == ["milk"];
  count_all() -> 3;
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

## `@why`

> the reason; tracked to laws and tests, never itself "proven"

- a `pub` rule without one is told so, `W-LINT-WHY`

```slg
state seats: Int = 2;

@why("a seat is sold once")
@guard(seats > 0 else SoldOut)
@uses(seats.write)
pub rule sell() = {
  seats = seats - 1;
}

test the_last_seat_is_the_last = {
  sell();
  sell();
  sell() -> fail SoldOut;
}
```

## `pub` `@uses`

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

- `"{who}"` is the id as a program writes it, `Id(7)`. Whoever outside is told an id gets the number alone, `"{who.text}"`, `7`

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
  let bob: Id[User] = Id(7);
  assert "{bob}" == "Id(7)" and "{bob.text}" == "7";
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

## `app` `@target`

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

## `@on`

> what calls it: an `event`, `tick(60Hz)`, `every(6h)`, or a library's trigger

- a `fn` answers what only asks, `@on(http.get("/seats"))`. The page of a library lists its triggers: `spec-lang explain http`

```slg
use cli;

event sold(cups: Int);

state today: Int = 0;
state ever: Int = 0;

// A command of a shell calls it, in an app that names it.
@on(cli("sell"))
rule sell(cups: Int) = {
  today = today + cups;
  sold.emit(cups);
}

// The event does, with what it tells.
@on(sold)
rule count(cups: Int) = {
  ever = ever + cups;
}

// The clock does.
@on(every(24h))
rule close() = {
  today = 0;
}

test a_day = {
  sell(2);
  clock.advance(24h);
  assert today == 0 and ever == 2;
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

## `Token`

> effects, seeded and replayable in tests

- `Token("k7")` is the one with that text, for a test or for what somebody sends

```slg
type Link(to: Text);

@secret
state links: Map[Token, Link];

rule share(to: Text) -> Token = {
  let key = random.token();
  links[key] = Link(to);
  return key;
}

rule follow(key: Token) -> Text = links[key].to;

test a_key_opens_one_link = {
  let key = share("photos");
  follow(key) -> "photos";
  follow(random.token()) -> fail Missing;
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

## `@retry` `backoff` `exponential` `exhausted`

> delivery policy, `@retry` of a `task` alone; `exhausted` runs when the last try fails

- `backoff: exponential` waits 1, 2, 4, 8 s and so on, each time twice as long and never more than an hour. It takes no number: `exponential(2s)` is no form. `backoff: 5s` waits 5 s each time
- each try does all steps again. What the text shows to be unsafe then is `E-OPEN`: a rule that would add, emit or start once more, and a call of another machine that may go out under another key, or ask for something else under the same one. Where money moves give it a key of its own, `"shop-charge-{order}"`: whether it names the right thing is your word. `spec-lang explain E-OPEN/retry-under-another-key`

```slg
state given_up: Bool = false;

rule knock() = {
  fail Nobody;
}

rule give_up() = {
  given_up = true;
}

@retry(3, backoff: exponential, exhausted: give_up)
task visit() = {
  knock();
}

test the_third_try_is_the_last = {
  visit.start();
  clock.advance(1s + 1s);
  assert not given_up;
  clock.advance(1s);
  assert given_up;
}
```

## `@assume`

> on a `task`: its steps may be done twice, for a reason nobody proves; always listed in reports

```slg
state sent: Int = 0;

rule send() = {
  sent = sent + 1;
}

@assume("whoever reads a greeting twice does not mind")
@retry(3, on: Missing)
task greet() = {
  send();
}

test greets = {
  greet();
  assert sent == 1;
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

## `@alloc`

> time and memory budgets

- `none` is all it takes: a body that makes a text, a list or a map is `E-BUDGET`, here or in what it calls

```slg
@alloc(none)
@cases(3 -> 7, 100 -> 201)
fn slot(n: 0..=1000) -> Int = n * 2 + 1;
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

> Liveness: `t.eventually(p)`, `t.within(5s, p)`; they assume fair scheduling and say so. Where a law says `within`, time passes only while nothing waits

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

## `@mmio` `layout`

> every access kept, in order

```slg
@mmio(0x4000_0000)
layout Lamp(on: u8, level: u8);

// A register is no place: each access is one, in this order, and none is left out.
rule shine(level: u8) = machine {
  Lamp.level.write(level);
  Lamp.on.write(1);
}

test shines = {
  shine(9);
  assert Lamp.writes == [("level", 9), ("on", 1)];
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
