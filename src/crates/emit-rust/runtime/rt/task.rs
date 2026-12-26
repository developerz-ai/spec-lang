//! Tasks: a pass over a run goes through the body of its task from the beginning, and a step that the run's journal has is
//! not made again.

use super::data::{AsData, Data};
use super::follows::Follows;
use super::time::Time;
use super::trace::Reply;
use super::world::{
    Answer, Awaited, Falls, Faults, Outside, Waits, called_with, commit, committed, happened, next_due, pick,
    run_after, run_ready, what_is_due,
};
use super::{Failure, Halt, Int, Opt, R, Show, Why, fail, settle, stop};
use std::cell::RefCell;
use std::fmt::Debug;
use std::rc::Rc;

/// What a program with tasks says of them all.
pub trait Tasks: Waits {
    /// What a journal keeps of a step, a variant for each site, and of a block when it began.
    type Entry: Clone + Debug;
    /// A run that another waits for: its task and its key.
    type Waited: Clone + Debug;
    /// What `run.attempt`, `run.due` and `run.key` give.
    type Facts;

    fn strand(&mut self) -> &mut Option<Strand<Self>>;
    fn since(at: Time) -> Self::Entry;
    fn began(entry: &Self::Entry) -> Option<Time>;
    /// The run whose end the call with this entry waits for.
    fn waited(_entry: &Self::Entry) -> Option<Self::Waited> {
        None
    }
}

/// What the sites that give a `T` keep.
pub trait Kept<T>: Sized {
    fn keep(site: u32, gave: Reply<T>) -> Option<Self>;
    fn kept(self) -> Option<Reply<T>>;
}

/// What a call of a rule that gives a `T` gives.
pub trait Gives<T> {
    fn given(self) -> Option<T>;
}

/// One task: its runs, and what takes one from its start to its end.
pub trait Task<P: Tasks>: 'static {
    type Key: Clone + Debug + PartialEq + 'static;
    /// The parameters, a tuple.
    type Args: Clone;
    type Reply: Clone + 'static;
    const NAME: &'static str;
    /// `@within`: from the beginning of an attempt.
    const WITHIN: Option<Within<Self::Reply>>;

    fn event(args: Self::Args) -> P::Event;
    fn out(reply: Self::Reply) -> P::Out;
    /// Fails when who calls may not.
    fn access(m: &mut P, args: Self::Args) -> R<()>;
    /// The guards and the body.
    fn body(m: &mut P, args: Self::Args) -> R<Self::Reply>;

    fn start(m: &mut P, args: Self::Args) -> R<Started<Self::Key, Self::Reply>>;
    /// The arguments of the run with this key.
    fn args(m: &P, key: &Self::Key) -> Option<Self::Args>;
    /// When its attempt began.
    fn since(m: &P, key: &Self::Key) -> Option<Time>;
    /// Its attempt begins now.
    fn begin(m: &mut P, key: Self::Key) -> R<()>;
    fn noted(m: &mut P, key: Self::Key, path: Vec<Int>) -> R<Opt<P::Entry>>;
    fn note(m: &mut P, key: Self::Key, path: Vec<Int>, entry: P::Entry) -> R<()>;
    fn well(m: &mut P, key: Self::Key, reply: Self::Reply) -> R<()>;
    /// An attempt failed with this error, as it is shown after `fail`; true when the run did, too.
    fn failed(m: &mut P, key: Self::Key, error: String, shown: String, direct: bool) -> R<bool>;
    /// Where the body asks for one of them (`facts`).
    fn facts(_m: &mut P, _key: Self::Key) -> R<P::Facts> {
        Err(stop("E-RUNTIME", "a fact of a run that no kernel keeps"))
    }
    /// A pass came to where it can only wait, for these runs, and until then at most. True: nothing is left that could end
    /// one of them.
    fn hold(_m: &mut P, _key: Self::Key, _on: Vec<P::Waited>, _until: Opt<Time>) -> R<bool> {
        Err(stop("E-RUNTIME", "a run that nobody thought could wait"))
    }
    /// The run ended so, and whoever waited for that goes on.
    fn ended(_m: &mut P, _key: Self::Key, _reply: Reply<Self::Reply>) -> R<()> {
        Ok(())
    }
}

