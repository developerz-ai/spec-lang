//! Writes that do not stand where they happen: in a function that is held and called somewhere else, in the condition of
//! a loop, before a failure that somebody handles, in what a contract asks. Each stands behind a condition that no draw
//! meets, so no run of the audit sees it: what is said of it has to come from the terms alone.
#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_ir::{DeclRef, RuleId, mentions};
use spec_lang_lir::Lir;
use spec_lang_lir::eval::{Config, Machine, Status, run_all};
use spec_lang_lir::facts::Facts;
use spec_lang_prove::audit::{Audit, Auditor};
use spec_lang_prove::draw::Decl;
use spec_lang_prove::encode::{Encoder, Entry};
use spec_lang_prove::law::{self, By, LawReport, Standing, laws};
use spec_lang_prove::run::{LOOKS, Level, Options, Report, declarations, prove};
use spec_lang_prove::term::Terms;
use spec_lang_types::Checked;
use spec_lang_world::stack::with_stack;
use std::collections::BTreeSet;

/// Every way that a piece of a rule can write 7 into `n` without saying so where it stands.
const WAYS: [&str; 43] = [
    // Called, once or in a loop.
    "next(1);",
    "for x in xs { next(x); }",
    "var i = 0; while i < 1 { i = i + 1; next(i); }",
    "let s = try_call(same_number(next(1)));",
    // The condition of a loop, by a function and by a rule.
    "while next(1) > 9 { }",
    "while bump(1) > 9 { }",
    "var i = 0; while bump(i) < 1 { i = i + 1; }",
    // Called by an operation for each member.
    "let s = [1].map(next).size;",
    "let s = xs.map(next);",
    "let s = [1].filter(x => next(x) > 0).size;",
    "let s = [1].any(x => next(x) > 0);",
    "let s = [1].all(x => next(x) > 0);",
    "let s = [1].fold(0, (sum, x) => sum + next(x));",
    "let s = [1, 2].sort(next).size;",
    "let s = [1].map(next)[0];",
    "let s = [1].map(x => { n = 7; return x; }).size;",
    "let s = xs.map(x => bump(x)).size;",
    "if [1].map(next).size > 0 { }",
    "let s = if lock > 5 then [1].map(next).size else 0;",
    // One of several, or one that holds another.
    "let g = if lock > 5 then next else other; g(1);",
    "let g = if lock > 5 then next else other; let s = [1].map(g).size;",
    "let h = x => next(x); h(1);",
    "let h = x => [x].map(next).size; h(1);",
    "var g = other; for x in xs { let s = g(x); g = next; }",
    // Given to a function, or made by one.
    "let s = twice(next, 1);",
    "let s = each(next, xs);",
    "let s = down(next, 5);",
    "let g = same(next); g(1);",
    "let g = same(next); let s = [1].map(g).size;",
    "let g = xs.fold(other, (f, x) => next); let s = g(1);",
    // Held in a list or a map.
    "let fs = [next]; let s = fs[0](1);",
    "let fs = [next]; for f in fs { let s = f(1); }",
    "let fs = [next]; let s = fs.map(f => f(1)).size;",
    "let fs = Map(\"a\" -> next); let s = fs[\"a\"](1);",
    "let s = all_of([next], 1);",
    // Asked by the contract of a function.
    "let s = promises(next, 1);",
    "let s = asks(next, 1);",
    "let s = remembers(next, 1);",
    // By one that asks itself again, of which only the first question is looked at.
    "let s = promises_down(at_zero, 1);",
    "let s = asks_down(at_zero, 1);",
    "let s = remembers_down(at_zero, 1);",
    // Before a failure that is handled here.
    "let s = xs.map(x => { if x > 5 { n = 7; fail Bad(); } return x; }).size else 0;",
    "let s = xs.any(x => { if x > 5 { bump(x); fail Bad(); } return false; }) else true;",
];

