//! Stages 2 and 3 of `spec-lang test`, after name resolution in the IR:
//!
//! * [`check`] (errors): every `pub` rule writes `@uses`, and what it lists
//!   covers the effects its body has, called rules and fns included; what is
//!   computed outside a world reads none; every default, constant and state
//!   initial value is of its declared type.
//! * [`lint`] (warnings): `pub` rules without `@why`, unused `use` items and
//!   private declarations, tests that expect nothing, laws whose trace names
//!   a rule that cannot change what the law reads, declared effects the body
//!   never has.
//!
//! Name, note, guard-form, arity and state-ownership errors come from the IR
//! loader itself; this crate adds what needs the whole program.

mod closed;
mod defaults;
pub mod effects;
mod lint;
pub mod refs;

use spec_lang_diag::Diag;
use spec_lang_ir::{Expr, ExprKind, Program};
use spec_lang_world::stack::with_stack;

/// Errors of the check stage, in declaration order. A program whose effects
/// are wrong is not evaluated: its constants may lean on a world.
pub fn check(prog: &Program) -> Vec<Diag> {
    let (fns, rules) = effects::infer(prog);
    let mut out = effects::check_uses(prog, &fns, &rules);
    out.extend(closed::check_closed(prog, &fns));
    if out.is_empty() {
        out = with_stack(|| defaults::check_defaults(prog));
    }
    out
}

/// Warnings of the lint stage, in declaration order.
pub fn lint(prog: &Program) -> Vec<Diag> {
    lint::lint(prog)
}

/// Whether `e` names a local: a parameter, or one it binds itself.
fn mentions_local(p: &Program, e: &Expr) -> bool {
    let mut found = false;
    spec_lang_ir::visit::walk_expr(p, e, &mut |x| found |= matches!(x.kind, ExprKind::Local(_)));
    found
}
