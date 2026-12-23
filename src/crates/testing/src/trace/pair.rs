//! Two runs that begin in one world: the second is the first with a few of its choices left out, changed, or others added
//! between them. Two traces drawn apart from each other hardly ever look alike to anybody, and what a law over two of
//! them asks begins with that.

use super::{Choice, Moves, Next, TraceRun, lead, next, random_event, traced};
use crate::owned;
use crate::scenario::Ctx;
use spec_lang_diag::Diag;
use spec_lang_engine::{Event, Interp, Trace, World};
use spec_lang_world::Rng;
use std::rc::Rc;

/// How often the second run goes its own way, at most.
const EDITS: u64 = 4;

/// What happens next: the same in both runs, one thing in each, or something in one of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turn {
    pub first: Option<Choice>,
    pub second: Option<Choice>,
}

impl Turn {
    pub(crate) fn both(c: Choice) -> Self {
        Turn { first: Some(c.clone()), second: Some(c) }
    }

    /// Whether the two runs do not part here.
    pub(crate) fn is_same(&self) -> bool {
        self.first == self.second
    }
}

/// Two executed traces, turn by turn.
#[derive(Clone, Debug)]
pub(crate) struct Pair {
    pub(crate) first: TraceRun,
    pub(crate) second: TraceRun,
    turns: Vec<Turn>,
    /// How far each had come after each turn.
    ends: Vec<[Reached; 2]>,
}

/// How far a run has come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Reached {
    pub(crate) steps: usize,
    pub(crate) choices: usize,
}

impl Reached {
    fn of(run: &TraceRun) -> Reached {
        Reached { steps: run.steps.len(), choices: run.after.choices.len() }
    }
}

/// How the second run differs from the first at one of its choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edit {
    /// It does not make it.
    Drop,
    /// It makes it with another argument.
    Change,
    /// It makes another before it.
    Add,
}

/// Where the second run goes its own way among `n` choices, in their order: one to [`EDITS`] times. Behind the last there
/// is nothing to leave out.
fn edits(rng: &mut Rng, n: usize) -> Vec<(usize, Edit)> {
    let mut edits: Vec<(usize, Edit)> = (0..=rng.below(EDITS))
        .map(|_| {
            let at = usize::try_from(rng.below(n as u64 + 1)).unwrap_or(n);
            let how = [Edit::Drop, Edit::Drop, Edit::Change, Edit::Add][rng.below(4) as usize];
            (at, if at == n { Edit::Add } else { how })
        })
        .collect();
    edits.sort_by_key(|(at, _)| *at);
    edits
}

