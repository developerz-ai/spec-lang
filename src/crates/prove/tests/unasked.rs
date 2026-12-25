//! What nobody ruled on is named: a promise that somebody owes who has no report, and a body that nothing here follows. Else
//! a run is stopped where the report says that nothing was left out.
#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_lir::facts::Facts;
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::{Info, Lir, Param, walk};
use spec_lang_prove::draw::Decl;
use spec_lang_prove::law::{self, LawReport, Standing};
use spec_lang_prove::run::{Level, Options, Report, arms, declarations, prove};
use spec_lang_types::Checked;
use spec_lang_world::stack::with_stack;
use std::path::{Path, PathBuf};

fn lowered(text: &str) -> (Checked, Lir) {
    let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), text.into())]);
    let checked = Checked::typed(loaded.unwrap_or_else(|f| panic!("{text}\n{}", f.render()))).unwrap();
    let lir = spec_lang_lir::lower(&checked).unwrap();
    (checked, lir)
}

fn ruled(text: &str) -> (Vec<Report>, Vec<LawReport>) {
    let (checked, lir) = lowered(text);
    let prog = &checked.prog;
    with_stack(|| {
        let reports = prove(prog, &lir, &declarations(prog, &lir), Options::default()).unwrap();
        let laws = law::prove(prog, &lir, &law::laws(prog, &lir), &reports, Options::default());
        for r in &reports {
            assert_eq!((&r.audit.wrong, &r.unsound, &r.refused), (&vec![], &vec![], &vec![]), "{text}");
        }
        (reports, laws)
    })
}

/// What was not looked into, by declaration.
fn left(reports: &[Report]) -> Vec<(&str, &str)> {
    reports.iter().flat_map(|r| r.open().map(|n| (r.name.as_str(), n.what.as_str()))).collect()
}

const NOTES: &str = "type Note(owner: Int, text: Int);\n";

/// A call that nobody rules on, and what it owes.
#[test]
fn a_promise_that_is_owed_where_nobody_rules_is_named() {
    let handler = "@uses(scale.read)\nhandler scale {\n@uses(scale.read)\nfn by(k: Int) -> Int;\n}\n";
    let event = "event rung(k: Int);\nstate n: Int = 0;\n@uses(rung.emit)\npub rule go(k: Int) = { rung.emit(k); }\n";
    let all = [
        (
            format!("{event}@pre(k > 0)\n@on(rung)\n@uses(n.write)\nrule hear(k: Int) = {{ n = k; }}"),
            ("m.hear", "its `@pre`, where the event `m.rung` calls it"),
        ),
        // A parameter that the event does not have takes its default.
        (
            format!("{event}@on(rung)\n@uses(n.write)\nrule hear(k: Int, m: 0..=9 = k) = {{ n = m; }}"),
            ("m.hear", "the type of its `m`, where the event `m.rung` calls it"),
        ),
        (
            format!(
                "{event}fn low(k: 0..=9) -> Int = k;\n@on(rung)\n@uses(n.write)\nrule hear(k: Int, m: Int = low(k)) = {{ n = m; }}"
            ),
            ("m.low", "the type of its `k`, where the event `m.rung` calls it"),
        ),
        (
            "state n: Int = 0;\n@pre(n < 2)\n@on(every(1s))\n@uses(n.write)\nrule beat() = { n = 1; }".into(),
            ("m.beat", "its `@pre`, where a timer calls it"),
        ),
        (
            format!(
                "{NOTES}@pre(by > 0)\nfn is_admin(by: Int) -> Bool = by == 9;\n@access(owner -> all, is_admin -> all)\n\
                 state notes: Map[1..=4, Note];\n@access(true)\n@uses(notes.write)\n\
                 pub rule put(by: Int, id: 1..=4) = {{ notes[id] = Note(by, text: 1); }}"
            ),
            ("m.is_admin", "its `@pre`, where what runs for `m.notes` calls it"),
        ),
        (
            format!("fn low(k: 0..=9) -> Int = k;\n{handler}handler Real(z: Int) = {{\nscale.by(k) -> low(k + z);\n}}"),
            ("m.low", "the type of its `k`, where the arm of `Real` for `scale.by` calls it"),
        ),
    ];
    for (text, piece) in all {
        let (reports, _) = ruled(&text);
        assert_eq!(left(&reports), [piece], "{text}");
        // The same without what is owed.
        let kept = text.replace("@pre(k > 0)\n", "").replace("@pre(n < 2)\n", "").replace("@pre(by > 0)\n", "");
        let kept = kept.replace("m: 0..=9 = k", "m: Int = k").replace("low(k: 0..=9)", "low(k: Int)");
        assert_ne!(kept, text);
        assert_eq!(left(&ruled(&kept).0), [], "{kept}");
    }
}

