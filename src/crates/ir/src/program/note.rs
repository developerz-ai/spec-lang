//! Notes: what a library's or a program's own says, and each use of one with its arguments.

use super::DeclInfo;
use crate::expr::Expr;
use crate::ids::{FnId, NoteId};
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
        let params: Vec<String> = self.params.iter().map(|p| format!("{}: {}", p.name, p.ty)).collect();
        let at = if self.is_trigger() { "" } else { "@" };
        format!("{at}{}({})", self.info.name, params.join(", "))
    }
}

#[derive(Clone, Debug)]
pub struct NoteParam {
    pub name: String,
    pub ty: NoteTy,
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
    /// A sum declared by the library: `type Store = file(path: Text);`.
    Choice {
        name: String,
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
            NoteTy::Value(ty) => Some(ty),
            NoteTy::Expr(ty) => ty.as_ref(),
            NoteTy::List(of) => of.declared(),
            NoteTy::Text | NoteTy::Int | NoteTy::Bool | NoteTy::Range { .. } | NoteTy::Choice { .. } | NoteTy::Name => {
                None
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct NoteVariant {
    pub name: String,
    pub params: Vec<(String, NoteTy)>,
}

impl std::fmt::Display for NoteTy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NoteTy::Text => write!(f, "Text"),
            NoteTy::Int => write!(f, "Int"),
            NoteTy::Bool => write!(f, "Bool"),
            NoteTy::Range { lo, hi, unit } => {
                let u = unit.as_deref().unwrap_or("");
                write!(f, "{lo}{u}..={hi}{u}")
            }
            NoteTy::Choice { name, .. } => write!(f, "{name}"),
            NoteTy::Name => write!(f, "a name"),
            NoteTy::Value(_) => write!(f, "a constant"),
            NoteTy::Expr(_) => write!(f, "an expression"),
            NoteTy::List(of) => write!(f, "{of}, .."),
        }
    }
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
    /// The text as written, without escapes processed.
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
            NoteValue::Text(t) => write!(f, "\"{t}\""),
            NoteValue::Variant { name, args } if args.is_empty() => write!(f, "{name}"),
            NoteValue::Variant { name, args } => write!(f, "{name}({})", listed(args.iter().map(|a| &a.value))),
            NoteValue::Name(name) => write!(f, "{name}"),
            // Its source has the text; a value alone does not.
            NoteValue::Value(_) | NoteValue::Expr(_) => write!(f, "<expression>"),
            NoteValue::List(items) => write!(f, "{}", listed(items.iter())),
        }
    }
}
