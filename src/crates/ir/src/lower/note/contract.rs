//! What a call needs, gives and touches: `@pre`, `@post`, `@guard`, `@fails`, `@uses`.

use super::NoteSpec;
use super::args::{Takes, clauses, dotted};
use crate::entries::Named;
use crate::error::IrError;
use crate::expr::{ErrorRef, Place, PlaceRoot, PlaceStep};
use crate::ids::{DeclRef, HandlerId, ModuleId};
use crate::lower::Lowerer;
use crate::lower::core::CORE;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::scope::Binding;
use crate::name::Name;
use crate::names::NameTarget;
use crate::program::{Expansion, Module};
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK};

pub(super) const SPECS: &[NoteSpec] = &[
    NoteSpec {
        name: "pre",
        takes: Takes::Clauses("condition"),
        on: &["fn", "rule", "task"],
        means_on: &[],
        repeats: false,
    },
    NoteSpec {
        name: "post",
        takes: Takes::Clauses("condition"),
        on: &["fn", "rule", "task"],
        means_on: &[],
        repeats: false,
    },
    NoteSpec {
        name: "guard",
        takes: Takes::Clauses("condition else Error"),
        on: &["rule", "task"],
        means_on: &["rule", "task"],
        repeats: true,
    },
    NoteSpec {
        name: "fails",
        takes: Takes::AnyClauses("Error"),
        on: &["fn", "rule", "task", "operation"],
        means_on: &["fn", "rule", "task", "operation"],
        repeats: false,
    },
    NoteSpec {
        name: "uses",
        takes: Takes::AnyClauses("place.read"),
        on: &["fn", "rule", "task", "handler", "operation"],
        means_on: &["fn", "rule", "task", "handler", "operation"],
        repeats: false,
    },
];

impl Lowerer {
    /// `@uses(...)` as written. A label is an effect of a handler, which needs a `use` of a library or a module that
    /// offers the handler, or reads or writes a state, or emits an event.
    pub(crate) fn uses_of(&mut self, m: ModuleId, cx: &mut Cx, notes: &[ast::Note]) -> R<(Vec<String>, Vec<Named>)> {
        let (mut uses, mut entries) = (Vec::new(), Vec::new());
        for e in clauses(notes, "uses") {
            // Of the tree: the template of a kind says `this.write`, and means a state of the use.
            let label = dotted(e).unwrap_or_else(|| self.prog.snippet(e.span).to_string());
            let AK::Field(subject, verb) = &e.kind else {
                let what = format!("`{label}` is no effect: one is `place.read`, `place.write` or a handler's");
                return Err(IrError::error("E-NOTE-ARG", e.span, what));
            };
            if let Some((state, steps)) = entry(subject) {
                let place = self.entry_place(m, cx, (state, &steps, verb), subject.span)?;
                let state = dotted(state).unwrap_or_else(|| self.prog.snippet(state.span).to_string());
                let whole = format!("{state}.write");
                entries.push(Named { text: label.clone(), label: whole, place, span: e.span });
                uses.push(label);
                continue;
            }
            let has = |h: &HandlerId| self.prog.handler(*h).labels.contains(&label);
            if let Some(h) = self.open_handlers().find(has) {
                let info = &self.prog.handler(h).info;
                let Some(visible) = self.visible_handler(m, &info.name, e.span)? else {
                    let from = self.use_of(info);
                    return Err(IrError::error("E-NAME-UNKNOWN", e.span, format!("`{label}` comes from {from}")));
                };
                self.record(subject.span, NameTarget::Decl(DeclRef::Handler(visible)));
            } else if !self.prog.module(CORE).words.handlers.iter().any(has) {
                self.place_label(m, subject, verb)?;
            }
            uses.push(label);
        }
        Ok((uses, entries))
    }

    /// `seats[Seat(org, user: user)].write`: the state, the steps to what is named in it, and the verb.
    fn entry_place(
        &mut self,
        m: ModuleId,
        cx: &mut Cx,
        (state, steps, verb): (&ast::Expr, &[&ast::Expr], &ast::Ident),
        span: Span,
    ) -> R<Place> {
        let what = "an entry is written; what a rule reads is named by its state";
        if verb.name != "write" {
            return Err(IrError::error("E-NOTE-ARG", verb.span, what).with_expected("write", &verb.name));
        }
        let Some(DeclRef::State(s)) = self.place_label(m, state, verb)? else {
            return Err(self.no_place(state));
        };
        let mut path = Vec::new();
        for step in steps {
            path.push(match &step.kind {
                AK::Index(_, args) if args.len() == 1 && args[0].name.is_none() => {
                    PlaceStep::Index(self.lower_expr(cx, &args[0].value)?)
                }
                AK::Field(_, name) => PlaceStep::Field(Name::new(&name.name)),
                _ => return Err(self.no_place(step)),
            });
        }
        Ok(Place { root: PlaceRoot::State(s), path, span })
    }

