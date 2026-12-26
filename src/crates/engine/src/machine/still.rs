//! Timers that find nothing to do. `@on(every(1h))` rings a thousand times in six weeks, and in most of those hours no
//! hold has ended and no order is late: the rule looks at the same states and comes to the same end.
//!
//! Nobody can tell that such a ring is not run. The rule asks for nothing but the time ([`Program::asks_only_the_time`]),
//! and it has changed nothing when it last rang. The states are those of then. And each time that it read the clock was
//! to compare it, as in `it.until <= now()` or `now() - placed >= 48h`: so it is known when that comparison goes another
//! way, and before that time it does not. What the ring takes, in steps and in depth, is spent as if it were run; where
//! there is too little left, and for whoever is told of every step, it is.

use super::clock::Timed;
use crate::error::Halted;
use crate::interp::Interp;
use crate::interp::recall::{Paid, are_same};
use crate::value::Value;
use crate::world::World;
use spec_lang_ir::{Expr, Program, RuleId, RuleKind};
use spec_lang_world::List;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// How many times of rings are kept.
const MOST: usize = 8192;
/// Nobody looks at a clock beyond this: what is added to such a time stays far inside of 128 bits.
const FAR: i128 = 1 << 100;

/// A timer, by its rule and its place there, and the time after which it rings.
type After = (RuleId, u32, i128);

/// The timers of a program, and when each rings next: for all runs of one thread.
#[derive(Debug, Default)]
pub(crate) struct Rings<'p> {
    /// In the order of the source. In no cell: whoever holds an interpreter may take its program for one that lives shorter.
    pub(super) all: Vec<Timed<'p>>,
    /// The rules of timers that ask for nothing but the time.
    simple: OnceCell<BTreeSet<RuleId>>,
    next: RefCell<BTreeMap<After, (i128, Paid)>>,
    /// How often a rule was to run, and did.
    #[cfg(test)]
    rang: std::cell::Cell<[u32; 2]>,
}

impl<'p> Rings<'p> {
    pub(crate) fn of(p: &'p Program) -> Self {
        Rings { all: p.timers(), ..Rings::default() }
    }

    fn is_simple(&self, p: &Program, rule: RuleId) -> bool {
        let is_simple = |r: &RuleId| p.rule(*r).kind == RuleKind::Rule && p.asks_only_the_time(*r);
        let find = || self.all.iter().map(|(r, ..)| *r).filter(is_simple).collect();
        self.simple.get_or_init(find).contains(&rule)
    }
}

/// How a rule reads the clock while it runs.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Readings {
    /// How often it did so and nobody knows what hangs on it.
    open: u32,
    /// The first time at which one of its comparisons with the clock goes another way.
    until: i128,
}

/// A ring that found nothing to do.
#[derive(Clone, Debug)]
pub(crate) struct Still {
    /// What the rule could look at. Nothing is under way in it: a world that is held is copied when it changes.
    of: World,
    /// It finds nothing from then on and before `until`.
    from: i128,
    until: i128,
    paid: Paid,
}

impl<'p> Interp<'p> {
    /// The time that `find` gives, which hangs on its key alone: the check refuses a timer whose `fn` or arguments read a
    /// state or anything else outside (`check/src/closed.rs`).
    pub(super) fn next_ring(&mut self, key: After, find: impl FnOnce(&mut Self) -> Halted<i128>) -> Halted<i128> {
        if !self.may_leave_out() || self.is_at_the_holes() {
            return find(self);
        }
        let rings = self.rings.clone();
        if let Some((at, paid)) = rings.next.borrow().get(&key)
            && self.pays_again(paid)
        {
            return Ok(*at);
        }
        let (at, paid) = self.metered(find)?;
        let mut next = rings.next.borrow_mut();
        if next.len() < MOST {
            next.insert(key, (at, paid));
        }
        Ok(at)
    }

    /// Whether the rule of a timer that rings now finds nothing to do, as when it last rang. Then the ring is over.
    pub(super) fn is_still(&mut self, rule: RuleId) -> bool {
        #[cfg(test)]
        self.rings.counts([1, 0]);
        let Some(still) = self.machine.still.get(&rule) else { return false };
        let is_now = (still.from..still.until).contains(&self.world.now) && looks_the_same(&still.of, &self.world);
        let paid = still.paid.clone();
        let is_over = is_now && self.is_undisturbed() && self.pays_again(&paid);
        if is_over {
            (self.machine.bound, self.machine.unowed) = (None, false);
            self.machine.left.clear();
        }
        is_over
    }

