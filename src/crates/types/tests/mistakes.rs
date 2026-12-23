//! What a mistake is called, where it is, and the edit that repairs it.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod support;

use spec_lang_diag::Diag;
use spec_lang_ir::Program;
use spec_lang_types::infer;
use support::program;

const DECLS: &str = "
type Seat = Free | Sold(to: Int);
type Item(name: Text, price: Int = 1);
state seats: Map[Int, Seat] = Map();
state log: List[Int] = [];
rule sell(n: Int, to: Int) -> Seat = { seats[n] = Sold(to); return seats[n]; }
rule note(n: Int) = { log.push(n); }
fn some(n: Int) -> Option[Int] = if n > 0 then Some(n) else none;
";

/// The one mistake of `DECLS` and `line`: the text it is about, what belongs there, what is there, the edit.
fn mistake(line: &str) -> (Program, Diag) {
    let p = program(&format!("{DECLS}{line}"));
    let mut errors = infer(&p).1;
    let d = errors.pop().unwrap_or_else(|| panic!("{line} is accepted"));
    assert!(errors.is_empty(), "{line}: {d:#?} and {errors:#?}");
    (p, d)
}

#[test]
fn each_is_said_at_the_smallest_place_that_is_wrong() {
    #[rustfmt::skip]
    let cases = [
        // line, the text it is about, expected, found
        ("fn f(n: Int) -> Int = n + \"1\";", "\"1\"", "Int", "Text"),
        ("fn f(n: Int) -> Text = if n > 0 then \"a\" else n;", "n", "Text", "Int"),
        ("fn f(n: Int) -> Bool = n > 0 and n;", "n", "Bool", "Int"),
        ("fn f(xs: List[Item]) -> Bool = xs.any(it.price);", "it.price", "Bool", "Int"),
        ("fn f(xs: List[Item]) -> List[Text] = xs.map(x => { return x.price; });", "x.price", "Text", "Int"),
        ("fn f(xs: List[Item]) -> Bool = xs.contains(\"a\");", "\"a\"", "Item", "Text"),
        ("fn f(xs: List[Int]) -> Int = xs.fold(0, (n, x) => \"{n}{x}\");", "\"{n}{x}\"", "Int", "Text"),
        ("fn f(xs: List[Item]) -> Int = xs[\"0\"].price;", "\"0\"", "Int", "Text"),
        ("fn f(i: Item) -> Item = i.with(name: 3);", "3", "Text", "Int"),
        ("fn f() -> Item = Item(3);", "3", "Text", "Int"),
        ("fn f() -> (Int, Text) = (1, 2);", "2", "Text", "Int"),
        ("fn f() -> List[List[Int]] = [[1], 2];", "2", "List[Int]", "Int"),
        ("fn f(o: Option[Int]) -> Int = o else \"a\";", "\"a\"", "Int", "Text"),
        ("fn f(s: Seat) -> Bool = s.is(Sold(\"a\"));", "\"a\"", "Int", "Text"),
        ("fn f(o: Option[Seat]) -> Bool = o.is(Free);", "Free", "Option[Seat]", "Seat"),
        ("law l(t: Trace[sell]) = t.steps.all(s => s.after.seats.size == s.event);", "s.event", "Int", "a call of sell"),
        ("law l(t: Trace[sell | note]) = t.steps.all(s => s.is(1));", "1", "a step of sell | note", "Int"),
        ("law l(t: Trace[sell]) = t.states.all(s => Sold(1) in s.seats);", "Sold(1)", "Int", "Seat"),
        ("rule r(n: Int) = { seats[n] = n; }", "n", "Seat", "Int"),
        ("rule r(n: Int) = { for x in n { note(x); } }", "n", "a List, a Set or a range", "Int"),
        ("test t = { sell(1, to: 2) -> 2; }", "2", "Seat", "Int"),
        ("@cases(\"a\" -> 1) fn f(n: Int) -> Int = n;", "\"a\"", "Int", "Text"),
        ("@cases(1 -> \"a\") fn f(n: Int) -> Int = n;", "\"a\"", "Int", "Text"),
        ("@guard(n else Bad) rule r(n: Int) = { note(n); }", "n", "Bool", "Int"),
        ("type Odd = Int where self mod 2;", "self mod 2", "Bool", "Int"),
        ("type Page(size: Int = \"a\");", "\"a\"", "Int", "Text"),
        ("fn f(t: Time) -> Time = t + 5;", "5", "Time", "Int"),
        ("fn f(n: Int) -> Int = n - 5ms;", "5ms", "Int", "Time"),
        ("fn f(t: Time) -> Time = t * 1s;", "1s", "Int", "Time"),
        ("fn f(t: Time) -> Time = t * \"2\";", "\"2\"", "Int", "Text"),
        ("fn f(t: Time) -> Int = 2 * t;", "2 * t", "Int", "Time"),
        ("fn f(t: Time) -> Bool = t < 5;", "5", "Time", "Int"),
        ("fn f(t: Time) -> Time = t mod 2s;", "t", "an Int", "Time"),
        ("fn f(t: Time) -> Bool = t in 1s..=5;", "5", "Time", "Int"),
        ("fn f(t: Time) -> Int = match t { 1 => 1; _ => 0; }", "1", "Time", "Int"),
        ("fn f(n: Int) -> Int = match n { 1s => 1; _ => 0; }", "1s", "Int", "Time"),
        ("fn f(t: Time) -> Int = t.div(3, floor);", "3", "Time", "Int"),
        ("fn f(n: Int) -> Int = n.div(3ms, floor);", "3ms", "Int", "Time"),
        ("fn f(ts: List[Time]) -> Int = ts.sum();", "ts.sum()", "Int", "Time"),
        // Decimals, money and floats.
        ("fn f(x: Float) -> Float = x + 2.decimal;", "2.decimal", "Float", "Decimal"),
        ("fn f(a: Money[USD], x: Float) -> Decimal = a * x;", "x", "an Int, a Decimal or a rate", "Float"),
        ("fn f(a: Money[USD]) -> Decimal = a * a;", "a", "an Int, a Decimal or a rate", "Money[USD]"),
        ("fn f(a: Money[USD]) -> Bool = a in 0USD..=5;", "5", "Money[USD]", "Int"),
        ("fn f(x: Float) -> Float = x mod 2;", "x", "an Int", "Float"),
        ("fn f(xs: List[Float]) -> Decimal = xs.sum();", "xs.sum()", "Decimal", "Float"),
    ];
    for (line, at, expected, found) in cases {
        let (p, d) = mistake(line);
        assert_eq!(d.code, "E-TYPE-MISMATCH", "{line}");
        assert_eq!(p.snippet(d.span.unwrap()), at, "{line}: {}", d.message);
        assert_eq!((d.expected.as_deref(), d.found.as_deref()), (Some(expected), Some(found)), "{line}");
    }
}

