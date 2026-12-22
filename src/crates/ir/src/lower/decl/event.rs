//! `event`, and the rules and tasks that listen to one.

use crate::error::IrError;
use crate::expr::{Expr, ExprKind};
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::program::*;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, Tail};

impl Lowerer {
    pub(super) fn declare_event(&mut self, info: DeclInfo) -> DeclRef {
        self.prog.events.push(EventDecl { info, params: Vec::new(), listeners: Vec::new() });
        DeclRef::Event(EventId(next_id(self.prog.events.len() - 1)))
    }

    pub(super) fn event_signature(&mut self, e: EventId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let more = decl.result.as_ref().map(|r| r.ty.span).or(match &decl.tail {
            Tail::Semi => None,
            Tail::Body(_) | Tail::Children(_) => Some(decl.span),
        });
        if let Some(span) = more {
            return Err(IrError::error("E-TYPE-MISMATCH", span, "an event has a name and parameters, nothing else")
                .with_note("what happens when it is emitted is in the rules and tasks with `@on(its name)`"));
        }
        self.prog.events[e.index()].params = self.lower_params(m, decl)?;
        Ok(())
    }

    /// `@on(event)` on `rule`, whose parameters take those of the event with the same names.
    pub(crate) fn listen(&mut self, rule: RuleId, event: EventId, span: Span) -> R<()> {
        let e = self.prog.event(event);
        let one = |p: &Param| match e.params.iter().position(|q| q.name == p.name) {
            Some(i) => Ok(Some(next_id(i))),
            None if p.default.is_some() => Ok(None),
            None => {
                let has: Vec<&str> = e.params.iter().map(|q| q.name.as_str()).collect();
                let what = format!("the event `{}` has no `{}` to give this parameter", e.info.name, p.name);
                Err(IrError::error("E-NOTE-ARG", span, what)
                    .with_expected(format!("parameters named as the event's: {}", has.join(", ")), p.name.clone())
                    .with_note("a listener takes the event's parameters by name; one the event lacks needs a default"))
            }
        };
        let args = self.prog.rule(rule).params.iter().map(one).collect::<R<_>>()?;
        self.prog.events[event.index()].listeners.push(Listener { rule, args });
        Ok(())
    }

    /// `placed.emit(order)`.
    pub(crate) fn lower_emit(
        &mut self,
        cx: &mut Cx,
        event: EventId,
        op: &ast::Ident,
        args: &[ast::Arg],
        span: Span,
    ) -> R<Expr> {
        let info = &self.prog.event(event).info;
        let name = info.name.clone();
        if op.name != "emit" {
            let what = format!("an event has `emit` only: `{name}.emit(..)`");
            return Err(IrError::error("E-NAME-UNKNOWN", op.span, what));
        }
        if info.module != cx.module && !info.is_pub {
            let owner = &self.prog.module(info.module).name;
            let what = format!("`{name}` is not `pub` in {owner}: any module listens to it, only {owner} emits it");
            return Err(IrError::error("E-NAME-PRIVATE", span, what));
        }
        if cx.body != BodyKind::Rule {
            return Err(IrError::error("E-EFFECT-KIND", span, "an event is emitted by a rule, when it commits")
                .with_note("elsewhere, call the rule that emits it"));
        }
        let sig: Vec<(String, bool)> =
            self.prog.event(event).params.iter().map(|p| (p.name.clone(), p.default.is_some())).collect();
        let args = self.bind_with(cx, &sig, args, span)?;
        Ok(Expr::new(ExprKind::Emit { event, args }, span))
    }
}
