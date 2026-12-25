//! Values drawn from declared types, claims included: the engine's
//! algorithm, step for step, so the same seed gives the same values.

use super::machine::{Halt, Machine};
use super::numbers::{Day, Nanos, Number, Steps, Whole, is_number, of_units};
use super::reach::{Around, each};
use super::value::{Value, new_type};
use crate::program::{Field, LabelKind, Layout, Lir, TypeDecl, TypeDef, Variant, set_of};
use crate::ty::DTy;
use spec_lang_diag::Diag;
use spec_lang_ir::num::{F64, Ratio, Rounding};
use spec_lang_ir::{Date, LabelSet, Mentions, Open, TypeId};
use spec_lang_syntax::Span;
use spec_lang_world::{Rng, Walk, draw};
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
            GenError::Halt(Halt::Open) => super::machine::open(),
            GenError::Halt(Halt::Fail(f)) => {
                Diag::error("E-GEN", span, format!("a claim failed with {} while generating", f.name))
            }
        }
    }
}

/// Recursive types a drawn value may nest before it takes the shortest way to its end.
const NESTED: u32 = 5;

/// The draws of one call, one start world, one run or one set of a law's parameters: what they lean on.
#[derive(Debug)]
pub struct Draw<'a, 'l> {
    rng: &'a mut Rng,
    around: Around<'a, 'l>,
    mentions: &'l Mentions,
    /// The labels of the place that is drawn for.
    under: LabelSet,
    /// What was drawn so far, the last one last, each with the labels it stands under.
    drawn: Vec<(LabelSet, &'l DTy, Value<'l>)>,
    /// How many more recursive types may nest here.
    left: u32,
    /// How many collections this is in.
    inside: usize,
}

/// Those of `drawn` that a place under these labels knows.
fn before<'d, 'l>(
    drawn: &'d [(LabelSet, &'l DTy, Value<'l>)],
    under: LabelSet,
) -> impl Iterator<Item = (&'l DTy, &'d Value<'l>)> {
    drawn.iter().filter(move |(labels, ..)| labels.within(under)).map(|(_, t, v)| (*t, v))
}

