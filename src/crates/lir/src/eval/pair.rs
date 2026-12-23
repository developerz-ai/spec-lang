//! The second run of a law over two traces (`README.md`, A law over two traces). In both nothing happens but calls: a law
//! in whose traces something happens by itself is refused when it is lowered.

use super::kernel::Traced;
use super::machine::Machine;
use super::run::{Ctx, halt_diag};
use super::show::show;
use super::trace::{TraceRun, random_event};
use super::value::{Event, Value};
use crate::program::Law;
use spec_lang_diag::Diag;
use spec_lang_world::beside::{Beside, places};
use spec_lang_world::{Rng, seed_for};
use std::collections::BTreeMap;
use std::rc::Rc;

/// The chance of two runs that are compared: a call draws from a row of its own, which is given by the call and by how
/// many like it came before. So what one caller is answered does not hang on what the others did.
#[derive(Debug, Default)]
pub(super) struct Chances {
    /// Of the world of both.
    seed: u64,
    /// How often each call was made, as text.
    made: BTreeMap<String, u64>,
}

impl Chances {
    pub(super) fn of(seed: u64) -> Self {
        Chances { seed, made: BTreeMap::new() }
    }

    /// Before `event` is called in `m`.
    pub(super) fn begin<'l>(&mut self, m: &mut Machine<'l>, event: &Event<'l>) {
        let call = show(m.lir, &Value::Event(Rc::new(event.clone())));
        let before = self.made.entry(call.clone()).or_default();
        m.words_from(seed_for(self.seed, &call, *before));
        *before += 1;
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
    chances: Chances,
    stopped: Option<Diag>,
    ends: Vec<[usize; 2]>,
    parted: Option<usize>,
}

impl<'l> Second<'l> {
    /// The next turn: `first` is what the first run does in it, after which it has `done` steps, `second` what this one does.
    fn turn(&mut self, first: Option<&Event<'l>>, done: usize, second: Option<Event<'l>>) {
        if first != second.as_ref() {
            self.parted.get_or_insert(self.ends.len());
        }
        if let Some(event) = &second {
            self.chances.begin(&mut self.m, event);
            self.stopped = self.m.happens(event).err().map(|h| halt_diag(h, self.m.lir));
        }
        let steps = self.m.around.traced.as_ref().map_or(0, |t| t.log.len());
        self.ends.push([done, steps]);
    }
}

impl<'l> Pair<'l> {
    /// The run beside `first` in `m`, a machine that stands where `first` began. `seed` is that of its world.
    pub(super) fn draw(
        ctx: &Ctx<'l>,
        rng: &mut Rng,
        law: &'l Law,
        first: &TraceRun<'l>,
        mut m: Machine<'l>,
        seed: u64,
    ) -> Result<Self, Diag> {
        m.around.traced = Some(Traced::default());
        let mut run = Second { m, chances: Chances::of(seed), stopped: None, ends: vec![[0, 0]], parted: None };
        'run: for (at, place) in places(rng, first.steps.len()).into_iter().enumerate() {
            for _ in 0..place.own {
                let own = random_event(ctx, &mut run.m, rng, &law.traced, &law.mentions)?;
                // The order in which what a call causes would come.
                rng.next_u64();
                run.turn(None, at, Some(own));
                if run.stopped.is_some() {
                    break 'run;
                }
            }
            let Some(step) = first.steps.get(at) else { break };
            let second = match place.then {
                Beside::Same => Some((*step.event).clone()),
                Beside::Without => None,
                Beside::Changed => changed(ctx, &mut run.m, rng, law, &step.event)?,
            };
            run.turn(Some(&step.event), at + 1, second);
            if run.stopped.is_some() {
                break;
            }
        }
        let Second { mut m, stopped, ends, parted, .. } = run;
        let steps = m.around.traced.take().unwrap_or_default().log;
        let second = TraceRun { lawful_start: first.lawful_start, start: first.start.clone(), steps, stopped };
        Ok(Pair { second, parted: parted.unwrap_or(ends.len()), ends })
    }
}

/// `event` with one of its arguments taken from another call of the rule, drawn in the world of `m`; `None` when it has
/// none.
fn changed<'l>(
    ctx: &Ctx<'l>,
    m: &mut Machine<'l>,
    rng: &mut Rng,
    law: &'l Law,
    event: &Event<'l>,
) -> Result<Option<Event<'l>>, Diag> {
    if event.args.is_empty() {
        return Ok(None);
    }
    let mut other = random_event(ctx, m, rng, &[event.rule], &law.mentions)?;
    let at = usize::try_from(rng.below(event.args.len() as u64)).unwrap_or(0);
    let mut args = event.args.clone();
    args[at] = other.args.swap_remove(at);
    Ok(Some(Event { rule: event.rule, args }))
}
