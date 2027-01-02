# 023 A call is known by its number, and the check refuses what it cannot tell

**Status:** accepted, 2026-12-26. The check does it for each task with `@retry` or `@idempotent`; the played bank of [`src/bin/strangers`](../../scripts/strangers/README.md) asks it of the printed app in all four languages.

**Decision.** A call to the outside without a key of its own is asked under `<task>/<the run's key>/<number>`, the number of the step among those of the try, as before. That number is steady because the check refuses every program in which it cannot tell that it is: without a key of its own a call is let through only where all that decides how many steps come before it, and which pass of a loop it is in, is known to be the same in each try, and where what it is asked with was not chosen out of something that may change. A key of the program's own is held to the same measure.

```slg
use http;

const BANK: Url = url"https://bank.example/charges";

state open: Set[Int];

rule close(order: Int) = {
  open.remove(order);
}

@retry(5, on: Unreachable)
task charge_all() = {
  for order in open {
    let key = "charge-{order}";
    let reply = http.call(BANK, body: "{order}", headers: Map("Idempotency-Key" -> key));
    if reply.ok() { close(order); }
  }
}
```

Without its header the call here is refused: when the first order is paid and the second one fails, the next try begins with the second one, as its first step, under the key that the first order had. A bank that keeps its word answers as it did then, and the program books an order as paid for which nobody has paid.

| What it hangs on | The check |
|---|---|
| the arguments, constants, a state that no rule writes, `run.key`, what a rule with `@idempotent` gave for a key that is steady; `run.due` in a task without `@idempotent` | lets it through |
| in a key, an item of a list that stands in a state, by what it is: a number, a text, an id, a field of type `Id`; of what a map holds only an id; and the call is about that item | lets it through |
| a guard, an `if` or a `match` whose arm ends the try and asks nobody | lets it through |
| an `if` whose arms take equally many steps, and of which one asks at most | lets it through |
| a state that any rule writes, the clock, chance, `run.attempt`, an answer from outside, `run.due` where a second start is the same run at another time, how many steps a `try_call` or a `value else ..` did before it failed | `E-OPEN` |
| what the text does not show: a function that is kept in a value and called, a task of more than 20,000 expressions with all that it calls | `E-OPEN`, "it cannot be told" |

**What it is asked with**, where the number is its key: address, body, arguments and headers may be made of arguments, constants, `now()`, `run.key`, `run.attempt`, and of what something steady looks up: `orders[n].total`, a rate that is a state, the reply to a `Get`, a sum over rows. What is chosen may be another in the next try, under the same number, and then the bank answers for order 1 and the app books order 2: `due.first`, `.last`, `.min`, `.find` but by a field that names it, a place, how many a state holds, an item, a draw, a state of type `Id`. So is what a step of the same task has moved on, `parts[order] + 1`: a number without a unit, a text or an id at a place that such a step writes, or the sum of rows that it writes, while `orders[n].total` stays where the step writes `orders[n].status`. That is `E-OPEN`.

**What a step is given** can be wrong while the call is right: `renewed(member, to: until[member] + 30d)`, and then a mail whose answer is lost. The next try asks under the same key, the bank answers for the month that is paid, and the step books a second one. So a step is `E-OPEN` that is given what hangs on a place that it writes, or that a step writes which is done after the reading: as it was read, reckoned with, chosen by a condition on it, through a `let`, a function or a called task. That the rule asks whether it still is so does not help: the next try reads it anew, and it is so again. What is let through is what the next try finds as this one did:

- what is read behind the step that writes it, where that step is done once
- an item by itself, `due.first`, or one of a loop: that others go does not make another of it
- a record that is saved with some of its fields changed, `save(o.with(status: Paid))`, where it goes back to the entry that it was read from, what they are given does not hang on such a place, and no other step has written another field of it since it was read; `o.with(until: o.until + 30d)` is refused
- the last step of the task, behind which nothing fails

**The way that a step was come to by** is asked the same. `if not (order in paid) { note(order); http.call(..); }` marks first: when the call fails, the next try finds the mark, goes home, and nobody is ever charged. So a step is `E-OPEN` that changes what an `if`, a `match` or a loop before it hangs on, where something that may fail is left to do behind it on that way, or where the other way does something too. It makes no difference how that is written: an `if` with the step in either arm and the way home in the other, a `match`, an `else fail`, a `let` or a function that says whether one is there. A test asks one program in each spelling, and all get one answer (`src/crates/check/tests/one_answer.rs`). What was found is there in the next try too when a step puts another in its place, `orders[n] = order` behind `if n in orders`, so that is let through. A step between the reading and the choice is `E-OPEN` too, `let n = waiting[order]; clear(order); if n > 0 { http.call(..); }`. `if not (order in paid) { http.call(..); note(order); }` is let through, for that way is done when the next try takes the other one; and so is a step under a key with `run.attempt` in it, which says itself that each try is another, as one that gives up after so many failures.

