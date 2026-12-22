//! Values generated from types. A claim is met by generating its base and
//! keeping the values the claim accepts; a type whose claim rejects every
//! try is an `E-GEN` error, never a silent skip.

use crate::reach::{Around, Known, There};
use spec_lang_diag::Diag;
use spec_lang_engine::display::show_ty;
use spec_lang_engine::{Halt, Interp, Value};
use spec_lang_ir::*;
use spec_lang_world::{Rng, draw};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// Tries per value before giving up on a claim.
const TRIES: u32 = 400;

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

/// The draws of one call, one start world, one run or one set of a law's parameters: what they lean on.
pub(crate) struct Draw<'a> {
    rng: &'a mut Rng,
    there: There<'a>,
    shapes: &'a Shapes,
    known: &'a Known,
    /// What was drawn so far.
    drawn: Drawn,
    /// How many more recursive types may nest here.
    left: u32,
    /// How many collections this is in.
    inside: usize,
}

/// Values drawn a moment ago, the last one last.
#[derive(Default)]
struct Drawn {
    values: BTreeMap<Ty, Vec<Value>>,
    ints: Vec<i128>,
    times: Vec<i128>,
    texts: Vec<Rc<str>>,
}

/// Numbers that are never mixed: a whole number says nothing of how long something takes.
#[derive(Clone, Copy)]
enum Count {
    Int,
    Time,
}

impl<'a> Draw<'a> {
    pub(crate) fn new(rng: &'a mut Rng, around: Around<'a>, shapes: &'a Shapes, known: &'a Known) -> Self {
        Draw { rng, there: There::new(around), shapes, known, drawn: Drawn::default(), left: NESTED, inside: 0 }
    }

    /// Whether a state of a start world stays as it is in the initial one.
    pub(crate) fn keeps(&mut self) -> bool {
        self.rng.chance(1, 2)
    }

    /// A value of `ty` that is there already: in the world, drawn a moment ago, or a constant.
    fn again(&mut self, p: &Program, ty: &Ty) -> Option<Value> {
        let way = self.rng.below(8);
        if way > 4 {
            return None;
        }
        if way == 4 {
            return self.rng.pick(&self.known.of(p, ty)).cloned();
        }
        let there = self.there.of(p, ty);
        if way < 3 && !there.is_empty() {
            return self.rng.pick(there).map(|v| (*v).clone());
        }
        if way < 2 {
            return None;
        }
        let drawn = self.drawn.values.get(ty).map_or(&[][..], Vec::as_slice);
        let last = drawn.last()?;
        Some(if self.rng.chance(1, 2) { last.clone() } else { self.rng.pick(drawn).unwrap_or(last).clone() })
    }

    /// Keeps `v` for the draws after it.
    fn keep(&mut self, ty: &Ty, v: &Value) {
        match (ty, v) {
            (Ty::Int | Ty::Range(_), Value::Int(n)) => self.drawn.ints.push(*n),
            (Ty::Time | Ty::Range(_), Value::Time(n)) => self.drawn.times.push(*n),
            (Ty::Text, Value::Text(t)) => self.drawn.texts.push(t.clone()),
            _ => {}
        }
        match self.drawn.values.get_mut(ty) {
            Some(values) => values.push(v.clone()),
            None => _ = self.drawn.values.insert(ty.clone(), vec![v.clone()]),
        }
    }

    /// A number the program mentions, one of the world, or one drawn a moment ago.
    fn known(&mut self, p: &Program, of: Count) -> Option<i128> {
        let first = [0, 0, 1, 2][usize::try_from(self.rng.below(4)).unwrap_or(0)];
        for from in (first..3).chain(0..first) {
            let numbers = match (from, of) {
                (0, Count::Int) => &self.known.mentions.ints,
                (0, Count::Time) => &self.known.mentions.times,
                (1, Count::Int) => self.there.ints(p),
                (1, Count::Time) => self.there.times(p),
                (_, Count::Int) => &self.drawn.ints,
                (_, Count::Time) => &self.drawn.times,
            };
            if !numbers.is_empty() {
                return self.rng.pick(numbers).copied();
            }
        }
        None
    }

