//! `@access(owner -> all, admin -> read)` on a state: what a caller may do with each of its rows.

use super::args::clauses;
use crate::error::IrError;
use crate::ids::{DeclRef, FnId, ModuleId, StateId, next_id};
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::scope::Binding;
use crate::program::{RowGrant, RowOps, Subject, TypeDef, Who};
use crate::ty::Ty;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK};

const FORM: &str = "@access(who -> what)";
const OPS: &str = "read, create, update, remove, write, all";

fn wrong(span: Span, what: impl Into<String>) -> IrError {
    IrError::error("E-NOTE-ARG", span, what)
}

impl Lowerer {
    /// Every clause of the `@access` of a state.
    pub(crate) fn grants_of(&self, s: StateId, m: ModuleId, decl: &ast::Decl) -> R<Vec<RowGrant>> {
        let mut out: Vec<RowGrant> = Vec::new();
        if self.prog.holds_unknown(&self.prog.state(s).ty) {
            return Ok(out);
        }
        for clause in clauses(&decl.notes, "access") {
            let Some(row) = self.prog.row_of(&self.prog.state(s).ty) else {
                return Err(wrong(clause.span, "only rows have an `@access`: records, each under a key of a `Map`"));
            };
            let at = format!("access[{}]", out.len());
            let grant = self.grant(m, &row, clause).map_err(|e| e.with_at(at.clone()))?;
            if let Some(same) = out.iter().find(|g| g.who == grant.who) {
                let what = format!("`{}` says already what they may do", self.prog.snippet(same.span));
                return Err(wrong(clause.span, what)
                    .with_at(at)
                    .with_note("give one clause all of it: `(read, update)`"));
            }
            out.push(grant);
        }
        Ok(out)
    }

    fn grant(&self, m: ModuleId, row: &Ty, clause: &ast::Expr) -> R<RowGrant> {
        let AK::Arrow(who, what) = &clause.kind else {
            let found = self.prog.snippet(clause.span);
            return Err(wrong(
                clause.span,
                "who may call is said by a rule or a `fn`; a row says who may do what with it",
            )
            .with_expected(FORM, found));
        };
        Ok(RowGrant { who: self.who(m, row, who)?, ops: self.ops(what)?, span: clause.span })
    }

    /// `owner`, the field of the row that holds the caller, or `admin`, a `fn` that is asked about them.
    fn who(&self, m: ModuleId, row: &Ty, e: &ast::Expr) -> R<Who> {
        let field = e.as_name().and_then(|name| {
            let Ty::Named(t, _) = row else { return None };
            let TypeDef::Record(fields) = &self.prog.ty(*t).def else { return None };
            fields.iter().position(|f| f.name == name)
        });
        let cx = Cx::new(m, BodyKind::Value);
        if let (Some(i), Some(name)) = (field, e.as_name()) {
            // A state or a type of that name is nobody, and no question.
            if let Ok(Binding::Decl(DeclRef::Fn(_))) = self.lookup(m, name, e.span) {
                let what = format!("`{name}` is both a field of the row and a `fn`: who is meant?");
                return Err(IrError::error("E-NAME-AMBIG", e.span, what));
            }
            return Ok(Who::Field(next_id(i)));
        }
        let nobody = || {
            wrong(e.span, "this is nobody who can call").with_expected(
                "a field of the row, or a `fn` that is asked about the caller",
                self.prog.snippet(e.span),
            )
        };
        match self.binding_of(&cx, e) {
            Some(Ok(Binding::Decl(DeclRef::Fn(f)))) => Ok(Who::Subject(self.asked_about(f, e.span)?)),
            Some(Err(e)) => Err(e),
            Some(Ok(_)) => Err(nobody()),
            None => match e.as_name() {
                Some(name) => Err(self.unknown_name(&cx, name, e.span)),
                None => Err(nobody().with_note("a subject is named and not called: `admin -> read`")),
            },
        }
    }

    /// The subject `f`: `admin(by)`, or `editor(by, row)`.
    fn asked_about(&self, f: FnId, at: Span) -> R<Subject> {
        let d = self.prog.func(f);
        if !(1..=2).contains(&d.params.len()) {
            let what = format!("`{}` is not asked about the caller: `fn {0}(by: ..) -> Bool`", d.info.name);
            return Err(wrong(at, what).with_note("a second parameter is the row"));
        }
        Ok(Subject { f, takes_row: d.params.len() == 2 })
    }

    /// `all`, or `(read, update)`.
    fn ops(&self, e: &ast::Expr) -> R<RowOps> {
        let word = |e: &ast::Expr| {
            let found = self.prog.snippet(e.span);
            let no = || wrong(e.span, "this is nothing that is done with a row").with_expected(OPS, found);
            e.as_name().and_then(RowOps::named).ok_or_else(no)
        };
        match &e.kind {
            AK::Group { args, .. } if !args.is_empty() => args.iter().try_fold(RowOps::default(), |all, a| {
                if let Some(label) = &a.name {
                    return Err(wrong(label.span, "what may be done with a row has no name"));
                }
                Ok(all.and(word(&a.value)?))
            }),
            _ => word(e),
        }
    }
}
