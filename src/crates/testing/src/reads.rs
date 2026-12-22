//! What a check may read that it does not name.
//!
//! What it names, and what that names, is in the program's reference graph
//! ([`spec_lang_ir::refs`]). The rest is here, and a kept result is sound only
//! if it is all here: a declaration that takes part in a run without being
//! named changes the run when it is added, and nothing the check names shows it.

use crate::plan::Check;
use crate::trace::beside;
use spec_lang_ir::laws::narrowing;
use spec_lang_ir::*;
use spec_lang_world::Config;
use std::collections::BTreeSet;

/// Where the reading of `check` starts: itself, what it draws on without a name, and what takes part in every run.
pub fn reads(prog: &Program, check: Check, config: &Config) -> BTreeSet<DeclRef> {
    let declared = || prog.modules.iter().skip(1).flat_map(|m| &m.decls).copied();
    let mut roots: BTreeSet<DeclRef> = declared().filter(|d| acts_unnamed(prog, *d)).collect();
    roots.insert(check.decl());
    if config.digests {
        // The digest of a run is of its whole end world.
        roots.extend(declared().filter(|d| matches!(d, DeclRef::State(_))));
    }
    if let Check::Law(l) = check {
        // A start world is every state, drawn, and one the laws that narrow the starts allow; or the rules beside the
        // traced ones have led there.
        roots.extend(declared().filter(|d| matches!(d, DeclRef::State(_))));
        roots.extend(narrowing(prog, l).into_iter().map(DeclRef::Law));
        let traced = prog.law(l).trace().map(|(_, set)| prog.caused_by(set)).unwrap_or_default();
        roots.extend(beside(prog, &traced).map(DeclRef::Rule));
    }
    roots
}

/// Whether `d` takes part in a run that names neither it nor anything that names it. A kind of declaration that is new
/// to the language is a question here: a wrong `false` is a stale pass.
fn acts_unnamed(prog: &Program, d: DeclRef) -> bool {
    match d {
        // It hears an event, or its time comes.
        DeclRef::Rule(r) => prog.rule(r).triggers.iter().any(|t| match t {
            Trigger::Event { .. } => true,
            Trigger::Word { timer, .. } => timer.is_some(),
        }),
        // A flow judges every write to its field; a pretend answers for its handler; a device is a part of the world.
        DeclRef::Flow(_) | DeclRef::Handler(_) | DeclRef::Pretend(_) | DeclRef::Device(_) => true,
        DeclRef::Type(_)
        | DeclRef::Const(_)
        | DeclRef::State(_)
        | DeclRef::Fn(_)
        | DeclRef::Test(_)
        | DeclRef::Law(_)
        | DeclRef::App(_)
        | DeclRef::Event(_)
        | DeclRef::Note(_)
        | DeclRef::Kind(_) => false,
    }
}