/// A task that others call, and that has a run of its own then.
pub trait Called<P: Tasks>: Task<P> {
    /// What a journal has at the call until that run has ended.
    fn waits(m: &mut P, site: u32, key: Self::Key) -> R<P::Entry>;
}

/// A run whose last attempt failed, as `tasks.dead` has it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Dead {
    pub task: String,
    pub key: String,
    pub attempt: Int,
    pub error: String,
    pub at: Time,
}

impl Show for Dead {
    fn show(&self) -> String {
        let (task, key, error) = (self.task.show(), self.key.show(), self.error.show());
        let fields =
            [("task", task), ("key", key), ("attempt", self.attempt.show()), ("error", error), ("at", self.at.show())];
        super::show::record("Dead", &fields)
    }
}

/// What a start did.
#[derive(Clone, Debug)]
pub enum Started<K, V> {
    /// A run lives under this key.
    Began(K),
    /// One that lived already.
    Joined(K),
    /// One had ended well, with this reply.
    Known(V),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Within<V> {
    pub limit: Time,
    pub over: Over<V>,
}

/// What happens to a task that needs longer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over<V> {
    /// It makes no more steps, and ends well with this.
    Stop(V),
    /// It fails with `Overrun`.
    Refuse,
    Report,
}

/// The journal of the run that a pass is over, of whichever task.
trait Journal<P: Tasks>: Debug {
    fn noted(&self, m: &mut P, path: Vec<Int>) -> R<Option<P::Entry>>;
    fn note(&self, m: &mut P, path: Vec<Int>, entry: P::Entry) -> R<()>;
    /// How a pass ends that would make a new step now, if it may not.
    fn is_over(&self, m: &P) -> Option<&'static str>;
    fn facts(&self, m: &mut P) -> R<P::Facts>;
}

struct Run<P: Tasks, T: Task<P>>(T::Key);

impl<P: Tasks, T: Task<P>> Debug for Run<P, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Run({:?})", self.0)
    }
}

impl<P: Tasks, T: Task<P>> Journal<P> for Run<P, T> {
    fn noted(&self, m: &mut P, path: Vec<Int>) -> R<Option<P::Entry>> {
        Ok(match T::noted(m, self.0.clone(), path)? {
            Opt::Some(entry) => Some(entry),
            Opt::None => None,
        })
    }

    fn note(&self, m: &mut P, path: Vec<Int>, entry: P::Entry) -> R<()> {
        T::note(m, self.0.clone(), path, entry)
    }

    fn is_over(&self, m: &P) -> Option<&'static str> {
        let within = T::WITHIN?;
        let since = T::since(m, &self.0)?;
        if m.now().0 - since.0 <= within.limit.0 {
            return None;
        }
        match within.over {
            Over::Stop(_) => Some(ENOUGH),
            Over::Refuse => Some(OVERRUN),
            Over::Report => None,
        }
    }

    fn facts(&self, m: &mut P) -> R<P::Facts> {
        T::facts(m, self.0.clone())
    }
}

// How a pass ends before its body does. It is no failure, so no `else` sees it, and no check reports it.
const PAUSED: &str = "paused";
/// Nothing is left to do before a run that it waits for has ended: `Strand::held`.
const HELD: &str = "held";
const ENOUGH: &str = "enough";
const OVERRUN: &str = "overrun";
/// It waits for a call to the outside that was out before it began, and for one that it asked for itself.
pub(super) const AWAY: &str = "away";
pub(super) const ASKED: &str = "asked";

pub(super) fn end_pass(how: &'static str) -> Halt {
    stop(how, "a pass over a run of a task ended")
}

