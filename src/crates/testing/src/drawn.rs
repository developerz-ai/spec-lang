//! A check of many runs: a property, or a law. Each of its runs is a function of its number, so any thread that has time
//! can make the next one, whether the threads are there for this check alone ([`Drawn::run`]) or for all the checks of a
//! program ([`crate::pool`]).

use crate::counterexample::Ended;
use crate::report::Traces;
use crate::scenario::Ctx;
use crate::watched::Together;
use spec_lang_types::Checked;
use spec_lang_world::parallel::{Merged, RunResult, Search, Tally, spread};
use spec_lang_world::{Config, Weight};

/// What the runs of a check ask, and what they come to.
pub(crate) trait Question<'p>: Send + Sync {
    type Failure: Send;
    type Tally: Tally;

    /// How many runs there are at most.
    fn size(&self) -> u32;

    /// Makes `ctx`, which is new, ready for runs of this check.
    fn prepare(&self, ctx: &mut Ctx<'p>);

    /// Run number `i`.
    fn one(&self, ctx: &mut Ctx<'p>, i: u32) -> RunResult<Self::Failure, Self::Tally>;

    fn weigh(failure: &Self::Failure) -> Weight;

    /// How the check ends. A run that broke it is made again in `ctx`, where its values can live, and made smaller.
    fn end(&self, ctx: &mut Ctx<'p>, merged: Merged<Self::Failure, Self::Tally>, counted: &mut Traces) -> Ended;
}

/// The runs of one check, and how far they are.
pub(crate) struct Drawn<'p, Q: Question<'p>> {
    program: &'p Checked,
    config: Config,
    together: Together,
    asks: Q,
    search: Search<Q::Failure, Q::Tally>,
}

/// [`Drawn`], whatever it asks.
pub(crate) trait Many<'p>: Send + Sync {
    /// Makes the next run below `end` in `hand`, which is this thread's own for this check, or none yet. `None`: there is
    /// none left. `Some(true)`: it was the last that counts, so the check can end.
    fn serve(&self, hand: &mut Option<Ctx<'p>>, end: u32) -> Option<bool>;

    fn end(&self, ctx: &mut Ctx<'p>, counted: &mut Traces) -> Ended;
}

impl<'p, Q: Question<'p>> Drawn<'p, Q> {
    /// Of the check that `ctx` runs.
    pub(crate) fn of(ctx: &Ctx<'p>, asks: Q) -> Self {
        let search = Search::of(asks.size());
        Drawn { program: ctx.program, config: ctx.cfg, together: ctx.together(), asks, search }
    }

    /// All of it, on threads of its own.
    pub(crate) fn run(&self, ctx: &mut Ctx<'p>, counted: &mut Traces) -> Ended {
        spread(self.config.jobs.min(self.asks.size() as usize), || {
            let mut hand = None;
            while self.serve(&mut hand, u32::MAX).is_some() {}
        });
        self.end(ctx, counted)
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
        let ctx = hand.get_or_insert_with(|| {
            let mut ctx = Ctx::watching(self.program, self.config, &self.together);
            ctx.recalls();
            self.asks.prepare(&mut ctx);
            ctx
        });
        let gave = self.asks.one(ctx, i);
        // Whoever ends the check reads what all of its runs came to.
        ctx.watched.tell();
        Some(self.search.ends(i, gave, Q::weigh))
    }

    fn end(&self, ctx: &mut Ctx<'p>, counted: &mut Traces) -> Ended {
        self.asks.end(ctx, self.search.merged(), counted)
    }
}
