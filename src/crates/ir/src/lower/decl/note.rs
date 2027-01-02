//! `note`: a word that stands on a declaration, or with `@allows(on)` in an `@on`.

use super::params::body_expr;
use crate::error::IrError;
use crate::expand::{CORE_KINDS, article};
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::library::form;
use crate::lower::names::nearest;
use crate::lower::note::{NoteScope, clauses, is_core_on, num_of};
use crate::lower::scope::Binding;
use crate::names::NameTarget;
use crate::native::{ExpandOp, Native};
use crate::program::*;
use crate::ty::Ty;
use spec_lang_syntax::ast::{self, BinOp as AB, ExprKind as AK, Tail};

/// Where a note may stand beside a declaration of a kind.
const PLACES: [&str; 5] = ["on", "module", "field", "param", "child"];

impl Lowerer {
    /// Its name and its place in the table. A handler's trigger, `http.post`, is `inside` it.
    pub(super) fn declare_note(&mut self, info: DeclInfo) -> NoteId {
        let sig = NoteSig { info, allows: Vec::new(), params: Vec::new(), meaning: Meaning::Data, repeats: false };
        self.prog.notes.push(sig);
        NoteId(next_id(self.prog.notes.len() - 1))
    }

    /// Where it may stand and what it takes. What it means names functions, which have no signature yet
    /// ([`Self::note_meaning`]).
    pub(super) fn note_signature(&mut self, id: NoteId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        // Of one with a template it is the type of what the note stands on.
        if let Some(r) = decl.result.as_ref().filter(|_| !matches!(decl.tail, Tail::Children(_))) {
            return Err(form(r.ty.span, "a note has no result"));
        }
        let allows = self.places_of(m, decl)?;
        let mut params = Vec::new();
        for (i, p) in decl.params.iter().flatten().enumerate() {
            params.push(self.note_param(m, p)?);
            let last = i + 1 == decl.params.iter().flatten().count();
            if !last && matches!(params[i].ty, NoteTy::List(_)) {
                return Err(form(p.span, "a list takes the arguments that are left, so it is the last parameter"));
            }
            if params[..i].iter().any(|x| x.name == p.name.name) {
                return Err(form(p.name.span, format!("`{}` is declared twice", p.name.name)));
            }
        }
        let trigger = allows.iter().any(|a| a == "on");
        if trigger && allows.iter().any(|a| !matches!(a.as_str(), "on" | "rule" | "task" | "fn")) {
            let what = "a trigger stands in `@on`, and calls a `rule`, a `task` or a `fn`: `@allows(on, fn)`";
            return Err(form(decl.name.span, what));
        }
        let note = &mut self.prog.notes[id.index()];
        (note.allows, note.params) = (allows, params);
        // Signatures are read by it: those that stand on a parameter.
        if let Tail::Body(ast::Body::Foreign { lang, symbol }) = &decl.tail
            && let Some(op) = Native::find(&lang.name, &symbol.raw)
        {
            note.meaning = Meaning::Native(op);
        }
        Ok(())
    }

    /// `@allows(rule, task)`.
    fn places_of(&self, m: ModuleId, decl: &ast::Decl) -> R<Vec<String>> {
        let mut out = Vec::new();
        for e in clauses(&decl.notes, "allows") {
            let word = self.prog.snippet(e.span).to_string();
            let mut known: Vec<String> = CORE_KINDS.iter().chain(&PLACES).map(|p| p.to_string()).collect();
            known.extend(self.kinds_near(m).map(|k| self.prog.kind(k).info.name.clone()));
            if !known.contains(&word) {
                let wrong = form(e.span, format!("`{word}` is no kind and no other place a note may stand"));
                return Err(match nearest(&word, known.iter()) {
                    Some(near) => wrong.with_edit(e.span, near.clone()).with_note(format!("did you mean `{near}`?")),
                    None => wrong.with_expected(known.join(", "), word),
                });
            }
            if let Some(kind) = self.kinds_near(m).find(|k| self.prog.kind(*k).info.name == word) {
                self.record(e.span, NameTarget::Decl(DeclRef::Kind(kind)));
            }
            out.push(word);
        }
        // A trigger is read in `@on`: `@on(http.post("/seats"))` is no `@post`.
        let is_trigger = out.iter().any(|a| a == "on");
        if let Some(word) = out.iter().find(|a| !is_trigger && is_core_on(&decl.name.name, &[a])) {
            let what = format!("`@{}` on {} `{word}` is a note of the language", decl.name.name, article(word));
            return Err(form(decl.name.span, what).with_note("this one would never be read: give it another name"));
        }
        if out.is_empty() {
            return Err(form(decl.name.span, "a note says where it may stand: `@allows(app)`, `@allows(on)`"));
        }
        Ok(out)
    }

