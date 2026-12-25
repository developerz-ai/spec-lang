//! A `fn` that reads a state with an `@access` promises over the rows that whoever asks may read. A `where` about the whole
//! map says nothing of these, and a claim that leans on it is not proven. Nor is it silent when the prover does not know
//! of such calls: a run of who asks is stopped by a promise that is called proven.
#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_prove::law::{self, LawReport, Standing};
use spec_lang_prove::run::{Level, Options, Report, declarations, prove};
use spec_lang_types::Checked;
use spec_lang_world::stack::with_stack;

/// Rows of which each caller sees their own, and what the state asks of all of them.
fn rows(whole: &str, rest: &str) -> String {
    format!(
        "type Note(owner: Int, w: 0..=9 = 1);\ntype Notes = Map[1..=4, Note] where {whole};\n@access(owner -> all)\n\
         state notes: Notes = Map(1 -> Note(1, w: 4), 2 -> Note(2, w: 6));\n{rest}"
    )
}

/// Everything of the program; `knows`: that some of its functions run over some of the rows.
fn ruled(text: &str, knows: bool) -> (Vec<Report>, Vec<LawReport>) {
    let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), text.into())]);
    let checked = Checked::typed(loaded.unwrap_or_else(|f| panic!("{text}\n{}", f.render()))).unwrap();
    let mut lir = spec_lang_lir::lower(&checked).unwrap();
    let copies = lir.fns.iter().filter(|f| f.copy_of.is_some()).count();
    assert!(copies > 0, "{text}");
    if !knows {
        lir.fns.iter_mut().for_each(|f| f.copy_of = None);
    }
    let prog = &checked.prog;
    with_stack(|| {
        let reports = prove(prog, &lir, &declarations(prog, &lir), alarmed()).unwrap();
        let laws = law::prove(prog, &lir, &law::laws(prog, &lir), &reports, alarmed());
        (reports, laws)
    })
}

fn level<'a>(of: &'a [Report], key: &str) -> &'a Level {
    let mut all = of.iter().flat_map(|r| &r.claims).filter(|c| c.key == key);
    &all.next().unwrap_or_else(|| panic!("no claim {key}")).level
}

/// With the alarm that only the toolchain's own tests ask for.
fn alarmed() -> Options {
    Options { stops: true, ..Options::default() }
}

const COUNT: &str = "@post(result >= 1)\nfn count() -> Int = notes.size;\n";

/// What the state asks of all rows, functions, and the claim that some of the rows break.
fn broken() -> Vec<(&'static str, String, &'static str)> {
    let mine = |body: &str| format!("@access(true)\nfn mine(by: Int) -> Int = {body};");
    let low = "fn asks() -> Int = low(notes.size);\n";
    vec![
        ("self.size >= 1", format!("{COUNT}@post(result >= 1)\n{}", mine("count()")), "m.count#post"),
        (
            "1 in self",
            "@post(result)\nfn is_there() -> Bool = 1 in notes;\n@access(true)\nfn mine(by: Int) -> Bool = is_there();"
                .into(),
            "m.is_there#post",
        ),
        (
            "self.size >= 1",
            format!(
                "state n: Int = 0;\n{COUNT}@post(result >= 1)\n{}\n@access(true)\n@uses(n.write, notes.read)\n\
                 pub rule r(by: Int) = {{ n = mine(by); }}\nlaw ends(t: Trace[r]) = t.steps.all(it.reply.is(Ok(_)));\n\
                 law positive(t: Trace[r]) = t.steps.all(it.after.n >= 1);",
                mine("count()")
            ),
            "m.count#post",
        ),
        (
            "self.size >= 1 and self.size <= 4",
            format!("fn count() -> 1..=4 = notes.size;\n{}", mine("count()")),
            "m.count#result",
        ),
        (
            "self.size >= 1",
            format!("fn low(k: Int where self >= 1) -> Int = k;\n{low}{}", mine("asks()")),
            "m.asks#arg:low.k",
        ),
        (
            "self.size >= 1",
            format!("@pre(k >= 1)\nfn low(k: Int) -> Int = k;\n{low}{}", mine("asks()")),
            "m.asks#pre:low",
        ),
        (
            "self.size >= 1",
            format!("fn some() -> Int where self >= 1 = notes.size;\n{}", mine("some()")),
            "m.some#result",
        ),
        ("1 in self", format!("fn first() -> Int = notes[1].owner;\n{}", mine("first()")), "m.first#[]"),
        // Through another function.
        (
            "self.size >= 1",
            format!("{COUNT}@post(result >= 1)\nfn b() -> Int = count();\n{}", mine("b()")),
            "m.count#post",
        ),
        // Of two states.
        (
            "self.size >= 1",
            format!(
                "type Tags = Map[1..=4, Note] where 2 in self;\n@access(owner -> all)\nstate tags: Tags = Map(2 -> Note(2));\n\
                 @post(result >= 2)\nfn both() -> Int = notes.size + (if 2 in tags then 1 else 0);\n{}",
                mine("both()")
            ),
            "m.both#post",
        ),
        // Of a generic one.
        (
            "self.size >= 1",
            format!(
                "@post(result.size >= 1)\nfn keep[T](x: T) -> List[T] = if notes.size >= 1 then [x] else [];\n{}",
                mine("keep(\"a\").size")
            ),
            "m.keep[Text]#post",
        ),
        // Of one that calls itself.
        (
            "self.size >= 1",
            format!(
                "@post(result >= 1)\nfn down(k: 0..=5) -> Int = if k == 0 then notes.size else down(k - 1);\n{}",
                mine("down(3)")
            ),
            "m.down#post",
        ),
        // Called for each member of a list.
        (
            "self.size >= 1",
            format!(
                "{COUNT}@access(true)\nfn mine(by: Int, xs: List[Int]) -> Int = xs.map(x => count() + x mod 9).size;"
            ),
            "m.count#post",
        ),
        // In what is asked of a call, and in what one promises.
        (
            "self.size >= 1",
            format!(
                "{COUNT}@access(count() >= 1)\nfn mine(by: Int) -> Int = 5;\n@access(true)\n@post(count() >= 1)\nfn other(by: Int) -> Int = 6;"
            ),
            "m.count#post",
        ),
        // Of a sum over all rows.
        (
            "self.values.sum(it.w) == 10",
            format!("@post(result == 10)\nfn total() -> Int = notes.values.sum(it.w);\n{}", mine("total()")),
            "m.total#post",
        ),
    ]
}