/// One rule that comes to `way` where `r(2, lock: 338, [1, 9])` calls it, and for no arguments that anybody draws.
fn program(way: &str, notes: &str, rest: &str) -> String {
    format!(
        "type Bad();
state n: Int = 0;
state m: Int = 5;
fn same_number(x: Int) -> Int = x;
fn twice(f: Int -> Int, x: Int) -> Int = f(f(x));
fn each(f: Int -> Int, xs: List[Int]) -> Int = xs.map(f).size;
fn down(f: Int -> Int, k: 0..=9) -> Int = if k == 0 then 0 else f(k) + down(f, k - 1);
fn same(f: Int -> Int) -> (Int -> Int) = f;
fn all_of(fs: List[Int -> Int], x: Int) -> Int = fs.map(f => f(x)).size;
@post(f(k) == result)
fn promises(f: Int -> Int, k: Int) -> Int = k;
@pre(f(k) == k)
fn asks(f: Int -> Int, k: Int) -> Int = k;
@post(old(f(k)) == result)
fn remembers(f: Int -> Int, k: Int) -> Int = k;
@post(f(k) == k and (k == 0 or promises_down(f, k - 1) == k - 1))
fn promises_down(f: Int -> Int, k: 0..=3) -> Int = k;
@pre(f(k) == k and (k == 0 or asks_down(f, k - 1) == k - 1))
fn asks_down(f: Int -> Int, k: 0..=3) -> Int = k;
@post(old(f(k)) == k and old(k == 0 or remembers_down(f, k - 1) == k - 1))
fn remembers_down(f: Int -> Int, k: 0..=3) -> Int = k;
@uses(n.write)
rule bump(k: Int) -> Int = {{ n = 7; return k; }}
{notes}
rule r(key: 0..=999, lock: 0..=999999, xs: List[Int]) = {{
  let next = x => {{ n = 7; return x; }};
  let at_zero = x => {{ if x == 0 {{ n = 7; }} return x; }};
  let other = x => x;
  if key * 7 + 1000 == lock * 3 {{ {way} }}
}}
{rest}"
    )
}

fn lowered<T>(modules: &[(&str, &str)], f: impl FnOnce(&Checked, &Lir) -> T) -> T {
    let sources = modules.iter().map(|(name, text)| (name.to_string(), format!("{name}.slg"), text.to_string()));
    let loaded = spec_lang_ir::load_sources(sources.collect());
    let loaded = loaded.unwrap_or_else(|f| panic!("{modules:?}\n{}", f.render()));
    let checked = spec_lang_check::check(loaded).unwrap_or_else(|f| panic!("{:?}: {modules:?}", f.errors));
    let lir = spec_lang_lir::lower(&checked).unwrap();
    f(&checked, &lir)
}

fn claims(text: &str) -> Vec<Report> {
    let done = lowered(&[("m", text)], |checked, lir| {
        prove(&checked.prog, lir, &declarations(&checked.prog, lir), Options::default()).unwrap()
    });
    for r in &done {
        assert_eq!((&r.audit.wrong, &r.unsound, &r.refused), (&vec![], &vec![], &vec![]), "{text}");
    }
    done
}

fn is_proven(of: &[Report], key: &str) -> bool {
    let mut all = of.iter().flat_map(|r| &r.claims).filter(|c| c.key == key);
    let found = all.next().unwrap_or_else(|| panic!("no claim {key}"));
    assert!(all.next().is_none(), "two of {key}");
    matches!(found.level, Level::Proven { .. })
}

fn law_reports(modules: &[(&str, &str)]) -> Vec<LawReport> {
    let ask = |checked: &Checked, lir: &Lir| {
        with_stack(|| law::prove(&checked.prog, lir, &laws(&checked.prog, lir), &[], Options::default()))
    };
    let done = lowered(modules, ask);
    for r in &done {
        assert!(r.wrong.is_empty() && r.refused.is_empty() && !r.unsound, "{r:?}: {modules:?}");
    }
    done
}

