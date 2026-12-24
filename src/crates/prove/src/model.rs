//! What a term is worth on one run, the plain way: the inputs have the run's values, and a function is what the
//! evaluator says it is. `None` is "not known": a value that is any, a round of a loop, a part that is not there.
//!
//! It shares the shape of terms with `term.rs` and none of its rules, so a wrong rule shows as a difference (`audit.rs`).

use crate::draw::STEPS;
use crate::encode::{Encoder, Meaning};
use crate::sorts::Sorts;
use crate::term::{Coll, Terms, floor_mod};
use crate::value::{Val, val, value};
use spec_lang_ir::{FnId, LabelSet};
use spec_lang_lir::eval::show::interpolate;
use spec_lang_lir::eval::value::Value;
use spec_lang_lir::eval::{Halt, Halted, Machine};
use spec_lang_lir::{DTy, LTy, Prim};
use spec_lang_proof::{Op, Sort, TermId};
use spec_lang_syntax::{FileId, Span};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// How many numbers between two ends are tried one by one.
const SPAN: i128 = 2_000;

/// What a bound variable stands for while a body is looked at.
#[derive(Clone, Debug)]
enum Bound {
    One(Val),
    /// Any value but those that were tried: a member of nothing.
    Elsewhere,
    /// The variable of a body that is looked at from outside: nothing is known of it.
    Open,
}

/// One run: the values of the inputs, and an evaluator for the functions.
#[derive(Debug)]
pub struct Model<'a, 'l> {
    terms: &'a mut Terms,
    sorts: &'a mut Sorts<'l>,
    meanings: &'a BTreeMap<u32, Meaning>,
    /// At the world the run starts from.
    machine: &'a Machine<'l>,
    vars: BTreeMap<TermId, Val>,
    /// Closed terms.
    known: BTreeMap<TermId, Option<Val>>,
    /// Calls, by their arguments and the states.
    called: BTreeMap<(FnId, Vec<Val>), Called>,
    /// Terms that may still be looked at. At 0 nothing more is known, and what was found out here counts for nothing.
    pub looks: u64,
}

impl<'a, 'l> Model<'a, 'l> {
    pub fn new(enc: &'a mut Encoder<'l>, machine: &'a Machine<'l>, vars: BTreeMap<TermId, Val>, looks: u64) -> Self {
        let Encoder { terms, sorts, meanings, .. } = enc;
        Model { terms, sorts, meanings, machine, vars, known: BTreeMap::new(), called: BTreeMap::new(), looks }
    }

    pub fn truth(&mut self, t: TermId) -> Option<bool> {
        match self.value(t)? {
            Val::Bool(b) => Some(b),
            _ => None,
        }
    }

    /// The term, for a person who looks for a defect.
    pub fn show(&self, t: TermId) -> String {
        self.terms.show(t)
    }

    pub fn value(&mut self, t: TermId) -> Option<Val> {
        self.eval(t, &mut Vec::new())
    }

    fn eval(&mut self, t: TermId, bound: &mut Vec<Bound>) -> Option<Val> {
        let open = self.terms.loose(t).ok()? > 0;
        if let (false, Some(known)) = (open, self.known.get(&t)) {
            return known.clone();
        }
        self.looks = self.looks.saturating_sub(1);
        if self.looks == 0 {
            return None;
        }
        let v = self.work_out(t, bound);
        if !open {
            self.known.insert(t, v.clone());
        }
        v
    }

    fn all(&mut self, ts: &[TermId], bound: &mut Vec<Bound>) -> Option<Vec<Val>> {
        ts.iter().map(|&t| self.eval(t, bound)).collect()
    }

    fn int(&mut self, t: TermId, bound: &mut Vec<Bound>) -> Option<i128> {
        match self.eval(t, bound)? {
            Val::Int(n) => Some(n),
            _ => None,
        }
    }

    fn bool(&mut self, t: TermId, bound: &mut Vec<Bound>) -> Option<bool> {
        match self.eval(t, bound)? {
            Val::Bool(b) => Some(b),
            _ => None,
        }
    }

