//! What a bare name, or `module.member`, means in a body, and the record of it.
//! A way to resolve a word that does not end in [`Lowerer::record`] is one a rename does not reach.

use super::Lowerer;
use super::core::CORE;
use super::cx::{Cx, Local, R};
use super::scope::{Binding, LookupError};
use super::theirs::{Ours, called, ours};
use crate::core::CoreHead;
use crate::error::IrError;
use crate::expr::*;
use crate::ids::*;
use crate::name::Name;
use crate::names::{NameTarget, NameUse};
use crate::num::Word;
use crate::program::{ERR_TAG, OK_TAG, SOME_TAG, TypeDef};
use crate::ty::{Bound, Ty};
use spec_lang_diag::{Edit, idea_elsewhere};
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
    Token,
    Set,
    Map,
    Id,
}

fn core(name: &str) -> Option<Core> {
    Some(match name {
        "true" => Core::True,
        "false" => Core::False,
        "none" => Core::None,
        "Some" => Core::Some,
        "Ok" => Core::Ok,
        "Err" => Core::Err,
        "Token" => Core::Token,
        "Set" => Core::Set,
        "Map" => Core::Map,
        "Id" => Core::Id,
        _ => return None,
    })
}

/// What a bare name in an expression is.
pub(crate) enum Named {
    Local,
    Bind(Binding),
    Core(Core),
}

/// Names of a module that an error lists.
const NAMED: usize = 8;

impl Lowerer {
    /// `span` is a word that means `to`.
    pub(crate) fn record(&self, span: Span, to: NameTarget) {
        if self.is_recorded(span) {
            self.names.borrow_mut().insert((span.file, span.lo), NameUse { span, to });
        }
    }

    /// `span` is a word that means a type of the language, and not what `m` has of that name.
    pub(crate) fn record_language(&self, m: ModuleId, name: &str, span: Span) {
        if self.is_recorded(span) && self.in_module(m, name, span) != Err(LookupError::Unknown) {
            self.of_language.borrow_mut().insert((span.file, span.lo));
        }
    }

    /// The words of core's own files are no names of the program, and one line of a template means another thing for each
    /// use of the kind (`template.rs` has what is the same).
    fn is_recorded(&self, span: Span) -> bool {
        !self.core && self.of_use.is_none_or(|file| file == span.file)
    }

    /// The module whose names the word at `span` means, in a declaration of `m`: the one it is written in.
    pub(crate) fn home(&self, m: ModuleId, span: Span) -> ModuleId {
        self.homes.get(&span.file).copied().unwrap_or(m)
    }

    /// What `name`, the word at `span`, is at the level of modules, in a declaration of `m`.
    pub(crate) fn lookup(&self, m: ModuleId, name: &str, span: Span) -> Result<Binding, LookupError> {
        self.scopes.lookup(self.home(m, span), name)
    }

    /// What `name`, the word at `span`, means in a body.
    pub(crate) fn resolve(&self, cx: &Cx, name: &str, span: Span) -> Result<Named, LookupError> {
        if let Some(local) = cx.local(name, span) {
            self.record(span, NameTarget::Local(local.bound));
            return Ok(Named::Local);
        }
        match self.in_module(cx.module, name, span) {
            Ok(b) => {
                self.record(span, b.into());
                Ok(Named::Bind(b))
            }
            Err(LookupError::Unknown) => {
                let declared = || self.core_decl(name).inspect(|d| self.record(span, NameTarget::Decl(*d)));
                let bind = || declared().map(|d| Named::Bind(Binding::Decl(d)));
                core(name).map(Named::Core).or_else(bind).ok_or(LookupError::Unknown)
            }
            Err(e) => Err(e),
        }
    }

    /// `now`: a function, a rule or a constant that core offers. It loses to every other name.
    pub(crate) fn core_decl(&self, name: &str) -> Option<DeclRef> {
        let Some(Binding::Decl(d)) = self.scopes.member(CORE, name) else { return None };
        let offered = matches!(d, DeclRef::Fn(_) | DeclRef::Const(_) | DeclRef::Rule(_));
        (offered && self.prog.info(d).is_pub).then_some(d)
    }

    /// The value parameter `name` of the declaration, the `n` of `[n: Int]`, by its place among the type parameters.
    pub(crate) fn value_param(&self, name: &str) -> Option<(u32, Span)> {
        let at = self.generics.iter().position(|g| g.name == name && g.bound == Bound::Int)?;
        Some((next_id(at), self.generics[at].span))
    }