#[test]
fn an_edit_repairs_what_it_is_about() {
    #[rustfmt::skip]
    let cases = [
        ("fn f(n: Int) -> Int = n + \"1\";", "1"),
        ("fn f(n: Int) -> Text = n + 1;", "\"{n + 1}\""),
        ("fn f(n: Int) -> Text = \"a\" + n;", "\"a{n}\""),
        ("fn f(s: Set[Int]) -> List[Int] = s;", "s.list"),
        ("fn f(n: Int) -> List[Int] = 0..<n;", "(0..<n).list"),
        ("fn f(n: Int) -> Option[Int] = n;", "Some(n)"),
        ("fn f(xs: List[Int], n: Int) -> List[Int] = xs + n;", "[n]"),
        ("fn f(n: Int) -> Float = n;", "n.float"),
        ("fn f(n: Int, x: Float) -> Float = x * 2 + (n - 1);", "(n - 1).float"),
        ("fn f(n: Int) -> Decimal = n;", "n.decimal"),
        ("fn f(n: Int) -> Decimal[2] = n;", "n.decimal.round(half_even)"),
        ("fn f(x: Float) -> Int = x;", "x.round(half_even)"),
        ("fn f(x: Decimal[1]) -> Decimal[2] = x;", "x.round(half_even)"),
        ("fn f(x: Decimal[1]) -> Decimal[2] = x * 1.5;", "(x * 1.5).round(half_even)"),
        ("fn f(a: Money[USD]) -> Money[USD] = a / 3;", "(a / 3).round(half_even)"),
        ("fn f(xs: List[Int]) -> Int = xs.sizee;", "size"),
        ("fn f(xs: List[Int]) -> Int = xs.length;", "size"),
        ("fn f(i: Item) -> Int = i.prize;", "price"),
        ("fn f(i: Item) -> Item = i.with(prize: 3);", "price"),
        ("fn f(o: Option[Seat]) -> Bool = o.is(Free);", "Some(Free)"),
        ("pub fn f(n: Int) = [n];", " -> List[Int]"),
        ("@why(\"it answers\") pub rule r(n: Int) = { return n; }", " -> Int"),
    ];
    for (line, text) in cases {
        let (p, d) = mistake(line);
        let [edit] = d.edits.as_slice() else { panic!("{line}: {d:#?}") };
        assert_eq!(edit.text, text, "{line}");
        let mut repaired = format!("{DECLS}{line}");
        repaired.replace_range(edit.span.lo as usize..edit.span.hi as usize, &edit.text);
        let left = infer(&program(&repaired)).1;
        assert!(left.is_empty(), "{line} at {}: {left:#?}", p.location(edit.span));
    }
}

