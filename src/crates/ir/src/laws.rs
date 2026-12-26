//! What the form of a law decides: whether one look at a whole trace is enough, and which laws say where the traces of
//! a law may start. The engine and the lowering of the LIR both ask here; a printed runner is told.

use crate::expr::*;
use crate::ids::*;
use crate::program::*;
use crate::refs::{RefKind, Refs, Target};
use crate::ty::{TraceSet, Ty};
use crate::visit::{reaches_foreign, walk_expr};
use std::collections::{BTreeMap, BTreeSet};

/// Whether a law that holds of a trace holds of every prefix of it.
///
/// True of `t.steps.all(..)`, `t.states.all(..)` and those joined by `and`, where what is asked of each step or state
/// does not mention the trace: a prefix has fewer of them and the same ones. Any other law is judged on each prefix.
pub fn whole_decides(p: &Program, l: LawId) -> bool {
    asks_each(p, p.law(l)).is_some()
}

/// The laws whose `false` on a world keeps the traces of `l` from starting there, in the order they are asked.
///
/// A law over single states, `t.states.all(..)` or some joined by `and`, says of `l` itself what holds before each
/// step, so `l` rests on itself: with the initial world and every step of its rules checked, that is induction. It says
/// it of the traces of another law only when every rule that may be called from outside and writes what it reads is one it
/// traces, or writes it through those alone, else a rule it never looked at may lead to the world it rules out; and only
/// when both trace a rule of one module, wherever the laws themselves are written. A law with a `@given` speaks of what one world leads to, and
/// says it of no start.
pub fn narrowing(p: &Program, l: LawId) -> Vec<LawId> {
    Narrowing::of(p).by(l)
}

/// [`narrowing`] for whoever asks it of many laws: what the answers share is worked out once.
#[derive(Clone, Debug)]
pub struct Narrowing {
    /// The modules a law traces, and whether it speaks of single states, and is inductive. By law.
    laws: Vec<(BTreeSet<ModuleId>, bool, bool)>,
}

impl Narrowing {
    pub fn of(p: &Program) -> Self {
        let (refs, mut written) = (Refs::of(p), None);
        let laws = laws(p).map(|l| {
            // What holds of all that one world leads to says nothing of a world somewhere else.
            let alone = p.law(l).given.is_empty() && speaks_of_states(p, l);
            let inductive = alone && keeps(&refs, l, written.get_or_insert_with(|| all_writes(&refs)));
            (traced_modules(p, l), alone, inductive)
        });
        Narrowing { laws: laws.collect() }
    }

    pub fn by(&self, l: LawId) -> Vec<LawId> {
        let Some((modules, ..)) = self.laws.get(l.index()) else { return Vec::new() };
        let narrows = |(k, (of_k, alone, inductive)): (usize, &(BTreeSet<ModuleId>, bool, bool))| {
            let k = LawId(next_id(k));
            (*alone && (k == l || *inductive && !modules.is_disjoint(of_k))).then_some(k)
        };
        self.laws.iter().enumerate().filter_map(narrows).collect()
    }
}

/// The rules whose calls may build the world a trace of `set` starts from, where no `@given` says what it is: every rule beside the traced ones and those
/// they cause, except one that can reach a `foreign` body (only a backend runs it; a traced rule that reaches one still
/// blocks), one that an event of the program or the time calls, a task, whose steps would come later, and one that `set`
/// does not trace and only rules call ([`from_outside`]).
pub fn start_rules(p: &Program, set: &TraceSet) -> Vec<RuleId> {
    let (heard, timed, outside) = (heard(p, &p.emitted()), by_time(p), from_outside(p));
    let called = |r: &RuleId| !heard.contains(r) && !timed.contains(r) && *r != p.core.ids.crash;
    let starts =
        |r: &RuleId| p.rule(*r).kind == RuleKind::Rule && called(r) && (set.rules.contains(r) || outside.contains(r));
    beside(p, &p.caused_by(set)).filter(|r| starts(r) && !reaches_foreign(p, *r)).collect()
}

