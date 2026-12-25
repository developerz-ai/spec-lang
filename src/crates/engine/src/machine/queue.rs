//! Events, and what waits to run: a listener or a task starts after the rule that asked for it committed (card, How it
//! runs).

use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::interp::{Interp, Outcome};
use crate::value::{Event, Value};
use crate::world::{Cause, Item, RunKey};
use spec_lang_diag::Diag;
use spec_lang_ir::{Args, EventId, RuleId, RuleKind};
use spec_lang_syntax::Span;
use std::rc::Rc;

/// Something that may run now.
pub(super) enum Ready {
    /// The first of this lane of the queue, and who it is for.
    Item(usize, RuleId),
    Run(RunKey),
}

impl Ready {
    /// Whose turn it is.
    pub(super) fn rule(&self) -> RuleId {
        match self {
            Ready::Item(_, rule) => *rule,
            Ready::Run(run) => run.task,
        }
    }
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
        for l in &e.listeners {
            flight.queue.push(Item { commit, to: l.rule, args: args.clone(), cause: Cause::Event(event) });
        }
        Ok(Value::Unit)
    }

    /// The `n`-th of what may run now: the first of each lane, in the order they were asked for, then the runs that do not
    /// sleep, by their number.
    pub(super) fn ready(&self, n: usize) -> Option<Ready> {
        let flight = &self.world.flight;
        match n.checked_sub(flight.queue.lanes()) {
            None => flight.queue.first_of(n).map(|item| Ready::Item(n, item.to)),
            Some(n) => flight.runs.nth_awake(n).cloned().map(Ready::Run),
        }
    }

    /// How many things may run now.
    pub fn waiting(&self) -> usize {
        self.world.flight.queue.lanes() + self.world.flight.runs.awake()
    }

    /// How much has begun and not ended: every delivery that waits, and every run.
    pub(super) fn under_way(&self) -> usize {
        self.world.flight.queue.len() + self.world.flight.runs.live()
    }

    /// How many deliveries that were made may come once more.
    pub fn repeatable(&self) -> usize {
        self.world.flight.again.len()
    }

    /// Run the `n`-th thing that waits. `false`: there are not that many.
    pub fn run_ready(&mut self, n: usize) -> Halted<bool> {
        let lane = match self.ready(n) {
            None => return Ok(false),
            Some(Ready::Run(key)) => return self.turn(&key).map(|()| true),
            Some(Ready::Item(lane, _)) => lane,
        };
        let flight = Rc::make_mut(&mut self.world.flight);
        let Some(item) = flight.queue.take(lane) else { return Ok(false) };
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
