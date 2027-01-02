//! Who may call, and from where: `@access`, `@edge`.

use super::NoteSpec;
use super::args::{Takes, clauses};
use crate::error::IrError;
use crate::lower::Lowerer;
use crate::lower::cx::{Cx, R};
use crate::lower::decl::refusal;
use crate::lower::walk;
use crate::program::Guard;
use spec_lang_syntax::ast::{self, ExprKind as AK};

/// The error of an `@access` that names none: who may not call learns nothing (card, `@access`).
const DENIED: &str = "NotFound";

/// The caller, by the name the card gives it.
const CALLER: &str = "by";

pub(super) const SPECS: &[NoteSpec] = &[
    NoteSpec {
        name: "access",
        takes: Takes::Clauses("condition else Error"),
        on: &["rule", "task", "fn", "state"],
        means_on: &["rule", "task", "fn", "state"],
        repeats: true,
    },
    NoteSpec {
        name: "edge",
        takes: Takes::Args { first: Some("a move `A -> B`"), named: &["via", "by", "after"] },
        on: &["flow"],
        means_on: &["flow"],
        repeats: true,
    },
];

impl Lowerer {
    /// Every clause of the `@access` of a rule, a task or a `fn`.
    pub(crate) fn access_of(&mut self, cx: &mut Cx, decl: &ast::Decl) -> R<Vec<Guard>> {
        let mut out = Vec::new();
        for clause in clauses(&decl.notes, "access") {
            let at = format!("access[{}]", out.len());
            // Who may call is asked by itself: what a clause binds is gone behind it.
            let mark = cx.mark();
            out.push(self.placed(|e| e.with_at(at.clone()), |lw| lw.access_clause(cx, clause))?);
            cx.pop_to(mark);
        }
        Ok(out)
    }

    /// `condition else Error` of an `@access`, `NotFound` where no error is written.
    fn access_clause(&mut self, cx: &mut Cx, clause: &ast::Expr) -> R<Guard> {
        if let AK::Arrow(..) = &clause.kind {
            let what = "`who -> what` stands on a state, for its rows; who may call is a condition";
            return Err(IrError::error("E-NOTE-ARG", clause.span, what)
                .with_expected("@access(condition else Error)", self.prog.snippet(clause.span)));
        }
        let (cond, error) = match &clause.kind {
            AK::Else(cond, err) => (&**cond, self.clause_error(cx, err)?),
            _ => (clause, refusal(DENIED, clause.span)),
        };
        self.one_caller(cx, cond)?;
        let (from, cond) = (self.told(), self.lower_condition(cx, cond));
        let cond = self.worded(from, cond, Self::without_caller)?;
        Ok(Guard { cond, error, span: clause.span })
    }

    /// Refuses a `by` that no parameter is and that the module gives another meaning.
    fn one_caller(&self, cx: &Cx, cond: &ast::Expr) -> R<()> {
        let mut by = None;
        walk::expr(cond, &mut |e| {
            if e.as_name() == Some(CALLER) {
                by.get_or_insert(e);
            }
        });
        match by.filter(|e| self.binding_of(cx, e).is_some()) {
            Some(e) => Err(self.meant_twice(cx, CALLER, e.span, "in an `@access` is the caller, the first parameter")),
            None => Ok(()),
        }
    }

    /// `e`, or that nobody is told who calls: `by` is written and means nothing.
    fn without_caller(&self, e: IrError) -> IrError {
        match e.span {
            Some(at) if e.code == "E-NAME-UNKNOWN" && self.prog.snippet(at) == CALLER => IrError::error(
                "E-ACCESS-ORPHAN",
                at,
                "this asks for the caller, and there is no parameter `by`",
            )
            .with_note(
                "the caller is the first parameter; whether a call is legal now, whoever makes it, is a `@guard`",
            ),
            _ => e,
        }
    }
}