fn law_of(modules: &[(&str, &str)], name: &str) -> Standing {
    let all = law_reports(modules);
    all.into_iter().find(|r| r.name == name).unwrap_or_else(|| panic!("no law {name}")).standing
}

/// How the evaluator ends the test `it_is_so`: with the code of what stopped it, if anything did.
fn ends(modules: &[(&str, &str)]) -> Option<&'static str> {
    let done = lowered(modules, |_, lir| run_all(lir, Config::default()));
    let it = done.into_iter().find(|o| o.name.ends_with(".it_is_so")).unwrap();
    (it.status != Status::Pass).then(|| it.diag.unwrap().code)
}

fn it_is_so(modules: &[(&str, &str)]) {
    assert_eq!(ends(modules), None, "{modules:?}");
}

#[test]
fn each_of_them_writes() {
    for way in WAYS {
        let rest = "test it_is_so = { r(2, lock: 338, xs: [1, 9]); assert n == 7; assert m == 5; }";
        it_is_so(&[("m", &program(way, "@uses(n.write)", rest))]);
    }
}

#[test]
fn no_promise_that_it_stays_is_proven() {
    for way in WAYS {
        let promised = |uses: &str, state: &str| {
            let notes = format!("@uses({uses})\n@post({state} == old({state}))");
            is_proven(&claims(&program(way, &notes, "")), "m.r#post")
        };
        assert!(!promised("n.write", "n"), "{way}");
        // Nothing writes this one, and that is still known.
        assert!(promised("m.read, n.write", "m"), "{way}");
    }
}

#[test]
fn no_law_that_it_stays_is_proven() {
    for way in WAYS {
        let text =
            program(way, "@uses(n.write)", "law it_stays(t: Trace[r]) = t.steps.all(it.after.n == it.before.n);");
        let known = law_of(&[("m", &text)], "m.it_stays");
        assert!(matches!(known, Standing::Refuted(_) | Standing::Unknown { .. }), "{known:?}: {way}");
    }
}

/// What the audit says of `r` where the terms say of the state `n` what they should, or, with `forgets`, that nobody wrote it.
fn audited(way: &str, forgets: bool, options: Options) -> Audit {
    lowered(&[("m", &program(way, "@uses(n.write)", ""))], |checked, lir| {
        let found = |name: &str| lir.rules.iter().position(|r| r.info.name == name).unwrap();
        let n = lir.states.iter().position(|s| s.info.name == "n").unwrap();
        let r = RuleId(found("r").try_into().unwrap());
        let facts = Facts::of(lir);
        let (at, mut enc) = (Machine::new(lir).unwrap(), Encoder::new(lir, &facts, "m.r").unwrap());
        let (inputs, mut outcome) = enc.rule(r).unwrap();
        enc.forget_states(Some(&outcome)).unwrap();
        if forgets {
            outcome.world[n] = inputs.world[n];
        }
        let looks = u64::from(Options::default().steps) * LOOKS;
        let mentions = mentions(&checked.prog, DeclRef::Rule(r));
        let mut auditor = Auditor::new(&mut enc, &at, Decl::Rule(r), (&inputs, Some(&outcome)), looks);
        auditor.run((&mentions, &[]), &BTreeSet::new(), &[], options).0
    })
}

/// A write that the encoder does not know of is seen by the audit alone, though it stands behind a condition that no draw
/// meets: the search says what meets it. Without its inputs no run comes there.
#[test]
fn the_audit_finds_each_that_the_terms_forget() {
    let drawn = Options { steps: 0, ..Options::default() };
    let left = |forgets: bool, options: Options| -> Vec<&str> {
        WAYS.into_iter().filter(|way| audited(way, forgets, options).wrong.is_empty()).collect()
    };
    assert_eq!(left(true, Options::default()), Vec::<&str>::new(), "nobody noticed");
    assert_eq!(left(true, drawn).len(), WAYS.len(), "a draw comes there");
    assert_eq!(left(false, Options::default()).len(), WAYS.len(), "a difference where there is none");
}