#[test]
fn a_promise_that_some_of_the_rows_break_is_not_proven() {
    for (whole, rest, key) in broken() {
        let text = rows(whole, &rest);
        let (reports, laws) = ruled(&text, true);
        assert!(!matches!(level(&reports, key), Level::Proven { .. }), "{key}: {text}");
        for r in &reports {
            assert_eq!((&r.audit.wrong, &r.unsound, &r.refused), (&vec![], &vec![], &vec![]), "{text}");
            for c in r.claims.iter().filter(|c| c.key == key) {
                assert!(c.over.as_ref().is_some_and(|o| o.starts_with("over the rows that `")), "{c:?}: {text}");
            }
        }
        for l in &laws {
            assert!(!matches!(l.standing, Standing::Proven { .. }), "{l:?}: {text}");
            assert!(l.wrong.is_empty() && !l.unsound, "{l:?}: {text}");
        }
    }
}

/// With what the prover knows of such calls taken out: the claim is called proven, a run of who asks breaks it, and that is
/// red, with both their names.
#[test]
fn a_run_that_a_proven_promise_stops_is_a_defect() {
    let mut quiet = Vec::new();
    for (whole, rest, key) in broken() {
        let text = rows(whole, &rest);
        let (reports, _) = ruled(&text, false);
        let found = reports.iter().flat_map(|r| &r.unsound).find(|u| u.claim == key);
        match found {
            Some(u) => assert!(u.by.contains("`m.mine`") || u.by.contains("`m.other`"), "{u:?}: {text}"),
            None => quiet.push(format!("{key}: {rest}")),
        }
    }
    assert_eq!(quiet, Vec::<String>::new(), "nobody noticed");
}

/// A call that is made for a law shows it as well, where no run of a function did.
#[test]
fn a_call_for_a_law_that_a_proven_promise_stops_is_a_defect() {
    let (whole, rest, key) = broken().into_iter().find(|(_, rest, _)| rest.contains("law ends")).unwrap();
    let text = rows(whole, &rest);
    let checked =
        Checked::typed(spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), text)]).unwrap()).unwrap();
    let broke = |knows: bool| {
        let mut lir = spec_lang_lir::lower(&checked).unwrap();
        if !knows {
            lir.fns.iter_mut().for_each(|f| f.copy_of = None);
        }
        let prog = &checked.prog;
        let count = declarations(prog, &lir).into_iter().filter(|d| d.info(&lir).name == "count").collect::<Vec<_>>();
        with_stack(|| {
            let reports = prove(prog, &lir, &count, alarmed()).unwrap();
            assert_eq!(matches!(level(&reports, key), Level::Proven { .. }), !knows);
            law::prove(prog, &lir, &law::laws(prog, &lir), &reports, alarmed())
        })
    };
    for l in broke(false) {
        assert!(l.broke.iter().any(|(claim, call)| claim == key && call.starts_with("r(")), "{l:?}");
        assert!(l.errors().iter().any(|d| d.code == "E-PROVE-UNSOUND" && d.message.contains(key)), "{l:?}");
    }
    assert!(broke(true).iter().all(|l| l.broke.is_empty()));
}

