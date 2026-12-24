//! The terms that were made, by type and weight, and what each gives in every example. A term is made of lighter ones,
//! so its operation is all there is to evaluate; and one that gives in every example what a lighter one gives is not
//! kept.

use crate::form::Written;
use crate::hash::Quick;
use crate::ops::{Kind, MOST_TERMS, Math, Op, TypeNo};
use crate::scratch::Ready;
use crate::values::{No, STOPS, Values};
use spec_lang_engine::display::interpolate;
use spec_lang_engine::fill::Fills;
use spec_lang_engine::{Env, Interp, Value};
use spec_lang_ir::*;
use spec_lang_syntax::{FileId, Span};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

pub(crate) type TermNo = u32;

/// The operation of a term that is the item a function is asked of.
const ITEM: u32 = u32::MAX;

/// Receivers of a member that asks a function are no heavier than this.
const RECEIVER: u16 = 2;

/// So many items, over all examples, are what a function is told apart by.
const ITEMS: usize = 24;

/// What making and keeping a term takes, in evaluation steps, and what bringing its parts to an operation does.
const TERM: u64 = 2;
const ASIDE: u64 = 3;

/// A term that takes more steps than this in one example is no short body.
const ONE: u64 = 20_000;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Term {
    op: u32,
    terms: [TermNo; MOST_TERMS],
    pub(crate) weight: u16,
    pub(crate) ty: TypeNo,
    /// It reads something: a local, a state, a constant. What does not is the same everywhere.
    pub(crate) reads: bool,
    /// It has a number or a name in it that only an example has.
    pub(crate) special: bool,
    /// The function it asks, a term of the bank for its receiver.
    body: Option<TermNo>,
}

/// Where a term is evaluated: an interpreter, which several may share, and the locals.
#[derive(Clone, Debug)]
pub(crate) struct Example {
    pub(crate) at: usize,
    pub(crate) env: Env,
}

/// What all banks of a search share.
pub(crate) struct Shared<'a, 'p> {
    pub(crate) ready: &'a [Ready],
    /// The types that the operations count by, as many as there are.
    pub(crate) types: usize,
    pub(crate) item: Name,
    pub(crate) interps: Vec<RefCell<Interp<'p>>>,
    pub(crate) values: RefCell<Values>,
    pub(crate) fills: Arc<Fills>,
    /// What an operation gives that nothing but its terms decides.
    known: RefCell<HashMap<(u32, [No; MOST_TERMS]), No, Quick>>,
}

impl<'a, 'p> Shared<'a, 'p> {
    pub(crate) fn new(
        ready: &'a [Ready],
        types: usize,
        item: Name,
        mut interps: Vec<Interp<'p>>,
        fills: Arc<Fills>,
    ) -> Self {
        interps.iter_mut().for_each(|it| it.fills = Some(fills.clone()));
        let interps = interps.into_iter().map(|it| RefCell::new(it.at_most(2 * ONE))).collect();
        Shared { ready, types, item, interps, values: RefCell::new(Values::new()), fills, known: RefCell::default() }
    }
}

pub(crate) struct Bank<'s, 'a, 'p> {
    shared: &'s Shared<'a, 'p>,
    examples: Vec<Example>,
    /// The type of the item, in the bank of what a function may give.
    item: Option<TypeNo>,
    pub(crate) terms: Vec<Term>,
    /// What each gives in each example, one term after another.
    rows: Vec<No>,
    /// By type and weight.
    of: Vec<Vec<Vec<TermNo>>>,
    seen: HashSet<(TypeNo, Rc<[No]>), Quick>,
    /// Every term up to this weight is there.
    pub(crate) whole: u16,
    /// For each receiver what a function of its items may give.
    inner: BTreeMap<TermNo, Bank<'s, 'a, 'p>>,
    pub(crate) spent: u64,
}

impl<'s, 'a, 'p> Bank<'s, 'a, 'p> {
    pub(crate) fn new(shared: &'s Shared<'a, 'p>, examples: Vec<Example>, item: Option<TypeNo>) -> Self {
        let of = vec![vec![Vec::new()]; shared.types];
        let (terms, rows, seen, inner) = (Vec::new(), Vec::new(), HashSet::default(), BTreeMap::new());
        Bank { shared, examples, item, terms, rows, of, seen, whole: 0, inner, spent: 0 }
    }

