//! A run that came to a limit says nothing of the program: how it would have ended nobody knows. So it breaks no claim,
//! and no proof is wrong because of it.

#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_diag::Limit;
use spec_lang_prove::claim::Kind;
use spec_lang_prove::law;
use spec_lang_prove::run::{Level, Options, declarations, prove};
use spec_lang_types::Checked;
use spec_lang_world::stack::with_stack;

/// Calls that come to each limit whatever they are given, with a claim behind them that no run ever comes to, and without:
/// then nothing explains why the run stopped.
const PROGRAMS: [(Limit, &str); 5] = [
    (
        Limit::Steps,
        "state n: Int = 0;
        rule spin(k: Int) = { while true { n = n + 0; } }
        fn long(k: Int) -> Int = { var i = 0; while i >= 0 { i = i + 1; } return i; }
        @post(result > 5) fn after(k: Int) -> Int = long(k);",
    ),
    (
        Limit::Depth,
        "fn down(k: Int) -> Int = down(k - 1) + 1;
        @post(result > 5) fn after(k: Int) -> Int = down(k);",
    ),
    (
        Limit::Turns,
        "event ping(k: Int); state n: Int = 0;
        rule serve(k: Int) = { ping.emit(k); }
        @on(ping) rule back(k: Int) = { n = k; ping.emit(k); }
        law few(t: Trace[serve]) = t.states.all(w => w.n == w.n + 0);",
    ),
    (
        Limit::Size,
        "fn count(k: 0..=9) -> Int = (0..<20000000 + k).list.size;
        @post(result.size > 5) fn numbers(k: 0..=9) -> List[Int] = (0..<20000000 + k).list;
        @post(result.size > 5) fn parts(a: Money[USD], k: 0..=9) -> List[Money[USD]] = a.split(20000000 + k);
        type Tree = Leaf | Node(left: Tree, right: Tree);
        fn whole(t: Tree, n: Int) -> Tree = if n < 1 then t else whole(Node(t, t), 30);
        fn doubled(t: Text, n: Int) -> Text = if n <= 0 then t else doubled(\"{t}{t}\", n - 1);
        @post(result.size > 5) fn text(k: 0..=9) -> Text = doubled(\"abcdefgh\", 24 + k);",
    ),
    (
        Limit::Kept,
        "state all: Map[Int, Int]; event tick(n: Int);
        @on(tick) rule more(n: Int) = { all[n] = n; tick.emit(n + 1); }
        @on(every(1h)) rule hourly() = { tick.emit(0); }
        law fits(t: Trace[hourly]) = t.states.all(w => w.all.size >= 0 or w.all.size < 7);",
    ),
];

#[test]
fn no_limit_is_a_finding() {
    assert_eq!(PROGRAMS.map(|(limit, _)| limit), Limit::ALL, "one is missing");
    for (limit, text) in PROGRAMS {
        let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), text.into())]);
        let checked = Checked::typed(loaded.unwrap_or_else(|f| panic!("{text}\n{}", f.render()))).unwrap();
        let lir = spec_lang_lir::lower(&checked).unwrap();
        let prog = &checked.prog;
        with_stack(|| {
            let reports = prove(prog, &lir, &declarations(prog, &lir), Options::default()).unwrap();
            for r in &reports {
                assert_eq!(
                    (&r.audit.wrong, &r.unsound, &r.refused),
                    (&vec![], &vec![], &vec![]),
                    "{limit:?}: {}",
                    r.name
                );
                assert_eq!(r.count("refuted"), 0, "{limit:?}: {}", r.name);
            }
            for l in law::prove(prog, &lir, &law::laws(prog, &lir), &reports, Options::default()) {
                assert_eq!((&l.wrong, &l.refused, l.unsound), (&vec![], &vec![], false), "{limit:?}: {}", l.name);
                assert_ne!(l.standing.as_str(), "refuted", "{limit:?}: {}", l.name);
            }
        });
    }
}

/// A range that is too long for a list stops whoever makes one of it, on every side: there is a claim about that, and a
/// call that stops there breaks it.
#[test]
fn an_operation_that_would_make_too_much_breaks_its_claim() {
    let text = "pub fn numbers(k: 0..=9) -> List[Int] = (0..<20000000 + k).list;";
    let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), text.into())]);
    let checked = Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap();
    let lir = spec_lang_lir::lower(&checked).unwrap();
    let prog = &checked.prog;
    let reports = with_stack(|| prove(prog, &lir, &declarations(prog, &lir), Options::default()).unwrap());
    let room = reports[0].claims.iter().find(|c| c.kind == Kind::Room).unwrap();
    assert!(matches!(&room.level, Level::Refuted(by) if by.call == "numbers(0)"), "{:?}", room.level);
}
