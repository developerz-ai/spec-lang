//! The checks' runner, as a printed project has it: run here by `bun`, which the repository's own scripts need too.

#![allow(clippy::panic, clippy::expect_used)]

mod support;

use spec_lang_types::Checked;
use std::path::PathBuf;
use support::{bun, lines};

const PROGRAM: &str = r#"
state n: Int = 0;
@cases(1 -> 2, 2 -> 4, 3 -> 7)
fn twice(x: Int) -> Int = x * 2;
rule add(x: 1..=3) = { n = n + x; }
test counts = { add(1); add(2) -> (); assert n == 3; }
test any(t: Text, xs: List[Int]) = { assert xs.size >= 0 and "{t}" == t; }
law grows(t: Trace[add]) = t.steps.all(it.before.n < it.after.n);
"#;

/// The project of a program's checks, written where the test named `test` may run it.
fn project(test: &str, source: &str) -> PathBuf {
    project_of(test, &[("m", source)])
}

/// As [`project`], of several modules, each a name and a source.
fn project_of(test: &str, modules: &[(&str, &str)]) -> PathBuf {
    let sources = modules.iter().map(|(m, s)| (m.to_string(), format!("{m}.slg"), s.to_string())).collect();
    let program = spec_lang_ir::load_sources(sources).unwrap_or_else(|f| panic!("{}", f.render()));
    let lir = spec_lang_lir::lower(&Checked::typed(program).expect("it has types")).expect("it lowers");
    support::project(test, &lir)
}

#[test]
fn a_shard_runs_its_checks_and_the_shards_together_run_all() {
    let dir = project("shards", PROGRAM);
    let all = lines(&bun(&dir, &["test/run.ts"]));
    assert_eq!(all.len(), 6, "{all:?}");
    assert!(all[2].contains("\"status\":\"fail\"") && !all[2].contains("digest"), "{all:?}");
    assert_eq!(all.iter().filter(|l| l.contains("\"status\":\"pass\",\"digest\":\"")).count(), 5, "{all:?}");

    let shards = ["0/2", "1/2", "6/7"].map(|s| bun(&dir, &["test/run.ts", "--shard", s]));
    let expected = [0, 1].map(|i| all.iter().skip(i).step_by(2).cloned().collect::<Vec<_>>());
    assert_eq!([lines(&shards[0]), lines(&shards[1])], expected);
    // The third row is wrong, and nobody has a seventh check: a part is as red as what it ran.
    assert!(shards[2].stdout.is_empty());
    assert_eq!(shards.map(|out| out.status.code()), [Some(1), Some(0), Some(0)]);
}

/// The engine finishes both, with its budget nearly spent: a turn of `fill` takes six steps of its 20,000,000, and `wide`
/// makes 4,700,000 calls.
#[test]
fn what_the_engine_finishes_is_not_stopped_for_its_turns_or_calls() {
    let source = r"
fn fill(n: Int) -> Int = { var xs: List[Int] = []; while xs.size < n { xs.push(0); } return xs.size; }
fn wide(n: Int) -> Int = if n == 0 then 0 else a(n);
fn a(n: Int) -> Int = b(n);
fn b(n: Int) -> Int = c(n);
fn c(n: Int) -> Int = d(n);
fn d(n: Int) -> Int = e(n);
fn e(n: Int) -> Int = f(n);
fn f(n: Int) -> Int = both(n);
fn both(n: Int) -> Int = wide(n - 1) + wide(n - 1);
test turns = { fill(3300000) -> 3300000; }
test calls = { wide(19) -> 0; }
";
    let out = bun(&project("long", source), &["test/run.ts"]);
    assert_eq!(out.status.code(), Some(0), "{:?}", lines(&out));
}

