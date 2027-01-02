//! Whether a value is of a type, claims included. Claims are checked where a value enters a type from outside: arguments,
//! results, fields at construction, state writes and `@given` values.
//!
//! A record or a variant was held to its fields when it was built, a write to a part of one asks its claims again, and no
//! claim reads a state: what held once holds. So a value the program built is asked down to the first of them only, and
//! what grows by one record a step costs one record a step.

use crate::display::{show, show_as, show_ty};
use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_diag::{Diag, Limit, Severity};
use spec_lang_ir::num::{Dim, F64, Ratio};
use spec_lang_ir::*;
use spec_lang_world::room::{Known, MOST_PARTS, TOO_MANY_PARTS};

/// The type a range has when `v`, an `Int` or a `Time`, may be in it.
fn base_of(v: &Value) -> Ty {
    if let Value::Time(_) = v { Ty::Time } else { Ty::Int }
}

/// Who made a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Made {
    /// The program, or the generator: each record in it is one of its type.
    Here,
    /// Whoever wrote it down, or took parts away from it.
    Outside,
}

/// A value that is asked.
#[derive(Clone, Copy)]
struct Asked {
    made: Made,
    /// The labels of the places it is in: a reason does not say it then.
    labels: LabelSet,
}

/// How large a value is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Extent {
    /// How many values are nested in one another, it among them.
    depth: u32,
    /// Of how many values it is made, each counted as often as it is reached.
    parts: u64,
}

/// The extents of records and variants, so that of a value which grows by one record a step only the new one is counted.
pub(crate) type Extents = Known<(), [Value], Extent>;

/// So few parts are counted sooner than looked up.
const FEW: u64 = 16;

impl Asked {
    fn within(self, labels: &[Label]) -> Asked {
        Asked { labels: self.labels.join(LabelSet::of(labels)), ..self }
    }
}

/// How many values are nested in one another in `v`, it among them, where it is made of no more than `room` ones; `room` is
/// less by them then.
fn depth_of_few(v: &Value, room: &mut u64) -> Option<u32> {
    #[cfg(test)]
    tests::LOOKS.set(tests::LOOKS.get() + 1);
    *room = room.checked_sub(1)?;
    let mut inside = 0;
    each_part(v, &mut |x| {
        inside = inside.max(depth_of_few(x, room)?);
        Some(())
    })?;
    Some(inside + 1)
}

/// `see` of each value that stands right in `v`, until it gives `None`.
pub(crate) fn each_part(v: &Value, see: &mut impl FnMut(&Value) -> Option<()>) -> Option<()> {
    match v {
        Value::List(xs) | Value::Array(xs) => xs.iter().try_for_each(see),
        Value::Tuple(xs) | Value::Record(_, xs) | Value::Variant(_, _, xs) => xs.iter().try_for_each(see),
        Value::Set(xs) => xs.iter().try_for_each(see),
        Value::Map(m) => m.iter().try_for_each(|(k, x)| see(k).and_then(|()| see(x))),
        Value::Group(xs) => xs.iter().try_for_each(|(_, x)| see(x)),
        _ => Some(()),
    }
}

