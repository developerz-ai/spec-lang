//! Forms of the LIR a printer may not say yet, each as the `E-UNSUPPORTED` it answers with: a program that uses one is
//! refused by name, never printed without its meaning. A printer that learns a form drops its call here; a form every
//! printer has leaves this file.

use crate::Lir;
use crate::node::*;
use crate::program::*;
use crate::walk;
use spec_lang_diag::Diag;
use spec_lang_syntax::Span;

/// One form: where a program uses it.
pub type Form = fn(&Lir) -> Vec<Diag>;

/// What a printer that does not have `forms` answers to a program.
pub fn refuse(lir: &Lir, forms: &[Form]) -> Result<(), Vec<Diag>> {
    let found: Vec<Diag> = forms.iter().flat_map(|f| f(lir)).collect();
    if found.is_empty() { Ok(()) } else { Err(found) }
}

/// A write inside a value whose type has a claim ([`Place::around`]).
pub fn enclosing_claims(lir: &Lir) -> Vec<Diag> {
    places(lir, "a write inside a value whose type has a claim", |p| !p.around.is_empty())
}

/// A `var` whose type leaves something to check at every write ([`Place::check`] and [`Place::key`] of a local).
pub fn checked_locals(lir: &Lir) -> Vec<Diag> {
    places(lir, "a write to a `var` whose type has a range or a claim", |p| {
        matches!(p.root, PlaceRoot::Local(_)) && (p.check.is_some() || p.key.is_some())
    })
}

/// A property or a law that draws a value of a recursive type ([`TypeDecl::recursive`]).
pub fn recursive_draws(lir: &Lir) -> Vec<Diag> {
    let mut out = Vec::new();
    for c in &lir.checks {
        let (info, drawn): (&Info, Vec<&crate::DTy>) = match &c.what {
            CheckWhat::Property(t) => (&lir.test(*t).info, lir.test(*t).params.iter().map(|p| &p.check).collect()),
            CheckWhat::Law(l) => {
                let law = lir.law(*l);
                let calls = law.traced.iter().chain(&law.start_rules).flat_map(|r| &lir.rule(*r).params);
                let worlds = lir.states.iter().map(|s| &s.check);
                (&law.info, law.params.iter().chain(calls).map(|p| &p.check).chain(worlds).collect())
            }
            CheckWhat::Case { .. } | CheckWhat::Test(_) => continue,
        };
        if drawn.iter().any(|t| lir.holds_recursive(t)) {
            out.push(refused(info.span, "drawing a value of a type that holds itself").with_decl(&info.qualified));
        }
    }
    out
}

fn refused(span: Span, what: &str) -> Diag {
    Diag::unsupported(span, format!("this printer does not print {what}"))
}

/// One refusal per statement whose place `uses` the form.
fn places(lir: &Lir, what: &str, uses: impl Fn(&Place) -> bool) -> Vec<Diag> {
    let mut out = Vec::new();
    let mut stmt = |s: &Stmt| {
        if let StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } = &s.kind
            && uses(place)
        {
            out.push(refused(s.span, what));
        }
    };
    let mut expr = |e: &Expr| match &e.kind {
        ExprKind::Block(b) => statements(b, &mut stmt),
        ExprKind::Lambda(l) => {
            if let LambdaBody::Block(b) = &l.body {
                statements(b, &mut stmt);
            }
        }
        _ => {}
    };
    let bodies = lir.fns.iter().map(|f| &f.body).chain(lir.rules.iter().map(|r| &r.body));
    for b in bodies {
        if let Body::Expr(e) = b {
            walk::exprs(e, &mut expr);
        }
    }
    lir.consts.iter().for_each(|c| walk::exprs(&c.value, &mut expr));
    lir.tests.iter().for_each(|t| walk::block_exprs(&t.body, &mut expr));
    lir.laws.iter().for_each(|l| walk::exprs(&l.body, &mut expr));
    for arm in lir.handlers.iter().filter_map(|h| h.pretend.as_ref()).flat_map(|p| p.arms.iter().flatten()) {
        walk::exprs(&arm.body, &mut expr);
    }
    lir.tests.iter().for_each(|t| statements(&t.body, &mut stmt));
    out
}

/// Every statement of a block and of the `for`, `while` and `if` in it.
fn statements(b: &Block, f: &mut dyn FnMut(&Stmt)) {
    for s in &b.stmts {
        f(s);
        match &s.kind {
            StmtKind::For { body, .. } | StmtKind::While { body, .. } => statements(body, f),
            StmtKind::If { then, els, .. } => {
                statements(then, f);
                els.iter().for_each(|b| statements(b, f));
            }
            _ => {}
        }
    }
}
