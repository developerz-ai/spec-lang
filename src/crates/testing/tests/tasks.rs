//! Laws of programs with tasks: what comes between two steps of a run, and how a counterexample shows it.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_diag::contract::Counterexample as Shown;
use spec_lang_ir::load_sources;
use spec_lang_testing::{Config, Pending, Runner, Status, checks, run_all};
use spec_lang_types::Checked;

fn program(text: &str) -> Checked {
    let p = load_sources(vec![("m".into(), "m.slg".into(), text.into())]).unwrap_or_else(|e| panic!("{}", e.render()));
    Checked::typed(p).unwrap()
}

/// The run that breaks a law as calls, with an `assert` where that says what the law asks.
fn written(c: Shown) -> String {
    c.test.or(c.calls).unwrap()
}

/// What breaks `m.law_`, as a test; `None` when it holds.
fn broken(text: &str) -> Option<String> {
    let p = program(text);
    let check = checks(&p.prog).into_iter().find(|c| c.name(&p.prog) == "m.law_").unwrap();
    let judged = Runner::new(&p, Config::default()).check(check).check;
    match judged.status {
        Status::Pass => None,
        _ => Some(written(judged.diag.unwrap().counterexample.unwrap())),
    }
}

const DOOR: &str = "
state inside: Int = 0;
rule come() = { inside = inside + 1; }
rule go() = { inside = inside - 1; }
task visit() = { come(); go(); }
";

#[test]
fn a_counterexample_shows_the_starts_and_what_ran() {
    let test = broken(&format!(
        "{DOOR} law law_(t: Trace[visit]) = t.steps.all(it.after.inside <= t.states.first.inside + 1);"
    ));
    let want = "test law__counterexample = {
  // the trace starts here
  visit.start();
  visit.start();
  // then runs m.come();
  // then runs m.come();
}";
    // Which of the two runs came first is open; nothing else is in it.
    let mut lines: Vec<String> = test.unwrap().lines().map(str::to_string).collect();
    lines.sort();
    let mut wanted: Vec<String> = want.lines().map(str::to_string).collect();
    wanted.sort();
    assert_eq!(lines, wanted);
}

#[test]
fn a_refused_start_is_a_step_and_a_new_run_is_none() {
    let text = "state n: Int = 0; rule up() = { n = n + 1; }
        @idempotent(k) task once(k: 0..=1, by: 0..=1) = { up(); }";
    let test = broken(&format!("{text} law law_(t: Trace[once]) = t.steps.all(it.reply.is(Ok(_)));")).unwrap();
    assert!(test.contains(") -> fail KeyReused;"), "{test}");
    assert_eq!(broken(&format!("{text} law law_(t: Trace[once]) = t.states.last.n <= t.states.first.n + 2;")), None);
}

#[test]
fn a_crash_is_shown_and_repeats_nothing() {
    let text = "state n: Int = 0; rule up(k: Int) = { n = n + 1; }
        @idempotent(k) task twice(k: 0..=1) = { up(k); up(k); }";
    let law = "t.steps.filter(it.event.is(up(1))).size <= 2";
    assert_eq!(broken(&format!("{text} law law_(t: Trace[twice | crash]) = {law};")), None);
    let shown = broken(&format!("{text} law law_(t: Trace[twice | crash]) = t.steps.all(not it.event.is(crash()));"));
    assert!(shown.unwrap().contains("\n  crash();\n"));
}

#[test]
fn nothing_goes_on_where_a_trace_starts() {
    // `begin` starts a run on the way to the start, whose second step would come within the trace.
    let text = "state log: List[Int]; rule add(k: Int) = { log.push(k); } rule nothing() = { }
        task two() = { add(1); add(2); } rule begin() = { two.start(); }";
    assert_eq!(broken(&format!("{text} law law_(t: Trace[nothing]) = t.states.last.log == t.states.first.log;")), None);
}