    /// `ring` runs the rule of a timer; whether it found nothing to do is known from here on.
    pub(super) fn rings(&mut self, rule: RuleId, ring: impl FnOnce(&mut Self) -> Halted<()>) -> Halted<()> {
        #[cfg(test)]
        self.rings.counts([0, 1]);
        if !self.is_undisturbed() || !self.rings.is_simple(self.prog, rule) {
            return ring(self);
        }
        self.machine.still.remove(&rule);
        let (before, refused) = (self.world.clone(), self.machine.refused.len());
        self.machine.readings = Some(Readings { open: 0, until: FAR });
        let rang = self.metered(ring);
        let readings = self.machine.readings.take();
        let ((), paid) = rang?;
        let changed_nothing = looks_the_same(&before, &self.world)
            && Rc::ptr_eq(&before.flight, &self.world.flight)
            && before.written.is_same(&self.world.written)
            && self.machine.refused.len() == refused;
        if let Some(Readings { open: 0, until }) = readings.filter(|_| changed_nothing) {
            let from = before.now;
            let of = World { flight: Rc::default(), written: List::default(), ..before };
            self.machine.still.insert(rule, Still { of, from, until, paid });
        }
        Ok(())
    }

    /// Whether nobody hears of a ring that is not run, and nothing comes between its steps.
    fn is_undisturbed(&self) -> bool {
        let is_heard = !self.may_leave_out() || self.is_at_the_holes();
        !is_heard && self.machine.preempt.is_none() && self.machine.faults.conflict == 0
    }

    /// Whether somebody stands at the holes of the program: what a hole gives may be another each time that a run comes to
    /// it, and that it came there is counted. Where nobody does, a run ends at a hole.
    fn is_at_the_holes(&self) -> bool {
        self.fills.is_some() || self.watch.as_ref().is_some_and(|w| w.at_hole.is_some())
    }

    /// The clock was read.
    pub(super) fn reads_the_clock(&mut self) {
        self.machine.readings.iter_mut().for_each(|r| r.open += 1);
    }

    /// How many readings are open, while somebody counts them.
    pub(crate) fn open_readings(&self) -> Option<u32> {
        self.machine.readings.map(|r| r.open)
    }

    /// Two values were compared, and `open` readings were open before that. The one that has come since is no more, where
    /// it is known when the comparison goes another way.
    pub(crate) fn compares_with_the_clock(
        &mut self,
        (l, left): (&Expr, &Value),
        (r, right): (&Expr, &Value),
        open: u32,
    ) {
        let (now, Some(readings)) = (self.world.now, &mut self.machine.readings) else { return };
        let (Value::Time(a), Value::Time(b)) = (left, right) else { return };
        if readings.open != open + 1 || [*a, *b, now].iter().any(|t| !(-FAR..FAR).contains(t)) {
            return;
        }
        // Whether the left one gets larger beside the right one as time passes.
        let is_growing = match (self.prog.moves_with_the_clock(l), self.prog.moves_with_the_clock(r)) {
            (Some(forward), None) => forward,
            (None, Some(forward)) => !forward,
            _ => return,
        };
        let ahead = if is_growing { b - a } else { a - b };
        readings.open = open;
        // They are equal at one time: before it, at it and after it the answer may be another.
        match ahead {
            ..0 => {}
            0 => readings.until = readings.until.min(now + 1),
            _ => readings.until = readings.until.min(now + ahead),
        }
    }
}

