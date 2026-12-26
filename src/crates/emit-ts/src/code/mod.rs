//! The body of one TypeScript function being printed: its locals, each with a name unlike any other in sight, so no
//! TypeScript scope shadows another; its lines; and, in the modules below, every expression and statement in it. An
//! expression prints as text with its precedence. One that needs statements prints them where it is all of a statement,
//! and as an immediately called arrow function elsewhere.

mod call;
mod choice;
mod compare;
mod contract;
mod expr;
mod known;
mod number;
mod parts;
mod pattern;
mod place;
pub mod prec;
mod prim;
mod stmt;
mod value;
mod world;

pub use contract::Contracts;
pub(crate) use expr::variant_name;
pub use stmt::{Sink, thunk};
pub use world::Caller;

use known::Known;

use crate::names::camel;
use crate::out::Out;
use crate::plan::reserved;
use spec_lang_emit::{Scopes, Text, names};
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::{DTy, LTy};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

/// What is known of a local beside its name.
#[derive(Debug, Default)]
struct Bound {
    /// A statement assigns it after its declaration.
    assigned: bool,
    /// Nobody else has the list it holds, so a statement changes it where it is ([`Grown`]).
    owns: bool,
    /// The condition that a `const` holds: TypeScript looks through it.
    holds: Option<Expr>,
}

#[derive(Debug)]
pub struct Code<'o, 'a, 'l> {
    pub out: &'o mut Out<'a, 'l>,
    locals: Scopes<Bound>,
    /// Whether `w`, the world, is in scope.
    world: bool,
    /// Whose code it is: a call of a rule means something else in a task and in a test.
    pub caller: Caller,
    /// Whether what was printed reads `w`.
    pub world_used: bool,
    /// What a `return` of the function being printed checks its value against; none inside a function in it.
    result: Option<&'l DTy>,
    /// What the conditions passed so far say of the values they read.
    known: Vec<Known>,
    /// How many functions, one in the other, are printed that somebody else calls.
    functions: usize,
    /// The places of a union type that the loops around give a new value, as they are read.
    turning: Vec<String>,
    /// The locals that what was printed reads, by their TypeScript names.
    read: BTreeSet<String>,
    lines: Vec<String>,
}

impl<'o, 'a, 'l> Code<'o, 'a, 'l> {
    pub fn new(out: &'o mut Out<'a, 'l>, world: bool) -> Self {
        let plan = out.plan;
        let mut locals = Scopes::new("");
        reserved(plan.lir).for_each(|n| locals.reserve(n));
        if let Some(m) = out.module {
            plan.module(m).names.iter().for_each(|n| locals.reserve(n));
        }
        plan.modules().for_each(|m| locals.reserve(&plan.module(m).alias));
        Code {
            out,
            locals,
            world,
            caller: Caller::Rule,
            world_used: false,
            result: None,
            known: Vec::new(),
            functions: 0,
            turning: Vec::new(),
            read: BTreeSet::new(),
            lines: Vec::new(),
        }
    }

    /// No local is called `name`, which what is printed around the body declares.
    pub fn reserve(&mut self, name: &str) {
        self.locals.reserve(name);
    }

    /// From here on, `return` checks its value against `check`.
    pub fn returns(&mut self, check: Option<&'l DTy>) {
        self.result = check;
    }

    // ---- lines ----

    pub fn line(&mut self, text: impl Into<String>) {
        self.lines.push(text.into());
    }

    /// How many lines there are: where a later [`Code::mark`] starts.
    pub fn position(&self) -> usize {
        self.lines.len()
    }

    /// The lines since `from` as one text, which the caller puts into a function of its own.
    pub fn take_since(&mut self, from: usize) -> String {
        self.lines.split_off(from).join("\n")
    }

    /// The lines, and the locals they read.
    pub fn finish(self) -> (Vec<String>, BTreeSet<String>) {
        (self.lines, self.read)
    }

    /// The statements `f` prints, as the text of a function inside this one.
    fn inside(&mut self, f: impl FnOnce(&mut Self)) -> String {
        let lines = std::mem::take(&mut self.lines);
        let result = self.result.take();
        self.locals.push();
        self.apart(f);
        self.locals.pop();
        self.result = result;
        std::mem::replace(&mut self.lines, lines).join("\n")
    }

    /// Those statements as a function that gives a `ty`. Its type is written: TypeScript would take that of the first
    /// `return`, and `rt.none` is no `Some`.
    fn function_of(&mut self, ty: &LTy, f: impl FnOnce(&mut Self)) -> String {
        let ty = self.out.type_text(ty);
        format!("(): {ty} => {{\n{}\n}}", self.inside(f))
    }

    /// Those statements as a value: a function called where it stands.
    fn called(&mut self, ty: &LTy, f: impl FnOnce(&mut Self)) -> Text {
        Text::new(format!("({})()", self.function_of(ty, f)), prec::CALL)
    }

