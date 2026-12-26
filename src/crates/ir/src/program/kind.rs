//! Kinds a library or a module declares, and what each use of a word became (`docs/idea/09-vocabularies.md`).

use super::{DeclInfo, NoteUse, Program, TypeDef};
use crate::ids::{DeclRef, FnId, KindId, ModuleId, TypeId};
use crate::ty::Ty;
use spec_lang_diag::Diag;
use spec_lang_syntax::Span;

/// The part of a kind that says an error in words, `Taken.cause`.
const SENTENCE: &str = "cause";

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

/// One declaration of the source that stands for more than itself: a use of a kind, or one with a note that has a template.
#[derive(Debug)]
pub struct Expansion {
    /// The kind it is a use of; `None` for a declaration of a kind of the language.
    pub of: Option<KindId>,
    /// The word it is declared with: `error`, `state`.
    pub word: String,
    /// Where it is used.
    pub module: ModuleId,
    /// What it declares: `Taken`.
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

    /// The notes that a kind reads and leaves on none of the parts of a use, asked of one of these: the use's own, or the
    /// first.
    pub fn notes_read(&self, d: DeclRef) -> &[NoteUse] {
        let of = |x: &&Expansion| x.decl().or(x.parts.first().map(|(_, part)| *part)) == Some(d);
        self.expansion(d).filter(of).map_or(&[], |x| &x.notes)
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

    /// What a part came of, as the source has it: `error Taken`, or `@retain on lines` for one that a note stands for.
    pub fn part_of(&self, d: DeclRef) -> Option<String> {
        let (x, origin) = (self.expansion(d).filter(|_| self.is_part(d))?, self.info(d).origin.as_ref()?);
        Some(match origin.word.starts_with('@') {
            true => format!("{} on {}", origin.word, x.name),
            false => format!("{} {}", x.word, x.name),
        })
    }

    /// The declaration that a use of a kind has in this role.
    pub fn role(&self, d: DeclRef, role: &str) -> Option<DeclRef> {
        self.expansion(d)?.parts.iter().find(|(r, _)| r == role).map(|(_, d)| *d)
    }

    /// The sentence of an error, `Taken.cause`, which whoever is refused is told: what the kind that declares it has under
    /// that name, made of the data in the order of its fields. A plain type that a `fail` raises has none.
    pub fn sentence(&self, error: TypeId) -> Option<FnId> {
        let (TypeDef::Record(fields), Some(DeclRef::Fn(f))) =
            (&self.ty(error).def, self.role(DeclRef::Type(error), SENTENCE))
        else {
            return None;
        };
        let d = self.func(f);
        let of_data = d.params.iter().map(|x| &x.name).eq(fields.iter().map(|x| &x.name));
        (of_data && matches!(d.result, Some(Ty::Text))).then_some(f)
    }

    /// The error whose sentence `f` is.
    pub fn error_told_by(&self, f: FnId) -> Option<TypeId> {
        let Some(DeclRef::Type(error)) = self.expansion(DeclRef::Fn(f))?.decl() else { return None };
        (self.sentence(error) == Some(f)).then_some(error)
    }

    /// An error inside what a use of a kind stands for is about the use: whoever wrote that never saw the template. It
    /// goes to the name of the use, and a note says which line of the template it is.
    pub fn blame(&self, e: &mut Diag) {
        let (Some(at), Some(name)) = (e.span, &e.decl) else { return };
        let of = self.expansions.iter().filter(|x| x.site.file != at.file).find_map(|x| {
            let part = x.parts.iter().map(|(_, d)| *d).find(|d| self.qualified(self.info(*d)) == *name)?;
            Some((x, self.part_of(part).unwrap_or_else(|| format!("{} {}", x.word, x.name))))
        });
        let Some((of, words)) = of else { return };
        e.notes.push(format!("`{words}` stands for `{}` at {}", self.snippet(at), self.location(at)));
        e.span = Some(of.name_span);
    }
}
