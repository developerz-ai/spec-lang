//! What stops a run is known by its place in the text, and one place may stand for several claims. In each program here
//! one of them is proven and true, and another call fails or is stopped at the same place: nobody who asks for proofs hears
//! of a defect, and no claim loses its proof. The alarm of `src/stops.rs` may ring for some of them, and only the tests of
//! the toolchain ask for it.
#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_lir::Lir;
use spec_lang_prove::law::{self, LawReport};
use spec_lang_prove::run::{Level, Options, Report, Ruling, declarations, prove};
use spec_lang_syntax::Span;
use spec_lang_types::Checked;
use spec_lang_world::stack::with_stack;
use std::collections::BTreeSet;

const ROWS: &str = "type Note(owner: Int, w: 0..=9 = 1);\n@access(owner -> all)\n\
                    state notes: Map[1..=4, Note] = Map(1 -> Note(1, w: 4), 2 -> Note(2));\n";

const LOOP: &str = "var w = 0;\nwhile w < 3 { w = w + 1; if is and id in notes { notes[id].w = 9; } }";

/// A list in a row that only its owner may change. The rule that changes it is called for a law, and by one who handles
/// that it fails.
fn guarded(change: &str) -> String {
    format!(
        "type Who = Ana | Bob;\ntype Row(owner: Who, xs: List[Int] = []);\n@access(owner -> all)\n\
         state rows: Map[1..=2, Row] = Map(1 -> Row(Ana, xs: [1, 2]), 2 -> Row(Bob));\n\
         @access(true)\nrule change(by: Who, n: 1..=2) = {{ {change} }}\n\
         @access(true)\nrule outer(by: Who, n: 1..=2) -> Text = {{ let got = try_call(change(by, n: n)); return \"{{got}}\"; }}\n\
         law few(t: Trace[outer]) = t.steps.all(s => s.after.rows.size <= 2);"
    )
}

fn on<A: Send>(text: &str, asks: impl Fn(&Checked, &Lir) -> A + Sync) -> A {
    let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), text.into())]);
    let checked = Checked::typed(loaded.unwrap_or_else(|f| panic!("{text}\n{}", f.render()))).unwrap();
    let lir = spec_lang_lir::lower(&checked).unwrap();
    with_stack(|| asks(&checked, &lir))
}

fn of(text: &str) -> (Vec<Report>, Vec<LawReport>) {
    of_with(text, Options::default())
}

fn of_with(text: &str, options: Options) -> (Vec<Report>, Vec<LawReport>) {
    on(text, |checked, lir| {
        let reports = prove(&checked.prog, lir, &declarations(&checked.prog, lir), options).unwrap();
        let laws = law::prove(&checked.prog, lir, &law::laws(&checked.prog, lir), &reports, options);
        (reports, laws)
    })
}

/// The claims that a run of `law few` breaks and that are called proven, when that is said of all in `lies` too.
fn rung(text: &str, lies: &[&str]) -> Vec<String> {
    let options = Options { stops: true, ..Options::default() };
    on(text, |checked, lir| {
        let mut reports = prove(&checked.prog, lir, &declarations(&checked.prog, lir), options).unwrap();
        for r in &reports {
            assert!(r.unsound.is_empty() && r.audit.wrong.is_empty(), "{:?}: {text}", r.unsound);
        }
        for key in lies {
            let c = reports.iter_mut().flat_map(|r| &mut r.claims).find(|c| c.key == *key);
            let c = c.unwrap_or_else(|| panic!("no claim {key}: {text}"));
            assert!(!matches!(c.level, Level::Proven { .. }), "{key} is proven: {text}");
            c.level = Level::Proven { steps: 1, never: false };
        }
        let laws = law::prove(&checked.prog, lir, &law::laws(&checked.prog, lir), &reports, options);
        let broke: BTreeSet<String> = laws.iter().flat_map(|l| &l.broke).map(|(claim, _)| claim.clone()).collect();
        broke.into_iter().collect()
    })
}

