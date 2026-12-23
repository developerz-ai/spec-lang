//! Which entries of a state a rule writes, and which its `@uses` lets it: `seats[Seat(org, user: user)].write`
//! ([decision 011](../../../../../docs/decisions/011-writes-name-their-entries.md)).
//!
//! | A write is | When its key | Then |
//! |---|---|---|
//! | [`Answer::Named`] | is the named one, each `let` put in for its name | nothing is left to ask |
//! | [`Answer::Other`] | is made of parameters, constants and states not yet written, and is not a named one; runs over the state itself; is not there | the rule is refused |
//! | [`Answer::Asked`] | came from a list, a `var` or a state written before | the run asks, at the write: [`Ask`] |
//!
//! A call of a rule writes what that rule does, with the arguments put in. What the called rule cannot see it has to
//! name itself: its caller sees no more than its note.

mod term;
mod walk;

pub use term::{Head, Term};
pub use walk::is_keyed;

use crate::expr::{Callee, ExprKind, Place, PlaceRoot, PlaceStep};
use crate::ids::{RuleId, StateId};
use crate::name::Name;
use crate::program::Program;
use crate::visit::walk_expr;
use spec_lang_syntax::Span;
use walk::Walk;

/// An entry in a rule's `@uses`, or a part of one.
#[derive(Clone, Debug)]
pub struct Named {
    /// As written: `seats[Seat(org, user: user)].write`.
    pub text: String,
    /// The effect without the key: `seats.write`.
    pub label: String,
    /// Its root is a state, its first step a key. The keys are read in the world before the rule.
    pub place: Place,
    /// The clause of the note.
    pub span: Span,
}

impl Named {
    pub fn state(&self) -> Option<StateId> {
        if let PlaceRoot::State(s) = self.place.root { Some(s) } else { None }
    }
}

/// A write that the run has to ask about: whether its entry is a named one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ask {
    /// The written place, or the call that writes.
    pub at: Span,
    pub state: StateId,
    /// The rule that is called there. What it names is asked, before it runs.
    pub through: Option<RuleId>,
}

/// One write of a rule, its own or through a call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Write {
    pub state: StateId,
    /// From the state to what is written. Empty: all of it.
    pub path: Vec<Step>,
    /// The written place, or the call that writes.
    pub at: Span,
    pub through: Option<RuleId>,
    /// Where it stands, when a rule without a note of its own does not tell its entry.
    pub hidden: Option<Hidden>,
}

/// A write that a called rule does not tell the entry of, and does not name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hidden {
    pub rule: RuleId,
    pub at: Span,
    /// What the rule is called with, by parameter, as its caller says it. Empty where the caller calls it through another.
    pub given: Vec<(String, Key)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Field(Name),
    At(Key),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Key {
    /// One of these. None: the write is never come to.
    Seen(Vec<Term>),
    /// Each entry of this state in turn.
    Each(StateId),
    /// From a list, a `var`, or a state that was written before.
    Unseen,
    /// Not seen inside the rule that is called: its caller cannot ask.
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Named,
    Asked,
    Other,
}

/// What `r` writes, in the order of its text.
pub fn writes(p: &Program, r: RuleId) -> Vec<Write> {
    Walk::of(p, r).body()
}

/// The path a note names, or `None` when a key in it is not made of parameters, constants and states alone.
pub fn named_path(p: &Program, r: RuleId, named: &Named) -> Option<Vec<Step>> {
    let mut walk = Walk::of(p, r);
    let path = walk.steps(&named.place);
    let is_seen = |s: &Step| matches!(s, Step::Field(_)) || matches!(s, Step::At(Key::Seen(terms)) if terms.len() == 1);
    (walk.is_still() && path.iter().all(is_seen)).then_some(path)
}

/// Whether `n` names an entry under an id that the rule makes: the text says which writes those are, and no run asks.
pub fn is_new(p: &Program, n: &Named) -> bool {
    let keys = n.place.path.iter().filter_map(|s| if let PlaceStep::Index(key) = s { Some(key) } else { None });
    let mut found = false;
    for key in keys {
        walk_expr(p, key, &mut |x| found |= matches!(x.kind, ExprKind::Call { callee: Callee::Effect(_), .. }));
    }
    found
}

