# Lessons

What a diagnostic teaches beside its fix: the line of the [card](../../../docs/idea/01-language-card.md) that applies, word for word, and one minimal correct form. A section names every code it is for. `tests/lessons.rs` fails when the card no longer says the line, and when a form does not load, check and test green, raises a code its section names, or is not laid out as `spec-lang fmt` does. A code that no line of the card answers has no section.

## `E-PARSE`

> Statements end in `;` or a closing `}`.

```slg
fn size(n: Int) -> Int = {
  let doubled = n + n;
  if doubled > 9 { return 9; }
  return doubled;
}

test sizes = {
  assert size(2) == 4;
}
```

## `E-NAME-UNKNOWN`

> Anything not listed comes from a `use`d vocabulary.

```slg
state total: Int = 0;

rule add(n: Int) = {
  total = total + n;
}

test adds = {
  add(2);
  assert total == 2;
}
```

## `E-NAME-AMBIG`

> No overloading, shadowing, wildcard import, user operator, implicit conversion, null, exception, `+=` or `? :`.

```slg
fn area(w: Int, h: Int) -> Int = w * h;
fn square_area(side: Int) -> Int = area(side, h: side);

test areas = {
  assert square_area(3) == area(1, h: 9);
}
```

## `E-NAME-SHADOW`

> No overloading, shadowing, wildcard import, user operator, implicit conversion, null, exception, `+=` or `? :`.

```slg
state count: Int = 0;

rule set(to: Int) = {
  count = to;
}

test sets = {
  set(3);
  assert count == 3;
}
```

## `E-MATCH-DEAD`

> in a pattern, a name already in scope compares, a new one binds (nothing shadows, so never both)

```slg
type Seat = Open | Held(by: Text);

fn holder(s: Seat) -> Text = match s {
  Open => "nobody";
  Held(name) => name;
}

test shows_the_holder = {
  assert holder(Held("ana")) == "ana";
}
```

## `E-KIND-UNKNOWN`

> core kind, or one a `use`d vocabulary defines; never a keyword

```slg
type Note(text: Text);
state notes: Map[Int, Note];

rule write(no: Int, text: Text) = {
  notes[no] = Note(text);
}

test writes = {
  write(1, text: "milk");
  assert notes[1].text == "milk";
}
```

## `E-NOTE-UNKNOWN` `E-NOTE-PLACE` `E-NOTE-DUP`

> closed set; one typed meaning; an unknown, misplaced or contradictory note is an error

```slg
state n: Int = 0;

@why("three seats")
@uses(n.write)
@guard(n < 3 else Full)
pub rule take() = {
  n = n + 1;
}

@cases((2) -> 1, (3) -> 0)
fn left(taken: Int) -> Int = 3 - taken;

test takes = {
  take();
  assert left(n) == 2;
}
```

## `E-NOTE-ARG`

> A note's arguments are checked against its declared types

```slg
use cli;

state n: Int = 0;

@on(cli("up"))
rule up() = {
  n = n + 1;
}

@target(rust)
@bin("counter")
app Counter(rules: [up]);

test counts = {
  up();
  assert n == 1;
}
```

## `E-ACCESS-MISSING` `E-ACCESS-ORPHAN`

> may this caller call at all: a Bool over `by` and the parameters, default `NotFound`

```slg
state owner: Int = 1;
state open: Bool = true;

@access(by == owner)
@guard(open else Closed)
rule close(by: Int) = {
  open = false;
}

@target(rust)
app Shop(rules: [close]);

test only_the_owner_closes = {
  close(2) -> fail NotFound;
  close(1);
  close(1) -> fail Closed;
}
```

## `E-FLOW-EDGE` `E-FLOW-MOVE`

> one legal move of a `flow`; any other fails `IllegalMove`