    /// What `name` means in a module; between the braces of a type, the declarations beside it too.
    fn in_module(&self, m: ModuleId, name: &str, span: Span) -> Result<Binding, LookupError> {
        let beside = self.owner.and_then(|t| self.prog.member(t, name)).map(Binding::Decl);
        match (beside, self.lookup(m, name, span)) {
            (None, found) => found,
            (Some(member), Err(LookupError::Unknown)) => Ok(member),
            (Some(_), _) => Err(LookupError::Ambiguous),
        }
    }

    /// `floor` in `a.div(b, floor)`: a variant of a sum of core, where the parameter `ty` has that sum. There it comes
    /// before any other name; a program's own `state floor` is read everywhere else.
    pub(crate) fn core_choice(&self, ty: &Ty, word: &ast::Expr) -> Option<Expr> {
        let (Ty::Named(t, _), AK::Name(name)) = (ty, &word.kind) else { return None };
        let decl = self.prog.types.get(t.index()).filter(|d| self.prog.is_core(&d.info))?;
        let TypeDef::Sum(variants) = &decl.def else { return None };
        let tag = next_id(variants.iter().position(|v| v.name == *name && v.fields.is_empty())?);
        self.record(word.span, NameTarget::Variant(*t, tag));
        Some(Expr::new(ExprKind::Variant { ty: *t, tag }, word.span))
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
    pub(crate) fn bind_local(&self, cx: &mut Cx, name: &str, mutable: bool, word: Span) -> R<Name> {
        let own = || match self.in_module(cx.module, name, word).ok()? {
            Binding::Decl(d) => Some(Some(self.prog.info(d).name_span)),
            _ => Some(None),
        };
        let param = || self.value_param(name).map(|(_, at)| Some(at));
        if name != "_"
            && let Some(first) = cx.local(name, word).map(|l| Some(l.bound)).or_else(param).or_else(own)
        {
            let what = format!("`{name}` is already a name here; nothing shadows, so pick another");
            let d = IrError::error("E-NAME-SHADOW", word, what);
            return Err(match first {
                Some(at) => d.with_note(format!("it is declared at {}", self.prog.location(at))),
                None => d,
            });
        }
        Ok(self.push_local(cx, name, mutable, word))
    }

    /// [`Self::bind_local`] of a name known to be free. Gives what the local is called from here on: the template of a
    /// kind and a use of it do not see each other's locals, and behind this stage a name in a body is one local.
    pub(crate) fn push_local(&self, cx: &mut Cx, name: &str, mutable: bool, word: Span) -> Name {
        let mut is = Name::new(name);
        if name != "_" {
            self.record(word, NameTarget::Local(word));
            if cx.locals.iter().any(|l| l.name == name && l.bound.file != word.file) {
                is = Name::new(&format!("${name}{}", cx.locals.len()));
            }
        }
        cx.locals.push(Local { name: name.to_string(), is, mutable, ty: None, bound: word });
        is
    }

    /// The error of a name that did not resolve.
    pub(crate) fn unresolved(&self, cx: &Cx, name: &str, span: Span, why: LookupError) -> IrError {
        match why {
            LookupError::Unknown => self.unknown_name(cx, name, span),
            LookupError::Ambiguous => {
                let what = match self.owner.filter(|t| self.prog.member(*t, name).is_some()) {
                    Some(t) => {
                        format!("`{name}` is a member of `{}` and a name of the module", self.prog.ty(t).info.name)
                    }
                    None => format!("`{name}` is both declared here and bound by `use`"),
                };
                IrError::error("E-NAME-AMBIG", span, what)
            }
        }
    }

    /// A call of `name`, which means nothing here: `sum(xs)`, `Math.max(a, b)`.
    pub(crate) fn unknown_call(&self, cx: &Cx, name: &str, word: Span, args: &[ast::Arg], span: Span) -> IrError {
        let given: Vec<&str> = args.iter().map(|a| self.prog.snippet(a.value.span)).collect();
        match called(name, &given).filter(|_| args.iter().all(|a| a.name.is_none())) {
            Some((text, says)) => {
                let d = IrError::error("E-NAME-UNKNOWN", word, format!("no `{name}` in scope"));
                d.with_edit(span, text).with_note(says)
            }
            None => {
                let d = self.unknown_name(cx, name, word);
                let is_type = |name: &str| CoreHead::named(name).is_some() || Word::named(name).is_some();
                if !is_type(name) && !ours(name).and_then(|o| o.word).is_some_and(is_type) {
                    return d;
                }
                IrError::error(d.code, word, d.message).with_note(
                    "no type is called: a value becomes one of another by a member, `n.float`, `x.round(half_even)`, and \
                     in a text by braces, `\"{n}\"`",
                )
            }
        }
    }

    pub(crate) fn unknown_name(&self, cx: &Cx, name: &str, span: Span) -> IrError {
        let mut d = IrError::error("E-NAME-UNKNOWN", span, format!("no `{name}` in scope"));
        if let Some(Ours { word, says }) = ours(name) {
            d = d.with_note(says);
            return if let Some(word) = word { d.with_edit(span, word) } else { d };
        }
        if let Some(best) = self.nearest_name(cx, name) {
            d = d.with_edit(span, best.clone()).with_note(format!("did you mean `{best}`?"));
        } else if let Some(idea) = idea_elsewhere(name) {
            d = d.with_note(idea.says);
        }
        d
    }

    fn nearest_name(&self, cx: &Cx, name: &str) -> Option<String> {
        let locals = cx.locals.iter().map(|l| &l.name);
        // A part of a use, `Taken.status`, is one of no kind's use by a slip.
        nearest(name, self.module_names(cx).map(|(n, _)| n).filter(|n| !n.contains('.')).chain(locals))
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
        let b = self.scopes.member(m, name).ok_or_else(|| self.no_member_of(m, name, span))?;
        self.check_visible(b, span)?;
        self.record(span, b.into());
        Ok(b)
    }

    fn no_member_of(&self, m: ModuleId, name: &str, span: Span) -> IrError {
        let module = &self.prog.module(m).name;
        let d = IrError::error("E-NAME-UNKNOWN", span, format!("module {module} declares no `{name}`"));
        let names = || self.scopes.own.get(m.index()).into_iter().flatten().map(|(n, _)| n);
        if let Some(best) = nearest(name, names()) {
            return d.with_edit(span, best.clone()).with_note(format!("did you mean `{best}`?"));
        }
        let some: Vec<String> = names().take(NAMED).map(|n| format!("`{n}`")).collect();
        match names().count() {
            0 => d,
            n if n > NAMED => d.with_note(format!("it has {} and {} more", some.join(", "), n - NAMED)),
            _ => d.with_note(format!("it has {}", some.join(", "))),
        }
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
        let owner = &self.prog.module(info.module).name;
        let e = IrError::error("E-NAME-PRIVATE", span, format!("`{}` is not `pub` in {owner}", info.name));
        // A library is not the author's to change.
        let kind = self.prog.ast_of(d).filter(|_| self.prog.module(info.module).library.is_none()).map(|t| t.kind.span);
        let inside = format!("only {owner} names it, so what needs it is written there");
        Err(match kind {
            Some(at) => {
                let begin = Edit { span: Span::new(at.file, at.lo, at.lo), text: "pub ".into() };
                let does = format!("`pub` lets other modules name it, {}", self.prog.location(info.name_span));
                e.with_alternative(does, vec![begin]).with_alternative(inside, Vec::new())
            }
            None => e.with_note(inside),
        })
    }

    /// A name or `module.member` that denotes a binding, if `e` is one.
    pub(crate) fn binding_of(&self, cx: &Cx, e: &ast::Expr) -> Option<R<Binding>> {
        match &e.kind {
            AK::Name(n) => match self.resolve(cx, n, e.span) {
                Ok(Named::Bind(b)) => Some(Ok(b)),
                Err(LookupError::Ambiguous) => Some(Err(self.unresolved(cx, n, e.span, LookupError::Ambiguous))),
                _ => None,
            },
            AK::Field(recv, name) => match self.module_of(cx, recv) {
                Some(m) => Some(self.member(m, &name.name, name.span)),
                None => self.of_type(cx, recv, name).or_else(|| self.part_of(cx, recv, name)),
            },
            _ => None,
        }
    }

    /// `s.before.Orders.kept`: what stands before a state that is a part of a use, and the whole name of that. Nothing else
    /// has a name with a dot.
    pub(crate) fn state_in_world<'a>(&self, recv: &'a ast::Expr, last: &ast::Ident) -> Option<(&'a ast::Expr, String)> {
        let is_state = |name: &str| {
            let mut found = self.scopes.own.iter().filter_map(|names| names.get(name));
            found.any(|b| matches!(b, Binding::Decl(DeclRef::State(_))))
        };
        let (mut at, mut name) = (recv, last.name.clone());
        while let AK::Field(of, word) = &at.kind {
            name = format!("{}.{name}", word.name);
            if is_state(&name) {
                return Some((of, name));
            }
            at = of;
        }
        None
    }

