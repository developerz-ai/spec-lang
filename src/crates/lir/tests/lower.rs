//! One lowering per test: what the LIR says for a form, and that the
//! evaluator gives the engine's answer on it.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::{Brand, LibPath, RuleId, TypeId};
use spec_lang_lir::eval::{self, Config, Status};
use spec_lang_lir::manifest::NoteValue;
use spec_lang_lir::node::{ExprKind, PatStep, StmtKind};
use spec_lang_lir::{Body, DTy, LTy, Lir, Prim, TypeDef};
use spec_lang_types::Checked;

fn program(src: &str) -> Checked {
    let text = format!("use cli;\n{src}");
    let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), text)]);
    Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap()
}

fn lir(src: &str) -> (Checked, Lir) {
    let p = program(src);
    let l = spec_lang_lir::lower(&p).unwrap_or_else(|ds| panic!("{ds:?}"));
    (p, l)
}

/// The body of the `fn` named `name`.
fn body<'a>(l: &'a Lir, name: &str) -> &'a spec_lang_lir::node::Expr {
    let f = l.fns.iter().find(|f| f.info.name == name).unwrap();
    match &f.body {
        Body::Expr(e) => e,
        other => panic!("{other:?}"),
    }
}

fn prims(e: &spec_lang_lir::node::Expr) -> Vec<Prim> {
    let mut out = Vec::new();
    spec_lang_lir::walk::exprs(e, &mut |x| match &x.kind {
        ExprKind::Prim { op, .. } => out.push(*op),
        ExprKind::Compare { links, .. } => out.extend(links.iter().map(|(op, _)| *op)),
        _ => {}
    });
    out
}

/// Every check passes on the LIR evaluator.
fn green(l: &Lir) {
    let cfg = Config { jobs: 1, ..Config::default() };
    for c in eval::run_all(l, cfg) {
        assert_eq!(c.status, Status::Pass, "{}: {:?}", c.name, c.diag);
    }
}

