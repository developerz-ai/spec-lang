//! What stops a run is known by its place in the text, and one place may stand for several claims. In each program here
//! one of them is proven and true, and another call fails or is stopped at the same place: nobody who asks for proofs hears
//! of a defect, and no claim loses its proof. The alarm of `src/stops.rs` may ring for some of them, and only the tests of
//! the toolchain ask for it.
#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_prove::law::{self, LawReport};
use spec_lang_prove::run::{Level, Options, Report, declarations, prove};
use spec_lang_types::Checked;
use spec_lang_world::stack::with_stack;

const ROWS: &str = "type Note(owner: Int, w: 0..=9 = 1);\n@access(owner -> all)\n\
                    state notes: Map[1..=4, Note] = Map(1 -> Note(1, w: 4), 2 -> Note(2));\n";

fn of(text: &str) -> (Vec<Report>, Vec<LawReport>) {
    let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), text.into())]);
    let checked = Checked::typed(loaded.unwrap_or_else(|f| panic!("{text}\n{}", f.render()))).unwrap();
    let lir = spec_lang_lir::lower(&checked).unwrap();
    let prog = &checked.prog;
    with_stack(|| {
        let reports = prove(prog, &lir, &declarations(prog, &lir), Options::default()).unwrap();
        let laws = law::prove(prog, &lir, &law::laws(prog, &lir), &reports, Options::default());
        (reports, laws)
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
