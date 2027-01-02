//! `orders[n].with(status: Paid)` is one changed field where it goes back to `orders[n]`, and another record with all its fields
//! where it goes anywhere else: then the next try reads another `total` at that place, and a step that was given it is refused.

#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_check::check;
use spec_lang_ir::load_sources;

const WORLD: &str = r#"
use cli;
use http;

const SHOP: Url = url"https://shop.example/told";

type Status = Open | Paid;

type Order(id: Int, total: Int, status: Status = Open);

const NEW: Order = Order(0, total: 0);

state orders: Map[Int, Order];
state current: Int = 1;
state totals: Map[Int, Int];

rule log(n: Int, total: Int) = { totals[n] = total; }

rule put(n: Int, to: Order) = { orders[n] = to; }

rule put_own(to: Order) = { orders[to.id] = to; }

fn at(k: Int) -> Order = orders[k];
"#;

/// A rule `book` with a key, so that nobody asks what it reads itself, and what the task does with it behind
/// `log(n, total: orders[n].total);`.
type Books = (&'static str, &'static str);

const TO_ANOTHER: &[Books] = &[
    ("(n: Int) = { orders[1] = orders[2].with(status: Paid); }", "book(n);"),
    ("(n: Int, m: Int) = { orders[n] = orders[m].with(status: Paid); }", "book(n, m: n + 1);"),
    ("(n: Int, m: Int) = { let o = orders[m]; orders[n] = o.with(status: Paid); }", "book(n, m: n + 1);"),
    ("(n: Int) = { let o = orders[n].with(total: 0); orders[n] = o.with(status: Paid); }", "book(n);"),
    ("(n: Int) = { orders[n] = orders[n].with(total: 0).with(status: Paid); }", "book(n);"),
    (
        "(n: Int, m: Int) = { match orders.get(m) { Some(o) => { orders[n] = o.with(status: Paid); } none => {} } }",
        "book(n, m: n + 1);",
    ),
    ("(n: Int, m: Int) = { orders[n] = (orders.get(m) else NEW).with(status: Paid); }", "book(n, m: n + 1);"),
    ("(n: Int) = { orders[n] = NEW.with(status: Paid); }", "book(n);"),
    ("(n: Int, o: Order) = { orders[n] = o.with(status: Paid); }", "book(n, o: orders[n + 1]);"),
    (
        "(n: Int) = { let o = orders[current]; current = current + 1; orders[current] = o.with(status: Paid); }",
        "book(n);",
    ),
    ("(n: Int) = { var m = n; let o = orders[m]; m = m + 1; orders[m] = o.with(status: Paid); }", "book(n);"),
    ("(n: Int) = { for o in orders.values { orders[o.total] = o.with(status: Paid); } }", "book(n);"),
    ("", "put(n, to: orders[n + 1].with(status: Paid));"),
    ("", "let o = orders[n + 1]; put(n, to: o.with(status: Paid));"),
    ("", "let o = at(n + 1); put(n, to: o.with(status: Paid));"),
    ("", "var o = orders[n]; o = orders[n + 1]; put(n, to: o.with(status: Paid));"),
    ("", "let o = orders[n]; put(o.total, to: o.with(status: Paid));"),
    ("", "for o in orders.values { put(n, to: o.with(status: Paid)); }"),
    // Two branches give one name to two things.
    (
        "(n: Int, m: Int) = { if n > 9 { let o = orders[m]; orders[n] = o.with(status: Paid); } \
         else { let o = orders[n]; orders[n] = o.with(status: Paid); } }",
        "book(n, m: n + 1);",
    ),
    (
        "(n: Int, m: Int) = { if orders.get(m).is(Some(o)) { orders[n] = o.with(status: Paid); } \
         for o in orders.values { orders[o.id] = o.with(status: Paid); } }",
        "book(n, m: n + 1);",
    ),
    // A name that is made of one that is made of it, each in a branch of its own.
    (
        "(n: Int, said: (Int, Order)) = { if n > 9 { let b = orders[n]; let a = b.with(status: Paid); orders[n] = a; } \
         match said { (_, a) => { let b = a.with(status: Paid); orders[n] = b; } } }",
        "book(n, said: (n, orders[n + 1]));",
    ),
    // Another one stands under its number, so none is known by its own.
    ("", "let o = orders[n]; if n > 90 { put(n + 1, to: NEW); } put_own(o.with(status: Paid));"),
];

const TO_ITS_PLACE: &[Books] = &[
    ("(n: Int) = { orders[n] = orders[n].with(status: Paid); }", "book(n);"),
    ("(n: Int) = { orders[n].status = Paid; }", "book(n);"),
    ("(n: Int) = { let o = orders[n]; orders[n] = o.with(status: Paid); }", "book(n);"),
    ("(n: Int) = { match orders.get(n) { Some(o) => { orders[n] = o.with(status: Paid); } none => {} } }", "book(n);"),
    ("(n: Int) = { orders[n] = (orders.get(n) else NEW.with(id: n)).with(status: Paid); }", "book(n);"),
    ("(n: Int) = { for e in orders.entries { orders[e.key] = e.value.with(status: Paid); } }", "book(n);"),
    ("(n: Int) = { for o in orders.values { orders[o.id] = o.with(status: Paid); } }", "book(n);"),
    (
        "(n: Int, m: Int) = { if n > 9 { let o = orders[n]; orders[n] = o.with(status: Paid); } \
         else { let o = orders[m]; orders[m] = o.with(status: Paid); } }",
        "book(n, m: n + 1);",
    ),
    ("", "put(n, to: orders[n].with(status: Paid));"),
    ("", "let o = orders[n]; put(n, to: o.with(status: Paid));"),
    ("", "let o = at(n); put(n, to: o.with(status: Paid));"),
    ("", "let m = n; let o = orders[m]; put(n, to: o.with(status: Paid));"),
    ("", "let o = orders[n]; put_own(o.with(status: Paid));"),
    ("", "let o = orders[n]; put(o.id, to: o.with(status: Paid));"),
    ("", "for o in orders.values { put(o.id, to: o.with(status: Paid)); }"),
    ("", "for e in orders.entries { put(e.key, to: e.value.with(status: Paid)); }"),
    ("", "for k in orders.keys { put(k, to: orders[k].with(status: Paid)); }"),
];

