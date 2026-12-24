//! Calls whose answer is known, for the same one was made before.
//!
//! A law asks one thing of every world of a trace, and most of those worlds differ from the one before in little or in
//! nothing. So what it calls is called again and again with the arguments of a moment ago.
//!
//! Nobody can tell. Only a `fn` is answered so that looks at nothing but its arguments ([`closed`]). The evaluation steps
//! of the call are spent as if it were made. Where there are too few of them, where less depth is left than the call had,
//! where it reads a constant that this run has not read yet, and for whoever is told of every step, it is made.

use super::Interp;
use super::code::Codes;
use super::shared::Lookers;
use crate::error::Halted;
use crate::eval::Env;
use crate::value::Value;
use spec_lang_ir::refs::{Phase, Target, refs_of};
use spec_lang_ir::visit::{claims_in, exprs_of, inside, types_of, walk_expr, walk_stmts_in_expr};
use spec_lang_ir::{
    BinOp, Body, Callee, ConstId, DeclRef, Expr, ExprKind, FnId, Mode, PlaceRoot, Program, StmtKind, TypeId,
};
use spec_lang_types::{Type, Typed};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

/// How many answers are kept. A call has one place among them, and the last one that has it stays.
const PLACES: usize = 1024;
/// A call of fewer steps is made about as fast as it is looked up.
const WORTH_KEEPING: u64 = 48;
/// After so many calls of a function whose answer was not known, looking has to have paid: so many others were known.
const TRIAL: u32 = 64;
const PAID: u32 = 4;
/// Where it has not, so many calls are made without a look.
const REST: u32 = 1024;
/// Records and variants are gone into so deep to tell two calls apart. What is deeper is the same where it is one value
/// in memory.
const DEEP: u32 = 3;
/// A longer text is the same where it is one text in memory.
const LONG: usize = 64;

/// The answers of one thread, for all runs of a check.
#[derive(Debug)]
pub(crate) struct Recall {
    closed: Arc<[bool]>,
    pays: Vec<Cell<Pays>>,
    answers: RefCell<Vec<Option<Answer>>>,
}

/// Whether it pays to look up the calls of a function.
#[derive(Clone, Copy, Debug, Default)]
struct Pays {
    unknown: u32,
    known: u32,
    rests: u32,
}

#[derive(Debug)]
struct Answer {
    of: FnId,
    args: Vec<Value>,
    gave: Value,
    paid: Paid,
}

/// What a piece of a run took that is not made again where its end is known ([`Interp::pays_again`]).
#[derive(Clone, Debug)]
pub(crate) struct Paid {
    /// Its evaluation steps, but for those of the constants that were read for the first time.
    steps: u64,
    /// The depth that was left where it began.
    depth_left: u32,
    reads: Vec<ConstId>,
}

impl Recall {
    pub(super) fn new(closed: Arc<[bool]>) -> Recall {
        let pays = vec![Cell::default(); closed.len()];
        Recall { closed, pays, answers: RefCell::new((0..PLACES).map(|_| None).collect()) }
    }

    /// Where the answer of this call has its place; `None` where nobody should look for it.
    fn place(&self, f: FnId, args: &Env) -> Option<usize> {
        if !self.closed[f.index()] {
            return None;
        }
        let pays = &self.pays[f.index()];
        let mut now = pays.get();
        if now.rests > 0 {
            now.rests -= 1;
            pays.set(now);
            return None;
        }
        let mut hash = Hash(u64::from(f.0));
        let is_told = args.named().map(|(_, v)| v).all(|v| hash.value(v, DEEP));
        // The upper bits hang on all that went in.
        is_told.then_some((hash.0 >> 32) as usize % PLACES)
    }

