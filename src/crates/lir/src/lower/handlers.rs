//! Handlers and their pretends, those of a library and those a module declares.

use super::{Code, Lowerer, R, decls, refuse};
use crate::program::*;
use crate::ty::LTy;
use spec_lang_diag::Diag;
use spec_lang_ir as ir;

pub(super) fn lower_handler(low: &mut Lowerer<'_>, id: ir::HandlerId) -> R<Handler> {
    let prog = low.prog;
    let h = prog.handler(id);
    refuse::handler(h)?;
    let library = prog.declared_by(&h.info).to_string();
    let decl = format!("handler {library}.{}", h.info.name);
    let mut ops = Vec::new();
    for o in &h.ops {
        let params = match &o.params {
            Some(ps) => {
                let mut t = Code::new(low, decl.clone());
                Some(decls::params(&mut t, ps)?)
            }
            None => None,
        };
        let kind = match o.kind {
            ir::OpKind::Rule => OpKind::Rule,
            ir::OpKind::Fn => OpKind::Fn,
            ir::OpKind::Test => OpKind::Test,
            ir::OpKind::Task => return Err(Diag::unsupported(o.span, "a `task` operation")),
        };
        let result = o.result.as_ref().map_or(LTy::Unit, |t| low.erase(t));
        // `refuse::handler` lets through no operation that would fill the last three.
        ops.push(HandlerOp {
            name: o.name.clone(),
            kind,
            params,
            result,
            uses: o.uses.clone(),
            fails: None,
            open: false,
            native: None,
            span: o.span,
        });
    }
    Ok(Handler { name: h.info.name.clone(), library, labels: h.labels.clone(), ops, pretend: h.pretend })
}

/// A pretend and its arms, each with the parameters of the operation it stands for in `handlers`.
pub(super) fn lower_pretend(low: &mut Lowerer<'_>, id: ir::PretendId, handlers: &[Handler]) -> R<Pretend> {
    let p = low.prog.pretend(id);
    refuse::pretend(p)?;
    let handler = &handlers[p.handler.index()];
    let decl = format!("handler {}.{}: pretend {}", handler.library, handler.name, p.info.name);
    let mut t = Code::new(low, decl);
    let config = decls::params(&mut t, &p.config)?;
    let state = decls::params(&mut t, &p.state)?;
    let mut arms = Vec::new();
    for (arm, op) in p.arms.iter().zip(&handler.ops) {
        let Some(arm) = arm else {
            arms.push(None);
            continue;
        };
        let tys: Vec<LTy> = op.params.iter().flatten().map(|p| p.ty.clone()).collect();
        let mark = t.mark();
        let params: Vec<(String, LTy)> = arm.params.iter().map(ToString::to_string).zip(tys).collect();
        for (n, ty) in &params {
            t.bind(n, ty.clone());
        }
        let body = t.expr(&arm.body);
        t.reset(mark);
        arms.push(Some(PretendArm { params, body: body? }));
    }
    Ok(Pretend { name: p.info.name.clone(), span: p.info.span, handler: p.handler, config, state, arms })
}
