//! Runs of one declaration: where one starts, how it ends, and a smaller start that ends the same.

use crate::claim::Kind;
use spec_lang_diag::{Diag, Limit};
use spec_lang_ir::{FnId, LabelSet, Mentions, RuleId, StateId, Who};
use spec_lang_lir::eval::show::said;
use spec_lang_lir::eval::value::{Failure, Value};
use spec_lang_lir::eval::{Around, Draw, Halt, Machine, Trail, draw};
use spec_lang_lir::{Body, Contract, CopyOf, Info, Lir, Param, State, StateRole, set_of};
use spec_lang_syntax::Span;
use spec_lang_world::{Rng, seed_for};
use std::rc::Rc;

/// A function or a rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Decl {
    Fn(FnId),
    Rule(RuleId),
}

impl Decl {
    pub fn info(self, lir: &Lir) -> &Info {
        match self {
            Decl::Fn(f) => &lir.func(f).info,
            Decl::Rule(r) => &lir.rule(r).info,
        }
    }

    pub fn params(self, lir: &Lir) -> &[Param] {
        match self {
            Decl::Fn(f) => &lir.func(f).params,
            Decl::Rule(r) => &lir.rule(r).params,
        }
    }

    pub fn body(self, lir: &Lir) -> &Body {
        match self {
            Decl::Fn(f) => &lir.func(f).body,
            Decl::Rule(r) => &lir.rule(r).body,
        }
    }

    pub fn pre(self, lir: &Lir) -> &[Contract] {
        match self {
            Decl::Fn(f) => &lir.func(f).pre,
            Decl::Rule(r) => &lir.rule(r).pre,
        }
    }

    /// Of a copy that sees the rows that somebody may read: of which `fn` it is one.
    pub fn copy_of(self, lir: &Lir) -> Option<&CopyOf> {
        if let Decl::Fn(f) = self { lir.func(f).copy_of.as_ref() } else { None }
    }

    /// The declaration that stands in the text.
    pub fn origin(self, lir: &Lir) -> Decl {
        self.copy_of(lir).map_or(self, |c| Decl::Fn(c.func))
    }

    /// What a run starts from beside its world: a value for each parameter. Of a copy who asks stands before them, and
    /// what they may read is no value that anybody gives.
    pub fn asked(self, lir: &Lir) -> Vec<&Param> {
        let params = self.params(lir);
        let Some(CopyOf { asks, views, .. }) = self.copy_of(lir) else { return params.iter().collect() };
        let by = lir.func(*asks).params.iter().find(|p| p.name == "by");
        by.into_iter().chain(&params[views.len()..]).collect()
    }
}

/// The world of a run, and a value for each of what it is [`Decl::asked`].
#[derive(Clone, Debug)]
pub struct Start<'l> {
    pub world: Vec<Value<'l>>,
    pub args: Vec<Value<'l>>,
}

/// Evaluation steps of one run: many short ones show more than a long one.
pub const STEPS: u64 = 20_000;

/// How a run ended.
#[derive(Clone, Debug)]
pub enum Ended<'l> {
    Gives(Value<'l>),
    Fails(Rc<Failure<'l>>),
    Stops(Box<Diag>),
    /// It says nothing of the declaration: a hole, a foreign body, a form that does not run, too many steps.
    Undecided,
}

#[derive(Debug)]
pub struct Ran<'l> {
    pub ended: Ended<'l>,
    /// What the parameters were.
    pub args: Vec<Value<'l>>,
    /// The world it left.
    pub world: Vec<Value<'l>>,
    pub trail: Trail,
    pub steps: u64,
}

impl Ran<'_> {
    /// Whether the declaration's own `@pre` let the run in. One that stops there is in when it had begun the body, which
    /// called the declaration again.
    pub fn enters(&self, lir: &Lir, decl: Decl) -> bool {
        let Ended::Stops(d) = &self.ended else { return true };
        let at_own = d.code == Kind::Pre.code() && decl.pre(lir).iter().any(|c| d.span == Some(c.span));
        let body = decl.body(lir).expr().map(|e| e.span);
        let within =
            |b: Span| self.trail.past.iter().any(|&(file, lo, hi)| file == b.file.0 && b.lo <= lo && hi <= b.hi);
        !at_own || body.is_some_and(within)
    }
}

