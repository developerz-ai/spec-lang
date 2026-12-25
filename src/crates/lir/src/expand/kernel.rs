//! What waits and what falls due, as states, functions and rules of the program (`README.md`, In the LIR).

use super::Tick;
use super::flows::{self, Places};
use super::make::{At, Cases, Making, Named, Shape, flat, id32, named, place, step};
use super::runs::{self, Runs};
use crate::node::*;
use crate::program::*;
use crate::{LTy, Prim};
use spec_lang_ir::{EventId, Exhausted, FnId, RuleId, StateId, TypeId};

/// The time of the world.
#[derive(Clone, Copy, Debug)]
pub(super) struct Clock {
    now: StateId,
}

impl Clock {
    pub(super) fn make(m: &mut Making<'_>, at: At) -> Clock {
        let zero = at.e(ExprKind::Int(0), LTy::Time);
        Clock { now: m.state(at, "now", LTy::Time, Some(zero)) }
    }

    pub(super) fn now(self, at: At) -> Expr {
        at.state(self.now, &LTy::Time)
    }
}

/// The states that a commit counts and asks in.
pub(super) struct Queue {
    pub(super) clock: Clock,
    pub(super) counters: (StateId, Shape),
    queue: StateId,
    queued: Shape,
    item: Cases,
    waits: Vec<Wait>,
}

/// Who waits for an event, or for the end of a run.
struct Asks {
    rule: RuleId,
    params: Vec<Named>,
    wait: Wait,
}

/// The rule of a call that a run leaves behind, and which of its parameters the task gives: the others take their defaults.
fn told(x: &Exhausted) -> (RuleId, Vec<bool>) {
    (x.rule, x.args.iter().map(Option::is_some).collect())
}

impl Queue {
    /// One variant of an item for each listener of each event, then one for each rule that a run leaves behind.
    pub(super) fn make(m: &mut Making<'_>, at: At, clock: Clock) -> Queue {
        let ints = ["commits", "starts", "ids", "seed", "words"].map(|n| named(n, LTy::Int));
        let counters = m.record(at, "Counters", ints.to_vec());
        let zeros = at.record(&counters, vec![at.int(0); 5]);
        let state = m.state(at, "counters", counters.ty(), Some(zeros));

        let mut asks = Vec::new();
        for (e, event) in (0..).map(EventId).zip(&m.lir.events) {
            for l in &event.listeners {
                let given = l.args.iter().map(Option::is_some).collect();
                let wait = Wait { event: Some(e), rule: l.rule, given };
                asks.push((l.rule, wait));
            }
        }
        // Two tasks may tell one rule different things.
        let mut left: Vec<(RuleId, Vec<bool>)> = Vec::new();
        for retry in m.lir.rules.iter().filter_map(|r| r.task.as_ref()).flat_map(|t| &t.retry) {
            left.extend(retry.exhausted.as_ref().map(told).filter(|x| !left.contains(x)));
        }
        for (rule, given) in left {
            asks.push((rule, Wait { event: None, rule, given }));
        }
        let asks: Vec<Asks> = asks
            .into_iter()
            .map(|(rule, wait)| {
                let params = m.lir.rule(rule).params.iter().zip(&wait.given).filter(|(_, given)| **given);
                Asks { rule, params: params.map(|(p, _)| (p.name.clone(), p.ty.clone())).collect(), wait }
            })
            .collect();
        let name = |a: &Asks| {
            let from = a.wait.event.map_or("left".to_string(), |e| flat(&m.lir.event(e).info));
            format!("{from}_{}", flat(&m.lir.rule(a.rule).info))
        };
        let mut variants: Vec<(String, Vec<Named>)> = Vec::new();
        for a in &asks {
            let name = upper(&name(a));
            let same = variants.iter().filter(|(n, _)| n.trim_end_matches('_') == name).count();
            variants.push((name + &"_".repeat(same), a.params.clone()));
        }
        let item = m.sum(at, "Item", variants);
        let queued = m.record(at, "Queued", vec![named("commit", LTy::Int), named("item", item.ty())]);
        let queue = m.state(at, "queue", LTy::list(queued.ty()), None);
        let waits = asks.into_iter().map(|a| a.wait).collect();
        Queue { clock, counters: (state, counters), queue, queued, item, waits }
    }

