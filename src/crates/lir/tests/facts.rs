//! What the facts say of small programs, one question per test.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "support/refused.rs"]
mod refused;

use spec_lang_ir::{ConstId, DeclRef, FnId, RuleId, TypeId};
use spec_lang_lir::facts::{Callee, Commit, Effects, Facts, Grown, any_order};
use spec_lang_lir::manifest::{Note, NoteValue};
use spec_lang_lir::node::{Expected, Expr, ExprKind, Stmt, StmtKind};
use spec_lang_lir::{Body, CaseTarget, CheckWhat, DTy, Lir, walk};
use spec_lang_types::Checked;
use std::collections::BTreeSet;

struct Program {
    lir: Lir,
    facts: Facts,
}

fn program(src: &str) -> Program {
    modules(&[("m", &format!("use cli;\n{src}"))])
}

fn modules(all: &[(&str, &str)]) -> Program {
    let sources = all.iter().map(|(name, text)| (name.to_string(), format!("{name}.slg"), text.to_string())).collect();
    lowered(spec_lang_ir::load_sources(sources))
}

fn lowered(loaded: Result<spec_lang_ir::Program, spec_lang_ir::LoadFailure>) -> Program {
    let p = loaded.unwrap_or_else(|f| panic!("{}", f.render()));
    let lir = spec_lang_lir::lower(&Checked::typed(p).unwrap()).unwrap_or_else(|ds| panic!("{ds:?}"));
    let facts = Facts::of(&lir);
    Program { lir, facts }
}

fn index<T>(all: &[T], is: impl Fn(&T) -> bool) -> u32 {
    u32::try_from(all.iter().position(is).unwrap()).unwrap()
}

impl Program {
    fn func(&self, name: &str) -> FnId {
        FnId(index(&self.lir.fns, |f| f.info.name == name))
    }
    fn rule(&self, name: &str) -> RuleId {
        RuleId(index(&self.lir.rules, |r| r.info.name == name))
    }
    fn ty(&self, name: &str) -> TypeId {
        TypeId(index(&self.lir.types, |t| t.info.name == name))
    }
    fn of_fn(&self, name: &str) -> &Effects {
        self.facts.callee(Callee::Fn(self.func(name)))
    }
    fn of_rule(&self, name: &str) -> &Effects {
        self.facts.callee(Callee::Rule(self.rule(name)))
    }
    fn commit(&self, name: &str) -> Commit {
        self.facts.commit(self.rule(name))
    }
    /// The names of the states a set of ids holds.
    fn states(&self, ids: &BTreeSet<spec_lang_ir::StateId>) -> Vec<&str> {
        ids.iter().map(|s| self.lir.state(*s).info.name.as_str()).collect()
    }
    fn body(&self, name: &str) -> &Expr {
        match &self.lir.func(self.func(name)).body {
            Body::Expr(e) => e,
            other => panic!("{other:?}"),
        }
    }
    /// The statements of a `fn`'s block body.
    fn statements(&self, name: &str) -> &[Stmt] {
        match &self.body(name).kind {
            ExprKind::Block(b) => &b.stmts,
            _ => panic!("`{name}` has no block"),
        }
    }
}

fn names(fx: &Effects) -> Vec<&str> {
    fx.fails.iter().map(String::as_str).collect()
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|n| (*n).to_string()).collect()
}

// ---- states ----

