//! One try of a task, read as the next one would do it: what each value is then ([`Val`]), how many steps come before a call to
//! the outside, and which answers it was asked for.
//!
//! What this does not know to be the same in each try counts as another. So it asks of no state whether it was changed, but
//! whether any rule can, and of no failure whether it ends the try: whoever starts the task again begins with its first step.

mod calls;
mod entry;
mod exprs;
mod loops;
mod skips;
mod writes;

use super::next::{Entries, Entry, Found, Hangs, Known, Of, Parts, Spot, There, Val, What, Why, Written, add};
use crate::effects::Effects;
use crate::fails::Fails;
pub(super) use entry::Which;
pub(crate) use entry::{StandsBy, stands_by};
use skips::Part;
use spec_lang_ir::visit::{inside, walk_block, walk_expr, walk_stmts_in_block, walk_stmts_in_expr};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_types::{Member, Type, TypeArg, Typed};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
pub(super) use writes::Causes;

/// So many expressions of one task are read, those of what it calls included, each time it calls it.
const MOST: u32 = 20_000;

/// What is known of the whole program, for each of its tasks.
pub(super) struct Whole<'a, 'p> {
    pub(super) p: &'p Program,
    pub(super) typed: &'a Typed,
    pub(super) fns: &'a [Effects],
    pub(super) fails: &'a Fails<'p>,
    /// What each rule writes and causes.
    pub(super) causes: writes::Causes,
    /// The states that a rule writes, or that move by themselves.
    pub(super) written: BTreeSet<StateId>,
    /// The rules and tasks that ask somebody outside for more than an answer, or that call or start one that does.
    pub(super) asking: BTreeSet<RuleId>,
}

/// How far the steps of a body are counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Count {
    n: u32,
    /// It is `n`. Else nobody counted it.
    is_exact: bool,
}

const NONE: Count = Count { n: 0, is_exact: true };

/// Why a call has another number in the next try, or is another pass of its loop.
#[derive(Clone, Copy, Debug)]
pub(super) enum Moved {
    /// This step is not done in each try.
    Step(Span, Why),
    /// Of the loop over this.
    Pass(Span, Why),
    /// It is in a run that each try begins anew.
    Run(RuleId),
    /// It is in this function, which is kept and called nobody knows when.
    Kept(Span),
}

/// A call of somebody who does more than answer, and does it once for a key.
pub(super) struct Asked<'p> {
    pub(super) params: &'p [Param],
    pub(super) args: &'p Args,
    /// Where it is told: a call that a library makes, where the library is called.
    pub(super) at: Span,
    pub(super) key: Key,
    /// The name that its key is, and where those are given that are in it, if it hangs on nothing else.
    key_let: Option<Span>,
    key_names: Option<Vec<Span>>,
    /// The run that it is in, if that is not the one of the task.
    run: Option<RuleId>,
    /// Where it is asked with something that is chosen, so that the number of the step may be of another thing, and why.
    /// Whether a key can name it says the last.
    pub(super) chosen: Option<(Span, Why, bool)>,
    /// Why the key that the app gives, if it does, is another.
    pub(super) moved: Option<Moved>,
    /// The calls that had no answer, for which this is asked.
    because: Vec<Span>,
    /// Those that were asked before in this try.
    before: Vec<Span>,
    /// Something decides whether this is asked too.
    is_perhaps: bool,
    /// What it is asked for, as it is written, and whether that is another in each pass of the loop it is in.
    thing: Vec<&'p str>,
    by_pass: bool,
    /// The same of the address.
    place: Vec<&'p str>,
    is_elsewhere: bool,
    pub(super) is_in_loop: bool,
    /// It is in a function that is kept, and is called perhaps once.
    is_kept: bool,
    /// An entry beside that of the key by which somebody may know a call, and why one that calls itself the key of a call is
    /// another in the next try.
    pub(super) beside: Option<(String, Option<(Span, Why)>)>,
}

impl Asked<'_> {
    pub(super) fn asks_for_the_same(&self, other: &Asked<'_>) -> bool {
        self.thing == other.thing && self.place == other.place
    }
}

