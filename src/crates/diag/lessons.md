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

## `E-NAME-SHADOW` `E-MATCH-DEAD`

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

## `E-GUARD-FORM` `E-CLAIM`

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

```slg
type Door(@secret code: Text, open: Bool = false);
state doors: Map[Int, Door];

@why("whoever is refused learns that this was not the code, and no more")
@uses(doors.write)
@guard(id in doors and doors[id].code == code else NotFound)
pub rule enter(id: Int, @secret code: Text) = {
  doors[id].open = true;
}

@given(doors -> Map(1 -> Door("1234")))
test opens = {
  enter(1, code: "0000") -> fail NotFound;
  enter(1, code: "1234");
  assert doors[1].open;
}
```

## `E-EFFECT-KIND`

> writes nothing; may read state. Pure, for `@memo` and the build, means it reads none

```slg
state n: Int = 0;
fn next() -> Int = n + 1;

rule up() = {
  n = next();
}

test counts = {
  up();
  assert next() == 2;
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
@cases((1) -> 1, (0) -> fail Zero)
fn positive(n: Int) -> Int = {
  if n == 0 { fail Zero; }
  return n;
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

> starting world of a test or a law; a test name starts from its end state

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
