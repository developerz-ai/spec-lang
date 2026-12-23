//! Values and types printed as spec-lang source, so a counterexample can be
//! pasted back into a test.

use crate::value::{Source, Value};
use spec_lang_ir::num::time_text;
use spec_lang_ir::{
    DeclRef, FlowId, ModuleId, Name, Program, RuleDecl, RuleKind, Ty, TyText, TypeDef, TypeId, dim_text, quote_bytes,
};

/// A value as spec-lang source: `Task(1, title: "milk", ...)`, `Set("a")`.
pub fn show(p: &Program, v: &Value) -> String {
    text(&Names { p, from: None }, v)
}

/// The same with the names that the module `from` has for them: `cards.Ana` where it says `use cards;`.
pub fn show_in(p: &Program, v: &Value, from: ModuleId) -> String {
    text(&Names { p, from: Some(from) }, v)
}

/// Whose names a text is written with; of no module, each name alone.
struct Names<'p> {
    p: &'p Program,
    from: Option<ModuleId>,
}

impl Names<'_> {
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

fn text(n: &Names<'_>, v: &Value) -> String {
    let mut s = String::new();
    write(n, v, &mut s);
    s
}

/// A value as `"{x}"` prints it: text raw, anything else as [`show`].
pub fn interpolate(p: &Program, v: &Value) -> String {
    match v {
        Value::Text(t) | Value::Token(t) => t.to_string(),
        _ => show(p, v),
    }
}

fn list(items: impl Iterator<Item = String>, open: &str, close: &str, out: &mut String) {
    out.push_str(open);
    out.push_str(&items.collect::<Vec<_>>().join(", "));
    out.push_str(close);
}

fn write(n: &Names<'_>, v: &Value, out: &mut String) {
    let p = n.p;
    let show = |v: &Value| text(n, v);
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
        Value::Date(_) | Value::Url(_) | Value::Regex(_) => out.push_str(&format!("<{}>", literal(v))),
        Value::Group(xs) => list(xs.iter().map(|(name, x)| format!("{name}: {}", show(x))), "all(", ")", out),
        Value::List(xs) | Value::Array(xs) => list(xs.iter().map(show), "[", "]", out),
        Value::Set(xs) => list(xs.iter().map(show), "Set(", ")", out),
        Value::Map(m) => list(m.iter().map(|(k, x)| format!("{} -> {}", show(k), show(x))), "Map(", ")", out),
        Value::Tuple(xs) => list(xs.iter().map(show), "(", tuple_end(xs.len()), out),
        Value::Record(t, fields) => {
            let names: Vec<Name> = match &p.ty(*t).def {
                TypeDef::Record(fs) => fs.iter().map(|f| f.name).collect(),
                _ => Vec::new(),
            };
            let items = fields.iter().enumerate().map(|(i, x)| match (i, names.get(i)) {
                (0, _) | (_, None) => show(x),
                (_, Some(name)) => format!("{name}: {}", show(x)),
            });
            list(items, &format!("{}(", n.ty(*t)), ")", out);
        }
        Value::Variant(t, tag, fields) => {
            let (name, names): (String, Vec<Name>) = match &p.ty(*t).def {
                TypeDef::Sum(vs) => match vs.get(*tag as usize) {
                    Some(v) => (v.name.clone(), v.fields.iter().map(|f| f.name).collect()),
                    None => ("?".into(), Vec::new()),
                },
                _ => ("?".into(), Vec::new()),
            };
            out.push_str(&n.variant(*t, &name));
            if !fields.is_empty() {
                let items = fields.iter().enumerate().map(|(i, x)| match (i, names.get(i)) {
                    (0, _) | (_, None) => show(x),
                    (_, Some(name)) => format!("{name}: {}", show(x)),
                });
                list(items, "(", ")", out);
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
                list(f.data.iter().map(show), "(", ")", out);
            }
        }
        Value::Event(e) => out.push_str(&call(p, e)),
        Value::World(w) => {
            let items = w
                .world
                .states
                .iter()
                .enumerate()
                .map(|(i, x)| format!("{}: {}", p.qualified(&p.states[i].info), show(x)));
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
        Value::Date(_) => "Date",
        Value::Url(_) => "Url",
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
pub fn call(p: &Program, e: &crate::value::Event) -> String {
    call_with(p, e, &mut |_, _| None)
}

/// [`call`], an argument for which `named` has a name written as that.
pub fn call_with(p: &Program, e: &crate::value::Event, named: Named<'_>) -> String {
    called(&Names { p, from: None }, e, |r| by_module(p, r), named)
}

/// The same as a test makes it: `mail.deliver.start(2)`, for a trace does not wait for a task.
pub fn made(p: &Program, e: &crate::value::Event, named: Named<'_>) -> String {
    called(&Names { p, from: None }, e, |r| by_module(p, r) + begins(r), named)
}

/// [`made`] as the module `from` writes it; `None` where the rule has no name there.
pub fn made_in(p: &Program, e: &crate::value::Event, from: ModuleId, named: Named<'_>) -> Option<String> {
    let name = match e.source {
        Source::Rule(r) => p.name_in(from, DeclRef::Rule(r))?,
        Source::Deadline { .. } => return None,
    };
    Some(called(&Names { p, from: Some(from) }, e, |r| format!("{name}{}", begins(r)), named))
}

fn begins(r: &RuleDecl) -> &'static str {
    if r.kind == RuleKind::Task { ".start" } else { "" }
}

fn by_module(p: &Program, r: &RuleDecl) -> String {
    let module = p.module(r.info.module).name.rsplit('.').next().unwrap_or("");
    format!("{module}.{}", r.info.name)
}

fn called(n: &Names<'_>, e: &crate::value::Event, name: impl Fn(&RuleDecl) -> String, named: Named<'_>) -> String {
    let r = match e.source {
        Source::Rule(r) => n.p.rule(r),
        Source::Deadline { flow, stand, .. } => return expired(n, flow, stand, &e.args),
    };
    let mut arg = |(i, a): (usize, &Value)| {
        let a = named(i, a).unwrap_or_else(|| text(n, a));
        if i == 0 { a } else { format!("{}: {a}", r.params.get(i).map_or("?", |x| x.name.as_str())) }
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
    let key = key.iter().map(|k| text(n, k));
    let args: Vec<String> = key.chain([format!("to: {}", text(n, to))]).collect();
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
