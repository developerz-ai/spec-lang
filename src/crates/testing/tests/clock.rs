//! Laws of programs in which time passes: by what falls due, one at a time, and by any length.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_diag::contract::Counterexample as Shown;
use spec_lang_ir::load_sources;
use spec_lang_testing::{BrokenTrace, Choice, Config, Counterexample, Judged, Next, Runner, Status, checks, run_all};
use spec_lang_types::Checked;

fn program(text: &str) -> Checked {
    let p = load_sources(vec![("m".into(), "m.slg".into(), text.into())]).unwrap_or_else(|e| panic!("{}", e.render()));
    Checked::typed(p).unwrap()
}

fn judged(text: &str, config: Config) -> Judged {
    let p = program(text);
    let check = checks(&p.prog).into_iter().find(|c| c.name(&p.prog) == "m.law_").unwrap();
    Runner::new(&p, config).check(check)
}

fn holds(text: &str) {
    let j = judged(text, Config::default());
    assert_eq!(j.check.status, Status::Pass, "{:?}", j.check.diag);
}

/// The run that breaks a law as calls, with an `assert` where that says what the law asks.
fn written(c: Shown) -> String {
    c.test.or(c.calls).unwrap()
}

/// The trace that breaks the law, and the test it is shown as.
fn breaks(text: &str) -> (BrokenTrace, String) {
    breaks_in(text, Config::default())
}

fn breaks_in(text: &str, config: Config) -> (BrokenTrace, String) {
    let j = judged(text, config);
    assert_eq!(j.check.status, Status::Fail, "{text}");
    let Counterexample::Trace(t) = j.found.unwrap().case else { panic!("a law gives a trace") };
    (t, written(j.check.diag.unwrap().counterexample.unwrap()))
}

const DOOR: &str = "
state is_open: Bool = false;
state guests: Int = 0;
@on(every(1d)) rule open_up() = { is_open = true; }
@on(every(1d)) rule shut() = { is_open = false; }
@guard(is_open else Shut) rule enter() = { guests = guests + 1; }
";

/// How long ago that was is more than a number holds.
#[test]
fn a_moment_as_long_ago_as_can_be_written() {
    holds(
        "state since: Time = -170141183460469231731687303715884105727ns;
        state n: Int = 0;
        rule up() = { n = n + 1; }
        test later = { clock.advance(2ns); }
        @given(later)
        law law_(t: Trace[up]) = t.states.all(w => w.n < 900 and w.since < 0s);",
    );
}

#[test]
fn a_call_comes_between_two_things_that_are_due_together() {
    // Behind both of them a guest may come too: only the steps around the call say that it came between.
    let text = format!(
        "{DOOR} law law_(t: Trace[enter | open_up | shut]) = (1..<t.steps.size - 1).all(i =>
            not (t.steps[i].event.is(enter()) and t.steps[i - 1].at == t.steps[i + 1].at
                and not t.steps[i - 1].event.is(enter()) and not t.steps[i + 1].event.is(enter())));"
    );
    let (t, test) = breaks_in(&text, Config { steps: 8, ..Config::default() });
    assert!(matches!(t.steps[..], [.., Choice { next: Next::Call(_), .. }, _]), "{:?}", t.steps);
    assert!(test.contains("clock.advance(1d);"), "{test}");
    assert!(test.contains("due together at 1d: `open_up` first, then `shut`"), "{test}");
}

#[test]
fn a_law_that_leans_on_the_order_of_the_source_is_false() {
    for last in ["true", "false"] {
        let body = format!("t.states.all(w => w.is_open == {last} or not w.day_is_over)");
        let text = "
            state is_open: Bool = false; state first: Bool = false; state day_is_over: Bool = false;
            @on(every(1d)) rule open_up() = { is_open = true; day_is_over = first; first = not first; }
            @on(every(1d)) rule shut() = { is_open = false; day_is_over = first; first = not first; }";
        let (_, test) = breaks(&format!("{text} law law_(t: Trace[open_up | shut]) = {body};"));
        let first = if last == "true" { "`open_up` first, then `shut`" } else { "`shut` first, then `open_up`" };
        assert!(test.contains(first), "{test}");
    }
}

