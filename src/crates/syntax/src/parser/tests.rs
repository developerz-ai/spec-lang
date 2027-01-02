//! Parser unit tests. Each text that is accepted or rejected below was checked
//! against the Lark reference checker (`scripts/slg/check.py`).

use super::{parse_all, parse_file};
use crate::span::FileId;
use crate::token::RESERVED;

fn ok(src: &str) -> crate::ast::File {
    match parse_file(FileId(0), src) {
        Ok(f) => f,
        Err(e) => panic!("{src:?} should parse: {e}"),
    }
}

fn bad(src: &str) {
    assert!(parse_file(FileId(0), src).is_err(), "{src:?} should not parse");
}

#[test]
fn accepts_what_lark_accepts() {
    for src in [
        "",
        "use a.b; type X = A | B(x: T);",
        "x y = a;",
        "a b; user c;",
        "f x = format;",
        "f x = 1e5m + 0xg + 2em;",
        "f x = a.is(fail(_));",
        "f x = notx;",
        "f x = { returnx; }",
        "pubx y;",
        "f x = { letx = 1; }",
        "f x = {match x {}}",
        "f x = {matchx;}",
        "f x = machinex;",
        "f x = match y { a => 1; own b => 2; }",
        "f x = a(own b);",
        "f x = µs + 5µs + ½ + a²;",
        "const x = re\"a\";",
        "fn f() = foreign c \"x\";",
        "f x = k in \"xy\";",
        "f x = { if a then b else c; }",
        "f x = { if a then b else c -> d = 1; }",
        "@n(x: 1, y) pub rule r[T](a: Int = 1, @p b) -> T where self > 0 = { x.y = z; }",
        "law l(t: Trace[a | b]) = t.steps.all(it.after == it.before);",
    ] {
        ok(src);
    }
}

#[test]
fn rejects_what_lark_rejects() {
    for src in [
        "x y = match;",
        "foreign c \"x\";",
        "f x = machine {};",
        "f x = a²b;",
        "f x = {for x inxs {}}",
        "f x = { if a { } elsex }",
        "f x = a band b band c;",
        "f x = a..=b..=c;",
        "f x = x[];",
        "f x = 1 +;",
        "f x",
        "f x = { if a else b then c else d; }",
        "f x = a == not b;",
        // A word directly before a quote is the prefix of a text, whatever word it is.
        "fn f() = foreign c\"x\";",
        "f x = k in\"xy\";",
        "f x = a else\"b\";",
    ] {
        bad(src);
    }
}

#[test]
fn a_reserved_word_is_no_name_wherever_it_stands() {
    for word in RESERVED {
        for src in [
            format!("fn {word}() = 1;"),
            format!("{word} x = 1;"),
            format!("fn f({word}: Int) = 1;"),
            format!("fn f(@p {word}) = 1;"),
            format!("fn f[{word}: Type]() = 1;"),
            format!("fn f() = g({word}: 1);"),
            format!("fn f() = a.{word};"),
            format!("fn f() = ?{word};"),
            format!("fn f() = {{ let {word} = 1; }}"),
            format!("fn f() = {{ for {word} in xs {{ }} }}"),
            format!("@{word} fn f() = 1;"),
            format!("use {word};"),
        ] {
            bad(&src);
        }
        for src in [format!("fn f() = {word};"), format!("fn f() = match y {{ a => 1; {word} => 2; }}")] {
            // These two are values too.
            if ["true", "false"].contains(&word) { _ = ok(&src) } else { bad(&src) }
        }
        ok(&format!("fn {word}_({word}x: Int) = {{ let {word}2 = a.x{word}; }}"));
    }
    assert_eq!(
        errors("type Applied(at: Int, in: Int);\nfn f() = {\n  let mod = 1;\n  return g(then: 1);\n}\nif a { }"),
        [
            "1:23 expected a name, found `in`; `in` is a reserved word and names nothing: `in_` can",
            "3:7 expected a name, found `mod`; `mod` is a reserved word and names nothing: `mod_` can",
            "4:12 expected a name, found `then`; `then` is a reserved word and names nothing: `then_` can",
            "6:1 expected a declaration, found `if`",
        ]
    );
}

