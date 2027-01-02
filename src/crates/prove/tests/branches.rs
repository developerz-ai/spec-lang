//! A branch is every way that a run may go: into a text, out by a failure or a refusal, on behind what could have failed,
//! or past what is skipped. Which of them a run came to is said, and of which nobody can tell; nothing is said of a proof
//! that no run was held against as if one had been.
#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_lir::Lir;
use spec_lang_prove::audit::{Branches, Side};
use spec_lang_prove::law::{self, LawReport, Standing};
use spec_lang_prove::run::{Level, Options, Report, declarations, prove};
use spec_lang_syntax::Span;
use spec_lang_types::Checked;
use spec_lang_world::stack::with_stack;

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

/// The text at each branch, and its side.
fn shown(text: &str, of: impl Iterator<Item = (Span, Side)>) -> Vec<(&str, &'static str)> {
    of.map(|(at, side)| (&text[at.lo as usize..at.hi as usize], side.as_str())).collect()
}

/// Nobody draws the one number that the condition is about.
const NEVER: &str = "k * k * k == 9568634867";

#[test]
fn what_goes_on_is_a_branch_as_what_fails_is_one() {
    let low = "fn low(k: 0..=9) -> Int = k;\nstate n: Int = 0;\n";
    let missed = |text: &str, name: &str| {
        let (reports, _) = ruled(text);
        let r = reports.iter().find(|r| r.name == format!("m.{name}")).unwrap();
        let b: &Branches = &r.audit.branches;
        assert_eq!(shown(text, b.untold()), [], "{text}");
        (b.count(), shown(text, b.missed()).into_iter().map(|(at, side)| (at.to_string(), side)).collect::<Vec<_>>())
    };
    let guarded = format!("{low}@guard({NEVER} else No)\nrule r(k: Int) = {{ n = low(k.clamp(0, 9)); }}");
    assert_eq!(missed(&guarded, "r"), (2, vec![(NEVER.to_string(), "passes")]));
    let index = "state xs: List[Int] = [1];\nstate n: Int = 0;\n@fails(Missing)\n\
                 rule r(k: Int) = { let y = xs[k * k * k - 9568634867]; n = 5; }";
    assert_eq!(missed(index, "r"), (2, vec![("xs[k * k * k - 9568634867]".to_string(), "passes")]));
    let called = format!(
        "{low}@fails(No)\nrule t(k: Int) = {{ if k * k * k != 9568634867 {{ fail No; }} }}\n@fails(No)\nrule r(k: Int) = {{ t(k); n = 5; }}"
    );
    assert!(missed(&called, "r").1.iter().any(|(_, side)| *side == "skips"), "{:?}", missed(&called, "r"));
    // A run goes both ways: none is missed.
    let both = format!("{low}@guard(k > 3 else No)\nrule r(k: Int) = {{ n = low(k.clamp(0, 9)); }}");
    assert_eq!(missed(&both, "r"), (2, vec![]));
}

/// Of a side of a round, and of a member that a `filter` leaves out, the terms do not say whether a run was there, and
/// nothing stands there that has a value.
#[test]
fn what_nobody_can_tell_is_said() {
    let untold = |text: &str, name: &str| {
        let (reports, _) = ruled(text);
        let b = reports.iter().find(|r| r.name == format!("m.{name}")).unwrap().audit.branches.clone();
        assert_eq!(shown(text, b.missed()), [], "{text}");
        shown(text, b.untold()).into_iter().map(|(at, side)| (at.to_string(), side)).collect::<Vec<_>>()
    };
    let round = "state n: Int = 0;\nrule r(ks: List[Int]) = { for k in ks { if k * k * k != 9568634867 { n = 5; } } }";
    assert_eq!(
        untold(round, "r").iter().map(|(_, side)| *side).collect::<Vec<_>>(),
        ["skips"],
        "{:?}",
        untold(round, "r")
    );
    let member = "fn low(k: 0..=9) -> Int = k;\n\
                  fn f(ks: List[Int]) -> List[Int] = ks.filter(k => k * k * k != 9568634867).map(k => low(k.clamp(0, 9)));";
    assert_eq!(
        untold(member, "f").iter().map(|(_, side)| *side).collect::<Vec<_>>(),
        ["skips"],
        "{:?}",
        untold(member, "f")
    );
}