    fn is_elsewhere(&self, t: TermId, bound: &[Bound]) -> bool {
        match self.terms.op(t).map(|t| &t.op) {
            Ok(Op::Bound(n, _)) => {
                let at = bound.len().checked_sub(1 + *n as usize);
                matches!(at.and_then(|i| bound.get(i)), Some(Bound::Elsewhere))
            }
            _ => false,
        }
    }

    fn work_out(&mut self, t: TermId, bound: &mut Vec<Bound>) -> Option<Val> {
        let term = self.terms.op(t).ok()?.clone();
        let args = &term.args[..];
        Some(match &term.op {
            Op::True => Val::Bool(true),
            Op::False => Val::Bool(false),
            Op::Not => Val::Bool(!self.bool(args[0], bound)?),
            Op::And | Op::Or => {
                let zero = term.op == Op::Or;
                let mut sure = true;
                for &a in args {
                    match self.bool(a, bound) {
                        Some(b) if b == zero => return Some(Val::Bool(zero)),
                        Some(_) => {}
                        None => sure = false,
                    }
                }
                return sure.then_some(Val::Bool(!zero));
            }
            Op::Eq => {
                if args[0] == args[1] {
                    return Some(Val::Bool(true));
                }
                if self.is_elsewhere(args[0], bound) || self.is_elsewhere(args[1], bound) {
                    return Some(Val::Bool(false));
                }
                Val::Bool(self.eval(args[0], bound)? == self.eval(args[1], bound)?)
            }
            Op::Ite => match self.bool(args[0], bound) {
                Some(c) => self.eval(args[if c { 1 } else { 2 }], bound)?,
                None => {
                    let (a, b) = (self.eval(args[1], bound)?, self.eval(args[2], bound)?);
                    return (a == b).then_some(a);
                }
            },
            Op::Int(n) => Val::Int(*n),
            Op::Add => {
                let mut sum = 0i128;
                for &a in args {
                    sum = sum.checked_add(self.int(a, bound)?)?;
                }
                Val::Int(sum)
            }
            Op::Scale(n) => Val::Int(n.checked_mul(self.int(args[0], bound)?)?),
            Op::Mod(m) => Val::Int(floor_mod(self.int(args[0], bound)?, *m)?),
            Op::Le => Val::Bool(self.int(args[0], bound)? <= self.int(args[1], bound)?),
            Op::Var(..) => self.vars.get(&t)?.clone(),
            Op::Lit(n, s) if *s == self.sorts.text => Val::Text(Rc::from(self.sorts.text_of(*n)?)),
            Op::Lit(..) => return None,
            Op::App(f, _) => match self.terms.coll_by(*f).cloned() {
                Some(coll) => self.collection(&coll, args, bound)?,
                None => self.function(*f, args, bound)?,
            },
            Op::Con(c) => Val::Data(*c, Rc::new(self.all(args, bound)?)),
            Op::Sel(c, n) => match self.eval(args[0], bound)? {
                Val::Data(d, fields) if d == *c => fields.get(*n as usize)?.clone(),
                _ => return None,
            },
            Op::Is(c) => match self.eval(args[0], bound)? {
                Val::Data(d, _) => Val::Bool(d == *c),
                _ => return None,
            },
            Op::Empty(s) => match self.terms.bank.sort_at(*s).ok()? {
                Sort::Map(..) => Val::Map(Rc::default()),
                _ => Val::Seq(Rc::default()),
            },
            Op::Has => {
                if self.is_elsewhere(args[1], bound) {
                    return Some(Val::Bool(false));
                }
                let of = self.eval(args[0], bound)?;
                let x = self.eval(args[1], bound)?;
                match of {
                    Val::Map(m) => Val::Bool(m.contains_key(&x)),
                    Val::Seq(s) => Val::Bool(s.contains(&x)),
                    _ => return None,
                }
            }
            Op::Get => match (self.eval(args[0], bound)?, self.eval(args[1], bound)?) {
                (Val::Map(m), k) => m.get(&k)?.clone(),
                _ => return None,
            },
            Op::Store | Op::Remove => {
                let Val::Map(m) = self.eval(args[0], bound)? else { return None };
                let mut m = Rc::unwrap_or_clone(m);
                let k = self.eval(args[1], bound)?;
                match args.get(2) {
                    Some(&v) => _ = m.insert(k, self.eval(v, bound)?),
                    None => _ = m.remove(&k),
                }
                Val::Map(Rc::new(m))
            }
            Op::Push => {
                let mut s = self.seq(args[0], bound)?;
                s.push(self.eval(args[1], bound)?);
                Val::seq(s)
            }
            Op::Concat => {
                let mut s = self.seq(args[0], bound)?;
                s.extend(self.seq(args[1], bound)?);
                Val::seq(s)
            }
            Op::Bound(n, _) => match bound.get(bound.len().checked_sub(1 + *n as usize)?)? {
                Bound::One(v) => v.clone(),
                Bound::Elsewhere | Bound::Open => return None,
            },
            Op::Forall(_) => return self.quantified(args[0], true, bound),
            Op::Exists(_) => return self.quantified(args[0], false, bound),
            Op::Agg => {
                let mut sum = 0i128;
                for with in members(&self.eval(args[0], bound)?)? {
                    sum = sum.checked_add(self.under(with, |s, bound| s.int(args[1], bound), bound)?)?;
                }
                Val::Int(sum)
            }
        })
    }