pub(super) enum Key {
    /// The app gives one.
    None,
    /// Whether there is one hangs on more than the text: all that it hangs on.
    Perhaps(Span, Hangs),
    /// Where it is written, and what it hangs on.
    Own(Span, Hangs),
}

impl Key {
    /// Whether the app may have to give one.
    fn is_open(&self) -> bool {
        matches!(self, Key::None | Key::Perhaps(..))
    }
}

/// A step that does another thing in the next try.
pub(super) struct Again {
    pub(super) rule: RuleId,
    pub(super) at: Span,
    pub(super) why: Why,
    pub(super) does: Does,
}

#[derive(Clone, Copy)]
pub(super) enum Does {
    /// The step itself, under another key.
    Itself,
    /// It starts this task under another key.
    Starts(RuleId),
    /// It writes another entry.
    Writes(StateId),
    /// It is given what a step of the task has moved on, or makes that of what it is given.
    /// `is_needed`: a call before it was asked with that.
    MovedOn { is_needed: bool },
    /// It writes what the way to it hangs on, and something behind it may fail: the rest is never done, or, where the other
    /// way does something, both.
    Turns { is_either: bool },
    /// The next try does this one before it again, and not the step itself, which has a key; both write there.
    Undone(RuleId, StateId),
}

struct Local {
    name: Name,
    val: Val,
    /// What a `let` gives it.
    written: Option<Span>,
    /// Where one is given its name that no `let` has written, an argument or the item of a loop, until it is changed.
    given: Option<Span>,
    /// It changes with each write.
    version: u32,
}

impl Local {
    /// Where the one is given its name that this is.
    fn named(&self) -> Option<Span> {
        self.val.of_let.or(self.written).or(self.given)
    }
}

/// Where a choice begins.
struct Fork {
    env: Vec<(Val, u32)>,
    steps: Count,
    moved: Option<Moved>,
    before: Vec<Span>,
    ended: Vec<(usize, Moved)>,
}

/// How something ends that does not go on.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Left {
    Fails,
    Returns,
}

/// What one arm of a choice leaves.
struct Arm {
    env: Vec<(Val, u32)>,
    steps: Count,
    first: Option<Span>,
    moved: Option<Moved>,
    before: Vec<Span>,
    ended: Vec<(usize, Moved)>,
    left: Option<Left>,
    /// The calls in it that have the key of the app, among all that asked.
    keyless: Vec<usize>,
}

/// Where the reader is in the body that it reads.
#[derive(Clone, Default)]
struct Way {
    /// All that decides whether one comes here, from the beginning of this body.
    under: Hangs,
    /// Whether anything decides it that may be another in the next try, outside this body too.
    is_open: bool,
    /// The calls that had no answer, for which one is here.
    because: Vec<Span>,
    /// The same of whoever is behind the choice, where what stands here ends the body.
    else_because: Vec<Span>,
}