    /// `Taken.status`: the part of a use of a kind that has this role, if `recv` is a use and has one.
    pub(crate) fn part_of(&self, cx: &Cx, recv: &ast::Expr, role: &ast::Ident) -> Option<R<Binding>> {
        let of = match self.binding_of(cx, recv)? {
            Ok(Binding::Decl(of)) => self.prog.info(of),
            _ => return None,
        };
        // A template sees every part of its own use, `pub` or not.
        let own = self.of_use.is_some_and(|file| file != role.span.file && file == of.span.file);
        of.origin.as_ref()?;
        let part = self.scopes.member(of.module, &format!("{}.{}", of.name, role.name))?;
        self.record(role.span, part.into());
        Some(if of.module == self.home(cx.module, role.span) || own {
            Ok(part)
        } else {
            self.check_visible(part, role.span).map(|()| part)
        })
    }

    /// `Bitmap.count`: a declaration in the braces of a type, by the name of the type.
    fn of_type(&self, cx: &Cx, of: &ast::Expr, name: &ast::Ident) -> Option<R<Binding>> {
        let Binding::Decl(DeclRef::Type(t)) = self.binding_of(cx, of)?.ok()? else { return None };
        let member = Binding::Decl(self.prog.member(t, &name.name)?);
        if self.prog.ty(t).info.module != cx.module
            && let Err(private) = self.check_visible(member, name.span)
        {
            return Some(Err(private));
        }
        self.record(name.span, member.into());
        Some(Ok(member))
    }