#[test]
fn one_more_item_is_a_push() {
    let (_, l) = lir("state log: List[Int]; state logs: Map[Int, List[Int]] = Map(1 -> []);
rule put(n: Int) -> List[Int] = { var xs = [n]; xs = xs + [xs.size]; xs = xs + [1, 2]; xs = [0] + xs; log = log + [n]; let ys = xs; xs = ys + [3]; return xs; }
test t = { put(7) -> [0, 7, 1, 1, 2, 3]; assert log == [7]; }");
    green(&l);
    let mut pushed = 0;
    spec_lang_lir::walk::stmts(l.rules[0].body.expr().unwrap(), &mut |s| {
        pushed += u32::from(matches!(s.kind, StmtKind::Mutate { op: Prim::ListPush, .. }));
    });
    assert_eq!(pushed, 2, "`xs + [xs.size]` and `log + [n]`: one item behind what the place holds");
}

/// A push reads the list when the item is made: where making it writes to the list, what was there before counts.
#[test]
fn an_item_that_writes_the_list_is_no_push() {
    let (_, l) = lir("state xs: List[Int] = [1];
rule clear() -> Int = { xs = []; return 2; }
rule by_a_rule() = { xs = xs + [clear()]; }
rule by_a_function() = { let clears = n => { xs = []; return n; }; xs = xs + [clears(2)]; }
rule by_a_method() = { let clears = n => { xs = []; return n; }; xs = xs + [[2].map(clears).sum()]; }
rule empties(of: mut List[Int]) -> Int = { of = []; return 2; }
rule by_what_is_lent() -> List[Int] = { var all = [1]; all = all + [empties(mut all)]; return all; }
fn twice(n: Int) -> Int = n * 2;
rule by_what_writes_nothing(ns: List[Int]) = { xs = xs + [twice(1)]; xs = xs + [ns.map(it * 2).sum()]; }
test a = { by_a_rule(); assert xs == [1, 2]; }
test b = { by_a_function(); assert xs == [1, 2]; }
test c = { by_a_method(); assert xs == [1, 2]; }
test d = { by_what_is_lent() -> [1, 2]; }
test e = { by_what_writes_nothing([1]); assert xs == [1, 2, 2]; }");
    green(&l);
    let pushes = |name: &str| {
        let rule = l.rules.iter().find(|r| r.info.name == name).unwrap();
        let mut pushed = 0;
        spec_lang_lir::walk::stmts(rule.body.expr().unwrap(), &mut |s| {
            pushed += u32::from(matches!(s.kind, StmtKind::Mutate { op: Prim::ListPush, .. }));
        });
        pushed
    };
    let all = ["by_a_rule", "by_a_function", "by_a_method", "by_what_is_lent", "by_what_writes_nothing"];
    assert_eq!(all.map(pushes), [0, 0, 0, 0, 2]);
}

/// What stands behind a name for all of a local goes in the place of the `match`, and what nobody comes to goes too: a
/// printer would else write a local that nothing reads, and statements that are not reached.
#[test]
fn a_name_for_all_of_a_local_is_no_match() {
    let (_, l) = lir("fn ends(k: Int) -> Int = { let v = k + 1; if v.is(w) { return 7; } let x = v * 2; return x; }
fn stands(k: Int) -> Int = match k { _ => 2; }
fn named(k: Int) -> Int = match k { j => j + 1; }
fn beside(k: Int) -> Int = { var n = k; if n.is(m) { let q = 1; n = n + q; if q > 5 { return 0; } } let q = 2; return n + q; }
fn asked(k: Int) -> Int = match k + 1 { _ => 2; }
test t = { assert ends(1) == 7 and stands(1) == 2 and named(1) == 2 and beside(1) == 4 and asked(1) == 2; }");
    green(&l);
    let statements = |name: &str| match &body(&l, name).kind {
        ExprKind::Block(b) => b.stmts.clone(),
        other => panic!("{other:?}"),
    };
    assert!(matches!(statements("ends").as_slice(), [a, b]
        if matches!(a.kind, StmtKind::Let { .. }) && matches!(b.kind, StmtKind::Return(Some(_)))));
    assert!(matches!(body(&l, "stands").kind, ExprKind::Int(_)), "{:?}", body(&l, "stands"));
    // The name is read; what is matched may fail; a `q` of its own would meet the one behind it.
    for name in ["named", "asked"] {
        assert!(matches!(body(&l, name).kind, ExprKind::Match { .. }), "{name}: {:?}", body(&l, name));
    }
    assert!(statements("beside").iter().any(|s| matches!(s.kind, StmtKind::Match { .. })));
}

#[test]
fn a_member_is_resolved_by_the_receivers_type() {
    let (_, l) = lir("fn a(t: Text, xs: List[Int], s: Set[Int]) -> Int = t.size + xs.size + s.size;");
    assert_eq!(prims(body(&l, "a")), [Prim::IntAdd, Prim::IntAdd, Prim::TextSize, Prim::ListSize, Prim::SetSize]);
}

#[test]
fn filter_on_a_set_is_a_list_filter_rebuilt_as_a_set() {
    let (_, l) = lir("fn a(s: Set[Int]) -> Set[Int] = s.filter(it > 1);");
    let e = body(&l, "a");
    assert_eq!(prims(e)[..3], [Prim::SetOfList, Prim::ListFilter, Prim::SetList]);
    assert_eq!(e.ty, LTy::set(LTy::Int));
}

#[test]
fn a_range_type_is_int_and_its_bounds_are_a_check() {
    let (_, l) = lir("type Small = 1..=5;\nfn a(n: Small) -> Int = n;");
    let f = l.fns.iter().find(|f| f.info.name == "a").unwrap();
    assert_eq!(f.params[0].ty, LTy::Int);
    let small = l.types.iter().find(|t| t.info.name == "Small").unwrap();
    assert!(matches!(&small.def, TypeDef::Alias { of: DTy::Range { lo: 1, hi: 5, inclusive: true } }));
}

#[test]
fn a_claim_is_a_function_of_self() {
    let (_, l) = lir("type Pos = Int where self >= 1;\n@cases(1 -> 1)\nfn a(n: Pos) -> Int = n;");
    assert_eq!(l.claims.len(), 1);
    assert_eq!(l.claims[0].self_ty, LTy::Int);
    assert_eq!(prims(&l.claims[0].body), [Prim::IntGe]);
    green(&l);
}

#[test]
fn a_pattern_is_tests_then_bindings() {
    let (_, l) =
        lir("@cases(Some(2) -> 2, none -> 0)\nfn a(o: Option[Int]) -> Int = match o { Some(x) => x; none => 0; }");
    let ExprKind::Match { arms, .. } = &body(&l, "a").kind else { panic!() };
    assert!(matches!(arms[0].pat.steps.as_slice(), [PatStep::Tag { tag: 0, .. }, PatStep::Bind { .. }]));
    assert!(matches!(arms[1].pat.steps.as_slice(), [PatStep::Tag { tag: 1, .. }]));
    green(&l);
}

#[test]
fn else_unwraps_an_option_and_not_an_index() {
    let (_, l) =
        lir("fn a(o: Option[Int]) -> Int = o else 0;\nfn b(m: Map[Int, Option[Int]]) -> Option[Int] = m[1] else none;");
    assert!(matches!(body(&l, "a").kind, ExprKind::Else { unwrap: true, .. }));
    assert!(matches!(body(&l, "b").kind, ExprKind::Else { unwrap: false, .. }));
}

#[test]
fn a_condition_whose_side_leaves_keeps_no_flag() {
    let half = |other: &str| {
        let text = format!(
            "@cases(Some(4) -> 2, Some(1) -> 0, none -> 0)\nfn a(o: Option[Int]) -> Int = {{ if o.is(Some(n)) and n > 1 {{ return n - 2; }} else {{ {other} }} return 0; }}"
        );
        let (_, l) = lir(&text);
        green(&l);
        let ExprKind::Block(b) = &body(&l, "a").kind else { panic!("no block") };
        b.stmts.iter().filter(|s| matches!(s.kind, StmtKind::Let { .. })).count()
    };
    assert_eq!(half("if o == none { return 0; }"), 0);
    // A name stays inside its braces.
    assert_eq!(half("let x = 0; if o == none { return x; }"), 1);
}

#[test]
fn a_chain_of_options_with_else_has_one_type() {
    let (_, l) = lir(
        "@cases((none, Some(2)) -> 2, (none, none) -> 9, (Some(1), none) -> 1)\nfn a(x: Option[Int], y: Option[Int]) -> Int = x else y else 9;",
    );
    assert_eq!(body(&l, "a").ty, LTy::Int);
    green(&l);
}

#[test]
fn in_names_a_containment_primitive() {
    let (_, l) = lir("@cases(2 -> true)\nfn a(n: Int) -> Bool = n in Set(1, 2) and n in 1..=3 and \"b\" in \"abc\";");
    let ps = prims(body(&l, "a"));
    assert!(ps.contains(&Prim::SetContains) && ps.contains(&Prim::RangeHas) && ps.contains(&Prim::TextContains));
    green(&l);
}

#[test]
fn a_constructor_leaves_defaults_to_the_type() {
    let (_, l) =
        lir("type P(a: Int, b: Int = 7);\n@cases(1 -> 8)\nfn f(n: Int) -> Int = { let p = P(n); return p.a + p.b; }");
    let mut absent = 0;
    spec_lang_lir::walk::exprs(body(&l, "f"), &mut |x| {
        if let ExprKind::Construct { args, .. } = &x.kind {
            absent = args.iter().filter(|a| a.is_none()).count();
        }
    });
    assert_eq!(absent, 1);
    green(&l);
}

#[test]
fn out_line_is_a_named_effect_and_out_text_reads_its_pretend() {
    let (_, l) = lir("rule hi() = { out.line(\"hi\"); }\ntest says_hi = { hi(); assert out.text == \"hi\\n\"; }");
    let r = l.rules.iter().find(|r| r.info.name == "hi").unwrap();
    let Body::Expr(e) = &r.body else { panic!() };
    let mut names = Vec::new();
    spec_lang_lir::walk::exprs(e, &mut |x| {
        if let ExprKind::Effect { name, .. } = &x.kind {
            names.push(name.clone());
        }
    });
    assert_eq!(names, ["out.line"]);
    assert!(l.handlers.iter().any(|h| h.name == "out" && h.pretend.is_some()));
    green(&l);
}

#[test]
fn an_instance_is_made_once_for_each_list_of_arguments_behind_the_programs() {
    let (_, l) = lir("type Pair[A, B](first: A, second: B);
fn swap[A, B](p: Pair[A, B]) -> Pair[B, A] = Pair(p.second, p.first);
fn never_called[A](a: A) -> A = a;
fn there_and_back(n: Int) -> Pair[Int, Text] = swap(swap(Pair(n, \"a\")));
type Names = List[Text];
fn again(n: Int, xs: Names) -> Pair[Names, Int] = swap(Pair(n, xs));
test same = { assert there_and_back(3) == Pair(3, \"a\") and again(1, []).second == 1; }");
    let types: Vec<&str> = l.types.iter().skip(2).map(|t| t.info.qualified.as_str()).collect();
    assert_eq!(
        types,
        [
            "m.Pair",
            "m.Names",
            "m.Pair[Int, Text]",
            "m.Pair[Text, Int]",
            "m.Pair[List[Text], Int]",
            "m.Pair[m.Names, Int]",
            "m.Pair[Int, List[Text]]"
        ]
    );
    // The same values under another name: what a draw tells apart, and a `fn` does not.
    let views: Vec<usize> = (0..).zip(&l.types).filter(|(_, t)| t.view_of.is_some()).map(|(i, _)| i).collect();
    assert_eq!((views, l.types[7].view_of), (vec![7], Some(TypeId(6))));
    let fns: Vec<&str> = l.fns.iter().map(|f| f.info.qualified.as_str()).collect();
    let own = ["m.swap", "m.never_called", "m.there_and_back", "m.again"];
    assert_eq!(fns[..4], own);
    assert_eq!(fns[4..], ["m.swap[Text, Int]", "m.swap[Int, Text]", "m.swap[Int, List[Text]]"]);
    assert!(l.types.iter().skip(4).all(|t| l.written(&t.info) == "Pair" && t.info.args.len() == 2));
    green(&l);
}

/// A printer writes `Info.name`: an identifier, one in its module, with the arguments in it. `show` writes what the source
/// has.
#[test]
fn an_instance_has_a_name_for_a_printer_and_one_for_show() {
    let (_, l) = lir("type Pair[A, B](first: A, second: B);
type PairIntText(n: Int);
type Row(status: Int);
fn twice[T](x: T) -> Pair[T, T] = Pair(x, x);
fn twice_int(x: Int) -> Int = x;
const twice_text = 1;
test named = {
  assert twice(1).first == twice_int(1) and twice(\"a\").first.size == twice_text;
  assert twice([Pair(1, \"a\")]).first[0].first == PairIntText(1).n and twice(Row(2)).first.status == 2;
  assert twice((1, Map(true -> none))).first == (1, Map(true -> Some(3)));
}");
    let named = |i: &spec_lang_lir::Info| (i.name.clone(), i.qualified.clone(), l.written(i).to_string());
    let instance = |i: &&spec_lang_lir::Info| !i.args.is_empty();
    let types: Vec<_> = l.types.iter().map(|t| &t.info).filter(instance).map(named).collect();
    let fns: Vec<_> = l.fns.iter().map(|f| &f.info).filter(instance).map(named).collect();
    let row = |(name, qualified, shown): (&str, &str, &str)| (name.into(), qualified.into(), shown.into());
    let mut types_wanted = vec![
        row(("PairIntInt", "m.Pair[Int, Int]", "Pair")),
        row(("PairIntText2", "m.Pair[Int, Text]", "Pair")),
        row((
            "PairListPairIntText2ListPairIntText2",
            "m.Pair[List[m.Pair[Int, Text]], List[m.Pair[Int, Text]]]",
            "Pair",
        )),
        row(("PairRowRow", "m.Pair[m.Row, m.Row]", "Pair")),
        row(("PairTextText", "m.Pair[Text, Text]", "Pair")),
    ];
    types_wanted.push(row((
        "PairTupleIntMapBoolOptionIntTupleIntMapBoolOptionInt",
        "m.Pair[(Int, Map[Bool, Option[Int]]), (Int, Map[Bool, Option[Int]])]",
        "Pair",
    )));
    let sorted = |mut all: Vec<(String, String, String)>| {
        all.sort();
        all
    };
    assert_eq!(sorted(types), sorted(types_wanted));
    let names: Vec<String> = sorted(fns).into_iter().map(|(name, _, shown)| format!("{name} {shown}")).collect();
    let wanted = ["int_2", "list_pair_int_text2", "row", "text_2", "tuple_int_map_bool_option_int"];
    assert_eq!(names, wanted.map(|n| format!("twice_{n} twice")));
}

/// What reads, builds, copies, matches or writes a value names the instance it is of: nothing is of a generic type.
#[test]
fn no_node_names_a_generic_declaration() {
    let (_, l) = lir("type Pair[T](first: T, second: T);
type Tree[T] = Leaf | Node(item: T, next: Pair[Tree[T]]);
state best: Pair[Int] = Pair(1, 2);
rule raise(n: Int) = { best.second = n; best = best.with(first: best.second + n); }
fn first[T](t: Tree[T]) -> Option[T] = match t { Leaf => none; Node(x, _) => Some(x); }
fn depth[T](t: Tree[T]) -> Int = if t.is(Node(_, _)) then 1 + depth(t.next.first) else 0;
law kept(t: Trace[raise]) = t.steps.all(s => s.after.best.second == s.event.n);
test grows = { raise(3); let t = Node(1, Pair(Leaf, second: Leaf)); assert first(t) == Some(1) and depth(t) == 1; }");
    let text = spec_lang_lir::print::json::program(&l).to_string();
    for (id, _) in l.types.iter().enumerate().filter(|(_, t)| matches!(t.def, TypeDef::Template)) {
        let named = format!("\"type\":{id}");
        let ends = |at: usize| !text[at + named.len()..].starts_with(|c: char| c.is_ascii_digit());
        assert!(!text.match_indices(&named).any(|(at, _)| ends(at)), "a node names the type {id}");
    }
    green(&l);
}

/// A contract is asked of the rows that the caller may read, like the body: of a `fn` that has an `@access`, and of one
/// that it calls.
#[test]
fn a_contract_is_asked_of_what_a_caller_may_read() {
    let (_, l) = lir("type Note(owner: Text, text: Text);
@access(owner -> all) state notes: Map[Int, Note];
@access(true) rule add(by: Text, id: Int) = { notes[id] = Note(by, text: \"\"); }
@access(true) @post(result == notes.size + 1) fn mine(by: Text) -> Int = count(1);
@pre(notes.size < 2) fn count(more: Int) -> Int = notes.size + more;
test each_has_one = { add(\"ana\", id: 1); add(\"bob\", id: 2); mine(\"ana\") -> 2; mine(\"bob\") -> 2; }");
    green(&l);
}

/// All the data that is written there before any of it is checked, computed in the order written; then the fields in
/// the order of the type, each with its default and its claim.
#[test]
fn data_of_an_error_is_computed_as_the_engine_does() {
    let (_, l) = lir("type Off(at: 0..=9, by: Int);
type Two(a: Int, b: Int);
type Said(a: 0..=9 = low(2), b: Int, c: 0..=9 = low(1));
type Low(n: Int);
type High(n: Int);
fn low(n: Int) -> Int = if n > 0 then n else fail Low(n);
fn high(n: Int) -> Int = if n < 9 then n else fail High(n);
fn off(n: Int) -> Int = fail Off(n, by: high(n));
fn two(n: Int) -> Int = fail Two(b: high(n), a: low(-n));
fn said(n: Int) -> Int = fail Said(b: high(n));
@guard(n < 5 else Off(n, by: high(n)))
rule stay(n: Int) = { }
@guard(n < 5 else Two(b: high(n), a: low(-n)))
rule go(n: Int) = { }
@guard(n < 5 else Said(b: high(n), a: 4))
rule say(n: Int) = { }
test t = {
  off(8) -> fail Off(8, by: 8); off(12) -> fail High(12);
  two(9) -> fail High(9); two(8) -> fail Low(-8);
  said(9) -> fail High(9); said(1) -> fail Said(2, b: 1, c: 1);
  stay(8) -> fail Off(8, by: 8); stay(12) -> fail High(12);
  go(9) -> fail High(9); go(8) -> fail Low(-8);
  say(9) -> fail High(9); say(8) -> fail Said(4, b: 8, c: 1);
}");
    green(&l);
}

/// A broken contract says which call broke it, and in that call no value that has a label.
#[test]
fn a_broken_contract_says_no_value_with_a_label() {
    let (_, l) = lir("@secret type Secret = Text;
fn mark() -> Secret = [\"zz\", \"qq\"].join(\"\");
@pre(key == \"\") fn needs(n: Int, @secret key: Text) -> Int = n;
@post(result == \"\") fn echo(n: Int, key: Secret) -> Secret = if n > 0 then key else \"\";
test pre = { assert needs(7, key: mark()) == 7; }
test post = { assert echo(7, key: mark()) == \"\"; }");
    let said: Vec<Vec<String>> =
        eval::run_all(&l, Config { jobs: 1, ..Config::default() }).into_iter().map(|c| c.diag.unwrap().notes).collect();
    assert_eq!(
        said,
        [["in the call needs(n: 7, key: ?secret)"], ["echo(n: 7, key: ?secret) gave ?secret"]],
        "a value with a label was said"
    );
}

/// A value of `Pair[Seat]` is made as a `Pair[Int]`, and asked for more where the first is written.
#[test]
fn an_argument_with_a_claim_makes_a_view() {
    let (_, l) = lir("type Seat = 1..=3;
type Pair[T](first: T, more: Option[Pair[T]] = none);
state best: Pair[Seat] = Pair(1);
state some: Pair[Int] = Pair(9);
fn same[T](x: T) -> T = x;
rule put(n: Int) = { best = Pair(n); some = best; }
test t = { put(3); assert same[List[1..=3]]([1]) == [1] and same([4]) == [4] and some == Pair(3); }");
    green(&l);
    let views: Vec<(&str, &str)> = l
        .types
        .iter()
        .filter_map(|t| Some((t.info.qualified.as_str(), l.ty(t.view_of?).info.qualified.as_str())))
        .collect();
    assert_eq!(views, [("m.Pair[m.Seat]", "m.Pair[Int]")]);
    let values = |ty: &LTy| if let LTy::Named(t) = ty { l.ty(*t).view_of } else { panic!("{ty:?}") };
    assert!(l.states.iter().all(|s| values(&s.ty).is_none()) && l.states[0].ty == l.states[1].ty);
    assert_eq!(l.fns.iter().filter(|f| f.info.args.len() == 1).count(), 2, "one `same` for each claim");
}

/// What a view asks for more is asked wherever the value is written, however deep it stands.
#[test]
fn a_view_is_asked_for_its_claim() {
    let (_, l) = lir("type Seat = 1..=3;
type Pair[T](first: T, more: Option[Pair[T]] = none);
state best: Pair[Seat] = Pair(1);
rule put(n: Int) = { best = Pair(n); }
rule deep(n: Int) = { best = Pair(1, more: Some(Pair(n))); }
test first = { put(4); }
test further = { deep(4); }");
    let ran = eval::run_all(&l, Config { jobs: 1, ..Config::default() });
    let said: Vec<(&str, String)> = ran.into_iter().map(|c| c.diag.unwrap()).map(|d| (d.code, d.message)).collect();
    let broken = |place: &str| {
        ("E-CLAIM", format!("a write to m.best breaks its type: {place}field `first`: 4 is not in 1..=3"))
    };
    assert_eq!(said, [broken(""), broken("field `more`: ")]);
}

/// The tuple that `all(a: ..)` is here has no names: its text is made of its parts, and in a list there is none to make.
#[test]
fn the_text_of_an_all_has_its_names() {
    let rules = "rule one() -> Int = { return 1; }\nrule word() -> Text = { return \"w\"; }\n";
    let deep = "task deep() -> Text = \"{all(x: all(a: one(), b: word()), y: word())}\";
test t = { deep() -> \"all(x: all(a: 1, b: \\\"w\\\"), y: \\\"w\\\")\"; }";
    green(&lir(&format!("{rules}{deep}")).1);
    let listed = "task listed() -> Text = {\n  let r = all(a: one(), b: word());\n  return \"{[r]}\";\n}";
    let errors = spec_lang_lir::lower(&program(&format!("{rules}{listed}"))).unwrap_err();
    assert!(errors.iter().all(|d| d.code == "E-UNSUPPORTED" && d.message.contains("holds an `all(..)`")), "{errors:?}");
}

#[test]
fn a_foreign_body_is_an_extern_and_blocks_its_check() {
    let (_, l) = lir("@cases(1 -> 2)\nfn f(n: Int) -> Int = foreign c \"lib#twice\";");
    let f = l.fns.iter().find(|f| f.info.name == "f").unwrap();
    let Body::Extern(x) = &f.body else { panic!() };
    assert_eq!((x.lang.as_str(), x.library.as_str(), x.symbol.as_str()), ("c", "lib", "twice"));
    let r = eval::run_all(&l, Config::default());
    assert_eq!(r[0].status, Status::Blocked);
    assert!(r[0].blocked_by_foreign());
}

#[test]
fn the_first_option_that_is_there_stays_an_option() {
    let (_, l) = lir("fn at(xs: List[Int], i: Int) -> Option[Int] = if i < 0 then (fail Low) else xs.get(i);
fn either(i: Int, j: Int) -> Option[Int] = at([1, 2], i: i) else at([5, 6, 7], i: j);
fn sure(i: Int, j: Int) -> Int = at([1, 2], i: i) else at([5, 6, 7], i: j) else 9;
test t = {
  assert either(0, j: 0) == Some(1) and either(2, j: 2) == Some(7) and either(2, j: 3) == none;
  assert either(-1, j: 1) == Some(6);
  either(2, j: -1) -> fail Low;
  assert sure(0, j: 0) == 1 and sure(2, j: 2) == 7 and sure(2, j: 3) == 9 and sure(-1, j: -1) == 9;
}");
    green(&l);
}

#[test]
fn a_lambda_names_what_it_captures() {
    let (_, l) = lir("@cases(([1, 2], 1) -> [2, 3])\nfn f(xs: List[Int], k: Int) -> List[Int] = xs.map(x => x + k);");
    let mut caps = Vec::new();
    spec_lang_lir::walk::exprs(body(&l, "f"), &mut |x| {
        if let ExprKind::Lambda(lam) = &x.kind {
            caps = lam.captures.iter().map(|(n, _)| n.clone()).collect();
        }
    });
    assert_eq!(caps, ["k"]);
    green(&l);
}

#[test]
fn a_lambda_that_never_gives_a_value_has_the_result_its_place_wants() {
    let (_, l) = lir("fn hole(xs: List[Int]) -> List[Int] = xs.map(x => ?how);
fn refused(xs: List[Int]) -> List[Int] = { let ys = xs.map(x => fail No); return ys; }
fn counted(xs: List[Int]) -> Int = xs.map(x => ?how).size;
test none = { assert hole([]) == [] and refused([]) == [] and counted([]) == 0; }");
    for (name, wants) in [("hole", LTy::Int), ("refused", LTy::Int), ("counted", LTy::Unit)] {
        let mut results = Vec::new();
        spec_lang_lir::walk::exprs(body(&l, name), &mut |x| {
            if let ExprKind::Lambda(lam) = &x.kind {
                results.push(lam.result.clone());
            }
        });
        assert_eq!(results, [wants], "{name}");
    }
    green(&l);
}

#[test]
fn an_empty_literal_nothing_types_is_unit() {
    let (_, l) = lir("test t = { assert [] + [] == []; }");
    green(&l);
}

/// What the lowering says to `src`, which may use the library `made`.
const MADE: &str =
    "@allows(rule)\nnote slow(n: Int);\npub type Ink = dark | light;\npub fn dry(i: Ink) -> Bool = i == dark;
pub type Drop(size: Int where self > 0);\npub type Pot[T](of: T, drops: List[Drop] = [Drop(1)]);
pub fn full[T](p: Pot[T], from: Int) -> Bool = p.drops.map(it.size).sum() >= from;";

/// Modules that may use the libraries of `held`, each with its name and its words.
fn with_held(held: &[(&str, &str)], modules: &[(&str, &str)]) -> Checked {
    let files = held.iter().map(|(name, text)| (format!("held/{name}/vocab.slg").into(), text.to_string()));
    let libs = LibPath { dirs: vec!["held".into()], files: files.collect(), ..LibPath::default() };
    let sources = modules.iter().map(|(name, src)| (name.to_string(), format!("{name}.slg"), src.to_string()));
    let prog = spec_lang_ir::load_sources_with(sources.collect(), &libs);
    Checked::typed(prog.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap()
}

fn refusals(src: &str) -> Vec<(String, u32)> {
    refusals_of(&with_held(&[("made", MADE)], &[("m", src)]))
}

fn refusals_of(p: &Checked) -> Vec<(String, u32)> {
    let ds = spec_lang_lir::lower(p).unwrap_err();
    assert!(ds.iter().all(|d| d.code == "E-UNSUPPORTED"), "{ds:?}");
    ds.into_iter().map(|d| (d.message, p.prog.sources.location(d.span.unwrap()).line)).collect()
}

#[test]
fn what_a_library_says_and_no_table_holds_is_refused() {
    let one = |what: &str, line: u32| vec![(format!("unsupported: {what}"), line)];
    assert_eq!(refusals("use made;\n@slow(3)\nrule go() = { }"), one("a note of a library", 2));
    // `jar` offers what takes an `Ink` of `made`, a name that the program has for a module of its own.
    let made =
        format!("{MADE}\n@uses(well.write)\nhandler well {{\n  @uses(well.write)\n  rule fill(i: Ink = dark);\n}}");
    let go = "use jar;\n@uses(well.write)\nrule go() = { well.fill(); }";
    let modules = [("made", "fn wet() -> Bool = true;"), ("m", go)];
    let taken = refusals_of(&with_held(&[("made", &made), ("jar", "use made.well;")], &modules));
    assert_eq!(taken, one("a module with the name of the library `made`", 3));
}

/// What a library makes its words of stands in a module of its name, behind those of the program, and only when named.
#[test]
fn a_type_and_a_function_beside_the_words_of_a_library_are_declarations_like_any() {
    let modules = |src: &str| {
        let l =
            spec_lang_lir::lower(&with_held(&[("made", MADE)], &[("m", src)])).unwrap_or_else(|ds| panic!("{ds:?}"));
        green(&l);
        for info in l.types.iter().map(|t| &t.info).chain(l.fns.iter().map(|f| &f.info)) {
            let module = &l.modules[info.module.index()];
            assert_eq!((module.id, info.qualified.starts_with(&format!("{}.", module.name))), (info.module, true));
        }
        l.modules.iter().map(|m| m.name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(modules("use made;\ntest t = { assert dry(dark) and not dry(light); }"), ["core", "m", "made"]);
    let pots = "use made;\nstate pot: Pot[Text] = Pot(\"red\");
@uses(pot.write) rule pour(n: Int) = { pot = pot.with(drops: [Drop(n)]); }
test one_is_too_few = { assert not full(pot, from: 2); pour(4); assert full(pot, from: 4) and \"{pot.of}\" == \"red\"; }";
    assert_eq!(modules(pots), ["core", "m", "made"]);
    assert_eq!(modules("use made;\ntest t = { assert 1 < 2; }"), ["core", "m"]);
}

/// The printers name one in which more happens than calls by a form of its own.
#[test]
fn a_law_over_two_traces_says_whether_more_happens_than_calls() {
    let named = |rules: &str| {
        let head = "state n: Int = 0;\nstate at: Time = 0s;\nevent moved();\n";
        let law = "law two(a: Trace[up], b: Trace[up]) = a.steps.size >= 0 or b.steps.size > 9;";
        let (_, l) = lir(&format!("{head}{rules}\n{law}"));
        assert_eq!(l.laws[0].beside, Some(1));
        !spec_lang_lir::pending::compared_worlds(&l).is_empty()
    };
    assert!(!named("rule up() = { n = n + 1; }"));
    for rules in [
        "@uses(at.write, clock.read)\nrule up() = { at = now(); }",
        "@on(every(1s))\nrule up() = { n = n + 1; }",
        "@uses(moved.emit)\nrule up() = { moved.emit(); }\n@on(moved)\nrule hear() = { n = n + 1; }",
    ] {
        assert!(named(rules), "{rules}");
    }
}

/// Its number is the one it has in the program; the types of a library have others here, or none.
#[test]
fn an_id_of_a_type_of_a_library_goes_by_its_name() {
    let src = "use made;\nstate worn: Set[Id[Ink]];\n@uses(worn.write)\nrule wear(i: Id[Ink]) = { worn.insert(i); }
test t = { for n in 3..=4 { wear(Id(n)); } assert worn == Set(Id(3), Id(4)); }
type Tag[T](of: Id[T]);
test u = { let tag: Tag[Int] = Tag(Id(4)); assert tag.of == Id(4); }";
    let l = spec_lang_lir::lower(&with_held(&[("made", MADE)], &[("m", src)])).unwrap_or_else(|ds| panic!("{ds:?}"));
    green(&l);
    let named = |name: &str| Brand::Name(name.into());
    assert_eq!(l.states[0].ty, LTy::set(LTy::Id(named("Ink"))));
    let tag = l.types.iter().find(|t| !t.info.args.is_empty()).unwrap();
    let TypeDef::Record { fields } = &tag.def else { panic!("{tag:?}") };
    assert_eq!(fields[0].check, DTy::Id(named("Int")));
}

/// The words of a library: a handler that only declares a trigger, whose argument has a type with a claim.
#[test]
fn a_rule_says_the_path_it_answers_to() {
    let vocab = "pub type Path = Text where self.starts_with(\"/\");\nhandler web {\n  @allows(on)\n  note post(path: Path);\n}";
    let src =
        "use web;\nstate paid: Int = 0;\n@on(web.post(\"/pay\"))\n@uses(paid.write)\npub rule pay() = { paid = 1; }
test t = { pay(); assert paid == 1; }";
    let l = spec_lang_lir::lower(&with_held(&[("web", vocab)], &[("m", src)])).unwrap_or_else(|ds| panic!("{ds:?}"));
    green(&l);
    let said: Vec<_> = l.rules.iter().flat_map(|r| &r.triggers).collect();
    let [path] = &said[..] else { panic!("{said:?}") };
    assert!(path.name == "web.post" && matches!(&path.args[0].value, NoteValue::Text(t) if t == "/pay"), "{path:?}");
}

/// So does a length of time, in nanoseconds, and a whole number.
#[test]
fn a_rule_says_how_often_it_is_called() {
    let vocab =
        "handler place {\n  @allows(on)\n  note update(every: Time where self > 0s, of: Int where self > 0 = 1);\n}";
    let src =
        "use place;\nstate seen: Int = 0;\n@on(place.update(every: 1min, of: 3))\nrule look() = { seen = seen + 1; }
test t = { look(); assert seen == 1; }";
    let l = spec_lang_lir::lower(&with_held(&[("place", vocab)], &[("m", src)])).unwrap_or_else(|ds| panic!("{ds:?}"));
    green(&l);
    let args = &l.rules.iter().flat_map(|r| &r.triggers).next().unwrap().args;
    let [every, of] = &args[..] else { panic!("{args:?}") };
    assert!(matches!(&every.value, NoteValue::Quantity { value: 60_000_000_000, unit } if unit == "ns"), "{every:?}");
    assert!(matches!(&of.value, NoteValue::Int(3)), "{of:?}");
}

#[test]
fn a_default_of_an_operation_stands_where_it_is_left_out() {
    let bell = |default: &str| {
        format!(
            "@uses(bell.write, bell.read)\nhandler bell {{\n  @uses(bell.write)\n  rule ring(n: Int, loud: Int = {default});\n  \
             @uses(bell.read)\n  test rung -> List[Int];\n}}\nhandler Quiet(sums: mut List[Int] = []) = {{\n  \
             bell.ring(n, loud) -> sums.push(n * loud);\n  bell.rung -> sums;\n}}\n\
             @uses(bell.write)\nrule go() = {{ bell.ring(3); bell.ring(1, loud: 5); }}\ntest rings = {{ go(); assert bell.rung == [6, 5]; }}"
        )
    };
    green(&lir(&bell("2")).1);
    let found = refusals(&bell("n"));
    assert_eq!(found, [("unsupported: a default of `loud` that needs another argument".to_string(), 13)]);
}

#[test]
fn a_handled_inner_refusal_undoes_the_inner_rules_writes() {
    // The card (How it runs 1): a failure leaves the world unchanged.
    let (_, l) = lir(
        "state n: Int = 0;\nrule inner() -> Int = { n = 5; fail No; }\nrule outer() -> Int = { return inner() else n; }\ntest t = { outer() -> 0; assert n == 0; }",
    );
    green(&l);
}

/// Who may move is asked behind who may call and before what must be so, and only where the record is there and leaves by
/// that edge. A clause that lets everybody in is no guard.
#[test]
fn who_may_move_is_a_guard_between_the_others() {
    use spec_lang_lir::GuardKind::{Access, Edge, Guard};
    let (_, l) = lir("type Status = Open | Done;
type Task(owner: Int, status: Status = Open);
state tasks: Map[Int, Task];
fn owns(by: Int, t: Task) -> Bool = t.owner == by;
@edge(Open -> Done, via: close, by: owns)
@edge(Done -> Open, via: reopen)
flow Life(at: Task.status);
@access(by > 0, true)
@guard(id < 9 else Far)
rule close(by: Int, id: Int) = { tasks[id].status = Done; }
@access(true)
rule reopen(by: Int, id: Int) = { tasks[id].status = Open; }
@given(tasks -> Map(1 -> Task(owner: 7), 9 -> Task(owner: 7)))
test asked = {
  close(0, id: 1) -> fail NotFound;
  close(8, id: 9) -> fail Forbidden;
  close(7, id: 9) -> fail Far;
  close(8, id: 2) -> fail Missing;
  close(7, id: 1);
  close(8, id: 1) -> fail IllegalMove;
  reopen(8, id: 1);
}");
    let kinds = |name: &str| {
        let rule = l.rules.iter().find(|r| r.info.name == name).unwrap();
        rule.guards.iter().map(|g| g.kind).collect::<Vec<_>>()
    };
    assert_eq!(kinds("close"), [Access, Edge, Guard]);
    assert_eq!(kinds("reopen"), []);
    green(&l);
}

/// `crash` of core is no rule that the program calls: a law says that one may come, also where nothing waits.
#[test]
fn a_law_that_traces_a_crash_meets_one_where_nothing_waits() {
    let of = |says: &str| {
        let head =
            "state n: Int = 0;\nrule put(x: Int) = { n = x; }\nlaw kept(t: Trace[put | crash]) = t.steps.all(s => ";
        lir(&format!("{head}{says});")).1
    };
    let l = of("s.event.is(put(_)) or s.event.is(crash()) and s.before.n == s.after.n");
    let named = |rules: &[RuleId]| rules.iter().map(|r| l.rule(*r).info.qualified.clone()).collect::<Vec<_>>();
    assert_eq!((named(&l.laws[0].traced), l.laws[0].crash), (vec!["m.put".to_string()], true));
    green(&l);
    let never = of("not s.event.is(crash())");
    let came = eval::run_all(&never, Config { jobs: 1, ..Config::default() });
    assert_eq!(came.iter().map(|c| c.status).collect::<Vec<_>>(), [Status::Fail]);
}

/// Who may write a row is asked before the write, for the caller of a rule that names none too, and a function with an
/// `@access` has its caller's rows in a local, which what it calls takes. Nothing is asked where nobody calls.
#[test]
fn whose_rows_they_are_is_asked_before_a_write_and_of_an_answer() {
    let (_, l) = lir("type Note(owner: Int, text: Int);
@access(owner -> all)
state notes: Map[Int, Note];
rule blank(id: Int) = { notes[id].text = 0; }
@access(true)
rule write(by: Int, id: Int) = { notes[id] = Note(owner: by, text: id); }
@access(true)
rule blank_mine(by: Int, id: Int) = { blank(id); }
fn total() -> Int = notes.values.map(it.text).sum();
@access(by > 0)
fn sum(by: Int) -> Int = [1].map(it * total()).sum();
test asked = {
  write(1, id: 5);
  write(2, id: 6);
  write(2, id: 5) -> fail Missing;
  blank_mine(2, id: 5) -> fail Missing;
  sum(1) -> 5;
  sum(0) -> fail NotFound;
  total() -> 11;
  blank(5);
  blank_mine(2, id: 6);
  total() -> 0;
}");
    let names = |infos: Vec<&spec_lang_lir::Info>| infos.into_iter().map(|i| i.name.clone()).collect::<Vec<_>>();
    let made = names(l.rules.iter().map(|r| &r.info).filter(|i| i.qualified.starts_with("kernel.")).collect());
    assert_eq!(made, ["m_blank_for"]);
    let asked = l.fns.iter().map(|f| &f.info).filter(|i| i.qualified.starts_with("kernel."));
    let seen: Vec<String> = names(asked.collect()).into_iter().filter(|n| n.ends_with("_seen")).collect();
    assert_eq!(seen, ["m_notes_seen", "m_total_seen"]);
    green(&l);
}

#[test]
fn a_rule_is_a_guarded_atomic_transition() {
    let (_, l) = lir(
        "state n: Int = 0;\n@guard(k > 0 else Bad)\nrule add(k: Int) = { n = n + k; if n > 10 { fail Big; } }\ntest t = { add(0) -> fail Bad; add(4); add(9) -> fail Big; assert n == 4; }",
    );
    let r = l.rules.iter().find(|r| r.info.name == "add").unwrap();
    assert_eq!(r.guards[0].error.name, "Bad");
    green(&l);
}

#[test]
fn an_apps_manifest_is_its_notes_and_reachable_rules() {
    let (_, l) = lir(
        "state n: Int = 0;\nrule bump() = { n = n + 1; }\n@on(cli(\"go\"))\nrule go() = { bump(); }\n@target(rust)\n@bin(\"x\")\napp A(rules: [go]);",
    );
    let m = &l.apps[0];
    assert_eq!(m.target.as_deref(), Some("rust"));
    assert_eq!(m.notes[0].name, "bin");
    let names: Vec<&str> = m.rules.iter().map(|r| l.rule(*r).info.name.as_str()).collect();
    assert_eq!(names, ["bump", "go"]);
    let go = l.rules.iter().find(|r| r.info.name == "go").unwrap();
    assert_eq!(go.triggers[0].name, "cli");
}

#[test]
fn the_text_and_json_renderings_are_stable() {
    let (_, l) = lir("type P(a: Int);\n@cases(P(1) -> 1)\nfn f(p: P) -> Int = p.a;");
    assert_eq!(spec_lang_lir::print::text::program(&l), spec_lang_lir::print::text::program(&l));
    let j = spec_lang_lir::print::json::program(&l).to_string();
    assert!(j.contains("\"check\":\"m.f case[0]\""));
}

/// The program of `src/golden/E-WORLD` that needs no run to be wrong.
#[test]
fn two_items_of_a_given_that_set_one_place_are_refused() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../golden/E-WORLD/seat-twice");
    let program = Checked::typed(spec_lang_ir::load_project(&dir).unwrap()).unwrap();
    let errors = spec_lang_lir::lower(&program).unwrap_err();
    let at = |d: &spec_lang_diag::Diag| program.prog.sources.location(d.span.unwrap()).line;
    let found: Vec<_> = errors.iter().map(|d| (d.code, at(d))).collect();
    assert_eq!(found, [("E-WORLD", 2)]);
}

/// Two parents that ran one pretend alike agree, a test may choose for itself, and a parent that named the pretend that
/// answers anyhow says nothing against one that ran another.
#[test]
fn a_test_has_the_pretends_of_all_it_starts_from() {
    let (_, l) = lir("@uses(mail.write) handler mail { @uses(mail.write) rule send(n: Int); }
handler Lost(after: Int = 0) = { mail.send(n) -> hold(n, after: after); }
fn hold(n: Int, after: Int) = { if n > after { fail Unreachable; } }
state told: Int = 0;
@uses(mail.write, told.write) rule tell(n: Int) = { mail.send(n); told = n; }
@given(Lost(after: 1)) test one = { tell(2) -> fail Unreachable; }
@given(Lost(after: 1 + 0)) test one_too = { tell(1); }
@given(Lost()) test none_at_all = { tell(1) -> fail Unreachable; }
@given(Lost(after: 9)) test nine = { tell(10) -> fail Unreachable; }
@given(one, one_too) test alike = { tell(2) -> fail Unreachable; assert told == 1; }
@given(one, none_at_all) test the_other_one = { tell(1); tell(2) -> fail Unreachable; }
@given(nine, one, Lost(after: 3)) test its_own = { tell(3); tell(4) -> fail Unreachable; }
@given(the_other_one, one_too) test further_on = { tell(1); tell(2) -> fail Unreachable; }");
    green(&l);
}
