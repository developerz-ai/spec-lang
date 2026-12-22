//! Values generated from types. A claim is met by generating its base and
//! keeping the values the claim accepts; a type whose claim rejects every
//! try is an `E-GEN` error, never a silent skip.

use spec_lang_diag::Diag;
use spec_lang_engine::display::show_ty;
use spec_lang_engine::{Halt, Interp, Value, World};
use spec_lang_ir::*;
use spec_lang_world::{Rng, draw};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// Tries per value before giving up on a claim.
const TRIES: u32 = 400;

/// Values already in the world, by type: map keys and set elements. A
/// generated argument of the same type picks one of them half of the time,
/// so `done(no)` mostly names a task that exists.
#[derive(Debug, Default)]
pub(crate) struct Pools {
    pools: Vec<(Ty, BTreeSet<Value>)>,
}

impl Pools {
    pub(crate) fn from_worlds<'w>(prog: &Program, worlds: impl Iterator<Item = &'w World>) -> Self {
        let mut p = Pools::default();
        for w in worlds {
            for (s, v) in prog.states.iter().zip(&w.states) {
                match (&s.ty, v) {
                    (Ty::Map(k, _), Value::Map(m)) => p.add(k, m.keys()),
                    (Ty::Set(k), Value::Set(xs)) => p.add(k, xs.iter()),
                    _ => {}
                }
            }
        }
        p
    }

    fn add<'v>(&mut self, ty: &Ty, vals: impl Iterator<Item = &'v Value>) {
        let slot = match self.pools.iter().position(|(t, _)| t == ty) {
            Some(i) => i,
            None => {
                self.pools.push((ty.clone(), BTreeSet::new()));
                self.pools.len() - 1
            }
        };
        self.pools[slot].1.extend(vals.cloned());
    }

    fn get(&self, ty: &Ty) -> Option<Vec<Value>> {
        self.pools
            .iter()
            .find(|(t, _)| t == ty)
            .map(|(_, v)| v.iter().cloned().collect())
            .filter(|v: &Vec<Value>| !v.is_empty())
    }
}

/// Why no value came out.
#[derive(Debug)]
pub(crate) enum GenError {
    Halt(Halt),
    Exhausted(String),
    /// A type no values are drawn of.
    Undrawn(String),
}

impl GenError {
    pub(crate) fn into_diag(self, span: spec_lang_syntax::Span) -> Diag {
        match self {
            GenError::Exhausted(ty) => Diag::error("E-GEN", span, format!("no value of `{ty}` found in {TRIES} tries"))
                .with_note("a tight claim needs a generator; until then this check cannot run"),
            GenError::Undrawn(ty) => Diag::unsupported(span, format!("a value of the type `{ty}`")),
            GenError::Halt(Halt::Fatal(d) | Halt::Check(d)) => *d,
            GenError::Halt(Halt::Fail(f)) => {
                Diag::error("E-GEN", span, format!("a claim failed with {} while generating", f.name))
            }
            GenError::Halt(Halt::Blocked(d)) => d.with_note("while generating a value"),
            GenError::Halt(Halt::Paused | Halt::Crashed | Halt::Unknown) => Halt::escaped(),
        }
    }
}

impl From<Halt> for GenError {
    fn from(h: Halt) -> Self {
        GenError::Halt(h)
    }
}

/// Recursive types a drawn value may nest before it takes the shortest way to its end.
const NESTED: u32 = 5;

/// What one draw leans on.
pub(crate) struct Draw<'a> {
    rng: &'a mut Rng,
    pools: &'a Pools,
    shapes: &'a Shapes,
    /// How many more recursive types may nest here.
    left: u32,
}

impl<'a> Draw<'a> {
    pub(crate) fn new(rng: &'a mut Rng, pools: &'a Pools, shapes: &'a Shapes) -> Self {
        Draw { rng, pools, shapes, left: NESTED }
    }

    /// Whether a collection of `ty` must be empty here, for the value to end.
    fn at_the_end(&self, ty: &Ty) -> bool {
        self.left == 0 && self.shapes.holds_recursive(ty)
    }

    /// The variants of the sum `t` that may be drawn here: all, or the ones with the smallest values.
    fn variants(&self, t: TypeId, n: usize) -> Vec<u32> {
        let least = self.shapes.height(t);
        let ends = self.left == 0 && self.shapes.is_recursive(t);
        (0..u32::try_from(n).unwrap_or(0)).filter(|tag| !ends || self.shapes.variant(t, *tag) == least).collect()
    }
}

