//! `List`, `Set` and `Map` primitives that can fail or take a function. A function argument may fail; the first
//! failure wins and stops the walk. It is lent each item: what it keeps of one, it copies.

use super::{Int, Opt, R, fail, int, missing, stop};
use std::borrow::Borrow;
use std::collections::{BTreeMap, BTreeSet};

/// The item at `i`, if there is one.
pub fn nth<T>(xs: &[T], i: Int) -> Option<&T> {
    usize::try_from(i).ok().and_then(|i| xs.get(i))
}

pub fn first<T>(xs: &[T]) -> R<&T> {
    xs.first().ok_or_else(missing)
}

pub fn last<T>(xs: &[T]) -> R<&T> {
    xs.last().ok_or_else(missing)
}

pub fn get<T: Clone>(xs: &[T], i: Int) -> Opt<T> {
    nth(xs, i).cloned().into()
}

/// `xs[i]`.
pub fn at<T>(xs: &[T], i: Int) -> R<&T> {
    nth(xs, i).ok_or_else(missing)
}

pub fn filter<T: Clone>(xs: &[T], mut keep: impl FnMut(&T) -> R<bool>) -> R<Vec<T>> {
    let mut out = Vec::new();
    for x in xs {
        if keep(x)? {
            out.push(x.clone());
        }
    }
    Ok(out)
}

pub fn map<T, U>(xs: &[T], f: impl FnMut(&T) -> R<U>) -> R<Vec<U>> {
    xs.iter().map(f).collect()
}

pub fn flat_map<T, U>(xs: &[T], mut f: impl FnMut(&T) -> R<Vec<U>>) -> R<Vec<U>> {
    let mut out = Vec::new();
    for x in xs {
        out.extend(f(x)?);
    }
    Ok(out)
}

pub fn fold<T, A>(xs: &[T], start: A, mut f: impl FnMut(A, &T) -> R<A>) -> R<A> {
    let mut acc = start;
    for x in xs {
        acc = f(acc, x)?;
    }
    Ok(acc)
}

