//! Which mutants a text has: each kind of mistake once, where it can be made, and nowhere else.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::{Program, load_sources};
use spec_lang_mutate::{Mutant, changes, denials, repairs};

fn load(text: &str) -> Program {
    load_sources(vec![("m".into(), "m.slg".into(), text.into())]).unwrap_or_else(|e| panic!("{}", e.render()))
}

/// `edge: <= | <` for each mutant of the declaration `name`.
fn said(text: &str, name: &str, of: fn(&Program, spec_lang_ir::DeclRef) -> Vec<Mutant>) -> Vec<String> {
    let p = load(text);
    let mutants = of(&p, p.find_decl(name).unwrap());
    mutants.iter().map(|m| format!("{}: {} | {}", m.op.as_str(), m.was(&p), m.text)).collect()
}

fn of_fn(signature: &str, body: &str) -> Vec<String> {
    said(
        &format!("type Two = A | B | C(n: Int);\nfn g(x: Int, y: Int) -> Int = x;\nfn f{signature} = {body};\n"),
        "m.f",
        changes,
    )
}

#[test]
fn an_expression() {
    assert_eq!(of_fn("(x: Int) -> Bool", "x < 5"), ["edge: < | <=", "negate: < | >=", "number: 5 | 6"]);
    assert_eq!(of_fn("(x: Int) -> Bool", "0 <= x < 9").len(), 6, "each sign of a chain");
    assert_eq!(of_fn("(x: Int) -> Bool", "x == x"), ["negate: == | !="]);
    assert_eq!(of_fn("(x: Int) -> Bool", "x in [x]"), ["negate: x in [x] | (not (x in [x]))"]);
    assert_eq!(
        of_fn("(a: Bool, b: Bool) -> Bool", "a and b"),
        ["logic: and | or", "logic: a and b | (a)", "logic: a and b | (b)"]
    );
    assert_eq!(of_fn("(a: Bool) -> Bool", "not a"), ["negate: not a | a"]);
    assert_eq!(of_fn("(a: Bool, b: Bool) -> Bool", "(not a) == b")[1..], ["negate: not a | a"], "brackets stay");
    assert_eq!(of_fn("(x: Int) -> Int", "x + x"), ["arithmetic: + | -"]);
    assert_eq!(of_fn("(x: Int) -> Int", "x * x"), ["arithmetic: * | +"]);
    assert_eq!(of_fn("() -> Bool", "true"), ["bool: true | false"]);
    assert_eq!(of_fn("() -> Text", "\"\""), ["text: \"\" | \"?\""]);
    assert_eq!(of_fn("() -> Text", "\"a\""), ["text: \"a\" | \"\""]);
    assert_eq!(of_fn("() -> Two", "A"), ["variant: A | B"]);
    assert_eq!(of_fn("() -> Two", "B"), ["variant: B | A"], "C carries a number");
    assert_eq!(of_fn("(x: Int) -> Int", "g(x, 1)"), ["arguments: x, 1 | 1, x", "number: 1 | 2"]);
    assert_eq!(of_fn("(x: Int) -> Int", "g(x, x)"), [""; 0], "the same either way");
    assert_eq!(of_fn("(xs: List[Int]) -> Bool", "xs.all(it > it)")[0], "method: all | any");
    let turned = ["negate: a | not (a)"];
    assert_eq!(of_fn("(a: Bool, x: Int) -> Int", "if a then x else -x"), turned);
    assert_eq!(of_fn("(x: Int) -> Int", "if x == x then x else -x"), ["negate: == | !="], "said once");
}

#[test]
fn a_function_that_takes_and_gives_the_same() {
    let text = "fn add(a: Int, b: Int) -> Int = a;
pub fn sub(a: Int, b: Int) -> Int = a;
fn less(a: Int, b: Int) -> Bool = true;
fn double(a: Int) -> Int = add(a, b: a);
fn none(a: Int) -> Int = double(a);";
    assert_eq!(said(text, "m.double", changes), ["function: add | sub"]);
    assert_eq!(said(text, "m.none", changes), [""; 0], "it would call itself");
    assert_eq!(said(text, "m.double", repairs), [""; 0]);
}

