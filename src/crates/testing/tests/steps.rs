//! One run of a check, line by line.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::load_sources;
use spec_lang_testing::{Config, Runner, checks, steps};
use spec_lang_types::Checked;

/// The run that breaks the check `name`, or the only one it has.
fn run(text: &str, name: &str) -> String {
    let p = load_sources(vec![("m".into(), "m.slg".into(), text.into())]).unwrap_or_else(|e| panic!("{}", e.render()));
    let p = Checked::typed(p).unwrap();
    let check = checks(&p.prog).into_iter().find(|c| c.name(&p.prog) == name).unwrap();
    let found = Runner::new(&p, Config::default()).check(check).found;
    steps(&p, Config::default(), check, found.as_ref().map(|f| &f.case)).unwrap()
}

const TANK: &str = "state level: Int = 0;
fn more(n: Int, by: Int) -> Int = if by > 5 then n + 5 else n + by;
@guard(level + by <= 9 else Full)
rule fill(by: 0..=9) = {
  let now = more(level, by: by);
  level = now;
}
fn word(n: Int) -> Text = match n {
  0 => \"none\";
  _ => \"some\";
}
@cases(3 -> \"few\")
fn few(n: Int) -> Text = word(n);
test full = { fill(6); fill(5) -> fail Full; assert level == 6; }
test low(n: 0..=9) = { assert more(n, by: 0) < 4; }
law small(t: Trace[fill]) = t.states.all(w => w.level < 3);
";

#[test]
fn calls_with_what_they_were_given_and_gave_and_what_each_statement_did() {
    assert_eq!(
        run(TANK, "m.full"),
        "\
guard level + by <= 9: true
m.fill(by: 6)
  m.more(n: 0, by: 6)
    if by > 5: true
    = 5
  let now = more(level, by: by);  now 5
  level = now;  now 5
  = ()
guard level + by <= 9: false"
    );
    assert_eq!(
        run(TANK, "m.few case[0]"),
        "m.few(n: 3)\n  m.word(n: 3)\n    takes _ => \"some\";\n    = \"some\"\n  = \"some\""
    );
}

#[test]
fn the_case_that_was_found() {
    assert_eq!(run(TANK, "m.low"), "m.more(n: 4, by: 0)\n  if by > 5: false\n  = 4");
    assert!(run(TANK, "m.small").contains("m.fill(by: 3)"), "{}", run(TANK, "m.small"));
}

#[test]
fn a_long_run_says_how_much_is_left_out() {
    let run = run(
        "fn f(n: Int) -> Int = {\n  var i = 0;\n  while i < n { i = i + 1; }\n  return i;\n}\ntest t = { assert f(500) == 1; }",
        "m.t",
    );
    // The call, `var`, 501 questions, 500 answers and the reply.
    assert_eq!((run.lines().count(), run.lines().last()), (201, Some("... 804 more lines")));
}

/// The numbers it draws are those that broke the law, not others.
#[test]
fn a_run_told_again_draws_what_it_drew() {
    let dice = "state thrown: List[Int];
rule throw() = { thrown.push(random.int(1..=6)); }
law no_pairs(t: Trace[throw]) = t.states.all(w => w.thrown.size != 2 or w.thrown[0] != w.thrown[1]);
";
    let told = run(dice, "m.no_pairs");
    let (_, both) = told.rsplit_once("now [").unwrap();
    let (first, second) = both.split_once(']').unwrap().0.split_once(", ").unwrap();
    assert_eq!(first, second, "{told}");
}