    /// The answer at `place`, if it is that of this call.
    fn known<T>(&self, place: usize, f: FnId, args: &Env, take: impl FnOnce(&Answer) -> Option<T>) -> Option<T> {
        let answers = self.answers.borrow();
        let answer = answers[place].as_ref().filter(|a| a.of == f)?;
        let is_this = args.named().map(|(_, v)| v).zip(&answer.args).all(|(a, b)| is_same(a, b, DEEP));
        let found = if is_this { take(answer) } else { None };
        let mut pays = self.pays[f.index()].get();
        pays.known += u32::from(found.is_some());
        self.pays[f.index()].set(pays);
        found
    }

    fn keep(&self, place: usize, answer: Answer) {
        let pays = &self.pays[answer.of.index()];
        let mut now = pays.get();
        now.unknown += 1;
        let is_short = answer.paid.steps < WORTH_KEEPING;
        if is_short || now.unknown >= TRIAL {
            let rests = if is_short || now.known < PAID { REST } else { 0 };
            now = Pays { rests, ..Pays::default() };
        }
        pays.set(now);
        if !is_short {
            self.answers.borrow_mut()[place] = Some(answer);
        }
    }
}

impl<'p> Interp<'p> {
    /// From here on this one and its forks look up whether a call was made before. Not for a check of a `fn` itself, whose
    /// premises are told where they are met. A body that is called for the `after`th time is made into closures.
    pub fn recalls(&mut self, after: u32) {
        let lookers = self.constants.shared.lookers(self.prog, self.typed);
        self.recall = Some(Rc::new(Recall::new(lookers.closed.clone())));
        self.codes = Some(Rc::new(Codes::new(self.prog, lookers, after)));
    }

    /// The same, and what `other` has looked up is known here.
    pub fn recalls_with(&mut self, other: &Interp<'p>) {
        self.recall = other.recall.clone();
        self.codes = other.codes.clone();
    }

    /// A call of `f` whose arguments are all that `env` has, and nobody has looked at them yet.
    pub(crate) fn call_bound(&mut self, f: FnId, env: Env) -> Halted<Value> {
        let Some(recall) = self.recall.clone().filter(|_| self.may_leave_out()) else {
            return self.call_anew(f, env);
        };
        let Some(place) = recall.place(f, &env) else { return self.call_now(f, env) };
        let known = |answer: &Answer| self.pays_again(&answer.paid).then(|| answer.gave.clone());
        if let Some(gave) = recall.known(place, f, &env, known) {
            return Ok(gave);
        }
        let args = env.values();
        let (gave, paid) = self.metered(|it| it.call_now(f, env))?;
        recall.keep(place, Answer { of: f, args, gave: gave.clone(), paid });
        Ok(gave)
    }

    /// Whether nobody hears of it when something is not run whose end is known.
    pub(crate) fn may_leave_out(&self) -> bool {
        let is_told = self.watch.as_ref().is_some_and(|w| w.is_told_all() || w.is_told_calls());
        !is_told && !self.runs_all && !self.constants.is_making()
    }

    /// What `run` gives, and what it took.
    pub(crate) fn metered<T>(&mut self, run: impl FnOnce(&mut Self) -> Halted<T>) -> Halted<(T, Paid)> {
        let depth_left = self.depth_left;
        let (before, paid, from) = (self.steps_left(), self.constants.paid, self.constants.heard.len());
        self.constants.listens += 1;
        let gave = run(self);
        self.constants.listens -= 1;
        let mut reads = self.constants.heard[from..].to_vec();
        if self.constants.listens == 0 {
            self.constants.heard.clear();
        }
        reads.sort_unstable();
        reads.dedup();
        let gave = gave?;
        let steps = before - self.steps_left() - (self.constants.paid - paid);
        Ok((gave, Paid { steps, depth_left, reads }))
    }

    /// Spends what `paid` took, as if it were run here. `false`, and nothing is spent, where it could end otherwise: with
    /// too few steps, at too little depth, or by reading a constant that this run has not read yet.
    pub(crate) fn pays_again(&mut self, paid: &Paid) -> bool {
        let is_read = |c: &ConstId| self.constants.read[c.index()];
        let pays = self.depth_left >= paid.depth_left && paid.reads.iter().all(is_read) && self.fuel.spend(paid.steps);
        if pays && self.constants.listens > 0 {
            self.constants.heard.extend(&paid.reads);
        }
        pays
    }

