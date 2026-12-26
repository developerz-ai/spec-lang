//! Laws that are true, each beside one that differs in a word and is false: the false one is never proven, whatever else
//! is said of it.
#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_prove::law::{Bound, Break, By, LawReport, Open, Standing, Where, laws, prove};
use spec_lang_prove::run::Options;
use spec_lang_types::Checked;
use spec_lang_world::stack::with_stack;

fn reports(text: &str) -> Vec<LawReport> {
    reports_with(text, Options::default())
}

fn reports_with(text: &str, options: Options) -> Vec<LawReport> {
    let done = with_stack(|| {
        let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), text.into())]);
        let checked = Checked::typed(loaded.unwrap_or_else(|f| panic!("{text}\n{}", f.render()))).unwrap();
        let lir = spec_lang_lir::lower(&checked).unwrap();
        prove(&checked.prog, &lir, &laws(&checked.prog, &lir), &[], options)
    });
    for r in &done {
        assert_eq!(r.wrong, Vec::<String>::new(), "{text}");
        assert_eq!(r.refused, Vec::<String>::new(), "{text}");
        assert!(!r.unsound, "{}: {text}", r.name);
    }
    done
}

fn of(text: &str, name: &str) -> LawReport {
    let all = reports(text);
    all.into_iter().find(|r| r.name == format!("m.{name}")).unwrap_or_else(|| panic!("no law {name}: {text}"))
}

fn proven(text: &str, name: &str) -> LawReport {
    let r = of(text, name);
    assert!(matches!(r.standing, Standing::Proven { .. }), "{:?}: {text}", r.standing);
    r
}

fn refuted(text: &str, name: &str) -> Break {
    match of(text, name).standing {
        Standing::Refuted(b) => b,
        other => panic!("{other:?}: {text}"),
    }
}

/// Neither proven nor broken by a run.
fn open(text: &str, name: &str) -> (String, Vec<Open>) {
    match of(text, name).standing {
        Standing::Unknown { lack, open } => (lack.why, open),
        other => panic!("{other:?}: {text}"),
    }
}

/// The seats of the card: `hold` may take a seat that `open` says is free.
fn seats(open: &str) -> String {
    format!(
        "type Seat = Free | Held(by: Id[User], until: Time) | Sold(to: Id[User]);\n\
         type SeatNo = 1..=200;\n\
         state seats: Map[SeatNo, Seat];\n\
         fn open(s: Seat, t: Time) -> Bool = match s {{ Free => true; Held(_, until) => t >= until; Sold(_) => {open}; }}\n\
         @why(\"w\") @uses(seats[n].write, clock.read)\n\
         @guard(open(seats[n], now()) else Taken)\n\
         pub rule hold(by: Id[User], n: SeatNo) -> Time = {{\n\
           let until = now() + 10min; seats[n] = Held(by, until); return until; }}\n\
         law sold_is_final(t: Trace[hold], n: SeatNo) =\n\
           t.steps.all(it.before[n].is(Sold(_)) implies it.after[n] == it.before[n]);"
    )
}

#[test]
fn sold_is_final() {
    let r = proven(&seats("false"), "sold_is_final");
    assert!(matches!(r.standing, Standing::Proven { by: By::Steps, .. }));
    assert_eq!(r.rules, ["m.hold"]);
    let b = refuted(&seats("true"), "sold_is_final");
    assert!(b.calls[0].starts_with("hold("), "{b:?}");
}

/// A counter that a rule moves: the law has to hold where the program starts, and behind every step.
fn counter(start: i32, guard: &str, law: &str) -> String {
    format!(
        "state n: Int = {start};\n\
         @why(\"w\") @uses(n.write)\n@guard({guard} else Full)\npub rule up(by: 1..=2) = {{ n = n + by; }}\n\
         law low(t: Trace[up]) = t.states.all(s => {law});"
    )
}

#[test]
fn an_invariant_holds_at_the_start_and_behind_every_step() {
    let r = proven(&counter(0, "n < 9", "s.n <= 10"), "low");
    assert!(matches!(r.standing, Standing::Proven { by: By::Induction, .. }));
    // One less, and the last step breaks it.
    let b = refuted(&counter(0, "n < 9", "s.n <= 9"), "low");
    assert_eq!(b.calls, ["up(2)"]);
    refuted(&counter(0, "n <= 9", "s.n <= 10"), "low");
    // False before any step: no step has to be looked at.
    let b = refuted(&counter(11, "n < 9", "s.n <= 10"), "low");
    assert_eq!((b.calls.len(), b.reached), (0, true));
}

/// A rule that the law does not name leads to worlds, too. If it is one of what the law reads, the law is false there.
#[test]
fn a_rule_the_law_does_not_name() {
    let of = |to: i32| {
        format!("{}\n@why(\"w\") @uses(n.write)\npub rule set() = {{ n = {to}; }}", counter(0, "n < 9", "s.n <= 10"))
    };
    let r = proven(&of(10), "low");
    assert_eq!(r.rules, ["m.up", "m.set"]);
    refuted(&of(11), "low");
}

/// Two counters whose sum has an end. The law of steps is false from a world that no call leads to and no law rules out;
/// with the law that rules it out it is shown, and leans on that one.
#[test]
fn a_law_that_was_missing() {
    let of = |laws: &str| {
        format!(
            "type Count = Int where self >= 0;\nstate held: Count = 0;\nstate sold: Count = 0;\n\
             @guard(held + sold < 200 else Full)\npub rule hold() = {{ held = held + 1; }}\n\
             @guard(held > 0 else NotHeld)\npub rule buy() = {{ held = held - 1; sold = sold + 1; }}\n\
             law never_oversold(t: Trace[hold | buy]) =\n\
               t.steps.all(it.reply.is(Ok(_)) implies it.after.sold <= 200);\n{laws}"
        )
    };
    let b = refuted(&of(""), "never_oversold");
    assert_eq!((&b.calls[..], b.reached), (&["buy()".to_string()][..], false));
    let fits =
        |most: i32| of(&format!("law fits(t: Trace[hold | buy]) = t.states.all(s => s.held + s.sold <= {most});"));
    let r = proven(&fits(200), "never_oversold");
    assert!(matches!(&r.standing, Standing::Proven { leans, .. } if *leans == ["m.fits"]));
    proven(&fits(200), "fits");
    // One that says less rules out too little, and it is kept itself.
    proven(&fits(201), "fits");
    let b = refuted(&fits(201), "never_oversold");
    assert_eq!(
        (&b.world[..], b.reached),
        (&[("m.held", "1"), ("m.sold", "200")].map(|(k, v)| (k.into(), v.into()))[..], false)
    );
}

