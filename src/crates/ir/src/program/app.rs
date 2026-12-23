//! Apps: what a program exposes, and for which target.

use super::DeclInfo;
use crate::ids::*;
use crate::library::{AppField, NoteUse};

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
        out.extend(self.fields.iter().map(|f| f.decl));
        out
    }

    /// The library note `name`, if written.
    pub fn note(&self, name: &str) -> Option<&NoteUse> {
        self.notes.iter().find(|n| n.name == name)
    }

    /// The declaration the shape parameter `name` names.
    pub fn field(&self, name: &str) -> Option<DeclRef> {
        self.fields.iter().find(|f| f.name == name).map(|f| f.decl)
    }
}
