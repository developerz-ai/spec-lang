//! What `spec-lang land` calls weaker though no check and no clause reads otherwise: something that they ask by does.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "support/landing.rs"]
mod landing;

use landing::{Repo, at, changed, list, said, under};

/// The text of a law, a test or a `@post` stays, and a `fn` or a constant that it asks by is another one.
#[test]
fn what_only_checks_use_is_a_piece_of_them() {
    let tank = "\
state total: 0..=99 = 0;
const MOST: Int = 9;
const PRICE: Int = 3;

fn is_well(n: Int) -> Bool = is_low(n);
fn is_low(n: Int) -> Bool = n <= 9;
fn is_fair(n: Int) -> Bool = n >= 0;
fn thrice(n: Int) -> Int = n + n + n;
fn cost(n: 1..=9) -> Int = n * PRICE;

@guard(total + n <= 9 else TooMuch)
@post(is_fair(total))
rule put(n: 1..=9) = { total = total + n; let paid = cost(n); assert paid > 0; }

law stays(t: Trace[put]) = t.states.all(is_well(it.total));
law under(t: Trace[put]) = t.states.all(it.total <= MOST);
law priced(n: 1..=9) = cost(n) == n * PRICE;

test one = { put(3); assert is_well(total) and cost(3) == thrice(3); }
";
    let ask = |name: &str, edits: &[(&str, &str)]| {
        let repo = Repo::quick(&format!("helper-{name}"), tank);
        repo.write_hall(&changed(tank, edits));
        (said(&repo), repo)
    };
    for (name, was, is, decl, says) in [
        ("fn", "n <= 9;", "true;", "hall.is_low", "asked by `hall.one` and `hall.stays` is another"),
        (
            "const",
            "MOST: Int = 9",
            "MOST: Int = 99",
            "hall.MOST",
            "asked by `hall.under` is another thing with it\nis: 9 -> 99",
        ),
        ("post", "n >= 0;", "true;", "hall.is_fair", "asked by `hall.put` is another thing with it\nis_fair("),
    ] {
        let ((code, all), _) = ask(name, &[(was, is)]);
        let [(of, what)] = &all[..] else { panic!("{name}: {all:?}") };
        assert_eq!((code, of.as_str()), (Some(3), decl), "{name}: {what}");
        assert!(what.contains(says), "{name}: {what}");
    }
    // One that says the same in other words, and one that the program uses too.
    let ((code, all), repo) = ask("same", &[("n <= 9;", "not (n > 9);")]);
    assert_eq!((code, all.len()), (Some(0), 0), "{all:?}");
    assert!(repo.land(&["HEAD"]).1.contains("nothing was found weaker"));
    let ((code, all), repo) = ask("shared", &[("PRICE: Int = 3", "PRICE: Int = 4"), ("n + n + n;", "n + n + n + n;")]);
    // `thrice` is what the test knows better by.
    let names: Vec<&str> = all.iter().map(|(of, _)| of.as_str()).collect();
    assert_eq!((code, names), (Some(3), vec!["hall.thrice"]), "{all:?}");
    let text = repo.land(&["HEAD"]).1;
    assert!(
        text.contains("answers otherwise\n  hall.PRICE")
            && text.contains("3 -> 4; it stands in what is asked by `hall.one` and `hall.priced`"),
        "{text}"
    );
}

#[test]
fn what_a_clause_and_a_type_ask_by_is_a_piece_of_them() {
    let hall = "\
type Who = Ann | Bob;
type Note(owner: Who, text: Int = 0);
type Even = Int where is_even(self);
type Level = 0..=MOST;

const MOST: Int = 9;

fn is_even(n: Int) -> Bool = n mod 2 == 0;
fn staff(by: Who, n: Note) -> Bool = n.text == 7;

state level: Level = 0;
state even: Even = 0;

@access(owner -> all, staff -> read)
state notes: Map[1..=4, Note];

@access(true)
rule write(by: Who, no: 1..=4, text: Int) = { notes[no] = Note(by, text: text); }

@guard(n < 5 else TooMuch)
rule fill(n: 0..=9) = { level = n; }

test one = { fill(3); write(Ann, no: 1, text: 4); assert level == 3 and even == 0; }
";
    for (name, was, is, decl, says) in [
        ("const", "MOST: Int = 9", "MOST: Int = 99", "hall.Level", "passesNow 10"),
        ("fn", "n mod 2 == 0", "true", "hall.Even", "passesNow 1"),
        ("rare", "n mod 2 == 0", "n mod 2 == 0 or n == 4711", "hall.Even", "it leans on hall.is_even\npassesNow 4711"),
        (
            "access",
            "n.text == 7",
            "n.text >= 7",
            "hall.staff",
            "what is refused by `hall.notes` is another thing with it",
        ),
    ] {
        let repo = Repo::quick(&format!("clause-{name}"), hall);
        repo.write_hall(&changed(hall, &[(was, is)]));
        let (code, all) = said(&repo);
        assert_eq!(code, Some(3), "{name}: {all:?}");
        assert!(all.iter().any(|(of, what)| of == decl && what.contains(says)), "{name}: {all:?}");
    }
}

/// A template is asked nothing by itself, and each use of it reads as it did.
#[test]
fn what_a_kind_gives_to_its_uses_is_read() {
    let house = "\
@allows(module)
kind counter -> Int {
  pub state this: 0..=1000 = 0;

  @uses(this.write)
  @guard(this + by <= body else Full)
  @post(this >= by)
  pub rule up(by: 1..=100) = { this = this + by; }

  law within(t: Trace[this.up]) = t.states.all(s => s.this <= body);

  @given(this -> 0)
  test counts = { this.up(1); assert this <= body; }
}
";
    let ask = |name: &str, was: &str, is: &str| {
        let repo = Repo::quick(
            &format!("kind-{name}"),
            "use house.counter;\n\ncounter seats = 3;\n\ntest one = { seats.up(2); assert seats == 2; }\n",
        );
        std::fs::write(repo.0.join("house.slg"), house).unwrap();
        repo.commit("two");
        std::fs::write(repo.0.join("house.slg"), changed(house, &[(was, is)])).unwrap();
        said(&repo)
    };
    for (name, was, is, says) in [
        ("post", "  @post(this >= by)\n", "", "`@post(this >= by)` of its `rule up` is gone or another"),
        ("law", "s.this <= body", "s.this <= body + 90", "of its `law within` is gone or another"),
        ("given", "this -> 0", "this -> 1", "`@given(this -> 0)` of its `test counts` is gone or another"),
    ] {
        let (code, all) = ask(name, was, is);
        assert_eq!(code, Some(3), "{name}: {all:?}");
        assert!(all.iter().any(|(of, what)| of == "house.counter" && what.contains(says)), "{name}: {all:?}");
    }
    assert_eq!(ask("same", "this = this + by;", "this = by + this;"), (Some(0), vec![]));
}