    /// The same, made in any case: by closures if there are some, else by the tree.
    fn call_now(&mut self, f: FnId, env: Env) -> Halted<Value> {
        self.enter(f, env).unwrap_or_else(|env| self.call_anew(f, env))
    }
}

/// Whether the values are the same, one by one, as far as a look tells: `false` says nothing.
pub(crate) fn are_same(a: &[Value], b: &[Value]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| is_same(a, b, DEEP))
}

/// Whether two values are the same, as far as a look tells: `false` says nothing.
fn is_same(a: &Value, b: &Value, deep: u32) -> bool {
    let all = |xs: &[Value], ys: &[Value]| {
        xs.len() == ys.len() && deep > 0 && xs.iter().zip(ys).all(|(x, y)| is_same(x, y, deep - 1))
    };
    match (a, b) {
        (Value::Unit, Value::Unit) => true,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Int(a), Value::Int(b)) | (Value::Time(a), Value::Time(b)) => a == b,
        (Value::Word(w, a), Value::Word(v, b)) => w == v && a == b,
        (Value::Text(a), Value::Text(b)) => Rc::ptr_eq(a, b) || a.len() <= LONG && a == b,
        (Value::Set(a), Value::Set(b)) => Rc::ptr_eq(a, b) || a.is_empty() && b.is_empty(),
        (Value::Map(a), Value::Map(b)) => Rc::ptr_eq(a, b) || a.is_empty() && b.is_empty(),
        (Value::List(a), Value::List(b)) => Rc::ptr_eq(a, b) || a.is_empty() && b.is_empty(),
        (Value::Array(a), Value::Array(b)) => Rc::ptr_eq(a, b),
        (Value::Tuple(a), Value::Tuple(b)) => Rc::ptr_eq(a, b) || all(a, b),
        (Value::Record(t, a), Value::Record(u, b)) => t == u && (Rc::ptr_eq(a, b) || all(a, b)),
        (Value::Variant(t, i, a), Value::Variant(u, j, b)) => (t, i) == (u, j) && (Rc::ptr_eq(a, b) || all(a, b)),
        _ => false,
    }
}

/// Two values that [`is_same`] says are the same have one hash.
struct Hash(u64);

impl Hash {
    fn number(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }

    fn whole(&mut self, n: i128) {
        self.number(n as u64);
        self.number((n >> 64) as u64);
    }

    /// `false` for a value that nobody looks up: a function, for one, may look at anything.
    fn value(&mut self, v: &Value, deep: u32) -> bool {
        match v {
            Value::Unit => self.number(1),
            Value::Bool(b) => self.number(2 + u64::from(*b)),
            Value::Int(n) | Value::Time(n) | Value::Word(_, n) => self.whole(*n),
            Value::Text(t) if t.len() <= LONG => t.bytes().for_each(|b| self.number(b.into())),
            Value::Text(t) => self.number(t.len() as u64),
            Value::Set(xs) => self.held(xs, xs.is_empty()),
            Value::Map(xs) => self.held(xs, xs.is_empty()),
            Value::List(xs) => self.held(xs, xs.is_empty()),
            Value::Array(xs) => self.held(xs, false),
            Value::Tuple(xs) => return self.parts(xs, deep),
            Value::Record(t, xs) => {
                self.number(u64::from(t.0));
                return self.parts(xs, deep);
            }
            Value::Variant(_, tag, xs) => {
                self.number(u64::from(*tag));
                return self.parts(xs, deep);
            }
            _ => return false,
        }
        true
    }

    /// Of what is told by where it is in memory: an answer holds on to it, so nothing else comes to be there.
    fn held<T>(&mut self, at: &Rc<T>, is_empty: bool) {
        self.number(if is_empty { 0 } else { Rc::as_ptr(at).addr() as u64 });
    }