/// A guard has a value for whoever passes it and for whoever is refused, so in a round nobody can tell which it was. Runs do
/// pass this one and are refused by it, and none of it is said to be missed: not either where some run does not come to
/// the round, of which the terms do say that it was not there.
#[test]
fn a_guard_in_a_round_is_not_said_to_be_missed() {
    let of = |body: &str, missed: &[(&str, &str)]| {
        let text = format!(
            "state n: Int = 0;\n@guard(k > 3 else No)\nrule one(k: Int) = {{ n = k; }}\n\
             @fails(No)\nrule each(on: Bool, ks: List[Int]) = {{ {body} }}"
        );
        let (reports, _) = ruled(&text);
        let b = reports.iter().find(|r| r.name == "m.each").unwrap().audit.branches.clone();
        assert_eq!(shown(&text, b.missed()), missed, "{body}");
        shown(&text, b.untold()).into_iter().map(|(at, side)| (at.to_string(), side)).collect::<Vec<_>>()
    };
    let guard = |side| ("k > 3".to_string(), side);
    for body in ["for k in ks { one(k); }", "if on { for k in ks { one(k); } }"] {
        let untold = of(body, &[]);
        assert!(untold.contains(&guard("passes")) && untold.contains(&guard("fails")), "{body}: {untold:?}");
    }
    assert_eq!(of("if on { for k in ks { if k > 3 { n = 5; } } }", &[]).len(), 1);
    // One branch for both calls, and no run comes near the first: the search does not look into products.
    let untold = of("if n * n == 956662004281 { one(n); } for k in ks { one(k); }", &[("one(n)", "runs")]);
    assert!(untold.contains(&guard("passes")) && untold.contains(&guard("fails")), "{untold:?}");
}

/// How the kernel keeps what is at hand is text that no program says: it has no branch, and an `emit` does not fail. What a
/// start refuses is a branch, for the program declares it.
#[test]
fn the_index_of_the_kernel_has_no_branch() {
    let of = "state n: Int = 0;\nevent rung(k: Int);\n@on(rung)\nrule hear(k: Int) = { n = n + k; }\n\
              task later(k: Int) = { hear(k); }\n@idempotent(k)\ntask once(k: Int, how: Int) = { hear(k + how); }\n";
    for (body, count) in [
        ("rung.emit(k);", 0),
        ("later.start(k);", 0),
        ("for i in [k, 2] { rung.emit(i); later.start(i); }", 0),
        ("if k > 3 { rung.emit(k); later.start(k); }", 2),
        ("once.start(k, 2);", 2),
    ] {
        let may = if body.contains("once") { "@fails(KeyReused)\n" } else { "" };
        let text = format!("{of}{may}rule go(k: Int) = {{ {body} }}");
        let (reports, _) = ruled(&text);
        let b = reports.iter().find(|r| r.name == "m.go").unwrap().audit.branches.clone();
        assert_eq!((b.count(), shown(&text, b.untold())), (count, vec![]), "{body}: {:?}", shown(&text, b.missed()));
    }
}

const ROWS: &str = "type Note(owner: Int, w: 0..=9 = 1);\n@access(owner -> all)\n\
                    state notes: Map[1..=4, Note] = Map(1 -> Note(1, w: 4), 2 -> Note(2));\nstate n: 0..=9 = 0;\n";

fn is_proven(reports: &[Report], key: &str) -> bool {
    let mut all = reports.iter().flat_map(|r| &r.claims);
    let c = all.find(|c| c.key == key).unwrap_or_else(|| panic!("no claim {key}"));
    matches!(c.level, Level::Proven { .. })
}

