//! Which modules a declaration reaches, for its file's includes, and what the program uses.

use spec_lang_ir::ModuleId;
use spec_lang_lir::node::*;
use spec_lang_lir::{DTy, LTy, Lir, Prim, walk};
use std::collections::BTreeSet;

/// The modules whose declarations something names.
#[derive(Debug, Default)]
pub struct Reach {
    pub modules: BTreeSet<ModuleId>,
    /// It names the machine or the world.
    pub machine: bool,
}

impl Reach {
    pub fn lty(&mut self, lir: &Lir, t: &LTy) {
        match t {
            LTy::Named(id) => {
                self.modules.insert(lir.ty(*id).info.module);
            }
            LTy::Option(t) | LTy::List(t) | LTy::Set(t) => self.lty(lir, t),
            LTy::Map(k, v) => {
                self.lty(lir, k);
                self.lty(lir, v);
            }
            LTy::Tuple(ts) => ts.iter().for_each(|t| self.lty(lir, t)),
            LTy::Func(ps, r) => {
                ps.iter().for_each(|t| self.lty(lir, t));
                self.lty(lir, r);
            }
            LTy::Step(_) | LTy::World | LTy::Trace(_) => self.machine = true,
            _ => {}
        }
    }

    pub fn dty(&mut self, lir: &Lir, t: &DTy) {
        match t {
            DTy::Named(id) => {
                self.modules.insert(lir.ty(*id).info.module);
            }
            DTy::Option(t) | DTy::List(t) | DTy::Set(t) | DTy::Where(t, _) => self.dty(lir, t),
            DTy::Map(k, v) => {
                self.dty(lir, k);
                self.dty(lir, v);
            }
            DTy::Tuple(ts) => ts.iter().for_each(|t| self.dty(lir, t)),
            DTy::Trace(_) => self.machine = true,
            _ => {}
        }
    }

    pub fn expr(&mut self, lir: &Lir, e: &Expr) {
        walk::exprs(e, &mut |x| {
            self.lty(lir, &x.ty);
            match &x.kind {
                ExprKind::CallFn { func, .. } => {
                    self.modules.insert(lir.func(*func).info.module);
                }
                ExprKind::CallRule { rule, .. } => {
                    self.modules.insert(lir.rule(*rule).info.module);
                    self.machine = true;
                }
                ExprKind::Const(c) => {
                    self.modules.insert(lir.constant(*c).info.module);
                }
                ExprKind::Construct { ty, .. } | ExprKind::Variant { ty, .. } | ExprKind::With { ty, .. } => {
                    self.modules.insert(lir.ty(*ty).info.module);
                }
                ExprKind::State(_)
                | ExprKind::Effect { .. }
                | ExprKind::EffectRead { .. }
                | ExprKind::WorldState { .. } => self.machine = true,
                ExprKind::Lambda(l) => {
                    l.params.iter().for_each(|(_, t)| self.lty(lir, t));
                    self.lty(lir, &l.result);
                }
                ExprKind::Is { pat, .. } => self.pat(lir, pat),
                ExprKind::Match { arms, .. } => arms.iter().for_each(|a| self.pat(lir, &a.pat)),
                _ => {}
            }
        });
    }

    fn pat(&mut self, lir: &Lir, p: &Pat) {
        for s in &p.steps {
            match s {
                PatStep::Tag { ty, .. } => {
                    self.modules.insert(lir.ty(*ty).info.module);
                }
                PatStep::Bind { ty, .. } => self.lty(lir, ty),
                _ => {}
            }
        }
    }

    pub fn params(&mut self, lir: &Lir, params: &[spec_lang_lir::Param]) {
        for p in params {
            self.lty(lir, &p.ty);
            self.dty(lir, &p.check);
        }
    }
}

/// Every `(sum, field name)` some expression reads through `value.field` on a sum.
pub fn variant_fields(lir: &Lir) -> BTreeSet<(u32, String)> {
    let mut out = BTreeSet::new();
    walk::program_exprs(lir, &mut |x| {
        if let ExprKind::VariantField { ty, name, .. } = &x.kind {
            out.insert((ty.0, name.clone()));
        }
    });
    out
}

/// Whether some expression of the program uses a primitive.
pub fn uses_prim(lir: &Lir, op: Prim) -> bool {
    let mut found = false;
    walk::program_exprs(lir, &mut |x| {
        found |= matches!(&x.kind, ExprKind::Prim { op: o, .. } if *o == op);
    });
    found
}