    /// A number a program may treat in a way of its own: one that is known, one beside it, a multiple, a distance.
    fn near(&mut self, p: &Program, of: Count) -> Option<i128> {
        let n = self.known(p, of)?;
        match self.rng.below(8) {
            0 => n.checked_sub(self.known(p, of)?),
            1 => n.checked_mul(self.rng.between(2, 50)),
            2..5 => Some(n),
            5 => n.checked_sub(1),
            _ => n.checked_add(1),
        }
    }

    fn int(&mut self, p: &Program) -> i128 {
        match draw::int(self.rng) {
            draw::Drawn::Value(n) => n,
            draw::Drawn::Near => match self.near(p, Count::Int) {
                Some(n) => n,
                None => draw::magnitude(self.rng),
            },
        }
    }

    fn time(&mut self, p: &Program) -> i128 {
        match draw::time(self.rng) {
            draw::Drawn::Value(n) => n,
            draw::Drawn::Near => match self.near(p, Count::Time) {
                Some(n) => n,
                None => draw::few(self.rng),
            },
        }
    }

    fn range(&mut self, p: &Program, of: Count, lo: i128, hi: i128) -> i128 {
        let n = match draw::range(self.rng, lo, hi) {
            draw::Drawn::Value(n) => Some(n),
            draw::Drawn::Near => self.near(p, of),
        };
        n.filter(|n| (lo..=hi).contains(n)).unwrap_or_else(|| self.rng.between(lo, hi))
    }

    fn text(&mut self, p: &Program) -> String {
        match draw::text(self.rng, &self.known.mentions.ints, &self.known.mentions.texts) {
            draw::Drawn::Value(t) => t,
            draw::Drawn::Near => {
                let there = self.there.texts(p);
                let near = if there.is_empty() {
                    self.rng.pick(&self.drawn.texts).map(|t| &**t)
                } else {
                    self.rng.pick(there).copied()
                };
                match near {
                    Some(t) => draw::like(self.rng, t),
                    None => draw::word(self.rng),
                }
            }
        }
    }

    /// The items of one collection.
    fn items<T>(&mut self, mut one: impl FnMut(&mut Self) -> Result<T, GenError>) -> Result<Vec<T>, GenError> {
        let levels = usize::try_from(NESTED - self.left).unwrap_or(0);
        let n = draw::size(self.rng, &self.known.mentions.ints, self.inside + levels);
        self.inside += 1;
        let items = (0..n).map(|_| one(self)).collect();
        self.inside -= 1;
        items
    }

    /// What `draw` draws inside a value of `t`: one level further in where `t` is recursive.
    fn within<T>(&mut self, t: TypeId, draw: impl FnOnce(&mut Self) -> T) -> T {
        let around = self.left;
        if self.shapes.is_recursive(t) {
            self.left = around.saturating_sub(1);
        }
        let drawn = draw(self);
        self.left = around;
        drawn
    }

    /// Whether a collection of `ty` must be empty here, for the value to end.
    fn at_the_end(&self, ty: &Ty) -> bool {
        self.left == 0 && self.shapes.holds_recursive(ty)
    }

    /// Whether a value of `ty` that is there already may stand here. Inside a value of a recursive type one that can hold
    /// another may not: each would nest what the last one nests, and no count would end it.
    fn may_take(&self, ty: &Ty) -> bool {
        self.left == NESTED || !self.shapes.holds_recursive(ty)
    }

    /// The variants of the sum `t` that may be drawn here: all, or the ones with the smallest values.
    fn variants(&self, t: TypeId, n: usize) -> Vec<u32> {
        let least = self.shapes.height(t);
        let ends = self.left == 0 && self.shapes.is_recursive(t);
        (0..u32::try_from(n).unwrap_or(0)).filter(|tag| !ends || self.shapes.variant(t, *tag) == least).collect()
    }
}

/// A value of a parameter or of a state: of `ty`, claims included.
pub(crate) fn value(it: &mut Interp<'_>, draw: &mut Draw<'_>, ty: &Ty) -> Result<Value, GenError> {
    (draw.left, draw.inside) = (NESTED, 0);
    part(it, draw, ty)
}

/// A value of `ty` inside the one that is drawn.
fn part(it: &mut Interp<'_>, draw: &mut Draw<'_>, ty: &Ty) -> Result<Value, GenError> {
    let repeats = repeats(it.prog, ty);
    for _ in 0..TRIES {
        let v = match if repeats && draw.may_take(ty) { draw.again(it.prog, ty) } else { None } {
            Some(v) => other_field(it, draw, ty, v)?,
            None => base(it, draw, ty)?,
        };
        if it.conform(&v, ty)?.is_none() {
            if repeats {
                draw.keep(ty, &v);
            }
            return Ok(v);
        }
    }
    Err(GenError::Exhausted(show_ty(it.prog, ty)))
}

