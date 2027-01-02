//! The runtime every printed program shares, and the `cli` and `game` libraries' runtimes, compiled here against a
//! program written by hand: their own unit tests run, and what needs a whole program is asked of [`Counter`]. The
//! `raylib` runtime is not here: it links a C library.

#![allow(dead_code, missing_debug_implementations, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "../runtime/rt/mod.rs"]
mod rt;

#[path = "../../../../libs/cli/real/rust/mod.rs"]
mod cli;
#[path = "../../../../libs/game/real/rust/mod.rs"]
mod game;

mod libs {
    /// What the `game` library asks of a screen, with nothing behind it.
    pub mod screen {
        use crate::rt::app::App;
        use crate::rt::program::Program;

        pub struct Spec<'s> {
            pub variables: &'s str,
            pub title: &'s str,
            pub width: i32,
            pub height: i32,
            pub hidden: bool,
            pub fps: Option<i32>,
        }

        pub enum Window {}

        pub fn open<P: Program>(_: &App<P>, _: &Spec<'_>) -> Result<Window, String> {
            Err("no window here".into())
        }

        impl Drop for Window {
            fn drop(&mut self) {}
        }

        impl Window {
            pub fn capture<E>(&self, _: i32, _: i32, _: impl FnOnce() -> E) -> Result<(E, Picture), String> {
                match *self {}
            }

            pub fn closing(&self) -> bool {
                match *self {}
            }

            pub fn frame<E>(&self, _: impl FnOnce() -> E) -> E {
                match *self {}
            }
        }

        pub enum Picture {}

        impl Picture {
            pub fn export(&self, _: &std::path::Path) -> bool {
                match *self {}
            }

            pub fn bytes(&self) -> &[u8] {
                match *self {}
            }
        }
    }
}

use rt::draw::{Draw, Mentions, Seen, sights};
use rt::memo::Memo;
use rt::program::{Body, Check, Given, LawBody, LawDecl, Program, TestDecl, TraceOf, What};
use rt::runner::{Config, Shard, Verdict, run};
use rt::undo::{Log, atomic};
use rt::{Failure, Int, R, Show, budget, digest, fail, int, settle};
use std::cell::{Cell, RefCell};

