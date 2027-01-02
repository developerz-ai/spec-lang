//! What a law reads, and what a check comes to, of the program's own declarations.

use spec_lang_ir::refs::{RefKind, Target, refs_of};
use spec_lang_ir::visit::{exprs_of, walk_expr};
use spec_lang_ir::*;
use spec_lang_types::{Checked, Member};
use std::collections::BTreeSet;

pub(super) struct Reads<'p> {
    program: &'p Checked,
    pub(super) own: BTreeSet<DeclRef>,
}

impl<'p> Reads<'p> {
    pub(super) fn of(program: &'p Checked) -> Self {
        Reads { program, own: program.prog.own().collect() }
    }

    /// The states that a law reads of the worlds of its traces.
    pub(super) fn by(&self, l: LawId) -> BTreeSet<StateId> {
        let p = &self.program.prog;
        let mut out = BTreeSet::new();
        for d in self.reached(DeclRef::Law(l), false) {
            for e in exprs_of(p, d) {
                walk_expr(p, e, &mut |x| {
                    if let Some(Member::WorldState(s)) = self.program.typed.member(x) {
                        out.insert(*s);
                    }
                    out.extend(self.program.typed.only_state(x));
                });
            }
        }
        out
    }

    /// `of` and what it calls of the program's own `fn`s, and rules and tasks where `rules` says so.
    pub(super) fn reached(&self, of: DeclRef, rules: bool) -> BTreeSet<DeclRef> {
        let (mut seen, mut todo) = (BTreeSet::new(), vec![of]);
        while let Some(d) = todo.pop() {
            if self.own.contains(&d) && seen.insert(d) {
                let called = refs_of(&self.program.prog, d).into_iter().filter(|r| r.kind == RefKind::Calls);
                todo.extend(called.filter_map(|r| match r.to {
                    Target::Decl(to @ DeclRef::Fn(_)) => Some(to),
                    Target::Decl(to @ DeclRef::Rule(_)) if rules => Some(to),
                    _ => None,
                }));
            }
        }
        seen
    }
}