    pub(super) fn count(&self, at: At, name: &str) -> Expr {
        at.field(&self.counters.1, at.state(self.counters.0, &self.counters.1.ty()), name)
    }

    pub(super) fn count_place(&self, name: &str) -> Place {
        place(PlaceRoot::State(self.counters.0), vec![step(&self.counters.1, name)], LTy::Int)
    }

    /// Puts what waits for `wait` at the end of the queue.
    fn push(&self, at: At, wait: usize, args: Vec<Expr>) -> Stmt {
        let item = at.variant(&self.item, wait, args);
        let queued = at.record(&self.queued, vec![self.count(at, "commits"), item]);
        at.mutate(self.all(), Prim::ListPush, vec![queued])
    }

    /// Leaves the call `x` behind, with those arguments that it is told.
    pub(super) fn leave(&self, at: At, x: &Exhausted, args: Vec<Expr>) -> Option<Stmt> {
        let (rule, given) = told(x);
        let wait = self.waits.iter().position(|w| w.event.is_none() && w.rule == rule && w.given == given)?;
        Some(self.push(at, wait, args))
    }

    /// The rule that an `emit` of each event calls: one delivery for each listener.
    pub(super) fn emits(&self, m: &mut Making<'_>) -> Vec<RuleId> {
        (0..m.lir.events.len()).map(|e| self.emit(m, EventId(id32(e)))).collect()
    }

    fn emit(&self, m: &mut Making<'_>, id: EventId) -> RuleId {
        let at = m.at(m.lir.event(id).info.span, "emit");
        let event = m.lir.event(id);
        let params: Vec<Named> = event.params.iter().map(|p| (p.name.clone(), p.ty.clone())).collect();
        let defaults = event.params.iter().map(|p| (p.check.clone(), p.default.clone())).collect::<Vec<_>>();
        let of_event = self.waits.iter().enumerate().filter(|(_, w)| w.event == Some(id));
        let push = |((i, _), l): ((usize, &Wait), &spec_lang_ir::Listener)| {
            let args = l.args.iter().flatten().filter_map(|a| params.get(*a as usize)).map(|p| at.local(p)).collect();
            self.push(at, i, args)
        };
        let body = at.value(of_event.zip(&event.listeners).map(push).collect(), LTy::Unit);
        let name = format!("{}_emit", flat(&event.info));
        let r = m.rule(at, &name, &params, body);
        for (p, (check, default)) in m.lir.rules[r.index()].params.iter_mut().zip(defaults) {
            (p.check, p.default, p.trusted) = (check, default, false);
        }
        r
    }

    /// `rule (at: Int) -> Queued`: takes it out of the queue.
    fn take(&self, m: &mut Making<'_>, at: At) -> RuleId {
        let index = named("at", LTy::Int);
        let all = LTy::list(self.queued.ty());
        let read = at.prim(Prim::ListIndex, vec![at.state(self.queue, &all), at.local(&index)], self.queued.ty());
        let (taken, bind) = at.let_("taken", read);
        let remove = at.mutate(self.all(), Prim::ListRemove, vec![at.local(&index)]);
        let body = at.value(vec![bind, remove, at.ret(at.local(&taken))], self.queued.ty());
        m.rule(at, "take", &[index], body)
    }

    /// The whole queue, to be written.
    fn all(&self) -> Place {
        place(PlaceRoot::State(self.queue), Vec::new(), LTy::list(self.queued.ty()))
    }