/// What some of the rows cannot break stays proven: what holds of each row, and that there are no more than so many.
#[test]
fn a_promise_that_some_of_the_rows_keep_is_proven() {
    let few = "self.size <= 3";
    let count = "@post(result <= 3)\nfn count() -> Int = notes.size;\n";
    let mine = |body: &str| format!("@access(true)\nfn mine(by: Int) -> Int = {body};");
    let all = [
        (
            "true",
            "@post(result == notes.size)\nfn count() -> Int = notes.size;\n@access(true)\n@post(result == notes.size)\n\
             fn mine(by: Int) -> Int = count();"
                .into(),
            "m.count#post",
        ),
        (few, format!("{count}{}", mine("count()")), "m.count#post"),
        (few, format!("{count}@post(result <= 3)\nfn b() -> Int = count();\n{}", mine("b()")), "m.b#post"),
        (few, format!("fn count() -> 0..=3 = notes.size;\n{}", mine("count()")), "m.count#result"),
        (
            few,
            format!("fn low(k: Int where self <= 3) -> Int = k;\nfn asks() -> Int = low(notes.size);\n{}", mine("asks()")),
            "m.asks#arg:low.k",
        ),
        (
            few,
            format!("@pre(k <= 3)\nfn low(k: Int) -> Int = k;\nfn asks() -> Int = low(notes.size);\n{}", mine("asks()")),
            "m.asks#pre:low",
        ),
        (
            "self.values.all(it.owner > 0)",
            format!("@post(result)\nfn named() -> Bool = notes.values.all(it.owner > 0);\n{}", mine("(if named() then 1 else 0)")),
            "m.named#post",
        ),
        (
            "true",
            format!("@post(result <= 9)\nfn first() -> Int = if 1 in notes then notes[1].w else 0;\n{}", mine("first()")),
            "m.first#[]",
        ),
        (
            "true",
            format!("@post(result <= 9)\nfn first() -> Int = if 1 in notes then notes[1].w else 0;\n{}", mine("first()")),
            "m.first#post",
        ),
        (
            few,
            format!(
                "type Tags = Map[1..=4, Note] where self.size <= 2;\n@access(owner -> all)\nstate tags: Tags = Map(2 -> Note(2));\n\
                 @post(result <= 5)\nfn both() -> Int = notes.size + tags.size;\n{}",
                mine("both()")
            ),
            "m.both#post",
        ),
        (
            few,
            format!("@post(result.size <= 1)\nfn keep[T](x: T) -> List[T] = if notes.size >= 1 then [x] else [];\n{}", mine("keep(\"a\").size")),
            "m.keep[Text]#post",
        ),
        (
            few,
            format!("@post(result <= 3)\nfn down(k: 0..=5) -> Int = if k == 0 then notes.size else down(k - 1);\n{}", mine("down(3)")),
            "m.down#post",
        ),
        (
            few,
            format!("{count}@access(true)\nfn mine(by: Int, xs: List[Int]) -> Int = xs.map(x => count() + x mod 9).size;"),
            "m.count#post",
        ),
        (
            few,
            format!("{count}@access(count() <= 3)\nfn mine(by: Int) -> Int = 5;\n@access(true)\n@post(count() <= 3)\nfn other(by: Int) -> Int = 6;"),
            "m.count#post",
        ),
    ];
    for (whole, rest, key) in all {
        let text = rows(whole, &rest);
        for knows in [true, false] {
            let (reports, _) = ruled(&text, knows);
            assert!(
                matches!(level(&reports, key), Level::Proven { .. }),
                "{knows}, {key}: {:?}: {text}",
                level(&reports, key)
            );
            for r in &reports {
                assert_eq!((&r.audit.wrong, &r.unsound, &r.refused), (&vec![], &vec![], &vec![]), "{knows}: {text}");
            }
        }
    }
}

/// A claim in the text of a lambda is shown where that is called. What somebody hands on to it in a piece that nobody
/// follows may break it, and that is a mistake of the program: no proof, and no defect of the prover either.
#[test]
fn a_lambda_that_is_handed_on_is_no_defect() {
    let of = |last: &str| {
        let text = format!(
            "fn up(f: Int -> Int, k: Int, n: 0..=1) -> Int = if n == 0 then f(k) else up(f, k, n - 1);\n\
             pub fn r(k: Int) -> Int = {{\nlet f = x => {{ let y: Int where self == 1 or self * self != 6049261729 = x; return y; }};\n\
             let one = f(1);\nreturn one + up(f, k, 1);\n}}\npub fn outer(k: 0..=9) -> Int = {last};"
        );
        let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), text)]);
        let checked = Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap();
        let lir = spec_lang_lir::lower(&checked).unwrap();
        let prog = &checked.prog;
        with_stack(|| prove(prog, &lir, &declarations(prog, &lir), alarmed()).unwrap())
    };
    let reports = of("r(77777) + k");
    let y = level(&reports, "m.r#y");
    assert!(matches!(y, Level::Unknown { why, .. } if why.contains("a run of `m.outer` breaks it")), "{y:?}");
    assert!(reports.iter().all(|r| r.unsound.is_empty() && r.audit.wrong.is_empty()), "{reports:?}");
    assert!(matches!(level(&of("k"), "m.r#y"), Level::Proven { .. }));
}
