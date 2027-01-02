//! The whole numbers that a declaration compares something with: `t.size <= 4 * KB`. Where only one of two programs has
//! one, that is where they may part, and what is drawn seldom comes there.

use super::ask::{Duo, params_of};
use super::pair::Which;
use crate::whole;
use spec_lang_engine::Value;
use spec_lang_ir::refs::{Target, refs_of};
use spec_lang_ir::visit::{claims_in, exprs_of, types_of, walk_expr};
use spec_lang_ir::{CmpOp, DeclRef, Expr, ExprKind, NameTarget, Program, Ty, mentions};
use std::collections::BTreeSet;
use std::rc::Rc;

/// Every number up to the first is drawn often enough as a value, and every one up to the second as a size.
const NEAR: [u128; 2] = [40, 2];

/// The most characters, and the most items, that a limit is tried with as a size.
const LARGEST: [usize; 2] = [100_000, 10_000];

/// A number that something is held against.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Limit {
    /// As it stands there.
    written: i128,
    /// Of whole numbers the first behind it: `n > 5`, `n <= 5` and `n >= 6` part them at 6. Of any other the same.
    at: i128,
}

pub(super) type Limits = BTreeSet<Limit>;

/// Those that each of the two has, by itself or in a `fn` that it calls, but for the claims of its parameters.
pub(super) fn limits(duo: &Duo<'_>, refs: [DeclRef; 2]) -> [Limits; 2] {
    Which::BOTH.map(|which| {
        let p = duo.pairs.program(which);
        let (mut open, mut seen) = (vec![refs[which.i()]], BTreeSet::new());
        let mut out = BTreeSet::new();
        while let Some(d) = open.pop() {
            if !seen.insert(d) {
                continue;
            }
            exprs_of(p, d).into_iter().for_each(|e| out.extend(compared(duo, which, e)));
            let params = params_of(p, d).unwrap_or_default();
            let is_own = |ty: &&Ty| !params.iter().any(|x| std::ptr::eq(&raw const x.ty, *ty));
            types_of(p, d).into_iter().filter(is_own).for_each(|ty| out.extend(claimed(duo, which, ty)));
            open.extend(refs_of(p, d).into_iter().filter_map(|r| match r.to {
                Target::Decl(d @ DeclRef::Fn(_)) => Some(d),
                _ => None,
            }));
        }
        out
    })
}

/// Those of the claims that stand in two types.
pub(super) fn of_types(duo: &Duo<'_>, types: [&Ty; 2]) -> [Limits; 2] {
    Which::BOTH.map(|which| claimed(duo, which, types[which.i()]))
}

/// Those that only one of the two has, the lowest first.
pub(super) fn of_one([old, new]: &[Limits; 2]) -> Vec<i128> {
    let without = |all: &Limits, others: &Limits| -> Vec<i128> {
        let alone = all.iter().filter(|x| !others.iter().any(|y| x.at == y.at));
        // `n > 5` beside `n >= 5`: both write the same.
        alone.map(|x| if others.iter().any(|y| x.written == y.written) { x.at } else { x.written }).collect()
    };
    let both: BTreeSet<i128> = without(old, new).into_iter().chain(without(new, old)).collect();
    both.into_iter().collect()
}

/// All of one of the two.
pub(super) fn written(all: &Limits) -> Vec<i128> {
    all.iter().map(|x| x.written).collect::<BTreeSet<_>>().into_iter().collect()
}

/// One less, as many and one more than each limit, where that can be a size.
pub(super) fn sizes(limits: &[i128]) -> BTreeSet<usize> {
    let all = limits.iter().filter_map(|n| usize::try_from(*n).ok()).filter(|n| (1..LARGEST[0]).contains(n));
    all.flat_map(|n| n - 1..=n + 1).collect()
}

/// A text or a list like `v` with `n` characters or items.
pub(super) fn sized(v: &Value, n: usize) -> Option<Value> {
    match v {
        Value::Text(_) => Some(Value::text(&"a".repeat(n))),
        Value::List(all) if n <= LARGEST[1] && !all.is_empty() => {
            Some(Value::list(all.iter().cycle().take(n).cloned().collect()))
        }
        _ => None,
    }
}

/// What is tried on a type for certain, and not left to chance.
pub(super) enum Probe {
    Size(usize),
    /// A text or a whole number that one of the two names, or the number beside it.
    Word(Value),
}

/// The most words that are tried so.
const WORDS: usize = 60;

