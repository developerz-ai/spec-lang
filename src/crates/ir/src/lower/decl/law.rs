//! `law`.

use super::params::body_value;
use crate::error::IrError;
use crate::expr::ExprKind;
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, R};
use crate::program::*;
use crate::ty::{TraceSet, Ty};
use crate::visit::walk_expr;
use spec_lang_syntax::ast;

impl Lowerer {
    pub(super) fn declare_law(&mut self, info: DeclInfo) -> DeclRef {
        let p = Self::placeholder(info.span);
        self.prog.laws.push(LawDecl { info, params: Vec::new(), given: Vec::new(), body: p });
        DeclRef::Law(LawId(next_id(self.prog.laws.len() - 1)))
    }

    pub(super) fn law_signature(&mut self, l: LawId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let params = self.lower_params(m, decl)?;
        let traces: Vec<(&Param, &TraceSet)> =
            params.iter().filter_map(|p| if let Ty::Trace(set) = &p.ty { Some((p, set)) } else { None }).collect();
        if let [.., (third, _)] = &traces[..]
            && traces.len() > 2
        {
            let what = "a law takes two `Trace[...]` parameters at most";
            return Err(IrError::error("E-TYPE-MISMATCH", third.span, what)
                .with_expected("at most 2 trace parameters", traces.len().to_string()));
        }
        if let [(a, first), (b, second)] = traces[..] {
            self.same_rules(m, (a, first), (b, second))?;
        }
        self.prog.laws[l.index()].params = params;
        Ok(())
    }

    /// A law over two traces compares two runs of one thing: both name the same rules, in any order.
    fn same_rules(&self, m: ModuleId, (a, first): (&Param, &TraceSet), (b, second): (&Param, &TraceSet)) -> R<()> {
        let lone = |set: &TraceSet, other: &TraceSet| set.rules.iter().copied().find(|r| !other.rules.contains(r));
        let (has, lacks, rule) = match (lone(first, second), lone(second, first)) {
            (Some(rule), _) => (a, b, rule),
            (None, Some(rule)) => (b, a, rule),
            (None, None) => return Ok(()),
        };
        let rule = self
            .prog
            .name_in(m, DeclRef::Rule(rule))
            .unwrap_or_else(|| self.prog.qualified(&self.prog.rule(rule).info));
        let what = format!("`{}` traces `{rule}` and `{}` does not", has.name, lacks.name);
        // The first as the second would say it.
        let (written, wanted) =
            (self.prog.snippet(b.span), self.prog.snippet(a.span).trim_start_matches(a.name.as_str()));
        Err(IrError::error("E-TYPE-MISMATCH", b.span, what)
            .with_expected(format!("{}{wanted}", b.name), written)
            .with_note("a law over two traces compares two runs of the same rules"))
    }

    pub(super) fn law_body(&mut self, l: LawId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let given = self.lower_givens(m, decl)?;
        if let Some(g) = given.first()
            && self.prog.laws[l.index()].trace().is_none()
        {
            let what = "a law without a trace reads no state, so it starts from no world";
            return Err(IrError::error("E-NOTE-PLACE", g.span(), what)
                .with_note("one that speaks of what happens takes a trace: `t: Trace[..]`"));
        }
        self.prog.laws[l.index()].given = given;
        let mut cx = self.params_cx(m, BodyKind::Law, &decl.params, &self.prog.law(l).params);
        cx.traces(&self.prog.laws[l.index()].params);
        let v = body_value(decl).ok_or_else(|| IrError::error("E-TYPE-MISMATCH", decl.span, "a law needs a body"))?;
        let body = self.lower_value(&mut cx, v)?;
        if self.prog.laws[l.index()].is_of_pairs() {
            let mut ahead = None;
            walk_expr(&self.prog, &body, &mut |x| {
                if matches!(x.kind, ExprKind::Liveness { .. }) {
                    ahead.get_or_insert(x.span);
                }
            });
            if let Some(at) = ahead {
                return Err(IrError::unsupported(at, "what comes after a trace, in a law over two"));
            }
        }
        self.prog.laws[l.index()].body = body;
        Ok(())
    }
}