#[test]
fn a_rule() {
    let text = "state n: Int = 0;
@guard(a else No, not a else Never)
rule r(a: Bool) = {
  let m = n;
  if a { return; }
  n = m;
  return;
}";
    let want = [
        "guard gone: a | true",
        "negate: a | not (a)",
        "guard order: a else No, not a else Never | not a else Never, a else No",
        "guard gone: not a | true",
        "negate: not a | a",
        "statement gone: if a { return; } | ",
        "negate: a | not (a)",
        "statement gone: n = m; | ",
        // Neither `return` stands before another statement of its block.
    ];
    assert_eq!(said(text, "m.r", changes), want);
}

/// Every mistake is made in who may call, and no mend is looked for there.
#[test]
fn who_may_call() {
    let rest = "@guard(n > 0 else No)\nrule r(by: Int) = { return; }";
    let text = &format!("state n: Int = 0;\n@access(by == 1)\n@access(true)\n{rest}");
    let access = [
        "guard gone: by == 1 | true",
        "negate: == | !=",
        "number: 1 | 2",
        "guard order: by == 1)\n@access(true | true)\n@access(by == 1",
        "negate: true | not (true)",
    ];
    let all = said(text, "m.r", changes);
    assert_eq!(all[..access.len()], access);
    let open = said(&format!("state n: Int = 0;\n{rest}"), "m.r", repairs);
    assert!(!open.is_empty());
    assert_eq!(said(text, "m.r", repairs), open);
}

/// A flow has a legal move less, or one that everybody may make. Neither mends anything.
#[test]
fn what_may_follow_what() {
    let text = "type Status = Open | Done;
type Task(status: Status);
state tasks: Map[Int, Task];
fn boss(by: Int) -> Bool = by == 1;
rule close(by: Int, id: Int) = { tasks[id].status = Done; }
@edge(Open -> Done, via: close, by: boss)
flow Life(at: Task.status);";
    let edge = "@edge(Open -> Done, via: close, by: boss)";
    assert_eq!(said(text, "m.Life", changes), [format!("edge gone: {edge} | "), "guard gone: , by: boss | ".into()]);
    assert_eq!(said(text, "m.Life", repairs), [""; 0]);
}

/// Somebody may do more with a row, or less, and who that is stays as it was. Nothing is mended there, nor in the `fn`
/// that says who.
#[test]
fn what_may_be_done_with_a_row() {
    let text = "type Task(owner: Int);
fn boss(by: Int) -> Bool = by == 1;
@access(owner -> all, boss -> (read, remove))
state tasks: Map[Int, Task];
@access(true)
rule drop(by: Int, id: Int) = { tasks.remove(id); }";
    let grants =
        ["all | read", "all | write", "(read, remove) | all", "(read, remove) | read", "(read, remove) | write"];
    assert_eq!(said(text, "m.tasks", changes), grants.map(|g| format!("grant: {g}")));
    assert_eq!(said(text, "m.tasks", repairs), [""; 0]);
    assert_eq!(said(text, "m.boss", repairs), [""; 0]);
}

/// A record that leaves by itself leaves too late.
#[test]
fn when_it_follows() {
    let text = "type Status = Open | Done;
type Task(status: Status);
state tasks: Map[Int, Task];
@edge(Open -> Done, after: 7d)
flow Life(at: Task.status);";
    let gone = "edge gone: @edge(Open -> Done, after: 7d) | ".to_string();
    assert_eq!(said(text, "m.Life", changes), [gone, "number: 7d | 8d".into()]);
    assert_eq!(said(text, "m.Life", repairs), ["number: 7d | 6d", "number: 7d | 8d"]);
}