/// Two numbers that no draw finds together: the case that the search leaves open is tried as a run.
#[test]
fn a_case_that_nobody_draws() {
    let of = |more: u32| {
        format!(
            "state stock: Int = 5;\n@why(\"w\") @uses(stock.write)\n@guard(lock * 3 == key * 7 + {more} else DoesNotFit)\n\
             pub rule clear(key: 0..=999, lock: 0..=999) = {{ stock = 0; }}\n\
             law there_is_stock(t: Trace[clear]) = t.states.all(s => s.stock > 0);"
        )
    };
    let b = refuted(&of(1000), "there_is_stock");
    assert!(b.reached && b.calls.len() == 1, "{b:?}");
    // No lock is that large.
    proven(&of(3000), "there_is_stock");
}

/// Lists of keys are one when the same keys are in both, whatever is stored there.
#[test]
fn the_keys_of_two_maps() {
    let of = |second: &str| {
        format!(
            "state open: Map[Int, Bool];\nstate paid: Map[Int, Int];\n\
             @why(\"w\") @uses(open.write, paid.write)\n@guard(not (k in open) else Known)\n\
             pub rule add(k: Int, n: Int) = {{ open[k] = true; {second} }}\n\
             law alike(t: Trace[add]) = t.states.all(s => s.open.keys == s.paid.keys);\n\
             law there(t: Trace[add]) = t.states.all(s => s.open.keys.all(k => s.paid[k] >= 0 or s.paid[k] < 0));"
        )
    };
    proven(&of("paid[k] = n;"), "alike");
    // It has an answer wherever the first law holds, and only there.
    let r = proven(&of("paid[k] = n;"), "there");
    assert!(matches!(&r.standing, Standing::Proven { leans, .. } if *leans == ["m.alike"]));
    refuted(&of("paid[n] = k;"), "alike");
    refuted(&of("if n > 0 { paid[k] = n; }"), "there");
}

/// Two laws that lean on each other are shown together, and when one is false neither is.
#[test]
fn laws_that_lean_on_each_other() {
    let of = |next: &str| {
        format!(
            "state a: Int = 0;\nstate b: Int = 0;\n\
             @why(\"w\") @uses(a.write, b.write)\npub rule go() = {{ let was = a; a = b; b = {next}; }}\n\
             law first(t: Trace[go]) = t.states.all(s => s.a >= 0);\n\
             law second(t: Trace[go]) = t.states.all(s => s.b >= 0);"
        )
    };
    for name in ["first", "second"] {
        let r = proven(&of("was"), name);
        assert!(matches!(&r.standing, Standing::Proven { leans, .. } if leans.len() == 1), "{:?}", r.standing);
    }
    refuted(&of("was - 1"), "first");
    refuted(&of("was - 1"), "second");
}

/// The ledger: money moves between two accounts, each balance read when it is written.
fn ledger(guard: &str, second: &str) -> String {
    format!(
        "type AccountId = 1..=4;\ntype Cents = Int where self >= 0;\ntype Account(balance: Cents = 0);\n\
         state accounts: Map[AccountId, Account];\n\
         @why(\"w\") @uses(accounts.write)\npub rule open(id: AccountId, amount: Cents) = {{\n\
           if not (id in accounts) {{ accounts[id] = Account(amount); }} }}\n\
         @why(\"w\") @uses(accounts.write)\n\
         @guard(from in accounts and to in accounts else NoAccount)\n{guard}\n\
         @guard(amount > 0 and accounts[from].balance >= amount else Insufficient)\n\
         pub rule transfer(from: AccountId, to: AccountId, amount: Cents) = {{\n\
           let was = accounts[to].balance;\n\
           accounts[from].balance = accounts[from].balance - amount;\n\
           accounts[to].balance = {second}; }}\n\
         law conserved(t: Trace[transfer]) = t.steps.all(\n\
           it.before.accounts.values.sum(y => y.balance) == it.after.accounts.values.sum(y => y.balance));\n\
         law nobody_owes(t: Trace[open | transfer], a: AccountId) =\n\
           t.states.all(s => a in s.accounts implies s.accounts[a].balance >= 0);"
    )
}

#[test]
fn a_transfer_makes_no_money() {
    let apart = "@guard(from != to else SameAccount)";
    proven(&ledger(apart, "accounts[to].balance + amount"), "conserved");
    proven(&ledger(apart, "accounts[to].balance + amount"), "nobody_owes");
    // To oneself, read again: the first write is seen, and nothing is made. Read before it, it is lost.
    proven(&ledger("", "accounts[to].balance + amount"), "conserved");
    proven(&ledger(apart, "was + amount"), "conserved");
    refuted(&ledger("", "was + amount"), "conserved");
    refuted(&ledger(apart, "accounts[to].balance + amount + 1"), "conserved");
}

/// What a refused call wrote is gone, also what a rule wrote that it called.
#[test]
fn a_refusal_changes_nothing() {
    let of = |reply: &str| {
        format!(
            "state n: Int = 0;\nstate m: Map[Int, Int];\n\
             @why(\"w\") @uses(n.write)\nrule inner(k: Int) = {{ n = n + 1; if k > 3 {{ fail Big; }} }}\n\
             @why(\"w\") @uses(n.write, m.write)\npub rule outer(k: Int) = {{\n\
               m[k] = 1; inner(k); if k < 0 {{ fail Small; }} }}\n\
             law kept(t: Trace[outer]) = t.steps.all(s => s.reply.is({reply}) implies s.before == s.after);"
        )
    };
    proven(&of("Err(_)"), "kept");
    proven(&of("Err(Small)"), "kept");
    refuted(&of("Ok(_)"), "kept");
}

