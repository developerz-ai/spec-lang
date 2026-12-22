//! Values drawn from declared types, claims included: the engine's
//! algorithm, step for step, so the same seed gives the same values.

use super::machine::{Halt, Machine};
use super::reach::{Around, each};
use super::value::{Value, new_type};
use crate::program::{Field, Lir, TypeDecl, TypeDef, Variant};
use crate::ty::DTy;
use spec_lang_diag::Diag;
use spec_lang_ir::Mentions;
use spec_lang_syntax::Span;
use spec_lang_world::{Rng, draw};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// Tries per value before a claim counts as unmet.
pub const TRIES: u32 = 400;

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
            GenError::Halt(Halt::Pass(end)) => end.outside(),
            GenError::Halt(Halt::Fail(f)) => {
                Diag::error("E-GEN", span, format!("a claim failed with {} while generating", f.name))
            }
        }
    }
}

/// Recursive types a drawn value may nest before it takes the shortest way to its end.
const NESTED: u32 = 5;

/// The draws of one call, one start world, one run or one set of a law's parameters: what they lean on.
pub struct Draw<'a, 'l> {
    rng: &'a mut Rng,
    around: Around<'a, 'l>,
    mentions: &'l Mentions,
    /// What was drawn so far, the last one last.
    drawn: Vec<(&'l DTy, Value<'l>)>,
    /// How many more recursive types may nest here.
    left: u32,
    /// How many collections this is in.
    inside: usize,
}

impl<'a, 'l> Draw<'a, 'l> {
    pub fn new(rng: &'a mut Rng, around: Around<'a, 'l>, mentions: &'l Mentions) -> Self {
        Draw { rng, around, mentions, drawn: Vec::new(), left: NESTED, inside: 0 }
    }

    /// Whether a state of a start world stays as it is in the initial one.
    pub fn keeps(&mut self) -> bool {
        self.rng.chance(1, 2)
    }

    /// A value of `ty` that is there already. Of eight ways three take one from the world, one takes a constant, one
    /// a value drawn a moment ago; a second does where the world has none.
    fn again(&mut self, m: &mut Machine<'l>, ty: &DTy) -> Result<Option<Value<'l>>, GenError<'l>> {
        let lir = m.lir;
        let way = self.rng.below(8);
        let there = if way < 3 { self.around.of(lir, ty) } else { Vec::new() };
        if let Some(v) = self.rng.pick(&there) {
            return Ok(Some((*v).clone()));
        }
        Ok(match way {
            2 | 3 => {
                let drawn: Vec<&Value<'l>> = self.drawn.iter().filter(|(t, _)| *t == ty).map(|(_, v)| v).collect();
                match drawn.last() {
                    Some(last) if self.rng.chance(1, 2) => Some((*last).clone()),
                    Some(_) => self.rng.pick(&drawn).map(|v| (*v).clone()),
                    None => None,
                }
            }
            4 => {
                let mut of_type = Vec::new();
                for c in &self.mentions.consts {
                    if let Some(declared) = &lir.constant(*c).declared {
                        let v = m.constant(*c)?;
                        each(lir, declared, &v, &mut |t, v| of_type.extend((t == ty).then(|| v.clone())));
                    }
                }
                self.rng.pick(&of_type).cloned()
            }
            _ => None,
        })
    }

    /// A number the check mentions, one of the world, or one drawn a moment ago: the first of the three that has any,
    /// from the one that is drawn on.
    fn known(&mut self, lir: &Lir) -> Option<i128> {
        let first = match self.rng.below(4) {
            0 | 1 => 0,
            n => n - 1,
        };
        (first..first + 3).find_map(|from| {
            let ints = match from % 3 {
                0 => self.mentions.ints.clone(),
                1 => self.around.ints(lir),
                _ => self.drawn.iter().filter_map(|(t, v)| whole(t, v)).collect(),
            };
            self.rng.pick(&ints).copied()
        })
    }