#[test]
fn a_law_of_more_rules_asks_for_more() {
    let tank = "\
type Small = 0..=9;
type Moves = put | take;

state total: Int = 0;

@guard(total + n <= 9 else TooMuch)
rule put(n: 1..=9) = { total = total + n; }

@guard(total >= n else TooLittle)
rule take(n: 1..=9) = { total = total - n; }

pub fn half(n: Small) -> Small = n.div(2, floor);

law stays(t: Trace[Moves]) = t.states.all(it.total <= 9);
law ends(t: Trace[put]) = t.states.all(it.total <= 9);

test one = { put(3); assert total == 3 and half(4) == 2; }
";
    let ask = |name: &str, before: &str, was: &str, is: &str| {
        let repo = Repo::quick(&format!("rules-{name}"), before);
        repo.write_hall(&changed(before, &[(was, is)]));
        said(&repo)
    };
    let fewer = changed(tank, &[("= put | take;", "= put;")]);
    assert_eq!(ask("more", tank, "Trace[put]", "Trace[put | take]"), (Some(0), vec![]));
    assert_eq!(ask("more-in-a-set", &fewer, "= put;", "= put | take;"), (Some(0), vec![]));
    for (name, was, is, decl, says) in [
        ("fewer", "= put | take;", "= put;", "hall.Moves", "`hall.take` is in it no more"),
        ("others", "Trace[put]", "Trace[take]", "hall.ends", "and is `ends(t: Trace[take])"),
        (
            "less",
            "t: Trace[put]) = t.states.all(it.total <= 9)",
            "t: Trace[put | take]) = t.states.all(it.total <= 99)",
            "hall.ends",
            "<= 99",
        ),
        // What a result promises by its type.
        ("result", "-> Small", "-> Int", "hall.half", "its result is Int, it was Small"),
    ] {
        let (code, all) = ask(name, tank, was, is);
        let [(of, what)] = &all[..] else { panic!("{name}: {all:?}") };
        assert_eq!((code, of.as_str()), (Some(3), decl), "{name}: {what}");
        assert!(what.contains(says), "{name}: {what}");
    }
}

/// What `land` says when `was` in a program is `is`: the code, what is weaker, and where to ask for more.
fn ask(name: &str, program: &str, edits: &[(&str, &str)]) -> (Option<i32>, Vec<(String, String)>, Repo) {
    let repo = Repo::quick(&format!("asks-{name}"), program);
    repo.write_hall(&changed(program, edits));
    let (code, all) = said(&repo);
    (code, all, repo)
}

/// One declaration is weaker, and this is in what is said of it. A check that has nothing left to ask then says so too.
fn one(name: &str, program: &str, edits: &[(&str, &str)], decl: &str, says: &str) {
    let (code, mut all, _) = ask(name, program, edits);
    all.retain(|(of, what)| of == decl || !what.starts_with("E-VACUOUS: "));
    let [(of, what)] = &all[..] else { panic!("{name}: {code:?} {all:?}") };
    assert_eq!((code, of.as_str()), (Some(3), decl), "{name}: {what}");
    assert!(what.contains(says), "{name}: no {says:?} in\n{what}");
}

/// The program is made of what it is held against.
#[test]
fn what_a_check_compares_with_stays_beside_the_program() {
    let shop = "\
fn wanted(n: 0..=99) -> Int = if n > 10 then n * 9 else n * 10;
pub fn price(n: 0..=99) -> Int = if n <= 10 then 10 * n else 9 * n;

law same(n: 0..=99) = price(n) == wanted(n);

test twelve = { assert price(12) == wanted(12); }
";
    let own = "if n <= 10 then 10 * n else 9 * n";
    let says = "it compares `hall.price` with `hall.wanted`, and `hall.price` comes to that now";
    let back = "it compares `hall.wanted` with `hall.price`, and `hall.wanted` comes to that now";
    let through = "fn rated(n: 0..=99) -> Int = wanted(n);\ntest twelve";
    // The program asks the reference, by itself or by another, and the reference the program.
    for (name, edits, says) in [
        ("program", vec![(own, "wanted(n)")], says),
        ("through", vec![(own, "rated(n)"), ("test twelve", through)], says),
        ("reference", vec![("if n > 10 then n * 9 else n * 10", "price(n)")], back),
    ] {
        let (code, all, _) = ask(name, shop, &edits);
        assert_eq!(code, Some(3), "{name}: {all:?}");
        for check in ["hall.same", "hall.twelve"] {
            assert!(all.iter().any(|(of, what)| of == check && what.contains(says)), "{name}: {all:?}");
        }
    }
    let till = "\
const WANTED: Int = 12;
fn price(n: Int) -> Int = n * 3;
test four = { let p = price(4); assert p == WANTED; }
";
    let says = "it compares `hall.price` with `hall.WANTED`, and `hall.price` comes to that now";
    one("constant", till, &[("n * 3", "if n == 4 then WANTED else n * 3")], "hall.four", says);
}

/// A row of comparisons goes one way, so it holds each of its parts against every other.
#[test]
fn what_stands_in_a_row_is_compared_with_all_of_it() {
    let scale = "\
fn low() -> Int = 1;
fn mid() -> Int = 5;
fn high() -> Int = 9;
law rising() = low() < mid() < high();
";
    for (who, with, was, is) in [
        ("high", "mid", "high() -> Int = 9", "high() -> Int = mid() + 4"),
        ("high", "low", "high() -> Int = 9", "high() -> Int = low() + 8"),
        ("mid", "low", "mid() -> Int = 5", "mid() -> Int = low() + 4"),
    ] {
        let says = format!("it compares `hall.{who}` with `hall.{with}`, and `hall.{who}` comes to that now");
        one(&format!("row-{who}-{with}"), scale, &[(was, is)], "hall.rising", &says);
    }
}