impl Interp<'_> {
    /// Whoever compares, prints or drops `v`, a `t`, nests as deep as it does and takes as long as it has parts.
    pub(crate) fn ends(&mut self, t: TypeId, v: &Value) -> Halted<()> {
        match self.extent(v, self.depth_left) {
            None => Err(self.too_deep(None)),
            Some(of) if of.parts > MOST_PARTS && self.shapes.is_recursive(t) => {
                Err(Diag::new(Severity::Error, "E-RUNTIME", TOO_MANY_PARTS).with_limit(Limit::Size).into())
            }
            Some(_) => Ok(()),
        }
    }

    /// The extent of `v`; `None`: more than `left` values are nested in one another.
    fn extent(&mut self, v: &Value, left: u32) -> Option<Extent> {
        let mut room = FEW;
        if let Some(depth) = depth_of_few(v, &mut room) {
            return (depth <= left).then_some(Extent { depth, parts: FEW - room });
        }
        let fields = match v {
            Value::Record(_, fields) | Value::Variant(_, _, fields) => Some(fields),
            _ => None,
        };
        if let Some(known) = fields.and_then(|fields| self.extents.get(fields, ())) {
            return (known.depth <= left).then_some(known);
        }
        let left = left.checked_sub(1)?;
        let mut whole = Extent { depth: 1, parts: 1 };
        each_part(v, &mut |x| {
            let part = self.extent(x, left)?;
            whole.depth = whole.depth.max(part.depth + 1);
            whole.parts = whole.parts.saturating_add(part.parts);
            Some(())
        })?;
        if let Some(fields) = fields {
            self.extents.keep(fields, (), whole);
        }
        Some(whole)
    }

    /// `Ok(None)` when `v`, which the program built, is a `ty`; `Ok(Some(reason))` when it is not. `v` is in a place with
    /// these labels.
    pub fn conform(&mut self, v: &Value, ty: &Ty, labels: LabelSet) -> Halted<Option<String>> {
        self.held(v, ty, Asked { made: Made::Here, labels })
    }

    /// The same of a value from outside of the program, for who only asks whether it is: every record in it is asked too.
    pub fn conform_whole(&mut self, v: &Value, ty: &Ty) -> Halted<Option<String>> {
        self.held(v, ty, Asked { made: Made::Outside, labels: LabelSet::NONE })
    }

    fn held(&mut self, v: &Value, ty: &Ty, asked: Asked) -> Halted<Option<String>> {
        if asked.made == Made::Here && self.is_plainly(v, ty) {
            return Ok(None);
        }
        self.nest(None, |it| it.held_kind(v, ty, asked))
    }

    /// What most values are asked that the program built, and most are: a look at the kind, or at the bounds of a range of
    /// whole numbers. `false` says nothing.
    pub(crate) fn is_plainly(&self, v: &Value, ty: &Ty) -> bool {
        let plainly = match (ty, v) {
            (Ty::Bool, Value::Bool(_))
            | (Ty::Int, Value::Int(_))
            | (Ty::Text, Value::Text(_))
            | (Ty::Time, Value::Time(_))
            | (Ty::Unit, Value::Unit) => true,
            (Ty::Range(r), Value::Int(n)) if r.base == Ty::Int => {
                r.whole().is_ok_and(|(lo, hi)| lo <= *n && if r.inclusive { *n <= hi } else { *n < hi })
            }
            (Ty::Named(t, args), Value::Record(u, _) | Value::Variant(u, ..)) => {
                u == t && args.is_empty() && !self.shapes.nests(*t)
            }
            _ => false,
        };
        plainly && self.looks_as_deep_as(1)
    }

    fn held_kind(&mut self, v: &Value, ty: &Ty, asked: Asked) -> Halted<Option<String>> {
        if let (Ty::Named(t, _), Value::Record(u, _) | Value::Variant(u, ..)) = (ty, v)
            && t == u
            && self.shapes.nests(*t)
        {
            self.ends(*t, v)?;
        }
        let no = |what: &str| Ok(Some(format!("{} is not {what}", show_as(self.prog, asked.labels, v))));
        match (ty, v) {
            (Ty::Unit, Value::Unit)
            | (Ty::Bool, Value::Bool(_))
            | (Ty::Int, Value::Int(_))
            | (Ty::Text, Value::Text(_))
            | (Ty::Bytes, Value::Bytes(_))
            | (Ty::Time, Value::Time(_))
            | (Ty::Regex, Value::Regex(_))
            | (Ty::Url, Value::Url(_))
            | (Ty::Date, Value::Date(_))
            | (Ty::Token, Value::Token(_))
            | (Ty::Float, Value::Float(_))
            | (Ty::Id(_), Value::Id(_)) => Ok(None),
            (Ty::Word(w), Value::Word(v, _)) if w == v => Ok(None),
            (Ty::Word(w), _) => no(&format!("a {}", w.name())),
            (Ty::Unit, _) => no("()"),
            (Ty::Bool, _) => no("a Bool"),
            (Ty::Int, _) => no("an Int"),
            (Ty::Text, _) => no("Text"),
            (Ty::Bytes, _) => no("Bytes"),
            (Ty::Token, _) => no("a Token"),
            (Ty::Time, _) => no("a Time"),
            (Ty::Float, _) => no("a Float"),
            (Ty::Decimal(scale), Value::Dec(x)) if x.scale == scale.digits(&Dim::NONE) => Ok(None),
            (Ty::Qty(base, unit), Value::Qty(x, other)) if **other == *unit => match (&**base, &**x) {
                (Ty::Decimal(scale), Value::Dec(x)) if x.scale == scale.digits(unit) => Ok(None),
                (Ty::Float, Value::Float(_)) | (Ty::Int, Value::Int(_)) => Ok(None),
                _ => no(&format!("a {}", show_ty(self.prog, ty))),
            },
            (Ty::Decimal(_) | Ty::Qty(..), _) => no(&format!("a {}", show_ty(self.prog, ty))),
            (Ty::Range(r), Value::Int(n) | Value::Time(n)) if r.base == base_of(v) => {
                let n = Ratio::from(*n);
                let ok = n >= r.lo && if r.inclusive { n <= r.hi } else { n < r.hi };
                if ok { Ok(None) } else { no(&format!("in {}", show_ty(self.prog, ty))) }
            }
            (Ty::Range(r), _) if r.base == Ty::Int => no("an Int"),
            (Ty::Range(r), _) => {
                if let Some(other) = self.held(v, &r.base, asked)? {
                    return Ok(Some(other));
                }
                let number = if let Value::Qty(x, _) = v { &**x } else { v };
                let inside = match number {
                    // The bounds as a program that writes them has them: the nearest Floats.
                    Value::Float(x) => {
                        let [lo, hi] = [r.lo, r.hi].map(|bound| F64::ratio(bound.num(), bound.den()));
                        *x >= lo && if r.inclusive { *x <= hi } else { *x < hi }
                    }
                    Value::Dec(x) => x.value >= r.lo && if r.inclusive { x.value <= r.hi } else { x.value < r.hi },
                    _ => return Err(self.untyped(ty)),
                };
                if inside { Ok(None) } else { no(&format!("in {}", show_ty(self.prog, ty))) }
            }
            (Ty::Option(inner), Value::Variant(t, tag, fields)) if *t == self.prog.option_type => {
                if *tag == SOME_TAG {
                    match fields.first() {
                        Some(x) => self.held(x, inner, asked),
                        None => Ok(Some("Some without a value".into())),
                    }
                } else {
                    Ok(None)
                }
            }
            (Ty::Option(_), _) => no("an Option"),
            (Ty::List(t), Value::List(xs)) => self.all_held(xs.iter(), t, asked),
            (Ty::Set(t), Value::Set(xs)) => self.all_held(xs.iter(), t, asked),
            (Ty::Map(k, t), Value::Map(m)) => {
                if let Some(r) = self.all_held(m.keys(), k, asked)? {
                    return Ok(Some(r));
                }
                self.all_held(m.values(), t, asked)
            }
            (Ty::Array(t, n), Value::Array(xs)) => match n.known() {
                Some(n) if n == xs.len() as i128 => self.all_held(xs.iter(), t, asked),
                Some(n) => no(&format!("an array of {n}")),
                None => Err(self.untyped(ty)),
            },
            (Ty::Array(..), _) => no("an array"),
            (Ty::List(_), _) => no("a List"),
            (Ty::Set(_), _) => no("a Set"),
            (Ty::Map(..), _) => no("a Map"),
            (Ty::Tuple(ts), Value::Tuple(xs)) if ts.len() == xs.len() => {
                for (t, x) in ts.iter().zip(xs.iter()) {
                    if let Some(r) = self.held(x, t, asked)? {
                        return Ok(Some(r));
                    }
                }
                Ok(None)
            }
            (Ty::Tuple(ts), _) => no(&format!("a tuple of {}", ts.len())),
            (Ty::Where(base, claim), _) => {
                if let Some(r) = self.held(v, base, asked)? {
                    return Ok(Some(r));
                }
                self.claim(v, claim, asked.labels)
            }
            (Ty::Named(t, args), Value::Record(u, _) | Value::Variant(u, ..))
                if u == t && args.is_empty() && asked.made == Made::Here =>
            {
                Ok(None)
            }
            (Ty::Named(t, args), _) => match &self.prog.ty(*t).def {
                TypeDef::Alias(a) => self.held(v, &a.subst(args), asked.within(&self.prog.ty(*t).info.labels)),
                TypeDef::Record(fields) => match v {
                    Value::Record(u, vals) if u == t => match self.fields_held(fields, args, vals, asked)? {
                        None => self.filled(*t, v),
                        reason => Ok(reason),
                    },
                    _ => no(&format!("a {}", self.prog.ty(*t).info.name)),
                },
                TypeDef::Sum(variants) => match v {
                    Value::Variant(u, tag, vals) if u == t => match variants.get(*tag as usize) {
                        // Option and Result carry the type of their payload in the use site, not here.
                        Some(var) if *t != self.prog.option_type && *t != self.prog.result_type => {
                            self.fields_held(&var.fields, args, vals, asked)
                        }
                        Some(_) => Ok(None),
                        None => no("a declared variant"),
                    },
                    _ => no(&format!("a {}", self.prog.ty(*t).info.name)),
                },
                TypeDef::Rules(set) => match v {
                    Value::Event(e) if e.rule().is_some_and(|r| set.rules.contains(&r)) => Ok(None),
                    _ => no("a call of one of its rules"),
                },
            },
            (Ty::Trace(_), Value::Trace(_)) => Ok(None),
            (Ty::Trace(_), _) => no("a Trace"),
            (Ty::Func(..), Value::Func(_)) | (Ty::RangeOf(_), Value::Range(..)) => Ok(None),
            (Ty::Func(..), _) => no("a function"),
            (Ty::RangeOf(_), _) => no("a range"),
            (Ty::Atomic(inner) | Ty::Replicated(inner, _), _) => self.held(v, inner, asked),
            (Ty::Len(of, lo, hi), _) => {
                let size = match (&**of, v) {
                    (Ty::Text, Value::Text(t)) => t.chars().count() as i128,
                    (Ty::Bytes, Value::Bytes(b)) => b.len() as i128,
                    _ => return self.held(v, of, asked),
                };
                let fits = lo.known().is_some_and(|lo| lo <= size) && hi.known().is_some_and(|hi| size <= hi);
                if fits { Ok(None) } else { no(&format!("a {}: its size is {size}", show_ty(self.prog, ty))) }
            }
            (Ty::Regex | Ty::Url | Ty::Date | Ty::Data | Ty::Id(_), _) => self.conform_value(v, ty),
            // The body of a generic declaration run by itself: any value is one.
            (Ty::Param(_), _) => Ok(None),
        }
    }

    /// A number with a unit or a width, a sized text, an array: what is checked by the value and not by its shape.
    fn conform_value(&mut self, _v: &Value, ty: &Ty) -> Halted<Option<String>> {
        Err(self.untyped(ty))
    }

    /// The engine has no values of `ty`.
    fn untyped(&self, ty: &Ty) -> Halt {
        Halt::unplaced(format!("the type `{}`", show_ty(self.prog, ty)))
    }

    /// Whether a claim holds of `v`: `Ok(None)` when it does.
    pub(crate) fn claim(&mut self, v: &Value, of: &ClaimUse, labels: LabelSet) -> Halted<Option<String>> {
        let claim = self.prog.claim(of.id);
        let mut env = Env::of(&of.args);
        env.push(self.itself, v.clone());
        match self.eval(&mut env, &claim.expr) {
            Ok(Value::Bool(true)) => Ok(None),
            Ok(Value::Bool(false)) => Ok(Some(format!(
                "`{}` is false for {}",
                self.prog.snippet(claim.expr.span),
                show_as(self.prog, labels, v)
            ))),
            Ok(other) => Ok(Some(format!("the claim gave {} instead of a Bool", show(self.prog, &other)))),
            Err(Halt::Fail(f)) => Ok(Some(format!("the claim failed with {}", f.name))),
            Err(h) => Err(h),
        }
    }

    /// Whether the parts of `v`, a record of `t`, come to what the layout says; any other record does.
    pub(crate) fn filled(&mut self, t: TypeId, v: &Value) -> Halted<Option<String>> {
        match self.prog.layout_of(t).and_then(|l| l.claim.as_ref()) {
            Some(claim) => match self.claim(v, claim, LabelSet::NONE)? {
                Some(_) => Ok(Some(self.misfit(t, v))),
                None => Ok(None),
            },
            None => Ok(None),
        }
    }

    /// Every field of a record or variant, claims included.
    fn fields_held(
        &mut self,
        fields: &[Field],
        args: &[TyArg],
        vals: &[Value],
        asked: Asked,
    ) -> Halted<Option<String>> {
        for (f, x) in fields.iter().zip(vals) {
            if let Some(r) = self.held(x, &f.ty.subst(args), asked.within(&f.labels))? {
                return Ok(Some(format!("field `{}`: {r}", f.name)));
            }
        }
        Ok(None)
    }

    fn all_held<'a>(&mut self, xs: impl Iterator<Item = &'a Value>, t: &Ty, asked: Asked) -> Halted<Option<String>> {
        for x in xs {
            if let Some(r) = self.held(x, t, asked)? {
                return Ok(Some(r));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spec_lang_types::Checked;
    use spec_lang_world::stack::with_stack;
    use std::cell::Cell;

    thread_local! {
        /// How many values were looked at to find out how large one is.
        pub(super) static LOOKS: Cell<u64> = const { Cell::new(0) };
    }

    /// A box that goes into a new one, again and again: each new one is counted, and none that is in it.
    #[test]
    fn a_value_that_grows_by_one_record_is_not_counted_from_the_start() {
        let text = "type Box = Empty | Holds(box: Box);
            state box: Box = Empty;
            rule wrap(times: Int) = { for _ in 1..=times { box = Holds(box: box); } }";
        let p = Checked::typed(load_sources(vec![("m".into(), "m.slg".into(), text.into())]).unwrap()).unwrap();
        let looks = |times: i128| {
            with_stack(|| {
                LOOKS.set(0);
                let mut it = Interp::new(&p).unwrap();
                it.call_rule(RuleId(0), &[], vec![Some(Value::Int(times))]).unwrap();
                LOOKS.get()
            })
        };
        let [few, many] = [looks(500), looks(5000)];
        assert!(many > 5000 && many <= 11 * few, "{few} looks for 500 boxes, {many} for 5000");
    }
}