/// A run that sleeps on the way to the start would wake up as soon as time passes in the trace.
#[test]
fn nobody_sleeps_where_a_trace_starts() {
    let text =
        "state woken: Set[Int]; rule wake() = { woken.insert(1); } rule look() = { if now() > 1h { fail Late; } }
        rule tired() = { if now() < 5s { fail Tired; } }
        @retry(3, backoff: 5s) task sleeps() = { tired(); wake(); } rule begin() = { sleeps.start(); }";
    let law = |traced: &str| {
        broken(&format!("{text} law law_(t: Trace[{traced}]) = t.states.last.woken == t.states.first.woken;"))
    };
    assert_eq!(law("look"), None);
    assert!(law("look | begin").is_some(), "one that the trace starts wakes up");
}

/// A number that no world is drawn with.
const FAR: &str = "7919 * 104729";

/// No way to a start calls `add` by itself, for it listens to an event.
#[test]
fn both_orders_of_a_block_lead_to_a_start() {
    let text = format!(
        "event added(k: Int); state log: List[Int]; @on(added) rule add(k: Int) = {{ log.push(k); }}
        rule adds_none() = {{ added.emit(0); }} rule nothing() = {{ }}
        task both() = {{ all(add({FAR}), add(1 + {FAR})); }} rule begin() = {{ both.start(); }}"
    );
    for k in [0, 1] {
        let law = format!(
            "law law_(t: Trace[nothing]) = t.states.first.log.size == 0 or t.states.first.log.first != {k} + {FAR};"
        );
        assert!(broken(&format!("{text} {law}")).is_some_and(|test| test.contains("begin();")), "{k} is never first");
    }
}

#[test]
fn nothing_is_lost_on_the_way_to_a_start() {
    let text = format!(
        "handler post {{ @fails(Lost) task send(n: Int); }}
        handler PretendPost(sent: mut List[Int] = []) = {{ post.send(n) -> sent.push(n); }}
        state lost: Set[Int]; rule lose(n: Int) = {{ lost.insert(n); }} rule nothing() = {{ }}
        @retry(1, exhausted: lose) task sends(n: Int) = {{ post.send(n); }} rule begin() = {{ sends.start({FAR}); }}"
    );
    let law =
        |traced: &str| broken(&format!("{text} law law_(t: Trace[{traced}]) = not ({FAR} in t.states.last.lost);"));
    assert_eq!(law("nothing"), None);
    assert!(law("begin").is_some(), "a trace loses some");
}

/// What each check of `text` leaves waiting.
fn left(text: &str, config: Config) -> Vec<(String, Vec<Pending>)> {
    let report = run_all(&program(text), config);
    let broken: Vec<_> = report.checks.iter().filter_map(|c| c.diag.as_ref()).collect();
    assert!(broken.is_empty(), "{broken:?}");
    report.checks.into_iter().map(|c| (c.name, c.pending)).collect()
}

