//! Values generated from types. A claim is met by generating its base and
//! keeping the values the claim accepts; a type whose claim rejects every
//! try is an `E-GEN` error, never a silent skip.

use crate::fits::Fits;
use crate::growth::grown;
use crate::numbers::{Nanos, Number, Numbers, Steps, Whole, is_number, of_units};
use crate::reach::{Around, Known, Marks, Sight, There};
use spec_lang_diag::Diag;
use spec_lang_engine::display::show_ty;
use spec_lang_engine::{Dec, Halt, Interp, Value};
use spec_lang_ir::num::{Dim, F64, Ratio, Rounding};
use spec_lang_ir::*;
use spec_lang_world::{Rng, Walk, draw};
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
            GenError::Halt(Halt::Paused | Halt::Held(_) | Halt::Crashed | Halt::Unknown) => Halt::escaped(),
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
    fits: &'a Fits<'a>,
    known: &'a Known,
    /// The labels of the program's places, and those of the one that is filled.
    sight: Sight<'a>,
    /// What was drawn so far, as each set of labels sees it.
    drawn: [Drawn; LabelSet::ALL.len()],
    /// How many more recursive types may nest here.
    left: u32,
    /// How many collections this is in.
    inside: usize,
    /// How often the size of what is drawn may be doubled.
    growth: u32,
}

/// Values drawn a moment ago, the last one last.
#[derive(Default)]
struct Drawn {
    values: BTreeMap<Ty, Vec<Value>>,
    numbers: Numbers,
    texts: Vec<Rc<str>>,
}

impl<'a> Draw<'a> {
    pub(crate) fn new(
        rng: &'a mut Rng,
        around: Around<'a>,
        fits: &'a Fits<'a>,
        marks: Marks<'a>,
        known: &'a Known,
    ) -> Self {
        let sight = Sight { marks, under: LabelSet::NONE };
        Draw {
            rng,
            there: There::new(around, known),
            fits,
            known,
            sight,
            drawn: Default::default(),
            left: NESTED,
            growth: 0,
            inside: 0,
        }
    }

    /// [`value`] gives larger ones than a check asks for.
    pub(crate) fn growing(self, growth: u32) -> Self {
        Draw { growth, ..self }
    }

    /// One of these, by `pick`.
    pub(crate) fn one_of(&mut self, values: &[Value]) -> Option<Value> {
        self.rng.pick(values).cloned()
    }

    /// Whether a state of a start world stays as it is in the initial one.
    pub(crate) fn keeps(&mut self) -> bool {
        self.rng.chance(1, 2)
    }

    /// A value of `ty` that is there already: in the world, drawn a moment ago, or a constant.
    fn again(&mut self, ty: &Ty) -> Option<Value> {
        let way = self.rng.below(8);
        if way > 4 {
            return None;
        }
        if way == 4 {
            return self.rng.pick(&self.known.of(self.sight, ty)).cloned();
        }
        let there = self.there.of(self.sight, ty);
        if way < 3 && !there.is_empty() {
            return self.rng.pick(there).map(|v| (*v).clone());
        }
        if way < 2 {
            return None;
        }
        let drawn = self.drawn[self.sight.at()].values.get(ty).map_or(&[][..], Vec::as_slice);
        let last = drawn.last()?;
        Some(if self.rng.chance(1, 2) { last.clone() } else { self.rng.pick(drawn).unwrap_or(last).clone() })
    }

    /// Keeps `v` for the draws after it.
    fn keep(&mut self, ty: &Ty, v: &Value) {
        for (_, drawn) in
            self.sight.marks.sets().iter().zip(&mut self.drawn).filter(|(by, _)| self.sight.under.within(**by))
        {
            match (ty, v) {
                (Ty::Text, Value::Text(t)) => drawn.texts.push(t.clone()),
                _ if is_number(ty) => drawn.numbers.add(v),
                _ => {}
            }
            match drawn.values.get_mut(ty) {
                Some(values) => values.push(v.clone()),
                None => _ = drawn.values.insert(ty.clone(), vec![v.clone()]),
            }
        }
    }

