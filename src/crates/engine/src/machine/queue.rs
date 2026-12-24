//! Events, and what waits to run: a listener or a task starts after the rule that asked for it committed (card, How it
//! runs).

use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::interp::{Interp, Outcome};
use crate::value::{Event, Value};
use crate::world::{Cause, Item, RunKey, RunState};
use spec_lang_diag::{Diag, Severity};
use spec_lang_ir::{Args, EventId, RuleId, RuleKind};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;
use std::rc::Rc;

/// What may follow one call before the engine takes it for a circle.
const MOST: u32 = 100_000;

/// Something that may run now.
enum Ready {
    /// By its place in the queue.
    Item(usize),
    Run(RunKey),
}

impl Interp<'_> {
    /// `placed.emit(order)`: its listeners run once this rule has committed. The queue is a part of the world, so a rule
    /// that fails takes back what it asked for.
    pub(crate) fn emit(&mut self, env: &mut Env, event: EventId, args: &Args, _span: Span) -> Halted<Value> {
        let e = self.prog.event(event);
        let given = self.eval_args(env, args)?;
        let args = Rc::new(self.bind(&e.info, &e.params, given)?.values());
        if e.listeners.is_empty() {
            return Ok(Value::Unit);
        }
        let flight = Rc::make_mut(&mut self.world.flight);
        let commit = flight.commits;
        let to =
            |l: &spec_lang_ir::Listener| Item { commit, to: l.rule, args: args.clone(), cause: Cause::Event(event) };
        flight.queue.extend(e.listeners.iter().map(to));
        Ok(Value::Unit)
    }

    /// What may run now: the first of each lane, in the order they were asked for, then the runs that do not sleep.
    fn ready(&self) -> Vec<Ready> {
        let mut lanes = BTreeSet::new();
        let queue = self.world.flight.queue.iter().enumerate();
        let first = queue.filter(|(_, item)| lanes.insert(item.lane())).map(|(i, _)| Ready::Item(i));
        first.chain(self.awake().into_iter().map(Ready::Run)).collect()
    }

    /// How many things may run now.
    pub fn waiting(&self) -> usize {
        let flight = &self.world.flight;
        // Asked after every ring of a timer, and mostly there is nothing at all.
        if flight.queue.is_empty() && flight.runs.is_empty() { 0 } else { self.ready().len() }
    }

    /// How much has begun and not ended: every delivery that waits, and every run.
    pub(super) fn under_way(&self) -> usize {
        let flight = &self.world.flight;
        flight.queue.len() + flight.runs.values().filter(|r| matches!(r.state, RunState::Live)).count()
    }

    /// How many deliveries that were made may come once more.
    pub fn repeatable(&self) -> usize {
        self.world.flight.again.len()
    }

    /// Run the `n`-th thing that waits. `false`: there are not that many.
    pub fn run_ready(&mut self, n: usize) -> Halted<bool> {
        let at = match self.ready().into_iter().nth(n) {
            None => return Ok(false),
            Some(Ready::Run(key)) => return self.turn(&key).map(|()| true),
            Some(Ready::Item(at)) => at,
        };
        let flight = Rc::make_mut(&mut self.world.flight);
        let item = flight.queue.remove(at);
        // What a lane has delivered never comes again after its next one.
        flight.again.retain(|i| i.lane() != item.lane());
        if self.machine.policy.again && matches!(item.cause, Cause::Event(_)) {
            flight.again.push(item.clone());
        }
        self.deliver(&item)?;
        Ok(true)
    }

    /// Make the `n`-th delivery that may come once more. `false`: there are not that many.
    pub fn run_again(&mut self, n: usize) -> Halted<bool> {
        if n >= self.repeatable() {
            return Ok(false);
        }
        let item = Rc::make_mut(&mut self.world.flight).again.remove(n);
        self.deliver(&item)?;
        Ok(true)
    }

    /// The listener's own commit; of a task, its start. When it refuses, the delivery was made all the same.
    fn deliver(&mut self, item: &Item) -> Halted<()> {
        let args = self.args_of(item);
        self.call_by_itself(item.to, args)
    }

    /// A call that nobody waits for: a refusal is remembered, for a test that fails to tell.
    pub(super) fn call_by_itself(&mut self, r: RuleId, args: Vec<Option<Value>>) -> Halted<()> {
        let event = Event::call(r, args.iter().map_while(Option::clone).collect());
        let gave = match self.prog.rule(r).kind {
            RuleKind::Rule => self.outcome_of(r, args),
            RuleKind::Task => self.begun(r, args),
        };
        match gave {
            Ok(Outcome::Ok(_)) => {}
            Ok(Outcome::Refused(f)) => self.machine.refused.push((event, f)),
            Err(h) => return Err(self.while_running(h, &event)),
        }
        Ok(())
    }

    /// What the listener's parameters are, `None` where it takes its default.
    fn args_of(&self, item: &Item) -> Vec<Option<Value>> {
        let given = |i: Option<u32>| i.and_then(|i| item.args.get(i as usize).cloned());
        match &item.cause {
            Cause::Event(e) => {
                let of = self.prog.event(*e).listeners.iter().find(|l| l.rule == item.to);
                of.iter().flat_map(|l| &l.args).map(|i| given(*i)).collect()
            }
            Cause::Exhausted(which) => which.iter().map(|i| given(*i)).collect(),
        }
    }

    /// Run everything that waits, and what that causes, until nothing does. Time does not move.
    pub(crate) fn settle(&mut self) -> Halted<()> {
        for _ in 0..MOST {
            let n = u32::try_from(self.waiting()).unwrap_or(u32::MAX);
            if n == 0 {
                return Ok(());
            }
            let which = self.machine.picks.pick(n);
            self.run_ready(which as usize)?;
        }
        let what = format!("{MOST} deliveries followed one call: an event that causes itself?");
        Err(Diag::new(Severity::Error, "E-RUNTIME", what).into())
    }

    /// `h` with a note of what ran.
    pub(super) fn while_running(&self, h: Halt, event: &Event) -> Halt {
        let note =
            |d: Box<Diag>| Box::new(d.with_note(format!("while running {}", crate::display::call(self.prog, event))));
        match h {
            Halt::Fatal(d) => Halt::Fatal(note(d)),
            Halt::Check(d) => Halt::Check(note(d)),
            Halt::Blocked(d) => Halt::Blocked(note(d)),
            h => h,
        }
    }
}