    fn parts(&mut self, xs: &[Value], deep: u32) -> bool {
        // What lies deeper is not in the hash, for two that are one in memory may be met at two depths.
        deep == 0 || xs.iter().all(|x| self.value(x, deep - 1))
    }
}

/// Which functions look at nothing but their arguments, by [`FnId`]: neither they nor what they lean on names a state, a
/// rule or anything outside, makes an identity, or has a function that is not written there, which may do anything.
pub(super) fn closed(p: &Program, typed: &Typed) -> Vec<bool> {
    lookers(p, typed, false)
}

/// Which functions only look, at states too.
pub(super) fn quiet(p: &Program, typed: &Typed) -> Vec<bool> {
    lookers(p, typed, true)
}

/// `states`: they may look at those.
fn lookers(p: &Program, typed: &Typed, states: bool) -> Vec<bool> {
    let fns = (0u32..).zip(&p.fns).map(|(i, _)| DeclRef::Fn(FnId(i)));
    let types = (0u32..).zip(&p.types).map(|(i, _)| DeclRef::Type(TypeId(i)));
    let mut leans: BTreeMap<DeclRef, BTreeSet<DeclRef>> =
        fns.chain(types).filter_map(|d| Some((d, leans_on(p, typed, d, states)?))).collect();
    loop {
        let may = |d: &DeclRef| match d {
            DeclRef::Const(_) => true,
            DeclRef::State(_) => states,
            _ => leans.contains_key(d),
        };
        let open: Vec<DeclRef> = leans.iter().filter(|(_, to)| !to.iter().all(may)).map(|(d, _)| *d).collect();
        if open.is_empty() {
            return (0u32..).zip(&p.fns).map(|(i, _)| leans.contains_key(&DeclRef::Fn(FnId(i)))).collect();
        }
        open.iter().for_each(|d| drop(leans.remove(d)));
    }
}

/// Whether `e`, an expression of a rule or a law, only looks.
pub(super) fn is_quiet(p: &Program, typed: &Typed, lookers: &Lookers, e: &Expr) -> bool {
    let mut is_quiet = !writes_states(p, e);
    walk_expr(p, e, &mut |x| {
        is_quiet &= stays_inside(x, true) && !takes_a_function(typed, x);
        if let ExprKind::Call { callee: Callee::Fn(f), .. } = &x.kind {
            is_quiet &= lookers.quiet[f.index()];
        }
    });
    is_quiet
}

/// Whether `e` gives a function from elsewhere, or something with one in it: whoever has it can call it, and it may write.
/// What one that is written there does stands there. An expression whose type nobody knows may give anything.
fn takes_a_function(typed: &Typed, e: &Expr) -> bool {
    let holds = |t: &Type| matches!(t, Type::Func(..) | Type::Param(_) | Type::Var(_) | Type::Error);
    !matches!(e.kind, ExprKind::Lambda(_)) && typed.ty(e).is_none_or(|t| t.any(&holds))
}

fn writes_states(p: &Program, e: &Expr) -> bool {
    writes(p, e, |root| !matches!(root, PlaceRoot::Local { .. }))
}

/// Whether a statement in `e` writes such a place.
pub(super) fn writes(p: &Program, e: &Expr, is_such: impl Fn(&PlaceRoot) -> bool) -> bool {
    let mut writes = false;
    walk_stmts_in_expr(p, e, &mut |s| {
        writes |= match &s.kind {
            StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } | StmtKind::MemberCall { place, .. } => {
                is_such(&place.root)
            }
            _ => false,
        };
    });
    writes
}

/// Whether `e` binds a local that whoever stands behind it can read, as `x.is(Some(y))` does.
pub(super) fn binds(p: &Program, e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Is { binds: names, value, .. } => !names.is_empty() || binds(p, value),
        // What stands inside of these is over with them.
        ExprKind::If { .. } | ExprKind::Match { .. } | ExprKind::Block(_) | ExprKind::Lambda(_) => false,
        ExprKind::Binary(BinOp::Implies, ..) => false,
        _ => {
            let mut found = false;
            inside(p, e, &mut |x| found |= binds(p, x));
            found
        }
    }
}