/// Whether a value of `ty` may be drawn again: a number, a text, a record, a sum with data, under any name and claim.
/// Of the others every value comes soon, or what they hold is drawn again.
fn repeats(p: &Program, ty: &Ty) -> bool {
    match ty {
        Ty::Int | Ty::Time | Ty::Text | Ty::Range(_) | Ty::Where(..) => true,
        Ty::Named(t, _) => match &p.ty(*t).def {
            TypeDef::Alias(t) => repeats(p, t),
            TypeDef::Record(_) => true,
            TypeDef::Sum(vs) => vs.iter().any(|v| !v.fields.is_empty()),
            TypeDef::Rules(_) => false,
        },
        _ => false,
    }
}

/// `v` as it is; or, of a record half of the time, with one field drawn anew.
fn other_field(it: &mut Interp<'_>, draw: &mut Draw<'_>, ty: &Ty, v: Value) -> Result<Value, GenError> {
    let (Ty::Named(t, args), Value::Record(_, parts)) = (ty, &v) else { return Ok(v) };
    let TypeDef::Record(fields) = &it.prog.ty(*t).def else { return Ok(v) };
    if parts.is_empty() || draw.rng.chance(1, 2) {
        return Ok(v);
    }
    let i = usize::try_from(draw.rng.below(parts.len() as u64)).unwrap_or(0);
    let mut parts = (**parts).clone();
    parts[i] = draw.within(*t, |draw| part(it, draw, &fields[i].ty.subst(args)))?;
    Ok(Value::Record(*t, Rc::new(parts)))
}

fn base(it: &mut Interp<'_>, draw: &mut Draw<'_>, ty: &Ty) -> Result<Value, GenError> {
    let prog = it.prog;
    let empty = |it: &Interp<'_>| it.empty_of(ty).unwrap_or(Value::Unit);
    Ok(match ty {
        Ty::Unit => Value::Unit,
        Ty::Bool => Value::Bool(draw.rng.chance(1, 2)),
        Ty::Int => Value::Int(draw.int(prog)),
        Ty::Text => Value::text(&draw.text(prog)),
        Ty::Time => Value::Time(draw.time(prog)),
        Ty::Range(r) => match (&r.base, r.whole().map(|(lo, hi)| (lo, if r.inclusive { hi } else { hi - 1 }))) {
            (Ty::Int, Ok((lo, hi))) => Value::Int(draw.range(prog, Count::Int, lo, hi)),
            (Ty::Time, Ok((lo, hi))) => Value::Time(draw.range(prog, Count::Time, lo, hi)),
            _ => return Err(GenError::Undrawn(show_ty(prog, ty))),
        },
        Ty::Option(_) | Ty::List(_) | Ty::Set(_) | Ty::Map(..) if draw.at_the_end(ty) => empty(it),
        Ty::Option(inner) => {
            if draw.rng.chance(1, 3) {
                empty(it)
            } else {
                Value::Variant(prog.option_type, SOME_TAG, Rc::new(vec![part(it, draw, inner)?]))
            }
        }
        Ty::List(t) => Value::list(draw.items(|draw| part(it, draw, t))?),
        Ty::Set(t) => Value::Set(Rc::new(draw.items(|draw| part(it, draw, t))?.into_iter().collect::<BTreeSet<_>>())),
        Ty::Map(k, v) => {
            let entries = draw.items(|draw| Ok((part(it, draw, k)?, part(it, draw, v)?)))?;
            Value::Map(Rc::new(entries.into_iter().collect::<BTreeMap<_, _>>()))
        }
        Ty::Tuple(ts) => Value::Tuple(Rc::new(ts.iter().map(|t| part(it, draw, t)).collect::<Result<_, _>>()?)),
        Ty::Where(t, _) | Ty::Atomic(t) | Ty::Replicated(t, _) => part(it, draw, t)?,
        Ty::Named(t, args) => match &prog.ty(*t).def {
            TypeDef::Alias(a) => part(it, draw, &a.subst(args))?,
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
    draw.within(t, |draw| fields.iter().map(|f| part(it, draw, &f.ty.subst(args))).collect())
}
