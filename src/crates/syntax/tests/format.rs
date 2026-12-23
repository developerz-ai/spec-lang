//! The layout, form by form, and the laws of the formatter over every
//! spec-lang text of the repository.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod support;

use spec_lang_syntax::{format, parse_all, parse_file};
use support::{FILE, laws, texts};

#[test]
fn every_text_of_the_repository_keeps_its_words_its_comments_and_its_tree() {
    let texts = texts();
    // The few that are there because they do not parse have no layout.
    let parsed: Vec<_> = texts.iter().filter(|(_, text)| parse_file(FILE, text).is_ok()).collect();
    assert!(parsed.len() * 20 > texts.len() * 19, "only {} of {} texts parse", parsed.len(), texts.len());
    let broken: Vec<String> =
        parsed.iter().filter_map(|(name, text)| laws(text).err().map(|law| std::format!("{name}: {law}"))).collect();
    assert!(broken.is_empty(), "{}", broken.join("\n\n"));
}

/// `src` is printed as `layout`, which is not changed again.
fn prints(src: &str, layout: &str) {
    let new = format(FILE, src).unwrap_or_else(|e| panic!("{}\n{src}", e[0]));
    assert!(new == layout, "--- wanted\n{layout}\n--- printed\n{new}");
    laws(src).unwrap();
}

#[test]
fn notes_stand_on_lines_of_their_own_and_a_parameter_keeps_its_own() {
    prints(
        r#"@why("one") @uses(out.write) @cases(1 -> 2) pub rule r(@secret key: Text, @on(tick) n: Int = 1) = { f(); }"#,
        r#"@why("one")
@uses(out.write)
@cases(1 -> 2)
pub rule r(@secret key: Text, @on(tick) n: Int = 1) = {
  f();
}
"#,
    );
}

#[test]
fn a_note_that_does_not_fit_breaks_by_what_it_holds() {
    prints(
        r#"@why("a text has no break in it, so this line is as long as the reason that somebody wrote down in it")
@cases((1, 2) -> "a row of a table", (3, 4) -> "another row of a table", (5, 6) -> "one more row of it")
@uses(stage.write, ticks.write, player.write, taken.write, crawlers.write, lives.write, mode.write, out.write)
rule r() = {}"#,
        r#"@why("a text has no break in it, so this line is as long as the reason that somebody wrote down in it")
@cases(
  (1, 2) -> "a row of a table",
  (3, 4) -> "another row of a table",
  (5, 6) -> "one more row of it",
)
@uses(
  stage.write, ticks.write, player.write, taken.write, crawlers.write, lives.write, mode.write,
  out.write,
)
rule r() = {}
"#,
    );
}

#[test]
fn a_block_of_one_statement_stays_on_the_line_and_else_if_opens_every_branch() {
    prints(
        "rule r() = { if a { f(); } if a { f(); } else { g(); } if a { f(); g(); }
if a { f(); } else if b { g(); } else { h(); } while a { } for x in xs { if x { f(); } } }",
        "rule r() = {
  if a { f(); }
  if a { f(); } else { g(); }
  if a {
    f();
    g();
  }
  if a {
    f();
  } else if b {
    g();
  } else {
    h();
  }
  while a {}
  for x in xs {
    if x { f(); }
  }
}
",
    );
}

#[test]
fn a_header_that_breaks_leaves_the_brace_a_line_of_its_own() {
    prints(
        "rule r() = {
  if not (gem.no in taken) and geom.touches(physics.body(at), b: geom.around(gem.at, half: gem_size)) { f(); }
  for x in [first_of_the_names, second_of_the_names, third_of_the_names, fourth_of_the_names, fifth] { f(); }
  while waiting_lines.values.filter(line => line.is_waiting_for_its_turn).any(line => line.at <= now()) { f(); }
}",
        "rule r() = {
  if not (gem.no in taken)
    and geom.touches(physics.body(at), b: geom.around(gem.at, half: gem_size))
  {
    f();
  }
  for x in [
    first_of_the_names, second_of_the_names, third_of_the_names, fourth_of_the_names, fifth,
  ] {
    f();
  }
  while waiting_lines.values
    .filter(line => line.is_waiting_for_its_turn)
    .any(line => line.at <= now())
  {
    f();
  }
}
",
    );
}