/// What the call was, by its name and its arguments, and what it gave.
#[test]
fn a_law_of_one_call() {
    let of = |traced: &str, law: &str| {
        format!(
            "state n: Int = 0;\n@why(\"w\") @uses(n.write)\npub rule add(by: Int) -> Int = {{ n = n + by; return n; }}\n\
             @why(\"w\") @uses(n.write)\npub rule clear() = {{ n = 0; }}\n\
             law it_is(t: Trace[{traced}]) = t.steps.all(s => {law});"
        )
    };
    let both = "add | clear";
    proven(&of(both, "s.event.is(add(by)) implies s.after.n == s.before.n + by"), "it_is");
    proven(&of(both, "s.event.is(clear()) implies s.after.n == 0"), "it_is");
    refuted(&of(both, "s.after.n == 0"), "it_is");
    refuted(&of(both, "s.event.is(add(by)) implies s.after.n == by"), "it_is");
    proven(&of("add", "s.reply.is(Ok(v)) and v == s.after.n"), "it_is");
    refuted(&of("add", "s.reply.is(Ok(v)) and v == s.before.n"), "it_is");
}

/// A law that fails says no: what it looks up has to be there.
#[test]
fn a_law_without_an_answer() {
    let of = |law: &str| {
        format!(
            "state m: Map[Int, Int] = Map(1 -> 1);\n\
             @why(\"w\") @uses(m.write)\npub rule put(k: Int) = {{ m[k] = 1; }}\n\
             @why(\"w\") @uses(m.write)\n@guard(k != 1 else Kept)\npub rule drop(k: Int) = {{ m.remove(k); }}\n\
             law there(t: Trace[put | drop]) = t.states.all(s => {law});"
        )
    };
    // Every call keeps 1 there, but a trace may start where it is not: this law says nothing there, and rules nothing out.
    let b = refuted(&of("s.m[1] >= 0 or s.m[1] < 0"), "there");
    assert!(b.fails && !b.reached, "{b:?}");
    refuted(&of("s.m[2] >= 0 or s.m[2] < 0"), "there");
    proven(&of("2 in s.m implies (s.m[2] >= 0 or s.m[2] < 0)"), "there");
    // One that says no rules it out.
    let one = "law one(t: Trace[put | drop]) = t.states.all(s => 1 in s.m);";
    let (before, law) =
        of("s.m[1] >= 0 or s.m[1] < 0").rsplit_once('\n').map(|(a, b)| (a.to_string(), b.to_string())).unwrap();
    let r = proven(&format!("{before}\n{one}\n{law}"), "there");
    assert!(matches!(&r.standing, Standing::Proven { leans, .. } if *leans == ["m.one"]));
}

/// Each fails where the other one does: together they rule nothing out, though each has an answer where the other holds.
#[test]
fn laws_that_fail_together() {
    let of = |second: &str| {
        format!(
            "state m: Map[Int, Int] = Map(1 -> 1, 2 -> 1);\n\
             @why(\"w\") @uses(m.write)\npub rule put(k: Int) = {{ m[k] = 1; }}\n\
             law first(t: Trace[put]) = t.states.all(s => (if 2 in s.m then s.m[2] else s.m[1]) >= 0 and 2 in s.m);\n\
             law second(t: Trace[put]) = t.states.all(s => {second});"
        )
    };
    refuted(&of("(if 1 in s.m then s.m[1] else s.m[2]) >= 0 and 1 in s.m"), "first");
    refuted(&of("(if 1 in s.m then s.m[1] else s.m[2]) >= 0 and 1 in s.m"), "second");
}

/// A law over values is one claim of all of them.
#[test]
fn a_law_over_values() {
    let of = |law: &str| format!("fn twice(n: Int) -> Int = n * 2;\nlaw even(n: Int, m: 0..=9) = {law};");
    let r = proven(&of("twice(n) mod 2 == 0"), "even");
    assert!(matches!(r.standing, Standing::Proven { by: By::Values, .. }));
    proven(&of("twice(m) <= 18"), "even");
    let b = refuted(&of("twice(m) < 18"), "even");
    assert!(b.with.contains(&("m".into(), "9".into())), "{b:?}");
    refuted(&of("twice(n) >= n"), "even");
}

/// A rule that never comes to an end makes no step, and of no step everything holds: that is nothing shown.
#[test]
fn a_rule_that_never_ends() {
    let text = "state n: Int = 0;\n@why(\"w\") @uses(n.write)\npub rule on() = { while n * 0 == 0 { n = 0; } n = 1; }\n\
                law still(t: Trace[on]) = t.steps.all(it.after.n == 5);";
    open(text, "still");
}

/// A loop writes whatever its type allows, as far as anybody looks: it is said which rule is open, and where.
#[test]
fn what_is_open_is_said() {
    let text = "state n: Int = 0;\nstate xs: List[Int];\n\
                @why(\"w\") @uses(n.write)\n@guard(n < 5 else Full)\n\
                pub rule sweep() = { for x in xs { n = n.max(0); } }\n\
                @why(\"w\") @uses(xs.write)\npub rule put(x: Int) = { xs.push(x); }\n\
                law up(t: Trace[sweep | put]) = t.states.all(s => s.n >= 0);";
    let (_, open) = open(text, "up");
    assert_eq!(open.len(), 1, "{open:?}");
    assert_eq!(open[0].at, Where::Step("m.sweep".into()));
    assert_eq!(open[0].ways, ["it gives a value"]);
}

/// Not proven, every trace of up to so many steps run.
fn bounded(text: &str, name: &str) -> Bound {
    match of(text, name).standing {
        Standing::Bounded { bound, .. } => bound,
        other => panic!("{other:?}: {text}"),
    }
}