/// The end of a pass, when that is what `h` is.
fn pass_end(h: &Halt) -> Option<&'static str> {
    match h.why() {
        Why::Stop { code, .. } => [PAUSED, HELD, ENOUGH, OVERRUN, AWAY, ASKED].into_iter().find(|end| end == code),
        _ => None,
    }
}

/// What the step at this site gave, as the store of an app keeps it (`Shape::Journal`).
pub fn gave_data<T: AsData>(site: &'static str, gave: &Reply<T>, failure: fn(&Failure) -> Data) -> Data {
    let of = match gave {
        Ok(value) => ("ok", value.to_data()),
        Err(f) => ("fails", failure(f)),
    };
    Data::Variant(site, vec![of])
}

/// The same back; `None` when it is not of the type.
pub fn data_gave<T: AsData>(kind: &str, d: &Data, failure: fn(&Data) -> Option<Failure>) -> Option<Reply<T>> {
    match kind {
        "ok" => T::from_data(d).map(Ok),
        "fails" => failure(d).map(Err),
        _ => None,
    }
}

/// How many new steps a pass may still make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Left {
    Any,
    One,
    None,
}

/// The runs that a pass waits for, and until when at most.
#[derive(Clone, Debug)]
struct Held<W> {
    on: Vec<W>,
    until: Option<Time>,
}

impl<W> Default for Held<W> {
    fn default() -> Self {
        Held { on: Vec::new(), until: None }
    }
}

impl<W> Held<W> {
    fn join(&mut self, more: Held<W>) {
        self.on.extend(more.on);
        self.until = self.until.into_iter().chain(more.until).min();
    }
}

/// Where in the body of a task a pass is: in one branch of it.
#[derive(Clone, Debug)]
pub struct Strand<P: Tasks> {
    journal: Rc<dyn Journal<P>>,
    /// The number of a step and of a branch, for every block around this branch.
    path: Vec<Int>,
    steps: Int,
    looks: Int,
    left: Left,
    /// What it waits for, once it ended `HELD`.
    held: Held<P::Waited>,
}

impl<P: Tasks> Strand<P> {
    /// The place of a step in the journal, by its number and those of the blocks and branches on the way to it.
    pub(super) fn place(&self, more: &[Int]) -> Vec<Int> {
        self.path.iter().chain(more).copied().collect()
    }

    fn at(&self, more: &[Int]) -> (Rc<dyn Journal<P>>, Vec<Int>) {
        (self.journal.clone(), self.place(more))
    }

    fn branch(&self, at: [Int; 2], left: Left) -> Self {
        let (journal, path) = self.at(&at);
        Strand { journal, path, steps: 0, looks: 0, left, held: Held::default() }
    }

    fn spend(&mut self) {
        if self.left == Left::One {
            self.left = Left::None;
        }
    }
}

pub(super) fn here<P: Tasks>(m: &mut P) -> R<&mut Strand<P>> {
    m.strand().as_mut().ok_or_else(|| stop("E-RUNTIME", "a step of a task outside of a run"))
}

// ---- steps ----

/// A step of a task, made once: what it gave is what the journal has after that.
pub fn step<P: Tasks, T: Clone>(m: &mut P, site: u32, make: impl FnOnce(&mut P) -> R<T>) -> R<T>
where
    P::Entry: Kept<T>,
{
    let number = next_step(m)?;
    journalled(m, number, site, |m| {
        may_step(m)?;
        settle(make(m))
    })
}

/// A read of the world by the task itself, the same in every pass over it.
pub fn look<P: Tasks, T: Clone>(m: &mut P, site: u32, read: impl FnOnce(&mut P) -> R<T>) -> R<T>
where
    P::Entry: Kept<T>,
{
    // The access of a task is asked before a direct call has a run.
    let Some(strand) = m.strand() else { return read(m) };
    strand.looks += 1;
    let number = -strand.looks;
    journalled(m, number, site, |m| settle(read(m)))
}

