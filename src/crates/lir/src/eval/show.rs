//! `show`: a value as spec-lang source, which `"{x}"` prints for anything
//! but `Text` (Text prints raw). Every printer's runtime prints the same:
//! `true`, `-3`, `"a\n"` (quoted, escapes `\" \\ \n \t \{` and `\u{X}` for
//! other control or white space but ` `), `[1, 2]`, `Set(1, 2)`,
//! `Map(1 -> "a")`, `(1, "a")`, a record `Task(1, title: "milk", ...)` (the
//! first field positional, the rest named), a variant `Held(by, until: 3)`
//! or `Open`, `Some(1)`, `none`, a range `1..=5`, a failure `fail Name(data)`.

use super::value::Value;
use crate::program::{Field, LabelKind, Lir, StateRole, TypeDef, hole};
use spec_lang_ir::num::{Dim, date_text, time_text};
use spec_lang_ir::{LabelSet, dim_text};

/// For a reader: a value with a label is the hole `?pii` or `?secret`.
pub fn show(lir: &Lir, v: &Value<'_>) -> String {
    Shown { lir, hides: true }.text(v)
}

/// The same of a value that comes from where these labels are.
pub fn said(lir: &Lir, labels: LabelSet, v: &Value<'_>) -> String {
    labels.hole().map_or_else(|| show(lir, v), str::to_string)
}

/// All of a value, whatever its labels.
pub fn exact(lir: &Lir, v: &Value<'_>) -> String {
    Shown { lir, hides: false }.text(v)
}

/// As `"{x}"` prints it.
pub fn interpolate(lir: &Lir, v: &Value<'_>) -> String {
    match v {
        Value::Text(t) | Value::Url(t) | Value::Token(t) => t.to_string(),
        Value::Date(days) => date_text(*days),
        _ => exact(lir, v),
    }
}

fn list(items: impl Iterator<Item = String>, open: &str, close: &str, out: &mut String) {
    out.push_str(open);
    out.push_str(&items.collect::<Vec<_>>().join(", "));
    out.push_str(close);
}

/// How values are written.
#[derive(Clone, Copy)]
struct Shown<'l> {
    lir: &'l Lir,
    /// A value whose place has a label is a hole.
    hides: bool,
}

/// What a value is made of: names, and what stands on each place.
type Places<'f> = Vec<(&'f str, &'f [LabelKind])>;

fn places(fields: &[Field]) -> Places<'_> {
    fields.iter().map(|f| (f.name.as_str(), f.labels.as_slice())).collect()
}