/// A mend that turns a subject round lets in whom it kept out. What only a guard asks can be mended.
#[test]
fn who_tells_who_may_call_is_not_mended() {
    let text = "state boss: Int = 1;
fn is(a: Int, b: Int) -> Bool = a == b;
fn chief(by: Int) -> Bool = is(by, b: boss) and by > 0;
fn small(n: Int) -> Bool = n < 3;
@access(chief(by))
@guard(small(n) else Big)
rule r(by: Int, n: Int) = { boss = n; }";
    for (name, mends) in [("m.is", false), ("m.chief", false), ("m.small", true)] {
        assert_eq!(!said(text, name, repairs).is_empty(), mends, "{name}");
        assert!(!said(text, name, changes).is_empty(), "{name}");
    }
}

/// A rule about two things of one type may lack that they are two. Two numbers are often the same.
#[test]
fn a_clause_that_keeps_two_apart() {
    let text = "type Who = A | B;
state has: Map[Who, Int];
rule one(from: Who, to: Who, n: Int) = { has[to] = n; }
@why(\"x\")
rule two(from: Who, to: Who) = { has.remove(from); }
@why(\"x\")
@guard(from in has else No)
rule three(from: Who, to: Who) = { has.remove(from); }
@guard(to != from else Same)
rule four(from: Who, to: Who) = { has.remove(from); }
rule five(a: Int, b: Int) = { has.remove(A); }";
    let clause = "@guard(from != to else SameWho)";
    let new = |name: &str| said(text, name, repairs).into_iter().find(|m| m.starts_with("guard new: "));
    assert_eq!(new("m.one"), Some(format!("guard new:  | {clause}\n")));
    assert_eq!(new("m.two"), Some(format!("guard new:  | \n{clause}")));
    assert_eq!(new("m.three"), Some(format!("guard new:  | {clause}\n")));
    assert_eq!((new("m.four"), new("m.five")), (None, None));
    assert!(!said(text, "m.one", changes).iter().any(|m| m.starts_with("guard new")));
}

#[test]
fn what_is_no_value_stays() {
    let text = "type T = A | B(n: Int);\nfn f(t: T) -> Bool = t.is(B(1));\nfn g(t: T) -> Int = match t { A => -t.n; B(5) => -t.n; }\nfn h(x: 0..=9 = 3) -> Int = x;";
    for name in ["m.f", "m.g", "m.h", "m.T"] {
        assert_eq!(said(text, name, changes), [""; 0], "{name}");
    }
}

#[test]
fn the_opposite_of_what_is_asked() {
    let text = "type Even = Int where self mod 2 == 0;
state n: Int = 0;
rule r(a: Int) = { n = a; }
test t = {
  r(1);
  r(2) -> ();
  r(3) -> fail No;
  if n == 2 { assert n == 2 and n > 0; }
}
law l(u: Trace[r], a: Int) = u.steps.all(s => s.event.a == a implies s.after.n == a) and u.states.all(it.n >= 0);
law o(u: Trace[r]) = u.states.any(it.n == 0);";
    let not = |e: &str| format!("denial: {e} | (not ({e}))");
    assert_eq!(said(text, "m.Even", denials), [not("self mod 2 == 0")]);
    let pair = "(\"nothing gives this\", 0)";
    let steps = [format!("denial: () | {pair}"), format!("denial: fail No | {pair}"), not("n == 2"), not("n > 0")];
    assert_eq!(said(text, "m.t", denials), steps);
    assert_eq!(said(text, "m.l", denials), [not("s.after.n == a"), not("it.n >= 0")]);
    assert_eq!(said(text, "m.o", denials), [not("u.states.any(it.n == 0)")]);
    assert_eq!(said(text, "m.r", denials), [""; 0]);
}

/// A mutant is the program with that text and no other in the place, whatever stands around it.
#[test]
fn a_mutant_is_applied_in_its_place() {
    let text = "// \u{e9}\nfn f(x: Int) -> Bool = x<= // up to\n5;";
    let p = load(text);
    let mutants = changes(&p, p.find_decl("f").unwrap());
    let texts: Vec<String> = mutants.iter().map(|m| m.apply(text).unwrap()).collect();
    let with = |tail: &str| format!("// \u{e9}\nfn f(x: Int) -> Bool = {tail};");
    assert_eq!(texts, [with("x< // up to\n5"), with("x> // up to\n5"), with("x<= // up to\n6")]);
}