/// The same of a promise that the write breaks: a run that it stops never gets to its end, where the terms are held against
/// the world. That it was stopped by a claim the terms call true is enough, whatever else nobody looked into.
#[test]
fn the_audit_finds_each_that_a_promise_forgets() {
    let broken = |way: &str, options: Options| {
        lowered(&[("m", &program(way, "@uses(n.write)\n@post(n == old(n))", ""))], |checked, lir| {
            let r = RuleId(lir.rules.iter().position(|r| r.info.name == "r").unwrap().try_into().unwrap());
            let facts = Facts::of(lir);
            let (at, mut enc) = (Machine::new(lir).unwrap(), Encoder::new(lir, &facts, "m.r").unwrap());
            let (inputs, outcome) = enc.rule(r).unwrap();
            enc.forget_states(Some(&outcome)).unwrap();
            let is_post = |e: &Entry| matches!(e, Entry::Claim(c) if c.key == "m.r#post");
            let post = enc.log.iter().position(is_post).unwrap();
            if let Entry::Claim(c) = &mut enc.log[post] {
                c.goal = Terms::TRUE;
            }
            let looks = u64::from(Options::default().steps) * LOOKS;
            let mentions = mentions(&checked.prog, DeclRef::Rule(r));
            let mut auditor = Auditor::new(&mut enc, &at, Decl::Rule(r), (&inputs, Some(&outcome)), looks);
            auditor.comes_back = false;
            let (audit, seen) = auditor.run((&mentions, &[]), &BTreeSet::from([post]), &[], options);
            // Nothing calls `r` again, so it was this call that broke it, and the terms are wrong.
            seen[&post].broken.as_ref().is_some_and(|b| !b.unseen) || !audit.wrong.is_empty()
        })
    };
    let left = |options: Options| WAYS.into_iter().filter(|way| !broken(way, options)).collect::<Vec<_>>();
    assert_eq!(left(Options::default()), Vec::<&str>::new(), "nobody noticed");
    assert_eq!(left(Options { steps: 0, ..Options::default() }).len(), WAYS.len(), "a draw comes there");
}

/// The types of the states are asked something too, which is no way of a run; and what nothing speaks of is dropped.
#[test]
fn a_state_with_a_claim_is_no_branch() {
    let of = |states: &str| {
        let text = format!(
            "type Even = Int where self mod 2 == 0 or self > 9 and self < 20;\n{states}\
             pub fn f(x: Int) -> Int = if x * 7 + 1000 == 5719691354 then 1 else 0;"
        );
        let audit = claims(&text).remove(0).audit;
        (audit.branches.count(), audit.branches.missed().count())
    };
    assert_eq!(of("state a: Even = 0;\nstate b: Even = 0;\n"), of(""));
    assert_eq!(of(""), (2, 0));
}

/// A call of the same function is not looked into, and the terms say of none that it does not fail. It is a branch only of
/// one that can. The report says which side of a place no run came to, also where what stands there claims not to fail.
#[test]
fn a_call_that_cannot_fail_is_no_branch() {
    let of = |text: &str| {
        let audit = claims(text).remove(0).audit;
        let missed = audit.branches.missed().map(|(at, side)| (&text[at.lo as usize..at.hi as usize], side));
        (audit.branches.count(), missed.map(|(at, side)| format!("{at}: {}", side.as_str())).collect::<Vec<_>>())
    };
    let none: Vec<String> = Vec::new();
    let forks = "pub fn forks(t: Tree) -> Int = match t { Leaf => 0; Fork(a, b) => 1 + forks(a) + forks(b); }\n\
                 type Tree = Leaf | Fork(a: Tree, b: Tree);";
    assert_eq!(of(forks), (2, none.clone()));
    let first = "pub fn first(n: 0..=9, xs: List[Int]) -> Int = if n == 0 then xs[0] else first(n - 1, xs);";
    assert_eq!(of(first), (6, none));
    // The search does not look into products.
    let fails = "pub fn f(n: Int, xs: List[Int]) -> Int = if n * n == 956662004281 then xs[7] else 0;";
    assert_eq!(of(fails), (4, vec!["xs[7]: runs".into(), "xs[7]: fails".into(), "xs[7]: passes".into()]));
    let skips = "state m: Int = 0;\n@uses(m.write)\npub rule r(n: Int) = { if n * n != 956662004281 { m = n; } }";
    assert_eq!(of(skips), (2, vec!["if n * n != 956662004281 { m = n; }: skips".into()]));
}