**A step that is done again may undo one that is not.** `stage_is(order, to: Paying)`, the charge, `paid_once(order)` and a mail that fails: where `paid_once` alone has a key, the next try sets `Paying` again, and `paid_once` answers what it did before and writes nothing. So a step with a key is `E-OPEN` behind one without that writes at the same place, but where both put one more into a set. One with `run.attempt` in its key is done in each try, so it counts as one without. The first gets a key too, of the run and of all else that it is given, or neither has one and each try writes both.

**The ways out** are two. In the place of the step one rule with the key of the task, or with `run.key`, reads the place, writes what follows from it and returns that: it is done once, its reply is kept, the same in each try and in each start, and the task goes on with the reply. Where a call or a choice needs what stood there before, such a rule only reads it and returns it, and the step stays behind the call: a rule that books before it books what nobody may ever pay. A number that is counted on, `last + 1`, it counts on and returns before the call, for two orders at a time would read the same. Or, where the task has no key, whoever starts it reads it and gives it to it. In a task with a key that would be another in a new start, and `KeyReused` for ever after the money is gone.

Four more things follow from the same measure:

- **How a try ended does not count.** A task with a key can be started again after any failure, also one that `on:` does not name or that `@within` made of it.
- **Two calls in one try have two numbers.** Where the second is there because the first had no answer, `call else call`, or asks for the same once more under a condition, each needs a key of its own, and the same one. Two keys that are written otherwise, `"first-{order}"` and then `"second-{order}"`, are `E-OPEN` where the first had no answer: it may have been done, and then so is the second. After an answer that was no they are let through, for under the first key it would be no again. That is asked of every task, also of one that is never tried again.
- **One key is for one thing.** The same `let` or the same text, `"{run.key}"` twice, as the key of two calls that ask for something else at one address, and a key without the item in a loop whose calls name it, are `E-OPEN` too.
- **Only the header that the app would send itself is the key**, `Idempotency-Key` in any letters. Beside `X-Idempotency-Key` or `PayPal-Request-Id` the app sends its own; whoever knows its calls by another one is answered for with `@assume`.

**Why.** `@retry` promises the same key in each try, and every report of a program with one leans on that. The mistake costs money and no test sees it: the bank of a test does not keep keys, and the program looks right. The first form of this check let through what it could not tell. A review then wrote programs that were charged twice or not at all with every check green, 21 at first and more after each mend; each is a case of `src/golden/E-OPEN/retry-paid-twice-in-each-way` now, beside those that are right and stay quiet.

**No edit writes a key.** The message offered one, `"charge-{order}"`, and it was wrong in six more programs: two modules with a task of one name, two orders of one amount, the second month of a member. A key has to name the app, the call, the run and the item, and two apps or two stores that ask at one bank cannot be told apart by anything that a program can say. So the message says what a key has to name, and the author writes it. It is the same for the key of a step: `@idempotent(item)` was offered for `take(item, order)`, and the second who bought that item paid and got nothing. Each other way out that a message offers is applied to its program by a test, `src/crates/verbs/tests/ways_out.rs`, which checks what comes out, makes an app of it, and drives those that book something over lost answers and a second start. So no message says any more that a task with `@idempotent` may ask for an answer and return it: an app cannot wait for the run of another.