/// Those texts of `drawn` that stand at `Text`, as far as a place under these labels knows them.
fn texts<'d>(drawn: &'d [(LabelSet, &DTy, Value<'_>)], under: LabelSet) -> impl Iterator<Item = &'d str> {
    before(drawn, under).filter_map(|(t, v)| match (t, v) {
        (DTy::Text, Value::Text(x)) => Some(&**x),
        _ => None,
    })
}

impl<'a, 'l> Draw<'a, 'l> {
    pub fn new(rng: &'a mut Rng, around: Around<'a, 'l>, mentions: &'l Mentions) -> Self {
        Draw { rng, around, mentions, under: LabelSet::NONE, drawn: Vec::new(), left: NESTED, inside: 0 }
    }

    /// One of these, by `pick`.
    pub fn one_of(&mut self, values: &[Value<'l>]) -> Option<Value<'l>> {
        self.rng.pick(values).cloned()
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
        let there = if way < 3 { self.around.of(lir, self.under, ty) } else { Vec::new() };
        if let Some(v) = self.rng.pick(&there) {
            return Ok(Some((*v).clone()));
        }
        Ok(match way {
            2 | 3 => {
                let drawn: Vec<&Value<'l>> =
                    before(&self.drawn, self.under).filter(|(t, _)| *t == ty).map(|(_, v)| v).collect();
                match drawn.last() {
                    Some(last) if self.rng.chance(1, 2) => Some((*last).clone()),
                    Some(_) => self.rng.pick(&drawn).map(|v| (*v).clone()),
                    None => None,
                }
            }
            4 => {
                let mut of_type = Vec::new();
                for c in &self.mentions.consts {
                    let decl = lir.constant(*c);
                    if let Some(declared) = &decl.declared {
                        let v = m.constant(*c)?;
                        each(lir, self.under, (&decl.info.labels, declared), &v, &mut |t, v| {
                            of_type.extend((t == ty).then(|| v.clone()))
                        });
                    }
                }
                self.rng.pick(&of_type).cloned()
            }
            _ => None,
        })
    }

    /// A number the check mentions, one of the world, or one drawn a moment ago: the first of the three that has any,
    /// from the one that is drawn on.
    fn known<N: Number>(&mut self, lir: &Lir) -> Option<N> {
        let first = match self.rng.below(4) {
            0 | 1 => 0,
            n => n - 1,
        };
        (first..first + 3).find_map(|from| {
            let numbers = match from % 3 {
                0 => N::mentioned(self.mentions),
                1 => self.around.numbers(lir, self.under),
                _ => before(&self.drawn, self.under)
                    .filter(|(t, _)| is_number(t))
                    .filter_map(|(_, v)| N::of(v))
                    .collect(),
            };
            self.rng.pick(&numbers).copied()
        })
    }

    /// A known number, one a `step` beside it, a multiple of it, or how far it is from another.
    fn near<N: Steps>(&mut self, lir: &Lir, step: N) -> Option<N> {
        let n: N = self.known(lir)?;
        match self.rng.below(8) {
            0 => n.less(self.known(lir)?),
            1 => n.times(self.rng.between(2, 50)),
            2..=4 => Some(n),
            5 => n.less(step),
            _ => n.more(step),
        }
    }

    /// How many a collection holds here.
    fn size(&mut self) -> u64 {
        let levels = usize::try_from(NESTED - self.left).unwrap_or(0);
        draw::size(self.rng, &self.mentions.ints, self.inside + levels)
    }

    fn near_whole(&mut self, lir: &Lir) -> Option<i128> {
        self.near(lir, Whole(1)).map(|Whole(n)| n)
    }

    fn near_time(&mut self, lir: &Lir) -> Option<i128> {
        self.near(lir, Nanos(1)).map(|Nanos(n)| n)
    }

    /// Near a known amount, cut to `digits` after the point: in units of the last one.
    fn near_units(&mut self, lir: &Lir, digits: u32) -> Option<i128> {
        let step = of_units(1, digits)?;
        self.near(lir, step)?.round(digits, Rounding::Floor).ok()
    }

    /// Near a known Float, where the step to either side is the next Float there is.
    fn near_float(&mut self, lir: &Lir) -> Option<f64> {
        let x = self.known::<F64>(lir)?.get();
        Some(match self.rng.below(8) {
            0 => x - self.known::<F64>(lir)?.get(),
            1 => x * self.rng.between(2, 50) as f64,
            2..=4 => x,
            5 => x.next_down(),
            6 => x.next_up(),
            _ => x + 1.0,
        })
    }

    fn int(&mut self, lir: &Lir) -> i128 {
        let drawn = match draw::int(self.rng) {
            draw::Drawn::Value(n) => Some(n),
            draw::Drawn::Near => self.near_whole(lir),
        };
        drawn.unwrap_or_else(|| draw::magnitude(self.rng))
    }

    fn time(&mut self, lir: &Lir) -> i128 {
        let drawn = match draw::time(self.rng) {
            draw::Drawn::Value(n) => Some(n),
            draw::Drawn::Near => self.near_time(lir),
        };
        drawn.unwrap_or_else(|| draw::few(self.rng))
    }

    fn date(&mut self, lir: &Lir) -> i128 {
        let drawn = match draw::date(self.rng) {
            draw::Drawn::Value(day) => Some(day),
            draw::Drawn::Near => self.near_date(lir).filter(|day| Date::from_days(*day).is_some()),
        };
        drawn.unwrap_or_else(|| draw::day(self.rng))
    }

    /// Near a known date: what lies between two of them is days, not a date.
    fn near_date(&mut self, lir: &Lir) -> Option<i128> {
        let Day(day) = self.known(lir)?;
        Some(match self.rng.below(8) {
            0 => day - self.rng.between(2, 400),
            1 => day + self.rng.between(2, 400),
            2..=4 => day,
            5 => day - 1,
            _ => day + 1,
        })
    }

    /// A decimal of `digits` after the point, in units of the last one.
    fn units(&mut self, lir: &Lir, digits: u32) -> i128 {
        let drawn = match draw::units(self.rng, digits) {
            draw::Drawn::Value(n) => Some(n),
            draw::Drawn::Near => self.near_units(lir, digits),
        };
        drawn.unwrap_or_else(|| draw::few_units(self.rng, digits))
    }

    /// A decimal nobody has rounded.
    fn fraction(&mut self, lir: &Lir) -> Option<Ratio> {
        let (n, of) = match draw::fraction(self.rng) {
            draw::Drawn::Value(x) => x,
            draw::Drawn::Near => match self.near(lir, of_units(1, 2)?) {
                Some(x) => return Some(x),
                None => draw::few_parts(self.rng),
            },
        };
        Ratio::new(n, of).ok()
    }

    fn float(&mut self, lir: &Lir) -> f64 {
        let drawn = match draw::float(self.rng) {
            draw::Drawn::Value(x) => Some(x),
            draw::Drawn::Near => self.near_float(lir),
        };
        drawn.unwrap_or_else(|| draw::part(self.rng))
    }

    /// A number of `lo..=hi`; `near` draws one near what is known.
    fn range(&mut self, lo: i128, hi: i128, near: impl FnOnce(&mut Self) -> Option<i128>) -> i128 {
        let drawn = match draw::range(self.rng, lo, hi) {
            draw::Drawn::Value(n) => Some(n),
            draw::Drawn::Near => near(self),
        };
        match drawn {
            Some(n) if lo <= n && n <= hi => n,
            _ => self.rng.between(lo, hi),
        }
    }

    fn float_range(&mut self, lir: &Lir, lo: f64, hi: f64) -> f64 {
        let drawn = match draw::float_range(self.rng, lo, hi) {
            draw::Drawn::Value(x) => Some(x),
            draw::Drawn::Near => self.near_float(lir),
        };
        match drawn {
            Some(x) if lo <= x && x <= hi => x,
            _ => draw::inside(self.rng, lo, hi),
        }
    }

    fn text(&mut self, lir: &Lir) -> String {
        if let draw::Drawn::Value(t) = draw::text(self.rng, &self.mentions.ints, &self.mentions.texts) {
            return t;
        }
        let mut near = self.around.texts(lir, self.under);
        if near.is_empty() {
            near.extend(texts(&self.drawn, self.under));
        }
        match self.rng.pick(&near) {
            Some(t) => draw::like(self.rng, t),
            None => draw::word(self.rng),
        }
    }
}

/// A text that a pattern leaves: one of five ways out of sixteen looks for one that is known, and where none fits, as in
/// the other ways, a walk makes one.
fn fitting<'l>(m: &Machine<'l>, draw: &mut Draw<'_, 'l>, walk: &Walk) -> Value<'l> {
    let mut known: Vec<&str> = match draw.rng.below(16) {
        0..=2 => draw.mentions.texts.iter().map(String::as_str).collect(),
        3 => draw.around.texts(m.lir, draw.under),
        4 => texts(&draw.drawn, draw.under).collect(),
        _ => Vec::new(),
    };
    known.retain(|t| walk.takes(t));
    match draw.rng.pick(&known) {
        Some(t) => Value::text(t),
        None => Value::text(&walk.text(draw.rng, &draw.mentions.ints)),
    }
}

/// A value of a parameter or of a state with these labels and of type `ty`, claims included.
pub fn value<'l>(
    m: &mut Machine<'l>,
    draw: &mut Draw<'_, 'l>,
    labels: &[LabelKind],
    ty: &'l DTy,
) -> Result<Value<'l>, GenError<'l>> {
    (draw.left, draw.inside, draw.under) = (NESTED, 0, set_of(labels));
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
        if m.conform(&v, ty, LabelSet::NONE)?.is_none() {
            if repeats {
                draw.drawn.push((draw.under, ty, v.clone()));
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
        DTy::Text | DTy::Bytes | DTy::Token | DTy::Url | DTy::Id(_) | DTy::Where(..) | DTy::Len { .. } => true,
        _ if is_number(ty) => true,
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
    // Where the parts of a layout say how large others are, one alone cannot change.
    if fields.is_empty() || lir.ty(*t).layout.is_some() || draw.rng.chance(1, 2) {
        return Ok(v);
    }
    let i = usize::try_from(draw.rng.below(fields.len() as u64)).unwrap_or(0);
    let mut xs = xs.to_vec();
    xs[i] = parts(m, draw, lir.ty(*t), &fields[i..=i])?.swap_remove(0);
    Ok(Value::Record(lir.values_of(*t), Rc::new(xs)))
}

/// The items of a collection, as many as its size says; none where what they hold may not nest any more.
fn items<'l, T>(
    m: &mut Machine<'l>,
    draw: &mut Draw<'_, 'l>,
    end: bool,
    one: impl FnMut(&mut Machine<'l>, &mut Draw<'_, 'l>) -> Result<T, GenError<'l>>,
) -> Result<Vec<T>, GenError<'l>> {
    let n = if end { 0 } else { draw.size() };
    items_of(m, draw, n, one)
}

fn items_of<'l, T>(
    m: &mut Machine<'l>,
    draw: &mut Draw<'_, 'l>,
    n: u64,
    mut one: impl FnMut(&mut Machine<'l>, &mut Draw<'_, 'l>) -> Result<T, GenError<'l>>,
) -> Result<Vec<T>, GenError<'l>> {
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
        DTy::Bytes => {
            let size = draw.size();
            Value::Bytes(draw::bytes(draw.rng, size).into())
        }
        DTy::Regex => Value::Regex(draw.rng.pick(&lir.patterns).ok_or_else(|| GenError::Exhausted("Regex".into()))?),
        DTy::Url => Value::Url(draw::url(draw.rng, &draw.mentions.urls).as_str().into()),
        DTy::Token => Value::Token(draw.text(lir).as_str().into()),
        DTy::Range { lo, hi, inclusive } => {
            Value::Int(draw.range(*lo, last(*hi, *inclusive), |draw| draw.near_whole(lir)))
        }
        DTy::Word(w) => {
            let w = *w;
            Value::Word(w, draw.range(w.min(), w.max(), |draw| draw.near_whole(lir)))
        }
        DTy::Time => Value::Time(draw.time(lir)),
        DTy::Date => Value::Date(draw.date(lir)),
        DTy::Decimal { scale } => Value::Decimal(draw.units(lir, *scale), *scale),
        DTy::Exact => Value::Exact(draw.fraction(lir).ok_or_else(|| new_type(ty))?),
        DTy::Float => Value::Float(F64::new(draw.float(lir))),
        DTy::Qty(of, unit) => Value::Qty(Rc::new(base(m, draw, of)?), Rc::new(unit.clone())),
        DTy::Between { of, lo, hi, inclusive } => {
            between(draw, lir, of, *lo, last(*hi, *inclusive)).ok_or_else(|| new_type(ty))?
        }
        DTy::FloatRange { of, lo, hi, inclusive } => {
            let hi = if *inclusive { hi.get() } else { hi.get().next_down() };
            let x = Value::Float(F64::new(draw.float_range(lir, lo.get(), hi)));
            if let DTy::Qty(_, unit) = &**of { Value::Qty(Rc::new(x), Rc::new(unit.clone())) } else { x }
        }
        DTy::Option(inner) => {
            if end || draw.rng.chance(1, 3) {
                m.none()
            } else {
                let v = part(m, draw, inner)?;
                m.some(v)
            }
        }
        DTy::List(t) => Value::list(items(m, draw, end, |m, draw| part(m, draw, t))?),
        DTy::Array(t, n) => Value::list((0..*n).map(|_| part(m, draw, t)).collect::<Result<_, _>>()?),
        DTy::Set(t) => {
            let items = items(m, draw, end, |m, draw| part(m, draw, t))?;
            Value::Set(Rc::new(items.into_iter().collect::<BTreeSet<_>>()))
        }
        DTy::Map(k, v) => {
            let entries = items(m, draw, end, |m, draw| Ok((part(m, draw, k)?, part(m, draw, v)?)))?;
            Value::Map(Rc::new(entries.into_iter().collect::<BTreeMap<_, _>>()))
        }
        DTy::Tuple(ts) => Value::Tuple(Rc::new(ts.iter().map(|t| part(m, draw, t)).collect::<Result<_, _>>()?)),
        DTy::Where(b, claim) => match m.walk(*claim) {
            Some(walk) => fitting(m, draw, &walk),
            None => part(m, draw, b)?,
        },
        DTy::Atomic(b) => part(m, draw, b)?,
        DTy::Len { of, lo, hi } => match part(m, draw, of)? {
            Value::Text(t) => Value::text(&draw::sized(draw.rng, &t, *lo, *hi)),
            Value::Bytes(b) => Value::Bytes(draw::sized_bytes(draw.rng, &b, *lo, *hi).into()),
            _ => return Err(new_type(ty).into()),
        },
        DTy::Named(t) => {
            let decl = lir.ty(*t);
            match &decl.def {
                TypeDef::Alias { of } => part(m, draw, of)?,
                TypeDef::Record { fields } => match &decl.layout {
                    Some(layout) => measured(m, draw, *t, layout, fields)?,
                    None => Value::Record(lir.values_of(*t), Rc::new(parts(m, draw, decl, fields)?)),
                },
                TypeDef::Sum { variants } if !decl.builtin => {
                    let least = variants.iter().map(|v| v.height).min();
                    let ends = |v: &Variant| !(end && decl.recursive) || Some(v.height) == least;
                    let open: Vec<(u32, &Variant)> = (0..).zip(variants).filter(|(_, v)| ends(v)).collect();
                    let Some((tag, v)) = draw.rng.pick(&open).copied() else {
                        return Err(GenError::Exhausted("a sum without variants".into()));
                    };
                    Value::Variant(lir.values_of(*t), tag, Rc::new(parts(m, draw, decl, &v.fields)?))
                }
                TypeDef::Sum { .. } => return Err(GenError::Exhausted("a built-in sum".into())),
                TypeDef::RuleSet { .. } => return Err(GenError::Exhausted("a rule set".into())),
                TypeDef::Template => return Err(GenError::Exhausted("a generic declaration".into())),
            }
        }
        // Few, so that two are often one.
        DTy::Id(_) => Value::Id(draw.rng.between(1, 9)),
        DTy::Data | DTy::Func(..) | DTy::Unchecked(_) => return Err(new_type(ty).into()),
        DTy::Trace(_) => return Err(GenError::Exhausted("Trace".into())),
    })
}