/// No timer: a guard looks at the clock, or a rule that it calls, and that is enough for time to pass.
#[test]
fn time_passes_where_something_reads_it() {
    let shop = "const closes = 17h; state sold: Int = 0; fn late(t: Time) -> Bool = t >= closes;";
    for rule in [
        "@guard(now() < closes else Shut) rule sell() = { sold = sold + 1; }",
        "@guard(not late(now()) else Shut) rule one() = { sold = sold + 1; } rule sell() = { one(); }",
    ] {
        let (_, test) = breaks(&format!(
            "{shop} {rule} law law_(t: Trace[sell]) = t.steps.all(s => s.after.sold > s.before.sold);"
        ));
        assert!(
            test.contains("clock.advance(17h);\n  let before_sold = sold;\n  sell() -> fail Shut;"),
            "shrunk to the time: {test}"
        );
    }
    // Before that nobody is refused, and nothing says otherwise.
    holds(&format!(
        "{shop} state last: Time = 0s; @guard(not late(now()) else Shut) rule sell() = {{ sold = sold + 1; last = now(); }}
        law law_(t: Trace[sell]) = t.states.all(it.last < closes);"
    ));
}

#[test]
fn a_program_without_time_draws_as_before() {
    let text =
        "state n: Int = 0; rule up(by: 0..=9) = { n = n + by; } law law_(t: Trace[up]) = t.states.all(it.n < 30);";
    let (t, test) = breaks(text);
    assert!(t.steps.iter().chain(&t.prefix).all(|c| c.call().is_some()));
    assert!(!test.contains("clock"), "{test}");
}

#[test]
fn only_the_timers_a_law_traces_fire() {
    let text = "state n: Int = 0; state m: Int = 0;
        @on(every(1s)) rule up() = { n = n + 1; }
        @on(every(1s)) rule other() = { m = m + 1; }";
    holds(&format!("{text} law law_(t: Trace[up]) = t.states.last.m == t.states.first.m;"));
    let (_, test) = breaks(&format!("{text} law law_(t: Trace[up]) = t.states.last.n == t.states.first.n;"));
    assert!(test.contains("clock.advance(1s);\n  // falls due m.up();"), "{test}");
}

/// Its rule changes no state of its own, and a law about it is still about something.
#[test]
fn a_timer_that_only_rings_is_seen() {
    let text = "event rang(at: Time); state heard: Int = 0; @on(every(1min)) rule ring() = { rang.emit(now()); }
        @on(rang) rule hear() = { heard = heard + 1; }";
    let (_, test) = breaks(&format!("{text} law law_(t: Trace[ring]) = t.steps.all(s => not s.event.is(ring()));"));
    assert!(test.contains("// falls due m.ring();"), "{test}");
}

/// What it says of a time holds at every time, not only at those of the timers.
#[test]
fn time_passes_by_any_length() {
    let text = "state at: Time = 0s; rule look() = { at = now(); } @on(every(10s)) rule tick_() = { at = now(); }";
    let (_, test) = breaks(&format!(
        "{text} law law_(t: Trace[look | tick_]) = t.states.all(w => w.at.div(10s, floor) * 10s == w.at);"
    ));
    assert!(test.contains("look();"), "{test}");
}

#[test]
fn the_verdict_and_the_trace_do_not_hang_on_the_number_of_threads() {
    let p = program(&format!(
        "{DOOR} law a(t: Trace[enter | open_up | shut]) = t.states.all(w => w.guests < 2);
        law b(t: Trace[open_up | shut]) = t.states.last.guests == t.states.first.guests;"
    ));
    let of = |jobs| {
        let checks = run_all(&p, Config { jobs, digests: true, ..Config::default() }).checks;
        checks.iter().map(|c| (c.status, c.digest, format!("{:?}", c.diag))).collect::<Vec<_>>()
    };
    let one = of(1);
    assert_eq!([one[0].0, one[1].0], [Status::Fail, Status::Pass]);
    assert_eq!(one, of(8));
}

/// What a constant of the program costs is not what the law costs that only draws lengths of time near it.
#[test]
fn a_law_does_not_pay_for_the_lengths_it_draws_near() {
    let took = |length: &str| {
        let text = "state n: Int = 0; @on(every(1s)) rule up() = { n = if n < 3 then n + 1 else 3; }";
        judged(&format!("const LONG: Time = {length}; {text} law law_(t: Trace[up]) = true;"), Config::default())
            .check
            .took
    };
    assert_eq!(took("5050s"), took("(1..=100).sum() * 1s"));
}