/// One who asks knows of the rows that they see what is known of each row, and that they are no more than there are.
#[test]
fn who_reads_the_rows_itself_knows_what_a_row_is() {
    let of = |post: &str, body: &str| format!("{ROWS}@access(true)\n@post({post})\nfn mine(by: Int) -> Int = {body};");
    for (post, body, holds) in [
        ("result <= 9", "if 1 in notes then notes[1].w else 0", true),
        ("result <= 8", "if 1 in notes then notes[1].w else 0", false),
        ("result >= 1", "notes.size", false),
    ] {
        let (reports, _) = ruled(&of(post, body));
        assert_eq!(is_proven(&reports, "m.mine#post"), holds, "{post}: {body}");
    }
    let few = of("result <= 3", "notes.size").replace("Map[1..=4, Note]", "Map[1..=4, Note] where self.size <= 3");
    assert!(is_proven(&ruled(&few).0, "m.mine#post"));
    // The state may be asked for more rows than somebody sees.
    let whole = of("result >= 1", "notes.size").replace("Map[1..=4, Note]", "Map[1..=4, Note] where self.size >= 1");
    assert!(!is_proven(&ruled(&whole).0, "m.mine#post"));
}

/// A rule that writes rows and does not say who asks is called through one that is made for whoever did. What that one
/// owes is ruled on where the text calls it, and a law over the calls is shown.
#[test]
fn a_law_over_a_call_that_is_made_for_somebody_is_shown() {
    let of = |k: &str| {
        format!(
            "{ROWS}@pre(a != 3)\nrule both(a: 1..=4) = {{ n = a; if a in notes {{ notes[a].w = 0; }} }}\n\
             @access(true)\nrule hand(by: Int, k: Int) = {{ both({k}); }}\nlaw small(t: Trace[hand]) = t.steps.all(it.after.n <= 9);"
        )
    };
    let (_, laws) = ruled(&of("1"));
    assert!(matches!(laws[0].standing, Standing::Proven { .. }), "{:?}", laws[0]);
    for broken in ["3", "k", "k.clamp(1, 4)"] {
        let (_, laws) = ruled(&of(broken));
        assert!(!matches!(laws[0].standing, Standing::Proven { .. }), "{broken}: {:?}", laws[0]);
    }
}

/// The texts of the facts that a proof leans on and that no run was held against.
fn on(text: &str, untested: impl Iterator<Item = Span>) -> Vec<&str> {
    untested.map(|at| &text[at.lo as usize..at.hi as usize]).collect()
}

/// Of what a round holds, and of a state behind a loop, the terms know something that they cannot work out for a run. A
/// proof that uses it says so; one that does not need it, or whose facts each run has a truth for, says nothing.
#[test]
fn a_proof_on_what_no_run_tried_says_so() {
    let text = "state got: Int = 0;\nstate few: 0..=9 = 0;\n\
                fn squares() -> List[Int] = { var xs: List[Int] = []; for n in 1..=3 { let m = n * n; xs.push(m); } return xs; }\n\
                fn square(n: 1..=3) -> Int = n * n;\n\
                rule each(ks: List[0..=9]) = { for k in ks { few = k; } got = few; }\n\
                rule once(k: 0..=9) = { few = k; got = few; }\n\
                law behind(t: Trace[each]) = t.steps.all(s => s.after.got <= 9);\n\
                law plain(t: Trace[once]) = t.steps.all(s => s.after.got <= 9);";
    let (reports, laws) = ruled(text);
    let of = |key: &str| {
        let c = reports.iter().flat_map(|r| &r.claims).find(|c| c.key == key).unwrap();
        assert!(matches!(c.level, Level::Proven { .. }), "{key}: {:?}", c.level);
        on(text, c.untested())
    };
    assert_eq!((of("m.squares#mul"), of("m.square#mul"), of("m.each#few")), (vec!["n * n"], vec![], vec![]));
    let of = |name: &str| {
        let l = laws.iter().find(|l| l.name == name).unwrap();
        assert!(matches!(l.standing, Standing::Proven { .. }), "{name}: {:?}", l.standing);
        on(text, l.untested())
    };
    assert_eq!((of("m.behind"), of("m.plain")), (vec!["for k in ks { few = k; }"], vec![]));
}