#[test]
fn a_word_is_whole() {
    for src in [
        "f x = a elseb;",
        "f x = 5 modx;",
        "f x = a wherey;",
        "f x = a bandb;",
        "f x = a inside;",
        "f x = if a thenb else c;",
        "f x = { if a { } else iffy { } }",
    ] {
        bad(src);
    }
}

#[test]
fn errors_name_line_column_and_what_was_expected() {
    let mut map = crate::span::SourceMap::new();
    let src = "type A = 1;\nfn f( = 2;\n";
    let id = map.add(crate::span::SourceFile::new("m.slg", src, 1));
    let e = parse_file(id, src).unwrap_err();
    assert_eq!(e.render(&map), "m.slg:2:7: does not parse: expected a name, found `=`");
}

/// Every error of a text, each as `line:column message`, without the stage that found it.
fn errors(src: &str) -> Vec<String> {
    let mut map = crate::span::SourceMap::new();
    let id = map.add(crate::span::SourceFile::new("m", src, 1));
    let (_, errors) = parse_all(id, src);
    errors.iter().map(|e| e.render(&map).replacen("m:", "", 1).replacen(": does not parse:", "", 1)).collect()
}

/// `src` with the edits of its only error.
fn fixed(src: &str) -> String {
    let (_, errors) = parse_all(FileId(0), src);
    let [e] = errors.as_slice() else { panic!("{src:?} has {} errors: {errors:?}", errors.len()) };
    let mut out = src.to_string();
    for (span, with) in e.edits.iter().rev() {
        out.replace_range(span.lo as usize..span.hi as usize, with);
    }
    out
}

#[test]
fn every_broken_declaration_is_reported_and_the_others_are_read() {
    let src = "fn f( = 2;\ntype A = 1;\nrule 3() = { }\nstate n: Int = 0;\nuse a.b;\nfn g() = 1;";
    let found = errors(src);
    assert_eq!(
        found,
        [
            "1:7 expected a name, found `=`",
            "3:6 expected a name, found number `3`",
            "5:1 expected a declaration, found `use`; a `use` stands above every declaration",
        ]
    );
    let names: Vec<String> = parse_all(FileId(0), src).0.decls.into_iter().map(|d| d.name.name).collect();
    assert_eq!(names, ["A", "n", "g"]);
}

#[test]
fn every_broken_statement_is_reported_wherever_its_block_is() {
    let found = errors(
        "rule f() = {
  foo(1, 2;
  if a b { c(); }
  qux(x => {
    bad bad;
    good();
    worse worse;
  });
  match x {
    A = 1;
    B => 2;
  }
  for x of xs {
    c();
  }
  baz() baz();
}
fn g() = ;",
    );
    assert_eq!(
        found,
        [
            "2:11 expected `)`, found `;`; a `(` before it is not closed",
            "3:8 expected `{`, found name `b`",
            "5:9 expected `;`, found name `bad`",
            "7:11 expected `;`, found name `worse`",
            "10:7 expected `=>`, found `=`; an arm is `pattern => value;`, a lambda `x => value`",
            "13:9 expected `in`, found name `of`; it is `for x in xs { .. }`",
            "16:9 expected `;`, found name `baz`",
            "18:10 expected an expression, found `;`",
        ]
    );
}

#[test]
fn a_block_that_nothing_closes_is_one_error_at_the_block() {
    let found = errors("rule up() = {\n  if n < 3 {\n    n = 1;\n}\n\nrule down() = { n = 0; }\ntype A = ;\n");
    assert_eq!(
        found,
        [
            "6:1 expected `}`, found the declaration `rule down`; no `}` closes `if n < 3 {`",
            "7:10 expected an expression, found `;`",
        ]
    );
    let found = errors("rule up() = {\n  n = 1;\n");
    assert_eq!(found, ["3:1 expected a statement or `}`, found end of input; no `}` closes `rule up() = {`"]);
}