/// A light that a loop moves on: nothing about it is proven, and all of it can be run.
fn light(at: &str, law: &str) -> String {
    format!(
        "type Color = Red | Green | Amber;\nstate color: Color = Red;\nstate jams: List[Int];\n\
         fn after(c: Color) -> Color = match c {{ Red => Green; Green => {at}; Amber => Red; }}\n\
         @why(\"w\") @uses(color.write)\n\
         pub rule next(by: 1..=2) = {{ for _ in 0..<by {{ color = after(color); }} }}\n\
         law it_is({law};"
    )
}

/// The count is of what was run: three colors, each a start, and as many values of the law's parameters as there are.
#[test]
fn every_trace_of_a_small_world() {
    let b = bounded(&light("Amber", "t: Trace[next]) = t.steps.all(it.before != it.after)"), "it_is");
    // The second step comes to no world that was not a start.
    assert_eq!((b.values, b.closed, b.to_string().as_str()), (3, true, "bounded(1 step, 3 values)"));
    let two = "t: Trace[next], n: 0..=3) = t.steps.all(it.before != it.after or n > 9)";
    assert_eq!(bounded(&light("Amber", two), "it_is").values, 12);
    // Of the trace as a whole: no two are one.
    let whole = "t: Trace[next]) = t.steps.filter(it.after.color == Red).size <= 1 or t.steps.size >= 2";
    let b = bounded(&light("Amber", whole), "it_is");
    assert!(b.steps > 2 && b.values == 3, "{b}");
}

/// What is false after two calls is found, and shown from its start.
#[test]
fn a_trace_that_nobody_drew() {
    let b = refuted(&light("Amber", "t: Trace[next]) = t.steps.filter(it.after.color == Red).size < 2"), "it_is");
    assert_eq!(b.calls.len(), 3, "{b:?}");
    refuted(&light("Green", "t: Trace[next]) = t.steps.all(it.before != it.after)"), "it_is");
}

/// What nobody can list is not covered, and then nothing is said of a bound: a number without an end, a list, a clock.
#[test]
fn a_space_that_is_not_covered() {
    let of = |state: &str, arg: &str, uses: &str, more: &str| {
        let text = format!(
            "state n: {state} = 0;\nstate xs: List[Int];\n@why(\"w\") @uses(n.write{uses})\n\
             pub rule twice(k: {arg}) = {{ for _ in 0..<2 {{ n = (n + k) mod 4; }} {more} }}\n\
             law even(t: Trace[twice]) = t.steps.all(it.before.n mod 2 == it.after.n mod 2);"
        );
        level(&text, "even")
    };
    assert_eq!(of("0..=3", "0..=1", "", ""), "bounded");
    assert_eq!(of("Int", "0..=1", "", ""), "unknown");
    assert_eq!(of("0..=3", "Int", "", ""), "unknown");
    // The list decides, and has no end.
    assert_eq!(of("0..=3", "0..=1", "", "if xs.size > 9 { n = n.max(0); }"), "unknown");
    assert_eq!(of("0..=3", "0..=1", ", clock.read", "let t = now(); if t < t { n = 0; }"), "unknown");
}

fn level(text: &str, name: &str) -> &'static str {
    of(text, name).standing.as_str()
}

/// What a sum or a count says of the members: that there is one, or that there is another.
#[test]
fn a_sum_and_its_members() {
    let of = |law: &str| format!("law it_is(m: Map[Int, Int], a: Int, b: Int) = {law};");
    proven(&of("m.values.sum() > 0 implies m.values.any(it > 0)"), "it_is");
    refuted(&of("m.values.sum() > 0 implies m.values.any(it > 1)"), "it_is");
    proven(&of("m.values.all(it >= 0) implies m.values.sum() >= 0"), "it_is");
    refuted(&of("m.values.any(it >= 0) implies m.values.sum() >= 0"), "it_is");
    proven(&of("m.size >= 2 implies m.keys.any(it != a)"), "it_is");
    refuted(&of("m.size >= 1 implies m.keys.any(it != a)"), "it_is");
    // Two counts of one map: equal when what they ask is, at most the other when it asks for more.
    let count = |of: &str| format!("m.keys.filter(it > {of}).size");
    let (first, second) = (count("a"), count("b"));
    proven(&of(&format!("a == b implies {first} == {second}")), "it_is");
    proven(&of(&format!("a <= b implies {first} >= {second}")), "it_is");
    refuted(&of(&format!("a <= b implies {first} <= {second}")), "it_is");
}

/// A write to one key changes a sum by the difference, also of what is counted by a parameter; a write to a key that is
/// there is no new member.
#[test]
fn a_write_changes_a_sum_by_the_difference() {
    let of = |guard: &str, most: u32| {
        format!(
            "type Seat(room: Int, taken: Bool);\nstate seats: Map[Int, Seat];\n\
             @why(\"w\") @uses(seats.write)\n@guard(seats.values.filter(it.room == room).size {guard} else Full)\n\
             pub rule add(no: Int, room: Int) = {{ seats[no] = Seat(room, taken: false); }}\n\
             @why(\"w\") @uses(seats.write)\npub rule leave(no: Int) = {{ seats.remove(no); }}\n\
             law few(t: Trace[add | leave], room: Int) =\n\
               t.states.all(s => s.seats.values.filter(it.room == room).size <= {most});"
        )
    };
    proven(&of("< 3", 3), "few");
    assert_ne!(level(&of("<= 3", 3), "few"), "proven");
    refuted(&of("< 3", 0), "few");
}

/// A state that `add` moves, by what `by` gives; `law` is asked of its calls.
fn moved(by: &str, rest: &str) -> String {
    format!(
        "state n: Int = 0;\n\
         {by}\n\
         @why(\"w\") @uses(n.write)\n\
         rule add(k: 0..=3) = {{ n = n + by(k); }}\n\
         law never_less(t: Trace[add]) = t.steps.all(s => s.after.n >= s.before.n);\n{rest}"
    )
}