/// Every other run starts from the world the program starts from. With the steps it took to draw it.
pub fn start<'l>(
    at: &Machine<'l>,
    decl: Decl,
    mentions: &'l Mentions,
    seed: u64,
    run: u32,
) -> (Option<Start<'l>>, u64) {
    let mut rng = Rng::new(seed_for(seed, &decl.info(at.lir).qualified, u64::from(run)));
    let (world, steps) = if run % 2 == 1 { world_of(at, mentions, &mut rng) } else { (at.world.clone(), 0) };
    let (args, more) = args_of(at, decl, &world, mentions, &mut rng);
    (args.map(|args| Start { world, args }), steps + more)
}

/// Whether the state only says once more what others hold.
fn is_index(lir: &Lir, state: usize) -> bool {
    let state = u32::try_from(state).map(StateId);
    lir.kernel.as_ref().zip(state.ok()).is_some_and(|(k, s)| k.is_index(s))
}

/// A world of the declared types, with the steps it took.
pub fn world_of<'l>(at: &Machine<'l>, mentions: &'l Mentions, rng: &mut Rng) -> (Vec<Value<'l>>, u64) {
    let mut m = at.fork();
    let from = m.steps_left();
    let mut world = at.world.clone();
    let mut new = Draw::new(rng, Around::default(), mentions);
    // What the kernel has at hand is not asked for: what is drawn does not hang on how it keeps that.
    let states = at.lir.states.iter().enumerate().zip(&mut world);
    for ((_, s), v) in states.filter(|((i, _), _)| !is_index(at.lir, *i)) {
        // A type nobody draws a value of, as those of the kernel are, stays as it is.
        if !new.keeps()
            && let Ok(drawn) = draw(&mut m, &mut new, &s.info.labels, &s.check)
        {
            *v = drawn;
        }
    }
    (world, from - m.steps_left())
}

/// Arguments for a call in `world`; `None` where there are none to draw.
pub fn args_of<'l>(
    at: &Machine<'l>,
    decl: Decl,
    world: &[Value<'l>],
    mentions: &'l Mentions,
    rng: &mut Rng,
) -> (Option<Vec<Value<'l>>>, u64) {
    let mut m = at.fork();
    let from = m.steps_left();
    let mut new = Draw::new(rng, Around::world(world), mentions);
    // Nobody makes up a value that somebody owns, and in the worlds here nobody owns one.
    let mut arg =
        |p: &'l Param| if p.owned.is_some() { None } else { draw(&mut m, &mut new, &p.labels, &p.check).ok() };
    let mut args = decl.asked(at.lir).into_iter().map(&mut arg).collect::<Option<Vec<_>>>();
    if let Some(args) = &mut args {
        owns(&mut m, decl, world, args, rng);
    }
    (args, from - m.steps_left())
}

/// Every other time, whoever asks a copy is somebody a row of `world` names: of anybody else most rows are hidden.
pub(crate) fn owns<'l>(m: &mut Machine<'l>, decl: Decl, world: &[Value<'l>], args: &mut [Value<'l>], rng: &mut Rng) {
    let lir = m.lir;
    let (Some(copy), Some(by), Some(asks)) = (decl.copy_of(lir), args.first_mut(), decl.asked(lir).first().copied())
    else {
        return;
    };
    let grants = |s: StateId| lir.rows.iter().filter(move |r| r.state == s).flat_map(|r| &r.grants);
    let mut named = Vec::new();
    for (s, _) in &copy.views {
        let Some(Value::Map(rows)) = world.get(s.index()) else { continue };
        for who in grants(*s).map(|g| g.who) {
            let Who::Field(i) = who else { continue };
            named.extend(rows.values().filter_map(|row| match row {
                Value::Record(_, fields) => fields.get(i as usize).cloned(),
                _ => None,
            }));
        }
    }
    if rng.chance(1, 2)
        && let Some(one) = rng.pick(&named)
        && matches!(m.conform(one, &asks.check, LabelSet::NONE), Ok(None))
    {
        *by = one.clone();
    }
}

/// The arguments of the call: those of `from`, and of a copy, in place of who asks, the rows that they may read there.
fn given<'l>(m: &mut Machine<'l>, decl: Decl, from: &Start<'l>) -> Option<Vec<Value<'l>>> {
    let Some(copy) = decl.copy_of(m.lir) else { return Some(from.args.clone()) };
    let (by, own) = from.args.split_first()?;
    let seen = copy.views.iter().map(|(_, seen)| m.call_fn(*seen, vec![Some(by.clone())]).ok());
    let mut args = seen.collect::<Option<Vec<_>>>()?;
    args.extend_from_slice(own);
    Some(args)
}

