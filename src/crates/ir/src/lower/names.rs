//! What a bare name, or `module.member`, means in a body, and the record of it.
//! A way to resolve a word that does not end in [`Lowerer::record`] is one a rename does not reach.

use super::Lowerer;
use super::cx::{Cx, Local, R};
use super::scope::{Binding, LookupError};
use crate::error::IrError;
use crate::expr::*;
use crate::ids::*;
use crate::names::{NameTarget, NameUse};
use crate::program::{ERR_TAG, OK_TAG, SOME_TAG};
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK};

/// Core names that are not declarations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Core {
    True,
    False,
    None,
    Some,
    Ok,
    Err,
    Set,
    Map,
}

fn core(name: &str) -> Option<Core> {
    Some(match name {
        "true" => Core::True,
        "false" => Core::False,
        "none" => Core::None,
        "Some" => Core::Some,
        "Ok" => Core::Ok,
        "Err" => Core::Err,
        "Set" => Core::Set,
        "Map" => Core::Map,
        _ => return None,
    })
}

/// What a bare name in an expression is.
pub(crate) enum Named {
    Local,
    Bind(Binding),
    Core(Core),
}

/// Library methods whose argument is a function: an argument that mentions
/// `it` becomes `it => argument` (card: "`it` for one unnested argument").
pub(crate) const FN_TAKING: &[&str] =
    &["filter", "map", "flat_map", "fold", "sum", "min", "max", "all", "any", "find", "position", "sort", "group_by"];

/// Methods that change a place: statements only.
pub(crate) const MUTATING: &[&str] = &["push", "insert", "remove"];

impl Lowerer {
    /// `span` is a word that means `to`.
    pub(crate) fn record(&self, span: Span, to: NameTarget) {
        self.names.borrow_mut().insert((span.file, span.lo), NameUse { span, to });
    }

    /// What `name`, the word at `span`, means in a body.
    pub(crate) fn resolve(&self, cx: &Cx, name: &str, span: Span) -> Result<Named, LookupError> {
        if let Some(local) = cx.local(name) {
            self.record(span, NameTarget::Local(local.bound));
            return Ok(Named::Local);
        }
        match self.scopes.lookup(cx.module, name) {
            Ok(b) => {
                self.record(span, b.into());
                Ok(Named::Bind(b))
            }
            Err(LookupError::Unknown) => core(name).map(Named::Core).ok_or(LookupError::Unknown),
            Err(e) => Err(e),
        }
    }

    /// The constructor a core variant name stands for.
    pub(crate) fn core_variant(&self, k: Core) -> Callee {
        match k {
            Core::Ok => Callee::Variant(self.prog.result_type, OK_TAG),
            Core::Err => Callee::Variant(self.prog.result_type, ERR_TAG),
            _ => Callee::Variant(self.prog.option_type, SOME_TAG),
        }
    }

    /// Bind a local, refusing to shadow a local or a module-level name.
    pub(crate) fn bind_local(&self, cx: &mut Cx, name: &str, mutable: bool, word: Span) -> R<()> {
        if name != "_" && (cx.is_local(name) || self.scopes.lookup(cx.module, name).is_ok()) {
            return Err(IrError::error(
                "E-NAME-SHADOW",
                word,
                format!("`{name}` is already a name here; nothing shadows, so pick another"),
            ));
        }
        self.push_local(cx, name, mutable, word);
        Ok(())
    }

    /// [`Self::bind_local`] of a name known to be free.
    pub(crate) fn push_local(&self, cx: &mut Cx, name: &str, mutable: bool, word: Span) {
        if name != "_" {
            self.record(word, NameTarget::Local(word));
        }
        cx.locals.push(Local { name: name.to_string(), mutable, ty: None, bound: word });
    }

    /// The error of a name that did not resolve.
    pub(crate) fn unresolved(&self, cx: &Cx, name: &str, span: Span, why: LookupError) -> IrError {
        match why {
            LookupError::Unknown => self.unknown_name(cx, name, span),
            LookupError::Ambiguous => {
                IrError::error("E-NAME-AMBIG", span, format!("`{name}` is both declared here and bound by `use`"))
            }
        }
    }