#[test]
fn every_arm_has_a_line() {
    prints(
        "fn f(m: M) -> Int = match m { A | B(_) => 1; C => { return 2; } D => match n { E => 3; } F => {} }",
        "fn f(m: M) -> Int = match m {
  A | B(_) => 1;
  C => { return 2; }
  D => match n {
    E => 3;
  }
  F => {}
}
",
    );
}

#[test]
fn a_comment_stays_at_what_it_is_about() {
    prints(
        "// the file

use a; // why
// about f
fn f() = { // opens
   // first


   // second
   let a = 1; // one
   let long = 2;   // two
   g(a, // of a
     // of b
     b);
   if a { f();
     // in the block
   }
   // before the brace
}
fn h() = {
// nothing yet
}
type A = 1..=9; type B; // last
// the end",
        "// the file

use a; // why

// about f
fn f() = { // opens
  // first

  // second
  let a = 1;    // one
  let long = 2; // two
  g(
    a, // of a
    // of b
    b,
  );
  if a {
    f();
    // in the block
  }
  // before the brace
}

fn h() = {
  // nothing yet
}

type A = 1..=9;
type B; // last
// the end
",
    );
}

#[test]
fn an_empty_line_stands_around_what_takes_several_and_is_kept_between_others() {
    prints(
        "use b;
use a;
type A = 1..=9;
type B = 1..=2;



type C;
@why(\"c\")
state c: Int = 0;
state d: Int = 0;
// about g
fn g() = { a = 1;

b = 2; }
// left alone

state e: Int = 0;",
        "use b;
use a;

type A = 1..=9;
type B = 1..=2;

type C;

@why(\"c\")
state c: Int = 0;

state d: Int = 0;

// about g
fn g() = {
  a = 1;

  b = 2;
}
// left alone

state e: Int = 0;
",
    );
}

#[test]
fn symbols_become_words_but_for_the_ones_ascii_has_not() {
    prints(
        "const a: Bool = ¬x ∧ y ∨ z ⇒ w ∈ v;
const b = 5×3÷2±1;
const c = n≠1∧n≤2∧n≥3;
const d: Vec3[m/s²] = (0, 9.81, 0)[m / s²];
const e = (x)→5µs;
const f = 21.5°C + x² + y³ + z^2 - -1;
const g = - -1;",
        "const a: Bool = not x and y or z implies w in v;
const b = 5 * 3 / 2 ± 1;
const c = n != 1 and n <= 2 and n >= 3;
const d: Vec3[m/s²] = (0, 9.81, 0)[m/s²];
const e = (x) -> 5us;
const f = 21.5°C + x² + y³ + z ^ 2 - -1;
const g = - -1;
",
    );
}

#[test]
fn a_claim_has_a_line_and_implies_ends_one() {
    prints(
        "law a(t: T) = t.ok;
law b(t: Trace[fill | drain]) = t.steps.all(s => s.event.is(fill(_)) and s.reply.is(Ok(_)) ⇒ s.after.level == s.before.level + s.event.n);",
        "law a(t: T) =
  t.ok;

law b(t: Trace[fill | drain]) =
  t.steps.all(s => s.event.is(fill(_)) and s.reply.is(Ok(_)) implies
    s.after.level == s.before.level + s.event.n);
",
    );
}

#[test]
fn an_expression_breaks_at_its_loosest_operators() {
    prints(
        "type Draw = Cube(box: Box, color: Rgb) | Wires(box: Box, color: Rgb) | Mesh(asset: Asset, at: Vec3, yaw: 0..=359);
type Percent = Int where self >= the_least_a_percentage_can_be and self <= the_most_a_percentage_can_be;
fn a() = if n mod 15 == 0 then \"FizzBuzz\" else if n mod 3 == 0 then \"Fizz\" else if n mod 5 == 0 then \"Buzz\" else \"\";
fn b() = http.call(url, body: batch, attempt: run.attempt, timeout: half_a_minute) else fail Unreachable;
fn c() = tasks.values.filter(t => (all or t.status == Open) and has_tag(t, tag: tag)).sort(t => rank(t)).take(100);
fn d() = accounts.values.map(account => account.balance_at_the_end_of_the_month(month, year)).sum() + fees;",
        "type Draw =
  Cube(box: Box, color: Rgb)
  | Wires(box: Box, color: Rgb)
  | Mesh(asset: Asset, at: Vec3, yaw: 0..=359);

type Percent = Int
  where self >= the_least_a_percentage_can_be and self <= the_most_a_percentage_can_be;

fn a() =
  if n mod 15 == 0 then \"FizzBuzz\"
  else if n mod 3 == 0 then \"Fizz\"
  else if n mod 5 == 0 then \"Buzz\"
  else \"\";

fn b() =
  http.call(url, body: batch, attempt: run.attempt, timeout: half_a_minute) else fail Unreachable;

fn c() = tasks.values
  .filter(t => (all or t.status == Open) and has_tag(t, tag: tag))
  .sort(t => rank(t))
  .take(100);

fn d() =
  accounts.values.map(account => account.balance_at_the_end_of_the_month(month, year)).sum() + fees;
",
    );
}

#[test]
fn a_list_is_on_one_line_or_has_one_item_a_line() {
    prints(
        "const a = f(1, 2);
const b = f(1, 2,);
const c = (1,);
const d = [Point(10, y: 20, z: 30, name: \"first\"), Point(10, y: 20, z: 30, name: \"second\"), Point(1)];
const e = store.insert(Delivery(id, org: endpoint.org, endpoint: endpoint.id, seq: mine.size + 1, ok: true));
const g = [100000, 200000, 300000, 400000, 500000, 600000, 700000, 800000, 900000, 100000, 1100000, 1200000];
const h = [(first_name, second_name), (third_name, fourth_name), (fifth_name, sixth_name), (a, b), (c, d)];
app Todo(rules: [board.add, board.list, board.done, board.reopen, board.rename, board.remove, board.clear]);",
        "const a = f(1, 2);

const b = f(
  1,
  2,
);

const c = (1,);

const d = [
  Point(10, y: 20, z: 30, name: \"first\"),
  Point(10, y: 20, z: 30, name: \"second\"),
  Point(1),
];

const e = store.insert(Delivery(
  id,
  org: endpoint.org,
  endpoint: endpoint.id,
  seq: mine.size + 1,
  ok: true,
));

const g = [
  100000, 200000, 300000, 400000, 500000, 600000, 700000, 800000, 900000, 100000, 1100000, 1200000,
];

const h = [
  (first_name, second_name),
  (third_name, fourth_name),
  (fifth_name, sixth_name),
  (a, b),
  (c, d),
];

app Todo(rules: [
  board.add, board.list, board.done, board.reopen, board.rename, board.remove, board.clear,
]);
",
    );
}

#[test]
fn a_line_has_a_hundred_columns_and_not_one_more() {
    let name = |n: usize| "n".repeat(n);
    let line = std::format!("const a = f(b, {});\n", name(100 - "const a = f(b, );".len()));
    assert_eq!(line.trim_end().len(), 100);
    prints(&line, &line);
    let longer = line.replace("n)", "nn)");
    prints(&longer, &longer.replace("= f(", "=\n  f("));
}

#[test]
fn an_empty_text_stays_empty_and_a_broken_one_gives_every_error() {
    prints("", "");
    prints("\n\n", "");
    prints("// only this", "// only this\n");
    let src = "fn f( = 1;\nfn g() = ;\n";
    assert_eq!(format(FILE, src).unwrap_err(), parse_all(FILE, src).1);
}