#[test]
fn a_place_that_stands_for_two_claims_is_no_defect() {
    let rows = |rest: &str| format!("{ROWS}{rest}");
    let all = [
        // The default of a parameter is worked out for each caller; one of them handles that it fails.
        (
            "fn d(k: Int, m: Int = 10 mod k) -> Int = m;\nfn one() -> Int = d(3);\nfn two(k: Int) -> Int = d(k) else 5;".into(),
            "m.one#mod",
        ),
        (
            "fn e(k: Int, m: Int = 10 mod k) -> Int = m;\nfn d(k: Int, m: Int = e(k)) -> Int = m;\n\
             fn one() -> Int = d(3);\nfn two(k: Int) -> Int = d(k) else 5;"
                .into(),
            "m.one#mod",
        ),
        // Or hands it on to a piece that nobody follows.
        (
            "fn low(k: 0..=9) -> Int = k;\nfn d(k: Int, m: Int = low(k)) -> Int = m;\n\
             fn up(f: Int -> Int, k: Int, n: 0..=1) -> Int = if n == 0 then f(k) else up(f, k, n - 1);\n\
             fn one() -> Int = d(5);\nfn two(k: Int) -> Int = up(x => d(x), k, 1);"
                .into(),
            "m.one#arg:low.k",
        ),
        // A lambda is called twice, once where it may fail.
        (
            "fn ten(k: Int) -> Int = {\nlet g = d => 10 mod d;\nif k > 0 { return g(k) + (g(k - k) else 3); }\nreturn 0;\n}\n\
             fn outer(k: 1..=9) -> Int = ten(k);"
                .into(),
            "m.ten#mod",
        ),
        (
            "fn ten(k: Int) -> Int = {\nlet g = d => { let h = e => 10 mod e; return h(d); };\n\
             if k > 0 { return g(k) + (g(k - k) else 3); }\nreturn 0;\n}\nfn outer(k: 1..=9) -> Int = ten(k);"
                .into(),
            "m.ten#mod",
        ),
        (
            rows(
                "fn look(k: 1..=4) -> Int = {\nlet f = i => notes[i].w;\nif k in notes { return f(k) + (f(3) else 0); }\n\
                 return 0;\n}\n@access(true)\nfn mine(by: Int, k: 1..=4) -> Int = look(k);",
            ),
            "m.look#[]",
        ),
        // Of a generic one that is made twice, each has a claim of its own.
        (
            "fn at[T](xs: List[T], k: 0..=9) -> T = xs[k];\nfn one() -> Int = at([1, 2], 1);\n\
             fn two(k: 0..=9) -> Text = at([\"a\"], k) else \"b\";\n@post(result == 1)\nfn yes() -> Int = 1;"
                .into(),
            "m.yes#post",
        ),
        // A write that an `@access` refuses fails as one of a key that is not there.
        (
            rows(
                "@access(true)\nrule set(by: Int, id: 1..=4) = { if id in notes { notes[id].w = 3; } }\n\
                 law small(t: Trace[set]) = t.steps.all(s => s.after.notes.size <= 4);",
            ),
            "m.set#notes[].w~2",
        ),
        (
            rows(
                "@access(true)\nrule set(by: Int, id: 1..=4) = { if id in notes { notes[id].w = 3; } }\n\
                 @access(true)\nrule calls(by: Int, id: 1..=4) = { set(by, id: id); }",
            ),
            "m.set#notes[].w~2",
        ),
        // After a loop the terms do not say which claim a run came to, and none of them ended the one that is refused.
        (
            rows(&format!(
                "@access(true)\nrule set(by: Int, id: 1..=4, is: Bool) = {{\n{LOOP}\nif id in notes {{ notes[id].w = 4; }}\n}}"
            )),
            "m.set#notes[].w~2",
        ),
        (
            format!(
                "state notes: Map[1..=4, Int] = Map(1 -> 1);\nrule set(id: 1..=4, is: Bool) = {{\n{}\n\
                 if id in notes and notes[id] > 4 {{ fail Missing; }}\nif id in notes {{ notes[id] = notes[id] + 1; }}\n}}",
                LOOP.replace(".w", "")
            ),
            "m.set#[]~2",
        ),
        // Nor the one that an operation of what is called ended, with the same error.
        (
            rows(&format!(
                "fn first(xs: List[Int]) -> Int = xs[0];\n\
                 @access(true)\nrule set(by: Int, id: 1..=4, is: Bool, xs: List[Int]) = {{\n{LOOP}\n\
                 if id in notes {{ notes[id].w = 4; }}\nlet x = first(xs);\n}}"
            )),
            "m.set#notes[].w~2",
        ),
        (
            "state sum: Int = 1;\nfn d(k: Int, z: Int = 10 mod k) -> Int = z;\nfn other(k: Int) -> Int = d(k);\n\
             rule set(k: Int) = {\nvar w = 1;\nwhile w < 3 { w = w + 1; sum = w; }\nif sum > 0 { sum = d(sum); }\n\
             sum = other(k);\n}"
                .into(),
            "m.set#mod",
        ),
        (
            "state sum: Int = 0;\nfn half(x: Int, y: Int) -> Int = x mod y;\nrule set(k: Int) = {\nvar w = 0;\n\
             while w < 3 { w = w + 1; sum = w; }\nif sum > 0 { sum = 10 mod sum; }\nsum = half(w, y: k);\n}"
                .into(),
            "m.set#mod",
        ),
    ];
    for (text, key) in all {
        let (reports, laws) = of(&text);
        for r in &reports {
            assert_eq!((&r.audit.wrong, &r.unsound, &r.refused), (&vec![], &vec![], &vec![]), "{text}");
        }
        for l in &laws {
            assert!(l.wrong.is_empty() && !l.unsound && l.broke.is_empty(), "{l:?}: {text}");
        }
        let mut claims = reports.iter().flat_map(|r| &r.claims);
        let known: Vec<_> = reports.iter().flat_map(|r| &r.claims).map(|c| (&c.key, c.level.as_str())).collect();
        let c = claims.find(|c| c.key == key).unwrap_or_else(|| panic!("no claim {key} in {known:?}: {text}"));
        assert!(matches!(c.level, Level::Proven { .. }), "{key}: {:?}: {text}", c.level);
    }
}

