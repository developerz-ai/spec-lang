//! One program in each way that the language has to write it gets one answer. It is there: it is taken away, somebody is told;
//! it is not: the task ends. Told behind that, nobody is told when the call fails, for the next try finds nothing and ends.

#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_check::check;
use spec_lang_ir::load_sources;

const WORLD: &str = r#"
use http;

const SHOP: Url = url"https://shop.example/told";

type Order(cents: Int);

state orders: Map[Int, Order];

rule clear(n: Int) = { orders.remove(n); }

rule put(n: Int) = { orders[n] = Order(cents: 5); }

fn is_there(n: Int) -> Bool = n in orders;

fn tells(n: Int) -> Map[Text, Text] = Map("Idempotency-Key" -> "told-{n}");
"#;

/// `STEP` stands for what is done where it is there, `END` for how the task ends where it is not, and `REST` for what is done
/// behind a choice of which one arm holds the first step.
const WAYS: &[&str] = &[
    // An `if`, by either arm.
    "if not (n in orders) { END } STEP",
    "if not orders.get(n).is(Some(_)) { END } STEP",
    "if not (n in orders) { END } else { FIRST } REST",
    "if n in orders { FIRST } else { END } REST",
    "if n in orders { STEP }",
    "if n in orders { STEP } else { END }",
    "if not (n in orders) {} else { STEP }",
    "if not is_there(n) { END } STEP",
    "if is_there(n) { FIRST } else { END } REST",
    "if orders.get(n) == none { END } STEP",
    "if orders.get(n) != none { FIRST } else { END } REST",
    "if n in orders and n > 0 { FIRST } else { END } REST",
    "if not (n in orders) or n < 0 { END } STEP",
    "if n < 0 { END } else if n in orders { FIRST } else { END } REST",
    "if not (n in orders) { END } else if n > 0 { FIRST } REST",
    // One in another.
    "if n > 0 { if not (n in orders) { END } } STEP",
    "if n in orders { if n > 0 { FIRST } else { END } } else { END } REST",
    "for one in [n] { if not (one in orders) { END } } STEP",
    "for one in [n] { if one in orders { FIRST } else { END } } REST",
    "for one in [n] { match orders.get(one) { Some(_) => { FIRST } none => { END } } } REST",
    // By a name.
    "let is_here = n in orders; if not is_here { END } STEP",
    "let is_here = n in orders; if is_here { FIRST } else { END } REST",
    "let was = orders.get(n); if was == none { END } STEP",
    "let was = orders.get(n); if was != none { FIRST } else { END } REST",
    // A `match`, in either order.
    "match orders.get(n) { Some(_) => { FIRST } none => { END } } REST",
    "match orders.get(n) { none => { END } Some(_) => { FIRST } } REST",
    "match orders.get(n) { none => { END } Some(_) => {} } STEP",
    "match orders.get(n) { Some(_) => { STEP } none => {} }",
    "match orders.get(n) { Some(_) => { FIRST } _ => { END } } REST",
    "match n in orders { true => { FIRST } false => { END } } REST",
    "let was = orders.get(n); match was { Some(_) => { FIRST } none => { END } } REST",
    // A value, which ends in a failure alone.
    "let _ = if n in orders then 1 else fail Gone; STEP",
    "let _ = orders[n] else fail Gone; STEP",
    "let _ = orders.get(n) else fail Gone; STEP",
    "let _ = match orders.get(n) { Some(was) => was; none => fail Gone; } STEP",
];

/// The same by a detour, where the check does not see that one is there: a step that puts another in its place is refused.
const WAYS_ROUND: &[&str] = &[
    "if orders.keys.any(k => k == n) { FIRST } else { END } REST",
    "if not (n in orders) { if n > 0 { END } } STEP",
    "var is_gone = false; if not (n in orders) { is_gone = true; } if is_gone { END } STEP",
    "var is_here = false; if n in orders { is_here = true; } if is_here { FIRST } else { END } REST",
    "match (n in orders, n > 0) { (true, _) => { FIRST } _ => { END } } REST",
];