pub(super) struct Try<'a, 'p> {
    w: &'a Whole<'a, 'p>,
    p: &'p Program,
    pub(super) asked: Vec<Asked<'p>>,
    pub(super) again: Vec<Again>,
    /// It was too much to be read whole.
    pub(super) is_out: bool,
    /// What the steps of the task write, and all that they cause.
    own: Vec<writes::Write>,
    /// The steps of the task behind which something may fail, as the first reading has found them, and as this one does.
    sites: Vec<writes::Site>,
    wrote: Vec<writes::Site>,
    /// The steps that are done and do not come again.
    behind: Vec<Span>,
    /// The calls of tasks that this is in, from that of the task that is read.
    calls: Vec<(Span, RuleId)>,
    /// What was read that a later step writes.
    read: RefCell<Vec<(Span, Spot)>>,
    /// What of it a call was asked with.
    needed: Vec<What>,
    /// The choices on the way here that hang on such a thing.
    ways: Vec<skips::Way<'p>>,
    /// In how many `all` and `race` this is.
    beside: u32,
    task: RuleId,
    env: Vec<Local>,
    /// What a body gave so far, each with what decided that it did.
    gives: Vec<(Val, Hangs)>,
    left: Option<Left>,
    way: Way,
    /// What decided of each `return` before.
    cut: Way,
    /// All that was looked at since somebody asked.
    seen: Hangs,
    steps: Count,
    /// All that were read, in whichever arm.
    done: u32,
    first: Option<Span>,
    moved: Option<Moved>,
    /// The calls that were asked on the way here.
    before: Vec<Span>,
    /// Calls in an arm that ended the try, which others behind it have the numbers of.
    ended: Vec<(usize, Moved)>,
    /// The step that is being done, and where the task calls it.
    step: Option<(RuleId, Span)>,
    /// The call by which something is read that the program did not write.
    from: Option<Span>,
    /// What is being read, to end where it calls itself.
    inside: Vec<DeclRef>,
    /// Each try begins it anew.
    run: Option<RuleId>,
    /// The task has a key: whoever starts it after a failure begins the same run, at another time.
    is_keyed: bool,
    /// A failure here is handled.
    handled: u32,
    loops: u32,
    /// The function around this that is kept.
    kept: Option<Span>,
    /// Something could fail between two steps.
    slips: bool,
    /// In a task that says itself why its steps may come twice.
    assumed: u32,
    versions: u32,
    /// What a function gives that is given such things.
    known: BTreeMap<OfWhat, (Hangs, There)>,
    fuel: u32,
}

/// A function, how many steps were done before, whether it is in a loop, and what is known of each of its arguments.
type OfWhat = (FnId, usize, bool, Vec<Known>);

impl<'a, 'p> Try<'a, 'p> {
    /// A try of `task`. It is read twice: what the steps write shows which of them moves on what was read before it.
    pub(super) fn of(w: &'a Whole<'a, 'p>, task: RuleId) -> Self {
        let first = Try::with(w, task, Vec::new());
        if first.wrote.is_empty() { first } else { Try::with(w, task, first.wrote) }
    }

    fn with(w: &'a Whole<'a, 'p>, task: RuleId, sites: Vec<writes::Site>) -> Self {
        let d = w.p.rule(task);
        let mut out = Try {
            w,
            p: w.p,
            asked: Vec::new(),
            again: Vec::new(),
            is_out: false,
            own: w.causes.of(task).to_vec(),
            sites,
            wrote: Vec::new(),
            behind: Vec::new(),
            calls: Vec::new(),
            read: RefCell::default(),
            needed: Vec::new(),
            ways: Vec::new(),
            beside: 0,
            task,
            env: d.params.iter().map(|x| Local { given: Some(x.span), ..local(x.name, Val::default()) }).collect(),
            gives: Vec::new(),
            left: None,
            way: Way::default(),
            cut: Way::default(),
            seen: Hangs::default(),
            steps: NONE,
            done: 0,
            first: None,
            moved: None,
            before: Vec::new(),
            ended: Vec::new(),
            step: None,
            from: None,
            inside: vec![DeclRef::Rule(task)],
            run: None,
            is_keyed: d.idempotent.is_some(),
            handled: 0,
            loops: 0,
            kept: None,
            slips: false,
            assumed: 0,
            versions: 0,
            known: BTreeMap::new(),
            fuel: MOST,
        };
        d.access.iter().chain(&d.guards).for_each(|g| out.own_guard(&g.cond));
        if let Some(body) = d.body.expr() {
            out.whole(body);
        }
        out
    }

    /// How many steps it takes, where that hangs on nothing.
    pub(super) fn steps(&self) -> Option<u32> {
        self.steps.is_exact.then_some(self.steps.n)
    }