/// The rules that somebody outside the rules may call: `pub`, with a trigger, named by an app, or called by no other rule
/// or task: a test asks about that one, or it is still to be used. So is each of some that call only one another, where no
/// other rule comes to them. Every other is only ever called inside another, which says with what, and when: it leads to
/// no world of its own.
pub fn from_outside(p: &Program) -> BTreeSet<RuleId> {
    outside(&Refs::of(p))
}

fn outside(refs: &Refs<'_>) -> BTreeSet<RuleId> {
    let p = refs.p;
    let inner: BTreeSet<RuleId> =
        rules(p).flat_map(|caller| calls(refs, caller).into_iter().filter(move |to| *to != caller)).collect();
    let shown: BTreeSet<DeclRef> = p.apps.iter().flat_map(|a| a.named()).collect();
    let is_open = |r: &RuleId| p.rule(*r).info.is_pub || !p.rule(*r).triggers.is_empty();
    let mut out: BTreeSet<RuleId> =
        rules(p).filter(|r| is_open(r) || !inner.contains(r) || shown.contains(&DeclRef::Rule(*r))).collect();
    // What none of these comes to is called in a ring, or behind one. Of a ring nobody says which rule is called first.
    let found = reached(refs, &out);
    let left: BTreeMap<RuleId, BTreeSet<RuleId>> =
        rules(p).filter(|r| !found.contains(r)).map(|r| (r, reached(refs, &BTreeSet::from([r])))).collect();
    let is_behind = |r: &RuleId, from: &RuleId| left[from].contains(r) && !left[r].contains(from);
    out.extend(left.keys().filter(|r| !left.keys().any(|from| is_behind(r, from))));
    out
}

/// The rules and tasks that a rule calls itself.
fn calls(refs: &Refs<'_>, r: RuleId) -> BTreeSet<RuleId> {
    let all = refs.by(DeclRef::Rule(r));
    let called = all.iter().filter_map(|x| match (x.kind, x.to) {
        (RefKind::Calls, Target::Decl(DeclRef::Rule(to))) => Some(to),
        _ => None,
    });
    called.collect()
}

/// These rules, and those that they call, and so on.
fn reached(refs: &Refs<'_>, from: &BTreeSet<RuleId>) -> BTreeSet<RuleId> {
    let (mut out, mut todo) = (from.clone(), from.clone());
    while let Some(r) = todo.pop_first() {
        todo.extend(calls(refs, r).into_iter().filter(|to| out.insert(*to)));
    }
    out
}

/// The traced rules that a trace calls: not one that listens to an event which the trace emits, which runs when the
/// event does, with what it carries; not one that a timer calls, and not `crash`, which is no call.
pub fn called(p: &Program, set: &TraceSet) -> Vec<RuleId> {
    let emitted = p.caused_by(set).into_iter().flat_map(|r| p.emitted_by(r)).collect();
    let (heard, timed) = (heard(p, &emitted), by_time(p));
    let called = |r: &RuleId| !heard.contains(r) && !timed.contains(r) && *r != p.core.ids.crash;
    set.rules.iter().copied().filter(called).collect()
}

/// What a program is about: the values that key some of its states and that its rules are called with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thing {
    /// The states that are a `Map` by one, or a `Set` of them.
    pub states: Vec<StateId>,
    /// The parameters that take one, each by its rule and its number.
    pub params: Vec<(RuleId, usize)>,
}

