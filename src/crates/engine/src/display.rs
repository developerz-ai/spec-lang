//! Values and types printed as spec-lang source, so a counterexample can be
//! pasted back into a test.
//!
//! What a reader gets hides each `@pii` and `@secret` value: where it would stand is the hole `?pii` or `?secret`, which
//! the grammar takes and a test stops at. Only [`exact`] says all of it, for a program that asks for the text of a value and
//! for a hash.

use crate::conform::each_part;
use crate::value::{Event, Source, Value};
use spec_lang_ir::num::time_text;
use spec_lang_ir::{
    DeclRef, Expr, ExprKind, Field, FlowId, LabelSet, ModuleId, Param, Program, RuleDecl, RuleKind, StateDecl, Ty,
    TyText, TypeDef, TypeId, dim_text, quote_bytes,
};
use spec_lang_world::room::LONGEST;

/// A value as spec-lang source: `Task(1, title: "milk", ...)`, `Set("a")`.
pub fn show(p: &Program, v: &Value) -> String {
    Names::of(p).text(v)
}

/// The same of a value that comes from where these labels are.
pub fn show_as(p: &Program, labels: LabelSet, v: &Value) -> String {
    Names::of(p).labelled(labels, v)
}

/// What a state holds.
pub fn show_state(p: &Program, state: &StateDecl, v: &Value) -> String {
    show_as(p, p.labels_of(&state.info.labels, &state.ty), v)
}

/// An argument for `param`.
pub fn show_param(p: &Program, param: &Param, v: &Value) -> String {
    show_as(p, p.labels_of_param(param), v)
}

/// `v` as the module `from` writes it: with the names it has for them, `cards.Ana` where it says `use cards;`, and as
/// what is worked out where no literal has the value. A field with a label that has its default is left out, as in any call.
pub fn show_in(p: &Program, labels: LabelSet, v: &Value, from: ModuleId) -> String {
    Names { from: Some(from), leaves_out: true, ..Names::of(p) }.labelled(labels, v)
}

/// Whether [`show_in`] says all of it.
pub fn is_written(p: &Program, labels: LabelSet, v: &Value) -> bool {
    let names = Names { leaves_out: true, ..Names::of(p) };
    !has_function(v) && names.labelled(labels, v) == Names { hides: false, ..names }.text(v)
}

/// Whether [`show_as`] says all of it. No text says which function one is.
pub fn is_said(p: &Program, labels: LabelSet, v: &Value) -> bool {
    !has_function(v) && show_as(p, labels, v) == exact(p, v)
}

/// Whether the module `from` has a name for each type of which [`show_in`] writes a value.
pub fn is_named(p: &Program, v: &Value, from: ModuleId) -> bool {
    let is_here = match v {
        Value::Record(t, _) | Value::Variant(t, ..) => p.name_in(from, DeclRef::Type(*t)).is_some(),
        Value::Failure(f) => f.data.iter().all(|x| is_named(p, x, from)),
        _ => true,
    };
    is_here && each_part(v, &mut |x| is_named(p, x, from).then_some(())).is_some()
}

fn has_function(v: &Value) -> bool {
    matches!(v, Value::Func(_)) || each_part(v, &mut |x| (!has_function(x)).then_some(())).is_none()
}

/// All of a value, whatever its labels.
pub fn exact(p: &Program, v: &Value) -> String {
    Names { hides: false, ..Names::of(p) }.text(v)
}

/// Whose names a text is written with; of no module, each name alone.
#[derive(Clone, Copy)]
struct Names<'p> {
    p: &'p Program,
    from: Option<ModuleId>,
    /// A value whose place has a label is a hole.
    hides: bool,
    /// But for one that nobody has to give: the text of the program says what it is.
    leaves_out: bool,
}

/// Where a part of a value stands.
struct Place<'f> {
    name: &'f str,
    labels: LabelSet,
    default: Option<&'f Expr>,
}

impl<'p> Names<'p> {
    fn of(p: &'p Program) -> Self {
        Names { p, from: None, hides: true, leaves_out: false }
    }

    fn text(&self, v: &Value) -> String {
        let mut s = String::new();
        write(self, v, &mut s);
        s
    }

    /// A value in a place with these labels.
    fn labelled(&self, labels: LabelSet, v: &Value) -> String {
        let mut s = String::new();
        self.write_labelled(labels, v, &mut s);
        s
    }

    fn write_labelled(&self, labels: LabelSet, v: &Value, out: &mut String) {
        match labels.hole().filter(|_| self.hides) {
            Some(hole) => out.push_str(hole),
            None => write(self, v, out),
        }
    }