/// A run that is stopped is no step, so nothing that is said of steps is said of it. Each law here follows of every call
/// that ends, whatever the piece in question gives.
#[test]
fn a_call_that_makes_no_step() {
    proven(&moved("fn by(k: Int) -> Int = if k < 3 then k else 7;", ""), "never_less");
    for (by, says) in [
        ("fn by(k: Int) -> Int = if k < 3 then k else ?later;", "can come to a `?hole` or a `foreign` body"),
        (
            "fn lib(k: Int) -> Int = foreign c \"lib#f\"; @post(result >= 0)\nfn by(k: Int) -> Int = if k < 3 then k else lib(k);",
            "can come to a `?hole` or a `foreign` body",
        ),
        (
            "@pre(k < 3)\nfn by(k: Int) -> Int = k;",
            "one of `m.add` may be stopped: in `m.add` it is not proven that the `@pre` of what it calls holds (m.slg:5:32)",
        ),
        (
            "@post(result < 3)\nfn by(k: Int) -> Int = k;",
            "one of `m.add` may be stopped: in `m.by` it is not proven that its `@post` holds (m.slg:2:7)",
        ),
        (
            "@post(result < 3)\npub fn by(k: Int) -> Int = k;",
            "in `m.by` it is not proven that its `@post` holds (m.slg:2:7): by(3) breaks it",
        ),
        (
            "fn by(k: Int) -> Int = { while k == 3 { } return k; }",
            "nothing shows that each call of `m.add` ends: `m.by` calls itself or has a `while`",
        ),
        (
            "fn by(k: Int) -> Int = if k == 3 and by(k) == 0 then k else 1;",
            "nothing shows that each call of `m.add` ends: `m.by` calls itself or has a `while`",
        ),
    ] {
        let r = of(&moved(by, ""), "never_less");
        let Standing::Unknown { lack, .. } = &r.standing else { panic!("{:?}: {by}", r.standing) };
        assert!(lack.why.contains(says), "{lack:?}: {by}");
        assert!(!lack.helps.is_empty(), "{lack:?}: {by}");
    }
}

/// A law that is never answered rules out no start, so nothing leans on it.
#[test]
fn a_law_with_a_hole_in_it() {
    let with = |body: &str| {
        moved(
            "fn by(k: Int) -> Int = k;",
            &format!(
                "fn fine(k: Int) -> Bool = {body};\n\
             law fine_everywhere(t: Trace[add]) = t.states.all(s => fine(s.n));\n\
             law not_below(t: Trace[add]) = t.states.all(s => s.n >= -5);"
            ),
        )
    };
    proven(&with("k >= 0"), "fine_everywhere");
    proven(&with("k >= 0"), "not_below");
    let (_, places) = open(&with("?fine"), "fine_everywhere");
    assert!(places.iter().all(|o| o.why.contains("`fine`, which comes to a `?hole`")), "{places:?}");
    assert!(!matches!(of(&with("?fine"), "not_below").standing, Standing::Unknown { .. }), "it needs no other law");
}

/// The same in a world that is small enough to look at all of it.
#[test]
fn a_small_world_with_a_call_that_makes_no_step() {
    let small = |by: &str, law: &str| {
        format!(
            "state n: 0..=2 = 0;\n{by}\n@why(\"w\") @uses(n.write)\nrule turn(k: 0..=2) = {{ n = by(k); }}\n\
             law of_all(t: Trace[turn]) = {law};"
        )
    };
    let few = "t.steps.filter(s => s.after.n > 2).size == 0";
    let whole = "fn by(k: 0..=2) -> 0..=2 = k;";
    assert!(matches!(of(&small(whole, few), "of_all").standing, Standing::Bounded { .. }));
    for by in ["fn by(k: 0..=2) -> 0..=2 = if k == 2 then ?later else k;", "@pre(k < 2)\nfn by(k: 0..=2) -> 0..=2 = k;"]
    {
        open(&small(by, few), "of_all");
    }
    // In a trace of calls no time passes; in the program it does.
    open(&small(whole, "t.steps.filter(s => s.at > 0s).size == 0"), "of_all");
}

/// A step is made at the time of the clock.
#[test]
fn the_time_of_a_step() {
    let late = |hour: &str| {
        format!(
            "state n: 0..=2 = 0;\n@why(\"w\") @uses(n.write)\nrule turn(k: 0..=2) = {{ n = k; }}\n\
             @given(clock.at(9h))\nlaw of_all(t: Trace[turn]) = t.steps.all(s => s.at >= {hour});"
        )
    };
    open(&late("9h"), "of_all");
}

/// Between two calls a device changes what can be read, and no rule says so.
#[test]
fn a_device_beside_the_calls() {
    let read = "use kernel;\n@mmio(4096)\nlayout Dev(status: u32);\n@why(\"w\") @uses(Dev.read)\n\
                rule look() = machine { Dev.status.read(); }\n\
                law still(t: Trace[look]) = t.steps.all(s => s.before == s.after);";
    let (why, _) = open(read, "still");
    assert!(why.contains("a device"), "{why}");
}

/// A call that comes again gives the first reply and moves nothing, so it is a step of its own kind.
#[test]
fn a_call_that_comes_again() {
    let paid = |again: &str, law: &str| {
        format!(
            "state n: 0..=99 = 0;\nstate most: 0..=99 = 0;\n@why(\"w\")\n{again}@uses(n.write, most.write)\n\
             @guard(n < 99 else Full)\n@post(result == n)\n\
             rule add(key: Int, by: 0..=9) -> Int = {{ n = (n + by).min(99); most = most.max(n); return n; }}\n\
             law of_all(t: Trace[add]) = {law};"
        )
    };
    let below = "t.states.all(s => s.n <= s.most)";
    proven(&paid("", below), "of_all");
    proven(&paid("@idempotent(key)\n", below), "of_all");
    // True of a rule that does its work each time.
    let moves = "t.steps.all(s => s.reply.is(Ok(_)) implies s.before.n < 99)";
    proven(&paid("", moves), "of_all");
    let r = of(&paid("@idempotent(key)\n", moves), "of_all");
    assert!(!matches!(r.standing, Standing::Proven { .. } | Standing::Bounded { .. }), "{:?}", r.standing);
}

