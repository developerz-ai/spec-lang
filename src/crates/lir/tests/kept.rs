//! A trace whose steps hold too much ends, in the engine and in the evaluator after the same step and with the same words.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_check::check;
use spec_lang_diag::Diag;
use spec_lang_ir::load_sources;
use spec_lang_lir::eval;
use spec_lang_testing::{Config, Evidence, Traces, run_all};

const SOME: Config = Config {
    seed: 0,
    runs: 1,
    traces: 2,
    steps: 3,
    prefix: 0,
    reached_only: false,
    verdict_only: false,
    jobs: 1,
    closures_after: Some(12),
    // Enough for some hundred steps: nobody has to run into the real limit to see what is said there.
    kept: 16 << 20,
    digests: false,
};

/// What both say of the only law: the message, and what helps.
fn said(src: &str, cfg: Config) -> (String, String) {
    let p = load_sources(vec![("m".into(), "m.slg".into(), src.into())]).unwrap_or_else(|e| panic!("{}", e.render()));
    let program = check(p).unwrap_or_else(|f| panic!("{:?}", f.errors));
    let engine = run_all(&program, cfg).checks.remove(0).diag.expect("the engine says why");
    let checks = eval::run_all(&spec_lang_lir::lower(&program).unwrap(), cfg);
    let evaluator = checks.into_iter().next().unwrap().diag.expect("the evaluator says why");
    assert_eq!((engine.code, &engine.message), (evaluator.code, &evaluator.message), "{src}");
    assert_eq!(engine.code, "E-RUNTIME", "{}", engine.message);
    assert!(engine.span.is_some() && evaluator.span.is_some(), "neither says where");
    assert_eq!(engine.notes[0], evaluator.notes[0], "{src}");
    (engine.message, engine.notes[0].clone())
}

/// `.. again: 3041 steps follow ..`: how many steps there were, and the sentence without that number and that of the entries.
fn counted(says: &str) -> (usize, String) {
    let (before, _) = says.split_once(" steps follow").unwrap_or_else(|| panic!("{says}"));
    let steps = before.rsplit(' ').next().unwrap().parse().unwrap();
    let said = says.split(' ').map(|w| if w.parse::<u64>().is_ok_and(|n| n > 100) { "N" } else { w });
    (steps, said.collect::<Vec<_>>().join(" "))
}

const HOURLY: &str = "@on(every(1h)) rule hourly() = { tick.emit(0); }";

/// Each delivery adds an entry to a map, and every step keeps the map as it was.
#[test]
fn a_chain_that_fills_a_map_is_named_with_the_map() {
    let src = format!(
        "state all: Map[Int, Int]; event tick(n: Int); {HOURLY}
        @on(tick) rule more(n: Int) = {{ all[n] = n; tick.emit(n + 1); }}
        law fits(t: Trace[hourly]) = t.states.all(w => w.all.size < 1000000);"
    );
    let (says, helps) = said(&src, SOME);
    let what = "`m.more` starts again and again: N steps follow `m.hourly()`, and what one call or turn of the clock causes \
                holds more than 16 MB, most of it what was written to `m.all`, now N entries";
    let (steps, says) = counted(&says);
    assert_eq!(says, what);
    assert_eq!(helps, "end the chain by a condition, or bound the number that it begins with");
    assert!((200..1000).contains(&steps), "{steps}");
}

/// Two that start each other, and nothing grows: it is the steps themselves.
#[test]
fn a_chain_that_only_goes_on_is_named_too() {
    let src = format!(
        "state heard: Int = 0; event tick(n: Int); event tock(n: Int); {HOURLY}
        @on(tick) rule there(n: Int) = {{ heard = n; tock.emit(n + 1); }}
        @on(tock) rule back(n: Int) = {{ tick.emit(n + 1); }}
        law fits(t: Trace[hourly]) = t.states.all(w => w.heard < 1000000);"
    );
    let (says, _) = said(&src, SOME);
    let (_, says) = counted(&says);
    assert!(
        says.starts_with("`m.back` and `m.there` start each other again and again: N steps follow `m.hourly()`, and "),
        "{says}"
    );
}