#[test]
fn the_nearest_legal_form_is_offered_with_the_edit_that_makes_it() {
    for (src, message, legal) in [
        (
            "fn f() = { let a = 1\n return a; }",
            "put `;` after `fn f() = { let a = 1`",
            "fn f() = { let a = 1;\n return a; }",
        ),
        ("fn f() = { if (a { b(); } }", "a `(` before it is not closed", "fn f() = { if (a) { b(); } }"),
        ("fn f() -> Int { return 1; }", "a body follows `=`", "fn f() -> Int = { return 1; }"),
        ("fn f(a: Map<Id, List<Int>>) = 1;", "type arguments stand in `[ ]`", "fn f(a: Map[Id, List[Int]]) = 1;"),
        ("fn f(a: Int b: Int) = 1;", "items are separated by `,`", "fn f(a: Int, b: Int) = 1;"),
        ("fn f() = a&&b;", "logic is in words: `a and b`", "fn f() = a and b;"),
        ("fn f() = a || b;", "logic is in words: `a or b`", "fn f() = a or b;"),
        ("fn f() = !a;", "logic is in words: `not a`", "fn f() = not a;"),
        ("fn f() = 5 % 2;", "the remainder is `a mod b`", "fn f() = 5 mod 2;"),
        ("fn f() = 'hi';", "a text stands in double quotes", "fn f() = \"hi\";"),
        ("fn f() = { let mut a = 1; }", "a local that changes is a `var`", "fn f() = { var a = 1; }"),
        ("fn f() = { let a := 1; }", "`=` alone gives a name its value", "fn f() = { let a = 1; }"),
        ("fn f() = { assert a = 1; }", "`==` compares, `=` assigns", "fn f() = { assert a == 1; }"),
        ("fn f() = { a += 1; }", "write `x = x + 1;`", "fn f() = { a = a + 1; }"),
        ("fn f() = { a[b].c -= d - 1; }", "write `x = x + 1;`", "fn f() = { a[b].c = a[b].c - (d - 1); }"),
        ("fn f() = { a++; }", "write `x = x + 1;`", "fn f() = { a = a + 1; }"),
        ("fn f(a: Item[]) = 1;", "a list of them is `List[Item]`", "fn f(a: List[Item]) = 1;"),
        (
            "fn f() = { let g: (Int, Int) -> Int = (a, b) => a + b; }",
            "the type of a function that is kept stands in parentheses",
            "fn f() = { let g: ((Int, Int) -> Int) = (a, b) => a + b; }",
        ),
        ("fn f() = g(|a, b| a.c(b));", "a small function is `x => x + 1`", "fn f() = g((a, b) => a.c(b));"),
        ("fn f() = Cup { size: 1, };", "a value of a record is", "fn f() = Cup(size: 1);"),
        ("fn f() = Size::Small;", "a variant is named alone, `Small`", "fn f() = Small;"),
        ("fn f() = stock::left(1);", "a module's name is followed by a dot", "fn f() = stock.left(1);"),
        ("struct Cup { size: u8, milk: bool }", "there is no `struct` here", "type Cup(size: u8, milk: bool);"),
        ("pub struct Cup {\n  pub size: u8,\n}", "there is no `struct` here", "pub type Cup(\n  size: u8);"),
        ("export interface Cup { size: u8; }", "there is no `interface` here", "pub type Cup(size: u8);"),
        (
            "enum Size {\n  Small,\n  Large { by: u8 },\n}",
            "`type Size = Small | Large;`",
            "type Size =\n  Small |\n  Large(by: u8);",
        ),
        ("fn f() = match a { B(n): n; }", "an arm is `pattern => value;`", "fn f() = match a { B(n) => n; }"),
        ("fn f(c: Cup?) = 1;", "is an `Option[T]`", "fn f(c: Option[Cup]) = 1;"),
        ("fn f() -> List[Cup]? = 1;", "is an `Option[T]`", "fn f() -> Option[List[Cup]] = 1;"),
        ("type Cup(size: Int; milk: Bool; at: Int);", "separated by `,`", "type Cup(size: Int, milk: Bool, at: Int);"),
        ("test t = { assert a == b, \"why\"; }", "carries no text", "test t = { assert a == b; }"),
        ("test t = { assert f(0) == fail No; }", "with an arrow", "test t = { f(0) -> fail No; }"),
        ("fn f() = 5 minutes;", "`5min`", "fn f() = 5min;"),
        ("rule f() = { if (a) b(); }", "stands in braces", "rule f() = { if (a) { b(); } }"),
        ("fn f() = [...xs, 1, 2];", "`xs + [1]`", "fn f() = xs + [1, 2];"),
        ("fn f() = Cup(...c, size: 1);", "`c.with(size: 1)`", "fn f() = c.with(size: 1);"),
        ("fn f() = a > b ? a : b;", "`if c then a else b`", "fn f() = if a > b then a else b;"),
        ("fn f() = { return g(a ? b : c); }", "`if c then a else b`", "fn f() = { return g(if a then b else c); }"),
        ("type Cup = { size: Int; milk: Bool };", "stand in parentheses", "type Cup(size: Int, milk: Bool);"),
        ("type Cup { size: Int, milk: Bool }", "stand in parentheses", "type Cup(size: Int, milk: Bool);"),
        ("type Cup(size: Int, milk?: Bool);", "is an `Option[T]`", "type Cup(size: Int, milk: Option[Bool]);"),
        ("enum Size { Small, Large }", "`type Size = Small | Large;`", "type Size = Small | Large;"),
        ("export const LIMIT: Int = 5;", "lets other modules name it", "pub const LIMIT: Int = 5;"),
        ("let limit = 5;", "of a module is a `const`", "const limit = 5;"),
        ("var limit: Int = 5;", "of a module is a `const`", "state limit: Int = 5;"),
        ("fn f(a: &List[Int]) = 1;", "nothing is borrowed with `&`", "fn f(a: List[Int]) = 1;"),
        ("fn f() = Cup(size = 1);", "is named with `:`", "fn f() = Cup(size: 1);"),
        ("fn f() = match a { B => 1; _ => 2 }", "put `;` after", "fn f() = match a { B => 1; _ => 2; }"),
        ("const a = {\"a\": 1, \"b\": 2};", "a map is `Map(", "const a = Map(\"a\" -> 1, \"b\" -> 2);"),
        ("const a = Map(\"a\": 1);", "a map is `Map(", "const a = Map(\"a\" -> 1);"),
        ("fn f() = n ** 2;", "a power is `n ^ 2`", "fn f() = n ^ 2;"),
        ("fn f() = xs[1:3];", "`xs.drop(1).take(2)`", "fn f() = xs.drop(1).take(2);"),
        ("fn f() = xs[n:];", "`xs.drop(1).take(2)`", "fn f() = xs.drop(n);"),
        ("fn f() = xs[:n];", "`xs.drop(1).take(2)`", "fn f() = xs.take(n);"),
        ("fn f() = xs[1:n];", "`xs.drop(1).take(2)`", "fn f() = xs.drop(1).take(n - 1);"),
        ("fn f() = [x * 2 for x in xs];", "each of a list", "fn f() = xs.map(x => x * 2);"),
        (
            "fn f() = [x.a for x in 0..<n if x > 1];",
            "each of a list",
            "fn f() = (0..<n).filter(x => x > 1).map(x => x.a);",
        ),
        ("fn f() = { return a, b; }", "two values are one pair", "fn f() = { return (a, b); }"),
        ("fn f() = if a { b } else { c };", "`if c then a else b`", "fn f() = if a then b else c;"),
        (
            "fn f() = if a { b } else if d { e } else { c };",
            "`if c then a else b`",
            "fn f() = if a then b else if d then e else c;",
        ),
        ("fn f() = n as f64;", "by a member, `n.float`", "fn f() = n.float;"),
        ("test \"Adds one!\" = { a(); }", "are called by a name", "test adds_one = { a(); }"),
        ("test_adds_up = { a(); }", "its kind, then its name: `test adds_up`", "test adds_up = { a(); }"),
        ("@why(\"a\") law_b(t: Trace[c]) = d;", "then its name: `law b`", "@why(\"a\") law b(t: Trace[c]) = d;"),
        ("pub fn_b(c: Int) -> Int = c;", "then its name: `fn b`", "pub fn b(c: Int) -> Int = c;"),
        ("static mut CUPS: Int = 0;", "`state cups: Int = 0;`", "state CUPS: Int = 0;"),
        (
            "fn f() = { match a { B => return 1; } }",
            "a statement in an arm",
            "fn f() = { match a { B => { return 1; } } }",
        ),
        ("fn f() -> T = { a.b }", "a body gives its value with `return`", "fn f() -> T = { return a.b; }"),
        (
            "rule f() = { for (k, v) in m.entries { a(k, v); } }",
            "a `for` takes one name, and no pattern",
            "rule f() = { for e in m.entries { let k = e.key; let v = e.value; a(k, v); } }",
        ),
        (
            "rule f() = { for Entry(k, _) in a.m.entries { a(\"{k}\"); } }",
            "has `e.key` and `e.value`",
            "rule f() = { for e in a.m.entries { let k = e.key; a(\"{k}\"); } }",
        ),
        (
            "rule f() = { for k, v in m.entries { a(v, by: e); } }",
            "a `for` takes one name, and no pattern",
            "rule f() = { for entry in m.entries { let v = entry.value; a(v, by: e); } }",
        ),
        (
            "rule f() = { for (k, _) in m.entries { a(\"{e} {k}\"); } }",
            "a `for` takes one name, and no pattern",
            "rule f() = { for entry in m.entries { let k = entry.key; a(\"{e} {k}\"); } }",
        ),
        // A comment stays.
        (
            "struct Cup {\n  size: Int, // cl\n  milk: Bool; // or none\n}",
            "there is no `struct` here",
            "type Cup(\n  size: Int, // cl\n  milk: Bool // or none\n);",
        ),
        (
            "enum Size { Small, Large // the last\n}",
            "write `type Size = Small | Large;`",
            "type Size = Small | Large // the last\n;",
        ),
        ("#[derive(Debug)] // why\ntype A = Int;", "a type says nothing of this", " // why\ntype A = Int;"),
        ("fn f() = x is Some(_) // why\n  and b;", "`x.is(Some(n))`", "fn f() = x.is(Some(_)) // why\n  and b;"),
        ("fn f() = xs.filter(x => x.a(1) not in b);", "`not x in xs`", "fn f() = xs.filter(x => not x.a(1) in b);"),
        ("fn f() = { if a and b not in c { d(); } }", "`not x in xs`", "fn f() = { if a and not b in c { d(); } }"),
        ("fn f() = m.get(k) is Some(v) and v > 1;", "`x.is(Some(n))`", "fn f() = m.get(k).is(Some(v)) and v > 1;"),
        ("fn f() = { if not a is Some(n) { b(); } }", "`x.is(Some(n))`", "fn f() = { if not a.is(Some(n)) { b(); } }"),
        ("fn f() = { for (let a of b) { c(); } }", "it is `for x in xs { .. }`", "fn f() = { for a in b { c(); } }"),
        ("fn f() = match a { B -> 1; }", "an arm is `pattern => value;`", "fn f() = match a { B => 1; }"),
        (
            "fn f() = match a { B => 1, C => 2; }",
            "a statement and an arm end in `;`",
            "fn f() = match a { B => 1; C => 2; }",
        ),
    ] {
        let found = errors(src);
        assert!(found.len() == 1 && found[0].contains(message), "{src:?}: {found:?}");
        assert_eq!(fixed(src), legal);
        ok(legal);
    }
}