    fn note_param(&mut self, m: ModuleId, p: &ast::Param) -> R<NoteParam> {
        if let Some(n) = p.notes.first() {
            return Err(IrError::error("E-NOTE-PLACE", n.span, "no note belongs on a parameter of a note"));
        }
        let ty = p.ty.as_ref().ok_or_else(|| form(p.span, "a note's parameter is `name: Type`"))?;
        let ty = self.note_ty(m, ty)?;
        let written = self.prog.snippet(p.span).to_string();
        let mut param = NoteParam { name: p.name.name.clone(), ty, written, default: None };
        if let Some(d) = &p.default {
            if let NoteTy::List(_) = param.ty {
                return Err(form(d.span, "a list without arguments is empty: it needs no default"));
            }
            let ty = param.ty.clone();
            // It stands for an argument of every use, whose declaration it does not know.
            param.default =
                Some(self.note_value(NoteScope { module: m, decl: None, is_matched: false }, &param, &ty, d)?);
        }
        Ok(param)
    }

    /// What a parameter of a note is given: data a runtime can read, a bare `Name`, an expression `Expr[T]`, or a
    /// constant of any other type.
    fn note_ty(&mut self, m: ModuleId, e: &ast::Expr) -> R<NoteTy> {
        let inside = |e: &ast::Expr| match &e.kind {
            AK::Index(base, args) => match args.as_slice() {
                [one] if one.name.is_none() => Some((base.as_name()?.to_string(), one.value.clone())),
                _ => None,
            },
            _ => None,
        };
        // A type the module knows by such a name is that type.
        let known = |lw: &Self, n: &str| lw.scopes.lookup(m, n).is_ok();
        match e.as_name() {
            Some("Name") if !known(self, "Name") => return Ok(NoteTy::Name),
            Some("Expr") if !known(self, "Expr") => return Ok(NoteTy::Expr(None)),
            _ => {}
        }
        match inside(e) {
            Some((base, of)) if base == "Expr" => return Ok(NoteTy::Expr(Some(self.lower_ty(m, &of)?))),
            Some((base, of)) if base == "List" => {
                return Ok(NoteTy::List(Box::new(match self.note_ty(m, &of)? {
                    NoteTy::List(_) => NoteTy::Value(self.lower_ty(m, &of)?),
                    one => one,
                })));
            }
            _ => {}
        }
        if let AK::Binary(AB::RangeIncl, lo, hi) = &e.kind
            && let (Some((lo, unit)), Some((hi, u))) = (num_of(lo), num_of(hi))
        {
            if unit != u || lo > hi {
                return Err(form(e.span, "a range from low to high in one unit: `1..=10`, `1Hz..=1000Hz`"));
            }
            return Ok(NoteTy::Range { lo, hi, unit });
        }
        let ty = self.lower_ty(m, e)?;
        Ok(self.data_ty(&ty, &mut Vec::new()).unwrap_or(NoteTy::Value(ty)))
    }