    /// The parts of a record, a variant or an error behind its name, each with the name and the labels of its place: all
    /// but the first are named.
    fn parts(&self, places: &[Place<'_>], xs: &[Value], out: &mut String) {
        let is_given = |(i, x): &(usize, &Value)| {
            !(self.leaves_out && places.get(*i).is_some_and(|at| goes_without_saying(at.labels, at.default, x)))
        };
        list(xs.iter().enumerate().filter(is_given), "(", ")", out, |(i, x), out| match places.get(i) {
            Some(at) => {
                if i > 0 && !at.name.is_empty() {
                    out.push_str(at.name);
                    out.push_str(": ");
                }
                self.write_labelled(at.labels, x, out);
            }
            None => write(self, x, out),
        });
    }

    fn fields<'f>(&self, fields: &'f [Field]) -> Vec<Place<'f>> {
        let place = |f: &'f Field| Place {
            name: f.name.as_str(),
            labels: self.p.labels_of(&f.labels, &f.ty),
            default: f.default.as_ref(),
        };
        fields.iter().map(place).collect()
    }

    fn ty(&self, t: TypeId) -> String {
        let of = self.from.and_then(|from| self.p.name_in(from, DeclRef::Type(t)));
        of.unwrap_or_else(|| self.p.ty(t).info.name.clone())
    }

    /// A variant stands where its type stands.
    fn variant(&self, t: TypeId, name: &str) -> String {
        match self.ty(t).rsplit_once('.') {
            Some((module, _)) => format!("{module}.{name}"),
            None => name.to_string(),
        }
    }
}

/// Whether a value with a label is what stands there when nobody gives one: the text of the program says it already.
pub fn goes_without_saying(labels: LabelSet, default: Option<&Expr>, v: &Value) -> bool {
    labels.hole().is_some() && default.is_some_and(|e| is_plainly(e, v))
}

/// Whether `e` says nothing but `v`: `none`, `0`, `""`. One that has to be worked out is not looked at.
fn is_plainly(e: &Expr, v: &Value) -> bool {
    match (&e.kind, v) {
        (ExprKind::Bool(x), Value::Bool(v)) => x == v,
        (ExprKind::Int(x), Value::Int(v)) => x == v,
        (ExprKind::Text(x), Value::Text(v)) => **x == **v,
        (ExprKind::Variant { ty, tag }, Value::Variant(t, n, parts)) => (ty, tag) == (t, n) && parts.is_empty(),
        _ => false,
    }
}

/// A value as `"{x}"` prints it: a text, an address and a date as they are, anything else as [`exact`].
pub fn interpolate(p: &Program, v: &Value) -> String {
    match v {
        Value::Text(t) | Value::Url(t) | Value::Token(t) => t.to_string(),
        Value::Date(d) => d.to_string(),
        _ => exact(p, v),
    }
}

/// Items between `open` and `close`, each written by `each`. A value that holds another one twice, and that one the next,
/// has a text that no memory holds: past the longest text that a program makes nothing more is written, and whoever makes a
/// value of it says so.
fn list<T>(
    items: impl IntoIterator<Item = T>,
    open: &str,
    close: &str,
    out: &mut String,
    each: impl Fn(T, &mut String),
) {
    out.push_str(open);
    for (i, item) in items.into_iter().enumerate() {
        if out.len() > LONGEST {
            break;
        }
        out.push_str(if i == 0 { "" } else { ", " });
        each(item, out);
    }
    out.push_str(close);
}