    /// `@fails(NoSeat, Late)`: the errors a body can raise beyond its guards and `Missing`.
    pub(crate) fn errors_of(&self, m: ModuleId, notes: &[ast::Note]) -> R<Vec<ErrorRef>> {
        let cx = Cx::new(m, BodyKind::Value);
        let mut out: Vec<ErrorRef> = Vec::new();
        for e in clauses(notes, "fails") {
            let Some(name) = e.as_name() else {
                return Err(IrError::error("E-NOTE-ARG", e.span, "`@fails` lists errors by name: `@fails(Late)`"));
            };
            if out.iter().any(|x| x.name == name) {
                return Err(IrError::error("E-NOTE-ARG", e.span, format!("`{name}` is given twice")));
            }
            out.push(self.error_named(&cx, name, e.span)?);
        }
        Ok(out)
    }

    /// `tasks.write` of the module's own state, `board.tasks.read` of the state of another, `placed.emit` of an event,
    /// `Orders.kept.write` and `board.Orders.kept.write` of a part of a use of a kind. A module goes by its last name;
    /// where several have it, which one a label means is not known.
    /// Gives the one that is meant, where it is known.
    fn place_label(&self, m: ModuleId, subject: &ast::Expr, verb: &ast::Ident) -> R<Option<DeclRef>> {
        let (module, of_use, last) = match &subject.kind {
            AK::Name(n) => (None, None, ast::Ident { name: n.clone(), span: subject.span }),
            AK::Field(of, last) => match &of.kind {
                // `Orders.kept`, where `Orders` is a use of a kind and has that part.
                AK::Name(u) if self.scopes.member(m, &format!("{u}.{}", last.name)).is_some() => {
                    (None, Some(ast::Ident { name: u.clone(), span: of.span }), last.clone())
                }
                AK::Field(module, u) => (Some(&**module), Some(u.clone()), last.clone()),
                _ => (Some(&**of), None, last.clone()),
            },
            _ => return Err(self.no_place(subject)),
        };
        let word = last.span;
        let name = &of_use.as_ref().map_or_else(|| last.name.clone(), |u| format!("{}.{}", u.name, last.name));
        let meant = |x: &&Module| match module {
            None => x.id == m,
            Some(e) => x.id != m && e.as_name() == x.name.rsplit('.').next(),
        };
        let named = self.prog.modules.iter().filter(meant).filter_map(|x| {
            match self.scopes.as_value(self.scopes.member(x.id, name)?) {
                Binding::Decl(d @ (DeclRef::State(_) | DeclRef::Event(_))) => Some((x.id, d)),
                _ => None,
            }
        });
        let named: Vec<(ModuleId, DeclRef)> = named.collect();
        if named.is_empty() {
            return Err(self.no_place(subject));
        }
        if let [(owner, decl)] = named[..] {
            module.into_iter().for_each(|e| self.record(e.span, NameTarget::Module(owner)));
            // The word of a use of a kind means its type, also where it is the state.
            let named = self.prog.expansion(decl).and_then(Expansion::decl).unwrap_or(decl);
            match &of_use {
                None => self.record(word, NameTarget::Decl(named)),
                Some(u) => {
                    self.record(u.span, NameTarget::Decl(named));
                    self.record(word, NameTarget::Decl(decl));
                }
            }
        }
        let does = |d: &DeclRef| match d {
            DeclRef::Event(_) => verb.name == "emit",
            _ => matches!(verb.name.as_str(), "read" | "write"),
        };
        if named.iter().any(|(_, d)| does(d)) {
            return Ok(if let [(_, decl)] = named[..] { Some(decl) } else { None });
        }
        let is_event = named.iter().all(|(_, d)| matches!(d, DeclRef::Event(_)));
        let (what, may) =
            if is_event { ("an event is emitted", "emit") } else { ("a state is read or written", "read or write") };
        let what = format!("{what}, not `{}`", verb.name);
        Err(IrError::error("E-NOTE-ARG", verb.span, what).with_expected(may, &verb.name))
    }

    /// Nothing that `subject` names has effects, or not the one that is asked for.
    fn no_place(&self, subject: &ast::Expr) -> IrError {
        let named = self.prog.snippet(subject.span);
        let handlers = self.open_handlers().chain(self.prog.module(CORE).words.handlers.iter().copied());
        let of = handlers.map(|h| self.prog.handler(h)).find(|h| h.info.name == named);
        match of {
            Some(h) => IrError::error("E-NOTE-ARG", subject.span, format!("handler `{named}` has no such effect"))
                .with_expected(h.labels.join(", "), self.prog.snippet(subject.span)),
            None => {
                let what = format!("no state and no handler `{named}` has an effect here");
                IrError::error("E-NAME-UNKNOWN", subject.span, what)
            }
        }
    }
}

/// The state and the steps of a place inside one: `tasks[no].title` is `tasks`, `[no]`, `.title`. `None`: there is no
/// key in it.
fn entry(subject: &ast::Expr) -> Option<(&ast::Expr, Vec<&ast::Expr>)> {
    let (mut at, mut steps, mut named) = (subject, Vec::new(), None);
    while let AK::Index(of, _) | AK::Field(of, _) = &at.kind {
        steps.push(at);
        if let AK::Index(..) = at.kind {
            named = Some((&**of, steps.len()));
        }
        at = of;
    }
    let (state, n) = named?;
    steps.truncate(n);
    steps.reverse();
    Some((state, steps))
}