/// What a timer starts is a step too.
#[test]
fn a_rule_that_a_tick_starts() {
    let clock = |by: &str| {
        format!(
            "state n: Int = 0;\nstate m: Int = 0;\n@why(\"w\") @uses(n.write)\nrule up() = {{ n = n + 1; }}\n\
             @why(\"w\") @on(tick(1Hz)) @uses(m.write)\nrule beat() = {{ m = {by}; }}\n\
             law ordered(t: Trace[up | beat]) = t.states.all(s => s.m <= s.n);"
        )
    };
    let r = proven(&clock("n"), "ordered");
    assert_eq!(r.rules, ["m.up", "m.beat"]);
    assert!(refuted(&clock("n + 1"), "ordered").reached);
}

/// A rule that the law does not trace may build a start, from the first world on. That it breaks the law in a world that
/// nobody comes to is no trace.
#[test]
fn a_step_that_no_trace_has() {
    let shop = |first: i32| {
        format!(
            "state n: 0..=9 = 0;\nstate extra: 0..=9 = {first};\n@why(\"w\") @uses(n.write)\nrule none() = {{ n = 0; }}\n\
             @why(\"w\") @uses(n.write)\npub rule fill() = {{ n = extra; }}\n\
             law few(t: Trace[none]) = t.states.all(s => s.n <= 1);"
        )
    };
    let r = of(&shop(0), "few");
    assert!(!matches!(r.standing, Standing::Refuted(_)), "{:?}", r.standing);
    let b = refuted(&shop(5), "few");
    assert!(b.reached, "{b:?}");
}

/// What breaks its promise while it builds a start is no start, and `test` is red there.
#[test]
fn a_start_that_a_broken_promise_ends() {
    let lamp = |least: u32| {
        format!(
            "state on: Bool = false;\nstate n: 0..=3 = 0;\n@pre(k >= {least})\nfn some(k: 0..=3) -> 0..=3 = k;\n\
             @why(\"w\") @uses(on.write)\nrule turn() = {{ on = not on; }}\n\
             @why(\"w\") @uses(n.write)\npub rule set(k: 0..=3) = {{ n = some(k); }}\n\
             law small(t: Trace[turn]) = t.steps.filter(s => s.after.on == s.before.on).size == 0;"
        )
    };
    assert!(matches!(of(&lamp(0), "small").standing, Standing::Bounded { .. }));
    let (why, _) = open(&lamp(1), "small");
    assert!(why.contains("in `m.set` it is not proven that the `@pre` of what it calls holds"), "{why}");
}

/// No answer depends on what else is asked, so a law with many beside it is as easy as it is alone. The last one takes more
/// steps than a question has, and says how to give it more.
#[test]
fn a_law_beside_others() {
    let with = |steps: u32| reports_with(include_str!("ledger.slg"), Options { steps, ..Options::default() });
    let shown = |r: &&LawReport| matches!(r.standing, Standing::Proven { .. });
    let names = |all: &[LawReport]| all.iter().filter(shown).map(|r| r.name.clone()).collect::<Vec<_>>();
    let four = ["m.conserved", "m.history_explains", "m.opened_is_written_down", "m.history_is_of_open_accounts"];
    assert_eq!(names(&with(8_000)), four);
    let few = with(4_000);
    assert_eq!(names(&few), [four[0], four[2], four[3]]);
    let Standing::Unknown { open, .. } = &few[1].standing else { panic!("{:?}", few[1].standing) };
    assert!(open.iter().all(|o| o.why.contains("`--budget 8000`")), "{open:?}");
}

/// The hint is a budget that is twice as large. Where no number is, there is none; and the law has more cases inside each
/// other than any budget looks into.
#[test]
fn a_hint_never_names_a_budget_that_is_not_twice_as_large() {
    let cases: Vec<String> = (1..=62).map(|i| format!("(n > {i} or n < -{i})")).collect();
    let text = format!("law p(n: Int, t: Text) = ({}) implies t.size != 77777;", cases.join(" and "));
    let why = |steps: u32| {
        let r = reports_with(&text, Options { steps, runs: 5, ..Options::default() }).remove(0);
        let Standing::Unknown { lack, .. } = r.standing else { panic!("{:?}", r.standing) };
        assert!(lack.why.starts_with("the search ended before an answer"), "{lack:?}");
        lack.why
    };
    assert!(why(4_000).ends_with("; `--budget 8000` gives twice as many"));
    assert!(why(u32::MAX / 2).ends_with("; `--budget 4294967294` gives twice as many"));
    for steps in [u32::MAX / 2 + 1, u32::MAX] {
        assert!(!why(steps).contains("--budget"), "{}", why(steps));
    }
}

/// Of a law over a trace as a whole every step counts, from the start on and in its order.
#[test]
fn every_step_of_a_long_trace() {
    let lock = |last: &str| {
        format!(
            "state on: Bool = false;\n@why(\"w\") @uses(on.write)\nrule turn(to: Bool) = {{ on = to; }}\n\
             law never(t: Trace[turn]) =\n  t.steps.filter(s => s.after.on).size < 3\n  \
             or t.steps.filter(s => s.before.on and not s.after.on).size < {last};"
        )
    };
    let b = refuted(&lock("2"), "never");
    let on = |c: &&String| *c == "turn(true)";
    assert_eq!(b.calls.iter().filter(on).count(), 3, "{b:?}");
    assert_eq!(b.calls.len(), 5, "{b:?}");
}