/// Each write of `r` to a state of which its note names entries only, and whether the note lets it.
pub fn answers(p: &Program, r: RuleId) -> Vec<(Write, Answer)> {
    let d = p.rule(r);
    let is_wide = |label: &String| d.uses.contains(label);
    let named: Vec<(StateId, Vec<Step>)> = d
        .entries
        .iter()
        .filter(|n| !is_wide(&n.label))
        .filter_map(|n| Some((n.state()?, named_path(p, r, n)?)))
        .collect();
    let of = |s: StateId| named.iter().filter(move |(state, _)| *state == s).map(|(_, path)| &path[..]);
    let writes = if named.is_empty() { Vec::new() } else { writes(p, r) };
    let asked = writes.into_iter().filter(|w| of(w.state).next().is_some());
    asked.map(|w| (answer(&of(w.state).collect::<Vec<_>>(), &w), w)).map(|(a, w)| (w, a)).collect()
}

/// Whether `n` of `r` names an entry that `w` may write.
pub fn is_met(p: &Program, r: RuleId, n: &Named, w: &Write) -> bool {
    let Some(name) = named_path(p, r, n) else { return true };
    let may = |path: &Vec<Step>| holds(&name, path, w.state) != Answer::Other;
    n.state() == Some(w.state) && one_by_one(&w.path).iter().any(may)
}

/// What the run of `r` has to ask.
pub(crate) fn asks(p: &Program, r: RuleId) -> Vec<Ask> {
    let mut asks = Vec::new();
    for (w, answer) in answers(p, r) {
        let ask = Ask { at: w.at, state: w.state, through: w.through };
        if answer == Answer::Asked && !asks.contains(&ask) {
            asks.push(ask);
        }
    }
    asks
}

/// Whether the entries in `named` hold what `w` writes.
fn answer(named: &[&[Step]], w: &Write) -> Answer {
    let mut answer = Answer::Named;
    for path in one_by_one(&w.path) {
        let held = named.iter().map(|n| holds(n, &path, w.state));
        match held.min_by_key(|a| *a as u8) {
            Some(Answer::Named) => {}
            Some(Answer::Asked) => answer = Answer::Asked,
            Some(Answer::Other) | None => return Answer::Other,
        }
    }
    answer
}

/// Whether the entry `named` holds the one at `path`: what is under a name is named.
fn holds(named: &[Step], path: &[Step], state: StateId) -> Answer {
    let mut answer = Answer::Named;
    for (i, name) in named.iter().enumerate() {
        let (Step::At(Key::Seen(name)), Some(Step::At(key))) = (name, path.get(i)) else {
            if path.get(i) == Some(name) { continue } else { return Answer::Other }
        };
        let is_new = || name.iter().any(|t| t.any(&|t| *t == Term::Fresh));
        match key {
            Key::Seen(key) if key == name => {}
            Key::Seen(_) | Key::Hidden => return Answer::Other,
            Key::Each(of) if *of == state && i == 0 => return Answer::Other,
            // Which ids the rule made is known where they have their names, and not from the outside of one.
            Key::Each(_) | Key::Unseen if is_new() => return Answer::Other,
            Key::Each(_) | Key::Unseen => answer = Answer::Asked,
        }
    }
    answer
}

/// Each path that `path` may be, with one term for each key that is seen.
pub fn one_by_one(path: &[Step]) -> Vec<Vec<Step>> {
    let mut out: Vec<Vec<Step>> = vec![Vec::new()];
    for step in path {
        let ways: Vec<Step> = match step {
            Step::At(Key::Seen(terms)) => terms.iter().map(|t| Step::At(Key::Seen(vec![t.clone()]))).collect(),
            other => vec![other.clone()],
        };
        out = out
            .iter()
            .flat_map(|before| ways.iter().map(|w| [&before[..], std::slice::from_ref(w)].concat()))
            .collect();
    }
    out
}