/// A call of a task that has a run of its own: a step, which starts that run or finds it, and which ends when the run does.
pub fn call_run<P: Tasks, T: Called<P>>(m: &mut P, site: u32, args: impl Fn(&mut P) -> R<T::Args>) -> R<T::Reply>
where
    P::Entry: Kept<T::Reply>,
{
    let number = next_step(m)?;
    let (journal, path) = here(m)?.at(&[number]);
    let entry = match journal.noted(m, path.clone())? {
        Some(entry) => entry,
        None => {
            may_step(m)?;
            let started = commit(m, |m| {
                let args = args(m)?;
                T::start(m, args)
            });
            let entry = match settle(started)? {
                Ok(Started::Began(key) | Started::Joined(key)) => T::waits(m, site, key)?,
                Ok(Started::Known(reply)) => P::Entry::keep(site, Ok(reply)).ok_or_else(foreign)?,
                Err(f) => P::Entry::keep(site, Err(f)).ok_or_else(foreign)?,
            };
            journal.note(m, path, entry.clone())?;
            entry
        }
    };
    if let Some(on) = P::waited(&entry) {
        return Err(held(m, Held { on: vec![on], until: None })?);
    }
    Ok(entry.kept().ok_or_else(foreign)??)
}

/// The end of a pass that waits for these.
fn held<P: Tasks>(m: &mut P, held: Held<P::Waited>) -> R<Halt> {
    here(m)?.held = held;
    Ok(end_pass(HELD))
}

fn foreign() -> Halt {
    stop("E-RUNTIME", "a journal that another program wrote")
}

/// What the body of a task asks of the run that its steps are of.
pub fn facts<P: Tasks>(m: &mut P) -> R<P::Facts> {
    let journal = here(m)?.journal.clone();
    journal.facts(m)
}

/// The number of the next step. It says where in the journal it is.
pub(super) fn next_step<P: Tasks>(m: &mut P) -> R<Int> {
    let strand = here(m)?;
    strand.steps += 1;
    Ok(strand.steps - 1)
}

/// What the journal has under this number, or what `make` gives, which is then there.
pub(super) fn journalled<P: Tasks, T: Clone>(
    m: &mut P,
    number: Int,
    site: u32,
    make: impl FnOnce(&mut P) -> R<Reply<T>>,
) -> R<T>
where
    P::Entry: Kept<T>,
{
    let (journal, path) = here(m)?.at(&[number]);
    if let Some(entry) = journal.noted(m, path.clone())? {
        return Ok(entry.kept().ok_or_else(foreign)??);
    }
    let gave = make(m)?;
    journal.note(m, path, P::Entry::keep(site, gave.clone()).ok_or_else(foreign)?)?;
    Ok(gave?)
}

/// Takes one of the new steps that the pass may make, or ends it.
pub(super) fn may_step<P: Tasks>(m: &mut P) -> R<()> {
    let strand = here(m)?;
    if strand.left == Left::None {
        return Err(end_pass(PAUSED));
    }
    strand.spend();
    let journal = strand.journal.clone();
    journal.is_over(m).map_or(Ok(()), |how| Err(end_pass(how)))
}

/// A task that a task calls: its steps are of the same run.
pub fn inline<P: Tasks, T>(m: &mut P, body: impl FnOnce(&mut P) -> R<T>) -> R<T> {
    let number = next_step(m)?;
    let left = here(m)?.left;
    let (given, inner) = inside(m, [number, 0], left, body)?;
    let outer = here(m)?;
    (outer.left, outer.held) = (inner.left, inner.held);
    given
}

/// `body` in a branch; and where that ended.
fn inside<P: Tasks, T>(m: &mut P, at: [Int; 2], left: Left, body: impl FnOnce(&mut P) -> R<T>) -> R<(R<T>, Strand<P>)> {
    let inner = here(m)?.branch(at, left);
    let outer = m.strand().replace(inner);
    let given = body(m);
    let inner = std::mem::replace(m.strand(), outer);
    Ok((given, inner.ok_or_else(|| stop("E-RUNTIME", "a branch that lost its run"))?))
}