/// The things of `called`, a type after the other in the order of the parameters, where `param` and `state` say the labels
/// of a place. One under a label holds none: no other may show what is there.
pub fn things(
    p: &Program,
    called: &[RuleId],
    param: impl Fn(&Param) -> LabelSet,
    state: impl Fn(&StateDecl) -> LabelSet,
) -> Vec<Thing> {
    let mut out: Vec<(&Ty, Thing)> = Vec::new();
    for r in called {
        for (i, x) in p.rule(*r).params.iter().enumerate().filter(|(_, x)| param(x) == LabelSet::NONE) {
            if let Some((_, thing)) = out.iter_mut().find(|(ty, _)| **ty == x.ty) {
                thing.params.push((*r, i));
                continue;
            }
            let by = |s: &StateDecl| {
                matches!(&s.ty, Ty::Map(key, _) | Ty::Set(key) if **key == x.ty) && state(s) == LabelSet::NONE
            };
            let states: Vec<StateId> =
                (0..).map(StateId).zip(&p.states).filter(|(_, s)| by(s)).map(|(id, _)| id).collect();
            if !states.is_empty() {
                out.push((&x.ty, Thing { states, params: vec![(*r, i)] }));
            }
        }
    }
    out.into_iter().map(|(_, thing)| thing).collect()
}

/// The rules that a timer calls.
fn by_time(p: &Program) -> BTreeSet<RuleId> {
    p.timers().into_iter().map(|(r, ..)| r).collect()
}

/// Who listens to one of `events`.
fn heard(p: &Program, events: &BTreeSet<EventId>) -> BTreeSet<RuleId> {
    events.iter().flat_map(|e| p.event(*e).listeners.iter().map(|l| l.rule)).collect()
}

/// Every rule of the modules that own the traced rules.
pub fn beside(p: &Program, traced: &[RuleId]) -> impl Iterator<Item = RuleId> {
    let modules: BTreeSet<ModuleId> = traced.iter().map(|r| p.rule(*r).info.module).collect();
    rules(p).filter(move |r| modules.contains(&p.rule(*r).info.module))
}

/// The rules that may be called from outside and write a state of `states`, themselves or through what they call.
pub fn writers(p: &Program, states: &BTreeSet<StateId>) -> Vec<RuleId> {
    rules(p).zip(all_writes(&Refs::of(p))).filter(|(_, w)| !w.is_disjoint(states)).map(|(r, _)| r).collect()
}

/// The same of each state by itself. The whole program is gone through once, however many they are.
pub fn writers_of_each(p: &Program, states: &BTreeSet<StateId>) -> BTreeMap<StateId, Vec<RuleId>> {
    let mut out: BTreeMap<StateId, Vec<RuleId>> = states.iter().map(|s| (*s, Vec::new())).collect();
    if out.is_empty() {
        return out;
    }
    for (r, written) in rules(p).zip(all_writes(&Refs::of(p))) {
        written.intersection(states).for_each(|s| out.entry(*s).or_default().push(r));
    }
    out
}

/// The states that `e` reads, itself or in what it calls.
pub fn asked(p: &Program, e: &Expr) -> BTreeSet<StateId> {
    let refs = Refs::of(p);
    let (mut out, mut todo) = (BTreeSet::new(), Vec::new());
    walk_expr(p, e, &mut |x| match &x.kind {
        ExprKind::State(s) => {
            out.insert(*s);
        }
        ExprKind::Call { callee: Callee::Fn(f), .. } => todo.push(DeclRef::Fn(*f)),
        _ => {}
    });
    let mut seen: BTreeSet<DeclRef> = todo.iter().copied().collect();
    while let Some(d) = todo.pop() {
        for r in refs.by(d).iter() {
            match r.to {
                Target::Decl(DeclRef::State(s)) => {
                    out.insert(s);
                }
                Target::Decl(to @ DeclRef::Fn(_)) if seen.insert(to) => todo.push(to),
                _ => {}
            }
        }
    }
    out
}

/// The rules that may be called from outside and write what a law over single states reads: who breaks it is one of them,
/// or time.
pub fn may_break(p: &Program, l: LawId) -> Vec<RuleId> {
    states_read(p, l).map(|read| writers(p, &read)).unwrap_or_default()
}

