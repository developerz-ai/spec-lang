//! What the runtime asks of a printed program: its machine, its checks as data, and the draws that depend on its types.
//! `crate::machine::Machine` implements it; the runner, the manifest and every library's runtime take any `P: Program`,
//! so none of them names a program and each can be tested against a small one written by hand.

use super::close::Close;
use super::draw::{Draw, Mentions, Seen};
use super::law::{Executed, Laws, Runs, random_event, step};
use super::rng::Rng;
use super::runner::Note;
use super::trace::{Tail, Trace};
use super::undo::Log;
use super::{Failure, Int, R, Show};
use std::fmt::Debug;

/// One run of a program: the world and the handlers' state, with what a refused step puts back.
pub trait Program: Clone + Debug + 'static {
    /// Every state's value at one moment.
    type World: Clone + Debug + Ord + Show;
    /// A call of a rule with its arguments, as a trace records it.
    type Event: Clone + Debug + Ord + Show;
    /// What a rule gives, one variant per result type.
    type Out: Clone + Debug + Ord + Show;
    /// The values of each type of which one may be drawn again (`draw.rs`).
    type Typed: Clone + Debug + Default + 'static;
    /// What the rules are about: a value of a type by which a state is kept and that a traced rule takes (`close.rs`).
    type Thing: Clone + Debug + PartialEq;
    /// How many sets of labels a place may have: 1 where nothing has one, else 4 (`draw.rs`).
    const SETS: usize = 1;
    /// Whether it has a device (`registers`).
    const DEVICES: bool = false;
    /// What puts one write back, one variant per way the program writes (`undo.rs`).
    type Undo: Clone + Debug;

    /// The machine at the initial world: every state's initial value, checked against its type.
    fn start() -> R<Self>;
    fn world(&self) -> &Self::World;
    /// Replaces the world between two steps: a `@given` one, a drawn one, one read from a store.
    fn set_world(&mut self, world: Self::World);
    fn undo_log(&mut self) -> &mut Log<Self::Undo>;
    /// Puts one write back. The writes after it are back already, so the place it was made in is there.
    fn put_back(&mut self, undo: Self::Undo) -> R<()>;
    /// The digest's lines of a world: each state by its qualified name (`digest.rs`).
    fn digest_world(world: &Self::World);

    /// Every test, by number.
    fn tests() -> &'static [TestDecl<Self>];
    /// Every law over traces, by number.
    fn laws() -> &'static [LawDecl<Self>];
    /// Every check, in the order `spec-lang test` runs them.
    fn checks() -> &'static [Check<Self>];

    /// Shows every value a world holds, a state after the other.
    fn see_world(world: &Self::World, seen: &mut Seen<Self::Typed>);
    /// Shows every value the arguments of a call hold.
    fn see_event(event: &Self::Event, seen: &mut Seen<Self::Typed>);
    /// A world drawn from the states' declared types, state by state.
    fn random_world(&mut self, draw: &mut Draw<'_, Self>, whole: bool) -> R<Self::World>;
    /// A call of rule number `rule` with arguments drawn from its parameters' types.
    fn random_event(&mut self, draw: &mut Draw<'_, Self>, rule: usize) -> R<Self::Event>;
    /// The things of this kind that key a state of the world, a state after the other.
    fn things(_world: &Self::World, _kind: usize) -> Vec<Self::Thing> {
        Vec::new()
    }
    /// What the devices have changed by the time of a drawn call: of each register that can be read, every other time, any
    /// word.
    fn registers(&mut self, _draw: &mut Draw<'_, Self>) -> R<()> {
        Ok(())
    }
    /// Whether there is a call of rule number `rule` here: one that hands on owned values wants as many.
    fn may_call(&self, _rule: usize) -> bool {
        true
    }
    /// The number of the rule that a call is of.
    fn rule_of(event: &Self::Event) -> usize;
    /// The call as one step from outside: its value or its refusal.
    fn call(&mut self, event: &Self::Event) -> R<Result<Self::Out, Failure>>;
    /// Makes a call that a trace drew; `None` where nobody may make it (`contract.rs`).
    fn drawn<T>(&mut self, event: Self::Event, call: impl FnOnce(&mut Self, Self::Event) -> R<T>) -> R<Option<T>> {
        call(self, event).map(Some)
    }

    // A program in which something waits does these another way (`world.rs`, `choice.rs`).

    /// The nanoseconds since the world began.
    fn clock(&self) -> Int {
        0
    }
    /// A run of a check begins; or a trace, in a world of the seed `trace`.
    fn prepare(&mut self, _seed: u64, _trace: Option<u64>) {}
    /// Goes on from the end of another run.
    fn go_on(&mut self, from: &Self) {
        self.set_world(from.world().clone());
    }
    /// The handlers are as they were at the `end` of another run, and what was still to go wrong is; not those that a
    /// `@given` names a pretend for, `own`. False where something was told here too and says otherwise. `began`: the
    /// beginning of every run.
    fn take_over(&mut self, _end: &Self, _began: &Self, _own: &[usize]) -> bool {
        true
    }
    /// A drawn world is where a trace starts.
    fn stand(&mut self, world: Self::World) -> R<()> {
        self.set_world(world);
        Ok(())
    }
    /// One of the calls that lead to where a trace starts. A refused one leaves the world as it was.
    fn lead(&mut self, _rng: &mut Rng, event: Self::Event) -> R<()> {
        self.drawn(event, |m, event| m.call(&event)).map(|_| ())
    }
    /// The trace of this law starts here.
    fn start_trace(&mut self, _law: usize) -> R<()> {
        Ok(())
    }
    /// A task that has a run under way here, which no trace of this law could go on with.
    fn stray(&self, _law: usize) -> Option<&'static str> {
        None
    }
    /// What comes after the last of its steps, of which there are so many.
    fn ahead(&mut self, _law: usize, _steps: usize) -> R<Tail<Self::World>> {
        Ok(Tail { rest: true, ..Tail::default() })
    }
    /// What happens next in it, a `close` one or any other; false when nothing can.
    fn next(
        &mut self,
        rng: &mut Rng,
        law: usize,
        close: Option<&mut Close<Self>>,
        run: &mut Executed<Self>,
    ) -> Result<bool, Note> {
        let decl = &Self::laws()[law];
        let rules = Close::rules(close.as_deref(), decl);
        let Some(event) = random_event(self, rng, &decl.mentions, &rules, close)? else { return Ok(false) };
        step(self, event, run)?;
        Ok(true)
    }
}