```slg
type Status = Open | Done;
type Task(owner: Int, status: Status = Open);
state tasks: Map[Int, Task];

fn owns(by: Int, t: Task) -> Bool = t.owner == by;

@edge(Open -> Done, via: close, by: owns)
flow Life(at: Task.status);

@access(true)
rule close(by: Int, id: Int) = {
  tasks[id].status = Done;
}

@given(tasks -> Map(1 -> Task(owner: 7)))
test it_closes_once = {
  close(8, id: 1) -> fail Forbidden;
  close(7, id: 1);
  close(7, id: 1) -> fail IllegalMove;
}
```

## `E-CLAIM`

> a range is also a type

```slg
state stamps: 0..=10 = 9;

// Every write lies within the type, so a full card stays full. Where the caller should hear of it, a guard before the
// body refuses the call: `@guard(stamps < 10 else Full)`.
rule stamp() = {
  stamps = (stamps + 1).min(10);
}

test ten_fill_a_card = {
  stamp();
  stamp();
  assert stamps == 10;
}
```

## `E-GUARD-FORM`

> runtime refusal with a typed error, checked before the body

```slg
type Cents = Int where self >= 0;
state balance: Cents = 5;

@guard(n <= balance else Insufficient)
rule pay(n: Cents) = {
  balance = balance - n;
}

test pays_what_is_there = {
  pay(9) -> fail Insufficient;
  pay(5);
  assert balance == 0;
}
```

## `E-CLAIM-PRE` `E-CLAIM-POST`

> a broken one stops the run, no `else` handles it

```slg
@pre(n > 0)
@post(result * n <= total)
fn share(total: Int, n: Int) -> Int = total.div(n, floor);

test the_caller_asks_for_what_it_may = {
  assert share(7, n: 2) == 3;
}
```

## `E-TYPE-ARITY`

> Name arguments after the first unless the type makes order obvious.

```slg
fn price(each: Int, count: Int = 1) -> Int = each * count;

test prices = {
  assert price(3) == 3 and price(3, count: 2) == 6;
}
```

## `E-TYPE-MISMATCH`

> No overloading, shadowing, wildcard import, user operator, implicit conversion, null, exception, `+=` or `? :`.

```slg
fn label(n: Int) -> Text = "{n} items";

test labels = {
  assert label(2) == "2 items";
}
```

## `E-STATE-FOREIGN`

> A module owns its `state`: only its rules write it, in tests too.

```slg
state count: Int = 0;

@why("the count grows by one at a time")
@uses(count.write)
pub rule up() = {
  count = count + 1;
}

test counts = {
  up();
  assert count == 1;
}
```

## `E-FAIL-UNDECLARED`

> A failing call fails its caller and shows in `@fails`

```slg
state seats: 0..=3 = 3;

@guard(seats > 0 else Full)
rule take() = {
  seats = seats - 1;
}

@why("two sit together or not at all")
@fails(Full)
@uses(seats.write)
pub rule take_two() = {
  take();
  take();
}

test the_last_seat_stays = {
  take_two();
  take_two() -> fail Full;
  assert seats == 1;
}
```

## `E-OPEN`

> on `Int` use `a.div(b, floor)`, because `/` on `Int` is an open choice

```slg
@cases((7) -> 3, (8) -> 4)
fn half(n: Int) -> Int = n.div(2, floor);
```

## `E-OPEN/retry-step` `E-OPEN/retry-step-with-an-id` `E-OPEN/retry-step-with-a-new-id` `E-OPEN/settled-again`

> `@retry` starts a new attempt, which does every step again. What the text shows to be unsafe then is `E-OPEN`: a rule that would add, emit or start once more, and a call to the outside that may go out under another key, or ask for something else under the same one. Whether a key of one's own names the right thing is the author's word

- `@idempotent(order)` on the rule: once for an order, however often the task is tried
- the key names all that makes this run another one. For `take(item, order)` that is the order: under `@idempotent(item)` the second who buys the item gets nothing

```slg
state log: List[Text];
state is_open: Bool = false;

@idempotent(order)
rule note(order: Int) = {
  log.push("order {order} leaves");
}

rule hand_over() = {
  if not is_open { fail Closed; }
}

rule unlock() = {
  is_open = true;
}

@retry(3, backoff: 1min)
task ship(order: Int) = {
  note(order);
  hand_over();
}

test noted_once_however_often_it_is_tried = {
  ship.start(7);
  clock.advance(1min);
  unlock();
  clock.advance(1min);
  assert log == ["order 7 leaves"];
}
```