    /// `f` with these values for the innermost bound variables, `Bound(0)` first.
    fn under<T>(
        &mut self,
        with: Vec<Val>,
        f: impl FnOnce(&mut Self, &mut Vec<Bound>) -> T,
        bound: &mut Vec<Bound>,
    ) -> T {
        let depth = bound.len();
        bound.extend(with.into_iter().rev().map(Bound::One));
        let r = f(self, bound);
        bound.truncate(depth);
        r
    }

    fn seq(&mut self, t: TermId, bound: &mut Vec<Bound>) -> Option<Vec<Val>> {
        match self.eval(t, bound)? {
            Val::Seq(s) => Some(Rc::unwrap_or_clone(s)),
            _ => None,
        }
    }

    // ---- quantifiers

    /// Tries the members of whatever the body asks for, the values it compares with, and any other at once.
    fn quantified(&mut self, body: TermId, all: bool, bound: &mut Vec<Bound>) -> Option<Val> {
        let mut tries = BTreeSet::new();
        let mut sure = self.tries(body, 0, bound, &mut tries, &mut BTreeSet::new());
        for v in tries {
            match self.under(vec![v], |s, bound| s.bool(body, bound), bound) {
                Some(b) if b != all => return Some(Val::Bool(!all)),
                Some(_) => {}
                None => sure = false,
            }
        }
        bound.push(Bound::Elsewhere);
        let elsewhere = self.bool(body, bound);
        bound.pop();
        // A number past every end that is named is as any other past it: the ends' neighbours were tried.
        match elsewhere {
            Some(b) if b == all && sure => Some(Val::Bool(all)),
            _ => None,
        }
    }

    /// Whether `out` has every value that the body tells from the rest.
    fn tries(
        &mut self,
        t: TermId,
        depth: u32,
        bound: &mut Vec<Bound>,
        out: &mut BTreeSet<Val>,
        seen: &mut BTreeSet<(TermId, u32)>,
    ) -> bool {
        if !seen.insert((t, depth)) || self.terms.loose(t).is_ok_and(|n| n <= depth) {
            return true;
        }
        self.looks = self.looks.saturating_sub(1);
        if self.looks == 0 {
            return false;
        }
        let Ok(term) = self.terms.op(t).cloned() else { return false };
        let own = |s: &Self, a: TermId| matches!(s.terms.op(a).map(|t| &t.op), Ok(Op::Bound(n, _)) if *n == depth);
        // What stands beside the variable is looked at from outside the body, where the variables bound in it are open.
        let mut outside = |s: &mut Self, a: TermId| {
            let around = bound.len();
            bound.resize(around + depth as usize + 1, Bound::Open);
            let v = s.eval(a, bound);
            bound.truncate(around);
            v
        };
        let mut all = true;
        match (&term.op, &term.args[..]) {
            (Op::Has | Op::Get, &[of, x]) if own(self, x) => match outside(self, of) {
                Some(Val::Map(m)) => out.extend(m.keys().cloned()),
                Some(Val::Seq(s)) => out.extend(s.iter().cloned()),
                _ => all = false,
            },
            (Op::Eq, &[a, b]) if own(self, a) || own(self, b) => {
                let other = if own(self, a) { b } else { a };
                match outside(self, other) {
                    Some(v) => _ = out.insert(v),
                    None => all = false,
                }
            }
            (Op::Le, &[a, b]) if own(self, a) || own(self, b) => {
                let other = if own(self, a) { b } else { a };
                match outside(self, other) {
                    Some(Val::Int(n)) => out.extend((-2..=2).filter_map(|d| n.checked_add(d)).map(Val::Int)),
                    _ => all = false,
                }
            }
            _ => {}
        }
        let binds = match &term.op {
            Op::Forall(_) | Op::Exists(_) => 1,
            Op::Agg => 2,
            _ => 0,
        };
        for (i, &a) in term.args.iter().enumerate() {
            all &= self.tries(a, if i + 1 == term.args.len() { depth + binds } else { depth }, bound, out, seen);
        }
        all
    }

