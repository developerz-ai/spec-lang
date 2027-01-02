//! Which modules a declaration reaches, for its file's includes, and what the program uses.

use crate::emit::Gen;
use crate::family::Family;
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
    pub families: BTreeSet<Family>,
}

impl Reach {
    pub fn lty(&mut self, lir: &Lir, t: &LTy) {
        self.families.extend(Family::of_type(lir, t));
        match t {
            LTy::Named(id) => {
                self.modules.insert(lir.ty(*id).info.module);
            }
            LTy::Step(_) | LTy::World | LTy::Trace(_) => self.machine = true,
            _ => t.inside().into_iter().for_each(|t| self.lty(lir, t)),
        }
    }

    pub fn dty(&mut self, lir: &Lir, t: &DTy) {
        self.families.extend(Family::of_declared(lir, t));
        match t {
            DTy::Named(id) => {
                self.modules.insert(lir.ty(*id).info.module);
            }
            DTy::Trace(_) => self.machine = true,
            DTy::Unchecked(t) => self.lty(lir, t),
            _ => t.inside().into_iter().for_each(|t| self.dty(lir, t)),
        }
    }

    /// What the text of an expression names: a default that is written there counts too.
    pub fn expr(&mut self, g: &Gen<'_>, e: &Expr) {
        walk::exprs(e, &mut |x| {
            self.node(g.lir, x);
            g.written_for(x).into_iter().for_each(|d| self.expr(g, d));
        });
    }

    /// What one expression names, those inside it left out.
    fn node(&mut self, lir: &Lir, x: &Expr) {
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
            ExprKind::Engine { op, .. } => {
                self.families.extend(Family::of_engine(*op));
                self.machine = true;
            }
            ExprKind::State(_)
            | ExprKind::Effect { .. }
            | ExprKind::EffectRead { .. }
            | ExprKind::WorldState { .. } => self.machine = true,
            ExprKind::Lambda(l) => {
                l.params.iter().for_each(|(_, t)| self.lty(lir, t));
                self.lty(lir, &l.result);
            }
            ExprKind::Prim { op, .. } => self.families.extend(Family::of_prim(*op)),
            ExprKind::Liveness { .. } => {
                self.families.insert(Family::Moment);
            }
            ExprKind::Block(_) => walk::stmts(x, &mut |s| self.write(s)),
            ExprKind::Is { pat, .. } => self.pat(lir, pat),
            ExprKind::Match { arms, .. } => arms.iter().for_each(|a| self.pat(lir, &a.pat)),
            _ => {}
        }
    }

    fn write(&mut self, s: &Stmt) {
        if let StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } = &s.kind {
            let array = place.path.iter().any(|step| matches!(step, PlaceStep::ArrayIndex(_)));
            self.families.extend(array.then_some(Family::Array));
        }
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

/// What some expression or some test of the program names: a check may draw, call and compare any of it.
pub fn of_program(lir: &Lir) -> Reach {
    let mut reach = Reach::default();
    lir.tests.iter().for_each(|t| reach.params(lir, &t.params));
    lir.laws.iter().for_each(|l| reach.params(lir, &l.params));
    walk::program_exprs(lir, &mut |x| reach.node(lir, x));
    reach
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

/// Whether some expression asks when a world of a trace was, or what comes after it: then a world says so itself.
pub fn asks_when(lir: &Lir) -> bool {
    lir.laws.iter().any(|l| l.ahead) || uses_prim(lir, Prim::WorldAt)
}

/// Whether some expression of the program uses a primitive.
pub fn uses_prim(lir: &Lir, op: Prim) -> bool {
    let mut found = false;
    walk::program_exprs(lir, &mut |x| {
        found |= matches!(&x.kind, ExprKind::Prim { op: o, .. } if *o == op);
    });
    found
}