/// One state, `n`; one rule, `add(k)`, which writes before it refuses to pass 10.
#[derive(Clone, Debug)]
struct Counter {
    world: World,
    log: Log<Int>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct World {
    n: Int,
}

impl Show for World {
    fn show(&self) -> String {
        format!("World(n: {})", self.n.show())
    }
}

impl Counter {
    fn set_n(&mut self, value: Int) {
        let old = std::mem::replace(&mut self.world.n, value);
        self.log.push(old);
    }
}

fn add(m: &mut Counter, k: Int) -> R<Int> {
    atomic(m, |m| {
        let n = int::add(m.world.n, k)?;
        m.set_n(n);
        if n > 10 { Err(fail("Full", vec![n.show()])) } else { Ok(n) }
    })
}

/// Adds both, or nothing.
fn add_two(m: &mut Counter, a: Int, b: Int) -> R<Int> {
    atomic(m, |m| {
        add(m, a)?;
        add(m, b)
    })
}

fn loops(_: &mut Counter) -> R<()> {
    loop {
        budget::turn()?;
    }
}

fn recurses(m: &mut Counter) -> R<()> {
    let _nested = budget::nested()?;
    m.set_n(1);
    recurses(m)?;
    Ok(())
}

fn adds(m: &mut Counter) -> R<()> {
    rt::expect_value(settle(add(m, 2))?, 2)
}

fn draw_adds(_: &mut Counter, draw: &mut Draw<'_, Counter>) -> R<Body<Counter>> {
    let k = draw.range(0, 9);
    Ok(Box::new(move |m| {
        digest::value("k", &k);
        rt::expect_value(settle(add(m, k))?, k)
    }))
}

/// `k` is drawn, and any other than 0 refutes a start other than 0. No call changes the world.
fn draw_law(_: &mut Counter, draw: &mut Draw<'_, Counter>) -> R<LawBody<Counter>> {
    let k = draw.rng.below(3);
    Ok(Box::new(move |_, t: TraceOf<Counter>, _| Ok(k == 0 || t.states.iter().all(|w| w.n == 0))))
}

/// The same, but for the `k` that refute a start it has no answer.
fn draw_stops(m: &mut Counter, draw: &mut Draw<'_, Counter>) -> R<LawBody<Counter>> {
    let law = draw_law(m, draw)?;
    Ok(Box::new(move |m, t, none| if law(m, t, none)? { Ok(true) } else { Err(fail("NotAStart", Vec::new())) }))
}

/// False of one trace that is drawn only as a prefix of another.
fn draw_not_seven(_: &mut Counter, _: &mut Draw<'_, Counter>) -> R<LawBody<Counter>> {
    Ok(Box::new(|_, t: TraceOf<Counter>, _| Ok(t.steps.len() != 7)))
}

/// Reaches a hole on a start other than 0, and is false after three steps from 0.
fn draw_hole_first(_: &mut Counter, _: &mut Draw<'_, Counter>) -> R<LawBody<Counter>> {
    Ok(Box::new(
        |_, t: TraceOf<Counter>, _| {
            if t.states.iter().any(|w| w.n != 0) { Err(rt::hole("later")) } else { Ok(t.steps.len() < 3) }
        },
    ))
}

const NOTHING: Mentions<Counter> = Mentions::NONE;

const fn law(
    name: &'static str,
    starts_under: &'static [usize],
    has_params: bool,
    draw: fn(&mut Counter, &mut Draw<'_, Counter>) -> R<LawBody<Counter>>,
) -> LawDecl<Counter> {
    LawDecl {
        name,
        given: &[],
        traced: &[0],
        start: &[0],
        whole_decides: false,
        ahead: false,
        starts_under,
        binds_stored: false,
        has_params,
        compares: None,
        planned: None,
        things: &[],
        mentions: NOTHING,
        draw,
    }
}

const fn test(name: &'static str, run: fn(&mut Counter) -> R<()>) -> TestDecl<Counter> {
    TestDecl { name, has_params: false, given: &[], run }
}

/// Puts the end of a test over the world that stands, and fails where an item before it set another `n`.
fn over(m: &mut Counter, end: &Counter) -> R<()> {
    if m.world.n != 0 && m.world.n != end.world.n {
        return Err(fail("Clash", Vec::new()));
    }
    m.set_n(end.world.n);
    Ok(())
}

fn at_two(m: &mut Counter) -> R<()> {
    rt::assert(m.world.n == 2)
}

const fn joined(name: &'static str, given: &'static [Given<Counter>]) -> TestDecl<Counter> {
    TestDecl { name, has_params: false, given, run: at_two }
}

static TESTS: &[TestDecl<Counter>] = &[
    test("m.loops", loops),
    test("m.recurses", recurses),
    test("m.adds", adds),
    joined("m.joins", &[Given::Join(2, over)]),
    joined("m.clashes", &[Given::State(|m| m.stand(World { n: 7 })), Given::Join(2, over)]),
];
static LAWS: &[LawDecl<Counter>] = &[
    law("m.law", &[0], true, draw_law),
    law("m.unassumed", &[], true, draw_law),
    law("m.stops", &[2], true, draw_stops),
    law("m.not_seven", &[], false, draw_not_seven),
    law("m.hole_first", &[], false, draw_hole_first),
];
static CHECKS: &[Check<Counter>] = &[
    Check { name: "m.loops", what: What::Test(0) },
    Check { name: "m.recurses", what: What::Test(1) },
    Check { name: "m.adds", what: What::Test(2) },
    Check { name: "m.property", what: What::Property { test: 2, mentions: NOTHING, draw: draw_adds } },
    Check { name: "m.law", what: What::Law(0) },
    Check { name: "m.unassumed", what: What::Law(1) },
    Check { name: "m.stops", what: What::Law(2) },
    Check { name: "m.not_seven", what: What::Law(3) },
    Check { name: "m.hole_first", what: What::Law(4) },
    Check { name: "m.joins", what: What::Test(3) },
    Check { name: "m.clashes", what: What::Test(4) },
];

impl Program for Counter {
    type World = World;
    type Event = Int;
    type Out = Int;
    type Typed = Vec<Int>;
    type Thing = ();
    type Undo = Int;

    fn start() -> R<Self> {
        Ok(Counter { world: World { n: 0 }, log: Log::default() })
    }
    fn world(&self) -> &World {
        &self.world
    }
    fn set_world(&mut self, world: World) {
        self.world = world;
    }
    fn undo_log(&mut self) -> &mut Log<Int> {
        &mut self.log
    }
    fn put_back(&mut self, undo: Int) -> R<()> {
        self.world.n = undo;
        Ok(())
    }
    fn digest_world(world: &World) {
        digest::value("m.n", &world.n);
    }
    fn tests() -> &'static [TestDecl<Self>] {
        TESTS
    }
    fn laws() -> &'static [LawDecl<Self>] {
        LAWS
    }
    fn checks() -> &'static [Check<Self>] {
        CHECKS
    }
    fn see_world(world: &World, seen: &mut Seen<Vec<Int>>) {
        seen.of.push(world.n);
        seen.ints.push(world.n);
    }
    fn see_event(k: &Int, seen: &mut Seen<Vec<Int>>) {
        seen.of.push(*k);
        seen.ints.push(*k);
    }
    fn random_world(&mut self, draw: &mut Draw<'_, Self>, _whole: bool) -> R<World> {
        Ok(World { n: draw.range(1, 5) })
    }
    /// A call that leaves the world as it is: a start is 0 unless it was drawn.
    fn random_event(&mut self, _: &mut Draw<'_, Self>, _: usize) -> R<Int> {
        Ok(0)
    }
    fn rule_of(_: &Int) -> usize {
        0
    }
    fn call(&mut self, event: &Int) -> R<Result<Int, Failure>> {
        settle(add(self, *event))
    }
}