    /// `rule ()`: nothing waits, and no run lives.
    fn forget(&self, m: &mut Making<'_>, at: At, runs: &[Runs]) -> RuleId {
        let none = at.assign(self.all(), at.e(ExprKind::List(Vec::new()), LTy::list(self.queued.ty())));
        let stmts = std::iter::once(none).chain(runs.iter().map(|r| r.forget(at))).collect();
        m.rule(at, "forget", &[], at.value(stmts, LTy::Unit))
    }

    /// `fn () -> List[Turn]`: what may run now, in the order of `README.md`, Events and the queue, 2.
    fn ready(&self, m: &mut Making<'_>, at: At, runs: &[Runs]) -> (FnId, Cases) {
        let mut variants = vec![("Asked".to_string(), vec![named("at", LTy::Int)])];
        variants.extend(
            runs.iter().map(|r| {
                (format!("Run{}", upper(&r.name)), vec![named("number", LTy::Int), named("key", r.key.clone())])
            }),
        );
        let turn = m.sum(at, "Turn", variants);
        let turns = LTy::list(turn.ty());
        let of = |n: &Named| place(PlaceRoot::Local(n.0.clone()), Vec::new(), n.1.clone());
        let (first, f) = at.var("first", at.e(ExprKind::List(Vec::new()), turns.clone()));
        let mut stmts = vec![f];
        if !self.waits.is_empty() {
            let lane = |tag: usize| self.waits[tag].rule.0;
            let item = named("item", self.item.ty());
            let arms = (0..self.waits.len()).map(|tag| at.arm(&self.item, tag, |_| at.int(lane(tag)))).collect();
            let lane_of = m.func(at, "lane", std::slice::from_ref(&item), at.choose(at.local(&item), arms));

            let q = named("queued", self.queued.ty());
            let lane_ty = LTy::Tuple(vec![LTy::Int, LTy::Int]);
            let (lanes, l) = at.var("lanes", at.e(ExprKind::SetOf(Vec::new()), LTy::set(lane_ty.clone())));
            let (index, i) = at.var("index", at.int(0));
            let asked = at.call_fn(lane_of, vec![at.field(&self.queued, at.local(&q), "item")], LTy::Int);
            let lane = at.e(ExprKind::Tuple(vec![at.field(&self.queued, at.local(&q), "commit"), asked]), lane_ty);
            let (lane, bind) = at.let_("lane", lane);
            let new = at.not(at.prim(Prim::SetContains, vec![at.local(&lanes), at.local(&lane)], LTy::Bool));
            let head = vec![
                at.mutate(of(&lanes), Prim::SetInsert, vec![at.local(&lane)]),
                at.mutate(of(&first), Prim::ListPush, vec![at.variant(&turn, 0, vec![at.local(&index)])]),
            ];
            let next = at.assign(of(&index), at.add(at.local(&index), 1));
            let queue = at.state(self.queue, &LTy::list(self.queued.ty()));
            stmts.extend([l, i, at.for_(&q, queue, vec![bind, at.when(new, head), next])]);
        }

        let (live, start) = at.var("live", at.e(ExprKind::List(Vec::new()), turns.clone()));
        stmts.push(start);
        for (tag, r) in runs.iter().enumerate() {
            let go = |number, key| at.variant(&turn, tag + 1, vec![number, key]);
            stmts.push(r.each(at, |run, me| {
                vec![at.when(
                    me.awake(m.lir, at, run),
                    vec![at.mutate(
                        of(&live),
                        Prim::ListPush,
                        vec![go(at.field(&me.run, at.local(run), "number"), at.field(&me.run, at.local(run), "key"))],
                    )],
                )]
            }));
        }
        let x = named("turn", turn.ty());
        let numbers = (0..=runs.len()).map(|tag| at.arm(&turn, tag, |mut of| of.swap_remove(0))).collect();
        let number = Lambda {
            params: vec![x.clone()],
            captures: Vec::new(),
            result: LTy::Int,
            body: LambdaBody::Expr(at.choose(at.local(&x), numbers)),
        };
        let number = at.e(ExprKind::Lambda(Box::new(number)), LTy::func(vec![turn.ty()], LTy::Int));
        let live = at.prim(Prim::ListSortBy, vec![at.local(&live), number, at.bool(false)], turns.clone());
        stmts.push(at.ret(at.prim(Prim::ListConcat, vec![at.local(&first), live], turns.clone())));
        (m.func(at, "ready", &[], at.value(stmts, turns)), turn)
    }

