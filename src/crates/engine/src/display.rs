//! Values and types printed as spec-lang source, so a counterexample can be
//! pasted back into a test.
//!
//! What a reader gets hides each `@pii` and `@secret` value: where it would stand is the hole `?pii` or `?secret`, which
//! the grammar takes and a test stops at. Only [`exact`] says all of it, for a program that asks for the text of a value and
//! for a hash.

use crate::value::{Event, Source, Value};
use spec_lang_ir::num::time_text;
use spec_lang_ir::{
    DeclRef, Field, FlowId, LabelSet, ModuleId, Param, Program, RuleDecl, RuleKind, StateDecl, Ty, TyText, TypeDef,
    TypeId, dim_text, quote_bytes,
};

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
    show_as(p, p.labels_of(&param.labels, &param.ty), v)
}

/// [`show_as`] with the names that the module `from` has for them: `cards.Ana` where it says `use cards;`.
pub fn show_in(p: &Program, labels: LabelSet, v: &Value, from: ModuleId) -> String {
    Names { from: Some(from), ..Names::of(p) }.labelled(labels, v)
}

/// Whether [`show_as`] says all of it.
pub fn is_said(p: &Program, labels: LabelSet, v: &Value) -> bool {
    show_as(p, labels, v) == exact(p, v)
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
}

impl<'p> Names<'p> {
    fn of(p: &'p Program) -> Self {
        Names { p, from: None, hides: true }
    }

    fn text(&self, v: &Value) -> String {
        let mut s = String::new();
        write(self, v, &mut s);
        s
    }

    /// A value in a place with these labels.
    fn labelled(&self, labels: LabelSet, v: &Value) -> String {
        labels.hole().filter(|_| self.hides).map_or_else(|| self.text(v), str::to_string)
    }

    /// The parts of a record, a variant, an error or a call, each with the name and the labels of its place: all but the
    /// first are named.
    fn parts(&self, places: &[(&str, LabelSet)], xs: &[Value]) -> Vec<String> {
        let one = |(i, x): (usize, &Value)| match places.get(i) {
            Some((name, labels)) if i > 0 && !name.is_empty() => format!("{name}: {}", self.labelled(*labels, x)),
            Some((_, labels)) => self.labelled(*labels, x),
            None => self.text(x),
        };
        xs.iter().enumerate().map(one).collect()
    }

    fn fields<'f>(&self, fields: &'f [Field]) -> Vec<(&'f str, LabelSet)> {
        fields.iter().map(|f| (f.name.as_str(), self.p.labels_of(&f.labels, &f.ty))).collect()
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

/// A value as `"{x}"` prints it: a text, an address and a date as they are, anything else as [`exact`].
pub fn interpolate(p: &Program, v: &Value) -> String {
    match v {
        Value::Text(t) | Value::Url(t) | Value::Token(t) => t.to_string(),
        Value::Date(d) => d.to_string(),
        _ => exact(p, v),
    }
}

fn list(items: impl Iterator<Item = String>, open: &str, close: &str, out: &mut String) {
    out.push_str(open);
    out.push_str(&items.collect::<Vec<_>>().join(", "));
    out.push_str(close);
}

fn write(n: &Names<'_>, v: &Value, out: &mut String) {
    let p = n.p;
    let show = |v: &Value| n.text(v);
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
        Value::Regex(_) => out.push_str(&format!("<{}>", literal(v))),
        Value::Group(xs) => list(xs.iter().map(|(name, x)| format!("{name}: {}", show(x))), "all(", ")", out),
        Value::List(xs) | Value::Array(xs) => list(xs.iter().map(show), "[", "]", out),
        Value::Set(xs) => list(xs.iter().map(show), "Set(", ")", out),
        Value::Map(m) => list(m.iter().map(|(k, x)| format!("{} -> {}", show(k), show(x))), "Map(", ")", out),
        Value::Tuple(xs) => list(xs.iter().map(show), "(", tuple_end(xs.len()), out),
        Value::Record(t, fields) => {
            let d = p.ty(*t);
            if let Some(hole) = LabelSet::of(&d.info.labels).hole().filter(|_| n.hides) {
                return out.push_str(hole);
            }
            let places = if let TypeDef::Record(fs) = &d.def { n.fields(fs) } else { Vec::new() };
            list(n.parts(&places, fields).into_iter(), &format!("{}(", n.ty(*t)), ")", out);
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
                list(n.parts(&places, fields).into_iter(), "(", ")", out);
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
                    Some(TypeDef::Record(fields)) => n.fields(fields).into_iter().map(|(_, l)| ("", l)).collect(),
                    _ => Vec::new(),
                };
                list(n.parts(&places, &f.data).into_iter(), "(", ")", out);
            }
        }
        Value::Event(e) => out.push_str(&called(&Names { from: None, ..*n }, e, |r| by_module(p, r), &mut |_, _| None)),
        Value::World(w) => {
            let items = p.states.iter().zip(&w.world.states).map(|(s, x)| {
                format!("{}: {}", p.qualified(&s.info), n.labelled(p.labels_of(&s.info.labels, &s.ty), x))
            });
            list(items, "World(", ")", out);
        }
        Value::Step(s) => out.push_str(&format!("{} -> {}", show(&s.event), show(&s.reply))),
        Value::Trace(t) => out.push_str(&format!("<trace of {} steps>", t.steps.len())),
    }
}

/// The type of a value that a literal with a suffix or a prefix stands for. The interpreter makes none yet, so its text is
/// not written.
fn literal(v: &Value) -> &'static str {
    match v {
        Value::Word(w, _) => w.name(),
        Value::Regex(_) => "Regex",
        _ => "number",
    }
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
    let places: Vec<_> = r.params.iter().map(|x| (x.name.as_str(), n.p.labels_of(&x.labels, &x.ty))).collect();
    let mut arg = |(i, a): (usize, &Value)| {
        let (name, labels) = places.get(i).copied().unwrap_or(("?", LabelSet::NONE));
        let a = named(i, a).unwrap_or_else(|| n.labelled(labels, a));
        if i == 0 { a } else { format!("{name}: {a}") }
    };
    let args: Vec<String> = e.args.iter().enumerate().map(&mut arg).collect();
    format!("{}({})", name(r), args.join(", "))
}

/// `m.Life(1, to: Expired)`.
fn expired(n: &Names<'_>, flow: FlowId, stand: u32, args: &[Value]) -> String {
    let info = &n.p.flow(flow).info;
    let module = n.p.module(info.module).name.rsplit('.').next().unwrap_or("");
    let name = n.p.name_of_stand(stand).unwrap_or_else(|| info.name.clone());
    let Some((to, key)) = args.split_last() else { return format!("{module}.{name}()") };
    let labels = n.p.labels_of_stand(stand);
    let key = key.iter().map(|k| n.labelled(labels, k));
    let args: Vec<String> = key.chain([format!("to: {}", n.text(to))]).collect();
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

/// A type as written in source: `Set[Tag]`, `Text where ...`.
pub fn show_ty(p: &Program, t: &Ty) -> String {
    TyText { p, name: &|d| p.info(d).name.clone(), claim: &str::to_string }.ty(t)
}
