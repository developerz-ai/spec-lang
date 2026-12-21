//! Which declarations each declaration names, in code or in its signature.

use spec_lang_ir::visit::{claims_in, exprs_of, named_types, types_of, walk_block, walk_expr};
use spec_lang_ir::*;
use std::collections::{BTreeMap, BTreeSet};

/// Per declaration, every declaration it names. Rule-set types named inside
/// a `Trace[...]` (already flattened into rules by the IR) are listed under
/// the key `None`.
pub fn decl_refs(p: &Program) -> BTreeMap<Option<DeclRef>, BTreeSet<DeclRef>> {
    let mut out = BTreeMap::new();
    for m in &p.modules {
        for d in &m.decls {
            let mut set = BTreeSet::new();
            Collect { p, set: &mut set }.decl(*d);
            set.remove(d);
            out.insert(Some(*d), set);
        }
    }
    out.insert(None, p.rule_set_uses.iter().map(|t| DeclRef::Type(*t)).collect());
    out
}

/// Per module, every declaration its declarations name.
pub(crate) fn module_refs(p: &Program) -> Vec<BTreeSet<DeclRef>> {
    let mut out = vec![BTreeSet::new(); p.modules.len()];
    for (from, to) in decl_refs(p) {
        let m = from.map_or(0, |d| p.info(d).module.index());
        out[m].extend(to);
    }
    out
}

struct Collect<'a, 'p> {
    p: &'p Program,
    set: &'a mut BTreeSet<DeclRef>,
}

impl Collect<'_, '_> {
    fn decl(&mut self, d: DeclRef) {
        let p = self.p;
        types_of(p, d).into_iter().for_each(|t| self.ty(t));
        exprs_of(p, d).into_iter().for_each(|e| self.expr(e));
        match d {
            DeclRef::Type(t) => {
                if let TypeDef::Rules(rs) = &p.ty(t).def {
                    self.set.extend(rs.iter().map(|r| DeclRef::Rule(*r)));
                }
            }
            DeclRef::Test(t) => {
                self.set.extend(p.test(t).given.iter().map(|g| match g {
                    Given::State { state, .. } => DeclRef::State(*state),
                    Given::Test { test, .. } => DeclRef::Test(*test),
                }));
                let set = &mut *self.set;
                walk_block(p, &p.test(t).body, &mut |e| one(e, set));
            }
            DeclRef::App(a) => self.set.extend(p.app(a).named()),
            _ => {}
        }
    }

    fn ty(&mut self, t: &Ty) {
        let mut types = Vec::new();
        named_types(t, &mut types);
        self.set.extend(types.into_iter().map(DeclRef::Type));
        let mut claims = Vec::new();
        claims_in(t, &mut claims);
        claims.into_iter().for_each(|c| self.expr(&c.expr));
        // Only a whole parameter is a trace.
        if let Ty::Trace(rs) = t {
            self.set.extend(rs.iter().map(|r| DeclRef::Rule(*r)));
        }
    }

    fn expr(&mut self, e: &Expr) {
        let set = &mut *self.set;
        walk_expr(self.p, e, &mut |x| one(x, set));
    }
}

fn one(x: &Expr, set: &mut BTreeSet<DeclRef>) {
    match &x.kind {
        ExprKind::Const(c) => {
            set.insert(DeclRef::Const(*c));
        }
        ExprKind::State(s) => {
            set.insert(DeclRef::State(*s));
        }
        ExprKind::Variant { ty, .. } => {
            set.insert(DeclRef::Type(*ty));
        }
        ExprKind::Call { callee, .. } => match callee {
            Callee::Fn(f) => {
                set.insert(DeclRef::Fn(*f));
            }
            Callee::Rule(r) => {
                set.insert(DeclRef::Rule(*r));
            }
            Callee::Record(t) | Callee::Variant(t, _) => {
                set.insert(DeclRef::Type(*t));
            }
            Callee::Effect(_) => {}
        },
        ExprKind::Is { pattern, .. } => pattern_refs(pattern, set),
        ExprKind::Match { arms, .. } => arms.iter().for_each(|a| pattern_refs(&a.pattern, set)),
        _ => {}
    }
}

fn pattern_refs(pat: &Pattern, set: &mut BTreeSet<DeclRef>) {
    match pat {
        Pattern::Variant { ty, args, .. } => {
            set.insert(DeclRef::Type(*ty));
            args.iter().for_each(|a| pattern_refs(&a.pattern, set));
        }
        Pattern::Call { rule, args } => {
            set.insert(DeclRef::Rule(*rule));
            args.iter().for_each(|a| pattern_refs(&a.pattern, set));
        }
        Pattern::Tuple(ps) => ps.iter().for_each(|x| pattern_refs(x, set)),
        _ => {}
    }
}
