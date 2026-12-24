//! Tasks: a pass over a run goes through the body of its task from the beginning, and a step that the run's journal has is
//! not made again.

use super::time::Time;
use super::trace::Reply;
use super::world::{Answer, Outside, Waits, called_with, commit, committed, happened, pick, run_ready};
use super::{Failure, Halt, Int, Opt, R, Show, Why, fail, settle, stop};
use std::cell::RefCell;
use std::fmt::Debug;
use std::rc::Rc;

/// What a program with tasks says of them all.
pub trait Tasks: Waits {
    /// What a journal keeps of a step, a variant for each site, and of a block when it began.
    type Entry: Clone + Debug;

    fn strand(&mut self) -> &mut Option<Strand<Self>>;
    fn since(at: Time) -> Self::Entry;
    fn began(entry: &Self::Entry) -> Option<Time>;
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
    type Key: Clone + Debug + 'static;
    /// The parameters, a tuple.
    type Args: Clone;
    type Reply: Clone;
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
    Joined,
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
}

// How a pass ends before its body does. It is no failure, so no `else` sees it, and no check reports it.
const PAUSED: &str = "paused";
const ENOUGH: &str = "enough";
const OVERRUN: &str = "overrun";

fn end_pass(how: &'static str) -> Halt {
    stop(how, "a pass over a run of a task ended")
}