/// A body that nothing follows has a report that says so, and a proof that takes something from it as given says it too.
#[test]
fn a_body_that_nobody_follows_is_named_where_a_proof_leans_on_it() {
    let machine = "state n: 0..=9 = 0;\n@uses(n.write)\nrule put(k: Int) = machine { n = k; }\n\
                   @post(n >= 0)\n@uses(n.write)\npub rule r(k: Int) = { put(k); }";
    let (reports, _) = ruled(machine);
    assert_eq!(left(&reports), [("m.put", "a `machine` body")]);
    let post = reports.iter().flat_map(|r| &r.claims).find(|c| c.key == "m.r#post").unwrap();
    assert!(matches!(post.level, Level::Proven { .. }), "{post:?}");
    let rests: Vec<_> = post.rests.iter().map(|r| (r.claim.as_str(), r.level, r.why.as_str())).collect();
    assert_eq!(rests, [("m.put", "stated", "a `machine` body")]);
    // One that is followed, and that a call breaks.
    let (reports, _) = ruled(&machine.replace("machine {", "{"));
    let post = reports.iter().flat_map(|r| &r.claims).find(|c| c.key == "m.r#post").unwrap();
    assert!(!matches!(post.level, Level::Proven { .. }), "{post:?}");
    let generic = ruled("fn same[T](x: T) -> T = x;").0;
    assert_eq!(left(&generic), [("m.same", "a generic declaration that nothing calls, so nobody says of which types")]);
    assert_eq!(left(&ruled("fn same[T](x: T) -> T = x;\npub fn one() -> Int = same(1);").0), []);
}

/// A proof within a declaration takes its `@pre` and the types of its parameters as given: whoever calls it answers for
/// them. Where one of these has no ruling, the proof says so.
#[test]
fn a_proof_says_who_owes_it_what_it_takes_as_given() {
    let of = |pre: &str| {
        format!(
            "event rung(k: Int);\nstate n: Int = 0;\n{pre}@post(n > 0)\n@on(rung)\n@uses(n.write)\n\
             rule hear(k: Int) = {{ n = k; }}\n@uses(rung.emit)\npub rule go(k: Int) = {{ rung.emit(k); }}"
        )
    };
    let (reports, _) = ruled(&of("@pre(k > 0)\n"));
    let post = reports.iter().flat_map(|r| &r.claims).find(|c| c.key == "m.hear#post").unwrap();
    assert!(matches!(post.level, Level::Proven { .. }), "{post:?}");
    let rests: Vec<_> = post.rests.iter().map(|r| (r.claim.as_str(), r.why.as_str())).collect();
    assert_eq!(rests, [("m.hear#pre", "nobody looks into the event `m.rung`, which calls it")]);
}

