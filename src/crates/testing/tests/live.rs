//! What comes after a trace, for a law that asks: `t.eventually(..)`, `t.within(..)`.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::load_sources;
use spec_lang_testing::{CheckResult, Config, Status, run_all};
use spec_lang_types::Checked;

fn program(text: &str) -> Checked {
    let p = load_sources(vec![("m".into(), "m.slg".into(), text.into())]).unwrap_or_else(|e| panic!("{}", e.render()));
    Checked::typed(p).unwrap()
}

fn all(text: &str, config: Config) -> Vec<CheckResult> {
    run_all(&program(text), config).checks
}

const SHOP: &str = "
handler post { @fails(Lost) task send(n: Int); }
handler PretendPost(posted: mut List[Int] = []) = { post.send(n) -> posted.push(n); }
state sent: Set[Int];
rule note(n: Int) = { sent.insert(n); }
task deliver(n: Int) = { post.send(n); note(n); }
rule order(n: Int) = { deliver.start(n); }
law it_arrives(t: Trace[order], n: Int) = t.steps.all(s => s.event.is(order(n)) implies t.eventually(n in it.sent));
";

/// In a trace of one step the run goes on after it, and there nothing is lost. In a longer one it may be, and where it
/// is planned it is.
#[test]
fn nothing_goes_wrong_after_the_trace() {
    let of = |text: &str, traces| all(text, Config { steps: 1, traces, ..Config::default() })[0].status;
    let of_one_step = SHOP.replace("= t.steps.all", "= t.steps.size == 1 implies t.steps.all");
    assert_eq!([of(&of_one_step, 200), of(SHOP, 0)], [Status::Pass, Status::Fail]);
}

/// The one step only starts the run, and nothing was called before it: what stops is what comes after.
#[test]
fn a_run_that_stops_after_the_trace_is_red() {
    let text = "type Digit = 0..=9; state n: Int = 0; state d: Digit = 0; rule carry() = { d = n + 10; }
        rule go() = { bad.start(); } task bad() = { carry(); }
        law fine(t: Trace[go]) = t.steps.all(s => t.eventually(it.n > 0));";
    let config = Config { steps: 1, prefix: 0, reached_only: true, ..Config::default() };
    let diag = all(text, config)[0].diag.clone().unwrap();
    assert!(diag.notes.iter().any(|n| n.contains("comes after the trace")), "{diag:?}");
}

/// The world of the step itself counts, those before it do not; one that begins at the last moment does.
#[test]
fn it_starts_where_it_is_written() {
    let text = "state n: Int = 0; rule up() = { n = n + 1; } @on(every(10s)) rule down() = { n = 0; }
        law here(t: Trace[up]) = t.steps.all(s => t.within(0s, it.n == s.after.n));
        law not_before(t: Trace[up]) = t.steps.all(s => t.eventually(it.n == s.before.n));
        law from_the_start(t: Trace[up]) = t.eventually(it.n == t.states.first.n);
        law at_the_last_moment(t: Trace[down]) = t.states.first.n == 0 or t.within(10s, it.n == 0);
        law just_too_early(t: Trace[down]) = t.states.first.n == 0 or t.within(10s - 1ns, it.n == 0);";
    let status: Vec<Status> = all(text, Config::default()).iter().map(|c| c.status).collect();
    assert_eq!(status, [Status::Pass, Status::Fail, Status::Pass, Status::Pass, Status::Fail]);
}

/// An hour of a timer that rings each second is seen to its end, since the law says how long it asks.
#[test]
fn a_stated_time_is_watched_to_its_end() {
    let text = "type Count = Int where self >= 0; state n: Count = 0; @on(every(1s)) rule tick() = { n = n + 1; }
        law an_hour(t: Trace[tick]) = t.within(1h, it.n >= t.states.first.n + 3600);
        law less(t: Trace[tick]) = t.within(1h - 1ns, it.n >= t.states.first.n + 3600);";
    let config = Config { traces: 4, steps: 2, ..Config::default() };
    let status: Vec<Status> = all(text, config).iter().map(|c| c.status).collect();
    assert_eq!(status, [Status::Pass, Status::Fail]);
}

/// No test has a trace, so none can ask what comes after it.
#[test]
fn the_pasted_test_does_not_ask_what_only_a_law_can() {
    let text = "state n: Int = 0; rule up() = { n = n + 1; }
        law down(t: Trace[up]) = t.steps.all(s => s.event.is(up()) implies t.within(5s, it.n < s.after.n));";
    let shown = all(text, Config::default())[0].diag.clone().unwrap().counterexample.unwrap();
    assert_eq!(shown.test, None);
    assert!(shown.calls.as_ref().is_some_and(|calls| !calls.contains("  assert ")), "{shown:?}");
}

/// Such a law is not asked of each prefix, so its traces are drawn with any length.
#[test]
fn a_short_trace_is_asked_too() {
    let text = "state n: Int = 0; rule up() = { n = n + 1; }
        law of_three(t: Trace[up]) = t.steps.size == 3 implies t.eventually(it.n < t.states.first.n);";
    assert_eq!(all(text, Config::default())[0].status, Status::Fail);
}

