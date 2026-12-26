//! A run that a limit has ended comes to it again whenever it is run again. So it is not run some hundred times to make it
//! smaller: once more to know it, and once with the least there is.

#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_check::check;
use spec_lang_engine::{Halt, Interp};
use spec_lang_ir::{RuleId, load_sources};
use spec_lang_testing::{Allowance, CheckResult, Config, Runner, checks};
use spec_lang_types::Checked;

/// The last check of a program, each run of which may take so many evaluation steps.
fn checked_within(each: u64, src: &str) -> CheckResult {
    let p = load_sources(vec![("m".into(), "m.slg".into(), src.into())]).unwrap_or_else(|e| panic!("{}", e.render()));
    let program = Checked::typed(p).unwrap();
    let check = checks(&program.prog).pop().unwrap();
    let allowed = Allowance { together: u64::MAX, each };
    let c =
        Runner::allowed(&program, Config { jobs: 1, kept: 1 << 20, ..Config::default() }, allowed).check(check).check;
    let d = c.diag.as_ref().unwrap_or_else(|| panic!("green: {src}"));
    assert!(d.code == "E-RUNTIME" && d.limit.is_some(), "{d:?}");
    c
}

fn checked(src: &str) -> CheckResult {
    checked_within(u64::MAX, src)
}

/// How often the run was made that takes the most steps.
fn runs(c: &CheckResult) -> u64 {
    c.took.steps.div_ceil(c.took.longest)
}

fn notes(c: &CheckResult) -> String {
    c.diag.as_ref().unwrap().notes.join("\n")
}

#[test]
fn arguments_are_tried_once_at_their_smallest() {
    let c = checked(
        "fn down(n: Int) -> Int = down(n - 1) + 1;
        test ends(n: Int, m: Int) = { assert down(n) == m; }",
    );
    assert!(notes(&c).contains("counterexample: ends(n: 0, m: 0)"), "{}", notes(&c));
    assert!(runs(&c) <= 3, "{:?}", c.took);
    // Without an end, whatever is asked.
    let c =
        checked_within(100_000, "rule spin() = { while true { } } test spins(n: Int) = { spin(); assert n == n + 1; }");
    assert!(runs(&c) <= 2, "{:?}", c.took);
}

#[test]
fn a_trace_is_tried_once_from_what_stopped_it() {
    let each_other = "event ping(n: Int); event pong(n: Int); state heard: Int = 0;
        rule other() = { heard = heard + 1; }
        @on(ping) rule there(n: Int) = { pong.emit(n + 1); }
        @on(pong) rule back(n: Int) = { ping.emit(n + 1); }
        @on(every(1h)) rule serve() = { ping.emit(0); }";
    let c = checked(&format!("{each_other} law goes(t: Trace[serve | other]) = t.states.all(w => w.heard < 1000);"));
    assert!(notes(&c).contains("the shortest run found that stops here: `clock.advance(1h);`"), "{}", notes(&c));
    // The one that was found, once more to know it, and what stopped it alone; and those drawn before it, which are short.
    assert!(runs(&c) <= 4, "{:?}", c.took);
}

/// It is the law itself that has no end. Whoever asks it of a trace asks it twice: of the whole, then of its beginnings.
#[test]
fn a_law_without_an_end_is_asked_of_the_start() {
    let c = checked(
        "state heard: Int = 0; rule hear() = { heard = heard + 1; }
        fn down(n: Int) -> Int = down(n - 1) + 1;
        law goes(t: Trace[hear]) = t.states.all(w => down(w.heard) > 0);",
    );
    assert!(runs(&c) <= 6, "{:?}", c.took);
}

/// What is owned is written to like a state. Each value here comes before all others, which move on by one.
#[test]
fn what_is_owned_is_counted_and_named() {
    let src = "type Ticket = Int;
        state next: Int = 0;
        rule issue() -> own Ticket = machine { next = next - 1; return next; }";
    let p = load_sources(vec![("m".into(), "m.slg".into(), src.into())]).unwrap_or_else(|e| panic!("{}", e.render()));
    let program = check(p).unwrap_or_else(|f| panic!("{:?}", f.errors));
    let mut it = Interp::new(&program).unwrap();
    it.keeps_steps(80 << 20);
    let issued = (1..).find(|_| {
        it.step(RuleId(0), Vec::new()).unwrap();
        it.steps_fit().is_err()
    });
    let Err(Halt::Fatal(d)) = it.steps_fit() else { panic!("they fit") };
    let what = "after `m.issue()` there is one step too many: what one call or turn of the clock causes holds more than \
                80 MB, most of it what was written to `live(m.Ticket)`, now";
    assert_eq!(d.message, format!("{what} {} items", issued.unwrap()));
    assert_eq!(d.notes, ["take out of the state what is over, or bound what one call puts in"]);
}