    /// A known number, one beside it, a multiple of it, or how far it is from another.
    fn near(&mut self, lir: &Lir) -> Option<i128> {
        let n = self.known(lir)?;
        match self.rng.below(8) {
            0 => n.checked_sub(self.known(lir)?),
            1 => n.checked_mul(self.rng.between(2, 50)),
            2..=4 => Some(n),
            5 => n.checked_sub(1),
            _ => n.checked_add(1),
        }
    }

    fn int(&mut self, lir: &Lir) -> i128 {
        let drawn = match draw::int(self.rng) {
            draw::Drawn::Value(n) => Some(n),
            draw::Drawn::Near => self.near(lir),
        };
        drawn.unwrap_or_else(|| draw::magnitude(self.rng))
    }

    fn range(&mut self, lir: &Lir, lo: i128, hi: i128) -> i128 {
        let drawn = match draw::range(self.rng, lo, hi) {
            draw::Drawn::Value(n) => Some(n),
            draw::Drawn::Near => self.near(lir),
        };
        match drawn {
            Some(n) if lo <= n && n <= hi => n,
            _ => self.rng.between(lo, hi),
        }
    }

    fn text(&mut self, lir: &Lir) -> String {
        if let draw::Drawn::Value(t) = draw::text(self.rng, &self.mentions.ints, &self.mentions.texts) {
            return t;
        }
        let mut texts = self.around.texts(lir);
        if texts.is_empty() {
            texts.extend(self.drawn.iter().filter_map(|(t, v)| match (t, v) {
                (DTy::Text, Value::Text(x)) => Some(&**x),
                _ => None,
            }));
        }
        match self.rng.pick(&texts) {
            Some(t) => draw::like(self.rng, t),
            None => draw::word(self.rng),
        }
    }
}

fn whole(ty: &DTy, v: &Value<'_>) -> Option<i128> {
    match (ty, v) {
        (DTy::Int | DTy::Range { .. }, Value::Int(n)) => Some(*n),
        _ => None,
    }
}

/// A value of a parameter or of a state of type `ty`, claims included.
pub fn value<'l>(m: &mut Machine<'l>, draw: &mut Draw<'_, 'l>, ty: &'l DTy) -> Result<Value<'l>, GenError<'l>> {
    (draw.left, draw.inside) = (NESTED, 0);
    part(m, draw, ty)
}

/// One that is there already or a fresh one; kept when it conforms, else drawn again, at most [`TRIES`] times.
fn part<'l>(m: &mut Machine<'l>, draw: &mut Draw<'_, 'l>, ty: &'l DTy) -> Result<Value<'l>, GenError<'l>> {
    let repeats = repeats(m.lir, ty);
    for _ in 0..TRIES {
        // Inside a value of a recursive type one that can hold another is always fresh: each would nest what the last
        // one nests, and no count would end it.
        let may_take = draw.left == NESTED || !m.lir.holds_recursive(ty);
        let there = if repeats && may_take { draw.again(m, ty)? } else { None };
        let v = match there {
            Some(v) => other_field(m, draw, ty, v)?,
            None => base(m, draw, ty)?,
        };
        if m.conform(&v, ty)?.is_none() {
            if repeats {
                draw.drawn.push((ty, v.clone()));
            }
            return Ok(v);
        }
    }
    Err(GenError::Exhausted(format!("{ty:?}")))
}

/// Whether a value of `ty` is ever taken again: of a collection only what it holds is, and of `()`, a `Bool` and a sum
/// without data every value comes soon anyway.
fn repeats(lir: &Lir, ty: &DTy) -> bool {
    match ty {
        DTy::Int | DTy::Text | DTy::Range { .. } | DTy::Where(..) => true,
        DTy::Named(t) => match &lir.ty(*t).def {
            TypeDef::Alias { of } => repeats(lir, of),
            TypeDef::Record { .. } => true,
            TypeDef::Sum { variants } => variants.iter().any(|v| !v.fields.is_empty()),
            TypeDef::RuleSet { .. } | TypeDef::Template => false,
        },
        _ => false,
    }
}