/// For each of `states` the rules that `Trace[lines]` calls: those from outside that write it themselves, or through what
/// they call, start or emit.
pub(crate) fn traced_writers(p: &Program, states: &BTreeSet<StateId>) -> BTreeMap<StateId, Vec<RuleId>> {
    let mut out: BTreeMap<StateId, Vec<RuleId>> = BTreeMap::new();
    if states.is_empty() {
        return out;
    }
    let refs = Refs::of(p);
    for r in outside(&refs) {
        let caused = p.caused_by(&TraceSet { rules: vec![r], writers: Vec::new() });
        let written: BTreeSet<StateId> = caused.into_iter().flat_map(|r| writes(&refs, r)).collect();
        written.intersection(states).for_each(|s| out.entry(*s).or_default().push(r));
    }
    out
}

/// The rules that a user, a timer or an event calls and that write a state, but that no law runs: none names it in its
/// `Trace[..]`, and nothing that one names calls, starts or causes it. Each with what it writes.
pub fn without_a_law(p: &Program) -> Vec<(RuleId, BTreeSet<StateId>)> {
    let refs = Refs::of(p);
    let traced = laws(p).flat_map(|l| p.law(l).trace().map(|(_, set)| p.caused_by(set)).unwrap_or_default());
    let runs = reached(&refs, &traced.collect());
    let is_asked = |r: &RuleId| {
        let RuleDecl { info, triggers, .. } = p.rule(*r);
        (info.is_pub || !triggers.is_empty()) && p.module(info.module).library.is_none() && !runs.contains(r)
    };
    let found = rules(p).filter(is_asked).map(|r| (r, writes(&refs, r)));
    found.filter(|(_, writes)| !writes.is_empty()).collect()
}

/// What a call of each rule writes, by rule. Nothing for one that only others call: what it writes they write, and each
/// of them is asked itself.
fn all_writes(refs: &Refs<'_>) -> Vec<BTreeSet<StateId>> {
    let outside = outside(refs);
    rules(refs.p).map(|r| if outside.contains(&r) { writes(refs, r) } else { BTreeSet::new() }).collect()
}

/// Whether a law over single states is kept by every rule that could break it, if it holds at all: it traces every
/// rule that may be called from outside and writes a state it reads, but those that only call a traced one for it. And
/// time passes in its traces where time alone moves something it reads.
fn keeps(refs: &Refs<'_>, l: LawId, written: &[BTreeSet<StateId>]) -> bool {
    let p = refs.p;
    let Some(reads) = states_read(p, l) else { return false };
    if !p.moved_by_time().is_disjoint(&reads) && !p.law(l).trace().is_some_and(|(_, set)| p.is_timed(set)) {
        return false;
    }
    let traced = p.law(l).trace().map(|(_, set)| &set.rules[..]).unwrap_or_default();
    let by_others = |r: RuleId| !traced.contains(&r) && !only_calls(refs, r, traced, &reads);
    rules(p).zip(written).all(|(r, writes)| writes.is_disjoint(&reads) || !by_others(r))
}

/// Whether what a call of `r` does to the states `read` is done by the `traced` rules that it calls, each in a world
/// where a trace could call it too: what `r` writes besides is neither read nor written by them, and not among `read`.
fn only_calls(refs: &Refs<'_>, r: RuleId, traced: &[RuleId], read: &BTreeSet<StateId>) -> bool {
    let (mut besides, mut touched) = (BTreeSet::new(), read.clone());
    let mut todo = vec![(DeclRef::Rule(r), false)];
    let mut seen: BTreeSet<(DeclRef, bool)> = todo.iter().copied().collect();
    while let Some((d, is_traced)) = todo.pop() {
        for x in refs.by(d).iter() {
            match (x.kind, x.to) {
                (RefKind::Reads | RefKind::Writes, Target::Decl(DeclRef::State(s))) if is_traced => {
                    touched.insert(s);
                }
                (RefKind::Writes, Target::Decl(DeclRef::State(s))) => {
                    besides.insert(s);
                }
                (RefKind::Calls, Target::Decl(to)) => {
                    let next = (to, is_traced || matches!(to, DeclRef::Rule(r) if traced.contains(&r)));
                    if seen.insert(next) {
                        todo.push(next);
                    }
                }
                _ => {}
            }
        }
    }
    besides.is_disjoint(&touched)
}