    /// A number the program mentions, one of the world, or one drawn a moment ago.
    fn number<N: Number>(&mut self) -> Option<N> {
        let first = [0, 0, 1, 2][usize::try_from(self.rng.below(4)).unwrap_or(0)];
        for from in (first..3).chain(0..first) {
            let numbers = match from {
                0 => N::among(&self.known.numbers),
                1 => N::among(self.there.numbers(self.sight)),
                _ => N::among(&self.drawn[self.sight.at()].numbers),
            };
            if !numbers.is_empty() {
                return self.rng.pick(numbers).copied();
            }
        }
        None
    }

    /// A number a program may treat in a way of its own: one that is known, one beside it, a multiple, a distance.
    fn near<N: Steps>(&mut self, step: N) -> Option<N> {
        let n: N = self.number()?;
        match self.rng.below(8) {
            0 => n.less(self.number()?),
            1 => n.times(self.rng.between(2, 50)),
            2..5 => Some(n),
            5 => n.less(step),
            _ => n.more(step),
        }
    }

    fn int(&mut self) -> i128 {
        match draw::int(self.rng) {
            draw::Drawn::Value(n) => n,
            draw::Drawn::Near => match self.near(Whole(1)) {
                Some(Whole(n)) => n,
                None => draw::magnitude(self.rng),
            },
        }
    }

    fn time(&mut self) -> i128 {
        match draw::time(self.rng) {
            draw::Drawn::Value(n) => n,
            draw::Drawn::Near => match self.near(Nanos(1)) {
                Some(Nanos(n)) => n,
                None => draw::few(self.rng),
            },
        }
    }

    fn date(&mut self) -> Date {
        let day = match draw::date(self.rng) {
            draw::Drawn::Value(day) => Some(day),
            draw::Drawn::Near => self.near_date(),
        };
        day.and_then(Date::from_days).unwrap_or_else(|| self.day_of_these_years())
    }

    fn day_of_these_years(&mut self) -> Date {
        Date::from_days(draw::day(self.rng)).unwrap_or(Date::FIRST)
    }

    /// As [`Draw::near`], in days from 1970-01-01: what lies between two dates is days, not a date.
    fn near_date(&mut self) -> Option<i128> {
        let day = self.number::<Date>()?.days();
        Some(match self.rng.below(8) {
            0 => day - self.rng.between(2, 400),
            1 => day + self.rng.between(2, 400),
            2..5 => day,
            5 => day - 1,
            _ => day + 1,
        })
    }

    /// A decimal with `digits` after the point.
    fn decimal(&mut self, digits: u32) -> Option<Ratio> {
        let units = match draw::units(self.rng, digits) {
            draw::Drawn::Value(n) => n,
            draw::Drawn::Near => match self.near_units(digits) {
                Some(n) => n,
                None => draw::few_units(self.rng, digits),
            },
        };
        of_units(units, digits)
    }

    /// Near a known amount, cut to `digits`: in units of the last one.
    fn near_units(&mut self, digits: u32) -> Option<i128> {
        let step = of_units(1, digits)?;
        self.near(step)?.round(digits, Rounding::Floor).ok()
    }

    /// A decimal nobody has rounded.
    fn fraction(&mut self) -> Option<Ratio> {
        let (n, of) = match draw::fraction(self.rng) {
            draw::Drawn::Value(x) => x,
            draw::Drawn::Near => match self.near(Ratio::new(1, 100).ok()?) {
                Some(x) => return Some(x),
                None => draw::few_parts(self.rng),
            },
        };
        Ratio::new(n, of).ok()
    }

    fn float(&mut self) -> F64 {
        match draw::float(self.rng) {
            draw::Drawn::Value(x) => F64::new(x),
            draw::Drawn::Near => match self.near_float() {
                Some(x) => x,
                None => F64::new(draw::part(self.rng)),
            },
        }
    }