/// What `d` names. `None` where it does more than look, whatever that is.
fn leans_on(p: &Program, typed: &Typed, d: DeclRef, states: bool) -> Option<BTreeSet<DeclRef>> {
    if let DeclRef::Fn(f) = d {
        let f = p.func(f);
        let is_plain = f.generics.is_empty() && f.access.is_empty() && f.memo.is_none() && !f.result_own;
        let by_value = f.params.iter().all(|x| x.mode == Mode::Val);
        if !is_plain || !by_value || !matches!(f.body, Body::Define(_)) {
            return None;
        }
    }
    let mut claims = Vec::new();
    types_of(p, d).into_iter().for_each(|t| claims_in(t, &mut claims));
    let mut only_looks = true;
    let mut look = |e: &Expr| only_looks &= stays_inside(e, states) && !takes_a_function(typed, e);
    exprs_of(p, d).into_iter().for_each(|e| walk_expr(p, e, &mut look));
    claims.into_iter().for_each(|c| walk_expr(p, &p.claim(c).expr, &mut look));
    if !only_looks || exprs_of(p, d).into_iter().any(|e| writes_states(p, e)) {
        return None;
    }
    // A row of `@cases` is a check of its own.
    let refs = refs_of(p, d).into_iter().filter(|r| r.phase != Phase::Cases);
    let named = refs.map(|r| if let Target::Decl(to) = r.to { Some(to) } else { None });
    named.filter(|to| *to != Some(d)).collect()
}