/// A law speaks of the rules it traces, and what is shown of it says nothing of what else writes the state it asks about.
#[test]
fn a_law_names_what_it_leaves_out() {
    let of = |rest: &str, law: &str| {
        let text = format!(
            "type Life = Open | Expired;\ntype Invite(status: Life);\n\
             state n: 0..=9 = 0;\nstate invites: Map[Int, Invite] = Map(1 -> Invite(Open));\nstate k: Int = 0;\n\
             @uses(k.write)\npub rule a(x: Int) = {{ k = x; }}\n{rest}\nlaw l(t: Trace[a]) = {law};"
        );
        let r = proven(&text, "l");
        r.beside.into_iter().map(|b| (b.name, b.writes)).collect::<Vec<_>>()
    };
    let states = "t.states.all(s => s.n == 0)";
    let steps = "t.steps.all(it.after.n == it.before.n)";
    let writes = |name: &str, state: &str| vec![(name.to_string(), vec![state.to_string()])];
    let timer = "@on(every(1h))\n@uses(n.write)\nrule tick() = { n = 7; }";
    assert_eq!(of(timer, states), writes("m.tick", "n"));
    assert_eq!(of(timer, steps), writes("m.tick", "n"));
    // A caller may have called it before the trace, so an induction goes over it; what is asked of steps does not.
    let other = "@uses(n.write)\npub rule again() = { n = 0; }";
    assert_eq!(of(other, states), []);
    assert_eq!(of(other, steps), writes("m.again", "n"));
    let foreign = "fn ext(x: Int) -> Int = foreign c \"ext\";\n\
                   @uses(n.write)\npub rule far() = { n = if ext(1) > 0 then 1 else 0; }";
    assert_eq!(of(foreign, states), writes("m.far", "n"));
    let deadline = "@edge(Open -> Expired, after: 7d)\nflow InviteLife(at: Invite.status);";
    let open = "t.states.all(s => s.invites.values.all(it.status == Open))";
    assert_eq!(of(deadline, open), writes("m.InviteLife", "invites"));
    // Nothing that the law asks about.
    assert_eq!(of(timer, open), []);
}

/// The deadline of a flow moves what a law reads, and no rule does. In a trace without time the law never sees it, so it
/// says nothing of where the traces of another start.
#[test]
fn a_law_that_a_deadline_breaks_rules_out_no_start() {
    let text = |edge: &str| {
        format!(
            "type Life = Open | Expired;\ntype Invite(status: Life);\n@edge(Open -> Expired, {edge})\n\
             flow InviteLife(at: Invite.status);\nstate invites: Map[Int, Invite] = Map(1 -> Invite(Open));\n\
             rule expire() = {{ }}\n\
             @uses(invites.read)\nrule gone() -> Bool = {{ return invites.values.any(it.status == Expired); }}\n\
             law open(t: Trace[gone]) = t.states.all(w => w.invites.values.all(it.status == Open));\n\
             law never(t: Trace[gone]) = t.steps.all(it.reply.is(Ok(false)));"
        )
    };
    let r = self::of(&text("after: 7d"), "never");
    assert!(!matches!(r.standing, Standing::Proven { .. }), "{:?}", r.standing);
    let r = self::of(&text("via: expire"), "never");
    assert!(matches!(&r.standing, Standing::Proven { leans, .. } if leans == &["m.open"]), "{:?}", r.standing);
}

/// A law that asks of states and of steps, in a world that nobody comes to: false of the world, true of the step. That is
/// no defect of the terms, nor one of the law beside it.
#[test]
fn a_law_of_states_and_of_steps() {
    let text = "state n: Int = 0;\n@why(\"w\") @uses(n.write)\nrule a(x: 0..=9) = { n = n + x; }\n\
                law pos(t: Trace[a]) = t.states.all(w => w.n >= 0);\n\
                law both(t: Trace[a]) = t.states.all(w => w.n >= 0) and t.steps.all(it.after.n >= it.before.n);\n\
                law no(t: Trace[a]) = t.states.all(w => w.n >= 0) and t.steps.all(it.after.n > it.before.n);";
    proven(text, "pos");
    proven(text, "both");
    refuted(text, "no");
}

/// Two private rules that call only one another, and nobody calls either: whoever comes to use one may call it with
/// anything, as one that calls itself.
#[test]
fn a_ring_of_rules_is_called_by_somebody() {
    let of = |more: &str, most: u32| {
        format!(
            "state n: Int = 0;\n@uses(n.write)\npub rule a(k: 0..=9) = {{ n = k; }}\n{more}\
             @uses(n.write)\nrule c(k: 0..=9) = {{ if k > 0 {{ d(k - 1); }} else {{ n = {most}; }} }}\n\
             @uses(n.write)\nrule d(k: 0..=9) = {{ if k > 0 {{ c(k - 1); }} else {{ n = {most}; }} }}\n\
             law low(t: Trace[a]) = t.states.all(it.n <= 9);\nlaw before(t: Trace[a]) = t.steps.all(it.before.n <= 9);"
        )
    };
    refuted(&of("", 50), "low");
    refuted(&of("", 50), "before");
    // Where another rule calls it, it is asked with that one: here it never comes to the 50.
    let entered = "@uses(n.write)\npub rule enter() = { if n > 9 { c(0); } }\n";
    let r = self::of(&of(entered, 50), "low");
    assert!(!matches!(r.standing, Standing::Refuted(_)), "{:?}", r.standing);
}

/// What is known of the parameter of a law is known where that law is asked, and nowhere else: `other` may lean on a type
/// without a value, and the laws beside it are as false as they were.
#[test]
fn the_parameter_of_another_law_shows_nothing() {
    for none in ["Int where self > 3 and self < 2", "1..<1"] {
        let text = format!(
            "type None2 = {none};\nstate n: Int = 0;\n@uses(n.write)\n\
             pub rule a(key: 0..=999999, lock: 0..=999999) = {{\n\
             if key * 7919 + lock * 104729 == 817098622 {{ n = 50; }} else {{ n = 1; }} }}\n\
             law other(t: Trace[a], x: None2) = t.states.all(it.n <= 9 or x == 1);\n\
             law states(t: Trace[a]) = t.states.all(it.n <= 9);\n\
             law steps(t: Trace[a]) = t.steps.all(it.after.n <= 9);\n\
             law with_its_own(t: Trace[a], y: 0..=3) = t.steps.all(it.after.n <= 9 + y);\n\
             law over_nothing(x: None2) = false;\n\
             pub rule small(x: None2) = {{ }}\nlaw of_no_call(t: Trace[small]) = t.steps.all(it.after.n == 7);"
        );
        for r in reports(&text) {
            assert!(
                matches!(r.standing, Standing::Refuted(_) | Standing::Unknown { .. }),
                "{}: {:?}",
                r.name,
                r.standing
            );
        }
    }
}