/// Nobody looks for ever: four hours of that timer are more than is watched, and what was not seen is not false.
#[test]
fn what_was_not_watched_to_its_end_is_open() {
    let text = "state n: Int = 0; @on(every(1s)) rule tick() = { n = n + 1; }
        law far(t: Trace[tick]) = t.within(4h, it.n < t.states.first.n);";
    let config = Config { traces: 2, steps: 1, ..Config::default() };
    let found = all(text, config)[0].diag.clone().unwrap();
    assert_eq!(found.code, "F-BLOCKED", "{found:?}");
}

/// `looks` changes nothing at 10s, and is asked again after `grows` has changed something, though that has come to rest
/// by then.
#[test]
fn a_timer_that_did_nothing_is_asked_again_after_a_change() {
    let text = "state n: 0..=5 = 0; state seen: Bool = false;
        @on(every(3s)) rule grows() = { if n < 5 { n = n + 1; } }
        @on(every(10s)) rule looks() = { if n == 5 { seen = true; } }
        law it_is_seen(t: Trace[grows | looks]) = t.eventually(it.seen);";
    let found = &all(text, Config::default())[0];
    assert_eq!(found.status, Status::Pass, "{:?}", found.diag);
}

/// What changed nothing once may do so the next time: it asks more than the clock, for it draws another number.
#[test]
fn a_timer_that_draws_is_asked_until_it_does_something() {
    let text = "state won: Bool = false; rule lose() = { won = false; }
        @on(every(1h)) rule try_luck() = { if random.int(1..=6) == 6 { won = true; } }
        law law_(t: Trace[lose | try_luck]) = t.eventually(it.won);";
    assert_eq!(all(text, Config::default())[0].status, Status::Pass);
}

/// A timer that rings for ever and changes nothing keeps nobody waiting: the law is false, and that is no open question.
#[test]
fn a_timer_that_does_nothing_lets_the_world_rest() {
    let text = "state n: Int = 0; @on(every(1s)) rule tidy() = { if n < 0 { n = 0; } }
        law law_(t: Trace[tidy]) = t.eventually(it.n > 5);";
    let found = all(text, Config { reached_only: true, ..Config::default() })[0].diag.clone().unwrap();
    assert_eq!(found.code, "F-LAW", "{found:?}");
}

/// The rings that find nothing to do before are not run (`still.rs` of the engine), and the one that does is, at its time.
#[test]
fn a_timer_that_waits_for_two_days_rings_when_they_are_over() {
    let text = "state since: Time = 0s; state open: Bool = false; type Error = IsOpen | IsShut;
        @guard(not open else IsOpen) rule begin() = { since = now(); open = true; }
        @on(every(1h)) rule close() = { if open and now() - since >= 48h { open = false; } }
        law closed(t: Trace[begin | close]) = t.steps.all(s =>
          not s.before.open and s.after.open implies t.within(49h, not it.open));
        law too_early(t: Trace[begin | close]) = t.steps.all(s =>
          not s.before.open and s.after.open implies t.within(48h - 1ns, not it.open));";
    let status: Vec<Status> = all(text, Config::default()).iter().map(|c| c.status).collect();
    assert_eq!(status, [Status::Pass, Status::Fail]);
}

/// Also when a trace is run again to make it smaller: one call is enough, whatever was drawn on the way. Were the order
/// drawn there, seed 59 would keep two.
#[test]
fn the_first_comes_first_when_a_trace_is_run_again() {
    let text = "state log: List[Int]; rule add(k: Int) = { log.push(k); } task both() = { all(add(1), add(2)); }
        rule go() = { both.start(); }
        law law_(t: Trace[go]) = t.steps.all(s => s.event.is(go()) implies
          t.eventually(it.log.size >= 2 and it.log.drop(it.log.size - 2) == [2, 1]));";
    for seed in 56..60 {
        let config = Config { seed, steps: 6, prefix: 0, reached_only: true, ..Config::default() };
        let found = all(text, config)[0].diag.clone().unwrap();
        let test = found.counterexample.unwrap().calls.unwrap();
        assert_eq!(test.matches("go();").count(), 1, "seed {seed}: {test}");
    }
}

/// In the trace either branch may come first, after it the first one does.
#[test]
fn of_two_things_the_first_comes_first_after_the_trace() {
    let text = "state log: List[Int]; rule add(k: Int) = { log.push(k); } task both() = { all(add(1), add(2)); }
        rule go() = { both.start(); }
        law in_order(t: Trace[go]) = t.steps.all(s => s.event.is(go()) implies
          t.eventually(it.log.size >= 2 and it.log.drop(it.log.size - 2) == [1, 2]));";
    let of = |steps| all(text, Config { steps, prefix: 0, reached_only: true, ..Config::default() })[0].status;
    assert_eq!([of(1), of(40)], [Status::Pass, Status::Fail]);
}