/// Whether `e`, but for its parts and what it names, is worked out from the locals alone, or from `states` too, and leaves
/// nothing behind.
fn stays_inside(e: &Expr, states: bool) -> bool {
    match &e.kind {
        ExprKind::Call { callee, .. } => match callee {
            Callee::Fn(_) | Callee::Record(_) | Callee::Variant(..) | Callee::Word(_) | Callee::OnType(..) => true,
            Callee::Rule(_) | Callee::Effect(_) | Callee::Id | Callee::Token => false,
        },
        ExprKind::Unit
        | ExprKind::Bool(_)
        | ExprKind::Int(_)
        | ExprKind::Num(_)
        | ExprKind::Text(_)
        | ExprKind::Interp(_)
        | ExprKind::Lit(_)
        | ExprKind::Local(_)
        | ExprKind::Const(_)
        | ExprKind::Variant { .. }
        | ExprKind::Generic(_)
        | ExprKind::CallValue { .. }
        | ExprKind::Method { .. }
        | ExprKind::Prop { .. }
        | ExprKind::Index { .. }
        | ExprKind::With { .. }
        | ExprKind::TryCall(_)
        | ExprKind::Premise(_)
        | ExprKind::Lambda(_)
        | ExprKind::Unary(..)
        | ExprKind::Binary(..)
        | ExprKind::Compare(..)
        | ExprKind::Is { .. }
        | ExprKind::Range { .. }
        | ExprKind::Around { .. }
        | ExprKind::Tuple(_)
        | ExprKind::List(_)
        | ExprKind::SetOf(_)
        | ExprKind::MapOf(_)
        | ExprKind::ArrayFill(_)
        | ExprKind::If { .. }
        | ExprKind::Else { .. }
        | ExprKind::Fail(_)
        | ExprKind::Match { .. }
        | ExprKind::Block(_)
        | ExprKind::Old(_) => true,
        // Now one body stands there and now another ([`crate::fill`]).
        ExprKind::Hole { .. } => false,
        ExprKind::State(_) => states,
        ExprKind::EffectRead(_)
        | ExprKind::Emit { .. }
        | ExprKind::Start { .. }
        | ExprKind::All { .. }
        | ExprKind::Race { .. }
        | ExprKind::Liveness { .. }
        | ExprKind::Borrow { .. }
        | ExprKind::Take { .. }
        | ExprKind::Mint { .. }
        | ExprKind::Atomic { .. }
        | ExprKind::Device { .. }
        | ExprKind::DeviceWrites(_)
        | ExprKind::LiveValues { .. } => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Halt;
    use spec_lang_ir::load_sources;
    use spec_lang_types::Checked;

    const PROGRAM: &str = r#"
type Spot(row: Int, col: Int);
type Near = Int where self < limit;
type Deep(f: Int, g: Option[Spot]);
const limit: Int = (1..=9).fold(0, (sum, n) => sum + n);
state seen: Int = 1;
fn total(xs: List[Int], by: Int) -> Int = xs.fold(0, (sum, x) => sum + x * by);
fn within(xs: List[Int]) -> Int = xs.filter(it < limit).size + total(xs, by: 1);
fn near(n: Near) -> Near = n;
fn far(s: Spot, d: Deep) -> Int = (1..=20).fold(s.row, (sum, n) => sum + n * s.col) + d.f;
fn worst(n: Int) -> Int = (1..=30).fold(n, (sum, x) => sum + (x - n).abs());
fn reads() -> Int = seen;
fn reads_too() -> Int = reads() + 1;
fn asks(f: (Int) -> Int) -> Int = f(1);
fn picks[T](xs: List[T]) -> Int = xs.size;
fn missing(n: Int) -> Int = ?missing;
fn misses(n: Int) -> Int = missing(n) + 1;
fn by_name(n: Int) -> Int = { let next = x => x + 1; return next(n); }
fn in_place(xs: List[Int]) -> Int = xs.map(x => x + 1).sort(key: x => 0 - x).size;
rule writes(k: Int) = {
  let next = x => { seen = seen + x; return seen; };
  let called = [next(k), 0][0];
  let given = [k].map(next).size;
  let kept = [next].size;
  let there = [k].map(x => x + seen).sort(key: x => 0 - x).size;
}
"#;

    fn program() -> Checked {
        Checked::typed(load_sources(vec![("m".into(), "m.slg".into(), PROGRAM.into())]).unwrap()).unwrap()
    }

    fn named(p: &Program, name: &str) -> FnId {
        FnId(p.fns.iter().position(|f| f.info.name == name).unwrap() as u32)
    }

    fn typed(p: &Program, name: &str) -> TypeId {
        TypeId(p.types.iter().position(|t| t.info.name == name).unwrap() as u32)
    }

    #[test]
    fn only_a_function_of_its_arguments_is_closed_and_one_that_reads_states_only_looks() {
        let p = program();
        let names = [
            "total",
            "within",
            "near",
            "far",
            "worst",
            "reads",
            "reads_too",
            "asks",
            "picks",
            "missing",
            "misses",
            "by_name",
            "in_place",
        ];
        let found = |which: Vec<bool>| -> Vec<&str> {
            names.into_iter().filter(|n| which[named(&p.prog, n).index()]).collect()
        };
        let alone = ["total", "within", "near", "far", "worst", "in_place"];
        assert_eq!(found(closed(&p.prog, &p.typed)), alone);
        let look = ["total", "within", "near", "far", "worst", "reads", "reads_too", "in_place"];
        assert_eq!(found(quiet(&p.prog, &p.typed)), look);
    }

    /// Nobody knows what a function from elsewhere does: what calls it, or gives it to somebody who can, may write.
    #[test]
    fn an_expression_with_a_function_from_elsewhere_does_more_than_look() {
        let p = program();
        let it = Interp::new(&p).unwrap();
        let lookers = it.constants.shared.lookers(&p.prog, &p.typed);
        let rule = p.prog.rules.iter().find(|r| r.info.name == "writes").unwrap();
        let mut quiet = Vec::new();
        walk_stmts_in_expr(&p.prog, rule.body.expr().unwrap(), &mut |s| {
            if let StmtKind::Let { name, value, .. } = &s.kind
                && is_quiet(&p.prog, &p.typed, &lookers, value)
            {
                quiet.push(name.to_string());
            }
        });
        assert_eq!(quiet, ["there"]);
    }

    fn call(it: &mut Interp<'_>, f: FnId, args: &[Value]) -> Halted<Value> {
        let mut env = Env::for_call(Vec::new(), Vec::new());
        for (p, v) in it.prog.func(f).params.iter().zip(args) {
            env.push(p.name, v.clone());
        }
        it.call_bound(f, env)
    }

    /// Each call as often as it takes to be known, with every number of steps that ends it early, and at little depth.
    #[test]
    fn nobody_can_tell_that_an_answer_was_known() {
        let p = program();
        let spot = |row, col| Value::Record(typed(&p.prog, "Spot"), Rc::new([Value::Int(row), Value::Int(col)]));
        let deep = |f, s| {
            let g = Value::Variant(p.prog.option_type, 1, Rc::new([s]));
            Value::Record(typed(&p.prog, "Deep"), Rc::new([Value::Int(f), g]))
        };
        let xs = Value::list((0..40).map(Value::Int).collect());
        let calls = [
            ("total", vec![xs.clone(), Value::Int(2)]),
            ("within", vec![xs.clone()]),
            ("total", vec![xs.clone(), Value::Int(3)]),
            ("far", vec![spot(1, 2), deep(1, spot(1, 1))]),
            ("far", vec![spot(1, 2), deep(1, spot(1, 1))]),
            ("far", vec![spot(1, 2), deep(1, spot(1, 2))]),
            ("within", vec![xs]),
            ("near", vec![Value::Int(44)]),
            ("near", vec![Value::Int(45)]),
        ];
        let all = |recalls: bool, steps: u64, depth: u32| -> Vec<(Result<String, String>, u64)> {
            let mut base = Interp::new(&p).unwrap();
            if recalls {
                base.recalls(12);
            }
            let mut said = Vec::new();
            for _ in 0..3 {
                let mut it = base.fork();
                it.fuel.left.set(steps);
                it.depth_left = depth;
                for (name, args) in &calls {
                    let gave = call(&mut it, named(&p.prog, name), args);
                    let gave = gave.map(|v| format!("{v:?}")).map_err(|h| match h {
                        Halt::Fatal(d) => format!("{d:?}"),
                        other => format!("{other:?}"),
                    });
                    said.push((gave, it.steps_left()));
                }
            }
            said
        };
        let (full, deep_enough) = (100_000, 1000);
        let took = full - all(false, full, deep_enough).last().unwrap().1;
        for steps in (0..=took + 1).step_by(7) {
            assert_eq!(all(true, steps, deep_enough), all(false, steps, deep_enough), "{steps} of {took} steps");
        }
        for depth in 0..14 {
            assert_eq!(all(true, full, depth), all(false, full, depth), "a depth of {depth}");
        }
    }

    /// One that never finds a known answer is asked no more, and after a while it is asked again.
    #[test]
    fn what_does_not_pay_rests() {
        let p = program();
        let mut it = Interp::new(&p).unwrap();
        it.recalls(12);
        let recall = it.recall.clone().unwrap();
        let f = named(&p.prog, "worst");
        let rests = || recall.pays[f.index()].get().rests;
        for n in 0..i128::from(TRIAL) {
            assert_eq!(rests(), 0, "call {n}");
            call(&mut it, f, &[Value::Int(n)]).unwrap();
        }
        assert_eq!(rests(), REST);
        call(&mut it, f, &[Value::Int(0)]).unwrap();
        assert_eq!(rests(), REST - 1);
        let short = named(&p.prog, "near");
        call(&mut it, short, &[Value::Int(1)]).unwrap();
        assert_eq!(recall.pays[short.index()].get().rests, REST, "it is made as fast as it is looked up");
    }
}