/// The rules that may be called from outside and write one of `states`, where neither they nor the rules of `shown` that
/// they call say what becomes of it: who shows something of the steps of `shown` has shown nothing of these.
pub fn write_beside(p: &Program, states: &BTreeSet<StateId>, shown: &[RuleId]) -> Vec<RuleId> {
    let refs = Refs::of(p);
    let is_beside = |r: &RuleId| !shown.contains(r) && !only_calls(&refs, *r, shown, states);
    let written = rules(p).zip(all_writes(&refs)).filter(|(_, w)| !w.is_disjoint(states));
    written.map(|(r, _)| r).filter(is_beside).collect()
}

/// The laws that say what every world the program reaches is: over single states, and kept by every rule that could
/// break them.
pub fn of_every_world(p: &Program) -> Vec<LawId> {
    let refs = Refs::of(p);
    let written = all_writes(&refs);
    laws(p).filter(|l| keeps(&refs, *l, &written)).collect()
}

/// Whether a world that was stored must meet the law: it says what every world the program reaches is, and says it
/// without another parameter.
pub fn binds_stored(p: &Program, l: LawId) -> bool {
    let refs = Refs::of(p);
    p.law(l).params.len() == 1 && p.law(l).given.is_empty() && keeps(&refs, l, &all_writes(&refs))
}

fn laws(p: &Program) -> impl Iterator<Item = LawId> {
    (0..p.laws.len()).map(|i| LawId(next_id(i)))
}

fn rules(p: &Program) -> impl Iterator<Item = RuleId> {
    (0..p.rules.len()).map(|i| RuleId(next_id(i)))
}

/// The modules whose rules make steps in the traces of the law, those that another step causes included.
fn traced_modules(p: &Program, l: LawId) -> BTreeSet<ModuleId> {
    let shown = p.law(l).trace().map(|(_, set)| p.caused_by(set)).unwrap_or_default();
    shown.into_iter().map(|r| p.rule(r).info.module).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Steps,
    States,
}

/// What a law asks of the time after the last step of its trace: for how long each `t.within(d, ..)` looks, and `None`
/// for each `t.eventually(..)`, which looks until nothing can change any more. Empty: it asks nothing.
pub fn looks_ahead(p: &Program, l: LawId) -> Vec<Option<&Expr>> {
    let mut found = Vec::new();
    walk_expr(p, &p.law(l).body, &mut |x| {
        if let ExprKind::Liveness { within, .. } = &x.kind {
            found.push(within.as_deref());
        }
    });
    found
}

/// Whether a law says by when something comes, `t.within(d, ..)`: time passes in its traces only while nothing waits.
/// Else what a task or a listener does would come too late for every `d`: no trace has to let it have its turn.
pub fn is_prompt(p: &Program, l: LawId) -> bool {
    looks_ahead(p, l).iter().any(Option::is_some)
}