// ---- blocks ----

/// One look at every branch of a block, or one new step of one of them.
#[derive(Debug)]
pub struct Round<P: Tasks> {
    block: Int,
    began: Time,
    /// The branch that makes a step; without it none does.
    only: Option<usize>,
    next: usize,
    /// The branches that want a step.
    live: Vec<usize>,
    /// Whether a branch waits for a call that was out before this pass, and whether one does for a new one.
    away: bool,
    asked: bool,
    /// What those wait for that can do nothing else.
    held: Option<Held<P::Waited>>,
    failed: Option<Failure>,
    /// A branch has failed behind one that waits, whose failure would come first.
    is_behind: bool,
}

impl<P: Tasks> Round<P> {
    /// The next branch, as far as it gets: its value when it ended well.
    pub fn branch<T>(&mut self, m: &mut P, body: impl FnOnce(&mut P) -> R<T>) -> R<Option<T>> {
        let n = self.next;
        self.next += 1;
        if self.only.is_some_and(|only| only != n) {
            return Ok(None);
        }
        let left = if self.only.is_some() { Left::One } else { Left::None };
        // As many branches as a program has written.
        let (given, inner) = inside(m, [self.block, Int::try_from(n).unwrap_or(Int::MAX)], left, body)?;
        match settle(given) {
            Ok(Ok(value)) => return Ok(Some(value)),
            Ok(Err(_)) if self.waits() => self.is_behind = true,
            Ok(Err(f)) => self.failed = self.failed.take().or(Some(f)),
            Err(h) => match pass_end(&h) {
                Some(PAUSED) => self.live.push(n),
                Some(HELD) => self.held.get_or_insert_default().join(inner.held),
                Some(AWAY) => self.away = true,
                Some(ASKED) => self.asked = true,
                _ => return Err(h),
            },
        }
        Ok(None)
    }

    /// Whether a branch waits for the outside.
    fn waits(&self) -> bool {
        self.away || self.asked
    }

    /// Whether every branch has ended.
    fn is_done(&self) -> bool {
        self.live.is_empty() && self.held.is_none() && !self.waits()
    }
}

/// `all`: every branch, a step of one of them at a time. `branches` gives their values once each has one; the failure of
/// the first that failed is the block's.
pub fn all<P: Tasks, T: Clone>(m: &mut P, site: u32, branches: impl Fn(&mut P, &mut Round<P>) -> R<Option<T>>) -> R<T>
where
    P::Entry: Kept<T>,
{
    block(m, site, true, None, |m, round| {
        let values = branches(m, round)?;
        Ok(round.failed.take().map(Err).or(values.map(Ok)))
    })
}

/// One branch of a `race`: it runs again from its beginning in every pass.
type Branch<'b, P, T> = &'b dyn Fn(&mut P) -> R<T>;