#[test]
fn a_test_says_what_it_leaves_waiting_unless_it_asks() {
    const S: i128 = 1_000_000_000;
    let text =
        "state n: Int = 0; rule up() = { n = n + 1; } rule no() = { fail Busy; } rule begins() = { work.start(); }
        @assume(\"counted\") @retry(3, backoff: 5s) task work() = { up(); no(); }
        test a_waits = { up(); work.start(); clock.advance(5s); begins(); assert n == 4; }
        @given(a_waits) test b_goes_on = { up(); assert n == 5; }
        test c_drains = { work.start(); tasks.drain(); assert n == 3; }
        test d_reads = { work.start(); assert tasks.dead == []; }
        test e_is_over = { work.start(); clock.advance(10s); assert n == 3; }
        test f_calls = { work() -> fail Busy; }
        @idempotent(k) task keyed(k: Int) = { up(); }
        test h_is_done = { keyed.start(1); assert n == 1; }
        law g_ends_where_it_ends(t: Trace[work]) = t.states.last.n >= t.states.first.n;";
    let one = |step, tries, due| Pending { task: "m.work".into(), step, tries, due: due * S, end: 5 * S };
    let all = left(text, Config::default());
    assert_eq!(all[0], ("m.a_waits".to_string(), vec![one(1, 3, 10), one(3, 2, 10)]));
    assert_eq!(all.len(), 8);
    all[1..].iter().for_each(|(name, left)| assert_eq!(left, &[], "{name}"));
}

/// A property says what the first of its runs left that left anything, on any number of threads.
#[test]
fn a_property_says_what_its_first_run_left() {
    let program = "state n: Int = 0; rule no(k: Int) = { if k > 5 { fail Busy; } }
        @retry(3, backoff: 5s) task work(k: Int) = { no(k); }
        test some(k: 0..=9, wait: 0..=9999) = { clock.advance(wait * 1s); work.start(k); assert n == 0; }";
    let after = |runs| left(program, Config { runs, jobs: 1, ..Config::default() });
    let one = (1..).map(after).find(|all| !all[0].1.is_empty()).unwrap();
    assert_eq!((one[0].1.len(), one[0].1[0].step, one[0].1[0].due - one[0].1[0].end), (1, 1, 5_000_000_000));
    for jobs in [1, 8] {
        assert_eq!(one, left(program, Config { jobs, ..Config::default() }));
    }
}

#[test]
fn the_verdict_does_not_hang_on_the_number_of_threads() {
    let p = program(&format!(
        "{DOOR} law a(t: Trace[visit | crash]) = t.states.all(it.inside < 3); law b(t: Trace[visit]) = t.states.all(it.inside >= t.states.first.inside);"
    ));
    let of = |jobs| {
        let checks = run_all(&p, Config { jobs, digests: true, ..Config::default() }).checks;
        checks.iter().map(|c| (c.status, c.digest, format!("{:?}", c.diag))).collect::<Vec<_>>()
    };
    let one = of(1);
    assert_eq!([one[0].0, one[1].0], [Status::Fail, Status::Pass]);
    assert_eq!(one, of(8));
}

/// Two runs whose steps come in either order: a run of the test takes one, and a seed keeps it.
#[test]
fn a_test_that_leans_on_the_order_of_two_runs_fails_for_some_seed() {
    let p = program(
        "state log: List[Int]; rule add(k: Int) = { log.push(k); } task one(k: Int) = { add(k); add(k); }
        rule both() = { one.start(1); one.start(2); }
        test leans = { both(); assert log.last == 2; }",
    );
    let of = |seed| run_all(&p, Config { seed, ..Config::default() }).checks[0].status;
    let runs: Vec<_> = (0..20).map(of).collect();
    assert!(runs.contains(&Status::Pass) && runs.contains(&Status::Fail), "{runs:?}");
    assert_eq!(runs, (0..20).map(of).collect::<Vec<_>>());
}

/// A run that waits where a law starts, and that the law does not trace: each of the two answers is an edit.
#[test]
fn both_answers_to_a_run_that_waits_are_edits() {
    let text = "state level: Int = 0;
state opened: Set[Int];
rule up() = { level = level + 1; }
rule open(door: Int) = { if now() < 5s { fail Shut; } opened.insert(door); }
@retry(3, backoff: 5s)
task enter(door: Int) = { open(door); }
test somebody_waits = { enter.start(1); }
@given(somebody_waits)
law up_is_up(t: Trace[up]) = t.steps.all(s => s.after.level > s.before.level);";
    let asked = |text: &str| {
        let report = run_all(&program(text), Config::default());
        let d = report.checks.into_iter().find(|c| c.decl == "m.up_is_up").unwrap().diag;
        d.filter(|d| d.code == "E-OPEN")
    };
    let d = asked(text).expect("a question");
    let made: Vec<String> = d
        .alternatives
        .iter()
        .map(|way| {
            let [edit] = &way.edits[..] else { panic!("{way:?}") };
            let (lo, hi) = (edit.span.lo as usize, edit.span.hi as usize);
            format!("{}{}{}", &text[..lo], edit.text, &text[hi..])
        })
        .collect();
    assert!(
        made[0].contains("Trace[up | enter]") && made[1].contains("enter.start(1);   tasks.drain();\n}"),
        "{made:?}"
    );
    for text in &made {
        assert!(asked(text).is_none(), "{text}");
    }
}
