//! What a check may read that it does not name.
//!
//! What it names, and what that names, is in the program's reference graph
//! ([`spec_lang_ir::refs`]). The rest is here, and a kept result is sound only
//! if it is all here: a declaration that takes part in a run without being
//! named changes the run when it is added, and nothing the check names shows it.

use crate::plan::Check;
use spec_lang_ir::laws::{Narrowing, beside, start_rules};
use spec_lang_ir::*;
use spec_lang_world::Config;
use std::collections::BTreeSet;
use std::sync::OnceLock;

/// Where the reading of the checks of one program starts.
#[derive(Debug)]
pub struct Reads<'p> {
    prog: &'p Program,
    /// What takes part in every run, and with digests every state: the digest of a run is of its whole end world.
    always: BTreeSet<DeclRef>,
    narrowing: Narrowing,
    /// Whether time passes in the traces of a law, once a check asks. By law.
    timed: Vec<OnceLock<bool>>,
    /// The lengths of time that the program names, once a check asks.
    lengths: OnceLock<Vec<i128>>,
}

impl<'p> Reads<'p> {
    pub fn of(prog: &'p Program, config: &Config) -> Self {
        let moves = prog.moved_by_time();
        let is_seen = |d: &DeclRef| match d {
            // Its records move once their time has come, whoever lets it pass.
            DeclRef::State(s) => config.digests || moves.contains(s),
            _ => acts_unnamed(prog, *d),
        };
        Reads {
            prog,
            always: declared(prog).filter(is_seen).collect(),
            narrowing: Narrowing::of(prog),
            timed: vec![OnceLock::new(); prog.laws.len()],
            lengths: OnceLock::new(),
        }
    }

    /// Where that of `check` starts: itself, what it draws on without a name, and what takes part in every run.
    pub fn by(&self, check: Check) -> BTreeSet<DeclRef> {
        let prog = self.prog;
        let mut roots = self.always.clone();
        roots.insert(check.decl());
        if let Check::Law(l) = check
            && prog.law(l).trace().is_some()
        {
            // A start world is every state, drawn, and one the laws that narrow the starts allow; or the rules beside
            // the traced ones have led there.
            roots.extend(declared(prog).filter(|d| matches!(d, DeclRef::State(_))));
            roots.extend(self.narrowed_by(l).into_iter().map(DeclRef::Law));
            let traced = prog.law(l).trace().map(|(_, set)| prog.caused_by(set)).unwrap_or_default();
            roots.extend(beside(prog, &traced).map(DeclRef::Rule));
            if self.is_timed(l) {
                // Time passes by what they give, whoever reads them.
                roots.extend(declared(prog).filter(|d| matches!(d, DeclRef::Const(_))));
            }
        }
        roots
    }

    fn is_timed(&self, l: LawId) -> bool {
        let is_timed = || self.prog.law(l).trace().is_some_and(|(_, set)| self.prog.is_timed(set));
        *self.timed[l.index()].get_or_init(is_timed)
    }

    /// The lengths of time by which it passes in the traces of `l`: any declaration names one, also one that `l` never
    /// comes to. Empty where no time passes.
    pub fn lengths(&self, l: LawId) -> &[i128] {
        if !self.is_timed(l) {
            return &[];
        }
        self.lengths.get_or_init(|| self.prog.lengths().into_iter().collect())
    }

    /// The rules whose calls lead to a start of `l`, where that hangs on more than what `l` comes to: a rule that hears an
    /// event leads nowhere once any rule of the program emits it.
    pub fn starting(&self, l: LawId) -> Vec<RuleId> {
        let set = self.prog.law(l).trace().filter(|_| !self.prog.events.is_empty());
        set.map_or_else(Vec::new, |(_, set)| start_rules(self.prog, set))
    }

    /// The laws that say where the traces of `l` may start.
    pub fn narrowed_by(&self, l: LawId) -> Vec<LawId> {
        self.narrowing.by(l)
    }
}

/// Every declaration but those of the core library.
fn declared(prog: &Program) -> impl Iterator<Item = DeclRef> {
    prog.modules.iter().skip(1).flat_map(|m| &m.decls).copied()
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
        // A state does where time moves its records ([`Reads::of`]).
        DeclRef::State(_) => false,
        DeclRef::Type(_)
        | DeclRef::Const(_)
        | DeclRef::Fn(_)
        | DeclRef::Test(_)
        | DeclRef::Law(_)
        | DeclRef::App(_)
        | DeclRef::Event(_)
        | DeclRef::Note(_)
        | DeclRef::Kind(_) => false,
    }
}
