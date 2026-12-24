//! `list.*`.

use super::{no_fit, overflow, takes};
use crate::eval::machine::{Halt, Halted, Machine, mismatch, runtime};
use crate::eval::value::Value;
use crate::prim::Prim;
use spec_lang_syntax::Span;
use spec_lang_world::room;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

impl<'l> Machine<'l> {
    pub(super) fn list_prim(&mut self, op: Prim, a: &[Value<'l>], span: Span) -> Halted<'l, Value<'l>> {
        use Value as V;
        Ok(match (op, a) {
            (Prim::ListSize, [V::List(xs)]) => V::Int(xs.len() as i128),
            (Prim::ListFirst, [V::List(xs)]) => xs.first().cloned().ok_or_else(Halt::missing)?,
            (Prim::ListLast, [V::List(xs)]) => xs.last().cloned().ok_or_else(Halt::missing)?,
            (Prim::ListGet, [V::List(xs), V::Int(i)]) => {
                self.option(usize::try_from(*i).ok().and_then(|i| xs.get(i)).cloned())
            }
            (Prim::ListIndex, [V::List(xs), V::Int(i)]) => {
                usize::try_from(*i).ok().and_then(|i| xs.get(i)).cloned().ok_or_else(Halt::missing)?
            }
            (Prim::ListFilter, [V::List(xs), f]) => {
                let mut out = Vec::new();
                for x in xs.iter() {
                    if self.holds(f, x.clone(), span)? {
                        out.push(x.clone());
                    }
                }
                V::list(out)
            }
            (Prim::ListMap, [V::List(xs), f]) => {
                let mut out = Vec::with_capacity(xs.len());
                for x in xs.iter() {
                    out.push(self.apply(f, vec![x.clone()], span)?);
                }
                V::list(out)
            }
            (Prim::ListFlatMap, [V::List(xs), f]) => {
                let mut out = Vec::new();
                for x in xs.iter() {
                    match self.apply(f, vec![x.clone()], span)? {
                        V::List(ys) => {
                            room::cost(out.len() + ys.len(), false).map_err(|why| runtime(span, why))?;
                            out.extend(ys.iter().cloned());
                        }
                        _ => return Err(mismatch(span, "`flat_map` needs a function giving a List")),
                    }
                }
                V::list(out)
            }
            (Prim::ListFold, [V::List(xs), start, f]) => {
                let mut acc = start.clone();
                for x in xs.iter() {
                    acc = self.apply(f, vec![acc, x.clone()], span)?;
                }
                acc
            }
            (Prim::ListAll | Prim::ListAny, [V::List(xs), f]) => {
                let want = op == Prim::ListAny;
                for (i, x) in xs.iter().enumerate() {
                    if self.holds(f, x.clone(), span)? == want {
                        self.stopped = i;
                        return Ok(V::Bool(want));
                    }
                }
                V::Bool(!want)
            }
            (Prim::ListFind | Prim::ListPosition, [V::List(xs), f]) => {
                for (i, x) in xs.iter().enumerate() {
                    if self.holds(f, x.clone(), span)? {
                        let found = if op == Prim::ListFind { x.clone() } else { V::Int(i as i128) };
                        return Ok(self.some(found));
                    }
                }
                self.none()
            }
            (Prim::ListSum | Prim::ListSumBy, [V::List(xs), rest @ ..]) => {
                let mut total: i128 = 0;
                for x in xs.iter() {
                    let x = match rest.first() {
                        Some(f) => self.apply(f, vec![x.clone()], span)?,
                        None => x.clone(),
                    };
                    let V::Int(n) = x.bare() else { return Err(mismatch(span, "`sum` adds Int")) };
                    total = total.checked_add(n).ok_or_else(|| overflow(span))?;
                }
                V::Int(total)
            }
            (Prim::ListMin | Prim::ListMax | Prim::ListMinBy | Prim::ListMaxBy, [V::List(xs), rest @ ..]) => {
                let min = matches!(op, Prim::ListMin | Prim::ListMinBy);
                let mut best: Option<(V, V)> = None;
                for x in xs.iter() {
                    let k = match rest.first() {
                        Some(f) => self.apply(f, vec![x.clone()], span)?,
                        None => x.clone(),
                    };
                    let better = match &best {
                        None => true,
                        Some((bk, _)) => {
                            if min {
                                k < *bk
                            } else {
                                k > *bk
                            }
                        }
                    };
                    if better {
                        best = Some((k, x.clone()));
                    }
                }
                best.map(|(_, x)| x).ok_or_else(Halt::missing)?
            }
            (Prim::ListContains, [V::List(xs), x]) => V::Bool(xs.contains(x)),
            (Prim::ListDistinct, [V::List(xs)]) => {
                let mut seen = BTreeSet::new();
                V::list(xs.iter().filter(|x| seen.insert((*x).clone())).cloned().collect())
            }
            (Prim::ListSort | Prim::ListSortBy, [V::List(xs), rest @ ..]) => {
                let (key, desc) = match rest {
                    [V::Bool(d)] => (None, *d),
                    [f, V::Bool(d)] => (Some(f), *d),
                    _ => return Err(takes(span, op, "a key function and `desc: Bool`")),
                };
                let mut keyed = Vec::with_capacity(xs.len());
                for x in xs.iter() {
                    let k = match key {
                        Some(f) => self.apply(f, vec![x.clone()], span)?,
                        None => x.clone(),
                    };
                    keyed.push((k, x.clone()));
                }
                keyed.sort_by(|a, b| if desc { b.0.cmp(&a.0) } else { a.0.cmp(&b.0) });
                V::list(keyed.into_iter().map(|(_, x)| x).collect())
            }
            (Prim::ListReversed, [V::List(xs)]) => V::list(xs.iter().rev().cloned().collect()),
            (Prim::ListTake | Prim::ListDrop, [V::List(xs), V::Int(n)]) if *n >= 0 => {
                let n = usize::try_from(*n).unwrap_or(usize::MAX);
                if op == Prim::ListTake {
                    V::list(xs.iter().take(n).cloned().collect())
                } else {
                    V::list(xs.iter().skip(n).cloned().collect())
                }
            }
            (Prim::ListTake | Prim::ListDrop, _) => return Err(takes(span, op, "one Int, at least 0")),
            (Prim::ListZip, [V::List(xs), V::List(ys)]) => {
                if xs.len() != ys.len() {
                    return Err(Halt::fail("Uneven"));
                }
                V::list(xs.iter().zip(ys.iter()).map(|(a, b)| V::Tuple(Rc::new(vec![a.clone(), b.clone()]))).collect())
            }
            (Prim::ListGroupBy, [V::List(xs), f]) => {
                let mut groups: BTreeMap<V, Vec<V>> = BTreeMap::new();
                for x in xs.iter() {
                    let k = self.apply(f, vec![x.clone()], span)?;
                    groups.entry(k).or_default().push(x.clone());
                }
                V::Map(Rc::new(groups.into_iter().map(|(k, v)| (k, V::list(v))).collect()))
            }
            (Prim::ListJoin, [V::List(xs), V::Text(sep)]) => {
                let mut parts = Vec::with_capacity(xs.len());
                for x in xs.iter() {
                    let V::Text(t) = x else { return Err(mismatch(span, "`join` is on List[Text]")) };
                    parts.push(&**t);
                }
                let size = room::joined(parts.len(), parts.iter().map(|t| t.len()).sum(), sep);
                room::cost(size, true).map_err(|why| runtime(span, why))?;
                V::text(&parts.join(&**sep))
            }
            (Prim::ListConcat, [V::List(x), V::List(y)]) => {
                let mut v = (**x).clone();
                v.extend(y.iter().cloned());
                V::list(v)
            }
            (Prim::ListPush, [V::List(xs), x]) => {
                let mut xs = xs.clone();
                Rc::make_mut(&mut xs).push(x.clone());
                V::List(xs)
            }
            (Prim::ListInsert, [V::List(xs), V::Int(at), x]) => {
                let at = usize::try_from(*at).ok().filter(|i| *i <= xs.len()).ok_or_else(Halt::missing)?;
                let mut xs = xs.clone();
                Rc::make_mut(&mut xs).insert(at, x.clone());
                V::List(xs)
            }
            (Prim::ListRemove, [V::List(xs), V::Int(at)]) => {
                let at = usize::try_from(*at).ok().filter(|i| *i < xs.len()).ok_or_else(Halt::missing)?;
                let mut xs = xs.clone();
                Rc::make_mut(&mut xs).remove(at);
                V::List(xs)
            }
            _ => return Err(no_fit(op, span)),
        })
    }
}