/// The function counts its calls, so what it says of the first one is not so of the last. The state is as it was behind
/// it: nothing but the claim itself can tell.
#[test]
fn a_claim_in_a_function_is_one_of_each_call() {
    let of = |calls: &str, rest: &str| {
        format!(
            "state n: Int = 0;\nfn small(k: 0..=60) -> Int = k;\n@uses(n.write)\nrule r(xs: List[Int]) = {{\n\
             n = 0;\nlet next = x => {{ n = n + 1; return small(n); }};\n{calls}\nn = 0;\n}}\n{rest}"
        )
    };
    let long = vec!["1"; 61].join(", ");
    for calls in ["let s = xs.map(next);", "let s = xs.any(x => next(x) < 0);", "for x in xs { next(x); }"] {
        let broken = of(calls, &format!("test it_is_so = {{ r([{long}]); }}"));
        assert_eq!(ends(&[("m", &broken)]), Some("E-CLAIM"), "{calls}");
        assert!(!is_proven(&claims(&of(calls, "")), "m.r#arg:small.k"), "{calls}");
    }
    let once = claims(&of("let s = next(1);", ""));
    assert!(is_proven(&once, "m.r#arg:small.k"));
}

/// What a library or a chance gives is in no state, so two calls of a function that asks one need not agree.
#[test]
fn a_function_that_asks_outside_may_answer_anew() {
    let of = |peek: &str, between: &str, rest: &str| {
        format!(
            "@uses(box.read, box.write)
handler box {{
  @uses(box.read)
  fn get -> Int;
  @uses(box.write)
  rule put(x: Int);
}}
handler Pretend(held: mut List[Int] = []) = {{
  box.get -> held.size;
  box.put(x) -> held.push(x);
}}
state n: Int = 0;
fn given(f: Int -> Int, k: 0..=9) -> Int = if k == 0 then f(0) else given(f, k - 1);
{peek}
rule r(key: 0..=999, lock: 0..=999999) -> Bool = {{
  if key * 7 + 1000 == lock * 3 {{
    let one = peek();
    {between}
    let two = peek();
    return one == two;
  }}
  return true;
}}
law the_same(t: Trace[r]) = t.steps.all(not it.reply.is(Ok(false)));
{rest}"
        )
    };
    let differs = "test it_is_so = { assert not r(2, lock: 338); }";
    for peek in [
        "@uses(box.read)\nfn peek() -> Int = box.get;",
        "@uses(box.read)\nfn deeper() -> Int = box.get;\n@uses(box.read)\nfn peek() -> Int = deeper();",
        "@uses(box.read)\nfn peek() -> Int = given(x => box.get, 3);",
    ] {
        it_is_so(&[("m", &of(peek, "box.put(3);", differs))]);
        let known = law_of(&[("m", &of(peek, "box.put(3);", ""))], "m.the_same");
        assert!(matches!(known, Standing::Refuted(_) | Standing::Unknown { .. }), "{known:?}: {peek}");
    }
    // One that asks only its arguments and the states is one value, though nobody works out which.
    let twice = |last: &str| {
        format!(
            "@uses(box.read)\nhandler box {{\n  @uses(box.read)\n  fn get -> Int;\n}}\nhandler Pretend() = {{\n  box.get -> 3;\n}}\nstate n: Int = 0;\n\
             @uses(box.read)\nfn down(k: 0..=9) -> Int = if k == 0 then {last} else down(k - 1);\n\
             @uses(box.read)\n@post(result)\nrule r(k: 0..=9) -> Bool = {{ return down(k) == down(k); }}"
        )
    };
    assert!(is_proven(
        &claims(
            &twice("n")
                .replace("@uses(box.read)\nfn down", "@uses(n.read)\nfn down")
                .replace("@uses(box.read)\n@post", "@uses(n.read)\n@post")
        ),
        "m.r#post"
    ));
    assert!(!is_proven(&claims(&twice("box.get")), "m.r#post"));
}

