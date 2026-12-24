//! Which functions are given the world: those in whose text it is read. A lambda reads it where it is made, though making
//! one runs nothing; a function value that is only called brings its own.

use spec_lang_ir::FnId;
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::program::Func;
use spec_lang_lir::{Lir, walk};

/// By `FnId`: whether the function's first parameter is the world.
#[derive(Debug)]
pub struct Worlds(Vec<bool>);

impl Worlds {
    pub fn of(lir: &Lir) -> Self {
        let mut worlds = Worlds(vec![false; lir.fns.len()]);
        // A function calls others, in circles too.
        loop {
            let given: Vec<bool> = lir.fns.iter().map(|f| worlds.is_read_in(f)).collect();
            if given == worlds.0 {
                return worlds;
            }
            worlds.0 = given;
        }
    }

    pub fn is_given_to(&self, f: FnId) -> bool {
        self.0[f.index()]
    }

    fn is_read_in(&self, f: &Func) -> bool {
        let defaults = f.params.iter().filter_map(|p| p.default.as_ref());
        let guards = f.guards.iter().flat_map(|g| std::iter::once(&g.cond).chain(&g.error.args));
        let contracts = f.pre.iter().chain(&f.post).map(|c| &c.cond).chain(f.olds.iter().map(|(_, e)| e));
        defaults.chain(guards).chain(contracts).chain(f.body.expr()).any(|e| self.is_read_by(e))
    }

    /// Whether what is printed for `e` reads the world.
    pub fn is_read_by(&self, e: &Expr) -> bool {
        let mut found = false;
        walk::exprs(e, &mut |x| {
            found |= match &x.kind {
                ExprKind::CallFn { func, .. } => self.is_given_to(*func),
                ExprKind::State(_)
                | ExprKind::Effect { .. }
                | ExprKind::EffectRead { .. }
                | ExprKind::CallRule { .. }
                | ExprKind::Emit { .. }
                | ExprKind::Start { .. }
                | ExprKind::Step { .. }
                | ExprKind::Await { .. }
                | ExprKind::Look { .. }
                | ExprKind::All { .. }
                | ExprKind::Race { .. }
                | ExprKind::Engine { .. } => true,
                _ => false,
            };
        });
        found
    }
}