    /// Whether `e` begins with a local or a state: what `e.push(x);` changes.
    pub(crate) fn is_place(&self, cx: &Cx, e: &ast::Expr) -> bool {
        let is_state = |b| matches!(self.scopes.as_value(b), Binding::Decl(DeclRef::State(_)));
        match &e.kind {
            AK::Name(n) => match self.resolve(cx, n, e.span) {
                Ok(Named::Local) => true,
                Ok(Named::Bind(b)) => is_state(b),
                _ => false,
            },
            AK::Field(recv, name) => match (self.module_of(cx, recv), self.part_of(cx, recv, name)) {
                (Some(m), _) => self.scopes.member(m, &name.name).is_some_and(is_state),
                (None, Some(part)) => part.is_ok_and(is_state),
                (None, None) => self.is_place(cx, recv),
            },
            AK::Index(recv, _) => self.is_place(cx, recv),
            _ => false,
        }
    }
}

/// The candidate at most two slips from `name`, one when it is short, and the first of equals in the alphabet. Of the
/// letters of `name` one at least is right: nothing is near to `x`.
pub fn nearest<'a, T: AsRef<str> + ?Sized + 'a>(name: &str, candidates: impl Iterator<Item = &'a T>) -> Option<String> {
    let far = if name.chars().count() < 5 { 1 } else { 2 };
    let near = candidates
        .map(|c| (slips(c.as_ref(), name), c.as_ref()))
        .filter(|(d, c)| *d <= far && *d < c.len().min(name.len()));
    near.min().map(|(_, c)| c.to_string())
}

/// How many letters are wrong, missing, too many, or changed places with the next.
fn slips(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut before: Vec<usize> = Vec::new();
    let mut last: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let other = last[j - 1] + usize::from(a[i - 1] != b[j - 1]);
            let mut least = other.min(last[j] + 1).min(row[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                least = least.min(before[j - 2] + 1);
            }
            row.push(least);
        }
        before = std::mem::replace(&mut last, row);
    }
    last[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_meant_is_a_slip_or_two_away() {
        let near = |name: &str, of: &str| {
            let of: Vec<String> = of.split(' ').map(str::to_string).collect();
            nearest(name, of.iter()).unwrap_or_default()
        };
        assert_eq!(near("tset", "test view set"), "set", "one letter too many, before two that changed places");
        assert_eq!(near("tset", "test view"), "test");
        assert_eq!(near("cuont", "count total"), "count");
        assert_eq!(near("gaurd", "guard given"), "guard");
        assert_eq!(near("nope", "one done"), "", "half of a short word is another word");
        assert_eq!(near("x", "y"), "", "a letter for a letter is no likeness");
        assert_eq!(slips("ünter", "unter"), 1);
    }
}
