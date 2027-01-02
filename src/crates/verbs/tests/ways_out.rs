//! What `E-OPEN` offers for a retry that is not safe is applied to the program that it is offered for. The check lets
//! that through, and an app can be made of it. Where it has a test it is driven to its end too, over tries that all failed
//! and a start behind them. Nothing that the cases of `src/golden` are offered is left out here.

#![allow(clippy::panic, clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::path::Path;

use spec_lang_check::check;
use spec_lang_diag::{Alternative, Diag};
use spec_lang_emit::model::AppModel;
use spec_lang_ir::load_sources;
use spec_lang_lir::facts::Facts;
use spec_lang_lir::lower;
use spec_lang_testing::{Config, run_all};

/// What each program begins with.
const WORLD: &str = r#"
use http;
use jobs;

const BANK: Url = url"https://bank.example/charges";

type Order(code: Text, is_vip: Bool = false);

type Bill(nr: Int, cents: Int);

state orders: Map[Int, Order];
state bills: Map[Int, Bill];
state due: List[Int];
state keys: Map[Int, Text];
state seen: Set[Int];
state parts: Map[Int, Int];

rule close(n: Int) = {
  orders[n].code = "";
}

@idempotent(n)
rule mark(n: Int) = {
  seen.insert(n);
}

@idempotent(nr)
rule paid(nr: Int) = {
  bills.remove(nr);
  due = due.filter(it != nr);
}

fn keyed(key: Text) -> Map[Text, Text] = Map("Idempotency-Key" -> key);

"#;