pub fn run<'l>(at: &Machine<'l>, decl: Decl, from: &Start<'l>) -> Ran<'l> {
    let mut m = at.fork_within(STEPS);
    m.world.clone_from(&from.world);
    let Some(args) = given(&mut m, decl, from) else {
        let steps = STEPS - m.steps_left();
        return Ran { ended: Ended::Undecided, args: Vec::new(), world: m.world, trail: Trail::default(), steps };
    };
    m.trail = Some(Trail::default());
    let of_call = args.iter().cloned().map(Some).collect();
    let ended = match decl {
        Decl::Fn(f) => m.call_fn(f, of_call),
        Decl::Rule(r) => m.run_rule(r, of_call),
    };
    let ended = match ended {
        Ok(v) => Ended::Gives(v),
        Err(Halt::Fail(f)) => Ended::Fails(f),
        Err(Halt::Fatal(d)) if says_something(&d) => Ended::Stops(d),
        Err(Halt::Fatal(_) | Halt::Check(_) | Halt::Blocked(_) | Halt::Pass(_) | Halt::Open) => Ended::Undecided,
    };
    let steps = STEPS - m.steps_left();
    let mut trail = m.trail.unwrap_or_default();
    if let Ended::Gives(_) = ended {
        // The result is owed where the declaration stands.
        let at = decl.info(at.lir).span;
        trail.past.insert((at.file.0, at.lo, at.hi));
    }
    Ran { ended, args, world: m.world, trail, steps }
}

/// Not of a form that does not run, and not of a run that took too long or went too deep: nobody knows how it would have
/// ended. An operation that stops because its value would be too large is where the run ends, whoever makes it.
fn says_something(d: &Diag) -> bool {
    d.code != "E-UNSUPPORTED" && d.limit.is_none_or(|limit| limit == Limit::Size)
}

/// The smallest start on the way down from `from` for which `same` still says yes.
pub fn shrink<'l>(at: &Machine<'l>, decl: Decl, from: Start<'l>, same: impl FnMut(&Start<'l>) -> bool) -> Start<'l> {
    shrink_from(at, &decl.asked(at.lir), from, true, same)
}

/// The same with a value for each of `params`; the world only when `any_world`.
pub fn shrink_from<'l>(
    at: &Machine<'l>,
    params: &[&Param],
    from: Start<'l>,
    any_world: bool,
    mut same: impl FnMut(&Start<'l>) -> bool,
) -> Start<'l> {
    let lir = at.lir;
    let mut m = at.fork();
    let mut best = from;
    let mut left = TRIES;
    // The world the program starts from first: a run from there needs no reason.
    if best.world != at.world {
        let first = Start { world: at.world.clone(), args: best.args.clone() };
        if same(&first) {
            best = first;
        }
    }
    'again: while left > 0 {
        let of_args = params.iter().map(|p| &p.check).enumerate().map(|(i, t)| (false, i, t));
        let of_world = lir.states.iter().enumerate().filter(|(i, _)| any_world && !is_index(lir, *i));
        let of_world = of_world.map(|(i, s)| (true, i, &s.check));
        for (world, i, ty) in of_args.chain(of_world) {
            let now = if world { &best.world[i] } else { &best.args[i] };
            let mut tries = Vec::new();
            if world && *now != at.world[i] {
                tries.push(at.world[i].clone());
            }
            if !world || !tries.is_empty() {
                tries.extend(smaller(&at.lir.option_type, now));
            }
            for v in tries {
                if left == 0 {
                    break 'again;
                }
                left -= 1;
                if !matches!(m.conform(&v, ty, LabelSet::NONE), Ok(None)) {
                    continue;
                }
                let mut next = best.clone();
                *(if world { &mut next.world[i] } else { &mut next.args[i] }) = v;
                if world && lir.states[i].role == StateRole::Kernel {
                    let Some(indexed) = at.indexed(next.world) else { continue };
                    next.world = indexed;
                }
                if same(&next) {
                    best = next;
                    continue 'again;
                }
            }
        }
        break;
    }
    best
}

const TRIES: u32 = 200;

