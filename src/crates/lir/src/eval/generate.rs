//! Values drawn from declared types, claims included: the engine's
//! algorithm, step for step, so the same seed gives the same values.

use super::machine::{Halt, Machine};
use super::value::{Value, new_type};
use crate::program::{Field, Lir, TypeDecl, TypeDef, Variant};
use crate::ty::DTy;
use spec_lang_diag::Diag;
use spec_lang_syntax::Span;
use spec_lang_world::{Rng, draw};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// Tries per value before a claim counts as unmet.
pub const TRIES: u32 = 400;

/// Values already in a world, by declared type: the keys of each state
/// declared `Map[K, V]` and the elements of each declared `Set[K]`.
#[derive(Debug, Default)]
pub struct Pools<'l> {
    pools: Vec<(DTy, BTreeSet<Value<'l>>)>,
}

impl<'l> Pools<'l> {
    pub fn from_worlds<'w>(lir: &Lir, worlds: impl Iterator<Item = &'w Vec<Value<'l>>>) -> Self
    where
        'l: 'w,
    {
        let mut p = Pools::default();
        for w in worlds {
            for (s, v) in lir.states.iter().zip(w) {
                match (&s.check, v) {
                    (DTy::Map(k, _), Value::Map(map)) => p.add(k, map.keys()),
                    (DTy::Set(k), Value::Set(xs)) => p.add(k, xs.iter()),
                    _ => {}
                }
            }
        }
        p
    }

    fn add<'v>(&mut self, ty: &DTy, vals: impl Iterator<Item = &'v Value<'l>>)
    where
        'l: 'v,
    {
        let slot = match self.pools.iter().position(|(t, _)| t == ty) {
            Some(i) => i,
            None => {
                self.pools.push((ty.clone(), BTreeSet::new()));
                self.pools.len() - 1
            }
        };
        self.pools[slot].1.extend(vals.cloned());
    }

    fn get(&self, ty: &DTy) -> Option<Vec<Value<'l>>> {
        self.pools
            .iter()
            .find(|(t, _)| t == ty)
            .map(|(_, v)| v.iter().cloned().collect::<Vec<_>>())
            .filter(|v| !v.is_empty())
    }
}

/// Why no value came out.
#[derive(Debug)]
pub enum GenError<'l> {
    Halt(Halt<'l>),
    Exhausted(String),
}

impl<'l> From<Halt<'l>> for GenError<'l> {
    fn from(h: Halt<'l>) -> Self {
        GenError::Halt(h)
    }
}

impl GenError<'_> {
    pub fn into_diag(self, span: Span) -> Diag {
        match self {
            GenError::Exhausted(ty) => Diag::error("E-GEN", span, format!("no value of `{ty}` found in {TRIES} tries")),
            GenError::Halt(Halt::Fatal(d) | Halt::Check(d) | Halt::Blocked(d)) => *d,
            GenError::Halt(Halt::Fail(f)) => {
                Diag::error("E-GEN", span, format!("a claim failed with {} while generating", f.name))
            }
        }
    }
}

/// Recursive types a drawn value may nest before it takes the shortest way to its end.
const NESTED: u32 = 5;

/// What one draw leans on.
pub struct Draw<'a, 'l> {
    rng: &'a mut Rng,
    pools: &'a Pools<'l>,
    /// How many more recursive types may nest here.
    left: u32,
}

impl<'a, 'l> Draw<'a, 'l> {
    pub fn new(rng: &'a mut Rng, pools: &'a Pools<'l>) -> Self {
        Draw { rng, pools, left: NESTED }
    }
}

/// A value of `ty`: half the time (when a pool has values of exactly this
/// type) one of them, else a fresh base value; kept when it conforms, else
/// drawn again, at most [`TRIES`] times.
pub fn value<'l>(m: &mut Machine<'l>, draw: &mut Draw<'_, 'l>, ty: &DTy) -> Result<Value<'l>, GenError<'l>> {
    for _ in 0..TRIES {
        let v = match draw.pools.get(ty) {
            Some(vals) if draw.rng.chance(1, 2) => draw.rng.pick(&vals).cloned().unwrap_or(Value::Unit),
            _ => base(m, draw, ty)?,
        };
        if m.conform(&v, ty)?.is_none() {
            return Ok(v);
        }
    }
    Err(GenError::Exhausted(format!("{ty:?}")))
}