/// A record that is there already, half of the time with one field drawn anew; any other value as it is.
fn other_field<'l>(
    m: &mut Machine<'l>,
    draw: &mut Draw<'_, 'l>,
    ty: &DTy,
    v: Value<'l>,
) -> Result<Value<'l>, GenError<'l>> {
    let (lir, DTy::Named(t), Value::Record(_, xs)) = (m.lir, ty, &v) else { return Ok(v) };
    let TypeDef::Record { fields } = &lir.ty(*t).def else { return Ok(v) };
    if fields.is_empty() || draw.rng.chance(1, 2) {
        return Ok(v);
    }
    let i = usize::try_from(draw.rng.below(fields.len() as u64)).unwrap_or(0);
    let mut xs = xs.to_vec();
    xs[i] = parts(m, draw, lir.ty(*t), &fields[i..=i])?.swap_remove(0);
    Ok(Value::Record(*t, Rc::new(xs)))
}

/// The items of a collection, as many as its size says; none where what they hold may not nest any more.
fn items<'l, T>(
    m: &mut Machine<'l>,
    draw: &mut Draw<'_, 'l>,
    end: bool,
    mut one: impl FnMut(&mut Machine<'l>, &mut Draw<'_, 'l>) -> Result<T, GenError<'l>>,
) -> Result<Vec<T>, GenError<'l>> {
    let levels = usize::try_from(NESTED - draw.left).unwrap_or(0);
    let n = if end { 0 } else { draw::size(draw.rng, &draw.mentions.ints, draw.inside + levels) };
    draw.inside += 1;
    let out = (0..n).map(|_| one(m, draw)).collect();
    draw.inside -= 1;
    out
}

fn base<'l>(m: &mut Machine<'l>, draw: &mut Draw<'_, 'l>, ty: &'l DTy) -> Result<Value<'l>, GenError<'l>> {
    let lir = m.lir;
    // Where no recursive type may nest any more, what could hold one stays empty.
    let end = draw.left == 0 && lir.holds_recursive(ty);
    Ok(match ty {
        DTy::Unit => Value::Unit,
        DTy::Bool => Value::Bool(draw.rng.chance(1, 2)),
        DTy::Int => Value::Int(draw.int(lir)),
        DTy::Text => Value::text(&draw.text(lir)),
        DTy::Range { lo, hi, inclusive } => Value::Int(draw.range(lir, *lo, if *inclusive { *hi } else { hi - 1 })),
        DTy::Option(inner) => {
            if end || draw.rng.chance(1, 3) {
                m.none()
            } else {
                let v = part(m, draw, inner)?;
                m.some(v)
            }
        }
        DTy::List(t) => Value::list(items(m, draw, end, |m, draw| part(m, draw, t))?),
        DTy::Set(t) => {
            let items = items(m, draw, end, |m, draw| part(m, draw, t))?;
            Value::Set(Rc::new(items.into_iter().collect::<BTreeSet<_>>()))
        }
        DTy::Map(k, v) => {
            let entries = items(m, draw, end, |m, draw| Ok((part(m, draw, k)?, part(m, draw, v)?)))?;
            Value::Map(Rc::new(entries.into_iter().collect::<BTreeMap<_, _>>()))
        }
        DTy::Tuple(ts) => Value::Tuple(Rc::new(ts.iter().map(|t| part(m, draw, t)).collect::<Result<_, _>>()?)),
        DTy::Where(b, _) => part(m, draw, b)?,
        DTy::Named(t) => {
            let decl = lir.ty(*t);
            match &decl.def {
                TypeDef::Alias { of } => part(m, draw, of)?,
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
        | DTy::Func(..)
        | DTy::Unchecked(_) => return Err(new_type(ty).into()),
        DTy::Trace(_) => return Err(GenError::Exhausted("Trace".into())),
    })
}

/// The fields of one value of the type `decl`, in order.
fn parts<'l>(
    m: &mut Machine<'l>,
    draw: &mut Draw<'_, 'l>,
    decl: &TypeDecl,
    fields: &'l [Field],
) -> Result<Vec<Value<'l>>, GenError<'l>> {
    let around = draw.left;
    if decl.recursive {
        draw.left = around.saturating_sub(1);
    }
    let out = fields.iter().map(|f| part(m, draw, &f.check)).collect();
    draw.left = around;
    out
}
