//! Notes: what a library's or a program's own says, and each use of one with its arguments.

use super::DeclInfo;
use crate::expr::Expr;
use crate::ids::{FnId, NoteId};
use crate::lower::text::quote;
use crate::native::Native;
use crate::ty::Ty;
use spec_lang_syntax::Span;

/// `@allows(app) note window(width: 1..=16384, height: 1..=16384, title: Text);`
#[derive(Clone, Debug)]
pub struct NoteSig {
    pub info: DeclInfo,
    /// The kinds it may stand on; `on` for a trigger inside `@on(...)`. `field`, `param`, `child`, `module`, `note` and
    /// `kind` are places too.
    pub allows: Vec<String>,
    pub params: Vec<NoteParam>,
    pub meaning: Meaning,
    /// `@repeats`: one declaration may carry it more than once.
    pub repeats: bool,
}

/// What gives a note its meaning.
#[derive(Clone, Debug)]
pub enum Meaning {
    /// A library's runtime, or a template that reads it.
    Data,
    /// `{ children }`: it stands for declarations.
    Template,
    /// `= next_every`: a trigger that falls due by itself. `next(after, args..)` is the first due time later than
    /// `after`.
    Timer(FnId),
    Native(Native),
}

impl NoteSig {
    /// Whether it may stand inside `@on(...)`.
    pub fn is_trigger(&self) -> bool {
        self.allows.iter().any(|a| a == "on")
    }

    /// `@window(width: 1..=16384, height: 1..=16384, title: Text)`, for messages.
    pub fn form(&self) -> String {
        let at = if self.is_trigger() { "" } else { "@" };
        format!("{at}{}({})", self.info.name, forms(&self.params))
    }

    /// The expressions its defaults hold, each with the type its parameter declares ([`NoteUse::typed`]).
    pub fn typed_defaults(&self) -> Vec<TypedArg<'_>> {
        let mut out = Vec::new();
        self.params
            .iter()
            .filter_map(|p| Some((p, p.default.as_ref()?)))
            .for_each(|(p, v)| v.typed(p, &p.ty, &mut out));
        out
    }
}

/// `width: 1..=16384, title: Text`.
pub(crate) fn forms(params: &[NoteParam]) -> String {
    params.iter().map(|p| p.written.as_str()).collect::<Vec<_>>().join(", ")
}

/// An expression that an argument of a note is or holds.
#[derive(Clone, Copy, Debug)]
pub struct TypedArg<'a> {
    pub param: &'a NoteParam,
    pub expr: &'a Expr,
    /// What the parameter asks for; `None`, a value of any type.
    pub ty: Option<&'a Ty>,
    /// It has a value where it is written: no parameter of the declaration is in its scope.
    pub constant: bool,
}

#[derive(Clone, Debug)]
pub struct NoteParam {
    pub name: String,
    pub ty: NoteTy,
    /// As its declaration has it: `size: 1..=500 = 50`.
    pub written: String,
    pub default: Option<NoteValue>,
}

/// The types a note parameter may have.
#[derive(Clone, Debug)]
pub enum NoteTy {
    Text,
    Int,
    Bool,
    /// `1..=16384`, or with a unit, `1Hz..=1000Hz`: a whole number in range.
    Range {
        lo: i128,
        hi: i128,
        unit: Option<String>,
    },
    /// A sum whose variants hold data a runtime can read: `type Store = file(path: Text);`.
    Choice {
        /// The sum, by its name.
        ty: Ty,
        variants: Vec<NoteVariant>,
    },
    /// A bare word.
    Name,
    /// A constant of this type, checked against its claims.
    Value(Ty),
    /// An expression over the declaration's parameters, evaluated at each call.
    Expr(Option<Ty>),
    /// Of the last parameter: it takes the arguments that are left.
    List(Box<NoteTy>),
}

impl NoteTy {
    /// The type of the program in it.
    pub fn declared(&self) -> Option<&Ty> {
        match self {
            NoteTy::Choice { ty, .. } | NoteTy::Value(ty) => Some(ty),
            NoteTy::Expr(ty) => ty.as_ref(),
            NoteTy::List(of) => of.declared(),
            NoteTy::Text | NoteTy::Int | NoteTy::Bool | NoteTy::Range { .. } | NoteTy::Name => None,
        }
    }
}

/// A variant of a [`NoteTy::Choice`], in the order of its type.
#[derive(Clone, Debug)]
pub struct NoteVariant {
    pub name: String,
    pub params: Vec<NoteParam>,
}

/// A use of a note or a trigger, its arguments checked against the
/// [`NoteSig`]: `@bin("todo")`, `cli("add")`, `tick(60Hz)`.
#[derive(Clone, Debug)]
pub struct NoteUse {
    pub note: NoteId,
    /// The library that declares it; for a program's own note, its module.
    pub library: String,
    pub name: String,
    /// In parameter order, every parameter given.
    pub args: Vec<NoteArg>,
    pub span: Span,
}

impl NoteUse {
    pub fn arg(&self, param: &str) -> Option<&NoteValue> {
        self.args.iter().find(|a| a.param == param).map(|a| &a.value)
    }

    /// The text argument `param`, if it is one.
    pub fn text(&self, param: &str) -> Option<&str> {
        match self.arg(param) {
            Some(NoteValue::Text(t)) => Some(t),
            _ => None,
        }
    }