/// `race`: the value of the first branch that ends well; when all fail the failure of the first, and `Timeout` when that
/// comes sooner.
pub fn race<P: Tasks, T: Clone>(m: &mut P, site: u32, timeout: Option<Time>, branches: &[Branch<'_, P, T>]) -> R<T>
where
    P::Entry: Kept<T>,
{
    block(m, site, false, timeout, |m, round| {
        let mut won = None;
        for branch in branches {
            let value = round.branch(m, branch)?;
            won = won.or(value);
        }
        if won.is_some() || round.is_done() {
            return Ok(won.map(Ok).or(round.failed.take().map(Err)));
        }
        let Some(until) = timeout.map(|timeout| Time(round.began.0.saturating_add(timeout.0))) else { return Ok(None) };
        if m.now() >= until {
            return Ok(Some(Err(Failure::new("Timeout", Vec::new()))));
        }
        let first = &mut m.between().away.until;
        *first = Some(first.map_or(until, |first| first.min(until)));
        Ok(None)
    })
}

/// Every branch as far as it gets, then one new step of one that wants it, until `decide` says what the block gives. One
/// that `gathers` goes on only when none of its branches waits for a call that was out before: then what it does follows
/// from the replies, and never from which came first. Where all that are left wait for other runs, so does the block, for
/// its `timeout` too.
fn block<P: Tasks, T: Clone>(
    m: &mut P,
    site: u32,
    gathers: bool,
    timeout: Option<Time>,
    decide: impl Fn(&mut P, &mut Round<P>) -> R<Option<Reply<T>>>,
) -> R<T>
where
    P::Entry: Kept<T>,
{
    let number = next_step(m)?;
    journalled(m, number, site, |m| {
        let (journal, path) = here(m)?.at(&[number, -1]);
        let began = match journal.noted(m, path.clone())?.as_ref().and_then(P::began) {
            Some(began) => began,
            None => {
                let now = m.now();
                journal.note(m, path, P::since(now))?;
                now
            }
        };
        let round = |only| Round {
            block: number,
            began,
            only,
            next: 0,
            live: Vec::new(),
            away: false,
            asked: false,
            held: None,
            failed: None,
            is_behind: false,
        };
        let before = m.between().away.clone();
        loop {
            let mut all = round(None);
            if let Some(end) = decide(m, &mut all)? {
                // Nobody waits any more for what its branches wait for.
                m.between().away = before;
                return Ok(end);
            }
            if all.live.is_empty() && !all.waits() {
                let mut waits = all.held.unwrap_or_default();
                waits.join(Held { on: Vec::new(), until: timeout.map(|d| Time(began.0.saturating_add(d.0))) });
                return Err(held(m, waits)?);
            }
            if all.live.is_empty() || gathers && (all.away || all.is_behind) {
                return Err(end_pass(if all.away { AWAY } else { ASKED }));
            }
            may_step(m)?;
            let n = pick(m, all.live.len());
            decide(m, &mut round(all.live.get(n).copied()))?;
        }
    })
}

// ---- runs ----

/// The end of an attempt, and the arguments of its run.
struct Ended<A, V> {
    args: A,
    reply: Reply<V>,
}

/// A pass over the attempt of a run that makes at most `left` new steps; how it ended, when it did.
fn pass<P: Tasks, T: Task<P>>(m: &mut P, key: &T::Key, left: Left) -> R<Option<Ended<T::Args, T::Reply>>> {
    let Some(args) = T::args(m, key) else { return Ok(None) };
    if T::since(m, key).is_none() {
        T::begin(m, key.clone())?;
    }
    let journal = Rc::new(Run::<P, T>(key.clone()));
    let strand = Strand { journal, path: Vec::new(), steps: 0, looks: 0, left, held: Held::default() };
    let outer = m.strand().replace(strand);
    let given = T::body(m, args.clone());
    let strand = std::mem::replace(m.strand(), outer);
    let reply = match settle(given) {
        Ok(reply) => reply,
        Err(h) => match pass_end(&h) {
            Some(PAUSED | AWAY | ASKED) => return Ok(None),
            Some(HELD) => {
                let Held { on, until } = strand.map(|s| s.held).unwrap_or_default();
                return if T::hold(m, key.clone(), on, until.into())? { Err(blocked(T::NAME)) } else { Ok(None) };
            }
            Some(OVERRUN) => Err(Failure::new("Overrun", Vec::new())),
            Some(_) => match T::WITHIN {
                Some(Within { over: Over::Stop(value), .. }) => Ok(value),
                _ => return Err(h),
            },
            None => return Err(h),
        },
    };
    Ok(Some(Ended { args, reply }))
}

fn blocked(task: &str) -> Halt {
    stop("F-BLOCKED", format!("a run of `{task}` waits for one that waits for it, and nothing is left to end either"))
}

/// Whether the run ended with this end of an attempt.
fn over<P: Tasks, T: Task<P>>(m: &mut P, key: T::Key, reply: &Reply<T::Reply>, direct: bool) -> R<bool> {
    let is_ended = match reply {
        Ok(value) => T::well(m, key.clone(), value.clone()).map(|()| true)?,
        Err(f) => {
            let shown = f.show();
            let shown = shown.strip_prefix("fail ").unwrap_or(&shown).to_string();
            T::failed(m, key.clone(), f.name.to_string(), shown, direct)?
        }
    };
    if is_ended {
        T::ended(m, key.clone(), reply.clone())?;
        if let Some(awaited) = m.between().awaited.as_mut().filter(|a| a.is::<T, T::Key>(&key)) {
            awaited.end = Some(Rc::new(reply.clone()));
        }
    }
    Ok(is_ended)
}

/// Goes on with a run, and ends it when its attempt was the last.
pub fn go_on<P: Tasks, T: Task<P>>(m: &mut P, key: T::Key) -> R<()> {
    let left = if m.between().traced.is_some() { Left::One } else { Left::Any };
    let Some(Ended { args, reply }) = pass::<P, T>(m, &key, left)? else { return Ok(()) };
    // The attempt that a test called, and that had to wait: nothing follows it, and nobody but the test hears of it.
    if m.between().awaited.as_ref().is_some_and(|a| a.is_direct && a.is::<T, T::Key>(&key)) {
        return over::<P, T>(m, key, &reply, true).map(drop);
    }
    if over::<P, T>(m, key, &reply, false)? {
        committed(m);
        happened(m, T::event(args), reply.map(T::out));
    }
    Ok(())
}

/// The start of a task from outside. It is a step of a trace when a kept reply answers it or it is refused.
pub fn begin<P: Tasks, T: Task<P>>(m: &mut P, args: T::Args) -> R<()> {
    begin_with::<P, T>(m, |_| Ok(args.clone()))
}

/// The same where defaults stand for some arguments: they are evaluated in the commit of the start.
pub fn begin_with<P: Tasks, T: Task<P>>(m: &mut P, args: impl Fn(&mut P) -> R<T::Args>) -> R<()> {
    let bound = RefCell::new(None);
    let started = settle(commit(m, |m| {
        let args = args(m)?;
        *bound.borrow_mut() = Some(args.clone());
        T::start(m, args)
    }))?;
    let Some(args) = bound.into_inner() else { return Ok(()) };
    match started {
        Ok(Started::Known(reply)) => happened(m, T::event(args), Ok(T::out(reply))),
        Ok(Started::Began(_) | Started::Joined(_)) => {}
        Err(f) => happened(m, T::event(args), Err(f)),
    }
    Ok(())
}

/// A call of a task by a test: one attempt, to its end, or what the run of its key comes to when that lives; and then
/// everything that it causes.
pub fn direct<P: Tasks, T: Task<P>>(m: &mut P, args: T::Args) -> R<T::Reply> {
    direct_with::<P, T>(m, |_| Ok(args))
}

/// The same where defaults stand for some arguments.
pub fn direct_with<P: Tasks, T: Task<P>>(m: &mut P, args: impl FnOnce(&mut P) -> R<T::Args>) -> R<T::Reply> {
    let reply = settle(args(m).and_then(|args| attempt::<P, T>(m, args)))?;
    run_ready(m)?;
    Ok(reply?)
}

fn attempt<P: Tasks, T: Task<P>>(m: &mut P, args: T::Args) -> R<T::Reply> {
    T::access(m, args.clone())?;
    let (key, is_direct) = match T::start(m, args)? {
        Started::Known(reply) => return Ok(reply),
        Started::Joined(key) => (key, false),
        Started::Began(key) => match pass::<P, T>(m, &key, Left::Any)? {
            Some(Ended { reply, .. }) => {
                over::<P, T>(m, key, &reply, true)?;
                return Ok(reply?);
            }
            None => (key, true),
        },
    };
    await_end::<P, T>(m, key, is_direct)
}

/// What the run comes to: all that waits runs, and when nothing does, the first thing that is due happens, as it would in
/// `clock.advance`, until the run has ended.
fn await_end<P: Tasks, T: Task<P>>(m: &mut P, key: T::Key, is_direct: bool) -> R<T::Reply> {
    m.between().awaited = Some(Awaited::new::<T, T::Key>(key, is_direct));
    let mut call = Follows::default();
    loop {
        run_after(m, &mut call)?;
        let ended = m.between().awaited.take_if(|a| a.end.is_some()).and_then(|a| a.end);
        if let Some(end) = ended {
            let reply = end.downcast_ref::<Reply<T::Reply>>().cloned();
            return Ok(reply.ok_or_else(|| stop("E-RUNTIME", "a run that ended as another"))??);
        }
        // What a timer causes on the way follows its ring and not the call.
        match what_is_due(m)?.first().map(|(_, what)| P::falls(what)) {
            None => return Err(stop("E-RUNTIME", "a run that nothing ends")),
            Some(Falls::Timer(_)) => {
                next_due(m)?;
                run_ready(m)?;
            }
            Some(_) => {
                call.turn()?;
                next_due(m)?;
            }
        }
    }
}

/// A call of a rule by a task: a call from outside, whose reply is the step's.
pub fn call<P: Tasks<Out: Gives<T>>, T>(m: &mut P, event: P::Event) -> R<T> {
    call_with(m, |_| Ok(event.clone()))
}

/// The same where defaults stand for some arguments.
pub fn call_with<P: Tasks<Out: Gives<T>>, T>(m: &mut P, event: impl Fn(&mut P) -> R<P::Event>) -> R<T> {
    let out = called_with(m, event)??;
    out.given().ok_or_else(|| stop("E-RUNTIME", "a rule gave a value of another type"))
}

// ---- the outside ----

/// A call to the outside: its request or its reply may be lost, and it may arrive twice. `fails` is what it says then.
pub fn send<P: Waits, T>(m: &mut P, fails: Option<&'static str>, call: impl Fn(&mut P) -> R<T>) -> R<T> {
    let how = answer(m, fails.is_some());
    let lost = || fail(fails.unwrap_or("Lost"), Vec::new());
    if how == Answer::LosesRequest {
        return Err(lost());
    }
    let reply = call(m)?;
    match how {
        Answer::Twice => call(m).map(|_| reply),
        Answer::LosesReply => Err(lost()),
        Answer::Crashes => Err(end_pass(PAUSED)),
        Answer::Replies | Answer::LosesRequest => Ok(reply),
    }
}

/// What a test asked for comes first, also in a trace that starts where the test ended.
fn answer<P: Waits>(m: &mut P, can_fail: bool) -> Answer {
    let asked = if can_fail { asked_for(&mut m.between().faults) } else { None };
    let of_trace = match m.between().traced.as_mut().and_then(|t| t.outside.as_mut()) {
        Some(Outside::Planned { plan, made }) => {
            let n = made.len();
            made.push(can_fail);
            let is_hit = n == plan.from || plan.on && n > plan.from;
            let is_possible = can_fail || plan.how == Answer::Crashes;
            if is_hit && is_possible { plan.how } else { Answer::Replies }
        }
        Some(&mut Outside::Drawn { crash }) if asked.is_none() => match pick(m, 8) {
            5 if can_fail => Answer::LosesReply,
            6 if can_fail => Answer::LosesRequest,
            7 if crash => Answer::Crashes,
            _ => Answer::Replies,
        },
        _ => Answer::Replies,
    };
    asked.unwrap_or(of_trace)
}

/// What the next call that can be lost meets.
fn asked_for(faults: &mut Faults) -> Option<Answer> {
    let all = [
        (&mut faults.requests, Answer::LosesRequest),
        (&mut faults.replies, Answer::LosesReply),
        (&mut faults.twice, Answer::Twice),
    ];
    let (left, how) = all.into_iter().find(|(left, _)| **left > 0)?;
    *left -= 1;
    Some(how)
}