/// What a law asks of each step and of each state, when it asks nothing else and that does not mention the trace. `None`
/// for one that compares two runs, whatever it asks.
pub fn asks_each<'p>(p: &'p Program, law: &'p LawDecl) -> Option<Vec<(Part, &'p Lambda)>> {
    if law.is_of_pairs() {
        return None;
    }
    let trace = &law.params[law.trace()?.0].name;
    let mut asked = Vec::new();
    let mut parts = vec![&law.body];
    while let Some(e) = parts.pop() {
        match &e.kind {
            ExprKind::Binary(BinOp::And, a, b) => parts.extend([&**b, &**a]),
            ExprKind::Method { recv, name, args } if name == "all" => {
                let ExprKind::Prop { recv, name } = &recv.kind else { return None };
                let part = match name.as_str() {
                    "steps" => Part::Steps,
                    "states" => Part::States,
                    _ => return None,
                };
                let ([Arg { value, .. }], true) = (&args[..], is_local(recv, trace)) else { return None };
                let ExprKind::Lambda(asks) = &value.kind else { return None };
                let mut mentioned = false;
                walk_expr(p, value, &mut |x| {
                    mentioned |= is_local(x, trace) || matches!(x.kind, ExprKind::Liveness { .. });
                });
                if mentioned {
                    return None;
                }
                asked.push((part, p.lambda(*asks)));
            }
            _ => return None,
        }
    }
    Some(asked)
}

/// Nothing shadows, so a name is one thing everywhere in a law.
pub fn is_local(e: &Expr, name: &str) -> bool {
    matches!(&e.kind, ExprKind::Local(n) if n == name)
}

fn speaks_of_states(p: &Program, l: LawId) -> bool {
    asks_each(p, p.law(l)).is_some_and(|asked| asked.iter().all(|(part, _)| *part == Part::States))
}

/// The states that a law over single states reads; `None` for another law.
fn states_read(p: &Program, l: LawId) -> Option<BTreeSet<StateId>> {
    let asked = asks_each(p, p.law(l))?;
    let mut out = BTreeSet::new();
    for (part, asks) in asked {
        if part != Part::States {
            return None;
        }
        out.extend(read_of(p, p.law(l).info.module, asks));
    }
    Some(out)
}

/// The states `asks`, written in module `m`, reads of the world it is given. A world that goes anywhere whole counts
/// as read whole.
fn read_of(p: &Program, m: ModuleId, asks: &Lambda) -> BTreeSet<StateId> {
    let every = || (0..p.states.len()).map(|i| StateId(next_id(i)));
    let ([world], LambdaBody::Expr(body)) = (&asks.params[..], &asks.body) else { return every().collect() };
    // Of a module that is named, `w.board.tasks`, every state counts.
    let named = |s: &StateId, name: &str| {
        let info = &p.state(*s).info;
        info.name == *name || p.module(info.module).name.rsplit('.').next() == Some(name)
    };
    let (mut worlds, mut parts) = (0, 0);
    let mut out = BTreeSet::new();
    walk_expr(p, body, &mut |x| {
        worlds += usize::from(is_local(x, world));
        let read: Vec<StateId> = match &x.kind {
            ExprKind::Prop { recv, name } if is_local(recv, world) => {
                let of: Vec<StateId> = every().filter(|s| named(s, name)).collect();
                // `w.values`: the world stands for the one state of its module.
                if of.is_empty() { p.only_state(m).into_iter().collect() } else { of }
            }
            ExprKind::Index { recv, .. } | ExprKind::Method { recv, .. } if is_local(recv, world) => {
                p.only_state(m).into_iter().collect()
            }
            _ => return,
        };
        parts += usize::from(!read.is_empty());
        out.extend(read);
    });
    if parts < worlds { every().collect() } else { out }
}

/// The states a call of `r` writes, itself or through what it calls.
pub(crate) fn writes(refs: &Refs<'_>, r: RuleId) -> BTreeSet<StateId> {
    let mut out = BTreeSet::new();
    let mut seen = BTreeSet::from([DeclRef::Rule(r)]);
    let mut todo = vec![DeclRef::Rule(r)];
    while let Some(d) = todo.pop() {
        for r in refs.by(d).iter() {
            match (r.kind, r.to) {
                (RefKind::Writes, Target::Decl(DeclRef::State(s))) => {
                    out.insert(s);
                }
                (RefKind::Calls, Target::Decl(to)) if seen.insert(to) => todo.push(to),
                _ => {}
            }
        }
    }
    out
}