impl Shown<'_> {
    fn text(self, v: &Value<'_>) -> String {
        let mut out = String::new();
        self.write(v, &mut out);
        out
    }

    fn hole(self, labels: &[LabelKind]) -> Option<&'static str> {
        hole(labels).filter(|_| self.hides)
    }

    /// The parts of a record, a variant or a call, all but the first with their names.
    fn parts(self, places: &[(&str, &[LabelKind])], xs: &[Value<'_>]) -> Vec<String> {
        let one = |(i, x): (usize, &Value<'_>)| {
            let place = places.get(i);
            let text = place.and_then(|(_, labels)| self.hole(labels)).map_or_else(|| self.text(x), str::to_string);
            match place {
                Some((name, _)) if i > 0 => format!("{name}: {text}"),
                _ => text,
            }
        };
        xs.iter().enumerate().map(one).collect()
    }

    fn write(self, v: &Value<'_>, out: &mut String) {
        let lir = self.lir;
        match v {
            Value::Unit => out.push_str("()"),
            Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Value::Int(n) => out.push_str(&n.to_string()),
            Value::Time(n) => out.push_str(&time_text(*n)),
            Value::Decimal(n, scale) => out.push_str(&digits(*n, *scale)),
            Value::Exact(x) => out.push_str(&x.text(None)),
            Value::Float(x) => out.push_str(&x.to_string()),
            Value::Word(w, n) => out.push_str(&format!("{n}{}", w.name())),
            Value::Qty(x, unit) => out.push_str(&quantity(&self.text(x), unit)),
            Value::Id(n) => out.push_str(&format!("Id({n})")),
            Value::Date(days) => out.push_str(&format!("date\"{}\"", date_text(*days))),
            Value::Text(t) => quote(t, out),
            Value::Url(t) => {
                out.push_str("url");
                quote(t, out);
            }
            Value::Token(t) => {
                out.push_str("Token(");
                quote(t, out);
                out.push(')');
            }
            Value::Bytes(b) => out.push_str(&bytes(b)),
            Value::Regex(pattern) => out.push_str(&format!("re\"{}\"", pattern.text)),
            Value::List(xs) => list(xs.iter().map(|x| self.text(x)), "[", "]", out),
            Value::Set(xs) => list(xs.iter().map(|x| self.text(x)), "Set(", ")", out),
            Value::Map(m) => {
                list(m.iter().map(|(k, x)| format!("{} -> {}", self.text(k), self.text(x))), "Map(", ")", out)
            }
            // `(2)` would read back as `2`, so a tuple of one keeps its comma.
            Value::Tuple(xs) => {
                list(xs.iter().map(|x| self.text(x)), "(", if xs.len() == 1 { ",)" } else { ")" }, out);
            }
            Value::Record(t, xs) => {
                let d = lir.ty(*t);
                if let Some(hole) = self.hole(&d.info.labels) {
                    return out.push_str(hole);
                }
                let places = if let TypeDef::Record { fields } = &d.def { places(fields) } else { Vec::new() };
                list(self.parts(&places, xs).into_iter(), &format!("{}(", lir.written(&d.info)), ")", out);
            }
            Value::Variant(t, tag, xs) => {
                let d = lir.ty(*t);
                if let Some(hole) = self.hole(&d.info.labels) {
                    return out.push_str(hole);
                }
                let variant = if let TypeDef::Sum { variants } = &d.def { variants.get(*tag as usize) } else { None };
                out.push_str(variant.map_or("?", |v| &v.name));
                if !xs.is_empty() {
                    let places = variant.map_or_else(Vec::new, |v| places(&v.fields));
                    list(self.parts(&places, xs).into_iter(), "(", ")", out);
                }
            }
            Value::Range(of) => {
                let to = if of.inclusive { "..=" } else { "..<" };
                out.push_str(&format!("{}{to}{}", self.text(&of.lo), self.text(&of.hi)));
            }
            Value::Func(_) => out.push_str("<function>"),
            Value::Failure(f) => {
                out.push_str("fail ");
                out.push_str(&f.name);
                if !f.data.is_empty() {
                    // Of two errors of one name either may be the one.
                    let errors = lir.types.iter().filter(|t| t.info.name == f.name).filter_map(|t| match &t.def {
                        TypeDef::Record { fields } => Some(fields),
                        _ => None,
                    });
                    let errors: Vec<_> = errors.collect();
                    let one = |(i, x): (usize, &Value<'_>)| {
                        let hole = errors.iter().filter_map(|fields| self.hole(&fields.get(i)?.labels)).max();
                        hole.map_or_else(|| self.text(x), str::to_string)
                    };
                    list(f.data.iter().enumerate().map(one), "(", ")", out);
                }
            }
            Value::Event(e) => {
                let r = lir.rule(e.rule);
                let places: Vec<_> = r.params.iter().map(|p| (p.name.as_str(), p.labels.as_slice())).collect();
                let args = self.parts(&places, &e.args);
                out.push_str(&format!("{}({})", lir.called(e.rule), args.join(", ")));
            }
            Value::World(w) => {
                // A kernel's states are no part of it.
                let own = lir.states.iter().zip(&w.states).filter(|(s, _)| s.role != StateRole::Kernel);
                let items = own.map(|(s, x)| {
                    let info = &s.info;
                    let text = self.hole(&info.labels).map_or_else(|| self.text(x), str::to_string);
                    format!("{}: {text}", info.qualified)
                });
                list(items, "World(", ")", out);
            }
            Value::Step(s) => out.push_str(&format!("{} -> {}", self.text(&s.event), self.text(&s.reply))),
            Value::Trace(t) => out.push_str(&format!("<trace of {} steps>", t.steps.len())),
        }
    }
}

/// `b"ab\x00"`: printable ASCII as it is.
fn bytes(of: &[u8]) -> String {
    let one = |b: &u8| match b {
        b'"' => "\\\"".into(),
        b'\\' => "\\\\".into(),
        b'\n' => "\\n".into(),
        b'\t' => "\\t".into(),
        b' '..=b'~' => char::from(*b).to_string(),
        _ => format!("\\x{b:02x}"),
    };
    format!("b\"{}\"", of.iter().map(one).collect::<String>())
}

/// `units` of the last of `scale` digits after the point: `-0.05`.
pub fn digits(units: i128, scale: u32) -> String {
    let scale = scale as usize;
    let size = format!("{:0>1$}", units.unsigned_abs(), scale + 1);
    let (whole, part) = size.split_at(size.len() - scale);
    format!("{}{whole}{}{part}", if units < 0 { "-" } else { "" }, if scale == 0 { "" } else { "." })
}

/// `19.90USD`, `1/3[USD]`, `9.81[m/s^2]`: a third of a dollar is no `1/3USD`.
fn quantity(number: &str, unit: &Dim) -> String {
    match unit.currency().filter(|_| !number.contains('/')) {
        Some(currency) => format!("{number}{}", currency.code()),
        None => format!("{number}[{}]", dim_text(unit)),
    }
}

/// Text with escapes, in quotes.
pub fn quote(t: &str, out: &mut String) {
    out.push('"');
    for c in t.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '{' => out.push_str("\\{"),
            c if c.is_control() || c.is_whitespace() && c != ' ' => out.push_str(&format!("\\u{{{:X}}}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}