/// A program, and in its order each option that is offered for it with the programs that this makes.
struct Case(&'static str, &'static [(&'static str, &'static [&'static str])]);

const CASES: &[Case] = &[
    // A key out of a record.
    Case(
        r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = { http.call(BANK, body: "charge {n}", headers: keyed("shop-{orders[n].code}")); }
"#,
        &[
            (
                "a rule with `@idempotent(n)` reads `orders` and returns it: that reply is kept, the same in each try and each start",
                &[r#"
@idempotent(n)
rule code_of(n: Int) -> Text = orders[n].code;

@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = { http.call(BANK, body: "charge {n}", headers: keyed("shop-{code_of(n)}")); }
"#],
            ),
            (
                "a key of the arguments, the same in each try",
                &[r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = { http.call(BANK, body: "charge {n}", headers: keyed("shop-charge-{n}")); }
"#],
            ),
        ],
    ),
    // The same in a task that has no key.
    Case(
        r#"
@retry(5, on: Unreachable)
task pay(n: Int) = { http.call(BANK, body: "charge {n}", headers: keyed("shop-{orders[n].code}")); }
"#,
        &[
            (
                "a key of the arguments, the same in each try",
                &[r#"
@retry(5, on: Unreachable)
task pay(n: Int) = { http.call(BANK, body: "charge {n}", headers: keyed("shop-charge-{n}-{run.key}")); }
"#],
            ),
            (
                "`orders` is read before `pay` is started, and what it says given to it",
                &[r#"
@retry(5, on: Unreachable)
task pay(n: Int, code: Text) = { http.call(BANK, body: "charge {n}", headers: keyed("shop-{code}")); }

rule asks(n: Int) = { pay.start(n, code: orders[n].code); }
"#],
            ),
        ],
    ),
    // A number of a record in a loop.
    Case(
        r#"
@retry(5, on: Unreachable)
task pay() = {
  for bill in bills.values {
    http.call(BANK, body: "charge {bill.cents}", headers: keyed("shop-{bill.nr}"));
    paid(bill.nr);
  }
}
"#,
        &[
            (
                "a loop over the ids, and a key that names each by its id, and the month too where the same one comes again each month",
                &[r#"
@retry(5, on: Unreachable)
task pay() = {
  for nr in bills.keys {
    http.call(BANK, body: "charge {bills[nr].cents}", headers: keyed("shop-{nr}"));
    paid(nr);
  }
}
"#],
            ),
            (
                "a task for each item in place of `pay`: a rule starts it, and gives it what names the item",
                &[r#"
@retry(5, on: Unreachable)
@idempotent(nr)
task pay_one(nr: Int) = {
  http.call(BANK, body: "charge {bills[nr].cents}", headers: keyed("shop-{nr}"));
  paid(nr);
}

rule pay() = {
  for nr in bills.keys { pay_one.start(nr); }
}
"#],
            ),
        ],
    ),
    // The same in a round with a key.
    Case(
        r#"
@retry(5, on: Unreachable)
@idempotent(month)
task pay(month: Int) = {
  for bill in bills.values {
    http.call(BANK, body: "charge {bill.cents}", headers: keyed("shop-{month}-{bill.nr}"));
    paid(bill.nr);
  }
}
"#,
        &[
            (
                "a rule with `@idempotent(..)` of all that names it reads `bills` and returns it: that reply is kept, the same in each try and each start",
                &[r#"
@idempotent(month)
rule open_in(month: Int) -> List[Bill] = bills.values;

@retry(5, on: Unreachable)
@idempotent(month)
task pay(month: Int) = {
  for bill in open_in(month) {
    http.call(BANK, body: "charge {bill.cents}", headers: keyed("shop-{month}-{bill.nr}"));
    paid(bill.nr);
  }
}
"#],
            ),
            (
                "a loop over the ids, and a key that names each by its id, and the month too where the same one comes again each month",
                &[r#"
@retry(5, on: Unreachable)
@idempotent(month)
task pay(month: Int) = {
  for nr in bills.keys {
    http.call(BANK, body: "charge {bills[nr].cents}", headers: keyed("shop-{month}-{nr}"));
    paid(nr);
  }
}
"#],
            ),
            (
                "a task for each item in place of `pay`: a rule starts it, and gives it what names the item",
                &[r#"
@retry(5, on: Unreachable)
@idempotent((nr, month))
task pay_one(nr: Int, month: Int) = {
  http.call(BANK, body: "charge {bills[nr].cents}", headers: keyed("shop-{month}-{nr}"));
  paid(nr);
}

rule pay(month: Int) = {
  for nr in bills.keys { pay_one.start(nr, month: month); }
}
"#],
            ),
        ],
    ),
    // A key that is drawn, and kept by hand.
    Case(
        r#"
rule keep(n: Int, key: Text) = { keys[n] = key; }

@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  let key = keys.get(n) else "{random.token()}";
  keep(n, key: key);
  http.call(BANK, body: "charge {n}", headers: keyed(key));
}
"#,
        &[
            (
                "a rule for this alone with `@idempotent(n)` draws it and returns it: that reply is kept, the same in each try and each start",
                &[r#"
@idempotent(n)
rule key_of(n: Int) -> Text = "{random.token()}";

@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = { http.call(BANK, body: "charge {n}", headers: keyed(key_of(n))); }
"#],
            ),
            (
                "a key of the arguments, the same in each try",
                &[r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = { http.call(BANK, body: "charge {n}", headers: keyed("shop-charge-{n}")); }
"#],
            ),
        ],
    ),
    // One that is drawn for each item.
    Case(
        r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  for part in 1..=3 { http.call(BANK, body: "{part} of {n}", headers: Map("Idempotency-Key" -> "{random.token()}")); }
}
"#,
        &[
            (
                "a rule for this alone with `@idempotent(..)` of all that names it draws it and returns it: that reply is kept, the same in each try and each start",
                &[r#"
@idempotent((n, part))
rule key_of(n: Int, part: Int) -> Text = "{random.token()}";

@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  for part in 1..=3 { http.call(BANK, body: "{part} of {n}", headers: keyed(key_of(n, part: part))); }
}
"#],
            ),
            (
                "a key of the arguments, the same in each try",
                &[r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  for part in 1..=3 { http.call(BANK, body: "{part} of {n}", headers: keyed("shop-{n}-{part}")); }
}
"#],
            ),
            (
                "no key: the app gives the call one that is the same in each try",
                &[r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  for part in 1..=3 { http.call(BANK, body: "{part} of {n}"); }
}
"#],
            ),
        ],
    ),
    // One that is drawn in a task that has no key.
    Case(
        r#"
@retry(5, on: Unreachable)
task pay(n: Int) = {
  http.call(BANK, body: "charge {n}", headers: Map("Idempotency-Key" -> "{random.token()}"));
}
"#,
        &[
            (
                "a key of the arguments, the same in each try",
                &[r#"
@retry(5, on: Unreachable)
task pay(n: Int) = {
  http.call(BANK, body: "charge {n}", headers: Map("Idempotency-Key" -> "shop-charge-{n}-{run.key}"));
}
"#],
            ),
            (
                "a rule for this alone, with `@idempotent(..)` of all that names it, draws it and returns it",
                &[r#"
@idempotent(run)
rule key_of(run: Text) -> Text = "{random.token()}";

@retry(5, on: Unreachable)
task pay(n: Int) = {
  http.call(BANK, body: "charge {n}", headers: Map("Idempotency-Key" -> key_of(run.key)));
}
"#],
            ),
            (
                "no key: the app gives the call one that is the same in each try",
                &[r#"
@retry(5, on: Unreachable)
task pay(n: Int) = {
  http.call(BANK, body: "charge {n}");
}
"#],
            ),
        ],
    ),
    // A step that is given an id which each try draws.
    Case(
        r#"
state made: Map[Id[Bill], Int];

rule makes(id: Id[Bill], n: Int) = { made[id] = n; }

@retry(5, on: Unreachable)
task pay(n: Int) = {
  makes(Id.fresh(), n: n);
  http.call(BANK, body: "charge {n}");
}
"#,
        &[
            (
                "once for all tries: a rule for this alone, with `@idempotent(..)` of all that names it, draws it and returns it",
                &[r#"
state made: Map[Id[Bill], Int];

rule makes(id: Id[Bill], n: Int) = { made[id] = n; }

@idempotent(run)
rule new_id(run: Text) -> Id[Bill] = Id.fresh();

@retry(5, on: Unreachable)
task pay(n: Int) = {
  makes(new_id(run.key), n: n);
  http.call(BANK, body: "charge {n}");
}
"#],
            ),
            (
                "once for each try",
                &[r#"
state made: Map[Id[Bill], Int];

rule makes(id: Id[Bill], n: Int) = { made[id] = n; }

@assume("each try is a line")
@retry(5, on: Unreachable)
task pay(n: Int) = {
  makes(Id.fresh(), n: n);
  http.call(BANK, body: "charge {n}");
}
"#],
            ),
        ],
    ),
    // One that is given the time.
    Case(
        r#"
state log: Map[Time, Int];

rule notes(at: Time, n: Int) = { log[at] = n; }

@retry(5, on: Unreachable)
task pay(n: Int) = {
  notes(now(), n: n);
  http.call(BANK, body: "charge {n}");
}
"#,
        &[
            (
                "once for all tries: it is asked before `pay` is started, and given to it",
                &[r#"
state log: Map[Time, Int];

rule notes(at: Time, n: Int) = { log[at] = n; }

@retry(5, on: Unreachable)
task pay(n: Int, at: Time) = {
  notes(at, n: n);
  http.call(BANK, body: "charge {n}");
}

rule asks(n: Int) = { pay.start(n, at: now()); }
"#],
            ),
            (
                "once for each try",
                &[r#"
state log: Map[Time, Int];

rule notes(at: Time, n: Int) = { log[at] = n; }

@assume("each try is a line")
@retry(5, on: Unreachable)
task pay(n: Int) = {
  notes(now(), n: n);
  http.call(BANK, body: "charge {n}");
}
"#],
            ),
        ],
    ),
    // The place of an item.
    Case(
        r#"
@retry(5, on: Unreachable)
task pay() = {
  for i in 0..<due.size { http.call(BANK, body: "{due[i]}", headers: keyed("shop-{i}")); }
}
"#,
        &[(
            "a loop over the items, and a key that names each by what it is",
            &[r#"
@retry(5, on: Unreachable)
task pay() = {
  for n in due { http.call(BANK, body: "{n}", headers: keyed("shop-{n}")); }
}
"#],
        )],
    ),
    // The time.
    Case(
        r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = { http.call(BANK, body: "charge {n}", headers: keyed("shop-{n}-{run.due}")); }
"#,
        &[
            (
                "a rule with `@idempotent(n)` asks for the time and returns it: that reply is kept, the same in each try and each start",
                &[r#"
@idempotent(n)
rule begun(n: Int) -> Time = now();

@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = { http.call(BANK, body: "charge {n}", headers: keyed("shop-{n}-{begun(n)}")); }
"#],
            ),
            (
                "a key of the arguments, the same in each try",
                &[r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = { http.call(BANK, body: "charge {n}", headers: keyed("shop-charge-{n}")); }
"#],
            ),
        ],
    ),
    // The time, in a task that has no key.
    Case(
        r#"
@retry(5, on: Unreachable)
task pay(n: Int) = { http.call(BANK, body: "charge {n}", headers: keyed("shop-{n}-{now()}")); }
"#,
        &[
            (
                "a key of the arguments, the same in each try",
                &[r#"
@retry(5, on: Unreachable)
task pay(n: Int) = { http.call(BANK, body: "charge {n}", headers: keyed("shop-{n}-{run.key}")); }
"#],
            ),
            (
                "it is asked before `pay` is started, and given to it",
                &[r#"
@retry(5, on: Unreachable)
task pay(n: Int, at: Time) = { http.call(BANK, body: "charge {n}", headers: keyed("shop-{n}-{at}")); }

rule asks(n: Int) = { pay.start(n, at: now()); }
"#],
            ),
        ],
    ),
    // An answer.
    Case(
        r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  let nr = http.call(BANK, method: http.Get, body: "").body;
  http.call(BANK, body: "charge {n}", headers: keyed("shop-{nr}"));
}
"#,
        &[(
            "a key of the arguments, the same in each try",
            &[r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = { http.call(BANK, body: "charge {n}", headers: keyed("shop-charge-{n}")); }
"#],
        )],
    ),
    // A key of a run that is another each time.
    Case(
        r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = { http.call(BANK, body: "charge {n}", headers: keyed(charge(n))); }

@retry(2)
task charge(n: Int) -> Text = { return "{n}-{run.key}"; }
"#,
        &[(
            "a key of the arguments, the same in each try",
            &[r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = { http.call(BANK, body: "charge {n}", headers: keyed("shop-charge-{n}")); }
"#],
        )],
    ),
    // A step for some, by a state.
    Case(
        r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  if orders[n].is_vip { mark(n); }
  http.call(BANK, body: "charge {n}");
}
"#,
        &[
            (
                "a rule with `@idempotent(n)` reads `orders` and returns it: that reply is kept, the same in each try and each start",
                &[r#"
@idempotent(n)
rule was_vip(n: Int) -> Bool = orders[n].is_vip;

@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  if was_vip(n) { mark(n); }
  http.call(BANK, body: "charge {n}");
}
"#],
            ),
            (
                "a key of its own, made of the arguments",
                &[r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  if orders[n].is_vip { mark(n); }
  http.call(BANK, body: "charge {n}", headers: keyed("shop-charge-{n}"));
}
"#],
            ),
        ],
    ),
    // The same in a task that has no key.
    Case(
        r#"
@retry(5, on: Unreachable)
task pay(n: Int) = {
  if orders[n].is_vip { mark(n); }
  http.call(BANK, body: "charge {n}");
}
"#,
        &[
            (
                "a key of its own, made of the arguments",
                &[r#"
@retry(5, on: Unreachable)
task pay(n: Int) = {
  if orders[n].is_vip { mark(n); }
  http.call(BANK, body: "charge {n}", headers: keyed("shop-charge-{n}-{run.key}"));
}
"#],
            ),
            (
                "`orders` is read before `pay` is started, and what it says given to it",
                &[r#"
@retry(5, on: Unreachable)
task pay(n: Int, is_vip: Bool) = {
  if is_vip { mark(n); }
  http.call(BANK, body: "charge {n}");
}

rule asks(n: Int) = { pay.start(n, is_vip: orders[n].is_vip); }
"#],
            ),
        ],
    ),
    // A step for some, by the clock.
    Case(
        r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int, until: Time) = {
  if now() < until { mark(n); }
  http.call(BANK, body: "charge {n}");
}
"#,
        &[
            (
                "a rule with `@idempotent(n)` asks for the time and returns it: that reply is kept, the same in each try and each start",
                &[r#"
@idempotent(n)
rule begun(n: Int) -> Time = now();

@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int, until: Time) = {
  if begun(n) < until { mark(n); }
  http.call(BANK, body: "charge {n}");
}
"#],
            ),
            (
                "a key of its own, made of the arguments",
                &[r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int, until: Time) = {
  if now() < until { mark(n); }
  http.call(BANK, body: "charge {n}", headers: keyed("shop-charge-{n}"));
}
"#],
            ),
        ],
    ),
    // The same in a task that has no key.
    Case(
        r#"
@retry(5, on: Unreachable)
task pay(n: Int, until: Time) = {
  if now() < until { mark(n); }
  http.call(BANK, body: "charge {n}");
}
"#,
        &[
            (
                "a key of its own, made of the arguments",
                &[r#"
@retry(5, on: Unreachable)
task pay(n: Int, until: Time) = {
  if now() < until { mark(n); }
  http.call(BANK, body: "charge {n}", headers: keyed("shop-charge-{n}-{run.key}"));
}
"#],
            ),
            (
                "the choice is made before `pay` is started, or in the rule that is the step",
                &[
                    r#"
@retry(5, on: Unreachable)
task pay(n: Int, is_early: Bool) = {
  if is_early { mark(n); }
  http.call(BANK, body: "charge {n}");
}

rule asks(n: Int, until: Time) = { pay.start(n, is_early: now() < until); }
"#,
                    r#"
@idempotent(n)
rule mark_early(n: Int, until: Time) = { if now() < until { seen.insert(n); } }

@retry(5, on: Unreachable)
task pay(n: Int, until: Time) = {
  mark_early(n, until: until);
  http.call(BANK, body: "charge {n}");
}
"#,
                ],
            ),
        ],
    ),
    // In a function that is kept: nobody here follows when it is called.
    Case(
        r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  let asks = what => http.call(BANK, body: what);
  asks("charge {n}");
}
"#,
        &[
            (
                "a key of its own, made of the arguments",
                &[r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  let asks = what => http.call(BANK, body: what, headers: keyed("shop-charge-{n}"));
  asks("charge {n}");
}
"#],
            ),
            (
                "the call in the task itself, where it is done",
                &[r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  http.call(BANK, body: "charge {n}");
}
"#],
            ),
        ],
    ),
    // A step for some, by an answer.
    Case(
        r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  if http.call(BANK, method: http.Get, body: "").ok() { mark(n); }
  http.call(BANK, body: "charge {n}");
}
"#,
        &[
            (
                "a key of its own, made of the arguments",
                &[r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  if http.call(BANK, method: http.Get, body: "").ok() { mark(n); }
  http.call(BANK, body: "charge {n}", headers: keyed("shop-charge-{n}"));
}
"#],
            ),
            (
                "the choice is made in the rule that is the step, which is then done in each try",
                &[r#"
rule mark_if(n: Int, is_up: Bool) = { if is_up { seen.insert(n); } }

@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  mark_if(n, is_up: http.call(BANK, method: http.Get, body: "").ok());
  http.call(BANK, body: "charge {n}");
}
"#],
            ),
        ],
    ),
    // Which pass of a loop it is.
    Case(
        r#"
@retry(5, on: Unreachable)
task pay() = {
  for n in due { http.call(BANK, body: "charge {n}"); paid(n); }
}
"#,
        &[
            (
                "a key of its own, made of the arguments",
                &[r#"
@retry(5, on: Unreachable)
task pay() = {
  for n in due { http.call(BANK, body: "charge {n}", headers: keyed("shop-charge-{n}")); paid(n); }
}
"#],
            ),
            (
                "a task for each item in place of `pay`: a rule starts it, and gives it what names the item",
                &[r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay_one(n: Int) = { http.call(BANK, body: "charge {n}"); paid(n); }

rule pay() = { for n in due { pay_one.start(n); } }
"#],
            ),
        ],
    ),
    // How many passes were before it.
    Case(
        r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  var is_ready = false;
  while not is_ready { is_ready = http.call(BANK, method: http.Get).body == "ready"; }
  http.call(BANK, body: "charge {n}");
}
"#,
        &[
            (
                "a key of its own, made of the arguments",
                &[r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  var is_ready = false;
  while not is_ready { is_ready = http.call(BANK, method: http.Get).body == "ready"; }
  http.call(BANK, body: "charge {n}", headers: keyed("shop-charge-{n}"));
}
"#],
            ),
            (
                "the loop in a task of its own, at whose end a rule starts `pay`",
                &[r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = { http.call(BANK, body: "charge {n}"); }

@idempotent(n)
rule is_there(n: Int) = { pay.start(n); }

@retry(5, on: Unreachable)
@idempotent(n)
task wait_for(n: Int) = {
  var is_ready = false;
  while not is_ready { is_ready = http.call(BANK, method: http.Get).body == "ready"; }
  is_there(n);
}
"#],
            ),
        ],
    ),
    // What is asked for is chosen.
    Case(
        r#"
@retry(5, on: Unreachable)
task pay() = {
  let n = due.first;
  http.call(BANK, body: "charge {n}");
  paid(n);
}
"#,
        &[
            (
                "it is chosen before `pay` is started, and given to it",
                &[r#"
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  http.call(BANK, body: "charge {n}");
  paid(n);
}

rule asks() = { pay.start(due.first); }
"#],
            ),
            (
                "a key of its own that names what is asked for",
                &[r#"
@retry(5, on: Unreachable)
task pay() = {
  let n = due.first;
  http.call(BANK, body: "charge {n}", headers: keyed("shop-charge-{n}"));
  paid(n);
}
"#],
            ),
        ],
    ),
    // The same in a task with a key.
    Case(
        r#"
@retry(5, on: Unreachable)
@idempotent(turn)
task pay(turn: Int) = {
  let n = due.first;
  http.call(BANK, body: "charge {n}");
  paid(n);
}
"#,
        &[
            (
                "a rule with `@idempotent(turn)` reads `due` and returns it: that reply is kept, the same in each try and each start",
                &[r#"
@idempotent(turn)
rule whose_turn(turn: Int) -> Int = due.first;

@retry(5, on: Unreachable)
@idempotent(turn)
task pay(turn: Int) = {
  let n = whose_turn(turn);
  http.call(BANK, body: "charge {n}");
  paid(n);
}
"#],
            ),
            (
                "a key of its own that names what is asked for",
                &[r#"
@retry(5, on: Unreachable)
@idempotent(turn)
task pay(turn: Int) = {
  let n = due.first;
  http.call(BANK, body: "charge {n}", headers: keyed("shop-charge-{n}"));
  paid(n);
}
"#],
            ),
        ],
    ),
    // A number that is counted on: no key can name it.
    Case(
        r#"
rule part_is(n: Int, nr: Int) = { seen.insert(nr); parts[n] = nr; }

@retry(5, on: Unreachable)
task pay(n: Int) = {
  let nr = (parts.get(n) else 0) + 1;
  http.call(BANK, body: "part {nr} of {n}");
  part_is(n, nr: nr);
}
"#,
        &[(
            "it is chosen before `pay` is started, and given to it",
            &[r#"
rule part_is(n: Int, nr: Int) = { seen.insert(nr); parts[n] = nr; }

@retry(5, on: Unreachable)
task pay(n: Int, nr: Int) = {
  http.call(BANK, body: "part {nr} of {n}");
  part_is(n, nr: nr);
}

rule asks(n: Int) = { pay.start(n, nr: (parts.get(n) else 0) + 1); }
"#],
        )],
    ),
    // A step that is given what is made of what it writes.
    Case(
        r#"
rule part_is(n: Int, nr: Int) = { parts[n] = nr; }

@retry(5, on: Unreachable)
task pay(n: Int) = {
  let nr = (parts.get(n) else 0) + 1;
  http.call(BANK, body: "a part of {n}");
  part_is(n, nr: nr);
  http.call(BANK, body: "mail {n}");
}
"#,
        &[
            (
                "once for all tries: in the place of this step one rule with `@idempotent(run)`, given `run.key`, reads `parts`, writes what follows and returns that",
                &[r#"
@idempotent(run)
rule next_part(n: Int, run: Text) -> Int = {
  let nr = (parts.get(n) else 0) + 1;
  parts[n] = nr;
  return nr;
}

@retry(5, on: Unreachable)
task pay(n: Int) = {
  http.call(BANK, body: "a part of {n}");
  let nr = next_part(n, run: run.key);
  http.call(BANK, body: "mail {n}: {nr}");
}
"#],
            ),
            (
                "once for each try",
                &[r#"
rule part_is(n: Int, nr: Int) = { parts[n] = nr; }

@assume("each try is a part")
@retry(5, on: Unreachable)
task pay(n: Int) = {
  let nr = (parts.get(n) else 0) + 1;
  http.call(BANK, body: "a part of {n}");
  part_is(n, nr: nr);
  http.call(BANK, body: "mail {n}");
}
"#],
            ),
        ],
    ),
    // The same in a task with a key.
    Case(
        r#"
rule part_is(n: Int, nr: Int) = { parts[n] = nr; }

@retry(5, on: Unreachable)
@idempotent(turn)
task pay(turn: Int, n: Int) = {
  let nr = (parts.get(n) else 0) + 1;
  http.call(BANK, body: "a part of {n}");
  part_is(n, nr: nr);
  http.call(BANK, body: "mail {n}");
}
"#,
        &[
            (
                "once for all tries: in the place of this step one rule with `@idempotent(turn)` reads `parts`, writes what follows and returns that",
                &[r#"
@idempotent(turn)
rule next_part(turn: Int, n: Int) -> Int = {
  let nr = (parts.get(n) else 0) + 1;
  parts[n] = nr;
  return nr;
}

@retry(5, on: Unreachable)
@idempotent(turn)
task pay(turn: Int, n: Int) = {
  http.call(BANK, body: "a part of {n}");
  let nr = next_part(turn, n: n);
  http.call(BANK, body: "mail {n}: {nr}");
}
"#],
            ),
            (
                "once for each try",
                &[r#"
rule part_is(n: Int, nr: Int) = { parts[n] = nr; }

@assume("each try is a part")
@retry(5, on: Unreachable)
@idempotent(turn)
task pay(turn: Int, n: Int) = {
  let nr = (parts.get(n) else 0) + 1;
  http.call(BANK, body: "a part of {n}");
  part_is(n, nr: nr);
  http.call(BANK, body: "mail {n}");
}
"#],
            ),
        ],
    ),
    // A month that the rule adds.
    Case(
        r#"
state until: Map[Int, Time];

rule renewed(n: Int, from: Time) = { until[n] = from + 30d; }

@retry(5, on: Unreachable)
@idempotent(turn)
task pay(turn: Int, n: Int) = {
  let from = until.get(n) else 0ms;
  http.call(BANK, body: "charge {n} for a month");
  renewed(n, from: from);
  http.call(BANK, body: "mail {n}");
}
"#,
        &[
            (
                "once for all tries: in the place of this step one rule with `@idempotent(turn)` reads `until`, writes what follows and returns that",
                &[r#"
state until: Map[Int, Time];

@idempotent(turn)
rule renewed(turn: Int, n: Int) -> Time = {
  let to = (until.get(n) else 0ms) + 30d;
  until[n] = to;
  return to;
}

@retry(5, on: Unreachable)
@idempotent(turn)
task pay(turn: Int, n: Int) = {
  http.call(BANK, body: "charge {n} for a month");
  let to = renewed(turn, n: n);
  http.call(BANK, body: "mail {n}: until {to}");
}

test one_month_for_one_payment(lost: 0..=11) = {
  net.drop(lost);
  pay.start(1, n: 7);
  tasks.drain();
  pay.start(1, n: 7);
  tasks.drain();
  if lost <= 9 { assert until[7] == 30d; }
}
"#],
            ),
            (
                "once for each try",
                &[r#"
state until: Map[Int, Time];

rule renewed(n: Int, from: Time) = { until[n] = from + 30d; }

@assume("each try is a month")
@retry(5, on: Unreachable)
@idempotent(turn)
task pay(turn: Int, n: Int) = {
  let from = until.get(n) else 0ms;
  http.call(BANK, body: "charge {n} for a month");
  renewed(n, from: from);
  http.call(BANK, body: "mail {n}");
}
"#],
            ),
        ],
    ),
    // What is owed is asked for, booked and set to nothing.
    Case(
        r#"
state got: Map[Int, Int];
state owed: Map[Int, Int];

rule owes(n: Int, cents: Int) = { owed[n] = cents; }
rule received(n: Int, cents: Int) = { got[n] = cents; owed[n] = 0; }

@retry(5, on: Unreachable)
@idempotent(turn)
task pay(turn: Int, n: Int) = {
  let cents = owed[n];
  http.call(BANK, body: "{cents}");
  received(n, cents: cents);
  http.call(BANK, body: "mail {n}");
}
"#,
        &[
            (
                "once for all tries: before the call that needs it a rule with `@idempotent(turn)` reads `owed` alone and returns it; this step stays behind the call",
                &[r#"
state got: Map[Int, Int];
state owed: Map[Int, Int];

rule owes(n: Int, cents: Int) = { owed[n] = cents; }
rule received(n: Int, cents: Int) = { got[n] = cents; owed[n] = 0; }

@idempotent(turn)
rule owed_by(turn: Int, n: Int) -> Int = owed[n];

@retry(5, on: Unreachable)
@idempotent(turn)
task pay(turn: Int, n: Int) = {
  let cents = owed_by(turn, n: n);
  http.call(BANK, body: "{cents}");
  received(n, cents: cents);
  http.call(BANK, body: "mail {n}");
}

test what_is_owed_is_paid(lost: 0..=11) = {
  owes(7, cents: 100);
  net.drop(lost);
  pay.start(1, n: 7);
  tasks.drain();
  pay.start(1, n: 7);
  tasks.drain();
  assert http.calls.filter(not it.body.starts_with("mail")).all(it.body == "100");
  if lost <= 9 { assert got[7] == 100 and owed[7] == 0; }
  if lost == 11 { assert owed[7] == 100; }
}
"#],
            ),
            (
                "once for each try",
                &[r#"
state got: Map[Int, Int];
state owed: Map[Int, Int];

rule owes(n: Int, cents: Int) = { owed[n] = cents; }
rule received(n: Int, cents: Int) = { got[n] = cents; owed[n] = 0; }

@assume("whoever owes nothing pays nothing")
@retry(5, on: Unreachable)
@idempotent(turn)
task pay(turn: Int, n: Int) = {
  let cents = owed[n];
  http.call(BANK, body: "{cents}");
  received(n, cents: cents);
  http.call(BANK, body: "mail {n}");
}
"#],
            ),
        ],
    ),
    // The first order is cheaper.
    Case(
        r#"
state prices: Map[Int, Int];

rule booked(n: Int, cents: Int) = { seen.insert(n); prices[n] = cents; }

@retry(5, on: Unreachable)
@idempotent(turn)
task pay(turn: Int, n: Int) = {
  let cents = if n in seen then 100 else 90;
  http.call(BANK, body: "{cents}");
  booked(n, cents: cents);
  http.call(BANK, body: "mail {n}");
}
"#,
        &[
            (
                "once for all tries: before the call that needs it a rule with `@idempotent(turn)` reads `seen` alone and returns it; this step stays behind the call",
                &[r#"
state prices: Map[Int, Int];

rule booked(n: Int, cents: Int) = { seen.insert(n); prices[n] = cents; }

@idempotent(turn)
rule is_known(turn: Int, n: Int) -> Bool = n in seen;

@retry(5, on: Unreachable)
@idempotent(turn)
task pay(turn: Int, n: Int) = {
  let cents = if is_known(turn, n: n) then 100 else 90;
  http.call(BANK, body: "{cents}");
  booked(n, cents: cents);
  http.call(BANK, body: "mail {n}");
}

test the_first_price_in_each_try(lost: 0..=11) = {
  net.drop(lost);
  pay.start(1, n: 7);
  tasks.drain();
  pay.start(1, n: 7);
  tasks.drain();
  assert http.calls.filter(not it.body.starts_with("mail")).all(it.body == "90");
  if lost <= 9 { assert prices[7] == 90; }
}
"#],
            ),
            (
                "once for each try",
                &[r#"
state prices: Map[Int, Int];

rule booked(n: Int, cents: Int) = { seen.insert(n); prices[n] = cents; }

@assume("each try has a price")
@retry(5, on: Unreachable)
@idempotent(turn)
task pay(turn: Int, n: Int) = {
  let cents = if n in seen then 100 else 90;
  http.call(BANK, body: "{cents}");
  booked(n, cents: cents);
  http.call(BANK, body: "mail {n}");
}
"#],
            ),
        ],
    ),
    // One more in a list.
    Case(
        r#"
state fees: Map[Int, List[Int]];

rule put(n: Int, now: List[Int]) = { fees[n] = now; }

@retry(5, on: Unreachable)
task pay(n: Int) = {
  let before = fees.get(n) else [];
  http.call(BANK, body: "tell {n} of the fee");
  put(n, now: before + [500]);
  http.call(BANK, body: "tell the store");
}
"#,
        &[
            (
                "once for all tries: in the place of this step one rule with `@idempotent(run)`, given `run.key`, reads `fees`, writes what follows and returns that",
                &[r#"
state fees: Map[Int, List[Int]];

@idempotent(run)
rule put(n: Int, run: Text) -> List[Int] = {
  let now = (fees.get(n) else []) + [500];
  fees[n] = now;
  return now;
}

@retry(5, on: Unreachable)
task pay(n: Int) = {
  http.call(BANK, body: "tell {n} of the fee");
  let now = put(n, run: run.key);
  http.call(BANK, body: "tell the store of {now.size}");
}

test one_fee_in_a_run(lost: 0..=4) = {
  net.drop(lost);
  pay.start(7);
  tasks.drain();
  assert fees[7] == [500];
}
"#],
            ),
            (
                "once for each try",
                &[r#"
state fees: Map[Int, List[Int]];

rule put(n: Int, now: List[Int]) = { fees[n] = now; }

@assume("each try costs")
@retry(5, on: Unreachable)
task pay(n: Int) = {
  let before = fees.get(n) else [];
  http.call(BANK, body: "tell {n} of the fee");
  put(n, now: before + [500]);
  http.call(BANK, body: "tell the store");
}
"#],
            ),
        ],
    ),
    // A number that is counted on, and no call needs it.
    Case(
        r#"
state last: Int = 0;
state invoices: Map[Int, Int];

rule invoice(nr: Int, n: Int) = { invoices[nr] = n; last = nr; }

@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  let nr = last + 1;
  http.call(BANK, body: "charge {n}");
  invoice(nr, n: n);
  http.call(BANK, body: "mail {n}");
}
"#,
        &[
            (
                "once for all tries: in the place of this step one rule with `@idempotent(n)` reads `last`, writes what follows and returns that",
                &[r#"
state last: Int = 0;
state invoices: Map[Int, Int];

@idempotent(n)
rule invoice(n: Int) -> Int = {
  last = last + 1;
  invoices[last] = n;
  return last;
}

@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  http.call(BANK, body: "charge {n}");
  let nr = invoice(n);
  http.call(BANK, body: "mail {n}: invoice {nr}");
}

test a_number_for_each_of_two(lost: 0..=11) = {
  net.drop(lost);
  pay.start(7);
  pay.start(8);
  tasks.drain();
  pay.start(7);
  pay.start(8);
  tasks.drain();
  let who = [7, 8].filter(n => n in invoices.values);
  assert invoices.size == who.size;
  if lost <= 3 { assert who.size == 2; }
}
"#],
            ),
            (
                "once for each try",
                &[r#"
state last: Int = 0;
state invoices: Map[Int, Int];

rule invoice(nr: Int, n: Int) = { invoices[nr] = n; last = nr; }

@assume("each try has an invoice")
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  let nr = last + 1;
  http.call(BANK, body: "charge {n}");
  invoice(nr, n: n);
  http.call(BANK, body: "mail {n}");
}
"#],
            ),
        ],
    ),
    // The same number, and the call needs it.
    Case(
        r#"
state last: Int = 0;
state invoices: Map[Int, Int];

rule invoice(nr: Int, n: Int) = { invoices[nr] = n; last = nr; }

@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  let nr = last + 1;
  http.call(BANK, body: "charge {n} for invoice {nr}");
  invoice(nr, n: n);
  http.call(BANK, body: "mail {n}");
}
"#,
        &[
            (
                "once for all tries: before the call that needs it a rule with `@idempotent(n)` counts `last` on and returns it, so each run has a number of its own, used or not",
                &[r#"
state last: Int = 0;
state invoices: Map[Int, Int];

@idempotent(n)
rule next_number(n: Int) -> Int = {
  last = last + 1;
  return last;
}

rule invoice(nr: Int, n: Int) = { invoices[nr] = n; }

@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  let nr = next_number(n);
  http.call(BANK, body: "charge {n} for invoice {nr}");
  invoice(nr, n: n);
  http.call(BANK, body: "mail {n}");
}

test a_number_for_each_of_two(lost: 0..=11) = {
  net.drop(lost);
  pay.start(7);
  pay.start(8);
  tasks.drain();
  pay.start(7);
  pay.start(8);
  tasks.drain();
  let who = [7, 8].filter(n => n in invoices.values);
  assert invoices.size == who.size;
  if lost <= 3 { assert who.size == 2; }
}
"#],
            ),
            (
                "once for each try",
                &[r#"
state last: Int = 0;
state invoices: Map[Int, Int];

rule invoice(nr: Int, n: Int) = { invoices[nr] = n; last = nr; }

@assume("each try has an invoice")
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  let nr = last + 1;
  http.call(BANK, body: "charge {n} for invoice {nr}");
  invoice(nr, n: n);
  http.call(BANK, body: "mail {n}");
}
"#],
            ),
        ],
    ),
    // A start under a key out of a state.
    Case(
        r#"
@idempotent(nr)
task charge(nr: Int, n: Int) = { http.call(BANK, body: "charge {n} as {nr}"); }

@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  charge.start(due.size, n: n);
  http.call(BANK, body: "mail {n}");
}
"#,
        &[
            (
                "once for all tries: a rule with `@idempotent(n)` reads `due` and returns it: that reply is kept, the same in each try and each start",
                &[r#"
@idempotent(nr)
task charge(nr: Int, n: Int) = { http.call(BANK, body: "charge {n} as {nr}"); }

@idempotent(n)
rule next_nr(n: Int) -> Int = due.size;

@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  charge.start(next_nr(n), n: n);
  http.call(BANK, body: "mail {n}");
}
"#],
            ),
            (
                "once for each try",
                &[r#"
@idempotent(nr)
task charge(nr: Int, n: Int) = { http.call(BANK, body: "charge {n} as {nr}"); }

@assume("each try has a number")
@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  charge.start(due.size, n: n);
  http.call(BANK, body: "mail {n}");
}
"#],
            ),
        ],
    ),
    // The next try sets it again, and the step behind it is not done again.
    Case(
        r#"
rule due_is(n: Int, to: Int) = { parts[n] = to; }

@idempotent(n)
rule one_more(n: Int) = { parts[n] = parts[n] + 1; }

@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  due_is(n, to: 1);
  one_more(n);
  http.call(BANK, body: "charge {n}");
}
"#,
        &[(
            "once for all tries: `due_is` has a key too, of the run and of all else that it is given, `@idempotent((n, to))`",
            &[r#"
@idempotent((n, to))
rule due_is(n: Int, to: Int) = { parts[n] = to; }

@idempotent(n)
rule one_more(n: Int) = { parts[n] = parts[n] + 1; }

@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  due_is(n, to: 1);
  one_more(n);
  http.call(BANK, body: "charge {n}");
}
"#],
        )],
    ),
    // The first has a key of its own in each try, and the one behind it has one for all.
    Case(
        r#"
@idempotent((n, nth))
rule due_is(n: Int, to: Int, nth: Int) = { parts[n] = to; }

@idempotent(n)
rule one_more(n: Int) = { parts[n] = parts[n] + 1; }

@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  due_is(n, to: 1, nth: run.attempt);
  one_more(n);
  http.call(BANK, body: "charge {n}");
}
"#,
        &[(
            "once for all tries: `due_is` has a key that stays too, without `run.attempt`",
            &[r#"
@idempotent(n)
rule due_is(n: Int, to: Int) = { parts[n] = to; }

@idempotent(n)
rule one_more(n: Int) = { parts[n] = parts[n] + 1; }

@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  due_is(n, to: 1);
  one_more(n);
  http.call(BANK, body: "charge {n}");
}
"#],
        )],
    ),
    // Two stages by one rule, and the last one under a key.
    Case(
        r#"
type Stage = Asked | Charged | Packed | Sent;

state stages: Map[Int, Stage];

rule goes(n: Int, to: Stage) = { stages[n] = to; }

@idempotent(n)
rule sent(n: Int) = { stages[n] = Sent; }

@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  http.call(BANK, body: "charge {n}");
  goes(n, to: Charged);
  http.call(BANK, body: "ship {n}");
  goes(n, to: Packed);
  sent(n);
  http.call(BANK, body: "mail {n}");
}
"#,
        &[(
            "once for all tries: `goes` has a key too, of the run and of all else that it is given, `@idempotent((n, to))`",
            &[r#"
type Stage = Asked | Charged | Packed | Sent;

state stages: Map[Int, Stage];

@idempotent((n, to))
rule goes(n: Int, to: Stage) = { stages[n] = to; }

@idempotent(n)
rule sent(n: Int) = { stages[n] = Sent; }

@retry(5, on: Unreachable)
@idempotent(n)
task pay(n: Int) = {
  http.call(BANK, body: "charge {n}");
  goes(n, to: Charged);
  http.call(BANK, body: "ship {n}");
  goes(n, to: Packed);
  sent(n);
  http.call(BANK, body: "mail {n}");
}

test it_ends_as_sent(lost: 0..=11) = {
  net.drop(lost);
  pay.start(7);
  tasks.drain();
  pay.start(7);
  tasks.drain();
  if lost <= 9 { assert stages[7] == Sent; }
}
"#],
        )],
    ),
    // It is marked first, and the next try finds the mark.
    Case(
        r#"
@retry(5, on: Unreachable)
task pay(n: Int) = {
  if not (n in seen) {
    mark(n);
    http.call(BANK, body: "charge {n}", headers: keyed("shop-{n}"));
  }
}
"#,
        &[
            (
                "what may fail is done first, and then this step",
                &[r#"
@retry(5, on: Unreachable)
task pay(n: Int) = {
  if not (n in seen) {
    http.call(BANK, body: "charge {n}", headers: keyed("shop-{n}"));
    mark(n);
  }
}

test marked_where_it_is_paid(lost: 0..=11) = {
  net.drop(lost);
  pay.start(7);
  tasks.drain();
  pay.start(7);
  tasks.drain();
  assert (7 in seen) == (lost <= 9) and http.calls.size == (lost + 1).min(10);
}
"#],
            ),
            (
                "where this step has to come first, a rule with `@idempotent(run)`, given `run.key`, reads what decides and returns it: that reply is kept, and each try goes the same way; where all tries fail, what this step wrote stays until somebody starts it again",
                &[r#"
@idempotent(run)
rule is_new(n: Int, run: Text) -> Bool = not (n in seen);

@retry(5, on: Unreachable)
task pay(n: Int) = {
  if is_new(n, run: run.key) {
    mark(n);
    http.call(BANK, body: "charge {n}", headers: keyed("shop-{n}"));
  }
}
"#],
            ),
        ],
    ),
    // Each way does something.
    Case(
        r#"
rule booked(n: Int, cents: Int) = { seen.insert(n); parts[n] = cents; }

@retry(5, on: Unreachable)
@idempotent(turn)
task pay(turn: Int, n: Int) = {
  if n in seen { booked(n, cents: 100); } else { booked(n, cents: 90); }
  http.call(BANK, body: "mail {n}", headers: keyed("shop-{turn}"));
}
"#,
        &[(
            "a rule with `@idempotent(turn)` reads what decides and returns it: that reply is kept, and each try goes the same way",
            &[r#"
rule booked(n: Int, cents: Int) = { seen.insert(n); parts[n] = cents; }

@idempotent(turn)
rule was_there(turn: Int, n: Int) -> Bool = n in seen;

@retry(5, on: Unreachable)
@idempotent(turn)
task pay(turn: Int, n: Int) = {
  if was_there(turn, n: n) { booked(n, cents: 100); } else { booked(n, cents: 90); }
  http.call(BANK, body: "mail {n}", headers: keyed("shop-{turn}"));
}
"#],
        )],
    ),
    // A rule that adds: once is a key that names the run.
    Case(
        r#"
rule adds(n: Int) = { parts[n] = parts[n] + 1; }

@retry(5, on: Unreachable)
task pay(n: Int) = {
  http.call(BANK, body: "a part of {n}");
  adds(n);
  http.call(BANK, body: "mail {n}");
}
"#,
        &[
            (
                "once for all tries",
                &[r#"
@idempotent(run)
rule adds(n: Int, run: Text) = { parts[n] = parts[n] + 1; }

@retry(5, on: Unreachable)
task pay(n: Int) = {
  http.call(BANK, body: "a part of {n}");
  adds(n, run: run.key);
  http.call(BANK, body: "mail {n}");
}
"#],
            ),
            (
                "once for each try",
                &[r#"
rule adds(n: Int) = { parts[n] = parts[n] + 1; }

@assume("each try is a part")
@retry(5, on: Unreachable)
task pay(n: Int) = {
  http.call(BANK, body: "a part of {n}");
  adds(n);
  http.call(BANK, body: "mail {n}");
}
"#],
            ),
        ],
    ),
    // Asked again in the same try.
    Case(
        r#"
task pay(n: Int) = {
  http.call(BANK, body: "charge {n}") else http.call(BANK, body: "charge {n}");
}
"#,
        &[
            (
                "a key of its own for both, and the same one",
                &[r#"
task pay(n: Int) = {
  let key = "shop-charge-{n}";
  http.call(BANK, body: "charge {n}", headers: keyed(key)) else http.call(BANK, body: "charge {n}", headers: keyed(key));
}
"#],
            ),
            (
                "one call, and `@retry` asks again under the same key",
                &[r#"
@retry(2, on: Unreachable)
@idempotent(n)
task pay(n: Int) = { http.call(BANK, body: "charge {n}"); }
"#],
            ),
        ],
    ),
    // Each has a key, and not the same one.
    Case(
        r#"
task pay(n: Int) = {
  http.call(BANK, body: "charge {n}", headers: keyed("first-{n}"))
    else http.call(BANK, body: "charge {n}", headers: keyed("second-{n}"));
}
"#,
        &[
            (
                "one key for both",
                &[r#"
task pay(n: Int) = {
  let key = "shop-charge-{n}";
  http.call(BANK, body: "charge {n}", headers: keyed(key)) else http.call(BANK, body: "charge {n}", headers: keyed(key));
}

test one_key_whoever_answers(lost: 0..=1) = {
  net.drop(lost);
  pay(7);
  assert http.calls.map(it.headers["Idempotency-Key"]).distinct() == ["shop-charge-7"];
}
"#],
            ),
            (
                "one call, and `@retry` asks again under the same key",
                &[r#"
@retry(2, on: Unreachable)
@idempotent(n)
task pay(n: Int) = { http.call(BANK, body: "charge {n}", headers: keyed("shop-charge-{n}")); }

test one_key_in_both_tries(lost: 0..=1) = {
  net.drop(lost);
  pay.start(7);
  tasks.drain();
  assert http.calls.size == lost + 1;
  assert http.calls.map(it.headers["Idempotency-Key"]).distinct() == ["shop-charge-7"];
}
"#],
            ),
        ],
    ),
    // Something else is asked for instead.
    Case(
        r#"
task pay(n: Int) = {
  http.call(BANK, body: "ship {n}") else http.call(BANK, body: "call the store about {n}");
}
"#,
        &[(
            "a key of its own for each of the two",
            &[r#"
task pay(n: Int) = {
  http.call(BANK, body: "ship {n}", headers: keyed("shop-ship-{n}"))
    else http.call(BANK, body: "call the store about {n}", headers: keyed("shop-store-{n}"));
}
"#],
        )],
    ),
    // One key for two things.
    Case(
        r#"
task pay(n: Int) = {
  let key = "shop-{n}";
  http.call(BANK, body: "charge {n}", headers: keyed(key));
  http.call(BANK, body: "ship {n}", headers: keyed(key));
}
"#,
        &[(
            "a key for each of them",
            &[r#"
task pay(n: Int) = {
  http.call(BANK, body: "charge {n}", headers: keyed("shop-charge-{n}"));
  http.call(BANK, body: "ship {n}", headers: keyed("shop-ship-{n}"));
}
"#],
        )],
    ),
    Case(
        r#"
task pay(n: Int) = {
  for part in 1..=3 { http.call(BANK, body: "{part} of {n}", headers: keyed("shop-{n}")); }
}
"#,
        &[(
            "a key that names the item",
            &[r#"
task pay(n: Int) = {
  for part in 1..=3 { http.call(BANK, body: "{part} of {n}", headers: keyed("shop-{n}-{part}")); }
}
"#],
        )],
    ),
];

/// What the check says of a program that stands behind [`WORLD`]; of one that it lets through what an app of it says, and
/// its own tests.
fn said(program: &str) -> Vec<Diag> {
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), format!("{WORLD}{program}{}", app(program)))]);
    let checked = match check(loaded.unwrap_or_else(|f| panic!("{}\n{program}", f.render()))) {
        Ok(checked) => checked,
        Err(e) => return e.errors,
    };
    let lir = match lower(&checked) {
        Ok(lir) => lir,
        Err(errors) => return errors,
    };
    let mut wrong = AppModel::of(&lir, &Facts::of(&lir), &lir.apps[0]).err().unwrap_or_default();
    wrong.extend(run_all(&checked, Config::default()).checks.into_iter().filter_map(|x| x.diag));
    wrong
}

/// An app of the rules and tasks that a program declares.
fn app(program: &str) -> String {
    let declared = |line: &str| {
        let rest = line.strip_prefix("task ").or_else(|| line.strip_prefix("rule "))?;
        Some(rest.split('(').next()?.to_string())
    };
    let names: Vec<_> = program.lines().filter_map(declared).collect();
    format!("\n@bin(\"shop\")\n@target(ts)\napp Shop(rules: [{}]);\n", names.join(", "))
}

/// The program with the edits of an option, which stand in the order of the text.
fn edited(program: &str, option: &Alternative) -> String {
    let mut text = format!("{WORLD}{program}");
    for e in option.edits.iter().rev() {
        text.replace_range(e.span.lo as usize..e.span.hi as usize, &e.text);
    }
    text.split_off(WORLD.len())
}

#[test]
fn each_way_out_is_one() {
    for Case(program, ways) in CASES {
        let errors = said(program);
        let ways_of = |e: &Diag| e.alternatives.iter().map(|x| x.does.clone()).collect::<Vec<_>>();
        // A step may be told beside it that it is done again.
        let found =
            errors.iter().find(|e| e.code == "E-OPEN" && ways_of(e).iter().eq(ways.iter().map(|(does, _)| does)));
        let offered: Vec<_> = errors.iter().map(ways_of).collect();
        let error = found.unwrap_or_else(|| panic!("offered are {offered:#?} for\n{program}"));
        for (option, (does, mended)) in error.alternatives.iter().zip(*ways) {
            for by_hand in *mended {
                assert_eq!(said(by_hand), [], "{does}\n{by_hand}");
            }
            if !option.edits.is_empty() {
                assert_eq!([&edited(program, option)[..]], *mended, "{does}");
            }
        }
    }
}

/// Without the names that a program gives, and the same for a task that has a key and for one that gives `run.key`.
fn plain(does: &str) -> String {
    does.split('`').step_by(2).collect::<Vec<_>>().join("_").replace("_, given _,", "_")
}

/// Its program would be as large as the case is.
const LARGE: &str = "a task for each part of it, which a rule starts";

#[test]
fn no_way_out_is_left_out() {
    let known: BTreeSet<String> = CASES.iter().flat_map(|Case(_, ways)| ways.iter()).map(|(x, _)| plain(x)).collect();
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../golden/E-OPEN");
    let mut offered = BTreeSet::new();
    for dir in std::fs::read_dir(cases).unwrap().map(|e| e.unwrap().path()) {
        if !dir.file_name().unwrap().to_string_lossy().starts_with("retry") {
            continue;
        }
        let program = std::fs::read_to_string(dir.join("main.slg")).unwrap();
        let loaded = load_sources(vec![("main".into(), "main.slg".into(), program)]);
        let errors = check(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).err().map_or(Vec::new(), |e| e.errors);
        let ways = errors.iter().filter(|e| e.code == "E-OPEN").flat_map(|e| &e.alternatives);
        offered.extend(ways.map(|x| plain(&x.does)));
    }
    let left: Vec<_> = offered.iter().filter(|x| !known.contains(*x) && *x != LARGE).collect();
    assert!(left.is_empty(), "no program here takes {left:?}");
    assert!(offered.len() > known.len() / 2, "{offered:?}");
}