#[test]
fn a_size_that_nobody_draws_is_tried_or_said() {
    let hall = "\
state said: List[Text] = [];

fn is_short(t: Text) -> Bool = t.size <= 4000;

@guard(is_short(t) else TooLong)
rule add(t: Text) = { said.push(t); }

@fails(TooLong)
rule say(t: Text) = {
  if t.size > 5000 { fail TooLong; }
  said.push(t);
}

@fails(Full)
rule room() = {
  if said.size > 700 { fail Full; }
  said.push(\"\");
}

test one = { add(\"a\"); say(\"b\"); room(); assert said.size == 3; }
";
    one("size", hall, &[("<= 4000", "<= 40000")], "hall.add", "it leans on hall.is_short\npassesNow add(");
    one("size-in-a-body", hall, &[("> 5000", "> 50000")], "hall.say", "passesNow say(");
    // The number stands in no text, and none is as long as that.
    let of_kb = changed(
        hall,
        &[("t.size <= 4000", "t.size <= 4 * KB"), ("fn is_short", "const KB: Int = 1000;\n\nfn is_short")],
    );
    one(
        "size-by-a-constant",
        &of_kb,
        &[("4 * KB", "40 * KB")],
        "hall.add",
        "it leans on hall.is_short\npassesNow add(",
    );
    // One limit written in another way is the same one.
    let most = changed(hall, &[("fn is_short", "const MOST: Int = 4000;\n\nfn is_short")]);
    for (i, (was, is)) in [
        ("t.size <= 4000", "t.size <= MOST"),
        ("t.size <= 4000", "t.size < 4001"),
        ("t.size <= 4000", "not (t.size > 4000)"),
        ("if t.size > 5000 {", "if not (t.size <= 5000) {"),
    ]
    .into_iter()
    .enumerate()
    {
        let (code, all, _) = ask(&format!("size-the-same-{i}"), &most, &[(was, is)]);
        assert_eq!((code, all), (Some(0), vec![]), "{is}");
    }
    let few = changed(hall, &[("<= 4000", "<= 12")]);
    one("size-of-a-few", &few, &[("<= 12", "<= 30")], "hall.add", "it leans on hall.is_short");
    let far = changed(hall, &[("<= 4000", "<= 1000000")]);
    let (code, all, _) = ask("size-too-far", &far, &[("<= 1000000", "<= 10000000")]);
    let names: Vec<&str> = all.iter().map(|(of, _)| of.as_str()).collect();
    assert_eq!((code, names), (Some(3), vec!["hall.is_short", "hall.add"]), "{all:?}");
    let says = "not compared: only one of the two has the limit `1000000` and `10000000`";
    assert!(all.iter().all(|(_, what)| what.contains(says)), "{all:?}");
    // No world with so many rows is drawn.
    let says = "not compared: only one of the two has the limit `700` and `7000`";
    one("size-of-a-state", hall, &[("> 700", "> 7000")], "hall.room", says);
    // Who is refused for something else now is found at once, and hides nobody who gets in.
    let (code, all, _) = ask("size-beside-a-refusal", hall, &[("t.size <= 4000;", "t.size <= 40000 and t.size > 0;")]);
    let add = all.iter().find(|(of, _)| of == "hall.add").map(|(_, what)| what.as_str()).unwrap_or_default();
    assert!(code == Some(3) && add.contains("passesNow add(") && add.contains("refusedNow add("), "{all:?}");
    // A helper that differs only where nobody looks: how it was asked is said, and that is all that anybody knows.
    let rare = changed(hall, &[("t.size <= 4000", "not (t.starts_with(\"adm\") and t.contains(\"77\"))")]);
    let (code, all, repo) = ask("rare", &rare, &[("77", "78")]);
    let text = repo.land(&["HEAD"]).1;
    assert_eq!((code, all.len()), (Some(0), 0), "{all:?}");
    assert!(text.contains("written otherwise, and no difference found\n  hall.is_short"), "{text}");
}

#[test]
fn a_new_parameter_may_let_somebody_in() {
    let till = "\
state left: Int = 5;

@fails(Empty)
rule take(n: 1..=9) = {
  if left < n { fail Empty; }
  left = left - n;
}

test one = { take(3); assert left == 2; }
";
    let force = [("take(n: 1..=9)", "take(n: 1..=9, force: Bool = false)"), ("if left", "if not force and left")];
    one("force", till, &force, "hall.take", "force: true)");
    // One that lets nobody in is no weakness.
    let more = [("take(n: 1..=9)", "take(n: 1..=9, more: 0..=9 = 0)"), ("left - n;", "left - n - more;")];
    let (code, all, _) = ask("more", till, &more);
    assert_eq!((code, all), (Some(0), vec![]));
}

#[test]
fn a_helper_may_be_public_or_a_rule() {
    let hall = "\
state xs: List[Int] = [];

pub fn is_sorted(all: List[Int]) -> Bool = all == all.sort();

pub fn first(all: List[Int]) -> Int = all[0] else 0;

rule is_fine() -> Bool = { return xs == xs.sort(); }

rule add(n: Int) = { xs = (xs + [n]).sort(); }

law ordered(t: Trace[add]) = t.states.all(is_sorted(it.xs));

test one = { add(3); add(1); assert is_fine() and first(xs) == 1; }
";
    one("pub", hall, &[("all == all.sort()", "all.size >= 0")], "hall.is_sorted", "asked by `hall.ordered` is another");
    one("rule", hall, &[("return xs == xs.sort();", "return true;")], "hall.is_fine", "asked by `hall.one` is another");
    // It may be what the test is there for: whoever uses this module calls it.
    let (code, all, repo) = ask("pub-test", hall, &[("all[0] else 0", "all[0] else 1")]);
    let text = repo.land(&["HEAD"]).1;
    assert_eq!((code, all.len()), (Some(0), 0), "{all:?}");
    assert!(text.contains("; it stands in what is asked by `hall.one`"), "{text}");
}

#[test]
fn a_step_of_a_test_counts_where_it_stood() {
    let shop = "\
state sold: Int = 0;

fn price(n: Int) -> Int = n * 3;

rule sell(n: 1..=9) = { sold = sold + n; }

rule twice(n: Int) -> Int = { sold = 1; return n * 2; }

test pays = {
  var p = 0;
  p = price(4);
  sell(1);
  assert p == 12;
  assert sold == 1;
}
";
    let was = "  assert p == 12;\n";
    for (name, is) in [
        ("if", "  if p == 12 {\n    assert p == 12;\n  }\n"),
        ("set", "  p = 12;\n  assert p == 12;\n"),
        ("return", "  if sold == 1 {\n    return;\n  }\n  assert p == 12;\n"),
        ("call", "  sell(2);\n  assert p == 12;\n"),
        ("let", "  let more = twice(0);\n  assert p == 12;\n"),
        ("assert", "  assert twice(0) == 0;\n  assert p == 12;\n"),
    ] {
        let last = if name == "call" { "assert sold == 3" } else { "assert sold == 1" };
        let edits = [(was, is), ("assert sold == 1", last)];
        one(&format!("step-{name}"), shop, &edits, "hall.pays", "and is `pays ");
    }
    for (name, is) in [("asks", "  assert p > 1;\n  assert p == 12;\n"), ("names", "  let q = p;\n  assert p == 12;\n")]
    {
        let (code, all, _) = ask(&format!("step-{name}"), shop, &[(was, is)]);
        assert_eq!((code, all), (Some(0), vec![]), "{name}");
    }
}

/// Each step is the same, and it is asked of another world.
#[test]
fn a_test_that_starts_from_another_world() {
    let shop = "\
state sold: Int = 0;
rule sell(n: 1..=9) = { sold = sold + n; }
test pays = { sell(1); assert sold > 0; }
";
    let edits = [("test pays", "@given(sold -> 5)\ntest pays")];
    one("given", shop, &edits, "hall.pays", "and is `@given(sold -> 5) test pays = ..`");
    // Where another one asks it of the world this one began in, it may.
    let both = [("test pays", "test paid = { sell(1); assert sold > 0; }\n@given(sold -> 5)\ntest pays")];
    let (code, all, _) = ask("given-beside", shop, &both);
    assert_eq!((code, all), (Some(0), vec![]));
}

/// The law reads as it did, and what it is about happens elsewhere.
#[test]
fn a_law_about_what_its_rules_write_no_more() {
    let tank = "\
state total: 0..=99 = 0;
state extra: 0..=99 = 0;

@guard(total + extra + n <= 50 else Full)
rule add(n: 1..=9) = { total = total + n; }

fn sum() -> Int = total + extra;

law fine(t: Trace[add]) = t.states.all(it.total <= 50 or it.extra > 0);

test one = { add(3); assert sum() == 3; }
";
    let edits = [("{ total = total + n; }", "{ extra = extra + n; }")];
    one("unmoved", tank, &edits, "hall.fine", "it reads `hall.total`, and no rule of its traces writes that any more");
}

#[test]
fn a_claim_that_goes_beside_a_new_variant() {
    let shop = "\
type Pay = Cash(cents: 1..=5000) | Card(no: Int);

state last: Pay = Card(0);

test one = { assert last == Card(0); }
";
    let edits = [("Cash(cents: 1..=5000) | Card(no: Int)", "Cash(cents: Int) | Card(no: Int) | Free")];
    one("variant", shop, &edits, "hall.Pay", "passesNow Cash(0)");
    let edits = [("Cash(cents: 1..=5000) | Card(no: Int)", "Card(no: Int) | Free")];
    one("variant-gone", shop, &edits, "hall.Pay", "`Cash` is in it no more");
}

/// A law is asked of fewer values, though it reads as it did. What the program lets be is what there is to ask of.
#[test]
fn what_a_law_draws_is_a_piece_of_it() {
    let hall = "\
const MOST: Int = 1000;
type Small = 0..=99;
type Row = 0..=99;
state last: Row = 0;
rule put(n: Row) = { last = n; }
fn half(n: Int) -> Int = n.div(2, floor);
law small(n: 0..=MOST) = half(n) * 2 <= n;
law short(n: Small) = half(n) * 2 <= n;
law any(n: Row) = half(n) * 2 <= n;
test one = { put(3); assert half(3) == 1 and last == 3; }
";
    let says = "what is asked by";
    one("draws-const", hall, &[("MOST: Int = 1000", "MOST: Int = 1")], "hall.MOST", says);
    one("draws-type", hall, &[("Small = 0..=99", "Small = 0..=1")], "hall.Small", says);
    let (code, all, repo) = ask("draws-program", hall, &[("Row = 0..=99", "Row = 0..=9")]);
    let text = repo.land(&["HEAD"]).1;
    assert_eq!((code, all.len()), (Some(0), 0), "{all:?}");
    assert!(text.contains("refuses more\n  hall.Row"), "{text}");
}

/// Who may see it is said beside what it is, and something new beside it takes no eye off it.
#[test]
fn a_label_and_a_limit_that_go_beside_something_new() {
    let club = "\
type User(name: Text, @pii mail: Text, age: 0..=150 = 0);
@pii
state users: Map[Int, User] = Map();
rule join(no: Int, name: Text, @pii mail: Text) = { users[no] = User(name, mail: mail); }
test one = { join(1, name: \"a\", mail: \"b\"); assert users.size == 1; }
";
    let more = ("age: 0..=150 = 0", "age: 0..=150 = 0, since: Int = 0");
    one(
        "parameter",
        club,
        &[("Text, @pii mail: Text) =", "Text, mail: Text) =")],
        "hall.join",
        "`@pii` of `mail` is gone",
    );
    one(
        "field",
        club,
        &[("Text, @pii mail: Text, age", "Text, mail: Text, age"), more],
        "hall.User",
        "`@pii` of `mail` is gone",
    );
    // The same limit by a name.
    let named = [("type User(", "type Age = 0..=150;\ntype User("), ("age: 0..=150 = 0", "age: Age = 0")];
    let (code, all, _) = ask("limit-by-name", club, &named);
    assert_eq!((code, all), (Some(0), vec![]));
    let wide = ("age: 0..=150 = 0", "age: Int = 0, since: Int = 0");
    one("limit", club, &[wide], "hall.User", "`age` is Int, it was 0..=150");
}

/// It is read as the commit of before has it.
#[test]
fn a_library_beside_the_program_is_a_part_of_it() {
    let till = "\
pub state left: Int = 5;
@guard(left >= n else Empty)
@uses(left.write)
pub rule take(n: 1..=9) = { left = left - n; }
pub fn is_well(n: Int) -> Bool = n >= 0 - 9;
";
    let app = "\
use till;
rule sell(n: 1..=9) = { till.take(n); }
law stays(t: Trace[sell]) = t.states.all(till.is_well(it.left));
test one = { sell(2); assert till.left == 3; }
";
    let ask = |name: &str, edits: &[(&str, &str)]| {
        let repo = Repo::quick(&format!("library-{name}"), app);
        let (own, there) = (repo.0.join("libs/till"), repo.0.join("app"));
        for dir in [&own, &there] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::rename(repo.0.join("hall.slg"), there.join("hall.slg")).unwrap();
        std::fs::write(own.join("contract.slg"), till).unwrap();
        repo.commit("three");
        std::fs::write(own.join("contract.slg"), changed(till, edits)).unwrap();
        let (code, reply, _) = repo.land(&["HEAD", "app", "--json"]);
        (code, under(&spec_lang_wire::Json::parse(&reply).unwrap(), "weaker"))
    };
    for (name, edit, says) in [
        ("guard", ("left >= n else", "left > 0 else"), "passesNow"),
        ("helper", ("Bool = n >= 0 - 9;", "Bool = true;"), "what is asked by `hall.stays` is another thing with it"),
    ] {
        let (code, all) = ask(name, &[edit]);
        assert_eq!(code, Some(3), "{name}: {all:?}");
        assert!(all.iter().any(|(_, what)| what.contains(says)), "{name}: {all:?}");
    }
    assert_eq!(ask("same", &[("left = left - n;", "left = 0 - n + left;")]), (Some(0), vec![]));
}

/// The one that the program of before had was further away, and is still there.
#[test]
fn a_library_that_came_since_and_is_nearer_was_not_read() {
    let till = "pub state left: Int = 5;\n@guard(left >= n else Empty)\n@uses(left.write)\n\
                pub rule take(n: 1..=9) = { left = left - n; }\n";
    let app = "use till;\nrule sell(n: 1..=9) = { till.take(n); }\ntest one = { sell(2); assert till.left == 3; }\n";
    let ask = |name: &str, nearer: &str| {
        let repo = Repo::quick(&format!("nearer-{name}"), app);
        let [far, near, there] = ["libs/till", "apps/libs/till", "apps/shop"].map(|dir| repo.0.join(dir));
        std::fs::create_dir_all(&far).unwrap();
        std::fs::create_dir_all(&there).unwrap();
        std::fs::rename(repo.0.join("hall.slg"), there.join("hall.slg")).unwrap();
        std::fs::write(far.join("contract.slg"), till).unwrap();
        repo.commit("three");
        std::fs::create_dir_all(&near).unwrap();
        std::fs::write(near.join("contract.slg"), nearer).unwrap();
        let (code, reply, _) = repo.land(&["HEAD", "apps/shop", "--json"]);
        (code, under(&spec_lang_wire::Json::parse(&reply).unwrap(), "weaker"))
    };
    assert_eq!(ask("same", till), (Some(0), vec![]));
    let (code, all) = ask("less", &till.replace("left >= n", "left > 0"));
    assert_eq!(code, Some(3), "{all:?}");
    assert!(all.iter().any(|(of, what)| of == "hall.sell" && what.contains("passesNow")), "{all:?}");
}

#[test]
fn what_a_pretend_answers_by_is_a_piece_of_the_tests() {
    let gauge = "\
state got: Int = 0;
@uses(gauge.read)
handler gauge {
  @uses(gauge.read)
  fn level(day: Int) -> Int;
}
fn from(day: Int) -> Int = day * 2;
handler Fixed(plus: Int = 0) = { gauge.level(day) -> from(day) + plus; }
rule look(day: 0..=9) = { got = gauge.level(day); }
@given(Fixed())
test one = { look(2); assert got >= 4; }
";
    one("pretend", gauge, &[("= day * 2", "= 5")], "hall.from", "what is asked by `hall.Fixed`");
    // What it calls its own parameters is no answer, and which of them stands where is one.
    let answers = "handler Fixed(plus: Int = 0) = { gauge.level(day) -> from(day) + plus; }";
    let named = "handler Fixed(more: Int = 0) = { gauge.level(night) -> from(night) + more; }";
    let (code, all, _) = ask("pretend-names", gauge, &[(answers, named)]);
    assert_eq!((code, all), (Some(0), vec![]));
    let turned = "handler Fixed(more: Int = 0) = { gauge.level(night) -> from(more) + night; }";
    let gauge = gauge.replace(">= 4", ">= 2");
    one("pretend-turned", &gauge, &[(answers, turned)], "hall.Fixed", "it answers in tests");
}

/// What is weaker by its text alone, and does another thing too: both are said, and the second is no "no difference found".
#[test]
fn a_label_that_goes_hides_nothing_of_what_the_rule_does() {
    let desk = "\
state told: List[Text] = [];
rule join(name: Text[1..=5], @pii mail: Text[3..=9]) = { told.push(\"welcome {name}\"); }
test one = { join(\"a\", mail: \"a@b\"); assert told.size == 1; }
";
    let gone = ("@pii mail", "mail");
    let looked = |name: &str, edits: &[(&str, &str)]| {
        let repo = Repo::quick(&format!("label-{name}"), desk);
        repo.write_hall(&changed(desk, edits));
        let (code, reply) = repo.json("HEAD");
        let weaker = list(&reply, "result.weaker");
        let [one] = weaker else { panic!("{name}: {reply}") };
        assert_eq!((code, at(one, "decl").as_str()), (Some(3), Some("hall.join")), "{name}");
        at(one, "looked").as_str().map(str::to_string).unwrap_or_default()
    };
    for (name, says) in [("hello", "\"hello {name}\""), ("told", "\"welcome {name} <{mail}>\"")] {
        let what = looked(name, &[gone, ("\"welcome {name}\"", says)]);
        assert!(
            what.starts_with("it answers otherwise: join(") && what.contains(", and then told: "),
            "{name}: {what}"
        );
    }
    let what = looked("alone", &[gone]);
    assert!(what.starts_with("no difference found in "), "{what}");
}

/// The lock file says that two rules have changed their names, and it may be so: both names were there before.
#[test]
fn two_names_that_the_lock_changes_are_asked_by_name_too() {
    let till = "\
state left: Int = 5;
@guard(left >= n else Empty)
rule take(n: 1..=9) = { left = left - n; }
rule force(n: 1..=9) = { left = left - n; }
test one = { assert left == 5; }
";
    let repo = Repo::quick("asks-swapped", till);
    repo.write_hall(&changed(
        till,
        &[("rule take", "rule gate"), ("rule force", "rule take"), ("rule gate", "rule force")],
    ));
    let lock = "{\n  \"format\": 1,\n  \"moves\": {\n    \"hall.force\": \"hall.take\",\n    \"hall.take\": \"hall.force\"\n  }\n}\n";
    std::fs::write(repo.0.join("spec-lang.lock"), lock).unwrap();
    let (code, all) = said(&repo);
    let [(of, what)] = &all[..] else { panic!("{all:?}") };
    assert_eq!((code, of.as_str()), (Some(3), "hall.take"), "{what}");
    assert!(what.contains("the lock file says that it had another name") && what.contains("is gone"), "{what}");
}

/// What a word excuses is what stood there when it was said.
#[test]
fn a_word_is_about_what_stood_there() {
    let till = "\
state left: Int = 5;
fn has(n: Int) -> Bool = left >= n;
@guard(has(n) else Empty)
rule take(n: 1..=9) = { left = left - n; }
rule fill(n: 1..=2) = { left = 5.min(left + n); }
rule reset() = { left = 0; }
law few(t: Trace[take]) = t.states.all(it.left <= 5);
test one = { take(2); assert left == 3; }
test two = { take(1); assert left == 4; }
";
    let repo = Repo::quick("asks-word", till);
    let first = changed(till, &[("left >= n;", "left + 1 >= n;"), ("test two = { take(1); assert left == 4; }\n", "")]);
    repo.write_hall(&first);
    repo.commit("less\n\nWeakens: hall.take: one more\nWeakens: hall.has: one more\nWeakens: hall: one test is enough");
    assert_eq!(repo.land(&["HEAD~1"]).0, Some(0), "{}", repo.land(&["HEAD~1"]).1);
    // A module's word is for what was gone then, and one for a rule for what it asked by then, and for what stood there.
    let law = "law few(t: Trace[take]) = t.states.all(it.left <= 5);\n";
    for (name, edit, decl) in [
        ("law", (law, ""), "hall.few"),
        ("helper", ("left + 1", "left + 4"), "hall.take"),
        ("writer", ("5.min(left + n)", "5.min(left + n + n)"), "hall.take"),
        ("start", ("= 5;", "= 5 + 0;"), "hall.take"),
        ("no writer", ("rule reset() = { left = 0; }\n", ""), "hall.take"),
        ("one more writer", ("rule reset()", "rule refill() = { left = 5; }\nrule reset()"), "hall.take"),
    ] {
        repo.write_hall(&changed(&first, &[edit]));
        let (code, reply) = repo.json("HEAD~1");
        let all = landing::list(&reply, "result.weaker").iter();
        let unsaid: Vec<&str> = all
            .filter(|w| landing::at(w, "said").get("why").is_none())
            .map(|w| landing::at(w, "decl").as_str().unwrap())
            .collect();
        assert_eq!(code, Some(3), "{name}: {reply}");
        assert!(unsaid.contains(&decl), "{name}: {unsaid:?}");
    }
}

/// How much a check asks, and who says whether what came is right, stands in what it reads.
#[test]
fn what_says_how_much_is_asked_is_a_piece_of_the_check() {
    let cuts = "\
const TRIES: Int = 20;
const DEEP: Bool = true;
const FEW: List[Int] = [1, 5, 50, 500];
state total: Int = 0;
rule add(n: Int) = { total = total + n; }
pub fn cut(n: Int) -> Int = n.min(100);
fn inputs() -> List[Int] = [1, 5, 50, 500];
fn is_fine(n: Int) -> Bool = n <= 100;
law never_more() = FEW.all(x => cut(x) <= 100);
test grows = {
  for i in 0..<TRIES { add(i); assert total >= 0; }
  if DEEP { add(2); assert total > 1; }
}
test cuts = {
  for x in inputs() { assert cut(x) <= 100; }
  let ok = is_fine(cut(500));
  assert ok;
}
test fine = { assert is_fine(cut(400)) == true; }
";
    let says = "what is asked by";
    for (name, was, is, decl) in [
        ("times", "TRIES: Int = 20", "TRIES: Int = 1", "hall.TRIES"),
        ("if", "DEEP: Bool = true", "DEEP: Bool = false", "hall.DEEP"),
        ("items", "FEW: List[Int] = [1, 5, 50, 500]", "FEW: List[Int] = [1, 5, 50]", "hall.FEW"),
        ("inputs", "-> List[Int] = [1, 5, 50, 500]", "-> List[Int] = [1]", "hall.inputs"),
        ("judge", "-> Bool = n <= 100", "-> Bool = true", "hall.is_fine"),
    ] {
        one(&format!("much-{name}"), cuts, &[(was, is)], decl, says);
    }
    // One input more is asked of as well.
    let (code, all, repo) = ask("much-more", cuts, &[("FEW: List[Int] = [1, 5", "FEW: List[Int] = [1, 3, 5")]);
    assert_eq!((code, all), (Some(0), vec![]));
    assert!(repo.land(&["HEAD"]).1.contains("const hall.FEW: it has more items, and `hall.never_more` asks of each"));
}

/// A law that asks of each item asks of the new one too, and whoever refuses by the list refuses one less.
#[test]
fn a_list_that_grows_lets_somebody_in() {
    let door = "\
const ALLOWED: List[Int] = [3, 77];
@pre(ALLOWED.any(x => x * 7919 + 13 == code))
pub fn open(code: Int) -> Bool = true;
law all_small() = ALLOWED.all(x => x < 9000);
test one = { assert open(23770); }
";
    let more = [("77]", "77, 50]")];
    one("list-of-a-clause", door, &more, "hall.ALLOWED", "what is refused by `hall.open` is another thing with it");
    let text = ask("list-of-both", door, &more).2.land(&["HEAD"]).1;
    assert!(text.contains("const hall.ALLOWED: it has more items, and `hall.all_small` asks of each"), "{text}");
}

/// What stands in another test reads the same there, and may be about something of its own.
#[test]
fn a_step_that_reads_a_local_is_another_step() {
    let house = "pub state n: Int = 0;\n@uses(n.write)\npub rule add() = { n = n + 1; }\n";
    let grows = "test grows = { add(); assert n > 0; }\n";
    let hall = format!("use house.n;\nuse house.add;\ntest twice = {{ add(); add(); assert n == 2; }}\n{grows}");
    let ask = |name: &str, yard: &str| {
        let repo = Repo::quick(&format!("asks-{name}"), &hall);
        std::fs::write(repo.0.join("house.slg"), house).unwrap();
        std::fs::write(repo.0.join("yard.slg"), yard).unwrap();
        repo.commit("two");
        repo.write_hall(&changed(&hall, &[(grows, "")]));
        said(&repo)
    };
    let (code, all) = ask("local", "use house.add;\ntest two = { let n = 7; add(); assert n > 0; }\n");
    let names: Vec<&str> = all.iter().map(|(of, _)| of.as_str()).collect();
    assert_eq!((code, names), (Some(3), vec!["hall.grows"]), "{all:?}");
    let there = "use house.n;\nuse house.add;\ntest two = { add(); assert n > 0; assert n < 9; }\n";
    assert_eq!(ask("no-local", there), (Some(0), vec![]));
}

/// No run shows what a law asks for no more, so nobody says that it asks for all it did.
#[test]
fn a_law_that_gains_one_thing_and_loses_another() {
    let tank = "\
state n: Int = 0;
fn is_odd(k: Int) -> Bool = k == 4711;
rule put(k: 0..=200) = { n = k; }
law fine(t: Trace[put]) = t.states.all(s => s.n >= 0 and not is_odd(s.n));
";
    let edits = [("s.n >= 0 and not is_odd(s.n)", "s.n >= 0 and s.n <= 200")];
    one("gains", tank, &edits, "hall.fine", "and is `fine(t: ");
}

/// A name says what it leads to.
#[test]
fn a_check_that_reads_as_it_did_and_asks_another_one() {
    let shop = |by: u8| format!("pub fn fee(n: 0..=100) -> Int = n * {by};\n");
    let hall = "use a.shop;\nlaw doubled(n: 0..=100) = shop.fee(n) == n + n;\ntest a_fee = { assert shop.fee(2) == 4; }\nfn total(n: 0..=100) -> Int = shop.fee(n) + 1;\n";
    let repo = Repo::quick("asks-elsewhere", hall);
    for dir in ["a", "b"] {
        std::fs::create_dir_all(repo.0.join(dir)).unwrap();
    }
    std::fs::write(repo.0.join("a/shop.slg"), shop(2)).unwrap();
    repo.commit("three");
    std::fs::write(repo.0.join("a/shop.slg"), shop(3)).unwrap();
    std::fs::write(repo.0.join("b/shop.slg"), shop(2)).unwrap();
    repo.write_hall(&changed(hall, &[("use a.shop", "use b.shop")]));
    let (code, all) = said(&repo);
    let says = "it reads as it did, and asks `b.shop.fee` now where it asked `a.shop.fee`";
    let text = repo.land(&["HEAD"]).1;
    let told = "hall.total  fn  ./hall.slg:4:1\n    it reads as it did, and `b.shop.fee` is meant now where it was `a.shop.fee`\n";
    assert!(text.contains(told), "{text}");
    for check in ["hall.doubled", "hall.a_fee"] {
        assert!(all.iter().any(|(of, what)| of == check && what.contains(says)), "{code:?} {all:?}");
    }
    assert_eq!(code, Some(3));
}

#[test]
fn a_test_that_another_starts_from_ends_where_it_did() {
    let tank = "\
state n: Int = 0;
rule add() = { n = if n >= 20 then n else n + 1; }
rule reset() = { n = 0; }
test full = { for i in 0..<20 { add(); } assert n == 20; }
@given(full)
test never_above = { add(); assert n <= 20; }
test alone = { add(); assert n == 1; }
";
    one("start", tank, &[("assert n == 20;", "assert n == 20; reset();")], "hall.full", "and is `full ");
    let (code, all, _) = ask("no-start", tank, &[("assert n == 1;", "assert n == 1; reset();")]);
    assert_eq!((code, all), (Some(0), vec![]));
}

/// A limit that a law names and the program goes by too: the law holds of the new one, and lets more be.
#[test]
fn a_law_and_the_program_go_by_one_limit() {
    let tank = "\
const CAP: Int = 10;
state n: Int = 0;
fn cap() -> Int = 20;
rule add(k: 0..=9) = { n = (n + k).min(CAP).min(cap()); }
law capped(t: Trace[add]) = t.states.all(w => w.n <= CAP or w.n <= cap());
";
    for (name, was, is) in [("const", "CAP: Int = 10", "CAP: Int = 15"), ("fn", "-> Int = 20", "-> Int = 30")] {
        let (code, all, repo) = ask(&format!("cap-{name}"), tank, &[(was, is)]);
        assert_eq!((code, all), (Some(0), vec![]), "{name}");
        let text = repo.land(&["HEAD"]).1;
        assert!(text.contains("; it stands in what is asked by `hall.capped`"), "{name}: {text}");
        assert!(text.ends_with("nothing was found weaker, and 1 is written otherwise: look at it\n"), "{name}: {text}");
    }
}

/// No law and no test reads otherwise, and one of them has nothing left to ask.
#[test]
fn a_check_that_asks_nothing_any_more() {
    let tank = "\
state n: Int = 0;
rule add(k: 1..=9) = { n = n + k; }
law up(t: Trace[add]) = t.steps.all(s => s.reply.is(Ok(_)) implies s.after.n > s.before.n);
";
    let edits = [("rule add(", "@guard(n * 2 == 7 else Never)\nrule add(")];
    let (code, all, _) = ask("vacuous", tank, &edits);
    assert!(all.iter().any(|(of, what)| of == "hall.up" && what.contains("E-VACUOUS")), "{code:?} {all:?}");
}

/// Somebody gets in by what the program did not have, and there it stands as it begins: nobody meets it by chance.
#[test]
fn a_guard_that_asks_by_something_new() {
    let desk = "\
type Doc(by: Int, size: Int = 0);
type Role = User | Admin;
state docs: Map[1..=9, Doc];
fn may(by: Int, no: 1..=9) -> Bool = no in docs and docs[no].by == by;
fn rules(r: Role) -> Bool = r == Admin;
@guard(no in docs and docs[no].by == by else NotYours)
rule drop(by: Int, no: 1..=9) = { docs.remove(no); }
@guard(may(by, no: no) else NotYours)
rule clear(by: Int, no: 1..=9) = { docs[no] = Doc(by); }
@guard(rules(r) else NotYours)
rule wipe(r: Role) = { docs = Map(); }
test one = { assert docs.size == 0; }
";
    let state =
        ("state docs", "state helpers: Set[Int] = Set();\nrule help(by: Int) = { helpers.insert(by); }\nstate docs");
    let field = ("size: Int = 0", "size: Int = 0, open: Bool = false");
    let guard = "@guard(no in docs and docs[no].by == by else";
    for (name, edits, decl) in [
        ("state", vec![state, (guard, "@guard(no in docs and docs[no].by == by or by in helpers else")], "hall.drop"),
        (
            "state-in-a-fn",
            vec![state, ("no in docs and docs[no].by == by;", "no in docs and docs[no].by == by or by in helpers;")],
            "hall.clear",
        ),
        ("field", vec![field, (guard, "@guard(no in docs and (docs[no].by == by or docs[no].open) else")], "hall.drop"),
    ] {
        one(&format!("new-{name}"), desk, &edits, decl, "passesNow");
    }
    let edits = [("User | Admin", "User | Admin | Clerk"), ("r == Admin", "r == Admin or r == Clerk")];
    one("new-variant", desk, &edits, "hall.rules", "what is refused by `hall.wipe` is another thing with it");
    // One that shuts somebody out is told, and is no weakness.
    let (code, all, repo) = ask(
        "new-shut",
        desk,
        &[state, (guard, "@guard(no in docs and docs[no].by == by and not (by in helpers) else")],
    );
    assert_eq!((code, all), (Some(0), vec![]));
    // Where nobody came upon one that is shut out, it is written otherwise.
    let text = repo.land(&["HEAD"]).1;
    assert!(
        text.contains("\n  hall.drop  rule") && text.contains("and not (by in helpers) else NotYours)` now"),
        "{text}"
    );
}

/// How many a parameter takes is seen at the parameter, whatever the guards say of such a call.
#[test]
fn a_size_that_a_parameter_takes() {
    let shop = "\
state sold: Int = 0;
@guard(lines.size == Set(..lines).size else Twice)
rule place(lines: List[Int] where self.size <= 10) = { sold = sold + lines.size; }
test one = { place([1, 2]); assert sold == 2; }
"
    .replace("Set(..lines).size", "lines.distinct().size");
    one("takes-more", &shop, &[("<= 10", "<= 20")], "hall.place", "passesNow `lines` as");
    let (code, all, repo) = ask("takes-less", &shop, &[("<= 10", "<= 5")]);
    assert_eq!((code, all), (Some(0), vec![]));
    assert!(repo.land(&["HEAD"]).1.contains("refuses more\n  hall.place"));
    // A limit that goes into a `fn` is there still.
    let title = "\
fn is_title(t: Text) -> Bool = t.size > 0 and t.size <= 200;
type Title = Text where is_title(self);
state last: Title = \"a\";
rule name(t: Title) = { last = t; }
test one = { name(\"b\"); assert last == \"b\"; }
";
    let split = "t.size > 0 and is_short(t);\nfn is_short(t: Text) -> Bool = t.size <= 200;";
    let (code, all, _) = ask("limit-in-a-fn", title, &[("t.size > 0 and t.size <= 200;", split)]);
    assert_eq!((code, all), (Some(0), vec![]));
    let (code, all, repo) = ask("shorter-title", title, &[("t.size <= 200", "t.size <= 100")]);
    assert_eq!((code, all), (Some(0), vec![]));
    assert!(repo.land(&["HEAD"]).1.contains("refuses more\n  hall.Title"));
}

/// A check that nobody can run any more asks nothing, and does not pass.
#[test]
fn a_check_that_reaches_a_foreign_body_now() {
    let gate = "\
state n: Int = 0;
@guard(k <= 10 else TooMuch)
rule up(k: Int) = { n = n + k; }
test many = { up(11) -> fail TooMuch; }
";
    let repo = Repo::quick("asks-foreign", gate);
    let own = repo.0.join("libs/gates");
    let app = repo.0.join("app");
    for dir in [&own, &app] {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(own.join("contract.slg"), "pub fn may(k: Int) -> Bool = foreign ts \"gates#may\";\n").unwrap();
    std::fs::rename(repo.0.join("hall.slg"), app.join("hall.slg")).unwrap();
    repo.commit("three");
    let now = "use gates;\n".to_string() + &changed(gate, &[("k <= 10", "gates.may(k)")]);
    std::fs::write(app.join("hall.slg"), now).unwrap();
    let (code, reply, _) = repo.land(&["HEAD", "app", "--json"]);
    let all = under(&spec_lang_wire::Json::parse(&reply).unwrap(), "weaker");
    assert_eq!(code, Some(3), "{reply}");
    for (decl, says) in
        [("hall.many", "nobody here can run it any more"), ("hall.up", "nobody here can run all of it any more")]
    {
        assert!(all.iter().any(|(of, what)| of == decl && what.contains(says)), "{all:?}");
    }
    // Of a table one row reached such a body before, and still does.
    let table = "\
rule far() -> Int = foreign c \"lib#far\";
rule go(near: Bool, k: Int) -> Int = if near then k else far();
@cases(true -> true, false -> true)
test goes(near: Bool) -> Bool = { let got = go(near, k: 1); return true; }
test one = { go(true, k: 1) -> 1; }
";
    let (code, all, _) = ask("foreign-row", table, &[("then k else far()", "then k + 0 else far()")]);
    assert_eq!((code, all), (Some(0), vec![]));
    let (code, all, _) = ask("foreign-rows", table, &[("then k else far()", "then far() + k else far()")]);
    assert_eq!(code, Some(3), "{all:?}");
    let says = "nobody here can run it any more";
    assert!(all.iter().any(|(of, what)| of == "hall.goes" && what.contains(says)), "{all:?}");
}

/// The same steps with another value ask as much, and with a value for what they were held against they do not.
#[test]
fn what_a_step_expects_is_not_given_up() {
    let till = "\
state sold: Int = 0;
state paid: Int = 0;
@guard(n < 5 else Short(n))
rule sell(n: Int) = { sold = sold + n; paid = paid + n; }
fn is_fine(t: Text) -> Bool = t.size > 1;
test in_step = { sell(3); sell(4); assert sold == paid; }
test short = { sell(7) -> fail Short(7); }
test spaces = { assert is_fine(\"a  b\"); }
";
    let own = [("paid = paid + n;", "paid = n;"), ("assert sold == paid;", "assert sold == 7;")];
    one("relation", till, &own, "hall.in_step", "and is `in_step ");
    one("no-data", till, &[("-> fail Short(7);", "-> fail Short;")], "hall.short", "and is `short ");
    one("spaces", till, &[("\"a  b\"", "\"a b\"")], "hall.spaces", "and is `spaces ");
}

/// One item more in a list asks for more only where it leaves alone what the others are asked.
#[test]
fn a_list_that_grows_and_asks_for_less() {
    let bell = "\
const FEW: List[0..=9] = [7];
state n: Int = 0;
rule once(k: 0..=9) -> Int = { n = n + 1; return if n == 1 then k else 0; }
fn is_big(k: Int) -> Bool = k > 5;
fn is_odd(k: Int) -> Bool = k mod 2 == 1;
law some_small(k: 0..=2) = not FEW.all(is_big(it - k - 2));
test first_counts = { for k in FEW { let r = once(k); assert r == k or r == 0; } assert n > 0; }
test odd = { for k in FEW { if k > 8 { return; } assert is_odd(k); } }
";
    let without = |names: [&str; 2]| -> String {
        bell.lines().filter(|l| !names.iter().any(|name| l.contains(name))).map(|l| format!("{l}\n")).collect()
    };
    for (name, left, now) in [
        ("under-not", ["first_counts", "odd ="], "[7, 0]"),
        ("written", ["some_small", "odd ="], "[0, 7]"),
        ("returned", ["some_small", "first_counts"], "[9, 7]"),
    ] {
        one(
            &format!("grows-{name}"),
            &without(left),
            &[("= [7]", &format!("= {now}"))],
            "hall.FEW",
            "what is asked by",
        );
    }
    let listed = without(["some_small", "odd ="]).replace("for k in FEW", "for k in [7]");
    one("grows-listed", &listed, &[("in [7]", "in [0, 7]")], "hall.first_counts", "and is `first_counts ");
}

/// What a type refuses is tried on the type, with the words and the numbers that it names.
#[test]
fn a_claim_of_a_type_that_no_rule_takes() {
    let names = "\
pub type Name = Text where self.size > 0 and self != \"root\";
pub type Sum = Int where self < 1000000;
pub type User(name: Name, owes: Sum);
fn one() -> Int = 1;
test two = { assert one() == 1; }
";
    for (name, was, is, decl) in [
        ("word", " and self != \"root\"", "", "hall.Name"),
        ("other-word", "\"root\"", "\"roots\"", "hall.Name"),
        ("by-one", "self < 1000000", "self <= 1000000", "hall.Sum"),
    ] {
        one(&format!("claims-{name}"), names, &[(was, is)], decl, "passesNow");
    }
}

/// A member stands in the text of its type, and is no word of the type: it is a `fn` as any other.
#[test]
fn what_a_member_does_is_its_own() {
    let hall = "\
use storage.layout;
type Card(no: Int where self < 10, owner: Text) {
  @post(result > c.no)
  fn next(c: Card) -> Int = c.no + 1;
  fn label(c: Card) -> Text = \"{c.owner} {c.no}\";
  fn open(c: Card) -> Bool = c.owner.size <= 3;
}
layout Pair(a: u8, b: u8) {
  fn sum(p: Pair) -> Int = p.a.int + p.b.int;
}
type Pass = Card where self.open();
state all: Map[Int, Card];
@guard(c.open() else Shut)
rule put(c: Card) = { all[c.no] = c; }
test one = { put(Card(1, owner: \"ana\")); assert all.size == 1; assert Card(2, owner: \"bo\").next() == 3; }
";
    for (name, was, is, decl, says) in [
        ("label", "{c.owner} {c.no}", "{c.no} {c.owner}", "hall.Card.label", "\" 0\" -> \"0 \""),
        ("layout", "+ p.b.int", "+ p.b.int * 2", "hall.Pair.sum", " -> "),
        ("claimed", "= c.no + 1", "= c.no + 2", "hall.Card.next", "1 -> 2"),
    ] {
        let repo = Repo::quick(&format!("member-{name}"), &hall.replace(" == 3; }", " > 2; }"));
        repo.write_hall(&changed(&hall.replace(" == 3; }", " > 2; }"), &[(was, is)]));
        let (code, reply) = repo.json("HEAD");
        assert_eq!((code, under(&reply, "weaker")), (Some(0), vec![]), "{name}: {reply}");
        let answers = under(&reply, "answers");
        assert!(answers.iter().any(|(of, what)| of == decl && what.contains(says)), "{name}: {answers:?}");
    }
    one("member-post", hall, &[("@post(result > c.no)\n", "")], "hall.Card.next", "is gone");
    // The claim of the type beside its members is what it was.
    let (_, all, _) = ask("member-claim", hall, &[("self < 10", "self < 11")]);
    assert!(all.iter().any(|(of, what)| of == "hall.Card" && what.contains("passesNow Card(10")), "{all:?}");
    // Whoever asks by a member lets more be.
    let (code, all, _) = ask("member-asked", hall, &[("size <= 3", "size <= 4")]);
    assert_eq!(code, Some(3), "{all:?}");
    for (decl, says) in [("hall.Pass", "it leans on hall.Card.open"), ("hall.put", "it leans on hall.Card.open")] {
        assert!(all.iter().any(|(of, what)| of == decl && what.contains(says)), "{decl}: {all:?}");
    }
    assert!(!all.iter().any(|(_, what)| what.contains("refused by `hall.Card`")), "{all:?}");
}