    /// What a term gives in every example.
    pub(crate) fn row(&self, t: TermNo) -> &[No] {
        let n = self.examples.len();
        &self.rows[t as usize * n..][..n]
    }

    pub(crate) fn term(&self, t: TermNo) -> &Term {
        &self.terms[t as usize]
    }

    /// The terms of a type that weigh so much.
    pub(crate) fn weighing(&self, ty: TypeNo, weight: u16) -> &[TermNo] {
        self.of.get(ty as usize).and_then(|of| of.get(weight as usize)).map_or(&[], Vec::as_slice)
    }

    /// Every term there is was made: no operation can weigh more with what the heaviest of them weighs. Of a type with
    /// three values there are three.
    pub(crate) fn is_closed(&self) -> bool {
        let heaviest = self.terms.last().map_or(0, |t| usize::from(t.weight));
        let operation = self.shared.ready.iter().map(|r| usize::from(r.op.weight)).max().unwrap_or(0);
        usize::from(self.whole) >= operation + MOST_TERMS * heaviest
    }

    /// There are terms up to this weight, of the last one perhaps not all.
    pub(crate) fn made(&self) -> u16 {
        self.of.first().map_or(0, |of| u16::try_from(of.len() - 1).unwrap_or(u16::MAX))
    }

    pub(crate) fn bool(&self, n: No) -> Option<bool> {
        self.shared.values.borrow().bool(n)
    }

    pub(crate) fn fails(&self, n: No) -> bool {
        self.shared.values.borrow().fails(n)
    }

    /// A value that is a text.
    pub(crate) fn text_of(&self, n: No) -> Option<String> {
        if let Some(Value::Text(t)) = self.shared.values.borrow().get(n) { Some(t.to_string()) } else { None }
    }

    /// How a value reads inside a text, of those that somebody would show there.
    pub(crate) fn shown(&self, n: No) -> Option<String> {
        let values = self.shared.values.borrow();
        let v = values.get(n)?;
        let is_shown = matches!(
            v,
            Value::Text(_) | Value::Int(_) | Value::Word(..) | Value::Dec(_) | Value::Qty(..) | Value::Date(_)
        );
        let p = self.shared.interps.first()?.borrow().prog;
        is_shown.then(|| interpolate(p, v))
    }

    /// Which variant of a sum type a value is.
    pub(crate) fn tag(&self, n: No) -> Option<u32> {
        if let Some(Value::Variant(_, tag, _)) = self.shared.values.borrow().get(n) { Some(*tag) } else { None }
    }

    /// The operations that make a value of this type of its parts, and the types of those.
    pub(crate) fn makers(&self, ty: TypeNo) -> Vec<(u32, Vec<TypeNo>)> {
        let ops = (0..).zip(self.shared.ready).filter(|(_, r)| r.op.makes && r.op.gives == ty);
        ops.map(|(i, r)| (i, r.op.takes.clone())).collect()
    }

    /// The parts of which the operation makes the value `n`, if it does.
    pub(crate) fn held(&mut self, op: u32, n: No, e: usize) -> Option<Vec<No>> {
        let parts: Vec<Value> = match self.shared.values.borrow().get(n)? {
            Value::Record(_, fields) | Value::Variant(_, _, fields) => fields.to_vec(),
            _ => return None,
        };
        let takes = self.shared.ready.get(op as usize)?.op.takes.len();
        let parts: Vec<No> = parts.into_iter().map(|v| self.shared.values.borrow_mut().number(v)).collect();
        (parts.len() == takes && self.gives(op, &parts, e) == n).then_some(parts)
    }

    /// The operations of a type that a sum or a product is made with.
    pub(crate) fn math(&self, ty: TypeNo) -> BTreeMap<Math, u32> {
        let ops = (0..).zip(self.shared.ready).filter(|(_, r)| r.op.gives == ty);
        ops.filter_map(|(i, r)| Some((r.op.math?, i))).collect()
    }

    /// Whether the operation is one of `a + b + c`.
    pub(crate) fn is_chain(&self, op: u32) -> bool {
        self.shared.ready.get(op as usize).is_some_and(|r| r.op.is_chain())
    }