const LEASES: &str = "
const LEASE: Time = 5min; const LONG: Time = 1h;
type Life = Free | Held(by: Int, until: Time);
type Seat(life: Life = Free);
state seats: Map[Int, Seat];
rule hold(n: Int) = { seats[n] = Seat(Held(1, until: now() + LEASE)); }
@on(every(1min)) rule expire() = {
  for n in seats.keys { if seats[n].life.is(Held(_, until)) and until <= now() { seats[n] = Seat(); } }
}
law it_is_free_again(t: Trace[hold | expire], n: Int) = t.states.all(s =>
  n in s.seats and s.seats[n].life.is(Held(_, until)) implies t.within(6min, not it.seats[n].life.is(Held(_, until))));
";

/// A drawn world has a lease that ends in years, and no rule gives one. The offer says how far ahead a rule may put it,
/// and with the law in the program nothing is false any more.
#[test]
fn a_time_far_ahead_is_answered_with_the_law_that_is_missing() {
    let found = all(LEASES, Config::default()).pop().unwrap().diag.unwrap();
    let offered = found.alternatives.iter().flat_map(|a| &a.edits).next().unwrap_or_else(|| panic!("{found:?}"));
    let law = "t.states.all(w => w.seats.values.all(v => v.life.is(Held(until: when)) implies when <= w.at + LEASE))";
    assert!(offered.text.contains(law), "{}", offered.text);
    let with = all(&format!("{LEASES}{}", offered.text), Config::default());
    assert!(with.iter().all(|c| c.status == Status::Pass), "{:?}", with.iter().map(|c| &c.diag).collect::<Vec<_>>());
}

/// A task has its turn before time passes, where a law says by when. The smaller case of a red one is of that kind too:
/// it would else be shown with the start of the task alone and an hour that passes over it.
#[test]
fn what_waits_has_its_turn_before_time_passes() {
    let text = "state open: Set[1..=2]; state tries: Int = 0;
        rule begin(n: 1..=2) = { open.insert(n); work.start(n); }
        rule shut(n: 1..=2) = { tries = tries + 1; if tries mod 2 == 1 { fail Busy; } open.remove(n); }
        rule give_up(n: 1..=2) = { open.remove(n); }
        rule stay() = { tries = tries + 0; }
        @fails(Busy) @retry(2, backoff: 5s, on: Busy, exhausted: give_up) task work(n: 1..=2) = { shut(n); }
        law shut_in_time(t: Trace[begin | crash]) =
          t.steps.all(s => s.event.is(begin(_)) implies t.within(5s, not (s.event.n in it.open)));
        law too_early(t: Trace[begin]) =
          t.steps.all(s => s.event.is(begin(_)) implies t.within(4s, not (s.event.n in it.open)));
        law some_day(t: Trace[begin]) =
          t.steps.all(s => s.event.is(begin(_)) implies t.eventually(not (s.event.n in it.open)));";
    let found = all(text, Config::default());
    let status: Vec<Status> = found.iter().map(|c| c.status).collect();
    assert_eq!(status, [Status::Pass, Status::Fail, Status::Pass], "{:?}", found[0].diag);
    let of = |i: usize| found[i].evidence.to_string();
    assert!(of(0).ends_with("each with a fair clock and a fair end)"), "{}", of(0));
    assert!(of(2).ends_with(", each with a fair end)"), "{}", of(2));
    let shown = found[1].diag.clone().unwrap().counterexample.unwrap();
    let calls = shown.calls.unwrap();
    assert!(calls.contains("begin("), "{calls}");
    assert!(!calls.contains("clock.advance("), "no time passes over what waits: {calls}");
}

/// Two that start each other again and again leave no moment for time to pass. The trace ends by its steps all the same,
/// and what comes after it is watched for so long and no longer.
#[test]
fn a_trace_without_a_moment_for_time_ends() {
    let text = "event ping(n: Int); event pong(n: Int); state heard: Int = 0; state late: Bool = false;
        rule go() = { ping.emit(1); }
        @on(ping) rule there(n: Int) = { heard = heard + 1; pong.emit(n); }
        @on(pong) rule back(n: Int) = { heard = heard + 1; ping.emit(n); }
        @on(every(1h)) rule tick() = { late = true; }
        law in_two_hours(t: Trace[go | tick]) = t.steps.all(s => s.event.is(go()) implies t.within(2h, it.late));";
    let config = Config { traces: 6, ..Config::default() };
    let found = all(text, config)[0].diag.clone().unwrap();
    assert_eq!(found.code, "F-BLOCKED", "{found:?}");
}

#[test]
fn the_verdict_does_not_hang_on_the_number_of_threads() {
    let of = |jobs| {
        let checks = all(SHOP, Config { jobs, digests: true, ..Config::default() });
        checks.iter().map(|c| (c.status, c.digest, format!("{:?}", c.diag))).collect::<Vec<_>>()
    };
    assert_eq!(of(1), of(8));
}