/// The world remembers each run of a task and each call with a key, and both sides count them.
#[test]
fn what_runs_with_a_key_is_counted_alike() {
    let task = "@idempotent(n) task there(n: Int) = { back.start(n + 1); }
        @idempotent(n) task back(n: Int) = { there.start(n + 1); }
        @on(every(1h)) rule hourly() = { there.start(0); }";
    let bare = task.replace("@idempotent(n)", "@assume(\"again and again\")");
    let rule = format!(
        "event tick(n: Int); {HOURLY} @on(tick) @idempotent(n) rule more(n: Int) = {{ heard = n; tick.emit(n + 1); }}"
    );
    let mut fits = Vec::new();
    for of in [task, &bare, &rule] {
        let src =
            format!("state heard: Int = 0; {of} law fits(t: Trace[hourly]) = t.states.all(w => w.heard < 1000000);");
        fits.push(counted(&said(&src, SOME).0).0);
    }
    assert!(fits.iter().all(|n| (600..800).contains(n)), "{fits:?}");
}

/// What is remembered may be the very value that is there, or an equal one: the number of the steps does not hang on that,
/// nor on how many threads there are.
#[test]
fn the_steps_that_fit_hang_on_the_program_alone() {
    let src = format!(
        "state all: Map[Int, Int]; state same: List[Int]; state other: List[Int]; event tick(n: Int); {HOURLY}
        fn upto(n: Int) -> List[Int] = (0..<n).map(it * 2);
        @on(tick) rule more(n: Int) = {{ all[n] = n; same = upto(100); other = upto(100 + n mod 2); tick.emit(n + 1); }}
        law fits(t: Trace[hourly]) = t.states.all(w => w.all.size < 1000000);"
    );
    // Enough for the map to be more than the steps themselves.
    let some = Config { kept: 24 << 20, ..SOME };
    let known = said(&src, some);
    assert!(known.0.contains("`m.all`"), "{}", known.0);
    assert_eq!(known, said(&src, Config { closures_after: None, ..some }));
    assert_eq!(known, said(&src, Config { jobs: 8, traces: 16, ..some }));
}

/// A record of two that are one in memory, and that one of two more, has more parts than anybody comes to the end of. It is
/// found out while they are counted, whichever way it comes into a step.
#[test]
fn a_value_without_an_end_is_one_step_too_many() {
    let types = (1..=60).map(|i| format!("type R{i}(a: R{0}, b: R{0});\n", i - 1)).collect::<String>();
    let made = (1..=60).map(|i| format!("let x{i} = R{i}(x{0}, b: x{0}); ", i - 1)).collect::<String>();
    let ends = "what one call or turn of the clock causes holds more than 16 MB";
    let replies = "bound what the calls and their replies hold";
    for (rules, by, more, helps) in [
        ("rule gives(k: 0..=9) -> R60 = { n = n + 1; BIG return x60; }", "gives(", "", replies),
        (
            "state held: Option[R60] = none; rule gives(k: 0..=9) = { BIG held = Some(x60); }",
            "gives(",
            ", most of it what was written to `m.held`, now ",
            "take out of the state what is over, or bound what one call puts in",
        ),
        (
            "event told(of: R60); rule gives(k: 0..=9) = { BIG told.emit(x60); } @on(told) rule takes(of: R60) = { n = n + 1; }",
            "gives(",
            "",
            replies,
        ),
    ] {
        let rules = rules.replace("BIG", &format!("let x0 = R0(k); {made}"));
        let src = format!(
            "state n: Int = 0; type R0(n: Int); {types}{rules} law fits(t: Trace[gives]) = t.states.all(w => w.n < 1000000);"
        );
        // A world that is drawn would have such a value in full.
        let (says, helped) = said(&src, Config { reached_only: true, ..SOME });
        assert!(says.contains(by) && says.contains(&format!("{ends}{more}")), "{says}");
        assert_eq!(helped, helps, "{says}");
    }
}