fn fail_of(name: &'static str, n: Int) -> Failure {
    Failure::new(name, vec![n.show()])
}

fn verdicts(cfg: Config, part: Shard) -> Vec<(&'static str, Verdict)> {
    budget::with_stack(|| {
        let mut out = Vec::new();
        run::<Counter>(cfg, part, |name, verdict| out.push((name, verdict)));
        out
    })
}

fn verdict(name: &str) -> Verdict {
    let mut all = verdicts(Config::default(), Shard::ALL);
    let at = all.iter().position(|(n, _)| *n == name).expect("a check of that name");
    all.swap_remove(at).1
}

#[test]
fn a_program_that_does_not_end_stops() {
    for name in ["m.loops", "m.recurses"] {
        let Verdict::Fail(note) = verdict(name) else { panic!("{name} ended") };
        assert_eq!(note.code, "E-RUNTIME", "{name}: {}", note.message);
    }
    // Each check has a budget of its own: the ones before it spent theirs.
    assert!(matches!(verdict("m.adds"), Verdict::Pass { .. }));
}

#[test]
fn a_shard_runs_every_nth_check() {
    let names = |index, of| verdicts(Config::default(), Shard { index, of }).into_iter().map(|(n, _)| n);
    assert_eq!(names(0, 5).collect::<Vec<_>>(), ["m.loops", "m.unassumed", "m.clashes"]);
    assert_eq!(names(3, 5).collect::<Vec<_>>(), ["m.property", "m.hole_first"]);
    let whole = verdicts(Config::default(), Shard::ALL);
    let parts = verdicts(Config::default(), Shard { index: 2, of: whole.len() });
    assert_eq!(parts, [whole[2].clone()], "a check gives what it gives beside the others");
}

fn law_fails(name: &str) -> bool {
    match verdict(name) {
        Verdict::Pass { .. } => false,
        Verdict::Fail(note) => note.code == "F-LAW",
        Verdict::Blocked(note) => panic!("{name}: {note:?}"),
    }
}

#[test]
fn a_start_that_refutes_the_law_is_no_evidence_only_where_the_law_is_assumed() {
    assert!(!law_fails("m.law"));
    assert!(law_fails("m.unassumed"));
}

#[test]
fn a_law_without_an_answer_on_a_drawn_start_fails() {
    assert!(law_fails("m.stops"));
}

#[test]
fn a_law_is_asked_of_every_prefix() {
    assert!(law_fails("m.not_seven"));
}

#[test]
fn a_trace_that_refutes_the_law_outweighs_one_that_met_a_hole() {
    assert!(law_fails("m.hole_first"));
}

#[test]
fn a_digest_is_of_the_lines_in_order() {
    let of = |lines: &dyn Fn()| digest::record(digest::EMPTY, lines).1;
    assert_eq!(of(&|| {}), 0xcbf2_9ce4_8422_2325);
    assert_eq!(of(&|| digest::reply(&Ok(true))), 0x8c17_8da7_271c_b65d);
    assert_eq!(of(&|| digest::value("t", &"é😀".to_string())), 0xc324_6ce1_a0f6_3f07);
    let three = || {
        digest::value("n", &(2 as Int));
        digest::reply::<Int>(&Err(Failure::new("Missing", Vec::new())));
        digest::value("board.next_no", &(3 as Int));
    };
    assert_eq!(of(&three), 0xac78_1f2d_3272_f319);
    // `adds`: its one step, then its end world.
    let seen = || {
        digest::reply(&Ok(2 as Int));
        digest::value("m.n", &(2 as Int));
    };
    assert_eq!(verdict("m.adds"), Verdict::Pass { digest: of(&seen) });
}

