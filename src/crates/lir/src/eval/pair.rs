//! The second run of a law over two traces (`README.md`, A law over two traces).

use super::machine::{Halted, Machine};
use super::owned;
use super::run::{Ctx, halt_diag};
use super::show::show;
use super::trace::{Choice, Next, TraceRun, drawing, next, random_event};
use super::value::{Event, Value};
use crate::program::Law;
use spec_lang_diag::{Diag, Severity};
use spec_lang_syntax::Span;
use spec_lang_world::beside::{Beside, places};
use spec_lang_world::{Rng, seed_for};
use std::collections::BTreeMap;
use std::rc::Rc;

/// The chance of two runs that are compared: a call draws from a row of its own, which is given by the call and by how
/// many like it came before. So what one caller is answered does not hang on what the others did.
#[derive(Clone, Debug)]
pub(super) struct Chances {
    /// Of the world of both.
    seed: u64,
    /// How often each choice was made, as text: a call as it is shown, any other by its order.
    made: BTreeMap<String, u64>,
    /// The number of each choice of either run, in the order they were made, those of the first run first. Its identities
    /// are counted from there.
    numbers: BTreeMap<(String, u64), u64>,
    /// The number of the first.
    from: u64,
}

/// How many identities one choice can make here.
const IDS: u64 = 1 << 20;

impl Chances {
    /// Of the runs that begin where `m` stands.
    pub(super) fn at(m: &mut Machine<'_>, seed: u64) -> Self {
        Chances { seed, made: BTreeMap::new(), numbers: BTreeMap::new(), from: m.ids() / IDS + 1 }
    }

    /// Of the run beside this one, which is over: what both do has one number.
    fn beside(self) -> Self {
        Chances { made: BTreeMap::new(), ..self }
    }

    /// `choice` in `m`. `false`: it is not possible there.
    pub(super) fn step<'l>(&mut self, m: &mut Machine<'l>, choice: &Choice<'l>, span: Span) -> Halted<'l, bool> {
        let call = if let Next::Call(event) = &choice.next { Some(event) } else { None };
        let what = call.map_or_else(|| choice.order.to_string(), |e| show(m.lir, &Value::Event(Rc::new(e.clone()))));
        let before = self.made.entry(what.clone()).or_default();
        let entropy = if call.is_some() { seed_for(self.seed, &what, *before) } else { choice.order };
        let next = self.from + self.numbers.len() as u64;
        let ids = *self.numbers.entry((what, *before)).or_insert(next) * IDS;
        *before += 1;
        m.chance_from(entropy, ids);
        let done = m.does(&choice.next, span)?;
        if m.ids() > ids + IDS {
            let what = format!("one call took more than {IDS} fresh ids, where two runs are compared");
            return Err(Diag::new(Severity::Error, "E-RUNTIME", what).into());
        }
        Ok(done)
    }
}

/// The run beside a first, and where the law is asked about both.
pub(super) struct Pair<'l> {
    pub(super) second: TraceRun<'l>,
    /// How many steps the two have at each place: at the start, then after each turn.
    pub(super) ends: Vec<[usize; 2]>,
    /// How many of these places come before the two part.
    pub(super) parted: usize,
}

/// The second run while it goes on.
struct Second<'l> {
    m: Machine<'l>,
    law: &'l Law,
    chances: Chances,
    stopped: Option<Diag>,
    ends: Vec<[usize; 2]>,
    parted: Option<usize>,
}

impl<'l> Second<'l> {
    /// The next turn: `first` is what the first run does in it, after which it has `done` steps, `second` what this one does.
    fn turn(&mut self, first: Option<&Choice<'l>>, done: usize, second: Option<Choice<'l>>) {
        if first != second.as_ref() {
            self.parted.get_or_insert(self.ends.len());
        }
        if let Some(choice) = &second {
            let (chances, span) = (&mut self.chances, self.law.info.span);
            let done = drawing(&mut self.m, &mut Rng::new(choice.order), |m| chances.step(m, choice, span));
            self.stopped = done.map_err(|h| halt_diag(h, self.m.lir)).err();
        }
        self.ends.push([done, self.m.steps_made()]);
    }
}

impl<'l> Pair<'l> {
    /// The run beside `first`, which had these `chances`, in `m`, a machine that stands where `first` began.
    pub(super) fn draw(
        ctx: &Ctx<'l>,
        rng: &mut Rng,
        law: &'l Law,
        first: &TraceRun<'l>,
        mut m: Machine<'l>,
        chances: Chances,
    ) -> Result<Self, Diag> {
        m.watches(law, ctx.cfg.kept);
        let mut run = Second { m, law, chances: chances.beside(), stopped: None, ends: vec![[0, 0]], parted: None };
        let mut done = 0;
        'run: for (at, place) in places(rng, first.choices.len()).into_iter().enumerate() {
            for _ in 0..place.own {
                let Some(next) = next(ctx, &mut run.m, rng, law, None)? else { continue };
                run.turn(None, done, Some(Choice { next, order: rng.next_u64() }));
                if run.stopped.is_some() {
                    break 'run;
                }
            }
            let Some((choice, steps)) = first.choices.get(at) else { break };
            let second = match place.then {
                Beside::Same => Some(choice.clone()),
                Beside::Without => None,
                Beside::Changed => changed(ctx, &mut run.m, rng, law, choice)?,
            };
            done = *steps;
            run.turn(Some(choice), done, second);
            if run.stopped.is_some() {
                break;
            }
        }
        let Second { mut m, stopped, ends, parted, .. } = run;
        let steps = m.around.traced.take().unwrap_or_default().log;
        let begun = TraceRun::from(first.start.clone(), first.begins);
        let second = TraceRun { lawful_start: first.lawful_start, steps, stopped, ..begun };
        Ok(Pair { second, parted: parted.unwrap_or(ends.len()), ends })
    }
}

/// `choice` with one of its arguments taken from another call of the rule, drawn in the world of `m`; `None` when it has
/// none.
fn changed<'l>(
    ctx: &Ctx<'l>,
    m: &mut Machine<'l>,
    rng: &mut Rng,
    law: &'l Law,
    choice: &Choice<'l>,
) -> Result<Option<Choice<'l>>, Diag> {
    let Next::Call(event) = &choice.next else { return Ok(None) };
    if event.args.is_empty() || owned::callable(ctx.lir, &[event.rule], &m.world).is_empty() {
        return Ok(None);
    }
    let mut other = random_event(ctx, m, rng, &[event.rule], &law.mentions, None)?;
    let at = usize::try_from(rng.below(event.args.len() as u64)).unwrap_or(0);
    let mut args = event.args.clone();
    args[at] = other.args.swap_remove(at);
    Ok(Some(Choice { next: Next::Call(Event { rule: event.rule, args }), order: choice.order }))
}