    /// `fn (turn: Turn) -> Text`.
    fn who(&self, m: &mut Making<'_>, at: At, runs: &[Runs], turn: &Cases) -> FnId {
        let name = |r: RuleId| at.e(ExprKind::Text(m.lir.rule(r).info.qualified.clone()), LTy::Text);
        let all = LTy::list(self.queued.ty());
        let arm = |tag: usize| {
            at.arm(turn, tag, |mut of| match tag.checked_sub(1) {
                Some(run) => name(runs[run].task),
                None if self.waits.is_empty() => at.e(ExprKind::Text(String::new()), LTy::Text),
                None => {
                    let queued = vec![at.state(self.queue, &all), of.swap_remove(0)];
                    let queued = at.prim(Prim::ListIndex, queued, self.queued.ty());
                    let to = |tag: usize| at.arm(&self.item, tag, |_| name(self.waits[tag].rule));
                    at.choose(at.field(&self.queued, queued, "item"), (0..self.waits.len()).map(to).collect())
                }
            })
        };
        let param = named("turn", turn.ty());
        let body = at.choose(at.local(&param), (0..=runs.len()).map(arm).collect());
        m.func(at, "who", &[param], body)
    }

    /// `fn () -> Int`.
    fn unfinished(&self, m: &mut Making<'_>, at: At, runs: &[Runs]) -> FnId {
        let queue = at.state(self.queue, &LTy::list(self.queued.ty()));
        let (count, start) = at.var("count", at.prim(Prim::ListSize, vec![queue], LTy::Int));
        let mut stmts = vec![start];
        stmts.extend(runs.iter().map(|r| r.count(at, &count)));
        stmts.push(at.ret(at.local(&count)));
        m.func(at, "unfinished", &[], at.value(stmts, LTy::Int))
    }
}

/// What falls due, in the order of the source.
enum Falls<'p> {
    Timer(usize),
    Deadline(flows::Deadline<'p>),
    Wake(usize),
}

/// The timers of a program: `List[Time]`, when each is due next.
fn timers(m: &mut Making<'_>, at: At, clock: Clock, timers: Vec<Tick>) -> (StateId, Vec<Timer>, RuleId) {
    timers.iter().for_each(|t| m.adopt(t.next, at));
    let ty = LTy::list(LTy::Time);
    let next = |t: &Tick, after: Expr| {
        at.call_fn(t.next, std::iter::once(after).chain(t.args.iter().cloned()).collect(), LTy::Time)
    };
    let from = |after: &Expr| at.e(ExprKind::List(timers.iter().map(|t| next(t, after.clone())).collect()), ty.clone());
    let due = m.state(at, "due_next", ty.clone(), Some(from(&at.e(ExprKind::Int(0), LTy::Time))));
    let mut made = Vec::new();
    for (i, t) in timers.iter().enumerate() {
        let one = at.prim(Prim::ListIndex, vec![at.state(due, &ty), at.int(id32(i))], LTy::Time);
        let to = place(PlaceRoot::State(due), vec![PlaceStep::ListIndex(at.int(id32(i)))], LTy::Time);
        let body = at.value(vec![at.assign(to, next(t, one))], LTy::Unit);
        let name = format!("fired{i}");
        made.push(Timer { rule: t.rule, fired: m.rule(at, &name, &[], body), timeless: t.timeless });
    }
    let t = named("to", LTy::Time);
    let set = vec![
        at.assign(place(PlaceRoot::State(clock.now), Vec::new(), LTy::Time), at.local(&t)),
        at.assign(place(PlaceRoot::State(due), Vec::new(), ty.clone()), from(&at.local(&t))),
    ];
    let set = m.rule(at, "set", &[t], at.value(set, LTy::Unit));
    (due, made, set)
}