#[test]
fn a_private_rule_writes_what_its_body_writes_without_uses() {
    let p = program(
        "state count: Int = 0;
rule bump() = { count = count + 1; }
rule show() = { out.line(\"{count}\"); }
@target(rust)
@bin(\"tally\")
app Tally(rules: [bump, show]);",
    );
    assert!(p.lir.rule(p.rule("bump")).uses.is_empty(), "nothing is written down");
    assert_eq!(p.states(&p.of_rule("bump").writes), ["count"]);
    assert!(p.of_rule("show").writes.is_empty());
    assert_eq!(p.states(&p.of_rule("show").reads), ["count"]);
    assert_eq!(p.of_rule("show").ops.len(), 1);
}

#[test]
fn a_write_is_found_through_rules_defaults_and_claims() {
    let p = program(
        "state low: Int = 0;
state seen: Set[Int];
fn above(n: Int) -> Bool = n >= low;
type High = Int where above(self);
fn floor() -> Int = low;
rule mark(n: Int = floor()) = { seen.insert(n); }
rule outer(n: High) = { mark(); }
fn plain(n: High) -> Int = n;",
    );
    assert_eq!(p.states(&p.of_rule("mark").reads), ["low", "seen"]);
    assert_eq!(p.states(&p.of_rule("outer").writes), ["seen"]);
    // Nothing in the body of `plain` reads a state; checking its argument does.
    assert_eq!(p.states(&p.of_fn("plain").reads), ["low"]);
    assert!(p.of_fn("plain").needs_machine());
    assert!(!p.facts.is_recursive(Callee::Fn(p.func("plain"))));
}

#[test]
fn a_manifest_lists_rules_reached_through_a_default() {
    let p = program(
        "state n: Int = 0;
rule next() -> Int = { n = n + 1; return n; }
rule stamp() -> Int = { return next(); }
rule show(k: Int = 1) = { out.line(\"{k}\"); stamp(); }
@target(rust)
app A(rules: [show]);",
    );
    assert_eq!(p.lir.apps[0].rules, [p.rule("next"), p.rule("stamp"), p.rule("show")]);
}

// ---- notes ----

#[test]
fn the_text_of_a_note_is_what_its_escapes_stand_for() {
    let p = program(
        "@on(cli(\"a\\tb\"))
rule show() = { out.line(\"x\"); }
@target(rust)
@bin(\"a\\n\\\\ \\\"q\\\" \\{ \\u{e9}\")
@store(file(\"\\u{1F600}.json\"))
app A(rules: [show]);",
    );
    let text = |n: &Note| match &n.args[0].value {
        NoteValue::Text(t) => t.clone(),
        NoteValue::Variant { args, .. } => match &args[0].value {
            NoteValue::Text(t) => t.clone(),
            _ => panic!("no text"),
        },
        _ => panic!("no text"),
    };
    let app = &p.lir.apps[0];
    assert_eq!(app.notes.iter().map(text).collect::<Vec<_>>(), ["a\n\\ \"q\" { \u{e9}", "\u{1F600}.json"]);
    let trigger = &p.lir.rule(p.rule("show")).triggers[0];
    assert_eq!(text(trigger), "a\tb");
    assert_eq!(spec_lang_lir::print::text::note(trigger), "cli(\"a\\tb\")", "shown as it is written");
}

// ---- ends ----

#[test]
fn failures_are_named_and_else_handles_them() {
    let p = program(
        "fn half(n: Int, by: Int) -> Int = { if n > 9 { fail Large(n); } return n mod by; }
fn safe(n: Int) -> Int = half(n, 2) else 0;
fn renamed(n: Int) -> Int = half(n, 2) else fail Odd;
fn caught(n: Int) -> Bool = try_call(half(n, 2)).is(Ok(_));
fn tenth(n: Int) -> Int = n mod 10;",
    );
    assert_eq!(names(p.of_fn("half")), ["DivByZero", "Large"]);
    assert!(p.of_fn("half").fails_with_data);
    assert!(!p.of_fn("safe").can_fail());
    assert!(!p.of_fn("caught").can_fail());
    assert_eq!(names(p.of_fn("renamed")), ["Odd"]);
    assert!(!p.of_fn("renamed").fails_with_data);
    assert!(p.of_fn("tenth").is_constant(), "a literal divisor rules out both ends");
}

/// Only its own refusal: what the body does is gathered in one set, and `n mod m` stands in it already.
#[test]
fn a_division_that_cannot_fail_takes_no_refusal_from_another() {
    let p = program(
        "fn seen(n: Int, by: Int) -> Int = if by == 0 then 0 else n mod by;
fn both(n: Int, m: Int, by: Int) -> Int = n mod m + (if by == 0 then 0 else n mod by);",
    );
    assert!(!p.of_fn("seen").can_fail());
    assert_eq!(names(p.of_fn("both")), ["DivByZero"]);
}

/// It gives a value or stops: whoever is told of the errors of such a rule is told of its own alone.
#[test]
fn what_is_drawn_names_no_error() {
    let p = program(
        "type Row(n: Int);
state rows: Map[Id[Row], Row];
@uses(rows.write, random.read)
rule add(n: Int) -> Id[Row] = { if n < 0 { fail Few; } let id = Id.fresh(); rows[id] = Row(n); return id; }",
    );
    assert_eq!(names(p.of_rule("add")), ["Few"]);
    assert!(!p.of_rule("add").fails_with_data);
}

/// What a primitive can end with, when a literal argument rules it out and when none does.
#[test]
fn a_literal_argument_rules_an_end_out() {
    for (body, fails, stops) in [
        ("n mod 10", None, false),
        ("n mod m", Some("DivByZero"), true),
        ("n mod -1", None, true),
        ("n mod 0", Some("DivByZero"), false),
        ("-5", None, false),
        ("-n", None, true),
        ("n + 1", None, true),
        ("n.clamp(1, 5)", None, false),
        ("n.clamp(5, 1)", None, true),
        ("n.clamp(1, m)", None, true),
        ("xs.take(2).size", None, false),
        ("xs.take(n).size", None, true),
        ("t.split(\",\").size", None, false),
        ("t.split(\"\").size", None, true),
        ("t.split(t).size", None, true),
        ("(1..=3).list.size", None, false),
        ("(1..=n).list.size", None, true),
        ("xs.first", Some("Missing"), false),
        ("xs.zip(xs).size", Some("Uneven"), false),
        ("xs.sort().size", None, false),
    ] {
        let p = program(&format!("fn f(n: Int, m: Int, t: Text, xs: List[Int]) -> Int = {body};"));
        let fx = p.of_fn("f");
        assert_eq!((names(fx), fx.stops), (fails.into_iter().collect(), stops), "{body}");
    }
}

#[test]
fn a_guard_gives_its_error_and_no_other() {
    let p = program(
        "state xs: Map[Int, Int];
@guard(xs[k] > 0 else Empty)
rule take(k: Int) = { xs[k] = 0; }",
    );
    assert_eq!(names(p.of_rule("take")), ["Empty"], "a last map key is added, not missing");
}

#[test]
fn a_place_fails_missing_before_its_last_step_only() {
    let p = program(
        "type T(n: Int);
fn field() -> Int = { var m: Map[Int, T] = Map(); m[1].n = 2; return m.size; }
fn whole() -> Int = { var m: Map[Int, T] = Map(); m[1] = T(2); return m.size; }
fn item() -> Int = { var xs: List[Int] = []; xs[1] = 2; return xs.size; }
fn change() -> Int = { var m: Map[Int, List[Int]] = Map(); m[1].push(2); return m.size; }",
    );
    for (name, fails) in [("field", true), ("whole", false), ("item", true), ("change", true)] {
        assert_eq!(p.of_fn(name).fails.contains("Missing"), fails, "{name}");
    }
}

#[test]
fn a_match_may_stop_unless_whole_variants_cover_the_value() {
    let p = program(
        "type S = A(n: Int) | B | C;
fn all(s: S) -> Int = match s { A(n) => n; B => 1; C => 2; }
fn one(s: S) -> Int = match s { A(1) => 1; A(n) => n; B => 1; C => 2; }
fn inside(b: Option[Bool]) -> Int = match b { Some(true) => 1; Some(false) => 2; none => 0; }
fn numbers(n: 1..=3) -> Int = match n { 1 => 1; 2..=3 => 2; }
fn rest(s: S) -> Int = match s { A(1) => 1; _ => 0; }
fn bools(b: Bool) -> Int = match b { true => 1; false => 0; }",
    );
    // The types say that each of them is covered; what is asked here is only the first look at each arm.
    for (name, stops) in
        [("all", false), ("one", false), ("inside", true), ("numbers", true), ("rest", false), ("bools", false)]
    {
        assert_eq!(p.of_fn(name).stops, stops, "{name}");
    }
}

#[test]
fn a_recursion_may_never_end() {
    let p = program(
        "fn down(n: Int) -> Int = if n <= 0 then 0 else up(n);
fn up(n: Int) -> Int = down(n);
fn once(n: Int) -> Int = down(n);
fn flat(n: Int) -> Int = n;",
    );
    for (name, recursive, stops) in
        [("down", true, true), ("up", true, true), ("once", false, true), ("flat", false, false)]
    {
        assert_eq!(p.facts.is_recursive(Callee::Fn(p.func(name))), recursive, "{name}");
        assert_eq!(p.of_fn(name).stops, stops, "{name}");
    }
}

#[test]
fn a_function_value_can_do_what_any_lambda_does() {
    let p = program(
        "fn named(xs: List[Int]) -> List[Int] = { let at = k => xs[k]; return xs.map(at); }
fn direct(xs: List[Int]) -> List[Int] = xs.map(x => x mod 2);",
    );
    assert!(p.of_fn("named").applies);
    assert_eq!(names(p.of_fn("named")), ["Missing"]);
    assert!(!p.of_fn("direct").applies && p.of_fn("direct").is_total(), "a lambda at the call is read there");
}

#[test]
fn a_hole_blocks_and_a_broken_claim_stops() {
    let p = program(
        "type Pos = Int where self > 0;
type P(n: Pos, m: Int = 1);
fn hole() -> Int = ?later;
fn made(n: Int) -> P = P(n);
fn plain(n: Int) -> Option[Int] = Some(n);",
    );
    assert!(p.of_fn("hole").blocks && !p.of_fn("hole").stops);
    assert!(p.of_fn("made").stops && !p.of_fn("made").can_fail());
    assert!(p.of_fn("plain").is_total());
}

// ---- types ----

#[test]
fn a_check_is_trivial_without_a_range_or_a_claim_inside() {
    let p = program(
        "type Tree = Leaf | Node(l: Tree, r: Tree, n: Int);
type Small = 1..=5;
type Bag(xs: List[Small]);
type Named(t: Tree, by: Map[Text, Int]);",
    );
    for (name, trivial) in [("Tree", true), ("Small", false), ("Bag", false), ("Named", true)] {
        let d = DTy::Named(p.ty(name));
        assert_eq!(p.facts.check_is_trivial(&d), trivial, "{name}");
        assert_eq!(p.facts.check(&d).is_total(), trivial, "{name}");
    }
}

#[test]
fn an_event_of_its_rule_set_needs_no_check() {
    let p = modules(&[
        ("gate", "state open: Bool = false;\npub rule lift() = { open = true; }\npub rule drop() = { open = false; }"),
        ("laws", "use gate;\ntype Change = gate.lift | gate.drop;"),
    ]);
    assert!(p.facts.check_is_trivial(&DTy::Named(p.ty("Change"))));
}

#[test]
fn a_field_is_boxed_where_a_type_holds_itself_in_place() {
    let p = program(
        "type Tree = Leaf | Node(l: Tree, n: Int, more: List[Tree], up: Option[Tree]);
type A(b: Option[B], n: Int);
type B(a: A);",
    );
    let tree = p.ty("Tree");
    let boxed: Vec<bool> = (0..4).map(|i| p.facts.is_boxed(tree, Some(1), i)).collect();
    assert_eq!(boxed, [true, false, false, true]);
    assert!(p.facts.is_boxed(p.ty("A"), None, 0) && !p.facts.is_boxed(p.ty("A"), None, 1));
    assert!(p.facts.is_boxed(p.ty("B"), None, 0));
}

// ---- order ----

/// The effects of the arguments of the one call in the body of `f`.
fn arguments(src: &str) -> Vec<Effects> {
    let p = program(src);
    let ExprKind::Tuple(args) = &p.body("f").kind else { panic!("no tuple") };
    args.iter().map(|a| p.facts.expr(a)).collect()
}

#[test]
fn two_ends_of_one_kind_may_change_places() {
    // The same name either way; an overflow and a failure; the same name with data.
    let one = arguments("fn f(a: List[Int], b: Map[Int, Int]) -> (Int, Int) = (a[0], b[1]);");
    assert!(any_order(&one));
    let two = arguments("fn f(a: List[Int], n: Int) -> (Int, Int) = (a[0], n + 1);");
    assert!(!any_order(&two));
    let data = arguments(
        "fn bad(n: Int) -> Int = { if n > 0 { fail Bad(n); } return n; }\nfn f(n: Int) -> (Int, Int) = (bad(n), bad(3));",
    );
    assert!(!any_order(&data));
    let pure = arguments("fn f(a: List[Int], n: Int) -> (Int, Int) = (a.size, n + 1);");
    assert!(any_order(&pure));
}

#[test]
fn a_write_keeps_its_place_before_a_read() {
    let p = program(
        "state n: Int = 0;
state m: Int = 0;
rule set_n() -> Int = { n = 1; return 1; }
fn get_n() -> Int = n;
fn get_m() -> Int = m;",
    );
    let (set_n, get_n, get_m) = (p.of_rule("set_n"), p.of_fn("get_n"), p.of_fn("get_m"));
    assert!(!set_n.commutes(get_n) && !get_n.commutes(set_n));
    assert!(set_n.commutes(get_m) && get_n.commutes(get_m));
}

// ---- commit ----

const STATES: &str = "state n: Int = 0;
state xs: Map[Int, Int];
fn least(k: Int) -> Int = if k > 3 then k else fail Small;
";

#[test]
fn a_rule_needs_an_undo_only_when_something_can_end_it_after_a_write() {
    for (body, want) in [
        ("return;", Commit::ReadOnly),
        ("let a = xs[k]; return;", Commit::ReadOnly),
        ("n = 1;", Commit::NoUndo),
        ("n = n + 1;", Commit::NoUndo),
        ("let a = xs[k]; n = a;", Commit::NoUndo),
        ("if k > 3 { fail Large; } n = k; xs[k] = 1;", Commit::NoUndo),
        ("if k > 3 { n = 1; } else { fail Small; }", Commit::NoUndo),
        ("if k > 3 { n = 1; return; } let a = xs[k]; n = a;", Commit::NoUndo),
        ("for i in [1, 2] { xs[i] = i; }", Commit::NoUndo),
        ("n = 1; let a = xs[k];", Commit::Undo),
        ("n = 1; n = n + 1;", Commit::Undo),
        ("if k > 3 { n = 1; } fail Late;", Commit::Undo),
        ("for i in [1, 2] { let a = xs[i]; n = a; }", Commit::Undo),
        ("var i = 0; while i < k { n = 1; i = k; }", Commit::Undo),
        ("n = 1; let a = xs[k] else 0;", Commit::NoUndo),
        ("n = 1; let a = try_call(least(k));", Commit::NoUndo),
        ("n = 1; let a = least(k);", Commit::Undo),
        ("out.line(\"a\"); n = k;", Commit::NoUndo),
        ("n = k; out.line(\"a\");", Commit::Undo),
        ("n = 1; n = k mod k;", Commit::Undo),
    ] {
        let p = program(&format!("{STATES}rule r(k: Int) = {{ {body} }}"));
        assert_eq!(p.commit("r"), want, "{body}");
    }
}

#[test]
fn a_rule_called_inside_puts_back_its_own_writes() {
    let p = program(&format!(
        "{STATES}
rule late() = {{ n = 1; fail Late; }}
rule only() = {{ late(); }}
rule after() = {{ late() else (); xs[1] = 1; }}
rule caught() = {{ let a = try_call(late()); xs[1] = 1; }}
rule twice() = {{ late(); late(); }}
rule before() = {{ xs[1] = 1; late(); }}"
    ));
    for (name, want) in [
        ("late", Commit::Undo),
        ("only", Commit::NoUndo),
        ("after", Commit::NoUndo),
        ("caught", Commit::NoUndo),
        ("twice", Commit::Undo),
        ("before", Commit::Undo),
    ] {
        assert_eq!(p.commit(name), want, "{name}");
    }
}

#[test]
fn a_result_is_checked_after_the_writes() {
    let p = program(&format!(
        "type Small = 0..=5;
{STATES}
rule checked(k: Int) -> Small = {{ n = k; return k; }}
rule plain(k: Int) -> Int = {{ n = k; return k; }}"
    ));
    assert_eq!((p.commit("checked"), p.commit("plain")), (Commit::Undo, Commit::NoUndo));
}

// ---- walks ----

#[test]
fn two_blocks_may_use_one_name_for_two_locals() {
    let p = program(
        "fn f(xs: List[Int]) -> Int = {
  if xs.size > 0 { var n = 2; n = 3; }
  let more = xs.map(n => n + 1);
  var n = 1;
  return n + more.size;
}",
    );
    let body = p.statements("f");
    assert_eq!(walk::assigned(body), set(&["n"]), "by name, the three are one");
    let after = walk::locals(&body[3..]);
    assert!(after.written.is_empty(), "the last `n` is never assigned");
    assert_eq!(after.read, set(&["more", "n"]));
    assert!(!walk::mentions(&body[1..2], "n"), "a parameter of the lambda");
    assert!(walk::mentions(&body[3..], "n"));
}

#[test]
fn a_lambda_copies_what_it_captures() {
    let p = program(
        "fn f(xs: List[Int]) -> List[Int] = {
  var m = 1;
  m = 2;
  let n = m;
  return xs.map(x => x + n);
}",
    );
    let body = p.statements("f");
    assert_eq!(p.facts.stmts(&body[3..]).locals_read, set(&["n", "xs"]));
    let after = p.facts.stmts(&body[1..]);
    assert_eq!((after.locals_read, after.locals_written), (set(&["m", "xs"]), set(&["m"])));
}

/// The `var`s of `f` that own what they hold: `+` behind one that begins with a copy, `=` behind one that is given another.
fn owners(body: &str) -> String {
    let text = format!(
        "type Row(no: Int, tags: List[Text]); type Few = List[Int] where self.size < 9; type Ints = List[Int];
state kept: List[Int];
fn sum(xs: List[Int]) -> Int = xs.sum(); fn same(xs: List[Int]) -> List[Int] = xs;
rule keep(xs: List[Int]) -> Int = {{ kept = xs; return 1; }}
rule f(given: List[Int]) -> List[Int] = {{ {body} }}"
    );
    let p = program(&text);
    let grown = Grown::of(&p.lir);
    let body = &p.lir.rules[p.rule("f").index()].body;
    let mut found = Vec::new();
    walk::stmts(body.expr().unwrap(), &mut |s| {
        if let (StmtKind::Let { name, .. }, Some(owner)) = (&s.kind, grown.owner(s)) {
            let mark = |is: bool, mark: &'static str| if is { mark } else { "" };
            found.push(format!("{name}{}{}", mark(owner.copies, "+"), mark(owner.replaced, "=")));
        }
    });
    found.join(" ")
}

#[test]
fn a_var_owns_its_list_until_somebody_else_has_it() {
    let new = "var xs: List[Int] = [];";
    for (body, want) in [
        ("for g in given { xs.push(g); } return xs;", "xs"),
        ("xs.push(1); return xs;", "xs"),
        ("for g in given { if xs.size > 3 { return xs; } xs.push(xs[0] else g); } return xs;", "xs"),
        ("for g in given { xs.push(g); let n = sum(xs) + keep([xs.size]); } return xs.take(2);", "xs"),
        ("for g in given { xs.push(g); let n = given.map(k => k + xs.size).sum(); } return xs;", "xs"),
        ("for g in given { xs.push(g); let n = keep(xs); xs = []; } return xs;", "xs="),
        ("for x in xs { return [x]; } while xs.size < 9 { xs.push(1); xs[0] = 2; xs.remove(0); } return xs;", "xs"),
        // Somebody has it, and then it changes.
        ("for g in given { let n = keep(xs); xs.push(g); } return xs;", ""),
        ("for g in given { xs.push(g); let ys = same(xs); xs.push(ys.size); } return xs;", ""),
        ("for g in given { xs.push(g); let ys = xs.take(1); xs.push(ys.size); } return xs;", ""),
        ("let ys = xs; xs.push(1); return ys;", ""),
        ("for x in xs { xs.push(x); } return xs;", ""),
        ("for g in given { xs.push(g); xs = same(xs); } return xs;", ""),
        // The new list is asked before it is there.
        ("xs.insert(9, 1); return xs;", ""),
    ] {
        assert_eq!(owners(&format!("{new} {body}")), want, "{body}");
    }
    for (body, want) in [
        ("var xs = given; for g in given { xs.push(g); } return xs;", "xs+"),
        ("var xs = kept; for g in given { xs.push(g); } return xs;", "xs+"),
        // One change is no reason for a copy.
        ("var xs = given; xs.push(1); return xs;", ""),
        ("var xs: Ints = []; for g in given { xs.push(g); } return xs;", "xs"),
        ("var xs: Few = []; for g in given { xs.push(g); } return xs;", ""),
        (
            "var row: List[Int] = []; var all: List[List[Int]] = []; for g in given { row.push(g); all.push(row); row = []; } return all[0];",
            "row= all",
        ),
        (
            "var rows: List[Row] = []; for g in given { rows.push(Row(g, tags: [])); rows[0].no = 1; rows[0].tags.push(\"a\"); } return [rows.size];",
            "rows",
        ),
        ("var m: Map[Int, Int] = Map(); for g in given { m[g] = (m[g] else 0) + 1; } return m.values;", "m"),
        ("var s: Set[Int] = Set(); for g in given { let was = s; s.insert(g); let n = was.size; } return s.list;", ""),
    ] {
        assert_eq!(owners(body), want, "{body}");
    }
}

#[test]
fn a_block_diverges_when_every_path_ends_it() {
    for (body, diverges) in [
        ("return;", true),
        ("if n > 0 { return; } else { fail Low; }", true),
        ("if n > 0 { return; } return;", true),
        ("let a: Int = fail Low;", true),
        ("if n > 0 { return; }", false),
        ("while true { return; }", false),
    ] {
        let p = program(&format!("rule r(n: Int) = {{ {body} }}"));
        let Body::Expr(Expr { kind: ExprKind::Block(b), .. }) = &p.lir.rule(p.rule("r")).body else { panic!() };
        assert_eq!(walk::diverges(&b.stmts), diverges, "{body}");
    }
}

#[test]
fn every_statement_is_walked_lambdas_and_value_blocks_too() {
    let p = program(
        "fn f(xs: List[Int]) -> Int = {
  let a = xs.map(x => { let b = x; return b; });
  for x in xs { let c = x; }
  return a.size;
}",
    );
    let mut lets = Vec::new();
    walk::stmts(p.body("f"), &mut |s| {
        if let StmtKind::Let { name, .. } = &s.kind {
            lets.push(name.clone());
        }
    });
    lets.sort();
    assert_eq!(lets, ["a", "b", "c"]);
}

// ---- the corpus ----

/// A refusal a green program expects of a call is one the facts say the call can end with.
#[test]
fn every_refusal_the_corpus_expects_is_a_fact() {
    let corpus = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let mut seen = 0;
    let programs = std::fs::read_dir(corpus).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir());
    for dir in programs.filter(|p| refused::by_the_lir(p).is_none()) {
        let p = lowered(spec_lang_ir::load_project(&dir));
        let mut says = |of: &Effects, name: &str, decl: &str| {
            assert!(of.fails.contains(name), "{}: `{decl}` can fail {name}: {:?}", dir.display(), of.fails);
            seen += 1;
        };
        for t in &p.lir.tests {
            walk::stmts(&t.body, &mut |s| {
                if let StmtKind::Expect { subject, expect: Expected::Fail { name, .. } } = &s.kind {
                    says(&p.facts.expr(subject), name, &t.info.qualified);
                }
            });
        }
        for c in &p.lir.checks {
            if let CheckWhat::Case { target: CaseTarget::Fn(f), expect: Expected::Fail { name, .. }, .. } = &c.what {
                says(p.facts.callee(Callee::Fn(*f)), name, &c.decl);
            }
        }
    }
    assert!(seen > 100, "only {seen} refusals: is src/corpus there?");
}

/// `@fails` is checked before there is a LIR, by a walk that shares one thing with the facts: which divisions meet no 0,
/// and those `check/tests/divisor.rs` runs. So on every program, what a `pub` declaration says and what the facts find are
/// one set, `Missing` and what an edge refuses aside: they owe nothing. Neither does what a constant could fail with: the
/// check has worked it out, which the facts do not know. `KeyReused` is said by the `@idempotent` of the rule itself.
#[test]
fn a_pub_declaration_names_what_the_facts_say_it_fails_with() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let folders = |of: &str| std::fs::read_dir(repo.join(of)).unwrap().map(|e| e.unwrap().path());
    let programs = folders("src/corpus").chain(folders("pocs").map(|p| p.join("src"))).filter(|p| p.is_dir());
    let (mut asked, mut named, mut wrong) = (0, 0, Vec::new());
    for dir in programs.filter(|p| refused::by_the_lir(p).is_none()) {
        let p = spec_lang_check::check(spec_lang_ir::load_project(&dir).unwrap()).unwrap();
        let lir = spec_lang_lir::lower(&p).unwrap();
        let (p, facts) = (&p.prog, Facts::of(&lir));
        let settled: BTreeSet<&str> = (0..p.consts.len())
            .flat_map(|c| facts.callee(Callee::Const(ConstId(c as u32))).fails.iter().map(String::as_str))
            .chain(["Missing", "IllegalMove", "Forbidden"])
            .collect();
        for d in p.own() {
            let (info, guards, says, can, keyed) = match d {
                DeclRef::Fn(f) => {
                    let of = p.func(f);
                    (&of.info, [&of.access, &of.access], &of.fails, facts.callee(Callee::Fn(f)), false)
                }
                DeclRef::Rule(r) => {
                    let of = p.rule(r);
                    let can = facts.callee(Callee::Rule(r));
                    (&of.info, [&of.access, &of.guards], &of.fails, can, of.idempotent.is_some())
                }
                _ => continue,
            };
            // What nobody can know is not asked: a function that is handed in, the template of a generic one.
            let is_template = match d {
                DeclRef::Fn(f) => !p.func(f).generics.is_empty(),
                DeclRef::Rule(r) => !p.rule(r).generics.is_empty(),
                _ => false,
            };
            if !info.is_pub || is_template || can.fails.contains("any failure") {
                continue;
            }
            let guards = guards.into_iter().flatten().map(|g| g.error.error.name.as_str());
            let guards: BTreeSet<&str> = guards.chain(keyed.then_some("KeyReused")).collect();
            let says: BTreeSet<&str> = says.iter().map(|e| e.name.as_str()).collect();
            // One that calls what it was handed is given the errors of every function value of the program.
            let applies = can.applies;
            let can: BTreeSet<&str> = can.fails.iter().map(String::as_str).collect();
            asked += 1;
            named += says.len();
            let owed = |e: &str| !applies && !settled.contains(e) && !guards.contains(e) && !says.contains(e);
            let unsaid: Vec<_> = can.iter().filter(|e| owed(e)).collect();
            let never: Vec<_> = says.difference(&can).collect();
            if !unsaid.is_empty() || !never.is_empty() {
                wrong.push(format!(
                    "{}: `{}` does not say {unsaid:?}, says without need {never:?}",
                    dir.display(),
                    p.qualified(info)
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(asked > 200 && named > 20, "only {asked} declarations with {named} errors: is src/corpus there?");
}
