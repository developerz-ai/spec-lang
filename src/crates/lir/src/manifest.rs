//! An app's manifest: plain data a library's runtime reads. Nothing here
//! knows a library: notes, triggers and shape parameters pass through.

use crate::node::Expr;
use spec_lang_ir::{ConstId, EventId, FlowId, FnId, RuleId, StateId, TypeId};
use spec_lang_syntax::Span;

/// A library's note or trigger with constant arguments: `bin("todo")`,
/// `store(file(".todo.json"))`, `cli("add")`, `tick(60Hz)`.
#[derive(Clone, Debug)]
pub struct Note {
    /// The library that declares it (`cli`).
    pub library: String,
    pub name: String,
    /// Every parameter, in declared order.
    pub args: Vec<NoteArg>,
}

#[derive(Clone, Debug)]
pub struct NoteArg {
    pub param: String,
    pub value: NoteValue,
}

#[derive(Clone, Debug)]
pub enum NoteValue {
    Int(i128),
    /// The text itself, without the escapes it is written with.
    Text(String),
    /// A whole number with a unit: `60Hz`.
    Quantity {
        value: i128,
        unit: String,
    },
    /// A variant of a library type: `file(".todo.json")`.
    Variant {
        name: String,
        args: Vec<NoteArg>,
    },
    Bool(bool),
    /// A name of the library's own: `client`.
    Name(String),
    List(Vec<NoteValue>),
    /// A constant or an expression over the parameters of the declaration.
    Expr(Box<Expr>),
}

/// A declaration an app or a use of a kind names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    Rule(RuleId),
    Fn(FnId),
    Type(TypeId),
    Const(ConstId),
    State(StateId),
    Event(EventId),
    Flow(FlowId),
}

/// One use of a kind: its declarations by role, `""` for the one named as the use.
#[derive(Clone, Debug)]
pub struct KindUse {
    pub library: String,
    pub kind: String,
    pub name: String,
    pub notes: Vec<Note>,
    pub decls: Vec<(String, Named)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppParam {
    pub name: String,
    pub decls: Vec<Named>,
}

/// One `app`.
#[derive(Clone, Debug)]
pub struct Manifest {
    pub name: String,
    pub qualified: String,
    pub module: String,
    /// `@target(x)`: which printer builds it.
    pub target: Option<String>,
    /// The library whose app shape it has, if any.
    pub shape: Option<String>,
    /// Its libraries' notes, in written order.
    pub notes: Vec<Note>,
    /// `rules: [...]`, then the shape's parameters in the shape's order.
    pub params: Vec<AppParam>,
    /// Where it is declared.
    pub span: Span,
    /// Every rule a named declaration can reach through calls, defaults and
    /// checks, the named ones included, in id order. Their parameters, types, defaults,
    /// triggers and notes are in [`crate::Lir::rules`].
    pub rules: Vec<RuleId>,
}

impl Manifest {
    /// The rules that somebody outside can call, by a trigger of theirs: those that the app names. Of one that it only
    /// reaches, [`Manifest::rules`], a trigger says nothing.
    pub fn named_rules(&self) -> impl Iterator<Item = RuleId> {
        let decls = self.params.iter().flat_map(|p| &p.decls);
        decls.filter_map(|d| if let Named::Rule(r) = d { Some(*r) } else { None })
    }

    /// Whether it is one of [`Manifest::named_rules`].
    pub fn names(&self, rule: RuleId) -> bool {
        self.named_rules().any(|r| r == rule)
    }
}