    /// The call after which `x` asks once more in the same try, for the want of its answer or for the same thing: another
    /// one, or `x` itself in the pass before.
    pub(super) fn asks_again(&self, x: &Asked<'p>) -> Option<&Asked<'p>> {
        let is_same = |y: &&Asked<'p>| {
            let passes = x.at == y.at && (x.by_pass || x.is_elsewhere || x.is_kept);
            x.is_perhaps && x.asks_for_the_same(y) && !passes
        };
        let of = |at: &Span| self.asked.iter().find(|y| y.at == *at);
        x.because.iter().find_map(of).or_else(|| x.before.iter().filter_map(of).find(is_same))
    }

    /// The call after which `x` asks for the same thing for the want of its answer, where each has a key of its own and not
    /// the same one: whoever did the first does the second too.
    pub(super) fn asks_under_another_key(&self, x: &Asked<'p>) -> Option<&Asked<'p>> {
        let Key::Own(_, on) = &x.key else { return None };
        let is_other = |y: &&Asked<'p>| {
            let is_another_pass = on.by_pass && !x.by_pass && !x.is_elsewhere;
            let is_other = if x.at == y.at { is_another_pass } else { !self.is_the_key_of(x, y) };
            matches!(y.key, Key::Own(..)) && x.asks_for_the_same(y) && is_other
        };
        x.because.iter().filter_map(|at| self.asked.iter().find(|y| y.at == *at)).find(is_other)
    }

    /// Whether the key of `x` is that of `y`: the same `let`, or written the same out of the same names.
    fn is_the_key_of(&self, x: &Asked<'p>, y: &Asked<'p>) -> bool {
        let (Key::Own(key, _), Key::Own(at, _)) = (&x.key, &y.key) else { return false };
        let is_named_so = y.key_let.is_some() && y.key_let == x.key_let;
        let is_of_the_same = x.key_names.is_some() && x.key_names == y.key_names && x.run == y.run;
        at == key || is_named_so || is_of_the_same && self.p.snippet(*at) == self.p.snippet(*key)
    }

    /// The call whose key `x` has too, for another thing at the same address: another one that is given the same `let`, or
    /// `x` itself in the pass before.
    pub(super) fn has_the_key_of(&self, x: &Asked<'p>) -> Option<&Asked<'p>> {
        let Key::Own(_, on) = &x.key else { return None };
        if x.is_in_loop && x.by_pass && !x.is_elsewhere && !on.by_pass && !x.because.contains(&x.at) {
            return self.asked.iter().find(|y| y.at == x.at);
        }
        let of = |at: &Span| self.asked.iter().find(|y| y.at == *at);
        let is_other = |y: &&Asked<'p>| {
            // In a loop each of them is before the other: it is told at the second one.
            let is_second = !y.before.contains(&x.at)
                || self.asked.iter().find(|z| [x.at, y.at].contains(&z.at)).is_some_and(|z| z.at == y.at);
            let is_another = y.at != x.at && y.thing != x.thing && y.place == x.place;
            self.is_the_key_of(x, y) && is_another && is_second && !x.because.contains(&y.at)
        };
        x.before.iter().filter_map(of).find(is_other)
    }

    // ---- where it is ----

    fn at(&self, span: Span) -> Span {
        self.from.unwrap_or(span)
    }

    fn unknown(&self, at: Span) -> Hangs {
        Hangs::on(Why::may(What::Unknown, self.at(at)))
    }

    /// Whether the body being read is of a task, whose calls are steps.
    fn is_task(&self) -> bool {
        self.step.is_none()
    }

    fn one_step(&mut self, at: Span) {
        if self.is_task() {
            self.steps.n += 1;
            self.done += 1;
            self.first.get_or_insert(at);
        }
    }

    /// All that a guard looks at is one look, and no step.
    fn guard(&mut self, cond: &'p Expr) {
        self.one_look(|t| drop(t.expr(cond)));
    }

    fn one_look(&mut self, look: impl FnOnce(&mut Self)) {
        let (steps, done, first, moved) = (self.steps, self.done, self.first, self.moved);
        look(self);
        (self.steps, self.done, self.first, self.moved) = (steps, done, first, moved);
    }

    // ---- choices ----

    fn now(&self) -> Vec<(Val, u32)> {
        self.env.iter().map(|x| (x.val.clone(), x.version)).collect()
    }