## `E-OPEN/retry-under-another-key` `E-OPEN/retry-by-the-number-of-the-step` `E-OPEN/retry-too-large-to-tell`

> `@retry` starts a new attempt, which does every step again. What the text shows to be unsafe then is `E-OPEN`: a rule that would add, emit or start once more, and a call to the outside that may go out under another key, or ask for something else under the same one. Whether a key of one's own names the right thing is the author's word

- the key is made of what the task was given, so it is the same in each try, after a crash and after an update of the app
- the test loses up to four answers and asks which keys came: a law cannot, for it does not see what went outside

```slg
use http;

const BANK: Url = url"https://bank.example/charges";

state paid: Set[Int];

rule note(order: Int) = {
  paid.insert(order);
}

@idempotent(order)
@retry(5, backoff: exponential, on: Unreachable)
task charge(order: Int) = {
  let key = "charge-{order}";
  let reply = http.call(BANK, body: "{order}", headers: Map("Idempotency-Key" -> key));
  if not reply.ok() { fail Unreachable; }
  note(order);
}

test one_key_for_an_order(order: 1..=9, lost: 0..=4) = {
  net.drop(lost);
  charge.start(order);
  tasks.drain();
  assert http.calls.size == lost + 1 and paid == Set(order);
  assert http.calls.all(it.headers["Idempotency-Key"] == "charge-{order}");
}
```

## `E-OPEN/retry-refused-though-right`

> `@retry` starts a new attempt, which does every step again. What the text shows to be unsafe then is `E-OPEN`: a rule that would add, emit or start once more, and a call to the outside that may go out under another key, or ask for something else under the same one. Whether a key of one's own names the right thing is the author's word

- what may change is read by a rule with `@idempotent(order)`, the key of the task. Its reply is kept: the same in each try, and also where the task is started again after its last one
- given to the task where it is started, it would be another in a new start, and that is refused with `KeyReused`. So this is the way of a task that has no key
- in a loop a key names each item by its `Id`, for a number of it may be written anew, and the month too where the same one is paid each month. Or a rule starts a task for each item
- `run.key` in the key is wrong where another run may ask for the same: when the answers of all tries are lost, the next round is another run, and would charge the bill again
- a rule with `@idempotent(order)` draws a key and returns it. Out of a state it may be another one

```slg
use http;
use jobs;

const BANK: Url = url"https://bank.example/charges";

type Order(code: Text, is_vip: Bool = false);

type Bill(id: Id[Bill], cents: Int);

state orders: Map[Int, Order];
state bills: List[Bill];

rule put(order: Int, is: Order) = {
  orders[order] = is;
}

rule owe(cents: Int) = {
  bills.push(Bill(Id.fresh(), cents: cents));
}

@idempotent(id)
rule paid(id: Id[Bill]) = {
  bills = bills.filter(it.id != id);
}

@idempotent(order)
rule as_ordered(order: Int) -> Order = orders[order];

@idempotent(order)
rule key_of_the_mail(order: Int) -> Text = "{random.token()}";

@idempotent(order)
@retry(5, backoff: exponential, on: Unreachable)
task charge(order: Int) = {
  let was = as_ordered(order);
  if was.is_vip { http.call(BANK, body: "a present for {order}"); }
  let key = "shop-charge-{was.code}";
  let reply = http.call(BANK, body: "charge {order}", headers: Map("Idempotency-Key" -> key));
  if not reply.ok() { fail Declined; }
  http.call(BANK, body: "mail {order}", headers: Map("Idempotency-Key" -> key_of_the_mail(order)));
}

@retry(5, backoff: exponential, on: Unreachable)
task charge_all() = {
  for bill in bills {
    let key = "shop-bill-{bill.id.text}";
    let reply =
      http.call(BANK, body: "charge {bill.cents}", headers: Map("Idempotency-Key" -> key));
    if reply.ok() { paid(bill.id); }
  }
}

test one_key_in_each_try_and_each_start(lost: 0..=6) = {
  put(7, is: Order("k7", is_vip: true));
  net.drop(lost);
  charge.start(7);
  tasks.drain();
  put(7, is: Order("k8"));
  charge.start(7);
  tasks.drain();
  let keys = http.calls.filter(it.body == "charge 7").map(it.headers["Idempotency-Key"]);
  assert keys.distinct() == ["shop-charge-k7"];
}

test each_bill_once_and_in_the_next_round(lost: 0..=8) = {
  owe(5);
  owe(9);
  net.drop(lost);
  for round in 1..=2 {
    charge_all.start();
    tasks.drain();
  }
  assert bills == [] and http.calls.map(it.headers["Idempotency-Key"]).distinct().size == 2;
}

test nobody_who_was_declined_has_paid = {
  put(7, is: Order("k7"));
  owe(5);
  http.reply(402);
  charge.start(7);
  charge_all.start();
  tasks.drain();
  assert bills.size == 1 and http.calls.all(it.body.starts_with("charge"));
}
```

