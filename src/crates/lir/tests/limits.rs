//! Whoever stops a run for a limit says which in the value, in the engine and in the evaluator: nobody has to know the words.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_diag::Limit;
use spec_lang_ir::load_sources;
use spec_lang_lir::{eval, lower};
use spec_lang_testing::{Config, run_all};
use spec_lang_types::Checked;

/// Programs that come to each limit: all their checks do.
const PROGRAMS: [(Limit, &str); 5] = [
    (Limit::Steps, "rule spin() = { while true { } } test spins = { spin(); }"),
    (
        Limit::Depth,
        "fn down(n: Int) -> Int = down(n + 1) + 1;
        test deep = { assert down(1) == 1; }",
    ),
    (
        Limit::Turns,
        "event ping(); rule serve() = { ping.emit(); } @on(ping) rule back() = { ping.emit(); }
        test turns = { serve(); }",
    ),
    (
        Limit::Size,
        "fn doubled(t: Text, n: Int) -> Text = if n == 0 then t else doubled(\"{t}{t}\", n - 1);
        test text = { assert doubled(\"abcdefgh\", 24) == \"\"; }
        test range = { assert (0..<20000000).list.size == 1; }
        fn shares(whole: Money[USD]) -> List[Money[USD]] = whole.split(20000000);
        test split = { assert shares(5USD).size == 1; }",
    ),
    (
        Limit::Kept,
        "state all: Map[Int, Int]; event tick(n: Int);
        @on(tick) rule more(n: Int) = { all[n] = n; tick.emit(n + 1); }
        @on(every(1h)) rule hourly() = { tick.emit(0); }
        law fits(t: Trace[hourly]) = t.states.all(w => w.all.size < 1000000);",
    ),
];

#[test]
fn each_limit_is_said_by_both() {
    let cfg = Config { traces: 1, steps: 3, prefix: 0, jobs: 1, kept: 1 << 20, ..Config::default() };
    assert_eq!(PROGRAMS.map(|(limit, _)| limit), Limit::ALL, "one is missing");
    for (limit, src) in PROGRAMS {
        let p =
            load_sources(vec![("m".into(), "m.slg".into(), src.into())]).unwrap_or_else(|e| panic!("{}", e.render()));
        let program = Checked::typed(p).unwrap_or_else(|e| panic!("{e:?}"));
        for c in run_all(&program, cfg).checks {
            let d = c.diag.unwrap_or_else(|| panic!("{} passed", c.name));
            assert_eq!(d.limit, Some(limit), "the engine, {}: {}", c.name, d.message);
        }
        for c in eval::run_all(&lower(&program).unwrap(), cfg) {
            let d = c.diag.unwrap_or_else(|| panic!("{} passed", c.name));
            assert_eq!(d.limit, Some(limit), "the evaluator, {}: {}", c.name, d.message);
        }
    }
}
