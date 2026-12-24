//! Every value of a type that has few.

use spec_lang_ir::{LabelSet, NONE_TAG, SOME_TAG, TypeId};
use spec_lang_lir::eval::Machine;
use spec_lang_lir::eval::value::Value;
use spec_lang_lir::{DTy, Field, LTy, TypeDef};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// The values of a declared type, `None` when there are more than `most`, or nobody can list them.
pub(super) fn all<'l>(m: &mut Machine<'l>, t: &DTy, most: usize) -> Option<Vec<Value<'l>>> {
    let list = Lister { m, most, inside: Vec::new() }.of(t)?;
    Some(list)
}

struct Lister<'a, 'l> {
    m: &'a mut Machine<'l>,
    most: usize,
    /// The types around here: one that holds itself has no end.
    inside: Vec<TypeId>,
}

impl<'l> Lister<'_, 'l> {
    fn of(&mut self, t: &DTy) -> Option<Vec<Value<'l>>> {
        Some(match t {
            DTy::Unit => vec![Value::Unit],
            DTy::Bool => vec![Value::Bool(false), Value::Bool(true)],
            DTy::Range { lo, hi, inclusive } => self.between(*lo, *hi, *inclusive, &LTy::Int)?,
            DTy::Between { of, lo, hi, inclusive } => {
                let ty = plain(of)?;
                self.between(*lo, *hi, *inclusive, &ty)?
            }
            DTy::Where(of, _) => {
                let mut kept = Vec::new();
                for v in self.of(of)? {
                    // One whose claim is stopped belongs to no list: nobody knows whether it is a value.
                    if self.m.conform(&v, t, LabelSet::NONE).ok()?.is_none() {
                        kept.push(v);
                    }
                }
                kept
            }
            DTy::Option(of) => {
                let option = self.m.lir.option_type;
                let some = |v| Value::Variant(option, SOME_TAG, Rc::new(vec![v]));
                let none = Value::Variant(option, NONE_TAG, Rc::default());
                std::iter::once(none).chain(self.of(of)?.into_iter().map(some)).collect()
            }
            DTy::Tuple(ts) => {
                let parts = ts.iter().map(|t| self.of(t)).collect::<Option<Vec<_>>>()?;
                self.each(&parts)?.into_iter().map(|xs| Value::Tuple(Rc::new(xs))).collect()
            }
            DTy::Set(of) => {
                let mut sets: Vec<BTreeSet<Value<'l>>> = vec![BTreeSet::new()];
                for x in self.of(of)? {
                    let with = |s: &BTreeSet<Value<'l>>| s.iter().cloned().chain([x.clone()]).collect();
                    sets.extend(sets.iter().map(with).collect::<Vec<_>>());
                    self.few(sets.len())?;
                }
                sets.into_iter().map(|s| Value::Set(Rc::new(s))).collect()
            }
            DTy::Map(k, v) => {
                let (keys, values) = (self.of(k)?, self.of(v)?);
                let mut maps: Vec<BTreeMap<Value<'l>, Value<'l>>> = vec![BTreeMap::new()];
                for k in keys {
                    let mut more = Vec::new();
                    for m in &maps {
                        for v in &values {
                            let mut m = m.clone();
                            m.insert(k.clone(), v.clone());
                            more.push(m);
                        }
                        self.few(maps.len() + more.len())?;
                    }
                    maps.extend(more);
                }
                maps.into_iter().map(|m| Value::Map(Rc::new(m))).collect()
            }
            DTy::Len { of, lo, hi } => {
                let DTy::List(item) = &**of else { return None };
                self.lists(item, *lo, *hi)?
            }
            DTy::Array(item, size) => self.lists(item, *size, *size)?,
            // It is what it holds.
            DTy::Atomic(of) => self.of(of)?,
            DTy::Named(id) => {
                if self.inside.contains(id) {
                    return None;
                }
                self.inside.push(*id);
                let of = self.named(*id);
                self.inside.pop();
                of?
            }
            DTy::Qty(..)
            | DTy::List(_)
            | DTy::Int
            | DTy::Text
            | DTy::Time
            | DTy::Decimal { .. }
            | DTy::Exact
            | DTy::Word(_)
            | DTy::Id(_)
            | DTy::Date
            | DTy::Url
            | DTy::Token
            | DTy::Regex
            | DTy::Float
            | DTy::FloatRange { .. }
            | DTy::Bytes
            | DTy::Data
            | DTy::Func(..)
            | DTy::Trace(_)
            | DTy::Unchecked(_) => return None,
        })
    }

    /// Every list of `lo` to `hi` items.
    fn lists(&mut self, item: &DTy, lo: u64, hi: u64) -> Option<Vec<Value<'l>>> {
        let items = self.of(item)?;
        let mut lists: Vec<Vec<Value<'l>>> = vec![Vec::new()];
        let mut out = Vec::new();
        for size in 0..=hi {
            if size >= lo {
                out.extend(lists.iter().cloned());
            }
            if size < hi {
                self.few(out.len() + lists.len().checked_mul(items.len())?)?;
                let longer = |xs: &Vec<Value<'l>>| -> Vec<Vec<Value<'l>>> {
                    items.iter().map(|x| xs.iter().cloned().chain([x.clone()]).collect()).collect()
                };
                lists = lists.iter().flat_map(longer).collect();
            }
        }
        Some(out.into_iter().map(Value::list).collect())
    }

    fn few(&self, n: usize) -> Option<()> {
        (n <= self.most).then_some(())
    }

    fn between(&self, lo: i128, hi: i128, inclusive: bool, ty: &LTy) -> Option<Vec<Value<'l>>> {
        let hi = if inclusive { hi } else { hi.checked_sub(1)? };
        let size = hi.checked_sub(lo)?.checked_add(1)?;
        self.few(usize::try_from(size.max(0)).ok()?)?;
        (lo..=hi).map(|n| Value::Int(n).dressed(ty)).collect()
    }

    fn named(&mut self, id: TypeId) -> Option<Vec<Value<'l>>> {
        let lir = self.m.lir;
        match &lir.ty(id).def {
            TypeDef::Alias { of } => self.of(of),
            TypeDef::Record { fields } => {
                let all = self.fields(fields)?;
                Some(all.into_iter().map(|xs| Value::Record(id, Rc::new(xs))).collect())
            }
            TypeDef::Sum { variants } => {
                let mut out = Vec::new();
                for (tag, v) in (0..).zip(variants) {
                    let all = self.fields(&v.fields)?;
                    out.extend(all.into_iter().map(|xs| Value::Variant(id, tag, Rc::new(xs))));
                    self.few(out.len())?;
                }
                Some(out)
            }
            TypeDef::RuleSet { .. } | TypeDef::Template => None,
        }
    }

    fn fields(&mut self, fields: &[Field]) -> Option<Vec<Vec<Value<'l>>>> {
        let parts = fields.iter().map(|f| self.of(&f.check)).collect::<Option<Vec<_>>>()?;
        self.each(&parts)
    }

    fn each(&self, parts: &[Vec<Value<'l>>]) -> Option<Vec<Vec<Value<'l>>>> {
        each(parts, self.most)
    }
}

/// One value of each part, in every way there is; `None` when there are more than `most`.
pub(super) fn each<'l>(parts: &[Vec<Value<'l>>], most: usize) -> Option<Vec<Vec<Value<'l>>>> {
    let count = parts.iter().try_fold(1usize, |n, p| n.checked_mul(p.len()))?;
    if count > most {
        return None;
    }
    let mut out = vec![Vec::with_capacity(parts.len())];
    for part in parts {
        out = out
            .iter()
            .flat_map(|xs: &Vec<Value<'l>>| part.iter().map(|x| xs.iter().cloned().chain([x.clone()]).collect()))
            .collect();
    }
    Some(out)
}

/// The type of a value counted as a whole number.
fn plain(t: &DTy) -> Option<LTy> {
    Some(match t {
        DTy::Int => LTy::Int,
        DTy::Time => LTy::Time,
        DTy::Decimal { scale } => LTy::Decimal { scale: *scale },
        DTy::Id(brand) => LTy::Id(brand.clone()),
        DTy::Date => LTy::Date,
        DTy::Word(w) => LTy::Word(*w),
        DTy::Qty(of, unit) => LTy::Qty(Box::new(plain(of)?), unit.clone()),
        _ => return None,
    })
}