/// A law has branches of its own. Of one that no draw meets the search says what does, and a run is held against it.
#[test]
fn a_run_comes_to_each_branch_of_a_law() {
    let missed = |text: &str, name: &str| {
        let l = of(text, name);
        assert!(l.wrong.is_empty(), "{l:?}");
        (l.branches.count() > 0, l.branches.missed().count())
    };
    let values = "law p(n: Int) = if n * 7 + 1000 == 5719691354 then n > 0 else n == n;";
    assert_eq!(missed(values, "p"), (true, 0));
    let states = "state n: Int = 0;\nstate m: Int = 0;\nrule r(k: Int) = { n = k; m = k; }\n\
                  law same(t: Trace[r]) = t.states.all(w => if w.n * 7 + 1000 == 5719691354 then w.m > 0 else w.m == w.n);";
    assert_eq!(missed(states, "same"), (true, 0));
    // The terms do not say which member of a list a run is at; the evaluation of the law does.
    let members = "state xs: List[Int];\nrule r(k: Int) = { xs.push(k); }\n\
                   law each(t: Trace[r]) = t.states.all(w => w.xs.all(x => if x > 5 then x > 4 else x < 6));";
    assert_eq!(missed(members, "each"), (true, 0));
    // The search does not know how a number is written, so none comes there, and that is counted.
    let text = "law p(n: Int) = if \"{n}\" == \"978091\" then n > 0 else n == n;";
    assert_eq!(missed(text, "p"), (true, 1));
}

/// Whoever reads why a law has no proof has not read the prover: it is told in words of the program, with the line, and
/// with what helps or that nothing does.
#[test]
fn a_law_says_what_is_in_its_way_and_what_helps() {
    let nobody = "nobody can prove";
    let status = "type Moment = Time where self >= 0s;\ntype Status = Open | Paid(at: Moment) | Gone;\n\
                  type Order(no: Int, status: Status);\nstate orders: Map[Int, Order];\n";
    let pay = "@uses(orders.write) pub rule put(no: Int) = { orders[no] = Order(no, status: Open); }\n\
               @uses(orders.write) pub rule pay(no: Int) = { orders[no].status = Paid(1s); }\n";
    let n = "state n: Int = 0;\n@uses(n.write) pub rule add(k: 0..=3) = { n = n + k; }\n";
    let kept = "law kept(t: Trace[pay]) = t.steps.all(s => s.after.orders.size >= s.before.orders.size);";
    let shown = "@uses(orders.read) pub rule look() -> Int = orders.size;\n\
                 law shown(t: Trace[look]) = t.steps.all(s => s.after.orders.size == s.before.orders.size);";
    for (text, name, looked, why, helps) in [
        (
            format!(
                "{status}@edge(Open -> Paid, via: pay)\n@edge(Open -> Gone, after: 2d)\nflow Life(at: Order.status);\n{pay}{kept}"
            ),
            "kept",
            false,
            "in its traces something happens that nobody calls: `@edge(Open -> Gone, after: 2d)` of `m.Life` (m.slg:6:1)",
            nobody,
        ),
        (
            format!("{status}@edge(Open -> Paid, via: pay)\nflow Life(at: Order.status);\n{pay}{shown}"),
            "shown",
            true,
            "one of `m.put` may be stopped: in what the compiler makes for the flow `m.Life` (m.slg:5:1) it stays open that \
             the `match` over its states has an arm for each",
            nobody,
        ),
        (
            format!("{n}law a(t: Trace[add]) = t.steps.size < 9;"),
            "a",
            false,
            "it says something of a trace as a whole",
            "`t.states.all(..)`",
        ),
        (
            format!("{n}law a(t: Trace[add], u: Trace[add]) = t.steps.size == u.steps.size;"),
            "a",
            false,
            "it compares two traces",
            nobody,
        ),
        (
            format!("{n}@given(n -> 3)\nlaw a(t: Trace[add]) = t.states.all(it.n >= 3);"),
            "a",
            false,
            "its traces start from its `@given`",
            "without the `@given` it is looked into",
        ),
        (
            format!(
                "{n}law a(t: Trace[add], xs: List[Int]) = t.states.all(s => xs.fold(0, (sum, x) => sum + x) == s.n - s.n + xs.sum());"
            ),
            "a",
            true,
            "it does not follow that every step keeps it",
            nobody,
        ),
    ] {
        let r = of(&text, name);
        let (Standing::Unknown { lack, .. } | Standing::Bounded { lack, .. }) = &r.standing else {
            panic!("{:?}: {text}", r.standing)
        };
        assert!(lack.why.contains(why) && lack.helps.contains(helps) && r.looked == looked, "{lack:?}: {text}");
    }
}

/// `held on 0 runs` alone says neither where the runs are nor what would make one.
#[test]
fn a_law_that_no_run_came_to_says_how_there_would_be_one() {
    let text = "state n: 0..=40 = 0;\n@pre(k > 0)\nrule down(k: 0..=3) = { n = (n + 1).min(40); down(k - 1); }\n\
                law low(t: Trace[down]) = t.states.all(s => s.n >= 0);";
    let r = of(text, "low");
    let Standing::Unknown { lack, .. } = &r.standing else { panic!("{:?}", r.standing) };
    assert!(r.looked && r.held == 0, "{r:?}");
    assert_eq!(lack.why, "proved, but no drawn run came to try it on");
    assert!(lack.helps.starts_with("`--runs 1000` draws more"), "{lack:?}");
}