fn write(n: &Names<'_>, v: &Value, out: &mut String) {
    let p = n.p;
    let show = |v: &Value| n.text(v);
    if n.from.is_some()
        && let Some(text) = worked_out(v)
    {
        return out.push_str(&text);
    }
    match v {
        Value::Unit => out.push_str("()"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Int(i) => out.push_str(&i.to_string()),
        Value::Text(t) => quote(t, out),
        Value::Time(nanos) => out.push_str(&time_text(*nanos)),
        Value::Float(x) => out.push_str(&x.to_string()),
        Value::Id(n) => out.push_str(&format!("Id({n})")),
        Value::Dec(x) => out.push_str(&x.value.text(x.scale)),
        Value::Qty(x, unit) => {
            let number = show(x);
            // `1/3USD` would be a third of a dollar's inverse to a reader.
            match unit.currency().filter(|_| !number.contains('/')) {
                Some(currency) => out.push_str(&format!("{number}{}", currency.code())),
                None => out.push_str(&format!("{number}[{}]", dim_text(unit))),
            }
        }
        Value::Word(w, n) => out.push_str(&format!("{n}{}", w.name())),
        Value::Bytes(b) => out.push_str(&quote_bytes(b)),
        Value::Token(t) => {
            out.push_str("Token(");
            quote(t, out);
            out.push(')');
        }
        Value::Date(d) => out.push_str(&format!("date\"{d}\"")),
        Value::Url(t) => {
            out.push_str("url");
            quote(t, out);
        }
        Value::Regex(pattern) => out.push_str(&format!("re\"{}\"", pattern.text)),
        Value::Group(xs) => list(xs.iter(), "all(", ")", out, |(name, x), out| {
            out.push_str(name);
            out.push_str(": ");
            write(n, x, out);
        }),
        Value::List(xs) | Value::Array(xs) => list(xs.iter(), "[", "]", out, |x, out| write(n, x, out)),
        Value::Set(xs) => list(xs.iter(), "Set(", ")", out, |x, out| write(n, x, out)),
        Value::Map(m) => list(m.iter(), "Map(", ")", out, |(k, x), out| {
            write(n, k, out);
            out.push_str(" -> ");
            write(n, x, out);
        }),
        Value::Tuple(xs) => list(xs.iter(), "(", tuple_end(xs.len()), out, |x, out| write(n, x, out)),
        Value::Record(t, fields) => {
            let d = p.ty(*t);
            if let Some(hole) = LabelSet::of(&d.info.labels).hole().filter(|_| n.hides) {
                return out.push_str(hole);
            }
            let places = if let TypeDef::Record(fs) = &d.def { n.fields(fs) } else { Vec::new() };
            out.push_str(&n.ty(*t));
            n.parts(&places, fields, out);
        }
        Value::Variant(t, tag, fields) => {
            let d = p.ty(*t);
            if let Some(hole) = LabelSet::of(&d.info.labels).hole().filter(|_| n.hides) {
                return out.push_str(hole);
            }
            let variant = if let TypeDef::Sum(vs) = &d.def { vs.get(*tag as usize) } else { None };
            out.push_str(&n.variant(*t, variant.map_or("?", |v| &v.name)));
            if !fields.is_empty() {
                let places = variant.map_or_else(Vec::new, |v| n.fields(&v.fields));
                n.parts(&places, fields, out);
            }
        }
        Value::Range(r) => {
            let sign = if r.inclusive { "..=" } else { "..<" };
            out.push_str(&format!("{}{sign}{}", show(&r.lo), show(&r.hi)));
        }
        Value::Func(_) => out.push_str("<function>"),
        Value::Failure(f) => {
            out.push_str("fail ");
            out.push_str(&f.name);
            if !f.data.is_empty() {
                let places: Vec<_> = match f.ty.map(|t| &p.ty(t).def) {
                    // An error is written with what it has, by position.
                    Some(TypeDef::Record(fields)) => {
                        n.fields(fields).into_iter().map(|at| Place { name: "", default: None, ..at }).collect()
                    }
                    _ => Vec::new(),
                };
                n.parts(&places, &f.data, out);
            }
        }
        Value::Event(e) => out.push_str(&called(&Names { from: None, ..*n }, e, |r| by_module(p, r), &mut |_, _| None)),
        Value::World(w) => {
            list(p.states.iter().zip(&w.world.states), "World(", ")", out, |(s, x), out| {
                out.push_str(&p.qualified(&s.info));
                out.push_str(": ");
                n.write_labelled(p.labels_of(&s.info.labels, &s.ty), x, out);
            });
        }
        Value::Step(s) => out.push_str(&format!("{} -> {}", show(&s.event), show(&s.reply))),
        Value::Trace(t) => out.push_str(&format!("<trace of {} steps>", t.steps.len())),
    }
}

/// An expression that gives `v`, a number whose text is no literal: an infinity, NaN, a third, the least `Int`.
fn worked_out(v: &Value) -> Option<String> {
    let (v, unit) = match v {
        Value::Qty(x, unit) => {
            (&**x, unit.currency().map_or_else(|| format!("[{}]", dim_text(unit)), |c| c.code().into()))
        }
        _ => (v, String::new()),
    };
    let (of, by) = match v {
        Value::Int(i128::MIN) => return Some(format!("({} - 1)", i128::MIN + 1)),
        Value::Float(x) => match x.get() {
            x if x.is_nan() => ("0".into(), "0".into()),
            f64::INFINITY => ("1".into(), "0".into()),
            f64::NEG_INFINITY => ("-1".into(), "0".into()),
            _ => return None,
        },
        Value::Dec(x) => {
            let text = x.value.text(x.scale);
            let (of, by) = text.split_once('/')?;
            (of.to_string(), by.to_string())
        }
        _ => return None,
    };
    Some(format!("({of}.0{unit} / {by}.0)"))
}

/// How a tuple of `n` items closes: `(2)` would read back as `2`, so a tuple of one keeps its comma, `(2,)`.
fn tuple_end(n: usize) -> &'static str {
    if n == 1 { ",)" } else { ")" }
}

