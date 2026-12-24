//! What a piece may write, read off its text: these places have any value where what it does is not followed step by
//! step, in a loop, in a function called for each member of a list, and in whatever this encoder does not understand.
//!
//! A function value runs a text that stands elsewhere, where it was written. So a piece that has one to call or to hand
//! on may write what any function of the program writes: which one it is, nobody asks here.
//!
//! The same text says whether a call gives one value whenever it is made in one world ([`Encoder::gives_the_same`]).

use super::Encoder;
use spec_lang_ir::{FnId, RuleId, StateId};
use spec_lang_lir::node::*;
use spec_lang_lir::walk::{self, Piece};
use spec_lang_lir::{Body, Lir};
use std::collections::BTreeSet;

/// The places that may have been written. Any other has the value it had.
#[derive(Debug, Default)]
pub(super) struct Written {
    /// By their names in the source.
    pub(super) locals: BTreeSet<String>,
    pub(super) states: BTreeSet<StateId>,
}

/// What a text says of the states.
#[derive(Default)]
struct Found {
    states: BTreeSet<StateId>,
    rules: BTreeSet<RuleId>,
    /// It may write whatever there is.
    all: bool,
    /// It has a function whose text stands elsewhere, and may call it.
    has_function: bool,
    fns: BTreeSet<FnId>,
    /// It asks something that is in no state: a library, the kernel, a foreign body.
    asks_outside: bool,
}

impl Found {
    fn read(&mut self, lir: &Lir, p: Piece<'_>) {
        walk::stmts(p, &mut |s| {
            if let StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } = &s.kind
                && let PlaceRoot::State(s) = &place.root
            {
                self.states.insert(*s);
            }
        });
        match p {
            Piece::Expr(e) => walk::exprs(e, &mut |e| self.read_one(lir, e)),
            Piece::Stmts(list) => list.iter().for_each(|s| walk::stmt_exprs(s, &mut |e| self.read_one(lir, e))),
        }
    }

    fn read_body(&mut self, lir: &Lir, body: &Body) {
        match body {
            Body::Expr(e) | Body::Machine(e) => self.read(lir, e.into()),
            Body::Extern(_) | Body::Template => (self.all, self.asks_outside) = (true, true),
        }
    }

    /// Every function that the program has.
    fn read_functions(&mut self, lir: &Lir) {
        walk::program_exprs(lir, &mut |e| {
            if let ExprKind::Lambda(l) = &e.kind {
                self.read(lir, (&l.body).into());
            }
        });
    }

    fn read_one(&mut self, lir: &Lir, e: &Expr) {
        match &e.kind {
            ExprKind::CallRule { rule, .. } => _ = self.rules.insert(*rule),
            ExprKind::CallFn { func, .. } => _ = self.fns.insert(*func),
            ExprKind::Effect { .. } | ExprKind::EffectRead { .. } => self.asks_outside = true,
            ExprKind::Emit { .. }
            | ExprKind::Start { .. }
            | ExprKind::Step { .. }
            | ExprKind::Await { .. }
            | ExprKind::Look { .. }
            | ExprKind::All { .. }
            | ExprKind::Race { .. }
            | ExprKind::Engine { .. } => (self.all, self.asks_outside) = (true, true),
            _ => {}
        }
        // The text of a lambda is a part of this one.
        self.has_function |= !matches!(e.kind, ExprKind::Lambda(_)) && lir.holds_function(&e.ty);
    }
}

impl<'l> Encoder<'l> {
    /// What the pieces may write, whoever runs them.
    pub(super) fn written(&mut self, pieces: &[Piece<'l>]) -> Written {
        let mut found = Found::default();
        pieces.iter().for_each(|p| found.read(self.lir, *p));
        Written { locals: pieces.iter().flat_map(|p| walk::assigned(*p)).collect(), states: self.states_of(found) }
    }

    /// What a rule may write, itself and through what it calls.
    pub(super) fn written_by_rule(&mut self, r: RuleId) -> Written {
        if let Some(known) = self.writes.get(&r) {
            return Written { states: known.clone(), ..Written::default() };
        }
        let states = self.states_of(Found { rules: BTreeSet::from([r]), ..Found::default() });
        self.writes.insert(r, states.clone());
        Written { states, ..Written::default() }
    }

    /// What a call of a function may write that nobody knows: any that the program has. None writes a local around it.
    pub(super) fn written_by_any_function(&mut self) -> Written {
        Written { states: self.states_of(Found { has_function: true, ..Found::default() }), ..Written::default() }
    }

    /// Whether a function gives the same, and fails the same, on the same arguments whenever the states are the same.
    pub(super) fn gives_the_same(&mut self, f: FnId) -> bool {
        if let Some(&known) = self.the_same.get(&f) {
            return known;
        }
        let same = !self.followed(Found { fns: BTreeSet::from([f]), ..Found::default() }, true).asks_outside;
        self.the_same.insert(f, same);
        same
    }

    /// Whether what the piece gives may be another value each time, though the states and all it names are the same.
    pub(super) fn asks_outside(&self, p: Piece<'l>) -> bool {
        let mut found = Found::default();
        found.read(self.lir, p);
        self.followed(found, true).asks_outside
    }

    fn states_of(&self, found: Found) -> BTreeSet<StateId> {
        // A `fn` writes nothing but what a function writes that it was given.
        let found = self.followed(found, false);
        if found.all { (0..).map(StateId).take(self.lir.states.len()).collect() } else { found.states }
    }

    /// What a text comes to, also through the rules that it calls, any function it may have, and with `fns` those of the
    /// program by their names.
    fn followed(&self, mut found: Found, fns: bool) -> Found {
        let lir = self.lir;
        let (mut functions, mut seen_rules, mut seen_fns) = (false, BTreeSet::new(), BTreeSet::new());
        loop {
            if found.has_function && !functions {
                functions = true;
                found.read_functions(lir);
            } else if let Some(r) = found.rules.pop_first() {
                if seen_rules.insert(r) {
                    found.read_body(lir, &lir.rule(r).body);
                }
            } else if let Some(f) = found.fns.pop_first().filter(|_| fns) {
                if seen_fns.insert(f) {
                    let d = lir.func(f);
                    found.has_function |= d.params.iter().any(|p| lir.holds_function(&p.ty));
                    found.read_body(lir, &d.body);
                }
            } else {
                return found;
            }
        }
    }
}