/// A value of `ty`, claims included. A type that holds no recursive one draws
/// the same numbers whatever `left` is.
pub(crate) fn value(it: &mut Interp<'_>, draw: &mut Draw<'_>, ty: &Ty) -> Result<Value, GenError> {
    for _ in 0..TRIES {
        let v = match draw.pools.get(ty) {
            Some(vals) if draw.rng.chance(1, 2) => draw.rng.pick(&vals).cloned().unwrap_or(Value::Unit),
            _ => base(it, draw, ty)?,
        };
        if it.conform(&v, ty)?.is_none() {
            return Ok(v);
        }
    }
    Err(GenError::Exhausted(show_ty(it.prog, ty)))
}

fn base(it: &mut Interp<'_>, draw: &mut Draw<'_>, ty: &Ty) -> Result<Value, GenError> {
    let prog = it.prog;
    let empty = |it: &Interp<'_>| it.empty_of(ty).unwrap_or(Value::Unit);
    Ok(match ty {
        Ty::Unit => Value::Unit,
        Ty::Bool => Value::Bool(draw.rng.chance(1, 2)),
        Ty::Int => Value::Int(draw::int(draw.rng)),
        Ty::Text => Value::text(&draw::text(draw.rng)),
        Ty::Range(r) if r.base == Ty::Int => match r.whole() {
            Ok((lo, hi)) => {
                let (rng, hi) = (&mut *draw.rng, if r.inclusive { hi } else { hi - 1 });
                Value::Int(if rng.chance(1, 5) { if rng.chance(1, 2) { lo } else { hi } } else { rng.between(lo, hi) })
            }
            Err(_) => return Err(GenError::Undrawn(show_ty(prog, ty))),
        },
        Ty::Option(_) | Ty::List(_) | Ty::Set(_) | Ty::Map(..) if draw.at_the_end(ty) => empty(it),
        Ty::Option(inner) => {
            if draw.rng.chance(1, 3) {
                empty(it)
            } else {
                Value::Variant(prog.option_type, SOME_TAG, Rc::new(vec![value(it, draw, inner)?]))
            }
        }
        Ty::List(t) => {
            let n = draw.rng.below(4);
            Value::list((0..n).map(|_| value(it, draw, t)).collect::<Result<_, _>>()?)
        }
        Ty::Set(t) => {
            let n = draw.rng.below(4);
            Value::Set(Rc::new((0..n).map(|_| value(it, draw, t)).collect::<Result<BTreeSet<_>, _>>()?))
        }
        Ty::Map(k, v) => {
            let n = draw.rng.below(4);
            let mut m = BTreeMap::new();
            for _ in 0..n {
                m.insert(value(it, draw, k)?, value(it, draw, v)?);
            }
            Value::Map(Rc::new(m))
        }
        Ty::Tuple(ts) => Value::Tuple(Rc::new(ts.iter().map(|t| value(it, draw, t)).collect::<Result<_, _>>()?)),
        Ty::Where(t, _) | Ty::Atomic(t) | Ty::Replicated(t, _) => value(it, draw, t)?,
        Ty::Named(t, args) => match &prog.ty(*t).def {
            TypeDef::Alias(a) => value(it, draw, &a.subst(args))?,
            TypeDef::Record(fields) => Value::Record(*t, Rc::new(parts(it, draw, *t, args, fields)?)),
            TypeDef::Sum(vs) => {
                let tags = draw.variants(*t, vs.len());
                let tag = draw.rng.pick(&tags).copied().unwrap_or(0);
                let fields = vs.get(tag as usize).map_or(&[][..], |v| &v.fields);
                Value::Variant(*t, tag, Rc::new(parts(it, draw, *t, args, fields)?))
            }
            TypeDef::Rules(_) => return Err(GenError::Exhausted("a rule set".into())),
        },
        Ty::Trace(_) => return Err(GenError::Exhausted("Trace".into())),
        Ty::Func(..) | Ty::RangeOf(_) => return Err(GenError::Exhausted(show_ty(prog, ty))),
        Ty::Bytes
        | Ty::Time
        | Ty::Regex
        | Ty::Url
        | Ty::Date
        | Ty::Token
        | Ty::Data
        | Ty::Float
        | Ty::Word(_)
        | Ty::Decimal(_)
        | Ty::Qty(..)
        | Ty::Param(_)
        | Ty::Id(_)
        | Ty::Range(_)
        | Ty::Len(..)
        | Ty::Array(..) => return Err(GenError::Undrawn(show_ty(prog, ty))),
    })
}

/// The fields of one value of `t`, in order.
fn parts(
    it: &mut Interp<'_>,
    draw: &mut Draw<'_>,
    t: TypeId,
    args: &[TyArg],
    fields: &[Field],
) -> Result<Vec<Value>, GenError> {
    let around = draw.left;
    if draw.shapes.is_recursive(t) {
        draw.left = around.saturating_sub(1);
    }
    let out = fields.iter().map(|f| value(it, draw, &f.ty.subst(args))).collect();
    draw.left = around;
    out
}