## `E-OPEN/retry-booked-twice`

> `@retry` starts a new attempt, which does every step again. What the text shows to be unsafe then is `E-OPEN`: a rule that would add, emit or start once more, and a call to the outside that may go out under another key, or ask for something else under the same one. Whether a key of one's own names the right thing is the author's word

- the next try reads what this one has written. So a step that is given `until[member]`, or anything that hangs on it, is given another then: a month is booked that nobody has paid. A key of the call does not help, for the bank does nothing wrong. Nor does a check in the rule: the next try hands it what stands there now
- no call before the step needs it: in the place of the step one rule with the key of the task reads it, writes what follows and returns that. It is done once, its reply is kept, and the task goes on with the reply. A task without a key gives it `run.key`
- the call needs it: before the call a rule with that key reads it alone and returns it, `rule paid_until(order: Int, member: Text) -> Time = until[member];`, and the step stays behind the call. A rule that books before the call books what nobody may ever pay
- the call needs a number that is counted on, `last + 1`: before the call a rule with that key counts it on and returns it. If it only read it, two orders at a time would have the same
- behind the last step nothing fails, so that one may be given it. So may a step whose place was read behind the step that writes it, and a record that is saved with a field that does not hang on it: `save(o.with(status: Paid))`

```slg
use http;

const BANK: Url = url"https://bank.example/charges";

state until: Map[Text, Time];

@idempotent(order)
rule renewed(order: Int, member: Text) -> Time = {
  let to = (until.get(member) else 0ms) + 30d;
  until[member] = to;
  return to;
}

@idempotent(order)
@retry(5, backoff: exponential, on: Unreachable)
task renew(order: Int, member: Text) = {
  let key_of_charge = "shop-renew-{order}";
  let reply =
    http.call(BANK, body: "charge {member}", headers: Map("Idempotency-Key" -> key_of_charge));
  if not reply.ok() { fail Declined; }
  let to = renewed(order, member: member);
  let key = "shop-mail-{order}";
  http.call(BANK, body: "mail {member}: paid until {to}", headers: Map("Idempotency-Key" -> key));
}

test one_month_for_one_payment(lost: 0..=4) = {
  net.drop(lost);
  renew.start(1, member: "ana");
  tasks.drain();
  assert until["ana"] == 30d;
}

test and_two_for_two(lost: 0..=4) = {
  renew.start(1, member: "ana");
  tasks.drain();
  net.drop(lost);
  renew.start(2, member: "ana");
  tasks.drain();
  assert until["ana"] == 60d;
}

test no_month_without_payment = {
  http.reply(402);
  renew.start(1, member: "ana");
  tasks.drain();
  assert until == Map() and http.calls.size == 1;
}
```

## `E-OPEN/retry-goes-another-way` `E-OPEN/retry-set-back`

> `@retry` starts a new attempt, which does every step again. What the text shows to be unsafe then is `E-OPEN`: a rule that would add, emit or start once more, and a call to the outside that may go out under another key, or ask for something else under the same one. Whether a key of one's own names the right thing is the author's word