    fn fork(&self) -> Fork {
        let (before, ended) = (self.before.clone(), self.ended.clone());
        Fork { env: self.now(), steps: self.steps, moved: self.moved, before, ended }
    }

    /// Reads one arm by `f`, taken where `cond` is so.
    fn arm<T>(&mut self, fork: &Fork, cond: &Hangs, f: impl FnOnce(&mut Self) -> T) -> (T, Arm) {
        self.arm_of(fork, cond, (true, true), f)
    }

    /// `because`: whether one is here for the want of a good answer, and whether one is behind the choice for that where
    /// this arm ends the body.
    fn arm_of<T>(
        &mut self,
        fork: &Fork,
        cond: &Hangs,
        because: (bool, bool),
        f: impl FnOnce(&mut Self) -> T,
    ) -> (T, Arm) {
        let (left, first) = (self.left.take(), self.first.take());
        for (x, (val, version)) in self.env.iter_mut().zip(&fork.env) {
            (x.val, x.version) = (val.clone(), *version);
        }
        (self.steps, self.moved) = (NONE, fork.moved);
        self.before.clone_from(&fork.before);
        self.ended.clone_from(&fork.ended);
        let way = self.way.clone();
        self.way.under.add(&cond.asked());
        self.way.is_open |= cond.moves.is_some();
        for (holds, of) in [(because.0, &mut self.way.because), (because.1, &mut self.way.else_because)] {
            add(of, if holds { &cond.answered } else { &[] });
        }
        let asked = self.asked.len();
        let out = f(self);
        self.way = way;
        let env = self.now();
        self.env.truncate(fork.env.len());
        let is_keyless = |i: &usize| self.asked[*i].key.is_open();
        let keyless = (asked..self.asked.len()).filter(is_keyless).collect();
        let left = std::mem::replace(&mut self.left, left);
        let first = std::mem::replace(&mut self.first, first);
        let (before, ended) = (std::mem::take(&mut self.before), std::mem::take(&mut self.ended));
        (out, Arm { env, steps: self.steps, first, moved: self.moved, before, ended, left, keyless })
    }

    /// Goes on behind the choice.
    fn join(&mut self, fork: Fork, cond: &Hangs, arms: Vec<Arm>) {
        let mut ended = fork.ended;
        // Where the choice is the same in each try, nobody is behind an arm that ended.
        let goes_on = |a: &&Arm| a.left.is_none() || cond.moves.is_some();
        ended.extend(arms.iter().filter(goes_on).flat_map(|a| &a.ended).copied());
        ended.sort_by_key(|(i, _)| *i);
        ended.dedup_by_key(|(i, _)| *i);
        let known = ended.len();
        if let Some(why) = cond.moves {
            // Two arms that both ask: what one asked has the number of what the other asks.
            let both = arms.iter().filter(|a| !a.keyless.is_empty()).count() > 1;
            for (a, i) in arms.iter().flat_map(|a| a.keyless.iter().map(move |i| (a, *i))) {
                let moved = Moved::Step(self.asked[i].at, why);
                if both {
                    self.asked[i].moved.get_or_insert(moved);
                }
                if a.left.is_some() {
                    ended.push((i, moved));
                }
            }
        }
        let is_end = arms.iter().all(|a| a.left.is_some());
        if is_end {
            self.left = self.left.max(arms.iter().filter_map(|a| a.left).max());
        }
        let on: Vec<Arm> = arms.into_iter().filter(|a| a.left.is_none() || is_end).collect();
        for (i, x) in self.env.iter_mut().enumerate() {
            let (val, version) = &fork.env[i];
            (x.val, x.version) = if on.iter().all(|a| a.env[i].1 == *version) {
                (val.clone(), *version)
            } else {
                self.versions += 1;
                (Val::either(cond, on.iter().map(|a| a.env[i].0.clone()).collect()), self.versions)
            };
        }
        self.before = fork.before;
        on.iter().for_each(|a| add(&mut self.before, &a.before));
        let is_even = on.iter().all(|a| a.steps == on[0].steps && a.steps.is_exact);
        let n = fork.steps.n + on.first().map_or(0, |a| a.steps.n);
        self.steps = Count { n, is_exact: fork.steps.is_exact && is_even };
        self.first = self.first.or(on.iter().find_map(|a| a.first));
        let within = on.iter().find_map(|a| a.moved);
        let here = cond.moves.filter(|_| !is_even).and_then(|why| {
            // The step that only some tries do stands in the arm that has more.
            let most = on.iter().filter(|a| a.first.is_some()).max_by_key(|a| (!a.steps.is_exact, a.steps.n));
            Some(Moved::Step(most?.first?, why))
        });
        self.moved = fork.moved.or(within).or(here).or(ended.get(known).map(|(_, moved)| *moved));
        self.ended = ended;
    }