/// The sizes at the `limits` that only one of the two has, and what either names.
pub(super) fn probes(duo: &Duo<'_>, refs: [DeclRef; 2], limits: &[Limits; 2]) -> Vec<Probe> {
    let [old, new] = Which::BOTH.map(|which| mentions(duo.pairs.program(which), refs[which.i()]));
    let texts: BTreeSet<&String> = old.texts.iter().chain(&new.texts).collect();
    let ints: BTreeSet<i128> =
        old.ints.iter().chain(&new.ints).flat_map(|n| [n.saturating_sub(1), *n, n.saturating_add(1)]).collect();
    let words = texts.into_iter().map(|text| Value::text(text)).chain(ints.into_iter().map(Value::Int));
    let sizes = sizes(&of_one(limits)).into_iter().map(Probe::Size);
    sizes.chain(words.take(WORDS).map(Probe::Word)).collect()
}

impl Probe {
    /// The value with this in its place, and of a record or a variant one for each field that can have it.
    pub(super) fn put(&self, v: &Value) -> Vec<Value> {
        let one = |v: &Value| match (self, v) {
            (Probe::Size(n), v) => sized(v, *n),
            (Probe::Word(word @ Value::Text(_)), Value::Text(_))
            | (Probe::Word(word @ Value::Int(_)), Value::Int(_)) => Some(word.clone()),
            _ => None,
        };
        let each = |xs: &Rc<[Value]>| -> Vec<Rc<[Value]>> {
            let one = |i: usize| {
                let mut all = xs.to_vec();
                all[i] = one(&xs[i])?;
                Some(Rc::from(all))
            };
            (0..xs.len()).filter_map(one).collect()
        };
        match v {
            Value::Record(t, xs) => each(xs).into_iter().map(|xs| Value::Record(*t, xs)).collect(),
            Value::Variant(t, tag, xs) => each(xs).into_iter().map(|xs| Value::Variant(*t, *tag, xs)).collect(),
            v => one(v).into_iter().collect(),
        }
    }
}

fn claimed(duo: &Duo<'_>, which: Which, ty: &Ty) -> Limits {
    let (p, mut claims) = (duo.pairs.program(which), Vec::new());
    claims_in(ty, &mut claims);
    claims.into_iter().flat_map(|claim| compared(duo, which, &p.claim(claim).expr)).collect()
}

fn compared(duo: &Duo<'_>, which: Which, e: &Expr) -> Limits {
    let (p, mut out) = (duo.pairs.program(which), BTreeSet::new());
    walk_expr(p, e, &mut |e| {
        let ExprKind::Compare(first, rest) = &e.kind else { return };
        let mut is_of_size = false;
        walk_expr(p, e, &mut |x| {
            is_of_size |= matches!(&x.kind, ExprKind::Prop { name, .. } if name == "size");
        });
        let is_far = |n: &i128| n.unsigned_abs() > NEAR[usize::from(is_of_size)];
        let sides: Vec<&Expr> = std::iter::once(first.as_ref()).chain(rest.iter().map(|(_, x)| x)).collect();
        let typed = &duo.checked[which.i()].typed;
        for (i, x) in sides.iter().enumerate() {
            if let Some(written) = literal(x).or_else(|| value(duo, which, p, x)).filter(is_far) {
                let before = i.checked_sub(1).map(|before| (sides[before], rest[before].0));
                let behind = rest.get(i).map(|(op, x)| (x, whole::turned(*op)));
                for (of, op) in before.into_iter().chain(behind) {
                    let all = if whole::is_always(typed, of) { parted(op, written) } else { vec![written] };
                    out.extend(all.into_iter().map(|at| Limit { written, at }));
                }
            }
            // What it is worked out from.
            if literal(x).is_none() {
                walk_expr(p, x, &mut |x| {
                    out.extend(literal(x).filter(is_far).map(|written| Limit { written, at: written }))
                });
            }
        }
    });
    out
}

/// Where a comparison with `by` parts the whole numbers: `n == 5` does before 5 and before 6.
fn parted(op: CmpOp, by: i128) -> Vec<i128> {
    let next = by.saturating_add(1);
    match op {
        CmpOp::Ge | CmpOp::Lt => vec![by],
        CmpOp::Gt | CmpOp::Le => vec![next],
        CmpOp::Eq | CmpOp::Ne | CmpOp::In => vec![by, next],
    }
}

fn literal(e: &Expr) -> Option<i128> {
    if let ExprKind::Int(n) = e.kind { Some(n) } else { None }
}

/// What an operand that names a constant and nothing else comes to.
fn value(duo: &Duo<'_>, which: Which, p: &Program, e: &Expr) -> Option<i128> {
    let mut names = p.names_in(e.span);
    if literal(e).is_some() || !names.all(|n| matches!(n.to, NameTarget::Decl(DeclRef::Const(_)))) {
        return None;
    }
    match duo.interp(which).ok()?.eval_closed(e) {
        Ok(Value::Int(n)) => Some(n),
        _ => None,
    }
}