    /// As [`Draw::near`]; what stands beside a float is the next one there is.
    fn near_float(&mut self) -> Option<F64> {
        let x: F64 = self.number()?;
        Some(F64::new(match self.rng.below(8) {
            0 => x.get() - self.number::<F64>()?.get(),
            1 => x.get() * self.rng.between(2, 50) as f64,
            2..5 => x.get(),
            5 => x.get().next_down(),
            6 => x.get().next_up(),
            _ => x.get() + 1.0,
        }))
    }

    fn float_range(&mut self, r: &RangeTy) -> F64 {
        let [lo, hi] = [r.lo, r.hi].map(|x| F64::ratio(x.num(), x.den()).get());
        let hi = if r.inclusive { hi } else { hi.next_down() };
        let x = match draw::float_range(self.rng, lo, hi) {
            draw::Drawn::Value(x) => Some(x),
            draw::Drawn::Near => self.near_float().map(F64::get),
        };
        F64::new(x.filter(|x| (lo..=hi).contains(x)).unwrap_or_else(|| draw::inside(self.rng, lo, hi)))
    }

    /// A number of `lo..=hi`; `near` draws one near what is known.
    fn range(&mut self, lo: i128, hi: i128, near: impl FnOnce(&mut Self) -> Option<i128>) -> i128 {
        let n = match draw::range(self.rng, lo, hi) {
            draw::Drawn::Value(n) => Some(n),
            draw::Drawn::Near => near(self),
        };
        n.filter(|n| (lo..=hi).contains(n)).unwrap_or_else(|| self.rng.between(lo, hi))
    }