pub fn all<T>(xs: &[T], mut p: impl FnMut(&T) -> R<bool>) -> R<bool> {
    for x in xs {
        if !p(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn any<T>(xs: &[T], mut p: impl FnMut(&T) -> R<bool>) -> R<bool> {
    for x in xs {
        if p(x)? {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn find<T: Clone>(xs: &[T], mut p: impl FnMut(&T) -> R<bool>) -> R<Opt<T>> {
    for x in xs {
        if p(x)? {
            return Ok(Opt::Some(x.clone()));
        }
    }
    Ok(Opt::None)
}

pub fn position<T>(xs: &[T], mut p: impl FnMut(&T) -> R<bool>) -> R<Opt<Int>> {
    for (i, x) in xs.iter().enumerate() {
        if p(x)? {
            return Ok(Opt::Some(int::count(i)));
        }
    }
    Ok(Opt::None)
}

pub fn sum(xs: &[Int]) -> R<Int> {
    xs.iter().try_fold(0, |a, x| int::add(a, *x))
}

pub fn sum_by<T>(xs: &[T], mut f: impl FnMut(&T) -> R<Int>) -> R<Int> {
    let mut total = 0;
    for x in xs {
        total = int::add(total, f(x)?)?;
    }
    Ok(total)
}

/// The item with the least (`least`) or greatest key; the earliest of ties; empty fails `Missing`.
fn best_by<T: Clone, K: Ord>(xs: &[T], mut key: impl FnMut(&T) -> R<K>, least: bool) -> R<T> {
    let mut best: Option<(K, &T)> = None;
    for x in xs {
        let k = key(x)?;
        let better = match &best {
            None => true,
            Some((b, _)) => {
                if least {
                    k < *b
                } else {
                    k > *b
                }
            }
        };
        if better {
            best = Some((k, x));
        }
    }
    best.map(|(_, x)| x.clone()).ok_or_else(missing)
}

pub fn min<T: Clone + Ord>(xs: &[T]) -> R<T> {
    xs.iter().min().cloned().ok_or_else(missing)
}

pub fn max<T: Clone + Ord>(xs: &[T]) -> R<T> {
    // Of equal ones `Iterator::max` gives the last.
    xs.iter().rev().max().cloned().ok_or_else(missing)
}

pub fn min_by<T: Clone, K: Ord>(xs: &[T], key: impl FnMut(&T) -> R<K>) -> R<T> {
    best_by(xs, key, true)
}

pub fn max_by<T: Clone, K: Ord>(xs: &[T], key: impl FnMut(&T) -> R<K>) -> R<T> {
    best_by(xs, key, false)
}

/// The earliest of each group of equal items, in order.
pub fn distinct<T: Clone + Ord>(xs: &[T]) -> Vec<T> {
    let mut seen = BTreeSet::new();
    xs.iter().filter(|x| seen.insert((*x).clone())).cloned().collect()
}

/// Stable, by the value order; `desc` reverses the order, not the ties.
pub fn sort<T: Clone + Ord>(xs: &[T], desc: bool) -> Vec<T> {
    let mut out = xs.to_vec();
    out.sort_by(|a, b| if desc { b.cmp(a) } else { a.cmp(b) });
    out
}

pub fn sort_by<T: Clone, K: Ord>(xs: &[T], mut key: impl FnMut(&T) -> R<K>, desc: bool) -> R<Vec<T>> {
    let mut keyed = Vec::with_capacity(xs.len());
    for x in xs {
        keyed.push((key(x)?, x));
    }
    keyed.sort_by(|a, b| if desc { b.0.cmp(&a.0) } else { a.0.cmp(&b.0) });
    Ok(keyed.into_iter().map(|(_, x)| x.clone()).collect())
}

pub fn reversed<T: Clone>(xs: &[T]) -> Vec<T> {
    xs.iter().rev().cloned().collect()
}

fn count_arg(n: Int, op: &str) -> R<usize> {
    if n < 0 {
        return Err(stop("E-TYPE-ARITY", format!("`{op}` takes one Int, at least 0")));
    }
    Ok(usize::try_from(n).unwrap_or(usize::MAX))
}

pub fn take<T: Clone>(xs: &[T], n: Int) -> R<Vec<T>> {
    Ok(xs.iter().take(count_arg(n, "take")?).cloned().collect())
}

pub fn drop<T: Clone>(xs: &[T], n: Int) -> R<Vec<T>> {
    Ok(xs.iter().skip(count_arg(n, "drop")?).cloned().collect())
}

/// Pairs by position; unequal sizes fail `Uneven`.
pub fn zip<T: Clone, U: Clone>(xs: &[T], ys: &[U]) -> R<Vec<(T, U)>> {
    if xs.len() != ys.len() {
        return Err(fail("Uneven", Vec::new()));
    }
    Ok(xs.iter().cloned().zip(ys.iter().cloned()).collect())
}

pub fn group_by<T: Clone, K: Ord>(xs: &[T], mut key: impl FnMut(&T) -> R<K>) -> R<BTreeMap<K, Vec<T>>> {
    let mut groups: BTreeMap<K, Vec<T>> = BTreeMap::new();
    for x in xs {
        groups.entry(key(x)?).or_default().push(x.clone());
    }
    Ok(groups)
}

pub fn concat<T: Clone>(a: &[T], b: &[T]) -> Vec<T> {
    let mut out = a.to_vec();
    out.extend_from_slice(b);
    out
}

pub fn push<T: Clone>(xs: &[T], x: T) -> Vec<T> {
    let mut out = xs.to_vec();
    out.push(x);
    out
}

/// `x` put before index `at` (0..=size); outside fails `Missing`.
pub fn insert<T: Clone>(xs: &[T], at: Int, x: T) -> R<Vec<T>> {
    let at = usize::try_from(at).ok().filter(|i| *i <= xs.len()).ok_or_else(missing)?;
    let mut out = xs.to_vec();
    out.insert(at, x);
    Ok(out)
}

pub fn remove<T: Clone>(xs: &[T], at: Int) -> R<Vec<T>> {
    let at = usize::try_from(at).ok().filter(|i| *i < xs.len()).ok_or_else(missing)?;
    let mut out = xs.to_vec();
    out.remove(at);
    Ok(out)
}

pub fn set_insert<T: Clone + Ord>(s: &BTreeSet<T>, x: T) -> BTreeSet<T> {
    let mut out = s.clone();
    out.insert(x);
    out
}

pub fn set_remove<T: Clone + Ord + Borrow<Q>, Q: Ord + ?Sized>(s: &BTreeSet<T>, x: &Q) -> BTreeSet<T> {
    let mut out = s.clone();
    out.remove(x);
    out
}

pub fn union<T: Clone + Ord>(a: &BTreeSet<T>, b: &BTreeSet<T>) -> BTreeSet<T> {
    a.union(b).cloned().collect()
}

pub fn difference<T: Clone + Ord>(a: &BTreeSet<T>, b: &BTreeSet<T>) -> BTreeSet<T> {
    a.difference(b).cloned().collect()
}

pub fn map_get<K: Ord + Borrow<Q>, V: Clone, Q: Ord + ?Sized>(m: &BTreeMap<K, V>, k: &Q) -> Opt<V> {
    m.get(k).cloned().into()
}

/// `m[k]`: absent fails `Missing`.
pub fn map_at<'m, K: Ord + Borrow<Q>, V, Q: Ord + ?Sized>(m: &'m BTreeMap<K, V>, k: &Q) -> R<&'m V> {
    m.get(k).ok_or_else(missing)
}

pub fn map_remove<K, V, Q>(m: &BTreeMap<K, V>, k: &Q) -> BTreeMap<K, V>
where
    K: Ord + Clone + Borrow<Q>,
    V: Clone,
    Q: Ord + ?Sized,
{
    let mut out = m.clone();
    out.remove(k);
    out
}
