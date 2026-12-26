//! Declarations that need themselves: an alias of itself, a rule set of itself, a constant computed from itself, a
//! type no finite value can have. Each is `E-DECL-CYCLE`, once per cycle, naming the way round.

use super::Lowerer;
use crate::error::IrError;
use crate::expr::{Callee, Expr, ExprKind};
use crate::ids::*;
use crate::program::{Program, TypeDef};
use crate::shape::Shapes;
use crate::ty::Ty;
use crate::visit::{claims_in, exprs_of, named_types, types_in, types_of, walk_expr};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

impl Lowerer {
    /// An alias that comes back to itself names no type, and whoever follows it, as a call does to the type of its
    /// parameter, never arrives. So this is asked as soon as every alias is read, and where the way began stands a type
    /// that nobody knows.
    pub(super) fn cut_alias_cycles(&mut self) {
        loop {
            let p = &self.prog;
            let aliases = types(p).filter(|t| is_alias(p, *t)).map(DeclRef::Type);
            let found = cycles(aliases, |d| names(p, d, |t| is_alias(p, t)));
            // One that has two ways back to itself is on another circle still.
            if found.is_empty() {
                return;
            }
            for c in found {
                if let DeclRef::Type(t) = c.start {
                    self.prog.types[t.index()].def = TypeDef::Alias(self.unknown_ty());
                }
                self.errors.push(c.error(&self.prog, "an alias is the type it names, and this one names none"));
                self.unknown += 1;
            }
        }
    }

    pub(super) fn check_decl_cycles(&mut self) {
        let p = &self.prog;
        let shapes = Shapes::of(p);
        let endless = |t: TypeId| shapes.height(t).is_none();
        let nominal = types(p).filter(|t| endless(*t) && !is_alias(p, *t)).map(DeclRef::Type);
        let mut found = cycles(nominal, |d| names(p, d, endless));
        let way_out =
            "every value of it holds another: add a variant that does not, or hold it in an `Option` or a `List`";
        self.errors.extend(found.drain(..).map(|c| c.error(p, way_out)));

        let consts = (0..p.consts.len()).map(|i| DeclRef::Const(ConstId(next_id(i))));
        found = cycles(consts, |d| computed_from(p, d));
        self.errors
            .extend(found.drain(..).map(|c| c.error(p, "a constant is computed once, before anything else runs")));
    }
}

fn types(p: &Program) -> impl Iterator<Item = TypeId> {
    (0..p.types.len()).map(|i| TypeId(next_id(i)))
}

fn is_alias(p: &Program, t: TypeId) -> bool {
    matches!(p.ty(t).def, TypeDef::Alias(_))
}

/// The declarations on one way round, from the first declared back to it.
pub(super) struct Cycle {
    start: DeclRef,
    /// What `start` needs, and so on, without `start` itself.
    through: Vec<DeclRef>,
}

impl Cycle {
    /// `way`, each needing the next and the last the first; `None` of nothing.
    pub(super) fn of(way: impl IntoIterator<Item = DeclRef>) -> Option<Cycle> {
        let mut way = way.into_iter();
        Some(Cycle { start: way.next()?, through: way.collect() })
    }

    pub(super) fn error(self, p: &Program, note: &str) -> IrError {
        let start = p.info(self.start);
        let name = |d: &DeclRef| {
            let info = p.info(*d);
            if info.module == start.module { format!("`{}`", info.name) } else { format!("`{}`", p.qualified(info)) }
        };
        let mut needs: Vec<String> = self.through.iter().map(name).collect();
        needs.push(if needs.is_empty() { "itself".to_string() } else { name(&self.start) });
        let message = format!("`{}` needs {}", start.name, needs.join(", which needs "));
        IrError::error("E-DECL-CYCLE", start.name_span, message).in_decl(&p.qualified(start)).with_note(note)
    }
}

/// The shortest cycle through each of `from` that no earlier one covers.
pub(super) fn cycles(from: impl Iterator<Item = DeclRef>, needs: impl Fn(DeclRef) -> BTreeSet<DeclRef>) -> Vec<Cycle> {
    let mut known: BTreeMap<DeclRef, BTreeSet<DeclRef>> = BTreeMap::new();
    let mut covered = BTreeSet::new();
    let mut out = Vec::new();
    for start in from {
        if covered.contains(&start) {
            continue;
        }
        let mut came: BTreeMap<DeclRef, DeclRef> = BTreeMap::new();
        let mut todo = VecDeque::from([start]);
        while let Some(d) = todo.pop_front() {
            for next in known.entry(d).or_insert_with(|| needs(d)).iter() {
                if !came.contains_key(next) {
                    came.insert(*next, d);
                    todo.push_back(*next);
                }
            }
            if came.contains_key(&start) {
                break;
            }
        }
        let Some(mut at) = came.get(&start).copied() else { continue };
        let mut through = Vec::new();
        while at != start {
            through.push(at);
            let Some(from) = came.get(&at) else { break };
            at = *from;
        }
        through.reverse();
        covered.extend(through.iter().copied());
        out.push(Cycle { start, through });
    }
    out
}

/// The types `keep` accepts that a type names.
fn names(p: &Program, d: DeclRef, keep: impl Fn(TypeId) -> bool) -> BTreeSet<DeclRef> {
    let mut out = Vec::new();
    types_of(p, d).into_iter().for_each(|t| named_types(t, &mut out));
    out.into_iter().filter(|t| keep(*t)).map(DeclRef::Type).collect()
}

/// What evaluating `d` may evaluate: for a constant its value; for a `fn` its body and defaults, and the claims of the
/// types it checks; for a type its claims and its fields' defaults.
fn computed_from(p: &Program, d: DeclRef) -> BTreeSet<DeclRef> {
    let (exprs, types): (Vec<&Expr>, Vec<&Ty>) = match d {
        DeclRef::Const(c) => (vec![&p.constant(c).value], types_in(p, &p.constant(c).value)),
        DeclRef::Fn(f) => {
            let f = p.func(f);
            let conditions = f.pre.iter().chain(&f.post).map(|c| &c.cond);
            let defaults = f.params.iter().filter_map(|x| x.default.as_ref());
            (defaults.chain(conditions).chain(f.body.expr()).collect(), types_of(p, d))
        }
        DeclRef::Type(_) => (exprs_of(p, d), types_of(p, d)),
        _ => (Vec::new(), Vec::new()),
    };
    let mut named = Vec::new();
    let mut claims = Vec::new();
    for t in types {
        named_types(t, &mut named);
        claims_in(t, &mut claims);
    }
    let mut out: BTreeSet<DeclRef> = named.into_iter().map(DeclRef::Type).collect();
    for e in exprs.into_iter().chain(claims.into_iter().map(|c| &p.claim(c).expr)) {
        walk_expr(p, e, &mut |x| match &x.kind {
            ExprKind::Const(c) => out.extend([DeclRef::Const(*c)]),
            ExprKind::Call { callee: Callee::Fn(f), .. } => out.extend([DeclRef::Fn(*f)]),
            ExprKind::Call { callee: Callee::Record(t) | Callee::Variant(t, _), .. } | ExprKind::Mint { ty: t, .. } => {
                out.extend([DeclRef::Type(*t)]);
            }
            _ => {}
        });
    }
    out
}