#[test]
fn an_edit_is_offered_though_the_text_has_another_error_further_on() {
    let (_, errors) = parse_all(FileId(0), "fn f() = a && b && c;");
    let edits: Vec<_> = errors.iter().map(|e| (e.span.lo, e.edits.len())).collect();
    assert_eq!(edits, [(11, 1)]);
    // The next one may begin where the word ends that the parser stopped at.
    assert_eq!(fixed("fn f() {\n  assert!(a);\n}"), "fn f() = {\n  assert!(a);\n}");
}

#[test]
fn a_value_in_a_text_has_no_format() {
    let said = |src: &str| super::parse_expr(FileId(0), src, 0, src.len()).unwrap_err().to_string();
    assert!(said("x:.2f").contains("how many places it has is its type"), "{}", said("x:.2f"));
    assert!(!said("x y").contains("places"), "{}", said("x y"));
}

#[test]
fn a_form_that_is_certain_is_said_though_its_edit_is_not_enough() {
    let found = errors("fn f() = {\n  if a { return 1 }\n  elif b { return 2 }\n}");
    assert!(found[1].ends_with("it is two words: `else if c { .. }`"), "{found:?}");
}

#[test]
fn a_form_that_is_not_certain_comes_without_an_edit() {
    for (src, help) in [
        ("fn f() = { a += 1 }", "write `x = x + 1;`"),
        ("fn f() -> Cup = { size: 1 };", "its type with its fields"),
        ("fn f() = n is Int;", "`x.is(Small)`"),
        ("/* why */ fn f() = 1;", "a comment starts with `//`"),
        ("law l = forall w in ws: w.a;", "`t.states.all(w => w.cups >= 0)`"),
        ("fn f() = xs[:-1];", "`xs.drop(1).take(2)`"),
        ("fn f() = if a { b(); c } else { d };", "`if c then a else b`"),
        ("rule f() = { for (k, v) in m { a(); } }", "`e.key` and `e.value`"),
        ("rule f() = { for Seat(row, no) in seats { a(row); } }", "a `for` takes one name, and no pattern"),
        ("rule f() = { for Seat(row, no) in m.entries { a(row); } }", "a `for` takes one name, and no pattern"),
        ("type M(entries: List[(A, B)]); rule f(m: M) = { for (a, b) in m.entries { c(a); } }", "takes one name"),
        ("fn f() = a + 1 not in b;", "`not x in xs`"),
        ("fn f() = a + b is Some(n);", "`(a + b).is(Some(n))`"),
        // The edit would take a comment away.
        ("rule f() = { for (k, // why\n  v) in m.entries { a(v); } }", "`e.key` and `e.value`"),
        ("fn f() = x is // why\n  Some(_);", "`x.is(Some(n))`"),
        ("fn f() = x not // why\n  in xs;", "`not x in xs`"),
        ("fn f() = { assert a, // why\n  \"b\"; }", "an `assert` carries no text"),
        ("fn f() = xs[1 // why\n  :3];", "`xs.drop(1).take(2)`"),
        ("fn f() = p.0;", "a `match` takes a pair apart"),
        ("fn f() = match n { x if x > 1 => 1; }", "an arm has no condition"),
        ("fn f() = n as u8;", "by a member, `n.float`"),
        ("rule f() = { delete m[1]; }", "`m.remove(key);`"),
        ("fn f() = g(a, b = 1);", "an argument is named with `:`, and `==` compares"),
        ("type A = 1..2;", "`1..=9` has the 9, `1..<9` has not"),
        ("pub @n fn f() = 1;", "notes stand before `pub`"),
    ] {
        let found = errors(src);
        assert!(found.len() == 1 && found[0].contains(help), "{src:?}: {found:?}");
        assert_eq!(fixed(src), src);
    }
    // No form is near: the error says what it found, and nothing it does not know.
    assert_eq!(errors("fn f() = { return 1 2 }"), ["1:21 expected `;`, found number `2`"]);
}