/// An `@access` that refuses a write is no answer of what the write is made of, wherever the refusal is handled.
#[test]
fn a_write_that_is_refused_breaks_no_claim_of_it() {
    let [remove, insert] =
        ["if n in rows and rows[n].xs.size > 1 { rows[n].xs.remove(0); }", "if n in rows { rows[n].xs.insert(0, 1); }"]
            .map(|change| rung(&guarded(change), &[]));
    assert_eq!((remove, insert), (vec![], vec![]));
}

/// And one that is not refused and fails is held against the claim that it does not, at the same place. The row and the
/// list fail with the same error there: the place does not say which of the two it was.
#[test]
fn a_list_operation_that_fails_is_told_where_it_is_handled() {
    let remove = rung(&guarded("if n in rows { rows[n].xs.remove(0); }"), &["m.change#remove"]);
    assert_eq!(remove, ["m.change#remove", "m.change#rows[].xs"]);
    let insert = rung(&guarded("if n in rows { rows[n].xs.insert(1, 1); }"), &["m.change#insert"]);
    assert_eq!(insert, ["m.change#insert", "m.change#rows[].xs"]);
}

/// Behind a loop the terms do not say which claim a run ended at. One that a `fail` ended, of the text, of a `@guard` or of
/// an `@access`, ended at none; one that an operation ended is held against all that it may have been.
#[test]
fn a_run_that_an_operation_ends_is_held_against_the_claims_behind_a_loop() {
    let behind = |then: &str| {
        format!(
            "fn is_ok(k: Int) -> Bool = {{ if k > 3 {{ fail Missing; }} return true; }}\ntype Small = Int where is_ok(self);\n\
                 @pre(is_ok(k))\nfn low(k: Int) -> Int = k;\nfn small(k: Small) -> Int = k;\n\
                 fn d(k: Int, z: Int = 10 mod k) -> Int = z;\n\
                 state xs: List[Int] = [1];\nstate m: Map[Int, Int] = Map(1 -> 1);\n\
                 @guard(k > 0 else Missing)\nrule positive(k: Int) = {{ xs.push(k); }}\n\
                 rule set(k: Int) = {{\nvar w = 0;\nwhile w < 3 {{ w = w + 1; xs.push(w); m[w] = w; }}\n{then}\n}}"
        )
    };
    let is_held = |text: &str| {
        let (reports, _) = of(text);
        let set = reports.iter().find(|r| r.name == "m.set").unwrap();
        let is_broken = |l: &Level| matches!(l, Level::Refuted(_) | Level::Unknown { counter: Some(_), .. });
        let broken = set.claims.iter().any(|c| is_broken(&c.level));
        assert!(set.audit.wrong.is_empty() && set.unsound.is_empty(), "{:?}: {text}", set.unsound);
        broken || !set.audit.one_of.is_empty()
    };
    for operation in [
        "let x = xs[k];",
        "let x = m[k];",
        "xs[k] = 1;",
        "m[k] = m[k] + 1;",
        "xs.remove(k);",
        "xs.insert(k, 1);",
        "let x = 10 mod (xs.size - 4);",
        "xs.push(170141183460469231731687303715884105727 + xs.size);",
        "let x: 0..=3 = xs.size;",
        // What was refused before it, and handled, is not what ended the run.
        "let x = (if k > 0 then k else fail Missing) else xs[9];",
        "let y = try_call(positive(k)); let x = xs[k];",
        // The default of a parameter is worked out for who leaves it out, and that is `set`.
        "let x = d(xs.size - 4);",
        // A promise of somebody else that is not kept, for what it asks says `fail`.
        "let x = low(w + k);",
        "let x = small(w + k);",
    ] {
        let text = behind(operation);
        assert!(is_held(&text), "{text}");
    }
    // What an `@idempotent` rule does for the first of its calls is its own, one body further in.
    let once = behind("let x = d(xs.size - 4);").replace("rule set(k", "@idempotent(k)\nrule set(k");
    assert!(is_held(&once), "{once}");
    for said in ["if xs.size > 3 { fail Missing; }\nlet x = xs[0];", "positive(k);\nif xs.size > 0 { let x = xs[0]; }"]
    {
        let text = behind(said);
        assert!(!is_held(&text), "{text}");
    }
}

