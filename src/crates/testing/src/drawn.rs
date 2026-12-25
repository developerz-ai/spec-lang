//! A check of many runs: a property, or a law. Each of its runs is a function of its number, so any thread that has time
//! can make the next one, whether the threads are there for this check alone ([`Drawn::run`]) or for all the checks of a
//! program ([`crate::pool`]).

use crate::counterexample::{Ended, Says};
use crate::report::Traces;
use crate::scenario::Ctx;
use crate::watched::Together;
use spec_lang_engine::watch::Came;
use spec_lang_types::Checked;
use spec_lang_world::parallel::{Merged, RunResult, Search, Tally, decide, spread};
use spec_lang_world::{Config, Weight};
use std::ops::Range;

/// How often there are as many runs again, as long as a rule was called in vain (`crates/lir/README.md`, Going on).
const ROUNDS: u32 = 4;

/// What the runs of a check ask, and what they come to.
pub(crate) trait Question<'p>: Send + Sync {
    type Failure: Send;
    type Tally: Tally;

    /// How many runs there are at most.
    fn size(&self) -> u32;

    /// Whether those numbered `more` are to be made too, for the runs so far asked nothing of some rule: every call of it
    /// was refused. Then the tally says so.
    fn goes_on(&self, _: &mut Self::Tally, _more: Range<u32>) -> bool {
        false
    }

    /// Makes `ctx`, which is new, ready for runs of this check.
    fn prepare(&self, ctx: &mut Ctx<'p>);

    /// Run number `i`.
    fn one(&self, ctx: &mut Ctx<'p>, i: u32) -> RunResult<Self::Failure, Self::Tally>;

    fn weigh(failure: &Self::Failure) -> Weight;

    /// How the check ends. A run that broke it is made again in `ctx`, where its values can live, and made smaller; where
    /// that takes long, `says` hears of it before.
    fn end(
        &self,
        ctx: &mut Ctx<'p>,
        merged: Merged<Self::Failure, Self::Tally>,
        counted: &mut Traces,
        says: Says<'_>,
    ) -> Ended;
}

/// What a run counted, and what it came to. Both are put together by the number of the run: of a check that is red, what
/// other threads began after the run that broke it is no part of it.
#[derive(Default)]
struct Gave<T> {
    counted: T,
    came: Came,
}

impl<T: Tally> Tally for Gave<T> {
    fn add(&mut self, later: Self) {
        self.counted.add(later.counted);
        self.came.add(later.came);
    }
}

/// The runs of one check, and how far they are.
pub(crate) struct Drawn<'p, Q: Question<'p>> {
    program: &'p Checked,
    config: Config,
    growth: u32,
    together: Together,
    asks: Q,
    search: Search<Q::Failure, Gave<Q::Tally>>,
}

/// [`Drawn`], whatever it asks.
pub(crate) trait Many<'p>: Send + Sync {
    /// Makes the next run below `end` in `hand`, which is this thread's own for this check, or none yet. `None`: there is
    /// none left. `Some(true)`: it was the last that counts, so the check can end.
    fn serve(&self, hand: &mut Option<Ctx<'p>>, end: u32) -> Option<bool>;

    fn end(&self, ctx: &mut Ctx<'p>, counted: &mut Traces, says: Says<'_>) -> Ended;
}

impl<'p, Q: Question<'p>> Drawn<'p, Q> {
    /// Of the check that `ctx` runs.
    pub(crate) fn of(ctx: &Ctx<'p>, asks: Q) -> Self {
        let search = Search::of(asks.size());
        Drawn { program: ctx.program, config: ctx.cfg, growth: ctx.growth, together: ctx.together(), asks, search }
    }

    /// A context for one more thread that makes runs of this check.
    fn hand(&self) -> Ctx<'p> {
        let mut ctx = Ctx::watching(self.program, self.config, &self.together);
        ctx.growth = self.growth;
        ctx.recalls();
        self.asks.prepare(&mut ctx);
        ctx
    }

    /// Run number `i`.
    fn one(&self, ctx: &mut Ctx<'p>, i: u32) -> RunResult<Q::Failure, Gave<Q::Tally>> {
        let RunResult { tally: counted, failure, record } = self.asks.one(ctx, i);
        RunResult { tally: Gave { counted, came: ctx.watched.by.take() }, failure, record }
    }

    /// What the runs gave, and those that follow where they asked nothing. The digest has none of these. Whoever ends the
    /// check reads what they came to.
    fn merged(&self) -> Merged<Q::Failure, Q::Tally> {
        let (mut merged, traces) = (self.search.merged(), self.config.traces);
        for round in 0..ROUNDS {
            let from = self.asks.size().saturating_add(traces.saturating_mul(round));
            if merged.first.is_some()
                || !self.asks.goes_on(&mut merged.tally.counted, from..from.saturating_add(traces))
            {
                break;
            }
            let one = |ctx: &mut Ctx<'p>, i| self.one(ctx, from + i);
            let more = decide(traces, self.config.jobs, Q::weigh, || self.hand(), one);
            merged.tally.add(more.tally);
            merged.first = more.first.map(|(i, failure)| (from + i, failure));
        }
        let Merged { first, tally: Gave { counted, came }, digest } = merged;
        self.together.add(came);
        Merged { first, tally: counted, digest }
    }

    /// All of it, on threads of its own.
    pub(crate) fn run(&self, ctx: &mut Ctx<'p>, counted: &mut Traces) -> Ended {
        spread(self.config.jobs.min(self.asks.size() as usize), || {
            let mut hand = None;
            while self.serve(&mut hand, u32::MAX).is_some() {}
        });
        self.end(ctx, counted, &mut |_| {})
    }
}

impl<'p, Q: Question<'p>> Many<'p> for Drawn<'p, Q> {
    fn serve(&self, hand: &mut Option<Ctx<'p>>, end: u32) -> Option<bool> {
        let Some(i) = self.search.take(end) else {
            // Nobody asks for this check again.
            if end == u32::MAX {
                *hand = None;
            }
            return None;
        };
        let gave = self.one(hand.get_or_insert_with(|| self.hand()), i);
        Some(self.search.ends(i, gave, Q::weigh))
    }

    fn end(&self, ctx: &mut Ctx<'p>, counted: &mut Traces, says: Says<'_>) -> Ended {
        self.asks.end(ctx, self.merged(), counted, says)
    }
}