    // ---- locals ----

    /// Declares the local `spec`, which nothing assigns later.
    pub fn bind(&mut self, spec: &str) -> String {
        self.locals.bind(spec, &camel(spec), Bound::default())
    }

    /// Declares the local `spec`, `assigned` when a later statement assigns it.
    pub fn bind_var(&mut self, spec: &str, assigned: bool) -> String {
        self.locals.bind(spec, &camel(spec), Bound { assigned, ..Bound::default() })
    }

    /// A local nothing reads: its name starts with `_`.
    pub fn bind_unused(&mut self, spec: &str) -> String {
        self.bind_unread(spec, false)
    }

    /// As [`Code::bind_unused`], `assigned` when a later statement still assigns it.
    pub fn bind_unread(&mut self, spec: &str, assigned: bool) -> String {
        self.locals.bind(spec, &format!("_{}", names::camel(spec)), Bound { assigned, ..Bound::default() })
    }

    /// The local `spec` reads as `text`: a name chosen elsewhere, or a pattern's path.
    pub fn bind_as(&mut self, spec: &str, text: &str, assigned: bool) {
        self.locals.bind_as(spec, text, Bound { assigned, ..Bound::default() });
    }

    /// What the local `spec` reads as, and whether a statement assigns it.
    fn local(&mut self, spec: &str, span: Span) -> (String, bool) {
        if let Some(l) = self.locals.lookup(spec) {
            let found = (l.text.clone(), l.data.assigned);
            self.reads(&found.0);
            return found;
        }
        self.out.unsupported(span, &format!("`{spec}` has no value here"));
        (camel(spec), false)
    }

    /// What was printed reads the local with this TypeScript name.
    pub fn reads(&mut self, name: &str) {
        if !self.read.contains(name) {
            self.read.insert(name.to_string());
        }
    }

    /// `const name = value;`, the name the printer's own.
    pub fn hold(&mut self, name: &str, value: &str, ty: Option<&LTy>) -> String {
        let name = self.locals.fresh(&camel(name));
        let ty = ty.map_or_else(String::new, |t| format!(": {}", self.out.type_text(t)));
        self.line(format!("const {name}{ty} = {value};"));
        name
    }

    /// The value that a `match` looks at, under a name.
    fn hold_subject(&mut self, value: &str, ty: &LTy) -> String {
        let ty = self.is_circular(value).then_some(ty);
        self.hold("subject", value, ty)
    }

    /// `w`, the world.
    fn world(&mut self, span: Span) -> &'static str {
        self.world_used = true;
        if !self.world {
            self.out.unsupported(span, "reading the world where none is in scope: a constant, a claim or a default");
        }
        "w"
    }

    // ---- checks ----

    /// The value, checked against `check` where something in the type can say no. `made` is what the value is.
    pub fn checked(&mut self, check: &DTy, made: Option<&ExprKind>, value: String) -> String {
        if made.is_some_and(|made| is_so_by_making(check, made)) || self.out.plan.facts.check_is_trivial(check) {
            return value;
        }
        // The value that stands for the type of a function does not say of which.
        let of = if has_function(check) { format!("<{}>", self.out.declared_text(check)) } else { String::new() };
        let check = self.out.declared_value(check);
        format!("{}{of}({check}, {value})", self.out.rt("check"))
    }
}

fn has_function(t: &DTy) -> bool {
    matches!(t, DTy::Func(..)) || t.inside().into_iter().any(has_function)
}

/// Whether what `made` gives is of the type for how it is made: a constructor of that very type has checked it, or it
/// holds nothing.
fn is_so_by_making(check: &DTy, made: &ExprKind) -> bool {
    match (check, made) {
        (DTy::Named(t), ExprKind::Construct { ty, .. }) => t == ty,
        (DTy::Option(_), ExprKind::None) => true,
        (DTy::List(_), ExprKind::List(xs)) | (DTy::Set(_), ExprKind::SetOf(xs)) => xs.is_empty(),
        (DTy::Map(..), ExprKind::MapOf(xs)) => xs.is_empty(),
        _ => false,
    }
}

/// An expression where a statement or the body of an arrow function may stand: one that starts with `{` would be read
/// as a block.
pub fn guarded(text: &str) -> String {
    if text.starts_with('{') { format!("({text})") } else { text.to_string() }
}

/// `if (cond) {`, for conditions that must all hold.
fn all_of(conds: Vec<Text>) -> Text {
    match <[Text; 1]>::try_from(conds) {
        Ok([one]) => one,
        Err(none) if none.is_empty() => Text::atom("true"),
        Err(many) => Text::new(many.iter().map(|c| c.at(prec::AND)).collect::<Vec<_>>().join(" && "), prec::AND),
    }
}
