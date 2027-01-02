//! The core library (`docs/idea/28-standard-library.md`): properties are
//! read without parentheses (`xs.size`), methods called with them
//! (`xs.reversed()`). A name used the other way round is an error that says so.

mod bytes;
mod each;
mod id;
mod int;
mod list;
mod map;
mod measure;
mod range;
mod seq;
mod set;
mod text;
mod world;

use crate::display::show;
use crate::error::{Halt, Halted};
use crate::eval::ops::overflow;
use crate::interp::Interp;
use crate::value::{Dec, Value};
pub(crate) use bytes::word_of;
pub(crate) use each::{Way, writes_locals};
pub(crate) use seq::Seq;
use spec_lang_diag::Diag;
use spec_lang_ir::num::{F64, Ratio};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use std::rc::Rc;

/// The arguments of a member, by its parameters in `libs/core/members.slg`. `None`: it takes its default.
pub(crate) type Args = Vec<Option<Value>>;

/// Names read without parentheses.
const PROPERTIES: &[&str] = &[
    "size", "bytes", "first", "last", "keys", "values", "entries", "list", "steps", "states", "event", "reply",
    "before", "after", "year", "month", "day", "weekday", "scheme", "host", "port", "path", "query", "fragment",
];

impl Interp<'_> {
    pub(crate) fn prop(&mut self, v: Value, name: Name, span: Span) -> Halted<Value> {
        let found = match &v {
            Value::Record(t, fields) => match &self.prog.ty(*t).def {
                TypeDef::Record(fs) => fs.iter().position(|f| f.name == name).and_then(|i| fields.get(i).cloned()),
                _ => None,
            },
            Value::Variant(t, tag, fields) => match &self.prog.ty(*t).def {
                TypeDef::Sum(vs) => vs
                    .get(*tag as usize)
                    .and_then(|x| x.fields.iter().position(|f| f.name == name))
                    .and_then(|i| fields.get(i).cloned()),
                _ => None,
            },
            Value::World(w) => self.world_prop(w, &name, span)?,
            Value::Event(e) => self.event_prop(e, &name, span)?,
            Value::Step(s) => world::step_prop(s, &name),
            Value::Trace(t) => world::trace_prop(t, &name),
            Value::Text(t) => text::text_prop(t, &name),
            Value::Array(xs) if name == "list" => Some(Value::List(xs.clone())),
            Value::List(xs) | Value::Array(xs) => list::list_prop(xs, &name)?,
            Value::Set(xs) => set::set_prop(xs, &name),
            Value::Map(m) => self.map_prop(m, &name),
            Value::Range(_) => self.range_prop(&v, &name, span)?,
            Value::Int(n) if name == "decimal" => Some(Value::Dec(Dec { value: Ratio::from(*n), scale: None })),
            Value::Int(n) if name == "float" => Some(Value::Float(F64::ratio(*n, 1))),
            v if v.is_measure() => self.measure_prop(v, &name, span)?,
            Value::Bytes(b) => bytes::bytes_prop(b, &name),
            Value::Date(d) => date_prop(*d, &name),
            Value::Id(n) if name == "text" => Some(Value::text(&n.to_string())),
            Value::Url(t) => self.url_prop(t, &name),
            Value::Group(items) => items.iter().find(|(n, _)| *n == name).map(|(_, x)| x.clone()),
            _ => None,
        };
        found.ok_or_else(|| self.no_member(&v, &name, false, span))
    }

    fn no_member(&self, v: &Value, name: &str, called: bool, span: Span) -> Halt {
        let mut d = Diag::error("E-TYPE-MISMATCH", span, format!("{} has no `{name}`", show(self.prog, v)));
        if called && PROPERTIES.contains(&name) {
            d = d.with_note(format!("`{name}` is read without parentheses: `x.{name}`"));
        } else if !called && !PROPERTIES.contains(&name) {
            d = d.with_note(format!("if `{name}` is a library method, call it: `x.{name}()`"));
        }
        d.into()
    }

    /// `call`, evaluated as far as `v` and `args`, which are as written, each with its name.
    pub(crate) fn method(
        &mut self,
        v: Value,
        name: &str,
        args: Vec<(Option<&str>, Value)>,
        call: &Expr,
    ) -> Halted<Value> {
        let span = call.span;
        // An array is read as a list; what changes one the typer lets through for a list alone.
        let v = if let Value::Array(xs) = v { Value::List(xs) } else { v };
        let args = self.by_parameter(&v, name, args, span)?;
        let r = match &v {
            Value::Text(t) => self.text_method(t.clone(), name, &args, span)?,
            Value::List(xs) => self.seq_method(Seq::List, xs, name, args, call)?,
            Value::Set(xs) if name == "contains" => match args.as_slice() {
                [Some(x)] => Some(Value::Bool(xs.contains(x))),
                _ => return Err(wrong_args(span, name, "one value")),
            },
            Value::Set(xs) => self.seq_method(Seq::Set, &xs.iter().cloned().collect(), name, args, call)?,
            Value::Range(_) if name == "fold" => Some(self.fold(self.items(v.clone(), span)?, &args, span)?),
            Value::Range(_) => {
                let items = self.all_items(v.clone(), span)?;
                self.seq_method(Seq::Range, &items, name, args, call)?
            }
            Value::Map(m) => self.map_method(m, name, args, call)?,
            Value::Int(n) if name == "div" => self.int_div(*n, &args, span)?,
            Value::Int(n) => int::int_method(*n, name, &args),
            v if v.is_measure() => self.measure_method(v, name, args, call)?,
            Value::Bytes(b) => bytes::bytes_method(b, name, &args)?,
            _ => None,
        };
        r.ok_or_else(|| match name {
            "abs" if matches!(v, Value::Int(_)) || v.is_measure() => overflow(span),
            "clamp" if matches!(v, Value::Int(_)) || v.is_measure() => {
                wrong_args(span, name, "two ends, the first not above the other")
            }
            _ => self.no_member(&v, name, true, span),
        })
    }

    fn by_parameter(&self, v: &Value, name: &str, args: Vec<(Option<&str>, Value)>, span: Span) -> Halted<Args> {
        if args.iter().all(|(name, _)| name.is_none()) {
            return Ok(args.into_iter().map(|(_, v)| Some(v)).collect());
        }
        let head = match v {
            Value::Text(_) => CoreHead::Text,
            Value::List(_) => CoreHead::List,
            Value::Set(_) => CoreHead::Set,
            Value::Map(_) => CoreHead::Map,
            Value::Range(_) => CoreHead::Range,
            Value::Int(_) => CoreHead::Int,
            Value::Bytes(_) => CoreHead::Bytes,
            Value::Word(..) => CoreHead::Word,
            Value::Time(_) => CoreHead::Time,
            Value::Float(_) => CoreHead::Float,
            Value::Dec(_) => CoreHead::Decimal,
            Value::Qty(x, _) if matches!(**x, Value::Dec(_)) => CoreHead::Decimal,
            Value::Qty(x, _) if matches!(**x, Value::Float(_)) => CoreHead::Float,
            _ => return Err(Halt::unsupported(span, format!("an argument by its name to `{name}`"))),
        };
        let params = self.prog.core.members.get(head, name).and_then(|sig| sig.params.as_deref()).unwrap_or_default();
        let names: Vec<&str> = params.iter().map(|x| x.name.as_str()).collect();
        let slots = slots_of(&names, args.iter().map(|(name, _)| (*name, span)))?;
        let mut out = vec![None; names.len()];
        for ((_, v), slot) in args.into_iter().zip(slots) {
            out[slot] = Some(v);
        }
        Ok(out)
    }

    fn url_prop(&self, t: &str, name: &str) -> Option<Value> {
        let url = Address::read(t).ok()?;
        let text = |t: Option<String>| self.option(t.map(|t| Value::text(&t)));
        Some(match name {
            "scheme" => Value::text(&url.scheme),
            "host" => Value::text(&url.host?),
            "port" => self.option(url.port.map(|n| Value::Int(n.into()))),
            "path" => Value::text(&url.path.to_string()),
            "query" => text(url.query),
            "fragment" => text(url.fragment),
            _ => return None,
        })
    }

    pub(crate) fn option(&self, v: Option<Value>) -> Value {
        match v {
            Some(x) => Value::Variant(self.prog.option_type, SOME_TAG, Rc::new([x])),
            None => Value::Variant(self.prog.option_type, NONE_TAG, self.nothing.clone()),
        }
    }
}

fn date_prop(d: Date, name: &str) -> Option<Value> {
    let (year, month, day) = d.parts();
    let part = match name {
        "year" => year,
        "month" => month,
        "day" => day,
        "weekday" => d.weekday(),
        _ => return None,
    };
    Some(Value::Int(part.into()))
}

/// The types are right, so it is what a value is that `name` does not take.
pub(crate) fn wrong_args(span: Span, name: &str, want: &str) -> Halt {
    Diag::error("E-CLAIM", span, format!("`{name}` takes {want}")).into()
}