    /// `ty` as data that a runtime reads without an interpreter: a text, a whole number, a `Bool`, or a sum of these.
    /// `None` for any other.
    fn data_ty(&self, ty: &Ty, inside: &mut Vec<TypeId>) -> Option<NoteTy> {
        match ty {
            Ty::Text => Some(NoteTy::Text),
            Ty::Int => Some(NoteTy::Int),
            Ty::Bool => Some(NoteTy::Bool),
            Ty::Range(r) if r.base == Ty::Int => {
                let (lo, hi) = r.whole().ok()?;
                Some(NoteTy::Range { lo, hi: if r.inclusive { hi } else { hi.checked_sub(1)? }, unit: None })
            }
            Ty::Named(t, args) if args.is_empty() && !inside.contains(t) => {
                inside.push(*t);
                let data = match &self.prog.ty(*t).def {
                    TypeDef::Alias(of) => self.data_ty(of, inside),
                    TypeDef::Sum(variants) => {
                        let one = |v: &Variant, inside: &mut Vec<TypeId>| {
                            let field = |f: &Field, inside: &mut Vec<TypeId>| {
                                let ty = self.data_ty(&f.ty, inside)?;
                                let written = self.prog.snippet(f.span).to_string();
                                Some(NoteParam { name: f.name.to_string(), ty, written, default: None })
                            };
                            let params = v.fields.iter().map(|f| field(f, inside)).collect::<Option<_>>()?;
                            Some(NoteVariant { name: v.name.clone(), params })
                        };
                        let variants = variants.iter().map(|v| one(v, inside)).collect::<Option<_>>();
                        variants.map(|variants| NoteTy::Choice { ty: ty.clone(), variants })
                    }
                    TypeDef::Record(_) | TypeDef::Rules(_) => None,
                };
                inside.pop();
                data
            }
            _ => None,
        }
    }

    /// The four things after a note's header: `;`, `{ declarations }`, `= next_due` and `= foreign engine "..."`.
    pub(crate) fn note_meaning(&mut self, id: NoteId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let trigger = self.prog.note(id).is_trigger();
        let meaning = match &decl.tail {
            Tail::Semi => Meaning::Data,
            // What they are is lowered where the note stands ([`crate::expand`]).
            Tail::Children(_) => Meaning::Template,
            Tail::Body(ast::Body::Foreign { lang, symbol }) => match self.foreign_body(m, lang, symbol)? {
                Body::Native(op) => Meaning::Native(op),
                _ => return Err(form(lang.span, "no other language gives a note its meaning")),
            },
            Tail::Body(ast::Body::Value(_) | ast::Body::Machine(_)) => {
                let Some(name) = body_expr(decl) else {
                    return Err(form(decl.name.span, "a timer names the fn that gives its next time"));
                };
                if !trigger {
                    return Err(form(name.span, "only a trigger has a function, the one that says when it falls due"));
                }
                match self.binding_of(&Cx::new(m, BodyKind::Value), name) {
                    Some(Ok(Binding::Decl(DeclRef::Fn(next)))) => {
                        self.gives_next(next, id, name)?;
                        Meaning::Timer(next)
                    }
                    Some(Err(e)) => return Err(e),
                    _ => return Err(form(name.span, "a timer names the fn that gives its next time")),
                }
            }
        };
        self.prog.notes[id.index()].meaning = meaning;
        Ok(())
    }

    /// Whether it has the note that says a declaration may have it more than once: `@repeats` of `vocab`.
    pub(crate) fn may_repeat(&self, d: DeclRef, decl: &ast::Decl) -> bool {
        let m = self.prog.info(d).module;
        decl.notes.iter().any(|n| {
            // One of two libraries, or of none, is told where the notes of the note are read.
            let word = self.word_note(m, &n.path.dotted(), n.path.span).ok().flatten();
            word.is_some_and(|w| {
                matches!(self.prog.note(w).meaning, Meaning::Native(Native::Expand(ExpandOp::Repeats)))
            })
        })
    }

    /// `next(after: Time, ..) -> Time`, with the parameters of the note behind the first.
    fn gives_next(&self, next: FnId, note: NoteId, name: &ast::Expr) -> R<()> {
        let (f, params) = (self.prog.func(next), &self.prog.note(note).params);
        let times = f.params.first().is_some_and(|p| p.ty == Ty::Time) && f.result == Some(Ty::Time);
        if times && f.params.iter().skip(1).map(|p| &p.name).eq(params.iter().map(|p| &p.name)) {
            return Ok(());
        }
        let named = std::iter::once("after: Time").chain(params.iter().map(|p| p.name.as_str()));
        let named = named.collect::<Vec<_>>().join(", ");
        Err(form(name.span, format!("`{}` says when this falls due: `({named}) -> Time`", f.info.name)))
    }
}
