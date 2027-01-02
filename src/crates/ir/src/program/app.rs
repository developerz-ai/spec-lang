//! Apps: what a program exposes, and for which target.

use super::{DeclInfo, NoteUse, Program, Trigger};
use crate::ids::*;
use spec_lang_syntax::Span;

/// `app Name(rules: [...])`, or an app with a library's shape, with its notes.
#[derive(Debug)]
pub struct AppDecl {
    pub info: DeclInfo,
    /// The rules it exposes.
    pub rules: Vec<RuleId>,
    /// `@target(rust)`.
    pub target: Option<String>,
    /// Notes of its libraries, in written order: `@bin("todo")`, `@window(960, 540, "Skyhop")`.
    pub notes: Vec<NoteUse>,
    /// The library whose app shape it has (`game`), if any.
    pub shape: Option<String>,
    /// The shape's parameters, in the shape's order: `start: world.start`.
    pub fields: Vec<AppField>,
}

impl AppDecl {
    /// Every declaration the app names: its rules, and its fields.
    pub fn named(&self) -> Vec<DeclRef> {
        let mut out: Vec<DeclRef> = self.rules.iter().map(|r| DeclRef::Rule(*r)).collect();
        out.extend(self.fields.iter().flat_map(|f| f.decls.iter().copied()));
        out
    }

    /// The library note `name`, if written.
    pub fn note(&self, name: &str) -> Option<&NoteUse> {
        self.notes.iter().find(|n| n.name == name)
    }

    /// The one declaration the shape parameter `name` names.
    pub fn field(&self, name: &str) -> Option<DeclRef> {
        self.fields.iter().find(|f| f.name == name)?.decls.first().copied()
    }
}

/// One parameter of an app that has a library's shape: `tick: world.step`.
#[derive(Clone, Debug)]
pub struct AppField {
    pub name: String,
    /// One, or as many as a list names.
    pub decls: Vec<DeclRef>,
    pub span: Span,
}

/// `app Game(start: rule, @on(tick) tick: rule, input: fn, ...)` in a vocabulary: what an app takes in a module that
/// uses the library.
#[derive(Clone, Debug)]
pub struct AppShape {
    pub library: String,
    pub name: String,
    pub params: Vec<ShapeParam>,
}

#[derive(Clone, Debug)]
pub struct ShapeParam {
    pub name: String,
    /// The kinds of declaration it may name: `rule`, or `rule` and `query`.
    pub kinds: Vec<String>,
    /// Those of these that a library declares: `services: [service]`.
    pub words: Vec<KindId>,
    /// A list of them.
    pub many: bool,
    pub required: bool,
    /// What it names is called from outside, so it says who may (`@access`).
    pub exposed: bool,
    /// `@on(tick)`: the rule it names carries this trigger of the library.
    pub trigger: Option<String>,
}

impl Program {
    /// The trigger of `d` that somebody outside pulls, as it is written.
    pub fn pulled(&self, d: DeclRef) -> Option<String> {
        self.triggers(d).iter().find_map(|t| match t {
            Trigger::Word { word, timer: None } => Some(format!("`@on({})`", self.snippet(word.span))),
            Trigger::Word { .. } | Trigger::Event { .. } => None,
        })
    }

    /// What lets the outside call `d`: a trigger that somebody pulls, or an app that offers it. A timer and an event have
    /// no caller.
    pub fn door(&self, d: DeclRef) -> Option<String> {
        let offers = |a: &&AppDecl| a.named().contains(&d);
        self.pulled(d).or_else(|| self.apps.iter().find(offers).map(|a| format!("the app `{}`", a.info.name)))
    }
}