    pub(crate) fn unknown_name(&self, cx: &Cx, name: &str, span: Span) -> IrError {
        let mut d = IrError::error("E-NAME-UNKNOWN", span, format!("no `{name}` in scope"));
        if let Some(best) = self.nearest_name(cx, name) {
            d = d.with_edit(span, best.clone()).with_note(format!("did you mean `{best}`?"));
        }
        d
    }

    fn nearest_name(&self, cx: &Cx, name: &str) -> Option<String> {
        let locals = cx.locals.iter().map(|l| &l.name);
        nearest(name, self.module_names(cx).map(|(n, _)| n).chain(locals))
    }

    /// The variant in scope whose name is nearest to `name`.
    pub(crate) fn nearest_variant(&self, cx: &Cx, name: &str) -> Option<String> {
        nearest(name, self.module_names(cx).filter(|(_, b)| matches!(b, Binding::Variant(..))).map(|(n, _)| n))
    }

    /// What the module declares and what its `use` items bind.
    fn module_names(&self, cx: &Cx) -> impl Iterator<Item = (&String, &Binding)> {
        let own = self.scopes.own.get(cx.module.index()).into_iter().flatten();
        own.chain(self.scopes.imported.get(cx.module.index()).into_iter().flatten())
    }

    /// The module a `use`-bound name denotes, if `e` is one.
    pub(crate) fn module_of(&self, cx: &Cx, e: &ast::Expr) -> Option<ModuleId> {
        match &e.kind {
            AK::Name(n) => match self.resolve(cx, n, e.span) {
                Ok(Named::Bind(Binding::Module(m))) => Some(m),
                _ => None,
            },
            _ => None,
        }
    }

    /// A member `m.name` of a module.
    pub(crate) fn member(&self, m: ModuleId, name: &str, span: Span) -> R<Binding> {
        let b = self.scopes.member(m, name).ok_or_else(|| {
            IrError::error("E-NAME-UNKNOWN", span, format!("module {} declares no `{name}`", self.prog.module(m).name))
        })?;
        self.check_visible(b, span)?;
        self.record(span, b.into());
        Ok(b)
    }

    /// Another module's name must be `pub` (`docs/idea/30-type-rules.md` section 2).
    /// Tests (named by `@given`) and states (read by tests and laws, written
    /// only by their own rules) need no `pub`; a sum's variants follow their type.
    pub(crate) fn check_visible(&self, b: Binding, span: Span) -> R<()> {
        let d = match b {
            Binding::Decl(d @ (DeclRef::Type(_) | DeclRef::Const(_) | DeclRef::Fn(_) | DeclRef::Rule(_))) => d,
            Binding::Variant(t, _) => DeclRef::Type(t),
            _ => return Ok(()),
        };
        let info = self.prog.info(d);
        if info.is_pub {
            return Ok(());
        }
        Err(IrError::error(
            "E-NAME-PRIVATE",
            span,
            format!("`{}` is not `pub` in {}", info.name, self.prog.module(info.module).name),
        )
        .with_note(format!(
            "mark it `pub` at {}, or keep its use inside its module",
            self.prog.location(info.name_span)
        )))
    }

    /// A name or `module.member` that denotes a binding, if `e` is one.
    pub(crate) fn binding_of(&self, cx: &Cx, e: &ast::Expr) -> Option<R<Binding>> {
        match &e.kind {
            AK::Name(n) => match self.resolve(cx, n, e.span) {
                Ok(Named::Bind(b)) => Some(Ok(b)),
                Err(LookupError::Ambiguous) => Some(Err(self.unresolved(cx, n, e.span, LookupError::Ambiguous))),
                _ => None,
            },
            AK::Field(recv, name) => self.module_of(cx, recv).map(|m| self.member(m, &name.name, name.span)),
            _ => None,
        }
    }
}

/// The candidate at most two edits from `name`, the first of equals in the alphabet.
fn nearest<'a>(name: &str, candidates: impl Iterator<Item = &'a String>) -> Option<String> {
    candidates
        .map(|c| (edit_distance(c, name), c))
        .filter(|(d, c)| *d <= 2 && *d < c.len())
        .min()
        .map(|(_, c)| c.clone())
}

fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let sub = prev[j] + usize::from(ca != *cb);
            cur.push(sub.min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}