    // ---- functions

    fn collection(&mut self, coll: &Coll, args: &[TermId], bound: &mut Vec<Bound>) -> Option<Val> {
        let place = |n: &Val| match n {
            Val::Int(n) => usize::try_from(*n).ok(),
            _ => None,
        };
        let values = self.all(args, bound)?;
        let items = |v: &Val| match v {
            Val::Seq(s) => Some((**s).clone()),
            _ => None,
        };
        let keys = |v: &Val| match v {
            Val::Map(m) => Some((**m).clone()),
            _ => None,
        };
        Some(match coll {
            Coll::View { keep, item, .. } => {
                let mut out = Vec::new();
                for mut with in members(&values[0])? {
                    with.extend(values[1..].iter().cloned());
                    if self.template(*keep, &with)? == Val::Bool(true) {
                        out.push(self.template(*item, &with)?);
                    }
                }
                Val::seq(out)
            }
            Coll::Order => {
                let mut list = items(&values[0])?;
                let Val::Int(tag) = values[1] else { return None };
                if tag == Prim::ListReversed as i128 {
                    list.reverse();
                } else if tag == Prim::ListSort as i128 {
                    list.sort();
                    if values.get(2) == Some(&Val::Bool(true)) {
                        list.reverse();
                    }
                } else {
                    return None;
                }
                Val::seq(list)
            }
            Coll::Put => {
                let mut list = items(&values[0])?;
                *list.get_mut(place(&values[1])?)? = values[2].clone();
                Val::seq(list)
            }
            Coll::Insert => {
                let (mut list, at) = (items(&values[0])?, place(&values[1])?);
                if at > list.len() {
                    return None;
                }
                list.insert(at, values[2].clone());
                Val::seq(list)
            }
            Coll::Without => {
                let (mut list, at) = (items(&values[0])?, place(&values[1])?);
                if at >= list.len() {
                    return None;
                }
                list.remove(at);
                Val::seq(list)
            }
            Coll::Item => items(&values[0])?.get(place(&values[1])?)?.clone(),
            Coll::SetOf => self.set(items(&values[0])?)?,
            Coll::Union => {
                let mut set = keys(&values[0])?;
                set.extend(keys(&values[1])?);
                Val::Map(Rc::new(set))
            }
            Coll::Difference => {
                let (mut set, without) = (keys(&values[0])?, keys(&values[1])?);
                set.retain(|k, _| !without.contains_key(k));
                Val::Map(Rc::new(set))
            }
            Coll::Range => {
                let (Val::Int(lo), Val::Int(hi)) = (&values[0], &values[1]) else { return None };
                if hi.checked_sub(*lo)? > SPAN {
                    return None;
                }
                self.set((*lo..=*hi).map(Val::Int).collect())?
            }
        })
    }

    /// `keep` or `item` of a [`Coll::View`], which have no bound variables but these.
    fn template(&mut self, t: TermId, with: &[Val]) -> Option<Val> {
        let mut bound: Vec<Bound> = with.iter().rev().cloned().map(Bound::One).collect();
        self.eval(t, &mut bound)
    }

    fn set(&mut self, items: Vec<Val>) -> Option<Val> {
        let unit = self.eval(self.sorts.unit, &mut Vec::new())?;
        Some(Val::Map(Rc::new(items.into_iter().map(|x| (x, unit.clone())).collect())))
    }