    /// The two terms of a term that this operation of two made.
    pub(crate) fn parts_of(&self, t: TermNo, op: u32) -> Option<[TermNo; 2]> {
        let term = self.term(t);
        (term.op == op).then(|| [term.terms[0], term.terms[1]])
    }

    /// What the operation gives of these values.
    pub(crate) fn gives(&mut self, op: u32, of: &[No], e: usize) -> No {
        let Some(ready) = self.shared.ready.get(op as usize) else { return STOPS };
        let mut all = [STOPS; MOST_TERMS];
        all.iter_mut().zip(of).for_each(|(at, n)| *at = *n);
        self.spent += 1;
        self.apply(op, &ready.op, all, e)
    }

    /// What times `by` is `n`, of whole numbers.
    pub(crate) fn divided(&self, n: No, by: No) -> No {
        let whole = {
            let values = self.shared.values.borrow();
            match (values.get(n), values.get(by)) {
                (Some(Value::Int(n)), Some(Value::Int(by))) if *by != 0 && n % by == 0 => Some(n / by),
                _ => None,
            }
        };
        whole.map_or(STOPS, |n| self.shared.values.borrow_mut().number(Value::Int(n)))
    }

    fn op(&self, t: &Term) -> Option<&'a Op> {
        self.shared.ready.get(t.op as usize).map(|r| &r.op)
    }

    /// Makes every term of the next weight, unless that takes more than `most` steps: then `false`, and the last weight
    /// has a part of its terms.
    pub(crate) fn grow(&mut self, most: u64) -> bool {
        let weight = self.whole + 1;
        self.spent += TERM;
        self.of.iter_mut().for_each(|of| of.push(Vec::new()));
        if weight == 1
            && let Some(ty) = self.item
        {
            self.leaf(ITEM, ty, weight, Some(self.shared.item));
        }
        for (i, r) in self.shared.ready.iter().enumerate() {
            let Ok(i) = u32::try_from(i) else { break };
            let left = match weight.checked_sub(r.op.weight) {
                Some(left) => left,
                None => continue,
            };
            match r.op.kind {
                Kind::Local(name) => {
                    if left == 0 {
                        self.leaf(i, r.op.gives, weight, Some(name));
                    }
                }
                Kind::Each { item, gives } => self.each(i, r, (item, gives), (weight, left), most),
                _ if r.op.takes.is_empty() => {
                    if left == 0 {
                        self.leaf(i, r.op.gives, weight, None);
                    }
                }
                _ => self.combine(i, &r.op, (weight, left), &mut [0; MOST_TERMS], 0, most),
            }
            if self.spent >= most {
                return false;
            }
        }
        self.whole = weight;
        true
    }

    fn leaf(&mut self, op: u32, ty: TypeNo, weight: u16, local: Option<Name>) {
        let ready = self.shared.ready.get(op as usize);
        let is_fixed = ready.is_some_and(|r| r.op.kind == Kind::Fixed);
        let row: Vec<No> = (0..self.examples.len())
            .map(|e| match local {
                Some(name) => {
                    let v = self.examples[e].env.get(name).cloned();
                    v.map_or(STOPS, |v| self.shared.values.borrow_mut().number(v))
                }
                None => self.evaluate(op, [STOPS; MOST_TERMS], e, None),
            })
            .collect();
        let special = ready.is_some_and(|r| r.op.weight >= crate::ops::SPECIAL);
        let term = Term { op, terms: [0; MOST_TERMS], weight, ty, reads: !is_fixed, special, body: None };
        self.keep(term, row);
    }

    /// Every way to give the operation terms that weigh `left` together, from the place `at` on.
    fn combine(
        &mut self,
        i: u32,
        op: &Op,
        (weight, left): (u16, u16),
        terms: &mut [TermNo; MOST_TERMS],
        at: usize,
        most: u64,
    ) {
        let rest = op.takes.len() - at;
        if rest == 0 {
            self.make(i, op, weight, terms);
            return;
        }
        let Some(spare) = usize::from(left).checked_sub(rest) else { return };
        // The last one weighs all that is left.
        let lightest = if rest == 1 { spare + 1 } else { 1 };
        for w in lightest..=spare + 1 {
            if op.leaf == u8::try_from(at).ok() && w > usize::from(crate::ops::SPECIAL) {
                break;
            }
            let w = u16::try_from(w).unwrap_or(u16::MAX);
            // Terms are added to no weight below the one that is being made.
            for n in 0..self.weighing(op.takes[at], w).len() {
                let t = self.weighing(op.takes[at], w)[n];
                if !self.may_stand(op, at, t, terms) {
                    continue;
                }
                terms[at] = t;
                self.combine(i, op, (weight, left - w), terms, at + 1, most);
                if self.spent >= most {
                    return;
                }
            }
        }
    }

    fn may_stand(&self, op: &Op, at: usize, t: TermNo, before: &[TermNo; MOST_TERMS]) -> bool {
        let term = self.term(t);
        let own = self.op(term);
        // `a + b` and `b + a` are one, and so are `a + (b + c)` and `(a + b) + c`: the last one added has the highest number.
        let is_chain = || op.is_chain() && own.is_some_and(|own| std::ptr::eq(own, op));
        !(op.commutes && at == 1 && (t < before[0] || is_chain() && before[0] < term.terms[1])
            || op.leaf == u8::try_from(at).ok() && own.is_some_and(|own| !own.takes.is_empty())
            || op.of_failing && at == 0 && !own.is_some_and(|own| own.fails))
    }

    fn make(&mut self, i: u32, op: &Op, weight: u16, terms: &[TermNo; MOST_TERMS]) {
        let of = &terms[..op.takes.len()];
        let reads = op.kind == Kind::Reads || of.iter().any(|t| self.term(*t).reads);
        self.spent += TERM;
        // What reads nothing is a number that somebody could have written.
        let is_sum = op.takes.len() > 1 && op.gives == op.takes[0];
        if !reads && is_sum {
            return;
        }
        let special = of.iter().any(|t| self.term(*t).special);
        let mut row = Vec::with_capacity(self.examples.len());
        for e in 0..self.examples.len() {
            let mut gives = [STOPS; MOST_TERMS];
            for (g, t) in gives.iter_mut().zip(of) {
                *g = self.row(*t)[e];
            }
            row.push(self.apply(i, op, gives, e));
        }
        self.keep(Term { op: i, terms: *terms, weight, ty: op.gives, reads, special, body: None }, row);
    }

    /// What the operation gives of these.
    fn apply(&mut self, i: u32, op: &Op, of: [No; MOST_TERMS], e: usize) -> No {
        let n = op.takes.len();
        let shared = self.shared;
        let bool = |n: No| shared.values.borrow().bool(n);
        let fails = |n: No| shared.values.borrow().fails(n);
        match op.kind {
            Kind::And if bool(of[0]) == Some(false) => return of[0],
            Kind::Or if bool(of[0]) == Some(true) => return of[0],
            Kind::And | Kind::Or => return if fails(of[0]) { of[0] } else { of[1] },
            Kind::Else if of[0] == STOPS => return STOPS,
            Kind::Else if fails(of[0]) => return if n == 2 { of[1] } else { self.fallback(i, e) },
            Kind::Else if n == 2 => {
                let none = shared.interps.first().map(|it| it.borrow().prog.option_type);
                let is_none = matches!(shared.values.borrow().get(of[0]), Some(Value::Variant(t, NONE_TAG, _)) if Some(*t) == none);
                if is_none {
                    return of[1];
                }
                if fails(of[1]) {
                    // It is not asked.
                    let some = shared.values.borrow().get(of[0]).cloned();
                    return match some {
                        Some(Value::Variant(t, SOME_TAG, inner)) if Some(t) == none => {
                            inner.first().map_or(STOPS, |v| shared.values.borrow_mut().number(v.clone()))
                        }
                        _ => of[0],
                    };
                }
            }
            _ => {
                if let Some(first) = of[..n].iter().find(|v| fails(**v)) {
                    return *first;
                }
            }
        }
        if op.kind == Kind::Reads {
            return self.evaluate(i, of, e, None);
        }
        if let Some(known) = shared.known.borrow().get(&(i, of)) {
            return *known;
        }
        let gives = self.evaluate(i, of, e, None);
        shared.known.borrow_mut().insert((i, of), gives);
        gives
    }

    /// What stands behind `else`: `fail E`.
    fn fallback(&mut self, i: u32, e: usize) -> No {
        let shared = self.shared;
        let ExprKind::Else { fallback, .. } = &shared.ready[i as usize].expr.kind else { return STOPS };
        let mut it = shared.interps[self.examples[e].at].borrow_mut();
        let gave = it.eval_in(&mut Env::default(), fallback);
        shared.values.borrow_mut().of(gave)
    }

    /// Runs the operation in the example `e`, `among` its locals where it asks a function that may read them.
    fn evaluate(&mut self, i: u32, of: [No; MOST_TERMS], e: usize, among: Option<&Env>) -> No {
        let shared = self.shared;
        let ready = &shared.ready[i as usize];
        let mut env = among.cloned().unwrap_or_default();
        for (name, n) in ready.terms.iter().zip(of) {
            let Some(v) = shared.values.borrow().get(n).cloned() else { return STOPS };
            env.push(*name, v);
        }
        let mut it = shared.interps[self.examples[e].at].borrow_mut();
        if it.steps_left() < ONE {
            let fresh = it.aside().at_most(2 * ONE);
            *it = fresh;
        }
        let before = it.steps_taken();
        let gave = it.eval_in(&mut env, &ready.expr);
        self.spent += ASIDE + it.steps_taken() - before;
        shared.values.borrow_mut().of(gave)
    }

    fn keep(&mut self, term: Term, row: Vec<No>) -> bool {
        if row.iter().all(|n| *n == STOPS) {
            return false;
        }
        let row: Rc<[No]> = row.into();
        if !self.seen.insert((term.ty, row.clone())) {
            return false;
        }
        let Ok(n) = TermNo::try_from(self.terms.len()) else { return false };
        self.terms.push(term);
        self.rows.extend(row.iter());
        if let Some(of) = self.of[term.ty as usize].last_mut() {
            of.push(n);
        }
        true
    }

    // ---- members that ask a function of each item ----

    fn each(&mut self, i: u32, r: &Ready, (item, gives): (TypeNo, TypeNo), (weight, left): (u16, u16), most: u64) {
        // A function in a function is another search.
        let (Some(hole), None) = (r.asks, self.item) else { return };
        for w in 1..=RECEIVER.min(left.saturating_sub(1)) {
            for n in 0..self.weighing(r.op.takes[0], w).len() {
                let receiver = self.weighing(r.op.takes[0], w)[n];
                if !self.term(receiver).reads {
                    continue;
                }
                let body = left - w;
                let Some(mut inner) = self.inner.remove(&receiver).or_else(|| self.of_items(receiver, item)) else {
                    continue;
                };
                while inner.whole < body && inner.spent < most.saturating_sub(self.spent) {
                    inner.grow(most);
                }
                if inner.whole >= body {
                    for b in inner.weighing(gives, body).to_vec() {
                        self.ask(i, r, (receiver, hole), (&inner, b), weight);
                    }
                }
                self.spent += std::mem::take(&mut inner.spent);
                self.inner.insert(receiver, inner);
                if self.spent >= most {
                    return;
                }
            }
        }
    }

    /// The bank of what a function of the items of `receiver` may give: an example for each item in each example.
    fn of_items(&self, receiver: TermNo, item: TypeNo) -> Option<Bank<'s, 'a, 'p>> {
        let mut examples = Vec::new();
        for (e, v) in self.row(receiver).iter().enumerate() {
            let values = self.shared.values.borrow();
            let items: Vec<Value> = match values.get(*v) {
                Some(Value::List(xs)) => xs.iter().cloned().collect(),
                Some(Value::Set(xs)) => xs.iter().cloned().collect(),
                Some(Value::Map(m)) => m.values().cloned().collect(),
                _ => continue,
            };
            // Of a long list the first few, so that every example has a say.
            for x in items.into_iter().take(ITEMS.div_ceil(self.examples.len()).max(3)) {
                let mut env = self.examples[e].env.clone();
                env.push(self.shared.item, x);
                examples.push(Example { at: self.examples[e].at, env });
            }
        }
        examples.truncate(2 * ITEMS);
        (!examples.is_empty()).then(|| Bank::new(self.shared, examples, Some(item)))
    }

    fn ask(
        &mut self,
        i: u32,
        r: &Ready,
        (receiver, hole): (TermNo, Span),
        (inner, body): (&Bank<'s, 'a, 'p>, TermNo),
        weight: u16,
    ) {
        self.spent += TERM;
        // One that does not look at the item gives the same for all of them; and of the item itself there is a shorter
        // way to say it.
        if !inner.mentions_item(body) || inner.term(body).op == ITEM {
            return;
        }
        let shared = self.shared;
        shared.fills.put(hole, Some(Arc::new(inner.expr(body))));
        let mut row = Vec::with_capacity(self.examples.len());
        for e in 0..self.examples.len() {
            let mut of = [STOPS; MOST_TERMS];
            of[0] = self.row(receiver)[e];
            if shared.values.borrow().fails(of[0]) {
                row.push(of[0]);
                continue;
            }
            let env = self.examples[e].env.clone();
            row.push(self.evaluate(i, of, e, Some(&env)));
        }
        let mut terms = [0; MOST_TERMS];
        terms[0] = receiver;
        let special = self.term(receiver).special || inner.term(body).special;
        self.keep(Term { op: i, terms, weight, ty: r.op.gives, reads: true, special, body: Some(body) }, row);
    }

    fn mentions_item(&self, t: TermNo) -> bool {
        let term = self.term(t);
        term.op == ITEM
            || self.op(term).is_some_and(|op| (0..op.takes.len()).any(|n| self.mentions_item(term.terms[n])))
    }

    // ---- a term as an expression and as text ----

    /// The term as the program would run it. What the functions in it give is told apart ([`Self::asks`]).
    pub(crate) fn expr(&self, t: TermNo) -> Expr {
        let term = self.term(t);
        let Some(ready) = self.shared.ready.get(term.op as usize) else {
            return Expr::new(ExprKind::Local(self.shared.item), Span::new(FileId(0), 0, 0));
        };
        let of = ready.terms.iter().zip(term.terms).map(|(_, t)| self.expr(t)).collect();
        self.made_of(term.op, of).unwrap_or_else(|| (*ready.expr).clone())
    }

    /// The operation with these in the places of its terms.
    pub(crate) fn made_of(&self, op: u32, of: Vec<Expr>) -> Option<Expr> {
        let ready = self.shared.ready.get(op as usize)?;
        let of: Vec<(Name, Expr)> = ready.terms.iter().copied().zip(of).collect();
        let mut e = (*ready.expr).clone();
        put(&mut e, &of);
        Some(e)
    }

    /// The same as source; `is_fixed` says of a place whether what stands there reads nothing.
    pub(crate) fn written(&self, op: u32, of: &[Written], is_fixed: &dyn Fn(usize) -> bool) -> Written {
        let Some(ready) = self.shared.ready.get(op as usize) else { return Written::word("it") };
        // `n > 3`, not `3 < n`.
        match &ready.op.turned {
            Some(turned) if is_fixed(0) && !is_fixed(1) => turned.with(of),
            _ => ready.op.form.with(of),
        }
    }

    /// What stands at the hole of each function that the term asks. `false`: one of them stands for two.
    pub(crate) fn asks(&self, t: TermNo, out: &mut Vec<(Span, TermNo, TermNo)>) -> bool {
        let term = self.term(t);
        let Some(ready) = self.shared.ready.get(term.op as usize) else { return true };
        if let (Some(hole), Some(body)) = (ready.asks, term.body) {
            match out.iter().find(|(at, ..)| *at == hole) {
                Some((_, receiver, other)) if (*receiver, *other) != (term.terms[0], body) => return false,
                Some(_) => {}
                None => out.push((hole, term.terms[0], body)),
            }
        }
        (0..ready.op.takes.len()).all(|n| self.asks(term.terms[n], out))
    }

    /// The body of a function that is asked of the items of `receiver`.
    pub(crate) fn asked(&self, receiver: TermNo, body: TermNo) -> Option<Expr> {
        self.inner.get(&receiver).map(|inner| inner.expr(body))
    }

    /// The term as source, a part of it by the words that `called` has for it.
    pub(crate) fn text(&self, t: TermNo, called: &dyn Fn(TermNo) -> Option<String>) -> Written {
        let term = self.term(t);
        if let Some(text) = called(t) {
            return Written::word(&text);
        }
        let Some(op) = self.op(term) else { return Written::word("it") };
        let mut terms: Vec<Written> = (0..op.takes.len()).map(|n| self.text(term.terms[n], called)).collect();
        if let (Some(body), Some(inner)) = (term.body, self.inner.get(&term.terms[0])) {
            terms.push(inner.text(body, &|_| None));
        }
        // `a + b + c`, not `c + (a + b)`.
        match &op.turned {
            Some(turned) if op.is_chain() && self.term(term.terms[1]).op == term.op => turned.with(&terms),
            _ => self.written(term.op, &terms, &|n| !self.term(term.terms[n]).reads),
        }
    }

    /// The field of a sum that the term reads of another one: `until` of `s.until`.
    pub(crate) fn field_of(&self, t: TermNo, of: TermNo) -> Option<Name> {
        let term = self.term(t);
        let ready = self.shared.ready.get(term.op as usize)?;
        match &ready.expr.kind {
            ExprKind::Prop { name, .. } if term.terms[0] == of && ready.op.takes.len() == 1 => Some(*name),
            _ => None,
        }
    }

    /// Calls `f` on the term and on all it is made of in this bank.
    pub(crate) fn walk(&self, t: TermNo, f: &mut dyn FnMut(TermNo)) {
        f(t);
        let term = *self.term(t);
        let takes = self.op(&term).map_or(0, |op| op.takes.len());
        term.terms[..takes].iter().for_each(|t| self.walk(*t, f));
    }
}