    /// The steps of `f` have numbers of their own, below that of the one that they are together.
    fn block_of_steps<T>(&mut self, at: Span, f: impl FnOnce(&mut Self) -> T) -> T {
        self.one_step(at);
        let (steps, first, moved, slips) = (self.steps, self.first, self.moved, self.slips);
        let ended = std::mem::take(&mut self.ended);
        self.steps = NONE;
        let out = f(self);
        (self.steps, self.first, self.moved, self.slips) = (steps, first, moved, slips);
        self.ended = ended;
        out
    }

    // ---- states ----

    /// What `state` holds when it is looked at.
    fn state(&self, state: StateId, at: Span) -> Hangs {
        if !self.w.written.contains(&state) {
            return Hangs::default();
        }
        // What the task writes itself may be another in each pass of a loop.
        let by_pass = self.loops > 0 && self.own.iter().any(|x| x.is_of(state));
        Hangs { by_pass, ..Hangs::on(Why::may(What::State(state), self.at(at))) }
    }

    /// A step writes to the entry `key`: which one that is in the next try.
    fn entry(&mut self, state: StateId, key: &Val) {
        if let (Some(why), Some((rule, at))) = (key.hangs.moves, self.step)
            && matches!(why.what, What::Drawn | What::Time)
            && why.is_sure
            && self.assumed == 0
        {
            self.again.push(Again { rule, at, why, does: Does::Writes(state) });
        }
    }

    // ---- statements ----

    fn block(&mut self, b: &'p Block) {
        let mark = self.env.len();
        for s in &b.stmts {
            self.stmt(s);
        }
        self.env.truncate(mark);
    }