#[test]
fn a_mistake_in_the_printed_code_is_a_red_line_and_the_exit_code() {
    let dir = project(
        "planted",
        "fn twice(x: Int) -> Int = x * 2;\ntest four = { twice(2) -> 4; }\ntest six = { twice(3) -> 6; }",
    );
    assert_eq!(bun(&dir, &["test/run.ts"]).status.code(), Some(0));
    let module = dir.join("src/m.ts");
    let printed = std::fs::read_to_string(&module).expect("the module");
    assert_eq!(printed.matches("rt.mul(x, 2n)").count(), 1, "{printed}");
    std::fs::write(&module, printed.replace("rt.mul(x, 2n)", "rt.add(x, 2n)")).expect("write");

    let out = bun(&dir, &["test/run.ts"]);
    assert_eq!(out.status.code(), Some(1));
    let said = lines(&out);
    assert!(said[0].starts_with(r#"{"check":"m.four","status":"pass","digest":""#), "{said:?}");
    assert_eq!(said[1..], [r#"{"check":"m.six","status":"fail","why":"the step gave 5"}"#]);
    let gate = String::from_utf8_lossy(&bun(&dir, &["test"]).stderr).into_owned();
    assert!(gate.contains("the step gave 5") && gate.contains("1 fail"), "{gate}");
}

/// A hole is work that is left. A foreign body runs in the app alone, so nothing is wrong with a check that needs one.
#[test]
fn a_hole_is_red_and_a_foreign_body_is_not() {
    let code = |test: &str, source: &str, why: &str| {
        let out = bun(&project(test, source), &["test/run.ts"]);
        let said = lines(&out);
        assert!(said[0].starts_with(&format!(r#"{{"check":"m.t","status":"blocked","why":"{why}"#)), "{said:?}");
        out.status.code()
    };
    let hole = "fn f() -> Int = ?later;\ntest t = { f() -> 1; }";
    assert_eq!(code("hole", hole, "F-BLOCKED: reached ?later"), Some(1));
    let foreign = "fn f() -> Int = foreign c \"f\";\ntest t = { f() -> 1; }";
    assert_eq!(code("foreign", foreign, "B-FOREIGN: reached m.f"), Some(0));
}

#[test]
fn a_reason_says_no_value_where_one_has_a_label() {
    let source = r#"
type User(@pii mail: Text);
state users: List[User] = [];
rule add(@pii mail: Text) = { users.push(User(mail)); }
test t = { add("ana at home"); users[0].mail -> "bo"; }
"#;
    let said = lines(&bun(&project("hidden", source), &["test/run.ts"]));
    assert_eq!(said, [r#"{"check":"m.t","status":"fail","why":"not said, for the program has values with a label"}"#]);
}

#[test]
fn an_option_changes_what_is_drawn_and_a_wrong_one_is_a_usage_error() {
    let dir = project("options", PROGRAM);
    let any = |args: &[&str]| lines(&bun(&dir, &[&["test/run.ts"], args].concat())).swap_remove(4);
    assert_eq!(any(&[]), any(&["--seed", "0", "--runs", "100"]));
    assert_ne!(any(&[]), any(&["--seed", "1"]));
    assert_ne!(any(&[]), any(&["--runs", "7"]));

    for wrong in [&["--shard", "2/2"][..], &["--shard", "1"], &["--runs"], &["--runs", "-1"], &["--sed", "1"], &["x"]] {
        let out = bun(&dir, &[&["test/run.ts"], wrong].concat());
        assert_eq!(out.status.code(), Some(2), "{wrong:?}");
        assert!(out.stdout.is_empty() && String::from_utf8_lossy(&out.stderr).starts_with("usage: "), "{wrong:?}");
    }
}

#[test]
fn a_digest_is_fnv_1a_over_lines() {
    let dir = project("digest", PROGRAM);
    let script = r#"
import { Digest } from "./test/support/digest.ts";
for (const lines of [[], ["true"], ["n = 2", "fail Missing", "board.next_no = 3"], ['t = "é😀"']]) {
  const digest = new Digest();
  for (const line of lines) digest.line(line);
  console.log(digest.hex());
}
"#;
    let vectors = ["cbf29ce484222325", "8c178da7271cb65d", "ac781f2d3272f319", "c3246ce1a0f63f07"];
    assert_eq!(lines(&bun(&dir, &["-e", script])), vectors);
}

/// `head([])` refuses, which `else` handles; an Int past 128 bits ends the check, which nothing does. In each of these
/// the overflow comes first, or its result would come back into range.
#[test]
fn an_overflow_ends_a_check_where_it_is_computed() {
    let bodies = [
        "[LIMIT + 1, head([])].size",
        "Set(LIMIT + 1, head([])).size",
        "Map(LIMIT + 1 -> head([])).size",
        "Map(1 -> LIMIT + 1, head([]) -> 1).size",
        "Pair(LIMIT + 1, b: head([])).b",
        "Pair(1, b: 2).with(a: LIMIT + 1, b: head([])).b",
        "{ let v = Left(LIMIT + 1, b: head([])); return 1; }",
        "{ let v = (LIMIT + 1, head([])); return 1; }",
        "\"{LIMIT + 1} {head([])}\".size",
        "{ let x = LIMIT + 1; return head([]); }",
        "{ LIMIT + 1; return head([]); }",
        "{ var xs = [1]; xs[5] = LIMIT + 1; return 1; }",
        "if LIMIT + 1 in [head([])] then 1 else 2",
        "LIMIT + 1 - 1",
        "0 - LIMIT - 2 + LIMIT",
        "LIMIT * 2 - LIMIT",
        "-(0 - LIMIT - 1) - 1",
        "[LIMIT, 1, 0 - 5].sum()",
        "[1, 2, 3].sum(x => if x == 1 then LIMIT else if x == 2 then 1 else head([]))",
        "2 ^ 127",
        "1 shl 127",
    ];
    let mut source = String::from(
        "const LIMIT = 170141183460469231731687303715884105727;\ntype Pair(a: Int, b: Int);\n\
         type Either = Left(a: Int, b: Int) | Right;\nfn head(xs: List[Int]) -> Int = xs[0];\n\
         test the_limit_is_an_int = { assert LIMIT - 1 + 1 == LIMIT and 0 - LIMIT - 1 < 0 - LIMIT; }\n",
    );
    for (i, body) in bodies.iter().enumerate() {
        source += &format!("fn f{i}() -> Int = {body};\ntest t{i} = {{ assert (f{i}() else 1) != 2; }}\n");
    }
    let source = source.replace("};\n", "}\n");
    let checks = lines(&bun(&project("overflow", &source), &["test/run.ts"]));
    assert_eq!(checks.len(), bodies.len() + 1);
    assert!(checks[0].contains("\"pass\""), "{}", checks[0]);
    for (body, check) in bodies.iter().zip(&checks[1..]) {
        assert!(check.contains("\"fail\""), "{body}: {check}");
    }
}

/// Every name a printed file uses for itself, and some it gives values it holds.
const OWN: &[&str] = &[
    "w",
    "rt",
    "check",
    "a",
    "r",
    "v",
    "fx",
    "world",
    "world_type",
    "world_value",
    "states",
    "program",
    "pretend",
    "suite",
    "checks",
    "tests",
    "app",
    "value",
    "left",
    "right",
    "subject",
    "reply",
    "item",
    "key",
    "inner",
    "saved",
    "undefined",
    "big_int",
    "handlers",
    "_1",
    "w_tests",
];

/// What a program declares under such a name keeps its own: a local, read or not, of every kind; a declaration; a test;
/// a module.
#[test]
fn no_name_of_a_program_meets_one_of_the_output() {
    let mut m = String::from("use names;\nstate count: Int = 0;\ntype Pair(x: Int, y: Int);\n");
    let mut names = String::from("state kept: Int = 5;\n");
    let mut modules = Vec::new();
    for (i, n) in OWN.iter().enumerate() {
        names += &format!("pub fn {n}() -> Int = {i};\ntype T{i} = Int where self >= {n}() - {i};\n");
        names += &format!("pub rule {n}_(x: T{i} = 1) -> Int = kept + {n}();\n");
        // A default reads the arguments before it from `a`.
        let one = if *n == "a" { "b" } else { "a" };
        m += &format!(
            r#"
fn read_{i}({n}: Int, {n}_: Int) -> Int = {{
  var sum = {n} * 10 + {n}_;
  for {n}2 in [1, 2] {{ let {n}3 = {n}2; sum = sum + {n}3; }}
  sum = sum + [1, 2].map({n}4 => {n}4 + {n}).sum();
  return match Some({n}) {{ Some({n}5) => sum + {n}5; none => 0; }}
}}
fn unread_{i}({n}: Int, {n}_: Int) -> Int = {{
  let {n}2 = 1;
  for {n}3 in [1, 2] {{ let {n}4 = 1; }}
  let ones = [1, 2].map({n}5 => 1).sum();
  return match Some(1) {{ Some({n}6) => ones + 1; none => 0; }}
}}
@uses(count.write)
@guard({n} > 0 else Low)
rule write_{i}({n}: Int, {n}_: Int = {n} + 1) -> Int = {{
  let {n}2 = count;
  let {n}3 = 1;
  count = {n} + {n}_;
  for {n}4 in [1] {{ count = count + 1; }}
  return {n}2 + count;
}}
rule still_{i}({n}: Int) -> Int = {{ let {n}2 = 1; return 1; }}
test quiet_{i} = {{ let {n} = 1; }}
@cases(1 -> 7, (1, [2]) -> 3)
test row_{i}({n}: Int, {n}_: List[Int] = [1, 2].map({one} => {one} + {n} + count) + [{n}]) -> Int = {{
  let {n}2 = Pair(1, y: 2);
  return {n}_.sum() + {n}2.x + [{n}].map({n}3 => {n}3 * {n}).sum() - {n};
}}
test locals_{i} = {{
  let {n}2 = 3;
  read_{i}(1, {n}_: 2) -> 21;
  unread_{i}(1, {n}_: 2) -> 3;
  write_{i}({n}2) -> 8;
  write_{i}(0) -> fail Low;
  still_{i}(0) -> 1;
  names.{n}() -> {i};
  names.{n}_() -> {};
}}
"#,
            i + 5
        );
        modules.push(((*n).to_string(), format!("pub fn get() -> Int = {i};\ntest {n} = {{ get() -> {i}; }}\n")));
    }
    // Nothing shadows in spec-lang, so what uses a module of that name stands apart from the locals.
    let used: Vec<(usize, &&str)> = OWN.iter().enumerate().filter(|(_, n)| **n != "_1").collect();
    let mut uses: String = used.iter().map(|(_, n)| format!("use {n};\n")).collect();
    uses.extend(used.iter().map(|(i, n)| format!("test reaches_{i} = {{ {n}.get() -> {i}; }}\n")));
    let mut all = vec![("m", m.as_str()), ("names", names.as_str()), ("uses", uses.as_str())];
    all.extend(modules.iter().map(|(n, s)| (n.as_str(), s.as_str())));
    let checks = lines(&bun(&project_of("names", &all), &["test/run.ts"]));
    assert_eq!(checks.len(), OWN.len() * 6 - 1, "{checks:?}");
    let failed: Vec<&String> = checks.iter().filter(|c| !c.contains("\"pass\"")).collect();
    assert!(failed.is_empty(), "{failed:#?}");
}

/// Two pretends whose classes would be called like the handler's type and like the one that answers unasked; what one is
/// told it keeps, for another test that starts from there, also where no operation reads it.
#[test]
fn a_test_names_who_answers_whatever_it_is_called() {
    let source = r#"
@uses(bell.write, bell.read)
handler bell {
  @uses(bell.write)
  rule ring(times: Int);
  @uses(bell.read)
  fn rung -> Int;
}
handler Pretend(at: Int, rings: mut List[Int] = []) = {
  bell.ring(times) -> rings.push(times);
  bell.rung -> at + rings.size;
}
handler Handler(why: Text, rings: mut List[Int] = [7]) = {
  bell.ring(times) -> rings.push(times);
  bell.rung -> rings.size;
}
@uses(bell.write)
rule call(times: Int) = { bell.ring(times); }
@given(Pretend(5))
test five_and_one = { call(1); assert bell.rung == 6; }
@given(Handler("nobody asks"))
test one_and_one = { call(1); assert bell.rung == 2; }
test nobody = { call(1); }
"#;
    let dir = project("answers", source);
    let status = |line: &String| line.split_once("\"status\":\"").map(|(_, s)| s[..4].to_string());
    let said = lines(&bun(&dir, &["test/run.ts"]));
    assert_eq!(said.iter().filter_map(status).collect::<Vec<_>>(), ["pass", "pass", "fail"], "{said:?}");
    let pretend = std::fs::read_to_string(dir.join("test/pretend.ts")).expect("the pretends");
    let keeps = |line| assert!(pretend.contains(line), "{line}: {pretend}");
    ["constructor(why: string)", "return [this.#why, this.#rings];"].into_iter().for_each(keeps);
}

/// A draw takes one value in eight from the constants its check mentions: they are the same at each.
#[test]
fn the_constants_a_check_draws_from_are_looked_at_once() {
    let source = "type Room(no: Int, name: Text);
const HALL: Room = Room(1, name: \"hall\");
test some(rooms: List[Room]) = { assert HALL.no == 1 and rooms.size >= 0; }";
    let script = r#"
import { suite } from "./test/checks.ts";
import { Runner } from "./test/support/checks.ts";
let looked = 0;
const mentions = Object.fromEntries(
  Object.entries(suite.mentions).map(([id, m]) => [id, { ...m, consts: (w) => (looked++, m.consts(w)) }]),
);
console.log(new Runner({ ...suite, mentions }).property("m.some"), looked);
"#;
    assert_eq!(support::script(&project("constants", source), "looked.ts", script), ["pass 1"]);
}

/// What two tests leave is put together where they speak of different modules; where they do not, nobody guesses. What a
/// rule has answered in one of them it still answers.
#[test]
fn two_worlds_that_differ_in_one_module_start_no_test() {
    let source = "state lit: List[Int] = [];
rule light(n: Int) = { lit.push(n); }
test one = { light(1); }
test two = { light(2); }
test one_again = { light(1); }
@given(one, one_again) test the_same = { assert lit == [1]; }
@given(one, two) test both = { assert lit.size > 0; }
@idempotent(no) rule how_many(no: Int) -> Int = lit.size;
test asked = { how_many(1) -> 0; }
@given(asked) test answered = { light(1); how_many(1) -> 0; how_many(2) -> 1; }
@given(asked, one) test answered_and_lit = { how_many(1) -> 0; how_many(2) -> 1; }";
    let script = r#"
import { suite } from "./test/checks.ts";
import { Runner } from "./test/support/checks.ts";
const runner = new Runner(suite);
for (const id of ["m.the_same", "m.both", "m.answered", "m.answered_and_lit"]) {
  try {
    console.log(runner.test(id));
  } catch (e) {
    console.log(e.code);
  }
}
"#;
    let said = support::script(&project("worlds", source), "worlds.ts", script);
    assert_eq!(said, ["pass", "E-WORLD", "pass", "pass"]);
}