- `if not (order in paid) { note(order); http.call(..); }` marks first: when the call fails, the next try finds the mark, goes home, and nobody is ever charged. What may fail comes first, then the mark
- where the mark has to come first, or both ways do something, a rule with the key of the task reads what decides and returns it: each try goes the same way. When all tries fail, the mark stays until somebody starts the task again
- a rule with a key is not done again, and one without is: `goes(order, to: Charged)` before `sent(order)` sets it back. Either none has a key or both
- a rule that is called for two things in one run has a key of both, `@idempotent((order, to))`. Under `@idempotent(order)` the second call is refused with `KeyReused`

```slg
use http;

const BANK: Url = url"https://bank.example/charges";

type Stage = Charged | Sent;

state stages: Map[Int, Stage];

@idempotent((order, to))
rule goes(order: Int, to: Stage) = {
  stages[order] = to;
}

@idempotent(order)
@retry(5, backoff: exponential, on: Unreachable)
task ship(order: Int) = {
  if stages.get(order) == none {
    let key = "shop-{order}";
    let reply = http.call(BANK, body: "charge {order}", headers: Map("Idempotency-Key" -> key));
    if not reply.ok() { fail Declined; }
    goes(order, to: Charged);
  }
  let mail =
    http.call(BANK, body: "mail {order}", headers: Map("Idempotency-Key" -> "shop-mail-{order}"));
  if not mail.ok() { fail Declined; }
  goes(order, to: Sent);
}

test charged_and_sent_in_the_end(lost: 0..=9) = {
  net.drop(lost);
  for start in 1..=3 {
    ship.start(7);
    tasks.drain();
  }
  assert stages[7] == Sent;
  assert http.calls.map(it.body).distinct() == ["charge 7", "mail 7"];
}

test nothing_is_sent_without_payment = {
  http.reply(402);
  ship.start(7);
  tasks.drain();
  assert stages == Map() and http.calls.map(it.body) == ["charge 7"];
}

@given(stages -> Map(7 -> Charged), http.reply(402))
test nothing_is_sent_that_the_bank_refuses_to_mail = {
  ship.start(7);
  tasks.drain();
  assert stages[7] == Charged;
}
```

## `E-PLACE-ASSIGN`

> the default; `var` a local, `state` a place; `mut` marks a parameter a rule may change, and is a borrow in `machine`

```slg
fn total(xs: List[Int]) -> Int = {
  var sum = 0;
  for x in xs { sum = sum + x; }
  return sum;
}

test totals = {
  assert total([1, 2]) == 3;
}
```

## `E-EFFECT-UNDECLARED` `W-LINT-EFFECT-UNUSED`

> effects; inferred when private, written when `pub`

```slg
state n: Int = 0;
state last: Int = 0;

@why("the last value stays known")
@uses(n.write, last.write)
pub rule put(x: Int) = {
  last = n;
  n = x;
}

test keeps_the_last = {
  put(4);
  put(5);
  assert last == 4;
}
```

## `E-LABEL-FLOW`

> labels on a type, state, field or parameter: a value keeps them, and goes only where they are written

- a row is private, and one fact of it is for all, as that a door is in use: a `state` of its own holds that fact (`spec-lang explain @tenant`)

```slg
type User(@pii email: Text, plan: Text);
state users: Map[Int, User];
state log: List[Text] = [];

rule greet(id: Int) = {
  log = log + ["greeted {id}, who has {users[id].plan}"];
}

@given(users -> Map(7 -> User("ana@example.org", plan: "free")))
test greets = {
  greet(7);
  assert log == ["greeted 7, who has free"];
}
```

## `E-EFFECT-KIND`

> writes nothing; may read state. Pure, for `@memo` and the build, means it reads none

```slg
use cli;

rule greet(name: Text) = {
  out.line("hello {name}");
}

test greets = {
  greet("Ana");
  assert out.text == "hello Ana\n";
}
```

## `E-GEN`

> parameters: values are generated from their types and shrunk