#[test]
fn a_text_nests_a_thousand_deep_and_no_deeper() {
    let n = super::MAX_DEPTH as usize;
    let shapes: [(&str, &str, &str, &str); 12] = [
        ("fn f() = ", "(", "1", ")"),
        ("fn f() = ", "[", "", "]"),
        ("fn f() = ", "g(", "", ")"),
        ("fn f() = ", "not ", "a", ""),
        ("fn f() = ", "- ", "a", ""),
        ("fn f() = ", "a + ", "a", ""),
        ("fn f() = ", "a else ", "a", ""),
        ("fn f() = ", "if a then b else ", "a", ""),
        ("fn f() = ", "x => ", "a", ""),
        ("fn f() = a", ".b", "", ""),
        ("fn f() = { ", "if a { ", "", "} "),
        ("", "handler a { ", "", "} "),
    ];
    for (head, open, middle, close) in shapes {
        let text = |n: usize| {
            let tail = if head.is_empty() {
                ""
            } else if head.ends_with("{ ") {
                "}"
            } else {
                ";"
            };
            format!("{head}{}{middle}{}{tail}", open.repeat(n), close.repeat(n))
        };
        // The stack of a program's first thread, not the smaller one a test gets.
        let read = |n: usize| {
            let src = text(n);
            let parse = move || parse_file(FileId(0), &src).map(|_| ()).map_err(|e| e.message);
            std::thread::Builder::new().stack_size(8 << 20).spawn(parse).unwrap()
        };
        let too_deep = Err("nested more than 1000 deep".to_string());
        for (read, answer) in [(read(n), Ok(())), (read(n + 4), too_deep.clone()), (read(100 * n), too_deep)] {
            assert_eq!(read.join().unwrap(), answer, "{open:?}");
        }
    }
}