/// So does one that is called in a piece that nobody looked into: a `machine` body, a task, or a form without terms. The
/// report of the caller names the piece, and it is not listed twice.
#[test]
fn a_proof_says_that_a_piece_nobody_looked_into_owes_it_something() {
    let of = |r: &str| {
        format!(
            "state n: Int = 0;\n@pre(k > 0)\n@post(n > 0)\n@uses(n.write)\nrule put(k: Int) = {{ n = k; }}\n@uses(n.write)\n{r}"
        )
    };
    for (r, hidden) in [
        ("pub rule r(k: Int) = machine { put(k); }", true),
        ("pub task r(k: Int) = { put(k); }", true),
        ("pub rule r(k: 1..=9) = { put(k); }", false),
    ] {
        let (reports, _) = ruled(&of(r));
        let post = reports.iter().flat_map(|r| &r.claims).find(|c| c.key == "m.put#post").unwrap();
        assert!(matches!(post.level, Level::Proven { .. }), "{r}: {post:?}");
        let rests: Vec<_> = post.rests.iter().map(|r| (r.claim.as_str(), r.why.as_str())).collect();
        let says = ("m.put#pre", "nobody looks into all of `m.r`, which calls it");
        assert_eq!(rests, if hidden { vec![says] } else { vec![] }, "{r}");
        assert!(left(&reports).iter().all(|(name, _)| *name == "m.r"), "{r}: {:?}", left(&reports));
    }
}

/// A rule that writes rows with an `@access` and does not say who asks is called for whoever did: what it is given is
/// ruled on where the text calls it.
#[test]
fn a_call_that_is_made_for_somebody_is_ruled_on_in_the_text() {
    let of = |k: &str| {
        format!(
            "{NOTES}@access(owner -> all)\nstate notes: Map[1..=4, Note];\n@pre(id != 2)\n@uses(notes.write)\n\
             rule blank(id: 1..=4) = {{ notes.remove(id); }}\n@access(true)\n@uses(notes.write)\n\
             pub rule clean(by: Int, k: {k}) = {{ if k != 2 {{ blank(k); }} }}"
        )
    };
    for (k, is_kept) in [("Int", false), ("1..=4", true)] {
        let (reports, _) = ruled(&of(k));
        let clean = reports.iter().find(|r| r.name == "m.clean").unwrap();
        let level = |key: &str| &clean.claims.iter().find(|c| c.key == format!("m.clean#{key}")).unwrap().level;
        assert!(matches!(level("pre:blank"), Level::Proven { .. }), "{k}: {clean:?}");
        if is_kept {
            // A type that is the same has no claim.
            assert!(clean.claims.iter().all(|c| matches!(c.level, Level::Proven { .. })), "{clean:?}");
        } else {
            assert!(matches!(level("arg:blank.id"), Level::Refuted(_)), "{clean:?}");
        }
        assert_eq!(left(&reports), [], "{k}");
    }
}

/// That a row is there says nothing of who may write it. A refusal is no fault of the program, and the report says that
/// there may be one, but not where the text has asked before.
#[test]
fn a_write_that_an_access_may_refuse_says_so() {
    let of = |asks: &str| {
        format!(
            "{NOTES}@access(owner -> all)\nstate notes: Map[1..=4, Note] = Map(1 -> Note(1, text: 4), 2 -> Note(2, text: 5));\n\
             @access(true)\n@uses(notes.write)\n\
             pub rule set(by: Int, id: 1..=4) = {{ if id in notes {{ if {asks} {{ notes[id].text = 3; }} }} }}\n\
             law ends(t: Trace[set]) = t.steps.all(it.reply.is(Ok(_)));"
        )
    };
    for (asks, may) in [("true", true), ("notes[id].owner == by", false), ("notes[id].owner >= by", true)] {
        let (reports, laws) = ruled(&of(asks));
        let keys = reports.iter().flat_map(|r| &r.claims).filter(|c| c.key.starts_with("m.set#notes[]"));
        let keys: Vec<_> = keys.filter(|c| c.kind.as_str() == "key").collect();
        assert!(!keys.is_empty() && keys.iter().all(|c| matches!(c.level, Level::Proven { .. })), "{asks}: {keys:?}");
        assert!(keys.iter().all(|c| c.denied == may), "{asks}: {keys:?}");
        // A law that takes the call as done counts it.
        assert_eq!(matches!(laws[0].standing, Standing::Proven { .. }), !may, "{asks}: {laws:?}");
    }
}

fn programs() -> Vec<PathBuf> {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let mut all: Vec<_> = std::fs::read_dir(corpus).unwrap().map(|e| e.unwrap().path()).collect();
    all.retain(|path| path.is_dir());
    all.sort();
    all
}