/// A finite program with long traces: a timer of a second beside a time of days. None goes on for ever, and none is red for
/// its length.
#[test]
fn a_trace_that_is_long_enough_ends_at_the_same_step() {
    let src = "state beats: Int = 0; state last: Time = 0s;
        @on(every(1s)) rule beat() = { beats = beats + 1; }
        rule touch() = { last = now(); }
        rule forget() = { if now() - last > 30d { beats = 0; } }
        law fits(t: Trace[beat | touch]) = t.states.all(w => w.beats < 100000);";
    let p = load_sources(vec![("m".into(), "m.slg".into(), src.into())]).unwrap_or_else(|e| panic!("{}", e.render()));
    let program = check(p).unwrap_or_else(|f| panic!("{:?}", f.errors));
    let cfg = Config { traces: 4, steps: 400, digests: true, ..SOME };
    let engine = run_all(&program, cfg).checks.remove(0);
    let evaluator = eval::run_all(&spec_lang_lir::lower(&program).unwrap(), cfg).remove(0);
    assert!(engine.diag.is_none() && evaluator.diag.is_none(), "{:?} {:?}", engine.diag, evaluator.diag);
    assert!(engine.digest.is_some() && engine.digest == evaluator.digest);
    let Evidence::Traces(Traces { steps, .. }) = engine.evidence else { panic!("{:?}", engine.evidence) };
    // The last choice may be a hundred beats.
    assert!((2_000..2_100).contains(&steps), "{steps}");
}

/// `BEATS` machines, one of which beats every ten seconds; whoever asks is served within `SERVED`.
const SERVED: &str = "state seen: Map[1..=BEATS, Int]; state wanted: Bool = false; state served: Bool = false;
    @on(every(10s)) rule beat() = { let n = now().div(10s, floor) mod BEATS + 1; seen[n] = (seen[n] else 0) + 1; }
    @on(every(SERVED)) rule serve() = { if wanted { served = true; } }
    rule want() = { wanted = true; }
    law is_served(t: Trace[want | beat | serve]) =
      t.steps.all(s => s.event.is(want()) implies t.within(6h, it.served));";

/// Somebody asks in one of them.
const FEW: Config = Config { traces: 8, ..SOME };

/// The only law in both, on a few short traces.
fn both(src: &str, cfg: Config) -> [Option<Diag>; 2] {
    let p = load_sources(vec![("m".into(), "m.slg".into(), src.into())]).unwrap_or_else(|e| panic!("{}", e.render()));
    let program = check(p).unwrap_or_else(|f| panic!("{:?}", f.errors));
    let engine = run_all(&program, cfg).checks.remove(0);
    let evaluator = eval::run_all(&spec_lang_lir::lower(&program).unwrap(), cfg).remove(0);
    assert_eq!(engine.digest, evaluator.digest, "{src}");
    [engine.diag, evaluator.diag]
}

/// What comes after the last step is one thing that falls due after the other, and no single one holds much: here all of them
/// hold more than one may.
#[test]
fn each_thing_that_falls_due_after_a_trace_counts_by_itself() {
    let cfg = Config { digests: true, ..FEW };
    let src = SERVED.replace("BEATS", "30").replace("SERVED", "5h");
    assert!(both(&src, cfg).iter().all(Option::is_none), "{:?}", both(&src, cfg));
}

/// All of it together is watched up to a limit of its own. A law that has its answer by then has one, and the other is open:
/// it is not false, and the program does nothing without an end.
#[test]
fn what_comes_after_a_trace_is_watched_until_it_holds_too_much() {
    let large = SERVED.replace("BEATS", "400");
    let soon = large.replace("SERVED", "30min");
    assert!(both(&soon, FEW).iter().all(Option::is_none), "{:?}", both(&soon, FEW));
    let [Some(engine), Some(evaluator)] = both(&large.replace("SERVED", "5h"), FEW) else { panic!("it is answered") };
    assert_eq!((engine.code, &engine.message), ("F-BLOCKED", &evaluator.message));
    assert_eq!(evaluator.code, "F-BLOCKED");
    assert!(engine.notes[0].starts_with("what came after it holds more than 32 MB"), "{:?}", engine.notes);
    assert!(engine.notes[1].contains("`--jobs 4`"), "{:?}", engine.notes);
    assert_eq!(engine.notes[..2], evaluator.notes[..2]);
}