/// What is known on a way that no run goes is true of every run, and none was held against it. Nor was one that was stopped
/// before, as by a number that is too large.
#[test]
fn a_run_that_goes_another_way_tries_nothing() {
    let many = "fn many(k: 0..=3) -> 5..=9 = if k == 0 then 5 else many(k - 1);";
    let text = format!(
        "{many}\n@post(result <= 9)\nfn never(k: Int) -> Int = {{ if {NEVER} {{ return many(k.clamp(0, 3)); }} return 0; }}\n\
         @post(result <= 9)\nfn after(k: Int) -> Int = {{ if not ({NEVER}) {{ return 0; }} return many(k.clamp(0, 3)); }}\n\
         @post(result <= 9)\nfn there(k: Int) -> Int = {{ if k > 3 {{ return many(k.clamp(0, 3)); }} return 0; }}\n\
         state n: Int = 0;\nrule branch(k: Int, xs: List[0..=9]) = {{ if {NEVER} {{ n = xs.max(x => x * 2); }} }}\n\
         rule left(k: Int, xs: List[0..=9]) = {{ if not ({NEVER}) {{ return; }} n = xs.max(x => x * 2); }}\n\
         rule comes(k: Int, xs: List[0..=9]) = {{ if k > 5 {{ n = xs.max(x => x * 2); }} }}\n\
         law of_branch(t: Trace[branch]) = t.steps.all(it.after.n == it.before.n or it.after.n <= 9);\n\
         law of_left(t: Trace[left]) = t.steps.all(it.after.n == it.before.n or it.after.n <= 9);\n\
         law of_comes(t: Trace[comes]) = t.steps.all(it.after.n == it.before.n or it.after.n <= 9);"
    );
    let (reports, laws) = ruled(&text);
    for (name, is_tried) in [("never", false), ("after", false), ("there", true)] {
        let c = reports.iter().flat_map(|r| &r.claims).find(|c| c.key == format!("m.{name}#post")).unwrap();
        assert!(matches!(c.level, Level::Proven { .. }), "{name}: {:?}", c.level);
        let untested = on(&text, c.untested());
        assert_eq!((untested.contains(&many), untested.is_empty()), (!is_tried, is_tried), "{name}: {untested:?}");
    }
    for (name, is_tried) in [("of_branch", false), ("of_left", false), ("of_comes", true)] {
        let l = laws.iter().find(|l| l.name == format!("m.{name}")).unwrap();
        assert!(matches!(l.standing, Standing::Proven { .. }), "{name}: {:?}", l.standing);
        assert_eq!(l.untested().next().is_none(), is_tried, "{name}: {:?}", on(&text, l.untested()));
    }
}

/// A run that was given up before it had come to its end held nothing against a proof, whatever it had come past. The law
/// costs its one run more or less, so that a small budget ends somewhere in it.
#[test]
fn a_run_that_was_given_up_tries_nothing() {
    let rule = "rule comes(k: 0..=9) = { n = k; }";
    let untested = |last: u32, steps: u32| {
        let more = [1900, 1901, 1902, last].map(|i| format!(" and (0..<{i}).all(i => i < {i})")).concat();
        let text =
            format!("state n: Int = 0;\n{rule}\nlaw small(t: Trace[comes]) = t.steps.all(it.after.n <= 9{more});");
        let (checked, lir) = lowered(&text);
        let (prog, options) = (&checked.prog, Options { steps, runs: 1, ..Options::default() });
        with_stack(|| {
            let reports = prove(prog, &lir, &declarations(prog, &lir), Options::default()).unwrap();
            let law = law::prove(prog, &lir, &law::laws(prog, &lir), &reports, options).remove(0);
            assert!(matches!(law.standing, Standing::Proven { .. }), "{last}: {:?}", law.standing);
            on(&text, law.untested()).into_iter().map(str::to_string).collect::<Vec<_>>()
        })
    };
    let lasts = [400, 440, 480, 520, 560, 600, 640];
    assert!(lasts.iter().all(|last| untested(*last, 40).is_empty()));
    let given_up: Vec<_> = lasts.iter().map(|last| untested(*last, 4)).filter(|all| !all.is_empty()).collect();
    assert!(!given_up.is_empty() && given_up.iter().all(|all| *all == [rule]), "{given_up:?}");
}