/// A record of a layout some of whose parts say how large others are: how many there are is drawn as the size of a
/// collection, as far as there is room; then so many, and what is left.
fn measured<'l>(
    m: &mut Machine<'l>,
    draw: &mut Draw<'_, 'l>,
    t: TypeId,
    layout: &Layout,
    fields: &'l [Field],
) -> Result<Value<'l>, GenError<'l>> {
    let lir = m.lir;
    let exhausted = || GenError::Exhausted(lir.ty(t).info.qualified.clone());
    let under = draw.under;
    'tries: for _ in 0..TRIES {
        let mut left = layout.room;
        let mut out: Vec<Value<'l>> = Vec::with_capacity(fields.len());
        for (i, f) in (0..).zip(fields) {
            let (own, each) = (layout.of(i), layout.counts(i));
            draw.under = under.join(set_of(&f.labels));
            let v = match (own, each) {
                (Some(Open::Counted { count, .. }), _) => {
                    let n = if let Some(Value::Word(_, n)) = out.get(count as usize) { *n } else { 0 };
                    let n = u64::try_from(n).unwrap_or(0);
                    match lir.unclaimed(&f.check) {
                        DTy::List(of) => Value::list(items_of(m, draw, n, |m, draw| part(m, draw, of))?),
                        _ => exactly(m, draw, n)?,
                    }
                }
                (Some(Open::Rest), _) if let Some(left) = left => exactly(m, draw, left)?,
                (None, Some(each)) => {
                    let DTy::Word(w) = lir.unclaimed(&f.check) else { return Err(exhausted()) };
                    let room = left.map_or(u64::MAX, |left| left.checked_div(each).unwrap_or(u64::MAX));
                    let n = draw.size().min(room).min(u64::try_from((*w).max()).unwrap_or(u64::MAX));
                    left = left.map(|left| left.saturating_sub(n.saturating_mul(each)));
                    Value::Word(*w, i128::from(n))
                }
                _ => part(m, draw, &f.check)?,
            };
            draw.under = under;
            if (own.is_some() || each.is_some()) && m.conform(&v, &f.check, LabelSet::NONE)?.is_some() {
                continue 'tries;
            }
            out.push(v);
        }
        return Ok(Value::Record(t, Rc::new(out)));
    }
    Err(exhausted())
}

