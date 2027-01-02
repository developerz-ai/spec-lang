//! What is wrong beside a mistake. An answer for each kind of mistake costs whoever writes a run for each, so all are told
//! at once that do not follow from another: those of declarations that do not lean on one that is wrong.

use spec_lang_diag::Diag;
use spec_lang_ir::refs::decl_refs;
use spec_lang_ir::{DeclRef, Program, RuleId, TraceSet, Ty};
use std::collections::{BTreeMap, BTreeSet};

/// The declarations that are wrong or lean on one that is.
pub(crate) enum Leaning {
    /// Nothing is wrong yet.
    Nothing,
    On {
        wrong: BTreeSet<DeclRef>,
        /// Those of them that lean on one with a note that is wrong: what others have of a declaration by its notes,
        /// `forget.most`, nobody knows.
        noted: BTreeSet<DeclRef>,
    },
    /// Nobody knows: a mistake is of no declaration.
    All,
}

impl Leaning {
    pub(crate) fn on(p: &Program, errors: &[Diag]) -> Self {
        if errors.is_empty() {
            return Leaning::Nothing;
        }
        let Some(wrong) = errors.iter().map(|d| decl_of(p, d)).collect::<Option<BTreeSet<_>>>() else {
            return Leaning::All;
        };
        if wrong.iter().any(|d| acts_unnamed(*d)) {
            return Leaning::All;
        }
        let leans = leans(&decl_refs(p));
        let noted = errors.iter().filter(|d| d.is_of_a_note()).filter_map(|d| decl_of(p, d)).collect();
        Leaning::On { wrong: with_leaning(wrong, &leans), noted: with_leaning(noted, &leans) }
    }

    /// Whether the mistakes can be why the types say `d`. Types are written on what others see, so a body that calls a
    /// wrong one is judged all the same. What events a trace holds and what a call fails with are read off the bodies, and
    /// that nobody knows a type may be for the part that is missing.
    pub(crate) fn brings(&self, p: &Program, d: &Diag) -> bool {
        let Some(of) = decl_of(p, d) else { return false };
        if is_of_an_event(d) && traces_a_state(p, of) && self.may_miss_a_writer() {
            return true;
        }
        let Leaning::On { wrong, noted } = self else { return false };
        if !wrong.contains(&of) {
            return is_of_an_event(d) && traced_by(p, of).any(|r| wrong.contains(&DeclRef::Rule(r)));
        }
        is_of_an_event(d) || noted.contains(&of) || ["E-TYPE-AMBIG", "E-NAME-UNKNOWN"].contains(&d.code)
    }

    /// Whether a rule may write a state, or be called from outside, that is not known to: it is wrong itself, or the app
    /// that names it is.
    fn may_miss_a_writer(&self) -> bool {
        match self {
            Leaning::Nothing => false,
            Leaning::On { wrong, .. } => wrong.iter().any(|d| matches!(d, DeclRef::Rule(_) | DeclRef::App(_))),
            Leaning::All => true,
        }
    }

    /// The same for what hangs on every write of a state: whose a row is, each rule that makes one says.
    pub(crate) fn with_what_they_write(self, p: &Program) -> Self {
        let Leaning::On { mut wrong, noted } = self else { return self };
        let refs = decl_refs(p);
        let states = refs.iter().filter(|(d, _)| wrong.contains(d)).flat_map(|(_, on)| on);
        let states: Vec<DeclRef> = states.copied().filter(|on| matches!(on, DeclRef::State(_))).collect();
        wrong.extend(states);
        Leaning::On { wrong: with_leaning(wrong, &leans(&refs)), noted }
    }

    /// Those of `found` that follow from no other mistake.
    pub(crate) fn apart(&self, p: &Program, found: Vec<Diag>) -> Vec<Diag> {
        match self {
            Leaning::Nothing => found,
            Leaning::On { wrong, .. } => {
                let is_apart = |d: &Diag| decl_of(p, d).is_some_and(|of| !wrong.contains(&of));
                found.into_iter().filter(is_apart).collect()
            }
            Leaning::All => Vec::new(),
        }
    }
}

/// Whether `d` speaks of the calls that may be the event of a step.
fn is_of_an_event(d: &Diag) -> bool {
    [Some(&d.message), d.expected.as_ref(), d.found.as_ref()]
        .into_iter()
        .flatten()
        .any(|text| text.contains("a call of "))
}

/// The rules and tasks whose calls are the events of the traces that `d` is of.
fn traced_by(p: &Program, d: DeclRef) -> impl Iterator<Item = RuleId> + '_ {
    traces(p, d).flat_map(|set| p.caused_by(set))
}

/// Whether a trace of `d` names a state whose writers may not all be known: in a program that loads none does.
fn traces_a_state(p: &Program, d: DeclRef) -> bool {
    traces(p, d).any(|set| !set.writers.is_empty())
}

fn traces(p: &Program, d: DeclRef) -> impl Iterator<Item = &TraceSet> {
    let params = match d {
        DeclRef::Law(l) => &p.law(l).params[..],
        DeclRef::Fn(f) => &p.func(f).params,
        DeclRef::Test(t) => &p.test(t).params,
        _ => &[],
    };
    params.iter().filter_map(|x| if let Ty::Trace(set) = &x.ty { Some(set) } else { None })
}

/// Who names each, by `refs`: what each names.
fn leans(refs: &BTreeMap<DeclRef, BTreeSet<DeclRef>>) -> BTreeMap<DeclRef, Vec<DeclRef>> {
    let mut leans: BTreeMap<DeclRef, Vec<DeclRef>> = BTreeMap::new();
    for (d, on) in refs {
        on.iter().for_each(|on| leans.entry(*on).or_default().push(*d));
    }
    leans
}

/// `all`, and what leans on one of them, by `leans`: who leans on each.
fn with_leaning(mut all: BTreeSet<DeclRef>, leans: &BTreeMap<DeclRef, Vec<DeclRef>>) -> BTreeSet<DeclRef> {
    let mut todo: Vec<DeclRef> = all.iter().copied().collect();
    while let Some(on) = todo.pop() {
        todo.extend(leans.get(&on).into_iter().flatten().filter(|d| all.insert(**d)));
    }
    all
}

/// Whether `d` has a say in what does not name it: a flow judges each write to its field.
fn acts_unnamed(d: DeclRef) -> bool {
    match d {
        DeclRef::Flow(_)
        | DeclRef::Handler(_)
        | DeclRef::Pretend(_)
        | DeclRef::Device(_)
        | DeclRef::Note(_)
        | DeclRef::Kind(_) => true,
        DeclRef::Type(_)
        | DeclRef::Const(_)
        | DeclRef::State(_)
        | DeclRef::Fn(_)
        | DeclRef::Rule(_)
        | DeclRef::Test(_)
        | DeclRef::Law(_)
        | DeclRef::App(_)
        | DeclRef::Event(_) => false,
    }
}

/// The declaration that `d` is about: the one it names, or the one it stands in.
pub(crate) fn decl_of(p: &Program, d: &Diag) -> Option<DeclRef> {
    if let Some(name) = &d.decl {
        return p.own().find(|x| p.qualified(p.info(*x)) == **name);
    }
    let at = d.span?;
    let holds = |x: &DeclRef| {
        let of = p.info(*x).span;
        of.file == at.file && of.lo <= at.lo && at.hi <= of.hi
    };
    p.own().find(holds)
}