/// Whether a rule that asks for nothing but the time finds the same in both, as far as a look tells.
fn looks_the_same(a: &World, b: &World) -> bool {
    Rc::ptr_eq(&a.live, &b.live) && Rc::ptr_eq(&a.devices, &b.devices) && are_same(&a.states, &b.states)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::policy::{Policy, Timers};
    use crate::watch::{Meter, Watch, place};
    use spec_lang_ir::visit::walk_expr;
    use spec_lang_ir::{ExprKind, load_sources};
    use spec_lang_types::Checked;

    /// The rule writes down when `asks` has another answer than before; now and then another one moves what it asks about.
    fn program(asks: &str) -> Checked {
        let text = format!(
            "const LATE: Time = 4s + 1s;
            state open: Time = 9s; state shut: Time = 50s; state seen: List[Time] = []; state last: Bool = false;
            fn soon(at: Time) -> Bool = at >= open + LATE;
            @on(every(3s)) rule look() = {{
              let answer = {asks};
              if answer != last {{ last = answer; seen.push(now()); }}
            }}
            @on(every(90s)) rule move() = {{ if last {{ open = open + 100s; }} else {{ shut = shut + 83s; }} }}"
        );
        let loaded = load_sources(vec![("m".into(), "m.slg".into(), text)]);
        Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap()
    }

    /// What the timer waits for, and whether it is known how long it waits.
    const ASKED: [(&str, bool); 20] = [
        ("open <= now()", true),
        ("now() < shut", true),
        ("shut >= now()", true),
        ("now() - open >= 5s", true),
        ("shut - now() < 3s", true),
        ("now() == open", true),
        ("now() != open", true),
        ("open + LATE <= now()", true),
        ("LATE + now() > shut - 1s", true),
        ("now() - open >= LATE and now() < shut", true),
        ("not (now() <= shut) or open > 1h", true),
        ("[open, shut].any(it <= now())", true),
        ("shut < open", true),
        ("clock.now > shut", true),
        ("soon(now())", false),
        ("(now() - open).div(1s, floor) > 4", false),
        ("open < now() < shut", false),
        ("[open, now()].size == 3", false),
        ("now() - open > now() - shut + 1h", false),
        ("now() * 2 < open", false),
    ];

    impl Rings<'_> {
        pub(super) fn counts(&self, [due, ran]: [u32; 2]) {
            let [was_due, had_run] = self.rang.get();
            self.rang.set([was_due + due, had_run + ran]);
        }
    }

    fn start(p: &Checked, all: bool, steps: u64) -> Interp<'_> {
        let mut it = Interp::new(p).unwrap().at_most(steps);
        it.watch = Some(Rc::new(Watch::of(all, Meter::default())));
        it.machine.log = Some(Vec::new());
        it.machine.policy = Policy { ties: true, most_due: Some(100), timers: Timers::All, ..Policy::default() };
        it
    }

    const ENOUGH: u64 = 10_000_000;

    /// Everything that somebody could see of the run, after each of some advances.
    fn seen(it: &mut Interp<'_>) -> Vec<String> {
        let by = [1, 2, 30, 61, 4, 500, 7, 300].map(|s| s * 1_000_000_000);
        let after = by.map(|by| {
            let ended = it.advance(by).map_err(|h| format!("{h:?}"));
            let steps = it.machine.log.replace(Vec::new());
            let flight = &it.world.flight;
            let time = (it.world.now, &flight.timers, flight.commits);
            format!("{ended:?} {:?} {time:?} {steps:?} {:?} {}", it.world, it.machine.ties, it.steps_left())
        });
        after.into()
    }

    /// Whoever is told of every step has every ring run.
    #[test]
    fn nobody_can_tell_that_a_ring_was_not_run() {
        for (asks, is_known) in ASKED {
            let p = program(asks);
            let (mut all, mut few) = (start(&p, true, ENOUGH), start(&p, false, ENOUGH));
            for (at, (few, all)) in seen(&mut few).iter().zip(seen(&mut all)).enumerate() {
                assert_eq!(*few, all, "{asks}, advance {at}");
            }
            let ([due, ran_all], [due_too, ran]) = (all.rings.rang.get(), few.rings.rang.get());
            assert_eq!([due, due], [ran_all, due_too], "{asks}");
            assert_eq!(ran * 3 < due, is_known, "{asks}: {ran} of {due} rings");
        }
    }

    #[test]
    fn where_everything_is_run_every_ring_is() {
        let p = program("open <= now()");
        let mut it = start(&p, false, ENOUGH);
        it.runs_all = true;
        seen(&mut it);
        let [due, ran] = it.rings.rang.get();
        assert!(due > 0 && ran == due, "{ran} of {due} rings");
    }

    /// Each answer of a hole is for one ring, and each ring that comes to it is told.
    #[test]
    fn every_ring_comes_to_a_hole() {
        let text = "state n: Int = 0; @on(every(3s)) rule look() = { if ?due { n = n + 1; } }";
        let p = Checked::typed(load_sources(vec![("m".into(), "m.slg".into(), text.into())]).unwrap()).unwrap();
        let mut holes = Vec::new();
        walk_expr(&p.prog, p.prog.rule(RuleId(0)).body.expr().unwrap(), &mut |e| {
            holes.extend(matches!(e.kind, ExprKind::Hole { .. }).then(|| place(e.span)));
        });
        let watch = Rc::new(Watch::at_hole(holes[0], Meter::default(), 100));
        watch.answers((0..10).map(|i| Value::Bool(i == 6)).collect());
        let mut it = start(&p, false, ENOUGH);
        it.watch = Some(watch.clone());
        it.advance(30_000_000_000).unwrap();
        assert_eq!((watch.reached().len(), &it.world.states[0]), (10, &Value::Int(1)));
    }

    /// Wherever the steps end, and however little depth is left.
    #[test]
    fn a_run_ends_where_it_would_with_every_ring() {
        let p = program("now() - open >= LATE");
        let took = {
            let mut it = start(&p, true, ENOUGH);
            seen(&mut it);
            ENOUGH - it.steps_left()
        };
        let ends = |all: bool, steps: u64, depth: Option<u32>| {
            let mut it = start(&p, all, steps);
            it.depth_left = depth.unwrap_or(it.depth_left);
            seen(&mut it)
        };
        for steps in (0..=took + 1).step_by(101) {
            assert_eq!(ends(false, steps, None), ends(true, steps, None), "{steps} of {took} steps");
        }
        for depth in 0..16 {
            assert_eq!(ends(false, took, Some(depth)), ends(true, took, Some(depth)), "a depth of {depth}");
        }
    }
}