impl Pair {
    /// Two runs that stand in one world, and the interpreter the second goes on in.
    fn beside<'p>(ctx: &Ctx<'p>, moves: &Moves, first: TraceRun) -> Result<(Pair, Interp<'p>), Diag> {
        let mut it = traced(ctx, moves, &None, first.seed)?;
        it.world = first.worlds.first().cloned().unwrap_or_default();
        let mut second = TraceRun { start: first.start.clone(), seed: first.seed, ..TraceRun::default() };
        second.starts(&mut it, moves);
        Ok((Pair { first, second, turns: Vec::new(), ends: Vec::new() }, it))
    }

    /// `first` and a run beside it that differs in a few choices.
    pub(crate) fn draw(ctx: &Ctx<'_>, moves: &Moves, first: TraceRun, rng: &mut Rng) -> Result<Pair, Diag> {
        let (mut pair, mut it) = Pair::beside(ctx, moves, first)?;
        let after = pair.first.after.clone();
        let choices: Vec<(&Choice, usize)> = after.choices.iter().zip(after.made.iter().copied()).collect();
        let edits = edits(rng, choices.len());
        let mut done = Reached::default();
        for at in 0..=choices.len() {
            let here = || edits.iter().filter(|(i, _)| *i == at).map(|(_, edit)| *edit);
            for _ in here().filter(|edit| *edit == Edit::Add) {
                let Some(next) = next(ctx, &mut it, rng, moves)? else { continue };
                let alone = Choice { next, order: rng.next_u64() };
                pair.turn(ctx, &mut it, Turn { first: None, second: Some(alone) }, done);
            }
            let Some((choice, steps)) = choices.get(at).copied() else { break };
            let second = if here().any(|edit| edit == Edit::Drop) {
                None
            } else if here().any(|edit| edit == Edit::Change) {
                changed(ctx, &mut it, rng, choice)?
            } else {
                Some(choice.clone())
            };
            done = Reached { steps, choices: at + 1 };
            pair.turn(ctx, &mut it, Turn { first: Some(choice.clone()), second }, done);
            if pair.second.stopped.is_some() {
                break;
            }
        }
        Ok(pair)
    }

    /// These turns from the same start: what [`super::replay`] is for one run.
    pub(crate) fn replay(
        ctx: &Ctx<'_>,
        moves: &Moves,
        start: &Option<World>,
        seed: u64,
        prefix: &[Choice],
        turns: &[Turn],
    ) -> Result<Pair, Diag> {
        let (first, mut it) = lead(ctx, moves, start, seed, None, prefix)?;
        let (mut pair, mut beside) = Pair::beside(ctx, moves, first)?;
        for turn in turns {
            if let Some(c) = &turn.first {
                pair.first.step(ctx, &mut it, c.clone())?;
            }
            let done = Reached::of(&pair.first);
            pair.turn(ctx, &mut beside, turn.clone(), done);
            if let Some(d) = pair.second.stopped {
                return Err(d);
            }
        }
        Ok(pair)
    }

    /// The second run takes its part of `turn`, after which the first has come as far as `done`. Once it has stopped it
    /// goes no further.
    fn turn(&mut self, ctx: &Ctx<'_>, it: &mut Interp<'_>, turn: Turn, done: Reached) {
        if self.second.stopped.is_some() {
            return;
        }
        if let Some(c) = &turn.second {
            self.second.stopped = self.second.step(ctx, it, c.clone()).err();
        }
        self.turns.push(turn);
        self.ends.push([done, Reached::of(&self.second)]);
    }

    pub(crate) fn turns(&self) -> &[Turn] {
        &self.turns
    }

    /// How far each had come after each turn, the start first.
    pub(crate) fn ends(&self) -> impl Iterator<Item = [Reached; 2]> {
        std::iter::once(<[Reached; 2]>::default()).chain(self.ends.iter().copied())
    }

    /// How many turns there are before the first that is not the same in both.
    pub(crate) fn parted(&self) -> usize {
        self.turns.iter().position(|t| !t.is_same()).unwrap_or(self.turns.len())
    }

    pub(crate) fn traces(&self) -> [Trace; 2] {
        [self.first.trace(), self.second.trace()]
    }

    /// The first `n` turns.
    pub(crate) fn cut(mut self, n: usize) -> Self {
        let [first, second] = self.ends().nth(n).unwrap_or_default();
        self.turns.truncate(n);
        self.ends.truncate(n);
        Pair { first: self.first.cut(first.steps), second: self.second.cut(second.steps), ..self }
    }
}

/// `choice` with one of its arguments taken from another call of the rule, drawn in the world of `it`; `None` when it has
/// none.
fn changed(ctx: &Ctx<'_>, it: &mut Interp<'_>, rng: &mut Rng, choice: &Choice) -> Result<Option<Choice>, Diag> {
    let Some((event, rule)) = choice.call().and_then(|e| Some((e, e.rule()?))) else { return Ok(None) };
    if event.args.is_empty() {
        return Ok(None);
    }
    if owned::callable(ctx.prog, &[rule], &it.world).is_empty() {
        return Ok(None);
    }
    let other = random_event(ctx, it, rng, &[rule])?;
    let at = usize::try_from(rng.below(event.args.len() as u64)).unwrap_or(0);
    let mut args = event.args.clone();
    args[at] = other.args[at].clone();
    Ok(Some(Choice { next: Next::Call(Rc::new(Event { source: event.source, args })), order: choice.order }))
}