/// A list may have a member twice, and a library need not answer both alike.
#[test]
fn an_answer_for_each_member_is_none_of_the_member() {
    let of = |function: &str, rest: &str| {
        format!(
            "@uses(box.read, box.write)
handler box {{
  @uses(box.read)
  fn get -> Int;
  @uses(box.write)
  rule put(x: Int);
}}
handler Pretend(held: mut List[Int] = []) = {{
  box.get -> held.size;
  box.put(x) -> held.push(x);
}}
rule r(key: 0..=999, lock: 0..=999999, xs: List[Int]) -> Bool = {{
  if key * 7 + 1000 == lock * 3 and xs.all(it == 1) {{
    let ys = xs.map({function});
    return ys.all(y => ys.all(z => y == z));
  }}
  return true;
}}
law alike(t: Trace[r]) = t.steps.all(not it.reply.is(Ok(false)));
{rest}"
        )
    };
    let counts = "x => { box.put(x); return box.get; }";
    it_is_so(&[("m", &of(counts, "test it_is_so = { assert not r(2, lock: 338, xs: [1, 1]); }"))]);
    let known = law_of(&[("m", &of(counts, ""))], "m.alike");
    assert!(matches!(known, Standing::Refuted(_) | Standing::Unknown { .. }), "{known:?}");
}

/// Numbers of ordinary types make a range that no list has room for: such a call is stopped, and makes no step.
#[test]
fn a_call_that_is_stopped_for_its_size_is_no_step() {
    let of = |most: u32, rest: &str| {
        format!(
            "state n: Int = 1;\n@uses(n.write)\n\
             rule r(a: 0..={most}, b: 0..={most}) = {{ n = if (1..=a * b).list.any(it == -1) then 0 else 1; }}\n\
             law one(t: Trace[r]) = t.steps.all(it.after.n == 1);\n{rest}"
        )
    };
    assert_eq!(ends(&[("m", &of(4000, "test it_is_so = { r(3523, b: 2839); }"))]), Some("E-RUNTIME"));
    let known = law_of(&[("m", &of(4000, ""))], "m.one");
    assert!(matches!(known, Standing::Refuted(_) | Standing::Unknown { .. }), "{known:?}");
}

/// Whoever looks at `set` has a value for `x`, so what its default claims is owed where it is left out.
#[test]
fn a_default_is_worked_out_by_the_caller() {
    let of = |least: &str, rest: &str| {
        format!(
            "state n: Int = 0;\n@pre(y > {least})\nfn low(y: Int) -> Int = y;\n\
             @uses(n.write)\nrule set(k: 0..=9, x: Int = low(k)) = {{ n = x; }}\n\
             @uses(n.write)\nrule r(k: 0..=9) = {{ set(k); }}\n\
             law ends(t: Trace[r]) = t.steps.all(it.reply.is(Ok(_)));\n{rest}"
        )
    };
    assert_eq!(ends(&[("m", &of("0", "test it_is_so = { r(0); }"))]), Some("E-CLAIM-PRE"));
    let known = law_of(&[("m", &of("0", ""))], "m.ends");
    assert!(matches!(known, Standing::Refuted(_) | Standing::Unknown { .. }), "{known:?}");
    let known = law_of(&[("m", &of("-1", ""))], "m.ends");
    assert!(matches!(known, Standing::Proven { .. }), "{known:?}");
    assert!(is_proven(&claims(&of("-1", "")), "m.r#pre:low"));
}