/// So many bytes: one that is there is brought to that size.
fn exactly<'l>(m: &mut Machine<'l>, draw: &mut Draw<'_, 'l>, n: u64) -> Result<Value<'l>, GenError<'l>> {
    match part(m, draw, &DTy::Bytes)? {
        Value::Bytes(b) => Ok(Value::Bytes(draw::sized_bytes(draw.rng, &b, n, n).into())),
        _ => Err(new_type(&DTy::Bytes).into()),
    }
}

/// The last whole number of a range that ends at `hi`.
fn last(hi: i128, inclusive: bool) -> i128 {
    if inclusive { hi } else { hi - 1 }
}

/// A value of `of` from `lo` to `hi`, both as they are stored.
fn between<'l>(draw: &mut Draw<'_, 'l>, lir: &Lir, of: &DTy, lo: i128, hi: i128) -> Option<Value<'l>> {
    Some(match of {
        DTy::Time => Value::Time(draw.range(lo, hi, |draw| draw.near_time(lir))),
        DTy::Decimal { scale } => Value::Decimal(draw.range(lo, hi, |draw| draw.near_units(lir, *scale)), *scale),
        DTy::Qty(of, unit) => Value::Qty(Rc::new(between(draw, lir, of, lo, hi)?), Rc::new(unit.clone())),
        _ => return None,
    })
}

/// The fields of one value of the type `decl`, in order.
fn parts<'l>(
    m: &mut Machine<'l>,
    draw: &mut Draw<'_, 'l>,
    decl: &TypeDecl,
    fields: &'l [Field],
) -> Result<Vec<Value<'l>>, GenError<'l>> {
    let (around, under) = (draw.left, draw.under);
    if decl.recursive {
        draw.left = around.saturating_sub(1);
    }
    let mut out = Vec::new();
    for f in fields {
        draw.under = under.join(set_of(&f.labels));
        out.push(part(m, draw, &f.check)?);
    }
    (draw.left, draw.under) = (around, under);
    Ok(out)
}