/// A total that is read in each way there is and then moved on.
const READ_IN_A_LOOP: &[Books] = &[
    (MORE, "for k in orders.keys { log(k, total: orders[k].total); book(k); }"),
    (MORE, "for o in orders.values { log(o.id, total: o.total); book(o.id); }"),
    (MORE, "for e in orders.entries { log(e.key, total: e.value.total); book(e.key); }"),
    (MORE, "for e in orders.entries { let o = e.value; log(e.key, total: o.total); book(e.key); }"),
];
const MORE: &str = "(n: Int) = { orders[n].total = orders[n].total + 1; }";

/// Who else may call `put` with an order that says another number: what stands in its place, and behind the program.
const BY_OTHERS: &[(&str, &str)] = &[
    ("@access(true)\n@uses(orders[n].write)\nrule put(", "\napp Shop(rules: [put]);\n"),
    ("@on(cli(\"put\"))\n@access(true)\nrule put(", ""),
    // No app says what the outside may call, so this is a part of another program.
    ("@uses(orders[n].write)\npub rule put(", ""),
    (
        "rule put(",
        "\n@retry(2, on: Unreachable, exhausted: put)\ntask tried(n: Int, to: Order) = { http.call(SHOP, body: \"x\"); }\n",
    ),
];

/// Nobody else calls it there.
const BY_ITSELF: &[(&str, &str)] = &[
    ("rule put(", ""),
    (
        "@uses(orders[n].write)\npub rule put(",
        "\n@access(true)\n@uses(orders[n].write)\nrule opened(n: Int) = { put(n, to: NEW.with(id: n)); }\napp Shop(rules: [opened]);\n",
    ),
];

/// Whether the check refuses the task that logs the total, books by `does` and then asks somebody.
fn is_refused(books: &Books) -> bool {
    is_refused_in(WORLD, books, "")
}

/// The same in another world, with `more` behind the task.
fn is_refused_in(world: &str, (rule, does): &Books, more: &str) -> bool {
    // In a loop that reads it itself nothing else may be the reason.
    let first = if *rule == MORE { "" } else { "log(n, total: orders[n].total); " };
    let rule = if rule.is_empty() { String::new() } else { format!("@idempotent(n)\nrule book{rule}") };
    let text = format!(
        "{world}\n{rule}\n\n@retry(5, on: Unreachable)\ntask settle(n: Int) = {{\n  {first}{does}\n  \
         http.call(SHOP, body: \"paid {{n}}\", headers: Map(\"Idempotency-Key\" -> \"told-{{n}}\"));\n}}\n{more}"
    );
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), text)]);
    match check(loaded.unwrap_or_else(|f| panic!("{}", f.render()))) {
        Ok(_) => false,
        Err(e) => {
            let others: Vec<_> = e.errors.iter().filter(|x| x.code != "E-OPEN").map(|x| &x.message).collect();
            assert!(others.is_empty(), "{rule} {does}: {others:?}");
            true
        }
    }
}

#[test]
fn stored_at_another_place_it_changes_every_field() {
    let quiet: Vec<_> = TO_ANOTHER.iter().filter(|x| !is_refused(x)).collect();
    assert!(quiet.is_empty(), "{quiet:#?}");
}

#[test]
fn stored_where_it_was_read_it_changes_what_with_names() {
    let refused: Vec<_> = TO_ITS_PLACE.iter().filter(|x| is_refused(x)).collect();
    assert!(refused.is_empty(), "{refused:#?}");
}

#[test]
fn what_a_loop_reads_of_an_entry_is_read_at_its_place() {
    let quiet: Vec<_> = READ_IN_A_LOOP.iter().filter(|x| !is_refused(x)).collect();
    assert!(quiet.is_empty(), "{quiet:#?}");
}

/// `put_own` stores an order by its number, which is its place where each call of `put` is known to say so.
#[test]
fn an_order_stands_by_its_number_where_everybody_who_puts_one_is_known() {
    let books = ("", "let o = orders[n]; put_own(o.with(status: Paid));");
    let is_refused = |(put, more): &(&str, &str)| is_refused_in(&WORLD.replace("rule put(", put), &books, more);
    let quiet: Vec<_> = BY_OTHERS.iter().filter(|x| !is_refused(x)).collect();
    assert!(quiet.is_empty(), "{quiet:#?}");
    let refused: Vec<_> = BY_ITSELF.iter().filter(|x| is_refused(x)).collect();
    assert!(refused.is_empty(), "{refused:#?}");
}
