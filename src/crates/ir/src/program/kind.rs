//! Kinds a library or a module declares, and what each use of a word became (`docs/idea/09-vocabularies.md`).

use super::{DeclInfo, NoteUse, Program};
use crate::ids::{DeclRef, ModuleId};
use crate::ty::Ty;
use spec_lang_diag::Diag;
use spec_lang_syntax::Span;

/// `kind query[T](..) -> T { ... }`.
#[derive(Debug)]
pub struct KindSig {
    pub info: DeclInfo,
    /// A use has `( )`.
    pub data: bool,
    pub body: BodyRule,
}

/// What a use may write after `=`.
#[derive(Clone, Debug)]
pub enum BodyRule {
    None,
    /// `-> Text`.
    Of(Ty),
    /// `kind query[T](..) -> T`: a type of the use's own.
    Own,
}

/// One use of a kind, or of a note with a template.
#[derive(Debug)]
pub struct Expansion {
    /// The kind or the note it is a use of.
    pub of: DeclRef,
    /// Who declares that: a library, or a module of the program.
    pub library: String,
    pub word: String,
    /// Where it is used.
    pub module: ModuleId,
    /// What the use declares: `Taken`.
    pub name: String,
    pub site: Span,
    pub name_span: Span,
    /// Each role and its declaration, in template order.
    pub parts: Vec<(String, DeclRef)>,
    /// The notes the kind reads.
    pub notes: Vec<NoteUse>,
}

impl Expansion {
    /// The declaration that the use is called by: the one named as it is, the type where a state has that name too.
    pub fn decl(&self) -> Option<DeclRef> {
        let named = || self.parts.iter().filter(|(role, _)| role.is_empty()).map(|(_, d)| *d);
        named().find(|d| matches!(d, DeclRef::Type(_))).or_else(|| named().next())
    }
}

impl Program {
    /// The use of a kind that `d` came of; `None` when it is written as it is.
    pub fn expansion(&self, d: DeclRef) -> Option<&Expansion> {
        self.expansions.get(self.info(d).origin.as_ref()?.expansion.index())
    }

    /// Whether one use of a kind stands for both.
    pub(crate) fn one_use(&self, a: DeclRef, b: DeclRef) -> bool {
        let of = |d| self.info(d).origin.as_ref().map(|o| o.expansion);
        of(a).is_some() && of(a) == of(b)
    }

    /// Whether `d` has a role in a use of a kind, `Taken.status`, or is the state that is called as the type of the use
    /// is: the source has it nowhere, only the use.
    pub fn is_part(&self, d: DeclRef) -> bool {
        self.expansion(d).is_some_and(|x| x.decl() != Some(d))
    }

    /// The word that the source declares `d` with: `rule`, `task`, and `error` for what a use of that kind declares.
    pub fn written_kind(&self, d: DeclRef) -> &str {
        self.expansion(d).map_or(self.kind_of(d), |x| &x.word)
    }

    /// The declaration that a use of a kind has in this role.
    pub fn role(&self, d: DeclRef, role: &str) -> Option<DeclRef> {
        self.expansion(d)?.parts.iter().find(|(r, _)| r == role).map(|(_, d)| *d)
    }

    /// An error inside what a use of a kind stands for is about the use: whoever wrote that never saw the template. It
    /// goes to the name of the use, and a note says which line of the template it is.
    pub fn blame(&self, e: &mut Diag) {
        let (Some(at), Some(name)) = (e.span, &e.decl) else { return };
        let of = self.expansions.iter().find(|x| {
            let mut parts = x.parts.iter().map(|(_, d)| self.qualified(self.info(*d)));
            x.site.file != at.file && parts.any(|part| part == *name)
        });
        let Some(of) = of else { return };
        let (word, line) = (&of.word, self.location(at));
        e.notes.push(format!("`{word} {}` stands for `{}` at {line}", of.name, self.snippet(at)));
        e.span = Some(of.name_span);
    }
}