/// The end of a pass, when that is what `h` is.
fn pass_end(h: &Halt) -> Option<&'static str> {
    match h.why() {
        Why::Stop { code, .. } => [PAUSED, ENOUGH, OVERRUN].into_iter().find(|end| end == code),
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

/// Where in the body of a task a pass is: in one branch of it.
#[derive(Clone, Debug)]
pub struct Strand<P: Tasks> {
    journal: Rc<dyn Journal<P>>,
    /// The number of a step and of a branch, for every block around this branch.
    path: Vec<Int>,
    steps: Int,
    looks: Int,
    left: Left,
}

impl<P: Tasks> Strand<P> {
    fn at(&self, more: &[Int]) -> (Rc<dyn Journal<P>>, Vec<Int>) {
        (self.journal.clone(), self.path.iter().chain(more).copied().collect())
    }

    fn branch(&self, at: [Int; 2], left: Left) -> Self {
        let (journal, path) = self.at(&at);
        Strand { journal, path, steps: 0, looks: 0, left }
    }

    fn spend(&mut self) {
        if self.left == Left::One {
            self.left = Left::None;
        }
    }
}

fn here<P: Tasks>(m: &mut P) -> R<&mut Strand<P>> {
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

/// The number of the next step. It says where in the journal it is.
fn next_step<P: Tasks>(m: &mut P) -> R<Int> {
    let strand = here(m)?;
    strand.steps += 1;
    Ok(strand.steps - 1)
}

/// What the journal has under this number, or what `make` gives, which is then there.
fn journalled<P: Tasks, T: Clone>(m: &mut P, number: Int, site: u32, make: impl FnOnce(&mut P) -> R<Reply<T>>) -> R<T>
where
    P::Entry: Kept<T>,
{
    let foreign = || stop("E-RUNTIME", "a journal that another program wrote");
    let (journal, path) = here(m)?.at(&[number]);
    if let Some(entry) = journal.noted(m, path.clone())? {
        return Ok(entry.kept().ok_or_else(foreign)??);
    }
    let gave = make(m)?;
    journal.note(m, path, P::Entry::keep(site, gave.clone()).ok_or_else(foreign)?)?;
    Ok(gave?)
}

/// Takes one of the new steps that the pass may make, or ends it.
fn may_step<P: Tasks>(m: &mut P) -> R<()> {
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
    here(m)?.left = inner;
    given
}

/// `body` in a branch; and how many new steps are left after it.
fn inside<P: Tasks, T>(m: &mut P, at: [Int; 2], left: Left, body: impl FnOnce(&mut P) -> R<T>) -> R<(R<T>, Left)> {
    let inner = here(m)?.branch(at, left);
    let outer = m.strand().replace(inner);
    let given = body(m);
    let inner = std::mem::replace(m.strand(), outer);
    Ok((given, inner.map_or(Left::None, |s| s.left)))
}

// ---- blocks ----

/// One look at every branch of a block, or one new step of one of them.
#[derive(Debug)]
pub struct Round {
    block: Int,
    began: Time,
    /// The branch that makes a step; without it none does.
    only: Option<usize>,
    next: usize,
    live: Vec<usize>,
    failed: Option<Failure>,
}

impl Round {
    /// The next branch, as far as it gets: its value when it ended well.
    pub fn branch<P: Tasks, T>(&mut self, m: &mut P, body: impl FnOnce(&mut P) -> R<T>) -> R<Option<T>> {
        let n = self.next;
        self.next += 1;
        if self.only.is_some_and(|only| only != n) {
            return Ok(None);
        }
        let left = if self.only.is_some() { Left::One } else { Left::None };
        // As many branches as a program has written.
        let (given, _) = inside(m, [self.block, Int::try_from(n).unwrap_or(Int::MAX)], left, body)?;
        match settle(given) {
            Ok(Ok(value)) => return Ok(Some(value)),
            Ok(Err(f)) => self.failed = self.failed.take().or(Some(f)),
            Err(h) if pass_end(&h) == Some(PAUSED) => self.live.push(n),
            Err(h) => return Err(h),
        }
        Ok(None)
    }
}

/// `all`: every branch, a step of one of them at a time. `branches` gives their values once each has one; the failure of
/// the first that failed is the block's.
pub fn all<P: Tasks, T: Clone>(m: &mut P, site: u32, branches: impl Fn(&mut P, &mut Round) -> R<Option<T>>) -> R<T>
where
    P::Entry: Kept<T>,
{
    block(m, site, |m, round| {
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
    block(m, site, |m, round| {
        let mut won = None;
        for branch in branches {
            let value = round.branch(m, branch)?;
            won = won.or(value);
        }
        if won.is_some() || round.live.is_empty() {
            return Ok(won.map(Ok).or(round.failed.take().map(Err)));
        }
        let late = timeout.is_some_and(|timeout| m.now().0 >= round.began.0.saturating_add(timeout.0));
        Ok(late.then(|| Err(Failure::new("Timeout", Vec::new()))))
    })
}

/// Every branch as far as it gets, then one new step of one that wants it, until `decide` says what the block gives.
fn block<P: Tasks, T: Clone>(m: &mut P, site: u32, decide: impl Fn(&mut P, &mut Round) -> R<Option<Reply<T>>>) -> R<T>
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
        let round = |only| Round { block: number, began, only, next: 0, live: Vec::new(), failed: None };
        loop {
            let mut all = round(None);
            if let Some(end) = decide(m, &mut all)? {
                return Ok(end);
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
    let strand = Strand { journal, path: Vec::new(), steps: 0, looks: 0, left };
    let outer = m.strand().replace(strand);
    let given = T::body(m, args.clone());
    *m.strand() = outer;
    let reply = match settle(given) {
        Ok(reply) => reply,
        Err(h) => match pass_end(&h) {
            Some(PAUSED) => return Ok(None),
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

/// Whether the run ended with this end of an attempt.
fn over<P: Tasks, T: Task<P>>(m: &mut P, key: T::Key, reply: &Reply<T::Reply>, direct: bool) -> R<bool> {
    match reply {
        Ok(value) => T::well(m, key, value.clone()).map(|()| true),
        Err(f) => {
            let shown = f.show();
            let shown = shown.strip_prefix("fail ").unwrap_or(&shown).to_string();
            T::failed(m, key, f.name.to_string(), shown, direct)
        }
    }
}

/// Goes on with a run, and ends it when its attempt was the last.
pub fn go_on<P: Tasks, T: Task<P>>(m: &mut P, key: T::Key) -> R<()> {
    let left = if m.between().traced.is_some() { Left::One } else { Left::Any };
    let Some(Ended { args, reply }) = pass::<P, T>(m, &key, left)? else { return Ok(()) };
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
        Ok(Started::Began(_) | Started::Joined) => {}
        Err(f) => happened(m, T::event(args), Err(f)),
    }
    Ok(())
}

/// A call of a task by a test: one attempt, to its end, and then everything that it causes.
pub fn direct<P: Tasks, T: Task<P>>(m: &mut P, args: T::Args) -> R<T::Reply> {
    let reply = settle(attempt::<P, T>(m, args))?;
    run_ready(m)?;
    Ok(reply?)
}

fn attempt<P: Tasks, T: Task<P>>(m: &mut P, args: T::Args) -> R<T::Reply> {
    T::access(m, args.clone())?;
    let key = match T::start(m, args)? {
        Started::Known(reply) => return Ok(reply),
        Started::Joined => {
            return Err(stop("E-UNSUPPORTED", "a call of a task whose run waits for its next attempt"));
        }
        Started::Began(key) => key,
    };
    let ended = pass::<P, T>(m, &key, Left::Any)?;
    let Ended { reply, .. } = ended.ok_or_else(|| stop("E-RUNTIME", "an attempt that did not end"))?;
    over::<P, T>(m, key, &reply, true)?;
    Ok(reply?)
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

fn answer<P: Waits>(m: &mut P, can_fail: bool) -> Answer {
    match m.between().traced.as_mut().and_then(|t| t.outside.as_mut()) {
        Some(&mut Outside::Drawn { crash }) => {
            return match pick(m, 8) {
                5 if can_fail => Answer::LosesReply,
                6 if can_fail => Answer::LosesRequest,
                7 if crash => Answer::Crashes,
                _ => Answer::Replies,
            };
        }
        Some(Outside::Planned { plan, made }) => {
            let n = made.len();
            made.push(can_fail);
            let is_hit = n == plan.from || plan.on && n > plan.from;
            let is_possible = can_fail || plan.how == Answer::Crashes;
            return if is_hit && is_possible { plan.how } else { Answer::Replies };
        }
        None => {}
    }
    let faults = &mut m.between().faults;
    let left = [
        (&mut faults.requests, Answer::LosesRequest),
        (&mut faults.replies, Answer::LosesReply),
        (&mut faults.twice, Answer::Twice),
    ];
    let hit = left.into_iter().find(|(left, _)| can_fail && **left > 0);
    hit.map_or(Answer::Replies, |(left, how)| {
        *left -= 1;
        how
    })
}