/// The last `if` reads a row that is not there. The search has no looks left for that claim, and the two beside it are true
/// and proven: the run ended at the first, and nobody else is to blame.
#[test]
fn a_claim_that_the_search_did_not_end_on_may_have_ended_a_run() {
    let text = "type Who = Ana | Bob | Cleo;
        type Row(owner: Who, n: Int = 0, readers: Set[Who] = Set(), xs: List[Int] = [1], ys: List[Bool] = [false]);
        type Rows = Map[1..=4, Row] where self.values.any(it.n >= 0);
        @access(owner -> all, may_read -> read)
        state rows: Rows = Map(1 -> Row(Ana));
        fn may_read(by: Who, row: Row) -> Bool = by in row.readers;
        @access(true)
        rule change(by: Who, at: 1..=4, is: Bool, word: Text) -> List[Bool] = {
        var w = 0;
        while w < 3 {
        w = w + 1;
        if is {
        if rows[at].ys.size > 0 { rows[at].ys[0] = true; }
        }
        }
        if is {
        if rows[at].xs.size > 1 { rows[at].xs.remove(0); }
        if rows[at].ys.size > 1 { rows[at].ys.remove(0); }
        if rows[at].xs.size > 1 { rows[at].xs.remove(0); }
        } else {
        if rows[at].ys.size > 1 { rows[at].ys.remove(1); }
        }
        return [];
        }";
    let (reports, _) = of_with(text, Options { steps: 500, runs: 10, ..Options::default() });
    let change = reports.iter().find(|r| r.name == "m.change").unwrap();
    let is_proven = |key: &str| change.claims.iter().any(|c| c.key == key && matches!(c.level, Level::Proven { .. }));
    assert!(!is_proven("m.change#[]~5") && is_proven("m.change#remove~4"), "{:?}", change.claims);
    assert_eq!(change.unsound, vec![]);
}

/// The write behind the two loops looks its row up twice, at one place. The search has no looks left for the first, and
/// the second, behind it, is proven: the call for a row that is not there broke the first.
#[test]
fn a_claim_without_a_ruling_takes_the_stop_at_its_place() {
    let text = "type Who = Ana | Bob;
        type Row(owner: Who, n: Int = 0, readers: Set[Who] = Set(), xs: List[Text] = [\"a\"], ys: List[Text] = []);
        state known: Set[Who] = Set();
        @access(owner -> all, reads -> read, knows -> read)
        state rows: Map[1..=4, Row];
        fn knows(by: Who) -> Bool = by in known;
        fn reads(by: Who, row: Row) -> Bool = by in row.readers;
        @access(true)
        rule change(by: Who, at: 1..=4, is: Bool) = {
        for m in [[\"a\"], []].take(3) {
        var w = 0;
        while w < 2 {
        w = w + 1;
        if is {
        if rows[at].xs.size > 0 { rows[at].xs[0] = (rows[at].ys[w] else \"b\"); }
        if rows[at].xs.size > 0 { rows[at].xs[0] = ([\"c\"].find(x => is) else \"d\"); }
        }
        }
        for d in [1, 2].take(3) { rows[at].ys.push(\"e\"); }
        }
        }
        rule outer(by: Who, at: 1..=4, is: Bool) = { let got = try_call(change(by, at: at, is: is)); }";
    let (reports, _) = of_with(text, Options { steps: 60, runs: 10, stops: true, ..Options::default() });
    let change = reports.iter().find(|r| r.name == "m.change").unwrap();
    let outer = reports.iter().find(|r| r.name == "m.outer").unwrap();
    let is_left = |at: Span| change.not_seen.iter().any(|n| n.span == Some(at));
    let is_beside = |c: &Ruling| is_left(c.span) && outer.audit.stopped.iter().any(|s| s.at == c.span);
    let mut proven = change.claims.iter().filter(|c| matches!(c.level, Level::Proven { .. }));
    assert!(proven.any(is_beside), "{:?}", change.not_seen);
    assert_eq!(change.unsound, vec![]);
}