/// Nothing is of the type `Empty`, so no run goes on behind a call that promises one. That says nothing of the runs that
/// never make such a call.
#[test]
fn a_type_without_a_value_shows_nothing() {
    let of = |elsewhere: &str, rest: &str| {
        format!(
            "type Empty = Int where self > 3 and self < 2;\nstate n: Int = 0;\n\
             rule none(k: 0..=3) -> Empty = {{ if k > 0 {{ return none(k - 1); }} return 5; }}\n\
             @pre(k > 99)\nfn never(k: Int) -> Empty = k;\n\
             @uses(n.write)\n@post(n == old(n))\nrule r(key: 0..=999, lock: 0..=999999, xs: List[Int]) = {{\n\
             if key == 777 {{ {elsewhere} }}\nif key * 7 + 1000 == lock * 3 {{ n = 7; }}\n}}\n{rest}"
        )
    };
    for elsewhere in ["let e = none(1);", "var e: Empty = never(1); for x in xs { e = never(x); }"] {
        let broken = of(elsewhere, "test it_is_so = { r(2, lock: 338, xs: []); }");
        assert_eq!(ends(&[("m", &broken)]), Some("E-CLAIM-POST"), "{elsewhere}");
        assert!(!is_proven(&claims(&of(elsewhere, "")), "m.r#post"), "{elsewhere}");
    }
}

/// A law that is stopped does not hold, also where a range in it is too long to be a list.
#[test]
fn a_law_that_is_stopped_for_its_size_does_not_hold() {
    let of = |by: u32, rest: &str| {
        format!(
            "state n: 0..=999999 = 0;\n@uses(n.write)\nrule r(k: 0..=999999) = {{ n = k; }}\n\
             law room(t: Trace[r]) = t.states.all(w => w.n * 3 != 1014651 or (1..=w.n * {by}).list.size > 0);\n{rest}"
        )
    };
    let stopped = of(30, "test it_is_so = { r(338217); assert (1..=n * 30).list.size > 0; }");
    assert_eq!(ends(&[("m", &stopped)]), Some("E-RUNTIME"));
    let known = law_of(&[("m", &of(30, ""))], "m.room");
    assert!(matches!(known, Standing::Refuted(_) | Standing::Unknown { .. }), "{known:?}");
    let known = law_of(&[("m", &of(3, ""))], "m.room");
    assert!(matches!(known, Standing::Proven { .. }), "{known:?}");
}

/// The claim of a type may call something in a wrong way. That is a mistake of the program, and no defect of the terms.
#[test]
fn a_claim_of_a_type_that_is_stopped() {
    let text = "fn small(y: 0..=9) -> Bool = y > 2;\ntype S = Int where small(self);\npub fn h(x: Int) -> S = x;";
    assert!(!is_proven(&claims(text), "m.h#result"));
}