**How it was asked.** A run that lost answers and ended well has to leave the states, and to have made the calls, of the run that lost none: that is all that `@retry` promises, and it needs no list of mistakes. `src/bin/hunt-tries` asks it of shops that it draws from a seed and runs in the engine. On 2026-12-26 `--seed 16 --programs 20000` had 632 that were no programs and 15,804 that the check refused. Of the 3,564 that it let through 241 had no run to compare, 37 said something else in a body alone, and 9 left another world or failed for another reason, all in a way that is named below as not claimed. Some of these ways were named because such shops had shown them, one of them by this seed, so another may show one more: every Sunday the hunt asks another 20,000. A rule of the check that no shop comes to is asked by nobody here, and two holes were found by reading that the shops had not shown, for none of them had such a form: [`scripts/hunt`](../../scripts/hunt/README.md#limits) names those that are missing still. Of 1,000 shops the check refused 811, and 404 of these did leave another world when they were run all the same (`--refused`). These are drawn programs, so the numbers do not say what people write, nor how often they are refused. Lost are each of the first seven answers alone, each two of these, and as many in a row as there are tries, from each of the first four on. What it does not see: an eighth answer that is lost alone, one thing that is asked twice under two keys in every run, answers that come late, a kill in the middle, a rule of somebody else in between, and a program that catches a failure and does something else.

**Rejected.** *A key made of the place of the call in the text and how often it was reached*: it would leave the loop above wrong, which reaches its call for the first time with another order. *A key made of what is asked*: a body with the time in it would ask anew in each try. *A warning*: it would be read when the money is gone. *Quiet where nobody can tell*: see the review.

**This is a one-way door.** A key that is made otherwise in a later version doubles each call that is out when an app is updated, for whoever is asked does not know the new one.

**A second line, not built.** The app could keep with each number what was asked under it, and stop where a later try asks something else. It adds to the store and changes no key, so it can come later. It would also see the first two things below, which no text shows.

**Cost accepted.** "Look for the customer, make them if they are not there, then charge" needs a key of its own at the charge. So does a loop over a state and a poll before a charge. Four kinds of programs are refused though they may be right, and `spec-lang explain E-OPEN/retry-refused-though-right` shows the way out of each: a key read out of a record, `orders[n].code`, where any rule writes `orders`; a loop over records whose key is a number of theirs and no `Id`; a key that is drawn once and kept in a state by hand; a condition on a state that in truth nobody changes meanwhile. So is, behind a detour, a step that puts another entry in the place of the one that was found: where a `var` or `orders.keys.any(..)` says that it is there, and not `n in orders`. So is a record that goes back by a field of its own, `put(o.id, to: o.with(status: Paid))`, where the text does not show that each one stands by that field: stored anywhere else it is another record with all its fields. In a task with `@retry` a rule that adds is refused as the last step too, where nobody would do it twice, as it was before; a key for it, `@idempotent(order)`, costs little and holds when a step is put behind it. So is a step that is given what a later one changes, though it only writes it down, `log(order, was: o.status)`, and one that is given a sum with what it writes, though the next try asks first whether it is due. A task that is right for a reason the text does not show says so with `@assume`, which answers for all of its steps.

**Revisit when** programs that are right are refused in number: none of this repository was, but few of them ask somebody in such a task.

**Not claimed.**

- That an update of the app keeps the numbers. A run that still has a try to come is safe: the new version does not take the store of a run that another text began ([`cli`](../../libs/cli/real/README.md#what-waits)). But where all tries have failed and somebody starts the task again under the new text, with one more step before the call, it asks under another number, and whoever had booked the first is asked anew. No check of one text sees that. Where money moves, give the call a key of its own.
- That the next try does not take a way that this one did not, nor a pass of a loop: `if order in customers { present(order); }`, and then the step that makes them a customer. `if not (order in seen) { .. }` and then the step that marks it has the same shape and is right.
- That the next try finds what a step took away. `let was = orders[order] else fail Gone; clear(order); http.call(..);` is `E-OPEN`, as it is with an `if`, a `@guard` or an `@access` of the task; but where what the task calls fails so, a function or another task, by its guard too, or a step that sets a field of the entry, `orders[order].got = to`, the next try ends with that failure, the call is never answered, and `tasks.dead` has the run.
- That a record which is saved back with a field reckoned from the whole state is the same in the next try: `save(o.with(number: orders.values.sum(it.number) + 1))`, where `o` was read out of `orders`. The next try counts what this one saved. Reckoned from the entry itself, `o.number + 1`, it is refused, and so is a record that was not read there. Let a rule with `@idempotent` give the number.
- That a run which this task has started, or a listener, is done before it or behind it: it writes and reads beside this one, and in the next try it may be further.
- That a task with neither `@retry` nor `@idempotent` can be started again after a failure: nobody asks it. Nor one with `@idempotent` alone that asks outside for nothing but a `Get`: a step before that which adds one adds it again when somebody starts the task anew. With `@retry` it is `E-OPEN`.
- That whoever starts a task with a key again gives it the same. Another argument is refused with `KeyReused`, also after a failure.
- That two runs at a time do not read the same place: two starts of `renew` for one member, by a double click, each read the same day, and one month is booked for two payments. No try is repeated there. A key of the task that both have makes them one run, and a rule that reads and writes in one books both.
- That what is asked under a steady number is the same in each try: an amount, a rate or a time in it may have changed, whoever is asked answers as it did to the first, and what the app books then is of the second. Nor that a plain number of a state names nothing: `state current: Int` in a body is let through where no step of the task writes it, and so is an item that a `fold` picks.
- That a key of the program's own names the right thing: `"charge-{order}"` for a call that charges `due.first` is its author's word.
- That one key is for one thing where another task asks, or a function that is kept in a value: `ask(key, "price {order}"); ask(key, "fee {fee}");`, with the call in the task `ask`. Written in one body it is `E-OPEN`; here each call of `ask` is read by itself. Whoever is asked takes the second for the first and answers as it did, so the fee is never charged and the task ends well. Give each its key.
- That two calls that are written otherwise are not for one thing: a second bank that is asked because the first said no, or in the second try, `if run.attempt > 1 then SECOND else FIRST`. One key keeps nothing apart there, for the two do not know of each other.
- That two keys that are written otherwise are two: `"pay-{order}"` in one task and `"pay-{id}"` in another may come to one text.
- That whoever is asked keeps keys at all, or that an operation of a handler that names no key, by `@known_by` of [`vocab`](../../libs/vocab/README.md), is asked once.
