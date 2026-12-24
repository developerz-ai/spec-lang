//! `flow`: its edges, and who may take one, asked before a rule runs (`README.md`, Flows).

use super::{Code, Lowerer, R, id32, refuse};
use crate::node::*;
use crate::prim::Prim;
use crate::program::*;
use crate::ty::LTy;
use spec_lang_diag::Diag;
use spec_lang_ir as ir;
use spec_lang_ir::{FlowId, RuleId};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

pub(super) fn lower_flow(low: &mut Lowerer<'_>, id: FlowId) -> R<Flow> {
    let d = low.prog.flow(id);
    refuse::declaration(&d.info)?;
    let is_generic = |e: &&ir::Edge| e.by.is_some_and(|by| !low.prog.func(by.f).generics.is_empty());
    if let Some(e) = d.edges.iter().find(is_generic) {
        return Err(Diag::unsupported(e.span, "`by` a function with a type parameter"));
    }
    let edge = |e: &ir::Edge| Edge { from: e.from, to: e.to, via: e.via, by: e.by, after: e.after, span: e.span };
    Ok(Flow { info: low.info(&d.info), records: Vec::new(), field: d.field, edges: d.edges.iter().map(edge).collect() })
}

/// A guard for each move that the rule `r` certainly tries: whoever may not take the edge out of the variant that the
/// record has is `Forbidden`. A record that is not there and a move without an edge are for the body to say. Beside them
/// what each asks about.
pub(super) fn edge_guards<'p>(
    t: &mut Code<'_, 'p>,
    r: RuleId,
    moves: &'p [ir::EntryMove],
) -> R<(Vec<Guard>, Vec<Asked>)> {
    let (mut guards, mut asked) = (Vec::new(), Vec::new());
    for m in moves {
        let flow = t.low.prog.flow(m.flow);
        let takes = |e: &&ir::Edge| e.via == Some(r) && m.to.is_none_or(|to| to == e.to);
        let edges: Vec<&ir::Edge> = flow.edges.iter().filter(takes).collect();
        let Some(asks) = edges.iter().find(|e| e.by.is_some()) else { continue };
        let ir::PlaceRoot::State(state) = &m.place.root else { continue };
        let ty = t.low.erase(&t.low.prog.state(*state).ty);
        let root = Expr::new(ExprKind::State(*state), ty, m.place.span);
        // The last step is the field of the flow.
        let steps = m.place.path.split_last().map_or(&[][..], |(_, steps)| steps);
        let cond = t.at_record(root, steps, m.place.span, &mut |t, row| t.may_take(row, flow, &edges))?;
        let error = Refusal { name: "Forbidden".into(), ty: None, args: Vec::new() };
        guards.push(Guard { cond, error, kind: GuardKind::Edge, span: asks.span, via: Via::default() });
        let from: BTreeSet<u32> = edges.iter().map(|e| e.from).collect();
        let path = t.place(&m.place)?.path;
        asked.push(Asked { state: *state, path, from: from.into_iter().collect() });
    }
    Ok((guards, asked))
}

fn truth(yes: bool, span: Span) -> Expr {
    Expr::new(ExprKind::Bool(yes), LTy::Bool, span)
}

impl<'p> Code<'_, 'p> {
    /// What `then` says of the record that `steps` lead to from `value`, and yes where there is none.
    fn at_record(
        &mut self,
        value: Expr,
        steps: &'p [ir::PlaceStep],
        span: Span,
        then: &mut dyn FnMut(&mut Self, Expr) -> R<Expr>,
    ) -> R<Expr> {
        let Some((step, rest)) = steps.split_first() else { return then(self, value) };
        match step {
            ir::PlaceStep::Field(name) => {
                let index = match &value.ty {
                    LTy::Named(t) => match &self.low.prog.ty(self.low.declared(*t).0).def {
                        ir::TypeDef::Record(fields) => fields.iter().position(|f| f.name == *name),
                        _ => None,
                    },
                    _ => None,
                };
                let Some(index) = index else { return Err(self.unsupported(span, format!("`.{name}` of this value"))) };
                let field = self.field_at(value, id32(index))?;
                self.at_record(field, rest, span, then)
            }
            ir::PlaceStep::Index(key) => {
                let LTy::Map(_, item) = value.ty.clone() else {
                    return Err(self.unsupported(span, "a flow of a record that no key names"));
                };
                let key = self.expr(key)?;
                let found = LTy::option((*item).clone());
                let scrutinee = Box::new(Expr::prim(Prim::MapGet, vec![value, key], found, span));
                let name = self.name("row");
                let row = Expr::new(ExprKind::Local(name.clone()), (*item).clone(), span);
                let there = Arm { pat: self.some(name, *item), value: self.at_record(row, rest, span, then)? };
                let arms = vec![there, Arm { pat: Pat::default(), value: truth(true, span) }];
                Ok(Expr::new(ExprKind::Match { scrutinee, arms }, LTy::Bool, span))
            }
        }
    }

    /// The field number `index` of a record.
    fn field_at(&mut self, value: Expr, index: u32) -> R<Expr> {
        let span = value.span;
        let prog = self.low.prog;
        if let LTy::Named(t) = value.ty
            && let ir::TypeDef::Record(fields) = &prog.ty(self.low.declared(t).0).def
            && let Some(f) = fields.get(index as usize)
        {
            let ty = self.low.field(t, &f.ty);
            let kind = ExprKind::Field { recv: Box::new(value), ty: t, index, name: f.name.to_string() };
            return Ok(Expr::new(kind, ty, span));
        }
        Err(self.unsupported(span, "a field of a value that is no record"))
    }

    /// The pattern `Some(name)` of an Option of `ty`.
    fn some(&self, name: String, ty: LTy) -> Pat {
        let option = self.low.prog.option_type;
        let path = vec![PathStep::VariantField { ty: option, tag: ir::SOME_TAG, index: 0 }];
        Pat {
            steps: vec![
                PatStep::Tag { path: Vec::new(), ty: option, tag: ir::SOME_TAG },
                PatStep::Bind { name, path, ty },
            ],
        }
    }

    /// Whether the caller may take one of `edges`, of one rule, with the record `row` as it is. Those out of one variant
    /// ask the same: the check stage has seen to it.
    fn may_take(&mut self, row: Expr, flow: &ir::FlowDecl, edges: &[&ir::Edge]) -> R<Expr> {
        let span = row.span;
        let status = self.field_at(row.clone(), flow.field)?;
        let LTy::Named(sum) = status.ty else { return Err(self.unsupported(span, "a flow of this field")) };
        let mut arms: Vec<Arm> = Vec::new();
        let mut asked = BTreeSet::new();
        for e in edges {
            let Some(by) = e.by.filter(|_| asked.insert(e.from)) else { continue };
            let caller = Expr::new(ExprKind::Local("by".into()), self.local("by", e.span)?, e.span);
            let args = std::iter::once(caller).chain(by.takes_row.then(|| row.clone())).map(Some).collect();
            let value = Expr::new(ExprKind::CallFn { func: by.f, args }, LTy::Bool, e.span);
            let is = PatStep::Tag { path: Vec::new(), ty: sum, tag: e.from };
            arms.push(Arm { pat: Pat { steps: vec![is] }, value });
        }
        arms.push(Arm { pat: Pat::default(), value: truth(true, span) });
        Ok(Expr::new(ExprKind::Match { scrutinee: Box::new(status), arms }, LTy::Bool, span))
    }
}