/// The trace of a program's rules.
pub type TraceOf<P> = Trace<<P as Program>::Event, <P as Program>::Out, <P as Program>::World>;

/// A test's steps with its arguments bound, run on its `@given` world.
pub type Body<P> = Box<dyn FnOnce(&mut P) -> R<()>>;
/// A law's body with its other parameters drawn: called with a trace, and with its start alone; and with the trace
/// beside it, an empty one where the law compares no two.
pub type LawBody<P> = Box<dyn Fn(&mut P, TraceOf<P>, TraceOf<P>) -> R<bool>>;

/// Two runs that begin where a machine stands, of a law by its number, the first of them close or not, of so many choices,
/// in a world of that seed (`pair.rs`).
pub type Compares<P> = fn(P, &mut Rng, usize, Option<Close<P>>, u32, u64) -> Result<Runs<P>, Note>;

/// The traces of a law, by its number, in which something is planned to go wrong (`faults.rs`).
pub type Planned<P> = fn(&Laws<'_, P>, usize) -> Vec<Follow<P>>;
/// Makes one of them: the trace, and the call that it began with.
pub type Follow<P> = Box<dyn Fn(&Laws<'_, P>) -> Result<(Executed<P>, Option<<P as Program>::Event>), Note>>;

/// The claim of a law without a trace, its parameters drawn.
pub type Claim<P> = Box<dyn FnOnce(&mut P) -> R<bool>>;

/// What stands becomes what another run ended with, where that is not what it `began` with. False: both changed it, and
/// not to the same.
pub fn takes<T: Clone + PartialEq>(stands: &mut T, end: &T, began: &T) -> bool {
    if end == began || end == stands {
        return true;
    }
    let is_free = stands == began;
    if is_free {
        stands.clone_from(end);
    }
    is_free
}

/// One `@given` item.
#[derive(Debug)]
pub enum Given<P> {
    /// Sets a state, whose value it evaluates and checks against the state's type, or the time.
    State(fn(&mut P) -> R<()>),
    /// The end world of another test, by its number.
    Test(usize),
    /// The same behind another item: put over the world that stands, which fails where the two differ.
    Join(usize, fn(&mut P, &P) -> R<()>),
    /// Has a pretend answer for the handler of this number, from its start on.
    Answer(usize, fn(&mut P) -> R<()>),
}

#[derive(Debug)]
pub struct TestDecl<P: 'static> {
    pub name: &'static str,
    pub has_params: bool,
    pub given: &'static [Given<P>],
    /// The steps, for a test without parameters.
    pub run: fn(&mut P) -> R<()>,
}

#[derive(Debug)]
pub struct LawDecl<P: Program> {
    pub name: &'static str,
    /// The world that every trace starts from. Empty: the starts are drawn.
    pub given: &'static [Given<P>],
    /// The rules a trace calls and the rules that may build its start world, by [`Program::random_event`]'s numbers.
    pub traced: &'static [usize],
    pub start: &'static [usize],
    /// Whether the law, when it holds of a trace, holds of every prefix of it. Any other is judged on each prefix.
    pub whole_decides: bool,
    /// It says `eventually` or `within`: what comes after the last step of its trace counts too.
    pub ahead: bool,
    /// The laws, by number, whose `false` on a drawn world keeps a trace of this one from starting there; this one is
    /// among them when it is assumed there.
    pub starts_under: &'static [usize],
    /// Whether a stored world must meet it.
    pub binds_stored: bool,
    /// Whether it has parameters besides the trace.
    pub has_params: bool,
    /// What makes the two runs that it compares; `None`: it is of one.
    pub compares: Option<Compares<P>>,
    /// Its traces with planned faults, where a task that they lead to calls the outside.
    pub planned: Option<Planned<P>>,
    /// The kinds of things that its rules are about, by the numbers of [`Program::things`].
    pub things: &'static [usize],
    /// What the draws of its traces lean on.
    pub mentions: Mentions<P>,
    /// Draws the parameters besides the trace.
    pub draw: fn(&mut P, &mut Draw<'_, P>) -> R<LawBody<P>>,
}

#[derive(Debug)]
pub enum What<P: Program> {
    /// A `@cases` row of a `fn`: a call, held against what the row expects.
    Case(fn(&mut P) -> R<()>),
    /// A `@cases` row of a test: its arguments, evaluated on the test's `@given` world, bound to the steps and to what
    /// the row says they end in.
    TestCase {
        test: usize,
        args: fn(&mut P) -> R<Body<P>>,
    },
    Test(usize),
    Property {
        test: usize,
        mentions: Mentions<P>,
        draw: fn(&mut P, &mut Draw<'_, P>) -> R<Body<P>>,
    },
    Law(usize),
    /// A law without a trace.
    Claim {
        law: &'static str,
        has_params: bool,
        mentions: Mentions<P>,
        draw: fn(&mut P, &mut Draw<'_, P>) -> R<Claim<P>>,
    },
}

#[derive(Debug)]
pub struct Check<P: Program> {
    pub name: &'static str,
    pub what: What<P>,
}