/// Values a little smaller, the smallest first.
fn smaller<'l>(option: &spec_lang_ir::TypeId, v: &Value<'l>) -> Vec<Value<'l>> {
    let one = |xs: &[Value<'l>], make: &dyn Fn(Vec<Value<'l>>) -> Value<'l>| {
        let mut out = Vec::new();
        for (i, x) in xs.iter().enumerate() {
            for y in smaller(option, x) {
                let mut new = xs.to_vec();
                new[i] = y;
                out.push(make(new));
            }
        }
        out
    };
    let fewer = |xs: &[Value<'l>], make: &dyn Fn(Vec<Value<'l>>) -> Value<'l>| {
        let mut out = Vec::new();
        if !xs.is_empty() {
            out.push(make(Vec::new()));
        }
        if xs.len() > 1 {
            out.push(make(xs[..xs.len() / 2].to_vec()));
            for i in 0..xs.len() {
                let mut new = xs.to_vec();
                new.remove(i);
                out.push(make(new));
            }
        }
        out
    };
    match v {
        Value::Int(n) => numbers(*n).map(Value::Int).collect(),
        Value::Time(n) => numbers(*n).map(Value::Time).collect(),
        Value::Id(n) => numbers(*n).map(Value::Id).collect(),
        Value::Bool(true) => vec![Value::Bool(false)],
        Value::Text(t) if !t.is_empty() => {
            let all: Vec<char> = t.chars().collect();
            let half: String = all[..all.len() / 2].iter().collect();
            let less: String = all[..all.len() - 1].iter().collect();
            [String::new(), half, less].iter().map(|t| Value::text(t)).filter(|x| x != v).collect()
        }
        Value::List(xs) => {
            let make = |xs| Value::list(xs);
            fewer(xs, &make).into_iter().chain(one(xs, &make)).collect()
        }
        Value::Set(xs) => {
            let xs: Vec<Value<'l>> = xs.iter().cloned().collect();
            let make = |xs: Vec<Value<'l>>| Value::Set(Rc::new(xs.into_iter().collect()));
            fewer(&xs, &make).into_iter().chain(one(&xs, &make)).filter(|x| x != v).collect()
        }
        Value::Map(m) => {
            let pairs: Vec<Value<'l>> =
                m.iter().map(|(k, x)| Value::Tuple(Rc::new(vec![k.clone(), x.clone()]))).collect();
            let make = |pairs: Vec<Value<'l>>| {
                let entry = |p: Value<'l>| match p {
                    Value::Tuple(kv) => Some((kv.first()?.clone(), kv.get(1)?.clone())),
                    _ => None,
                };
                Value::Map(pairs.into_iter().filter_map(entry).collect())
            };
            fewer(&pairs, &make).into_iter().chain(one(&pairs, &make)).filter(|x| x != v).collect()
        }
        Value::Tuple(xs) => one(xs, &|xs| Value::Tuple(Rc::new(xs))),
        Value::Record(t, xs) => one(xs, &|xs| Value::Record(*t, Rc::new(xs))),
        Value::Variant(t, tag, xs) => {
            let none = Value::Variant(*t, spec_lang_ir::NONE_TAG, Rc::default());
            let to_none = (t == option && *tag == spec_lang_ir::SOME_TAG).then_some(none);
            to_none.into_iter().chain(one(xs, &|xs| Value::Variant(*t, *tag, Rc::new(xs)))).collect()
        }
        _ => Vec::new(),
    }
}

/// Towards 0, by less and less.
fn numbers(n: i128) -> impl Iterator<Item = i128> {
    let mut step = n;
    std::iter::from_fn(move || {
        let next = (step != 0).then(|| n - step);
        step /= 2;
        next
    })
}

/// The run as a call: `m.clamped(5, lo: 3, hi: 1)`; of a copy `count() for by = 2`.
pub fn call(lir: &Lir, decl: Decl, from: &Start<'_>) -> String {
    let said = |p: &Param, v: &Value<'_>| said(lir, set_of(&p.labels), v);
    let mut all = decl.asked(lir).into_iter().zip(&from.args);
    let by = if decl.copy_of(lir).is_some() { all.next() } else { None };
    let by = by.map(|(p, v)| format!(" for {} = {}", p.name, said(p, v))).unwrap_or_default();
    let named = all.enumerate().map(|(i, (p, v))| {
        let v = said(p, v);
        if i == 0 { v } else { format!("{}: {v}", p.name) }
    });
    format!("{}({}){by}", decl.origin(lir).info(lir).name, named.collect::<Vec<_>>().join(", "))
}

/// The states that are not as the program starts with them.
pub fn world(at: &Machine<'_>, from: &Start<'_>) -> Vec<(String, String)> {
    let states = at.lir.states.iter().zip(at.world.iter().zip(&from.world));
    let said = |s: &State, v| (s.info.qualified.clone(), said(at.lir, set_of(&s.info.labels), v));
    let states = states.enumerate().filter(|(i, (_, (a, b)))| a != b && !is_index(at.lir, *i));
    states.map(|(_, (s, (_, v)))| said(s, v)).collect()
}