/// Asked for each argument of a call: what it is written as, where that is not its value.
pub type Named<'a> = &'a mut dyn FnMut(usize, &Value) -> Option<String>;

/// `board.done(2)`: a rule call, its module's last word before it, named arguments after the first.
pub fn call(p: &Program, e: &Event) -> String {
    call_with(p, e, &mut |_, _| None)
}

/// [`call`], an argument for which `named` has a name written as that.
pub fn call_with(p: &Program, e: &Event, named: Named<'_>) -> String {
    called(&Names::of(p), e, |r| by_module(p, r), named)
}

/// The same as a test makes it: `mail.deliver.start(2)`, for a trace does not wait for a task.
pub fn made(p: &Program, e: &Event, named: Named<'_>) -> String {
    called(&Names::of(p), e, |r| by_module(p, r) + begins(r), named)
}

/// [`made`] as the module `from` writes it; `None` where the rule has no name there.
pub fn made_in(p: &Program, e: &Event, from: ModuleId, named: Named<'_>) -> Option<String> {
    let name = match e.source {
        Source::Rule(r) => p.name_in(from, DeclRef::Rule(r))?,
        Source::Deadline { .. } => return None,
    };
    Some(called(&Names { from: Some(from), ..Names::of(p) }, e, |r| format!("{name}{}", begins(r)), named))
}

fn begins(r: &RuleDecl) -> &'static str {
    if r.kind == RuleKind::Task { ".start" } else { "" }
}

fn by_module(p: &Program, r: &RuleDecl) -> String {
    let module = p.module(r.info.module).name.rsplit('.').next().unwrap_or("");
    format!("{module}.{}", r.info.name)
}

fn called(n: &Names<'_>, e: &Event, name: impl Fn(&RuleDecl) -> String, named: Named<'_>) -> String {
    let r = match e.source {
        Source::Rule(r) => n.p.rule(r),
        Source::Deadline { flow, stand, .. } => return expired(n, flow, stand, &e.args),
    };
    let places: Vec<_> = r.params.iter().map(|x| (x.name.as_str(), n.p.labels_of_param(x))).collect();
    let mut arg = |(i, a): (usize, &Value)| {
        let (name, labels) = places.get(i).copied().unwrap_or(("?", LabelSet::NONE));
        let a = named(i, a).unwrap_or_else(|| n.labelled(labels, a));
        if i == 0 { a } else { format!("{name}: {a}") }
    };
    let args: Vec<String> = e.args.iter().enumerate().map(&mut arg).collect();
    format!("{}({})", name(r), args.join(", "))
}

/// `m.Life(1, to: Expired)`, and `m.Life(Expired)` where no key leads to the record: as in any call the first argument
/// stands without its name.
fn expired(n: &Names<'_>, flow: FlowId, stand: u32, args: &[Value]) -> String {
    let info = &n.p.flow(flow).info;
    let module = n.p.module(info.module).name.rsplit('.').next().unwrap_or("");
    let name = n.p.name_of_stand(stand).unwrap_or_else(|| info.name.clone());
    let Some((to, key)) = args.split_last() else { return format!("{module}.{name}()") };
    let labels = n.p.labels_of_stand(stand);
    let key = key.iter().map(|k| n.labelled(labels, k));
    let mut args: Vec<String> = key.collect();
    let label = if args.is_empty() { "" } else { "to: " };
    args.push(format!("{label}{}", n.text(to)));
    format!("{module}.{name}({})", args.join(", "))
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

/// The sentence of an error as a printed app says it on its one line: a sign that begins another line, or moves or turns
/// what is on the screen, stands there as in a literal.
pub fn on_one_line(sentence: &str) -> String {
    let mut out = String::with_capacity(sentence.len());
    for c in sentence.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() || TURNS.contains(&c) => out.push_str(&format!("\\u{{{:X}}}", u32::from(c))),
            c => out.push(c),
        }
    }
    out
}

/// What breaks a line or changes its direction and is no control character.
const TURNS: [char; 14] = [
    '\u{61C}', '\u{200E}', '\u{200F}', '\u{2028}', '\u{2029}', '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}',
    '\u{202E}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
];

/// A type as written in source: `Set[Tag]`, `Text where ...`.
pub fn show_ty(p: &Program, t: &Ty) -> String {
    TyText { p, name: &|d| p.info(d).name.clone(), claim: &str::to_string }.ty(t)
}