    /// The expressions its arguments hold, each with the type that `sig`, the note's declaration, asks for there.
    pub fn typed<'a>(&'a self, sig: &'a NoteSig) -> Vec<TypedArg<'a>> {
        Self::typed_of(sig, self.args.iter())
    }

    /// Those of [`Self::typed`] that stand in its parentheses.
    pub fn typed_given<'a>(&'a self, sig: &'a NoteSig) -> Vec<TypedArg<'a>> {
        Self::typed_of(sig, self.args.iter().filter(|a| a.given))
    }

    fn typed_of<'a>(sig: &'a NoteSig, args: impl Iterator<Item = &'a NoteArg>) -> Vec<TypedArg<'a>> {
        let mut out = Vec::new();
        for a in args {
            if let Some(p) = sig.params.iter().find(|p| p.name == a.param) {
                a.value.typed(p, &p.ty, &mut out);
            }
        }
        out
    }

    /// The expressions its arguments hold.
    pub fn exprs(&self) -> impl Iterator<Item = &Expr> {
        self.args.iter().flat_map(|a| a.value.exprs())
    }

    pub(crate) fn exprs_mut(&mut self) -> impl Iterator<Item = &mut Expr> {
        self.args.iter_mut().flat_map(|a| a.value.exprs_mut())
    }
}

impl std::fmt::Display for NoteUse {
    /// As written, arguments by position: `bin("todo")`, `store(file(".todo.json"))`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}({})", self.name, listed(self.args.iter().map(|a| &a.value)))
    }
}

#[derive(Clone, Debug)]
pub struct NoteArg {
    pub param: String,
    pub value: NoteValue,
    /// It stands in the parentheses. Otherwise it is the default its parameter declares.
    pub given: bool,
}

#[derive(Clone, Debug)]
pub enum NoteValue {
    Int(i128),
    Bool(bool),
    /// A whole number with a unit: `60Hz`.
    Num {
        value: i128,
        unit: String,
    },
    /// The text itself, without the escapes it is written with.
    Text(String),
    /// A variant of a library type: `file(".todo.json")`.
    Variant {
        name: String,
        args: Vec<NoteArg>,
    },
    /// A bare word.
    Name(String),
    /// A constant.
    Value(Expr),
    /// An expression over the declaration's parameters.
    Expr(Expr),
    List(Vec<NoteValue>),
}

impl NoteValue {
    fn typed<'a>(&'a self, param: &'a NoteParam, ty: &'a NoteTy, out: &mut Vec<TypedArg<'a>>) {
        match (self, ty) {
            (NoteValue::Value(expr), NoteTy::Value(ty)) => {
                out.push(TypedArg { param, expr, ty: Some(ty), constant: true });
            }
            (NoteValue::Expr(expr), NoteTy::Expr(ty)) => {
                out.push(TypedArg { param, expr, ty: ty.as_ref(), constant: false });
            }
            (NoteValue::List(items), NoteTy::List(of)) => items.iter().for_each(|x| x.typed(param, of, out)),
            // A variant of a choice holds data.
            _ => {}
        }
    }

    pub(crate) fn exprs(&self) -> Vec<&Expr> {
        match self {
            NoteValue::Value(e) | NoteValue::Expr(e) => vec![e],
            NoteValue::Variant { args, .. } => args.iter().flat_map(|a| a.value.exprs()).collect(),
            NoteValue::List(items) => items.iter().flat_map(NoteValue::exprs).collect(),
            NoteValue::Int(_)
            | NoteValue::Bool(_)
            | NoteValue::Num { .. }
            | NoteValue::Text(_)
            | NoteValue::Name(_) => Vec::new(),
        }
    }

    pub(crate) fn exprs_mut(&mut self) -> Vec<&mut Expr> {
        match self {
            NoteValue::Value(e) | NoteValue::Expr(e) => vec![e],
            NoteValue::Variant { args, .. } => args.iter_mut().flat_map(|a| a.value.exprs_mut()).collect(),
            NoteValue::List(items) => items.iter_mut().flat_map(NoteValue::exprs_mut).collect(),
            NoteValue::Int(_)
            | NoteValue::Bool(_)
            | NoteValue::Num { .. }
            | NoteValue::Text(_)
            | NoteValue::Name(_) => Vec::new(),
        }
    }
}

fn listed<'a>(values: impl Iterator<Item = &'a NoteValue>) -> String {
    values.map(NoteValue::to_string).collect::<Vec<_>>().join(", ")
}

impl std::fmt::Display for NoteValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NoteValue::Int(n) => write!(f, "{n}"),
            NoteValue::Bool(b) => write!(f, "{b}"),
            NoteValue::Num { value, unit } => write!(f, "{value}{unit}"),
            NoteValue::Text(t) => write!(f, "{}", quote(t)),
            NoteValue::Variant { name, args } if args.is_empty() => write!(f, "{name}"),
            NoteValue::Variant { name, args } => write!(f, "{name}({})", listed(args.iter().map(|a| &a.value))),
            NoteValue::Name(name) => write!(f, "{name}"),
            // Its source has the text; a value alone does not.
            NoteValue::Value(_) | NoteValue::Expr(_) => write!(f, "<expression>"),
            NoteValue::List(items) => write!(f, "{}", listed(items.iter())),
        }
    }
}