    fn typed(&mut self, v: &Val, t: &LTy) -> Option<Value<'l>> {
        value(self.sorts, self.terms, v, t).ok()?
    }

    fn untyped(&mut self, v: &Value<'l>, t: &LTy) -> Option<Val> {
        val(self.sorts, self.terms, v, t).ok()?
    }

    /// Calls a function with these arguments, behind them the states.
    fn call(&mut self, machine: &mut Machine<'l>, f: FnId, values: &[Val]) -> Called {
        let lir = self.machine.lir;
        let d = lir.func(f);
        let mut given = Vec::with_capacity(d.params.len());
        for (p, v) in d.params.iter().zip(values) {
            given.push(Some(self.typed(v, &p.ty)?));
        }
        for (i, (s, v)) in lir.states.iter().zip(&values[d.params.len()..]).enumerate() {
            machine.world[i] = self.typed(v, &s.ty)?;
        }
        match machine.call_fn(f, given) {
            Ok(v) => Some(Ok(self.untyped(&v, &d.result))),
            Err(Halt::Fail(f)) => Some(Err(self.untyped(&Value::Failure(f), &LTy::Failure))),
            Err(_) => None,
        }
    }

    fn function(&mut self, symbol: u32, args: &[TermId], bound: &mut Vec<Bound>) -> Option<Val> {
        let meaning = self.meanings.get(&symbol)?.clone();
        let values = self.all(args, bound)?;
        let nowhere = Span { file: FileId(0), lo: 0, hi: 0 };
        let mut machine = self.machine.fork_within(STEPS);
        let lir = self.machine.lir;
        match &meaning {
            Meaning::Prim(op, types, ty) => {
                let given: Option<Vec<Value<'l>>> = values.iter().zip(types).map(|(v, t)| self.typed(v, t)).collect();
                let v = machine.apply_prim(*op, given?, nowhere).ok()?;
                self.untyped(&v, ty)
            }
            Meaning::Show(ty) => {
                let v = self.typed(&values[0], ty)?;
                Some(Val::Text(Rc::from(interpolate(lir, &v))))
            }
            Meaning::Joined => {
                let mut whole = String::new();
                for v in &values {
                    let Val::Text(t) = v else { return None };
                    whole.push_str(t);
                }
                Some(Val::Text(Rc::from(whole)))
            }
            Meaning::Fn(f) | Meaning::FnFails(f) | Meaning::FnFailure(f) => {
                let called = match self.called.get(&(*f, values.clone())) {
                    Some(known) => known.clone(),
                    None => {
                        let given = self.call(&mut machine, *f, &values);
                        self.looks = self.looks.saturating_sub(STEPS - machine.steps_left());
                        self.called.insert((*f, values), given.clone());
                        given
                    }
                }?;
                match (&meaning, called) {
                    (Meaning::FnFails(_), called) => Some(Val::Bool(called.is_err())),
                    (Meaning::Fn(_), Ok(v)) => v,
                    (Meaning::FnFailure(_), Err(failure)) => failure,
                    _ => None,
                }
            }
            Meaning::Claim(c) => {
                let v = self.typed(&values[0], &lir.claim(*c).self_ty)?;
                yes(machine.claim(&v, *c, LabelSet::NONE))
            }
            Meaning::Is(t @ DTy::Named(id)) => {
                let v = self.typed(&values[0], &LTy::Named(lir.values_of(*id)))?;
                yes(machine.conform(&v, t, LabelSet::NONE))
            }
            Meaning::Is(_) => None,
        }
    }
}

/// What a call gives or fails with, where a term stands for that; `None` for one that is stopped.
type Called = Option<Result<Option<Val>, Option<Val>>>;

fn yes(r: Halted<'_, Option<String>>) -> Option<Val> {
    r.ok().map(|reason| Val::Bool(reason.is_none()))
}

/// Each member as the bound variables of a weight have it, `Bound(0)` first.
fn members(of: &Val) -> Option<Vec<Vec<Val>>> {
    match of {
        Val::Map(m) => Some(m.iter().map(|(k, v)| vec![v.clone(), k.clone()]).collect()),
        Val::Seq(s) => Some(s.iter().map(|x| vec![x.clone()]).collect()),
        _ => None,
    }
}