fn base<'l>(m: &mut Machine<'l>, draw: &mut Draw<'_, 'l>, ty: &DTy) -> Result<Value<'l>, GenError<'l>> {
    let lir = m.lir;
    // Where no recursive type may nest any more, what could hold one stays empty.
    let end = draw.left == 0 && lir.holds_recursive(ty);
    Ok(match ty {
        DTy::Unit => Value::Unit,
        DTy::Bool => Value::Bool(draw.rng.chance(1, 2)),
        DTy::Int => Value::Int(draw::int(draw.rng)),
        DTy::Text => Value::text(&draw::text(draw.rng)),
        DTy::Range { lo, hi, inclusive } => {
            let (rng, hi) = (&mut *draw.rng, if *inclusive { *hi } else { hi - 1 });
            Value::Int(if rng.chance(1, 5) { if rng.chance(1, 2) { *lo } else { hi } } else { rng.between(*lo, hi) })
        }
        DTy::Option(inner) => {
            if end || draw.rng.chance(1, 3) {
                m.none()
            } else {
                let v = value(m, draw, inner)?;
                m.some(v)
            }
        }
        DTy::List(t) => {
            let n = if end { 0 } else { draw.rng.below(4) };
            Value::list((0..n).map(|_| value(m, draw, t)).collect::<Result<_, _>>()?)
        }
        DTy::Set(t) => {
            let n = if end { 0 } else { draw.rng.below(4) };
            Value::Set(Rc::new((0..n).map(|_| value(m, draw, t)).collect::<Result<BTreeSet<_>, _>>()?))
        }
        DTy::Map(k, v) => {
            let n = if end { 0 } else { draw.rng.below(4) };
            let mut map = BTreeMap::new();
            for _ in 0..n {
                map.insert(value(m, draw, k)?, value(m, draw, v)?);
            }
            Value::Map(Rc::new(map))
        }
        DTy::Tuple(ts) => Value::Tuple(Rc::new(ts.iter().map(|t| value(m, draw, t)).collect::<Result<_, _>>()?)),
        DTy::Where(b, _) => value(m, draw, b)?,
        DTy::Named(t) => {
            let decl = lir.ty(*t);
            match &decl.def {
                TypeDef::Alias { of } => value(m, draw, of)?,
                TypeDef::Record { fields } => Value::Record(*t, Rc::new(parts(m, draw, decl, fields)?)),
                TypeDef::Sum { variants } if !decl.builtin => {
                    let least = variants.iter().map(|v| v.height).min();
                    let ends = |v: &Variant| !(end && decl.recursive) || Some(v.height) == least;
                    let open: Vec<(u32, &Variant)> = (0..).zip(variants).filter(|(_, v)| ends(v)).collect();
                    let Some((tag, v)) = draw.rng.pick(&open).copied() else {
                        return Err(GenError::Exhausted("a sum without variants".into()));
                    };
                    Value::Variant(*t, tag, Rc::new(parts(m, draw, decl, &v.fields)?))
                }
                TypeDef::Sum { .. } => return Err(GenError::Exhausted("a built-in sum".into())),
                TypeDef::RuleSet { .. } => return Err(GenError::Exhausted("a rule set".into())),
                TypeDef::Template => return Err(GenError::Exhausted("a generic declaration".into())),
            }
        }
        DTy::Time
        | DTy::Decimal { .. }
        | DTy::Word(_)
        | DTy::Id(_)
        | DTy::Date
        | DTy::Url
        | DTy::Token
        | DTy::Regex
        | DTy::Float
        | DTy::Bytes
        | DTy::Data
        | DTy::Qty(..)
        | DTy::Between { .. }
        | DTy::FloatRange { .. }
        | DTy::Len { .. }
        | DTy::Func(..) => return Err(new_type(ty).into()),
        DTy::Trace(_) => return Err(GenError::Exhausted("Trace".into())),
    })
}

/// The fields of one value of the type `decl`, in order.
fn parts<'l>(
    m: &mut Machine<'l>,
    draw: &mut Draw<'_, 'l>,
    decl: &TypeDecl,
    fields: &[Field],
) -> Result<Vec<Value<'l>>, GenError<'l>> {
    let around = draw.left;
    if decl.recursive {
        draw.left = around.saturating_sub(1);
    }
    let out = fields.iter().map(|f| value(m, draw, &f.check)).collect();
    draw.left = around;
    out
}