/// Every body of the LIR has a report, belongs to a declaration that has one, or is asked for what it owes; so one of a new
/// kind, which the lowering learns to make, is red here when nobody asks it.
#[test]
fn every_call_that_owes_a_promise_is_ruled_on_or_named() {
    let (mut asked, mut named) = (0, 0);
    for dir in programs() {
        let Some(checked) = spec_lang_ir::load_project(&dir).ok().and_then(|p| spec_lang_check::check(p).ok()) else {
            continue;
        };
        let Ok(lir) = spec_lang_lir::lower(&checked) else { continue };
        let prog = &checked.prog;
        let own = declarations(prog, &lir);
        let options = Options { steps: 0, runs: 0, ..Options::default() };
        let Ok(reports) = with_stack(|| prove(prog, &lir, &own, options)) else { continue };
        let facts = Facts::of(&lir);
        // Ruled on, by the declaration it belongs to; and what is worked out by who builds a value, before any call, or in
        // a check, which is false when it is stopped.
        let mut known: Vec<*const Expr> = Vec::new();
        let mut knows = |e: &Expr| known.push(e);
        for f in &lir.fns {
            let origin = f.copy_of.as_ref().map(|c| &lir.func(c.func).info).unwrap_or(&f.info);
            if own.iter().any(|d| matches!(d, Decl::Fn(_)) && same(d.info(&lir), origin)) {
                walk::fn_exprs(f, &mut knows);
            }
        }
        for r in &lir.rules {
            let is_a_part = r.first_of.is_some() || r.on_behalf.is_some();
            if is_a_part || own.iter().any(|d| matches!(d, Decl::Rule(_)) && same(d.info(&lir), &r.info)) {
                walk::rule_exprs(r, &mut knows);
            }
        }
        lir.types.iter().for_each(|t| walk::type_exprs(t, &mut knows));
        lir.claims.iter().for_each(|c| walk::exprs(&c.body, &mut knows));
        lir.consts.iter().for_each(|c| walk::exprs(&c.value, &mut knows));
        lir.states.iter().filter_map(|s| s.init.as_ref()).for_each(|e| walk::exprs(e, &mut knows));
        walk::check_exprs(&lir, &mut knows);
        known.sort_unstable();
        walk::program_exprs(&lir, &mut |e| {
            if known.binary_search(&(e as *const Expr)).is_ok() {
                return;
            }
            let (of, args) = match &e.kind {
                ExprKind::CallFn { func, args } => (Decl::Fn(*func).origin(&lir), args),
                ExprKind::CallRule { rule, args, .. } => (Decl::Rule(*rule), args),
                _ => return,
            };
            let Some(report) = reports.iter().find(|r| r.decl == of) else { return };
            asked += 1;
            let open = |p: &&Param| !p.trusted && !facts.check_is_trivial(&p.check);
            let is_a_name = args.iter().flatten().all(|a| matches!(a.kind, ExprKind::Local(_)));
            let owes = !of.pre(&lir).is_empty() || !is_a_name && of.params(&lir).iter().any(|p| open(&p));
            if owes {
                named += 1;
                assert!(report.open().next().is_some(), "{}: nobody says who calls {}", dir.display(), report.name);
            }
        });
    }
    assert!(asked > 0, "{asked} calls, {named} of them owe something");
}

fn same(a: &Info, b: &Info) -> bool {
    a.span == b.span
}

/// The arms that tests run for a handler of the program are no declaration's: they are named as a whole.
#[test]
fn the_arms_of_a_handler_are_named() {
    let (checked, lir) = lowered(
        "@uses(scale.read)\nhandler scale {\n@uses(scale.read)\nfn by(k: Int) -> Int;\n}\n\
         handler Real(z: Int) = {\nscale.by(k) -> k + z;\n}",
    );
    let all: Vec<String> = arms(&checked.prog, &lir).into_iter().map(|(_, n)| n.what).collect();
    assert_eq!(all, ["the arms of `Real`, which tests run for `scale`"]);
}