```slg
type Seat = 1..=200;
fn row(s: Seat) -> Int = (s - 1) mod 20;

test every_seat_has_a_row(s: Seat) = {
  assert row(s) in 0..=19;
}
```

## `F-CASE`

> `@cases(...)`; on a `test` a row's value is what the body returns

```slg
@cases(9 -> 0, 10 -> 5, 11 -> 5)
fn discount(cups: Int) -> Int = if cups >= 10 then 5 else 0;

test a_big_order_is_cheaper = {
  assert discount(20) == 5;
}
```

## `F-TEST` `W-LINT-NO-EXPECT` `W-LINT-NO-CHECK`

> `@given(world)` then steps: `call;` is *when*; `call -> value;` is *when + then*; `call -> fail Err;` is a refusal

```slg
state left: Int = 2;

@guard(left > 0 else Empty)
rule take() -> Int = {
  left = left - 1;
  return left;
}

@given(left -> 2)
test takes_until_empty = {
  take();
  take() -> 0;
  take() -> fail Empty;
}
```

## `F-BLOCKED`

> starting world of a test or a law; a test name starts where that test ended.

```slg
state n: Int = 0;

rule up() = {
  n = n + 1;
}

test one = {
  up();
  assert n == 1;
}

@given(one)
test two = {
  up();
  assert n == 2;
}
```

## `F-LAW`

> A trace starts from `@given`, or from any world its types, flows and laws allow; a counterexample that starts where no rule can reach says so and offers the missing law.

```slg
state held: Int = 0;
state sold: Int = 0;

@guard(held + sold < 3 else Full)
rule hold() = {
  held = held + 1;
}

@guard(held > 0 else NotHeld)
rule buy() = {
  held = held - 1;
  sold = sold + 1;
}

law fits(t: Trace[hold | buy]) =
  t.states.all(s => s.held >= 0 and s.held + s.sold <= 3);

law never_oversold(t: Trace[hold | buy]) =
  t.steps.all(s => s.after.sold <= 3);
```

## `W-LINT-LAW-INERT`

> A rule's name is also its event type

```slg
state n: Int = 0;

rule up() = {
  n = n + 1;
}

rule reset() = {
  n = 0;
}

law only_reset_lowers(t: Trace[up | reset]) =
  t.steps.all(s => s.after.n >= s.before.n or s.event.is(reset()));
```

## `W-LINT-EVERY-ROW`

> one they may not read is in no answer of a `fn` with `@access`; a `rule` reads every row

```slg
use cli;

type Customer(name: Text, staff: Bool = false);
type Order(owner: Id[Customer], what: Text);

state customers: Map[Id[Customer], Customer];

@access(owner -> all, staff -> read)
state orders: Map[Int, Order];

fn staff(by: Id[Customer]) -> Bool = by in customers and customers[by].staff;

@access(by in customers)
rule order(by: Id[Customer], no: Int, what: Text) = {
  orders[no] = Order(by, what: what);
}

@on(cli("orders"))
@access(by in customers)
rule list(by: Id[Customer]) = {
  for o in orders.values.filter(it.owner == by or staff(by)) { out.line(o.what); }
}

@given(customers -> Map(Id(1) -> Customer("Ana")))
test an_order_is_listed = {
  order(Id(1), no: 1, what: "tea");
  list(Id(1));
  assert out.text == "tea\n";
}
```

## `W-LINT-UNNAMED-ARG`

> Name arguments after the first unless the type makes order obvious.

```slg
type User(id: Int, name: Text);

fn acts_for(by: User, owner: User) -> Bool = by == owner or by.id == 1;

test asks = {
  let ana = User(1, name: "ana");
  let bob = User(2, name: "bob");
  assert acts_for(ana, owner: bob);
}
```

## `W-LINT-WHY`

> the reason; tracked to laws and tests, never itself "proven"

```slg
state n: Int = 0;

@why("a visit is counted once")
@uses(n.write)
pub rule visit() = {
  n = n + 1;
}

test counts = {
  visit();
  assert n == 1;
}
```