#[test]
fn a_quotient_of_ints_is_a_question_with_its_answers() {
    let (p, d) = mistake("fn half(n: Int) -> Int = n / 2;");
    assert_eq!((d.code, p.snippet(d.span.unwrap()), d.alternatives.len()), ("E-OPEN", "n / 2", 2));
}

#[test]
fn a_time_by_an_int_is_a_question_and_by_a_time_none() {
    let (p, d) = mistake("fn half(t: Time) -> Time = t / 2;");
    assert_eq!((d.code, p.snippet(d.span.unwrap()), d.alternatives.len()), ("E-OPEN", "t / 2", 2));
    let accepted = "
fn rate(a: Time, b: Time) -> Bool = a / b < 1s / 2s;
fn all(t: Time, n: Int) -> Time = -t + n * t - t * n + 2 * -1ms;
fn whole(ts: Set[Time]) -> Time = ts.sum() + ts.list.sum(t => t.abs()) + [1, 2].sum(n => n * 1s);
fn work(t: Time) -> Bool = t in 9h..<17h and t.div(1min, mode: floor) == 3 and t.clamp(0s, hi: 1h) < 1d;
fn name(t: Time) = match t { 0s => \"none\"; _ => \"{t}\"; }
";
    let p = program(accepted);
    assert!(infer(&p).1.is_empty(), "{:#?}", infer(&p).1);
}

#[test]
fn a_value_used_again_is_not_wrong_again() {
    for line in [
        "fn f() -> Int = { let x = \"a\"; let y = x + 1; return x * 2 + y; }",
        "fn f() -> Int = { let xs = [1, \"b\"]; return xs.sum() + xs[0]; }",
        "fn f(s: Seat) -> Int = { let n = match 3 { Free => 0; Sold(to) => to; } return n + 1; }",
        "fn half(n: Int) = \"{n}\"; fn f() -> Int = half(3) + half(4) + half(5);",
        "fn f() -> Int = { let g = [1].map(it.size); return g.sum(); }",
    ] {
        mistake(line);
    }
}

#[test]
fn a_result_nobody_wrote_is_that_of_the_body() {
    let accepted = "
fn top(n: Int) = bottom(n) + 1;
fn bottom(n: Int) = if n > 0 then top(n - 1) else 0;
fn deep(n: Int) = if n > 0 then [deep(n - 1)] else [];
fn loops(n: Int) = loops(n);
rule adds(n: Int) = { note(n); return n + 1; }
rule fails() = { fail No; }
test t = { adds(top(1)) -> 3; fails() -> fail No; }
";
    let (last, lines) =
        accepted.trim().lines().collect::<Vec<_>>().split_last().map(|(a, b)| (*a, b.to_vec())).unwrap();
    // A type that holds itself is none.
    let endless = lines.iter().position(|l| l.contains("deep")).unwrap();
    let finite: Vec<&str> = lines.iter().enumerate().filter(|(i, _)| *i != endless).map(|(_, l)| *l).collect();
    let p = program(&format!("{DECLS}{}\n{last}", finite.join("\n")));
    assert!(infer(&p).1.is_empty(), "{:#?}", infer(&p).1);
    mistake(lines[endless]);
}

#[test]
fn a_member_is_typed_before_who_calls_it_behind_a_dot() {
    let p = program(
        "state filled: Box[Int] = Box(of: 1);
rule fill() = { filled.put(2); }
fn sized(b: Box[Text]) = b.twice().size;
type Box[T](of: T) {
  rule put(b: mut Box[T], x: T) = machine { b.of = x; }
  fn twice(b: Box[T]) = [b.of, b.of];
}",
    );
    assert!(infer(&p).1.is_empty(), "{:#?}", infer(&p).1);
}

#[test]
fn a_text_nested_as_deep_as_the_parser_reads_is_typed() {
    let n = 990;
    let nested = [
        format!("{}1{}", "(".repeat(n / 2), " + 1)".repeat(n / 2)),
        format!("{}true", "not ".repeat(n)),
        format!("{}[]{}", "[".repeat(n), "]".repeat(n)),
        format!("{}0", "if true then 1 else ".repeat(n)),
        format!("{}0{}", "Some(".repeat(n), ")".repeat(n)),
        format!("{}0{}", "[1].map(_ => ".repeat(n / 2), ")".repeat(n / 2)),
    ];
    let deep = std::thread::Builder::new().stack_size(64 << 20);
    let typed = deep.spawn(move || {
        for x in nested {
            let p = program(&format!("test t = {{ let x = {x}; }}"));
            assert!(infer(&p).1.is_empty());
        }
    });
    typed.unwrap().join().unwrap();
}