    fn stmt(&mut self, s: &'p Stmt) {
        match &s.kind {
            StmtKind::Let { name, mutable, value, .. } => {
                let val = self.expr(value);
                let written = (!mutable).then(|| self.at(value.span));
                self.env.push(Local { written, ..local(*name, val) });
            }
            StmtKind::Assign { place, value } => {
                let val = self.expr(value);
                let mut val = self.stored(val, value);
                // `sum = sum + n` is of all of them, and of none.
                if let PlaceRoot::Local { name, .. } = &place.root
                    && mentions(self.p, value, *name)
                {
                    val.hangs = Hangs { moves: val.hangs.moves.or(val.hangs.chosen), chosen: None, ..val.hangs };
                }
                self.assign(place, val, value.span);
            }
            StmtKind::Mutate { place, op, args } => {
                let mut vals = Vec::new();
                for x in args {
                    let val = self.expr(x);
                    vals.push(self.stored(val, x));
                }
                if let (PlaceRoot::State(state), MutOp::Insert, [key, ..]) = (&place.root, op, &vals[..]) {
                    self.entry(*state, key);
                }
                let gone = vals.first().and_then(|x| x.written.clone()).filter(|_| *op == MutOp::Remove);
                match gone {
                    Some(Written::Text(name)) if self.leaves_all_but(&name, place) => {}
                    _ => self.changes(place, &Val::made(&vals)),
                }
            }
            StmtKind::MemberCall { place, args, .. } => {
                let vals: Vec<Val> = args.iter().map(|x| self.expr(&x.value)).collect();
                self.changes(place, &Val::made(&vals));
            }
            StmtKind::Expr(e) | StmtKind::Assert(e) => {
                self.expr(e);
            }
            StmtKind::Return(e) => {
                let val = e.as_ref().map_or_else(Val::default, |e| self.expr(e));
                let under = self.way.under.clone().with(&self.cut.under);
                self.gives.push((val, under.clone()));
                self.cut.under = under;
                add(&mut self.cut.because, &self.way.else_because);
                self.left = Some(Left::Returns);
            }
            StmtKind::For { var, iter, body } => {
                let items = self.expr(iter);
                let item = self.told_from_others(self.item_of(&items, *var, iter, body), iter);
                // Whoever goes over an answer has one.
                let cond = Hangs { answered: Vec::new(), ..items.hangs };
                self.passes(iter.span, cond.clone(), &assigned(self.p, body), &mut |t| {
                    t.env.push(Local { given: Some(iter.span), ..local(*var, item.clone()) });
                    t.way(&cond, &[Part::Block(body)], 0, false);
                    cond.clone()
                });
            }
            StmtKind::While { cond, body } => {
                let mark = self.env.len();
                let first = self.expr(cond).hangs;
                self.passes(cond.span, first.clone(), &assigned(self.p, body), &mut |t| {
                    t.way(&first, &[Part::Block(body)], 0, false);
                    t.expr(cond).hangs
                });
                self.env.truncate(mark);
            }
            StmtKind::If { cond, then, els } => {
                self.on_condition(cond, Part::Block(then), els.as_ref().map_or(Part::Nothing, Part::Block));
            }
            StmtKind::Match { scrutinee, arms } => {
                self.on_match(scrutinee, arms.iter().map(|a| (&a.pattern, Part::Block(&a.body))).collect());
            }
            StmtKind::Expect { subject, .. } => {
                self.expr(subject);
            }
        }
    }

    /// Whether whoever comes into the arm of `Ok(..)` or `Err(..)` wants for a good answer, and whether one does behind the
    /// choice where that arm ends the body.
    fn wants(&self, pattern: &Pattern) -> (bool, bool) {
        match pattern {
            Pattern::Variant { ty, tag, .. } if *ty == self.p.result_type => (*tag != OK_TAG, *tag == OK_TAG),
            _ => (true, true),
        }
    }

    /// The same of a condition, where it holds: `x is Ok(_)`.
    fn asks_for(&self, cond: &Expr) -> (bool, bool) {
        match &cond.kind {
            ExprKind::Is { pattern, .. } => self.wants(pattern),
            ExprKind::Unary(UnOp::Not, x) => {
                let (yes, no) = self.asks_for(x);
                (no, yes)
            }
            _ => (true, true),
        }
    }

    fn assign(&mut self, place: &'p Place, val: Val, at: Span) {
        let at = self.at(at);
        let PlaceRoot::Local { name, .. } = &place.root else { return self.changes(place, &val) };
        let key = match place.path.as_slice() {
            [] => None,
            [PlaceStep::Index(key)] => Some(self.expr(key)),
            _ => return self.changes(place, &val),
        };
        self.versions += 1;
        let version = self.versions;
        let val = val.of_any();
        let Some(x) = self.env.iter_mut().rev().find(|x| x.name == *name) else { return };
        x.version = version;
        let Some(key) = key else {
            (x.val, x.written, x.given) = (val, Some(at), None);
            return;
        };
        x.val.hangs.add(&key.hangs);
        x.val.hangs.add(&val.hangs);
        (x.written, x.given) = (None, None);
        match (key.written, &mut x.val.parts) {
            (Some(Written::Text(key)), Parts::Entries(entries)) => entries.put(key, Val { at: Some(at), ..val }),
            (_, parts) => *parts = Parts::Unknown,
        }
    }