/// `fn () -> List[Due]`: everything that falls due, the first first.
fn due(
    m: &mut Making<'_>,
    at: At,
    due_next: StateId,
    timers: &[Timer],
    places: &[Places],
    runs: &[Runs],
) -> (FnId, Vec<Fall>) {
    // The order of the source: modules, then where each stands.
    let place_of = |r: RuleId| (m.lir.rule(r).info.module, m.lir.rule(r).info.span.lo);
    let mut all: Vec<_> = Vec::new();
    for (r, _) in (0..).map(RuleId).zip(&m.lir.rules) {
        let mine = timers.iter().enumerate().filter(|(_, t)| t.rule == r);
        all.extend(mine.map(|(i, _)| (place_of(r), Falls::Timer(i))));
        let mine = runs.iter().enumerate().filter(|(_, x)| x.task == r && x.sleeps);
        all.extend(mine.map(|(i, _)| (place_of(r), Falls::Wake(i))));
    }
    let deadlines = flows::deadlines(m.lir, places).into_iter();
    all.extend(deadlines.map(|d| ((m.lir.flow(d.places.flow).info.module, d.edge.span.lo), Falls::Deadline(d))));
    all.sort_by_key(|(at, _)| *at);

    let variants = all.iter().enumerate().map(|(n, (_, f))| match f {
        Falls::Timer(_) => (format!("Timer{n}"), Vec::new()),
        Falls::Deadline(d) => {
            let r = m.lir.rule(d.rule);
            (format!("Deadline{n}"), r.params.iter().map(|p| (p.name.clone(), p.ty.clone())).collect())
        }
        Falls::Wake(i) => (format!("Wake{n}"), vec![named("number", LTy::Int), named("key", runs[*i].key.clone())]),
    });
    let variants = variants.collect();
    let falls = all.iter().map(|(_, f)| match f {
        Falls::Timer(i) => Fall::Timer(id32(*i)),
        Falls::Deadline(d) => Fall::Deadline(d.rule),
        Falls::Wake(i) => Fall::Wake(id32(*i)),
    });
    let falls = falls.collect();
    let what = m.sum(at, "What", variants);
    let due = m.record(at, "Due", vec![named("at", LTy::Time), named("what", what.ty())]);
    let ty = LTy::list(due.ty());
    // Timers are always there; the others are met one by one.
    let times = LTy::list(LTy::Time);
    let timer = |(n, (_, f)): (usize, &(_, Falls<'_>))| {
        let Falls::Timer(i) = f else { return None };
        let when = at.prim(Prim::ListIndex, vec![at.state(due_next, &times), at.int(id32(*i))], LTy::Time);
        Some(at.record(&due, vec![when, at.variant(&what, n, Vec::new())]))
    };
    let timers: Vec<Expr> = all.iter().enumerate().filter_map(timer).collect();
    let sorted = |all: Expr| at.ret(at.prim(Prim::ListSort, vec![all, at.bool(false)], ty.clone()));
    let is_all = timers.len() == all.len();
    let timers = at.e(ExprKind::List(timers), ty.clone());
    if is_all {
        return (m.func(at, "due", &[], at.value(vec![sorted(timers)], ty)), falls);
    }
    let (found, start) = at.var("found", timers);
    let mut stmts = vec![start];
    let push = |when: Expr, what: Expr| {
        let to = place(PlaceRoot::Local(found.0.clone()), Vec::new(), ty.clone());
        at.mutate(to, Prim::ListPush, vec![at.record(&due, vec![when, what])])
    };
    for (n, (_, f)) in all.iter().enumerate() {
        stmts.push(match f {
            Falls::Timer(_) => continue,
            Falls::Deadline(d) => {
                let since = at.state(d.since, &m.lir.state(d.since).ty);
                let key = named("place", d.places.key());
                let keys = at.prim(Prim::MapKeys, vec![since.clone()], LTy::list(key.1.clone()));
                let (stay, bind) = at.let_("stay", at.prim(Prim::MapIndex, vec![since, at.local(&key)], d.stay.ty()));
                let here = at.eq(at.field(d.stay, at.local(&stay), "tag"), at.int(d.edge.from));
                let when = at.add(at.field(d.stay, at.local(&stay), "from"), d.after);
                let to = d.to(m.lir, at);
                let args = if d.keyed() { vec![at.local(&key), to] } else { vec![to] };
                at.for_(&key, keys, vec![bind, at.when(here, vec![push(when, at.variant(&what, n, args))])])
            }
            Falls::Wake(i) => runs[*i].each(at, |run, me| {
                let until = named("until", LTy::Time);
                let args = ["number", "key"].map(|f| at.field(&me.run, at.local(run), f)).to_vec();
                let wake = at.value(vec![push(at.local(&until), at.variant(&what, n, args))], LTy::Unit);
                let sleeps = at.field(&me.run, at.local(run), "sleeps");
                vec![at.s(StmtKind::Expr(at.if_some(m.lir.option_type, sleeps, "until", wake, at.unit())))]
            }),
        });
    }
    stmts.push(sorted(at.local(&found)));
    (m.func(at, "due", &[], at.value(stmts, ty)), falls)
}

/// `core.crash`, when a law speaks of it: core's own, or one like it.
fn crash(m: &mut Making<'_>, at: At) -> Option<RuleId> {
    m.lir.laws.iter().any(|l| l.crash).then(|| {
        let own = m.lir.rules.iter().position(|r| r.info.qualified == "core.crash");
        own.map(|i| RuleId(id32(i))).unwrap_or_else(|| {
            let made = m.rule(at, "crash", &[], at.unit());
            let info = &mut m.lir.rules[made.index()].info;
            (info.module, info.qualified) = (m.lir.modules[0].id, format!("{}.crash", m.lir.modules[0].name));
            made
        })
    })
}

/// The kernel of a program whose queue, runs and places are made.
pub(super) fn make(
    m: &mut Making<'_>,
    at: At,
    q: &Queue,
    runs: Vec<Runs>,
    places: &[Places],
    ticks: Vec<Tick>,
    entry: TypeId,
) -> Kernel {
    let (due_next, timers, set) = timers(m, at, q.clock, ticks);
    let (ready, turn) = q.ready(m, at, &runs);
    let who = q.who(m, at, &runs, &turn);
    let unfinished = q.unfinished(m, at, &runs);
    let take = q.take(m, at);
    let forget = q.forget(m, at, &runs);
    let crash = crash(m, at);
    let (due, falls) = due(m, at, due_next, &timers, places, &runs);
    Kernel {
        now: q.clock.now,
        counters: q.counters.0,
        queue: q.queue,
        item: q.item.id,
        waits: q.waits.clone(),
        ready,
        who,
        unfinished,
        take,
        due,
        falls,
        timers,
        set,
        forget,
        crash,
        runs: runs.into_iter().map(runs::table).collect(),
        entry,
        // [`super::expand`] knows them.
        sites: Vec::new(),
        since: places.iter().filter_map(Places::stays).collect(),
    }
}

/// `shop_orders` as the name of a type or a variant.
pub(super) fn upper(name: &str) -> String {
    let mut out = String::new();
    let mut up = true;
    for c in name.chars() {
        if c == '_' {
            up = true;
        } else if std::mem::take(&mut up) {
            out.extend(c.to_uppercase());
        } else {
            out.push(c);
        }
    }
    out
}