#[test]
fn a_refused_step_leaves_what_was_there() {
    let mut m = Counter::start().expect("a start");
    m.set_n(3);
    assert!(settle(add(&mut m, 8)).expect("a refusal is no halt").is_err());
    assert_eq!(m.world.n, 3);
    // The first call held, inside a step that did not.
    assert!(settle(add_two(&mut m, 4, 5)).expect("a refusal is no halt").is_err());
    assert_eq!(m.world.n, 3);
    assert_eq!(settle(add_two(&mut m, 4, 1)).expect("no halt"), Ok(8));
    // A step that was refused and caught is undone alone.
    let caught = atomic(&mut m, |m| {
        add(m, 1)?;
        settle(add(m, 100)).map(|r| r.is_err())
    });
    assert!(caught.expect("no halt"));
    assert_eq!(m.world.n, 9);
}

#[test]
fn a_row_says_what_the_test_gives() {
    let code = |r: R<()>| r.map_err(|h| h.code());
    let refused = || Err(fail_of("Full", 11));
    assert_eq!(code(rt::row_value(Ok(2), 2)), Ok(()));
    assert_eq!(code(rt::row_value(Ok(2), 3)), Err("F-CASE"));
    assert_eq!(code(rt::row_value(refused(), 3)), Err("F-CASE"));
    assert_eq!(code(rt::row_fail(refused(), "Full", vec![(11 as Int).show()])), Ok(()));
    assert_eq!(code(rt::row_fail(refused(), "Full", vec![(12 as Int).show()])), Err("F-CASE"));
    assert_eq!(code(rt::row_fail(Ok(2), "Full", Vec::new())), Err("F-CASE"));
    // A step inside a test is red as the test is.
    assert_eq!(code(rt::expect_fail(Ok(2), "Full", Vec::new())), Err("F-TEST"));
    assert_eq!(code(rt::assert(false)), Err("F-TEST"));
}

#[test]
fn a_tuple_of_one_is_not_its_item() {
    let two: Int = 2;
    assert_eq!(((two,).show(), (two, true).show()), ("(2,)".to_string(), "(2, true)".to_string()));
}

#[test]
fn a_memo_computes_again_only_what_it_does_not_hold() {
    thread_local! {
        static KEPT: RefCell<Memo<(Int,), Int>> = const { RefCell::new(Memo::new(2)) };
    }
    let calls = Cell::new(0);
    let square = |n: Int| {
        rt::memo::kept(&KEPT, (n,), || {
            calls.set(calls.get() + 1);
            if n > 9 { Err(rt::fail("Big", vec![n.show()])) } else { Ok(n * n) }
        })
    };
    let computed = |n: Int| {
        let before = calls.get();
        let value = square(n).ok();
        (value, calls.get() - before)
    };
    assert_eq!(computed(3), (Some(9), 1));
    assert_eq!(computed(3), (Some(9), 0));
    assert_eq!(computed(4), (Some(16), 1));
    // The third one takes the place of the oldest.
    assert_eq!(computed(5), (Some(25), 1));
    assert_eq!((computed(4), computed(3)), ((Some(16), 0), (Some(9), 1)));
    // A failure is not kept.
    assert_eq!((computed(10), computed(10)), ((None, 1), (None, 1)));
}

thread_local! {
    static WALKS: Cell<u32> = const { Cell::new(0) };
}

const fn holds(consts: fn(&mut Counter, &mut Seen<Vec<Int>>) -> R<()>) -> Mentions<Counter> {
    Mentions { consts, ..Mentions::NONE }
}

fn walked(seen: &mut Seen<Vec<Int>>, n: Int) -> R<()> {
    WALKS.set(WALKS.get() + 1);
    seen.of.push(n);
    Ok(())
}

#[test]
fn the_constants_of_a_check_are_walked_once() {
    let (threes, fours) = (holds(|_, seen| walked(seen, 3)), holds(|_, seen| walked(seen, 4)));
    let mut m = Counter::start().expect("starts");
    let mut rng = rt::rng::Rng::new(1);
    for (mentions, n) in [(&threes, 3), (&fours, 4)] {
        WALKS.set(0);
        let mut again = || Draw::new(&mut rng, mentions, sights::<Counter>(|_| {})).again(&mut m, |of| &of[..]);
        let drawn: Vec<Int> = (0..200).filter_map(|_| again().expect("draws")).collect();
        assert!(drawn.len() > 10 && drawn.iter().all(|d| *d == n), "{drawn:?}");
        assert_eq!(WALKS.get(), 1);
    }
}

#[test]
fn a_test_behind_another_item_is_put_over_the_world_that_stands() {
    assert!(matches!(verdict("m.joins"), Verdict::Pass { .. }));
    let Verdict::Fail(note) = verdict("m.clashes") else { panic!("two items differ") };
    assert_eq!(note.code, "E-WORLD");
}