/// The same where the step is done because it is not there.
const WAYS_WITHOUT: &[&str] = &[
    "if n in orders { END } STEP",
    "if n in orders { END } else { FIRST } REST",
    "if not (n in orders) { FIRST } else { END } REST",
    "if not (n in orders) { STEP }",
    "if n in orders or n < 0 { END } STEP",
    "if not (n in orders) and n > 0 { FIRST } else { END } REST",
    "if is_there(n) { END } else { FIRST } REST",
    "if orders.get(n) != none { END } STEP",
    "if orders.get(n) == none { FIRST } else { END } REST",
    "if orders.get(n).is(Some(_)) { END } STEP",
    "let is_here = n in orders; if is_here { END } STEP",
    "match orders.get(n) { Some(_) => { END } none => { FIRST } } REST",
    "match orders.get(n) { Some(_) => { END } _ => { FIRST } } REST",
    "match n in orders { false => { FIRST } true => { END } } REST",
];

/// The same where what stands there decides too, so another one in its place may end the next try.
const WAYS_BY_FIELD: &[&str] = &[
    "if n in orders and orders[n].cents > 5 { FIRST } else { END } REST",
    "if not (n in orders and orders[n].cents > 5) { END } STEP",
    "if not (n in orders) or orders[n].cents == 5 { END } STEP",
    "match orders.get(n) { Some(Order(cents: 5)) => { END } Some(_) => { FIRST } none => { END } } REST",
    "match orders.get(n) { Some(was) => { if was.cents == 5 { END } FIRST } none => { END } } REST",
];

/// Whether the check refuses the task with this body.
fn is_refused(body: &str) -> bool {
    let text = format!("{WORLD}\n@retry(5, on: Unreachable)\ntask settle(n: Int) = {{ {body} }}\n");
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), text)]);
    match check(loaded.unwrap_or_else(|f| panic!("{}", f.render()))) {
        Ok(_) => false,
        Err(e) => {
            let others: Vec<_> = e.errors.iter().filter(|x| x.code != "E-OPEN").map(|x| &x.message).collect();
            assert!(others.is_empty(), "{body}: {others:?}");
            true
        }
    }
}

/// Those of `ways` whose answer is not `wanted`, where `first` and then `rest` are done.
fn others(ways: &[&str], first: &str, rest: &str, wanted: bool) -> Vec<String> {
    let bodies = ways.iter().flat_map(|way| {
        let of = |end: &str| {
            way.replace("STEP", &format!("{first} {rest}"))
                .replace("FIRST", first)
                .replace("REST", rest)
                .replace("END", end)
        };
        [of("return;"), of("fail Gone;")]
    });
    bodies.filter(|body| is_refused(body) != wanted).collect()
}

const CLEAR: &str = "clear(n);";
const PUT: &str = "put(n);";
const TELL: &str = r#"http.call(SHOP, body: "gone {n}", headers: tells(n));"#;

#[test]
fn taken_away_and_then_told_is_refused_in_each_way() {
    let quiet = [others(WAYS, CLEAR, TELL, true), others(WAYS_ROUND, CLEAR, TELL, true)].concat();
    assert!(quiet.is_empty(), "{quiet:#?}");
}

#[test]
fn told_and_then_taken_away_is_right_in_each_way() {
    let refused = [others(WAYS, TELL, CLEAR, false), others(WAYS_ROUND, TELL, CLEAR, false)].concat();
    assert!(refused.is_empty(), "{refused:#?}");
}

#[test]
fn another_put_in_its_place_is_right_in_each_way() {
    let refused = others(WAYS, PUT, TELL, false);
    assert!(refused.is_empty(), "{refused:#?}");
    let seen = others(WAYS_ROUND, PUT, TELL, true);
    assert!(seen.is_empty(), "no detour any more: {seen:#?}");
}

#[test]
fn put_there_and_then_told_is_refused_in_each_way() {
    let quiet = [others(WAYS_WITHOUT, PUT, TELL, true), others(WAYS_BY_FIELD, PUT, TELL, true)].concat();
    assert!(quiet.is_empty(), "{quiet:#?}");
}