    fn text(&mut self) -> String {
        match draw::text(self.rng, &self.known.mentions.ints, &self.known.mentions.texts) {
            draw::Drawn::Value(t) => t,
            draw::Drawn::Near => {
                let there = self.there.texts(self.sight);
                let near = if there.is_empty() {
                    self.rng.pick(&self.drawn[self.sight.at()].texts).map(|t| &**t)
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

    /// One of the texts that a pattern leaves: one the program mentions, one of the world, one drawn a moment ago, or a
    /// walk.
    fn fitting(&mut self, walk: &Walk) -> String {
        let fits = |t: &&str| walk.takes(t);
        let known: Vec<&str> = match self.rng.below(16) {
            0..3 => self.known.mentions.texts.iter().map(String::as_str).filter(fits).collect(),
            3 => self.there.texts(self.sight).iter().copied().filter(fits).collect(),
            4 => self.drawn[self.sight.at()].texts.iter().map(|t| &**t).filter(fits).collect(),
            _ => Vec::new(),
        };
        match self.rng.pick(&known) {
            Some(t) => t.to_string(),
            None => walk.text(self.rng, &self.known.mentions.ints),
        }
    }

    fn bytes(&mut self) -> Vec<u8> {
        let size = self.size();
        draw::bytes(self.rng, size)
    }

    /// How many a collection holds here.
    fn size(&mut self) -> u64 {
        let levels = usize::try_from(NESTED - self.left).unwrap_or(0);
        draw::size(self.rng, &self.known.mentions.ints, self.inside + levels)
    }

    /// The items of one collection.
    fn items<T>(&mut self, one: impl FnMut(&mut Self) -> Result<T, GenError>) -> Result<Vec<T>, GenError> {
        let n = self.size();
        self.items_of(n, one)
    }

    fn items_of<T>(
        &mut self,
        n: u64,
        mut one: impl FnMut(&mut Self) -> Result<T, GenError>,
    ) -> Result<Vec<T>, GenError> {
        self.inside += 1;
        let items = (0..n).map(|_| one(self)).collect();
        self.inside -= 1;
        items
    }

    /// What `draw` draws inside a value of `t`: one level further in where `t` is recursive.
    fn within<T>(&mut self, t: TypeId, draw: impl FnOnce(&mut Self) -> T) -> T {
        let around = self.left;
        if self.fits.shapes.is_recursive(t) {
            self.left = around.saturating_sub(1);
        }
        let drawn = draw(self);
        self.left = around;
        drawn
    }

    /// What `draw` draws for a place with `labels` more than what is around it.
    fn under<T>(&mut self, labels: LabelSet, draw: impl FnOnce(&mut Self) -> T) -> T {
        let around = self.sight.under;
        self.sight.under = around.join(labels);
        let drawn = draw(self);
        self.sight.under = around;
        drawn
    }

    /// Whether a collection of `ty` must be empty here, for the value to end.
    fn at_the_end(&self, ty: &Ty) -> bool {
        self.left == 0 && self.fits.shapes.holds_recursive(ty)
    }

    /// Whether a value of `ty` that is there already may stand here. Inside a value of a recursive type one that can hold
    /// another may not: each would nest what the last one nests, and no count would end it.
    fn may_take(&self, ty: &Ty) -> bool {
        self.left == NESTED || !self.fits.shapes.holds_recursive(ty)
    }

    /// The variants of the sum `t` that may be drawn here: all, or the ones with the smallest values.
    fn variants(&self, t: TypeId, n: usize) -> Vec<u32> {
        let least = self.fits.shapes.height(t);
        let ends = self.left == 0 && self.fits.shapes.is_recursive(t);
        (0..u32::try_from(n).unwrap_or(0)).filter(|tag| !ends || self.fits.shapes.variant(t, *tag) == least).collect()
    }
}

/// A value of a parameter or of a state that has these labels: of `ty`, claims included.
pub(crate) fn value(it: &mut Interp<'_>, draw: &mut Draw<'_>, ty: &Ty, labels: LabelSet) -> Result<Value, GenError> {
    (draw.left, draw.inside, draw.sight.under) = (NESTED, 0, labels);
    let v = part(it, draw, ty)?;
    let times = if draw.growth == 0 { 0 } else { draw.rng.below(u64::from(draw.growth) + 1) };
    // The largest of them that is still a `ty`.
    for times in (1..=u32::try_from(times).unwrap_or(0)).rev() {
        let larger = grown(&v, times);
        if larger != v && it.conform_whole(&larger, ty)?.is_none() {
            return Ok(larger);
        }
    }
    Ok(v)
}

/// The value of the field `f` of a type with these arguments.
fn field(it: &mut Interp<'_>, draw: &mut Draw<'_>, f: &Field, args: &[TyArg]) -> Result<Value, GenError> {
    draw.under(draw.sight.marks.field(f), |draw| part(it, draw, &f.ty.subst(args)))
}

/// A value of `ty` inside the one that is drawn.
fn part(it: &mut Interp<'_>, draw: &mut Draw<'_>, ty: &Ty) -> Result<Value, GenError> {
    let repeats = repeats(it.prog, ty);
    for _ in 0..TRIES {
        let there = if repeats && draw.may_take(ty) { draw.again(ty) } else { None };
        // One that is there stands at a `ty` already, and with another field it is still of a type that claims nothing.
        let known = there.is_some() || is_only_its_parts(ty);
        let v = match there {
            Some(v) => other_field(it, draw, ty, v)?,
            None => base(it, draw, ty)?,
        };
        if known || it.conform(&v, ty, LabelSet::NONE)?.is_none() {
            if repeats {
                draw.keep(ty, &v);
            }
            return Ok(v);
        }
    }
    Err(GenError::Exhausted(show_ty(it.prog, ty)))
}

/// Whether a value made of parts that are what they were drawn for is a `ty`: a name for another type, or a type that
/// asks nothing but that of its parts.
fn is_only_its_parts(ty: &Ty) -> bool {
    matches!(ty, Ty::Named(..) | Ty::Option(_) | Ty::List(_) | Ty::Set(_) | Ty::Map(..) | Ty::Tuple(_))
}

/// Whether a value of `ty` may be drawn again: a number, a text, an id, a record, a sum with data, under any name and
/// claim. Of the others every value comes soon, or what they hold is drawn again.
fn repeats(p: &Program, ty: &Ty) -> bool {
    match ty {
        Ty::Text | Ty::Bytes | Ty::Token | Ty::Url | Ty::Id(_) | Ty::Where(..) | Ty::Len(..) => true,
        _ if is_number(ty) => true,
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
    if parts.is_empty() || is_measured(it.prog, *t) || draw.rng.chance(1, 2) {
        return Ok(v);
    }
    let i = usize::try_from(draw.rng.below(parts.len() as u64)).unwrap_or(0);
    let mut parts = parts.clone();
    Rc::make_mut(&mut parts)[i] = draw.within(*t, |draw| field(it, draw, &fields[i], args))?;
    Ok(Value::Record(*t, parts))
}

/// Whether the parts of a `t` say how large others are: one of them alone cannot change.
fn is_measured(p: &Program, t: TypeId) -> bool {
    p.layout_of(t).is_some_and(|l| l.claim.is_some())
}

fn quantity(x: F64, unit: &Dim) -> Value {
    Value::Qty(Rc::new(Value::Float(x)), Rc::new(unit.clone()))
}

/// A decimal of `scale` and `unit`, inside `range` where there is one.
fn decimal(draw: &mut Draw<'_>, scale: Scale, unit: &Dim, range: Option<&RangeTy>) -> Option<Value> {
    let digits = scale.digits(unit);
    let value = match (digits, range) {
        (None, _) => draw.fraction()?,
        (Some(digits), None) => draw.decimal(digits)?,
        (Some(digits), Some(r)) => {
            let (lo, hi) = (r.lo.exactly(digits).ok()?, r.hi.exactly(digits).ok()?);
            let hi = if r.inclusive { hi } else { hi.checked_sub(1)? };
            of_units(draw.range(lo, hi, |draw| draw.near_units(digits)), digits)?
        }
    };
    let number = Value::Dec(Dec { value, scale: digits });
    Some(if unit.is_none() { number } else { Value::Qty(Rc::new(number), Rc::new(unit.clone())) })
}

fn base(it: &mut Interp<'_>, draw: &mut Draw<'_>, ty: &Ty) -> Result<Value, GenError> {
    let prog = it.prog;
    let empty = |it: &Interp<'_>| it.empty_of(ty).unwrap_or(Value::Unit);
    let undrawn = || GenError::Undrawn(show_ty(prog, ty));
    if let Ty::Where(..) | Ty::Len(..) = ty
        && let Some(walk) = draw.fits.walk(ty)
    {
        return Ok(Value::text(&draw.fitting(&walk)));
    }
    Ok(match ty {
        Ty::Unit => Value::Unit,
        Ty::Bool => Value::Bool(draw.rng.chance(1, 2)),
        Ty::Int => Value::Int(draw.int()),
        Ty::Text => Value::text(&draw.text()),
        Ty::Bytes => Value::Bytes(draw.bytes().into()),
        // Few, so that two are often one.
        Ty::Id(_) => Value::Id(draw.rng.between(1, 9)),
        Ty::Regex => {
            let one = draw.rng.pick(&prog.patterns).cloned();
            Value::Regex(one.ok_or_else(|| GenError::Exhausted(show_ty(prog, ty)))?)
        }
        Ty::Url => Value::Url(draw::url(draw.rng, &draw.known.mentions.urls).as_str().into()),
        Ty::Token => Value::Token(draw.text().as_str().into()),
        Ty::Time => Value::Time(draw.time()),
        Ty::Date => Value::Date(draw.date()),
        Ty::Float => Value::Float(draw.float()),
        Ty::Word(w) => {
            let w = *w;
            Value::Word(w, draw.range(w.min(), w.max(), |draw| draw.near(Whole(1)).map(|Whole(n)| n)))
        }
        Ty::Decimal(scale) => decimal(draw, *scale, &Dim::NONE, None).ok_or_else(undrawn)?,
        Ty::Qty(of, unit) => match **of {
            Ty::Decimal(scale) => decimal(draw, scale, unit, None).ok_or_else(undrawn)?,
            Ty::Float => quantity(draw.float(), unit),
            _ => return Err(undrawn()),
        },
        Ty::Range(r) => match (&r.base, r.whole().map(|(lo, hi)| (lo, if r.inclusive { hi } else { hi - 1 }))) {
            (Ty::Int, Ok((lo, hi))) => Value::Int(draw.range(lo, hi, |draw| draw.near(Whole(1)).map(|Whole(n)| n))),
            (Ty::Time, Ok((lo, hi))) => Value::Time(draw.range(lo, hi, |draw| draw.near(Nanos(1)).map(|Nanos(n)| n))),
            (Ty::Float, _) => Value::Float(draw.float_range(r)),
            (Ty::Qty(of, unit), _) => match **of {
                Ty::Decimal(scale) => decimal(draw, scale, unit, Some(r)).ok_or_else(undrawn)?,
                Ty::Float => quantity(draw.float_range(r), unit),
                _ => return Err(undrawn()),
            },
            _ => return Err(undrawn()),
        },
        Ty::Option(_) | Ty::List(_) | Ty::Set(_) | Ty::Map(..) if draw.at_the_end(ty) => empty(it),
        Ty::Option(inner) => {
            if draw.rng.chance(1, 3) {
                empty(it)
            } else {
                Value::Variant(prog.option_type, SOME_TAG, Rc::new([part(it, draw, inner)?]))
            }
        }
        Ty::List(t) => Value::list(draw.items(|draw| part(it, draw, t))?),
        Ty::Array(t, n) => {
            let n = n.known().and_then(|n| usize::try_from(n).ok());
            let n = n.ok_or_else(|| GenError::Undrawn(show_ty(prog, ty)))?;
            Value::Array(Rc::new((0..n).map(|_| part(it, draw, t)).collect::<Result<_, _>>()?))
        }
        Ty::Set(t) => Value::Set(Rc::new(draw.items(|draw| part(it, draw, t))?.into_iter().collect::<BTreeSet<_>>())),
        Ty::Map(k, v) => {
            let entries = draw.items(|draw| Ok((part(it, draw, k)?, part(it, draw, v)?)))?;
            Value::Map(Rc::new(entries.into_iter().collect::<BTreeMap<_, _>>()))
        }
        Ty::Tuple(ts) => Value::Tuple(ts.iter().map(|t| part(it, draw, t)).collect::<Result<_, _>>()?),
        Ty::Where(t, _) | Ty::Atomic(t) | Ty::Replicated(t, _) => part(it, draw, t)?,
        Ty::Len(of, lo, hi) => {
            let known = |size: &Size| size.known().and_then(|n| u64::try_from(n).ok()).ok_or_else(undrawn);
            let (lo, hi) = (known(lo)?, known(hi)?);
            match part(it, draw, of)? {
                Value::Text(t) => Value::text(&draw::sized(draw.rng, &t, lo, hi)),
                Value::Bytes(b) => Value::Bytes(draw::sized_bytes(draw.rng, &b, lo, hi).into()),
                _ => return Err(undrawn()),
            }
        }
        Ty::Named(t, args) => match &prog.ty(*t).def {
            TypeDef::Alias(a) => part(it, draw, &a.subst(args))?,
            TypeDef::Record(fields) if is_measured(prog, *t) => measured(it, draw, *t, fields)?,
            TypeDef::Record(fields) => Value::Record(*t, Rc::from(parts(it, draw, *t, args, fields)?)),
            TypeDef::Sum(vs) => {
                let tags = draw.variants(*t, vs.len());
                let tag = draw.rng.pick(&tags).copied().unwrap_or(0);
                let fields = vs.get(tag as usize).map_or(&[][..], |v| &v.fields);
                Value::Variant(*t, tag, Rc::from(parts(it, draw, *t, args, fields)?))
            }
            TypeDef::Rules(_) => return Err(GenError::Exhausted("a rule set".into())),
        },
        Ty::Trace(_) => return Err(GenError::Exhausted("Trace".into())),
        Ty::Func(..) | Ty::RangeOf(_) => return Err(GenError::Exhausted(show_ty(prog, ty))),
        Ty::Data | Ty::Param(_) => {
            return Err(GenError::Undrawn(show_ty(prog, ty)));
        }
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
    draw.within(t, |draw| fields.iter().map(|f| field(it, draw, f, args)).collect())
}

/// A record of the layout `t`, some of whose parts say how large others are: how many there are is drawn as the size of a
/// collection, as far as there is room; then so many, and what is left.
fn measured(it: &mut Interp<'_>, draw: &mut Draw<'_>, t: TypeId, fields: &[Field]) -> Result<Value, GenError> {
    let prog = it.prog;
    let whole = Ty::Named(t, Vec::new());
    let exhausted = || GenError::Exhausted(show_ty(prog, &whole));
    let layout = prog.layout_of(t).ok_or_else(exhausted)?;
    let (open, least) = (layout.open(prog), layout.least(prog).unwrap_or(0));
    'tries: for _ in 0..TRIES {
        let mut left = layout.size.map(|size| size.saturating_sub(least));
        let mut out: Vec<Value> = Vec::with_capacity(fields.len());
        for (i, f) in (0..).zip(fields) {
            // What one more of the items that this field counts takes.
            let each = open.iter().filter_map(|(_, o)| match o {
                Open::Counted { count, each } if *count == i => Some(*each),
                _ => None,
            });
            let each = each.reduce(u64::saturating_add);
            let own = open.iter().find(|(field, _)| *field == i).map(|(_, o)| *o);
            let labels = draw.sight.marks.field(f);
            let v = match (own, each) {
                (Some(Open::Counted { count, .. }), _) => {
                    let n = if let Some(Value::Word(_, n)) = out.get(count as usize) { *n } else { 0 };
                    let n = u64::try_from(n).unwrap_or(0);
                    match open_of(prog, &f.ty) {
                        Ty::List(of) => {
                            Value::list(draw.under(labels, |draw| draw.items_of(n, |draw| part(it, draw, &of)))?)
                        }
                        _ => exactly(it, draw, labels, n)?,
                    }
                }
                (Some(Open::Rest), _) if let Some(left) = left => exactly(it, draw, labels, left)?,
                (None, Some(each)) => {
                    let Ty::Word(w) = open_of(prog, &f.ty) else { return Err(exhausted()) };
                    let room = left.map_or(u64::MAX, |left| left.checked_div(each).unwrap_or(u64::MAX));
                    let n = draw.size().min(room).min(u64::try_from(w.max()).unwrap_or(u64::MAX));
                    left = left.map(|left| left.saturating_sub(n.saturating_mul(each)));
                    Value::Word(w, i128::from(n))
                }
                _ => field(it, draw, f, &[])?,
            };
            if (own.is_some() || each.is_some()) && it.conform(&v, &f.ty, LabelSet::NONE)?.is_some() {
                continue 'tries;
            }
            out.push(v);
        }
        return Ok(Value::Record(t, Rc::from(out)));
    }
    Err(exhausted())
}

/// So many bytes: one that is there is brought to that size.
fn exactly(it: &mut Interp<'_>, draw: &mut Draw<'_>, labels: LabelSet, n: u64) -> Result<Value, GenError> {
    match draw.under(labels, |draw| part(it, draw, &Ty::Bytes))? {
        Value::Bytes(b) => Ok(Value::Bytes(draw::sized_bytes(draw.rng, &b, n, n).into())),
        _ => Err(GenError::Undrawn(show_ty(it.prog, &Ty::Bytes))),
    }
}

/// `ty` without the claims on all of it.
fn open_of(p: &Program, ty: &Ty) -> Ty {
    open(p, ty).0.into_owned()
}