    /// The entry `gone` is taken out of a map: whether `place` is a `var` whose other entries are known.
    fn leaves_all_but(&mut self, gone: &str, place: &Place) -> bool {
        let (PlaceRoot::Local { name, .. }, []) = (&place.root, &place.path[..]) else { return false };
        let Some(x) = self.env.iter_mut().rev().find(|x| x.name == *name) else { return false };
        let Parts::Entries(entries) = &mut x.val.parts else { return false };
        entries.named.retain(|x| x.name != gone);
        self.versions += 1;
        (x.version, x.written, x.given) = (self.versions, None, None);
        true
    }

    /// Something is done to `place`, by what `more` says.
    fn changes(&mut self, place: &'p Place, more: &Val) {
        let mut more = more.part();
        for step in &place.path {
            if let PlaceStep::Index(key) = step {
                let key = self.expr(key);
                if let PlaceRoot::State(state) = place.root {
                    self.entry(state, &key);
                }
                more.hangs.add(&key.hangs);
            }
        }
        if let (PlaceRoot::State(_), Some((rule, at))) = (&place.root, self.step)
            // What it reads there itself is asked of the rule, and one with a key does it once.
            && self.p.rule(rule).idempotent.is_none()
            && let Some(why) = more.hangs.own.or(self.way.under.own)
        {
            self.moved_on(rule, at, why);
        }
        self.versions += 1;
        let version = self.versions;
        if let PlaceRoot::Local { name, .. } = &place.root
            && let Some(x) = self.env.iter_mut().rev().find(|x| x.name == *name)
        {
            *x = Local { version, ..local(*name, Val::made([&x.val, &more])) };
        }
    }

    /// The names that `pattern` gives to parts of `val`.
    fn bind(&mut self, pattern: &'p Pattern, val: &Val) {
        match pattern {
            Pattern::Bind(name, at) => {
                let is = val.is.clone().or(Some(Which::Name(*at, 0)));
                self.env.push(local(*name, Val { is, ..val.clone() }));
            }
            Pattern::Variant { args, .. } => {
                for (i, a) in args.iter().enumerate() {
                    let part = a.name.as_ref().map_or_else(|| format!("#{i}"), String::clone);
                    self.bind(&a.pattern, &val.field(&part));
                }
            }
            Pattern::Record { args, .. } => {
                for a in args {
                    let part = a.name.as_ref().map_or_else(|| val.part(), |name| val.its_field(Name::new(name)));
                    let spot = part.spot.clone();
                    let part = val.hangs.pick.map_or(part.clone(), |why| self.own_value(part, spot, why.at));
                    self.bind(&a.pattern, &part);
                }
            }
            Pattern::Failure { args, .. } | Pattern::Call { args, .. } => {
                for a in args {
                    let part = a.name.as_ref().map_or_else(|| val.part(), |name| val.field(name));
                    self.bind(&a.pattern, &part);
                }
            }
            Pattern::Tuple(parts, _) => {
                for (i, x) in parts.iter().enumerate() {
                    self.bind(x, &val.field(&format!("#{i}")));
                }
            }
            Pattern::Value(x) => {
                self.expr(x);
            }
            Pattern::Wild | Pattern::Range { .. } => {}
        }
    }
}

fn mentions(p: &Program, e: &Expr, name: Name) -> bool {
    let mut found = false;
    walk_expr(p, e, &mut |x| found |= matches!(&x.kind, ExprKind::Local(of) if *of == name));
    found
}

fn local(name: Name, val: Val) -> Local {
    Local { name, val, written: None, given: None, version: 0 }
}

/// The locals that a body changes.
fn assigned(p: &Program, body: &Block) -> BTreeSet<Name> {
    let mut out = BTreeSet::new();
    let mut root = |place: &Place| {
        if let PlaceRoot::Local { name, .. } = &place.root {
            out.insert(*name);
        }
    };
    walk_stmts_in_block(p, body, &mut |s| match &s.kind {
        StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } | StmtKind::MemberCall { place, .. } => {
            root(place)
        }
        _ => {}
    });
    walk_block(p, body, &mut |x| {
        if let ExprKind::Borrow { mutable: true, place } = &x.kind {
            root(place);
        }
    });
    out
}