/// Puts expressions in the places of these locals. `e` is an operation of [`crate::ops`], so no other form comes here.
fn put(e: &mut Expr, of: &[(Name, Expr)]) {
    let go = |x: &mut Expr| put(x, of);
    match &mut e.kind {
        ExprKind::Local(name) => {
            if let Some((_, x)) = of.iter().find(|(n, _)| n == name) {
                *e = x.clone();
            }
        }
        ExprKind::Unary(_, x) | ExprKind::Quant(x, _) | ExprKind::Prop { recv: x, .. } => go(x),
        ExprKind::Binary(_, l, r) => {
            go(l);
            go(r);
        }
        ExprKind::Compare(first, rest) => {
            go(first);
            rest.iter_mut().for_each(|(_, x)| go(x));
        }
        ExprKind::Index { recv, key } => {
            go(recv);
            go(key);
        }
        ExprKind::Method { recv, args, .. } => {
            go(recv);
            args.iter_mut().for_each(|a| go(&mut a.value));
        }
        ExprKind::With { recv, fields } => {
            go(recv);
            fields.iter_mut().for_each(|(_, x)| go(x));
        }
        ExprKind::Else { value, fallback, .. } => {
            go(value);
            go(fallback);
        }
        ExprKind::Is { value, pattern, .. } => {
            go(value);
            in_pattern(pattern, of);
        }
        ExprKind::Tuple(xs) | ExprKind::List(xs) | ExprKind::SetOf(xs) => xs.iter_mut().for_each(go),
        ExprKind::Range { lo, hi, .. } => {
            go(lo);
            go(hi);
        }
        ExprKind::Interp(parts) => parts.iter_mut().for_each(|x| {
            if let InterpPart::Expr(x) = x {
                go(x);
            }
        }),
        ExprKind::Call { args, .. } => {
            let given = args.written().iter().map(|i| *i as usize);
            let given: Vec<(usize, Expr)> = given.filter_map(|i| Some((i, args[i].clone()?))).collect();
            let given = given.into_iter().map(|(i, mut x)| {
                put(&mut x, of);
                (i, x)
            });
            *args = Args::given(args.len(), given.collect::<Vec<_>>());
        }
        _ => {}
    }
}

fn in_pattern(pattern: &mut Pattern, of: &[(Name, Expr)]) {
    match pattern {
        Pattern::Value(x) => put(x, of),
        Pattern::Variant { args, .. } => args.iter_mut().for_each(|a| in_pattern(&mut a.pattern, of)),
        _ => {}
    }
}