/// `kept` is broken by a rule of another module, which `zero` does not trace: no rule of `zero` shows that.
#[test]
fn a_law_leans_on_no_law_that_something_else_breaks() {
    let one = |x: &str| {
        format!("state n: Int = 0;\n@uses(n.write)\npub rule b(x: Int) = {{ n = {x}; }}\npub fn now_is() -> Int = n;")
    };
    let two = "use one;
state k: Int = 0;
@uses(k.write, one.n.read)
rule a() -> Int = { k = 1; return one.now_is(); }
law kept(t: Trace[a | one.b]) = t.states.all(w => w.n == 0);
law zero(t: Trace[a]) = t.steps.all(it.reply.is(Ok(0)));";
    let breaks = format!("{two}\ntest it_is_so = {{ one.b(5); assert a() == 5; }}");
    it_is_so(&[("one", &one("x")), ("two", &breaks)]);
    let known = law_of(&[("one", &one("x")), ("two", two)], "two.zero");
    assert!(matches!(known, Standing::Refuted(_) | Standing::Unknown { .. }), "{known:?}");
    let known = law_of(&[("one", &one("x * 0")), ("two", two)], "two.zero");
    assert!(matches!(&known, Standing::Proven { by: By::Steps, leans, .. } if leans == &["two.kept"]), "{known:?}");
}

/// `kept` is about what `put` does, and `far`, which nothing traces, puts something else. That is no step of `put` alone:
/// what it is called with, only its callers say.
#[test]
fn a_law_leans_on_no_law_that_a_caller_breaks() {
    let of = |by: &str, rest: &str| {
        format!(
            "state n: Int = 0;\nstate k: Int = 0;\nrule put(x: Int) = {{ n = x; }}\n\
             @uses(n.write)\npub rule far() = {{ put({by}); }}\n\
             @uses(k.write, n.read)\nrule a() -> Int = {{ k = 1; return n; }}\n\
             law kept(t: Trace[far]) = t.states.all(w => w.n == 0);\n\
             law zero(t: Trace[a]) = t.steps.all(it.reply.is(Ok(0)));\n{rest}"
        )
    };
    it_is_so(&[("m", &of("5", "test it_is_so = { far(); assert a() == 5; }"))]);
    let known = law_of(&[("m", &of("5", ""))], "m.zero");
    assert!(matches!(known, Standing::Refuted(_) | Standing::Unknown { .. }), "{known:?}");
    // Whatever `put` could do with another number.
    let known = law_of(&[("m", &of("0", ""))], "m.zero");
    assert!(matches!(&known, Standing::Proven { leans, .. } if leans == &["m.kept"]), "{known:?}");
}

/// The same where every trace of a small world is run: a start that a law rules out is one all the same where a call
/// leads to it.
#[test]
fn a_small_world_starts_wherever_calls_lead() {
    let one = |to: u8| format!("state n: 0..=3 = 0;\n@uses(n.write)\npub rule b() = {{ n = {to}; }}");
    let two = "use one;
state m: 0..=3 = 0;
@uses(m.write)
rule a(k: 0..=3) = { m = k; }
law kept(t: Trace[a | one.b]) = t.states.all(w => w.n == 0);
law first(t: Trace[a]) = t.states.first.n == 0 and t.states.last.n == 0;";
    let known = law_of(&[("one", &one(2)), ("two", two)], "two.first");
    assert!(matches!(known, Standing::Refuted(_) | Standing::Unknown { .. }), "{known:?}");
    let known = law_of(&[("one", &one(0)), ("two", two)], "two.first");
    assert!(matches!(known, Standing::Bounded { .. }), "{known:?}");
}

/// The members are added one after the other, and a sum that fits may be more than a number holds on the way.
#[test]
fn a_sum_fits_on_the_way_to_it_too() {
    let of = |body: &str, rest: &str| format!("pub fn f(a: Int, k: 0..=9) -> Int = {body};\n{rest}");
    for body in ["[a, 1, -a].sum()", "[a, 1, -a].sum(x => x)"] {
        let big = of(body, "test it_is_so = { assert f(170141183460469231731687303715884105727, k: 0) == 1; }");
        assert_eq!(ends(&[("m", &big)]), Some("E-RUNTIME"), "{body}");
        assert!(!is_proven(&claims(&of(body, "")), "m.f#sum"), "{body}");
    }
    assert!(is_proven(&claims(&of("[k, 1, -k].sum()", "")), "m.f#sum"));
}
