//! A proof as the search has it, with a name for each fact, and as the kernel takes it.

use super::graph::Name;
use spec_lang_proof::{Cert, Closing, FactId, Rule, Step, TermId};
use std::collections::{BTreeMap, BTreeSet};

/// A closed branch. Every [`FactId`] in it is a [`Name`].
#[derive(Clone, Debug)]
pub struct Closed {
    pub steps: Vec<(Rule, Name)>,
    pub end: End,
    /// The facts of the branches around it that it leans on, and those of its own.
    pub needs: BTreeSet<Name>,
}

#[derive(Clone, Debug)]
pub enum End {
    Close(Closing),
    /// One branch for each part of the `Or`, the part under the name before it.
    Split(Name, Vec<(Name, Closed)>),
    Cut(TermId, Vec<(Name, Closed)>),
}

impl Closed {
    /// A branch that ends so, after these steps; those nothing leans on are left out.
    pub fn new(steps: Vec<(Rule, Name)>, end: End) -> Closed {
        let mut needs = match &end {
            End::Close(why) => match why {
                Closing::Congruence(uses) => uses.iter().map(|f| f.0).collect(),
                Closing::Arith(uses) => uses.iter().map(|(f, _)| f.0).collect(),
            },
            End::Split(or, kids) => std::iter::once(*or).chain(of_kids(kids)).collect(),
            End::Cut(_, kids) => of_kids(kids).collect::<BTreeSet<Name>>(),
        };
        let mut kept = Vec::new();
        for (rule, name) in steps.into_iter().rev() {
            if needs.remove(&name) {
                needs.extend(facts(&mut rule.clone()).into_iter().map(|f| f.0));
                kept.push((rule, name));
            }
        }
        kept.reverse();
        Closed { steps: kept, end, needs }
    }
}

fn of_kids(kids: &[(Name, Closed)]) -> impl Iterator<Item = Name> {
    kids.iter().flat_map(|(case, kid)| kid.needs.iter().copied().filter(move |n| n != case))
}

/// The certificate: facts by their place, terms from `known` on, only those that are named.
pub fn write(proof: Closed, first: u32, made: &[spec_lang_proof::Term], known: usize) -> Cert {
    let mut steps = Vec::new();
    let mut places: Vec<Name> = (0..first).collect();
    lay(proof, &mut places, &mut steps);
    // The terms the steps name, with those they are made of, numbered without gaps.
    let mut named: BTreeSet<usize> = steps.iter_mut().flat_map(terms).map(|t| t.0 as usize).collect();
    for n in (0..made.len()).rev() {
        if named.contains(&(known + n)) {
            named.extend(made[n].args.iter().map(|a| a.0 as usize));
        }
    }
    let kept: Vec<usize> = named.into_iter().filter(|&n| n >= known).collect();
    let number: BTreeMap<usize, usize> = kept.iter().copied().zip(known..).collect();
    let renumber = |t: &mut TermId| {
        if let Some(&n) = number.get(&(t.0 as usize)) {
            t.0 = u32::try_from(n).unwrap_or(u32::MAX);
        }
    };
    let mut out: Vec<spec_lang_proof::Term> = kept.iter().map(|&n| made[n - known].clone()).collect();
    out.iter_mut().flat_map(|t| &mut t.args).for_each(renumber);
    steps.iter_mut().flat_map(terms).for_each(renumber);
    Cert { terms: out, steps }
}

fn lay(proof: Closed, places: &mut Vec<Name>, out: &mut Vec<Step>) {
    let mark = places.len();
    // Names only grow along a branch.
    let place = |places: &[Name], f: &mut FactId| {
        f.0 = places.binary_search(&f.0).map_or(u32::MAX, |n| u32::try_from(n).unwrap_or(u32::MAX));
    };
    for (mut rule, name) in proof.steps {
        facts(&mut rule).into_iter().for_each(|f| place(places, f));
        out.push(Step::Rule(rule));
        places.push(name);
    }
    let kids = match proof.end {
        End::Close(mut why) => {
            match &mut why {
                Closing::Congruence(uses) => uses.iter_mut().for_each(|f| place(places, f)),
                Closing::Arith(uses) => uses.iter_mut().for_each(|(f, _)| place(places, f)),
            }
            out.push(Step::Close(why));
            Vec::new()
        }
        End::Split(or, kids) => {
            let mut or = FactId(or);
            place(places, &mut or);
            out.push(Step::Split(or));
            kids
        }
        End::Cut(on, kids) => {
            out.push(Step::Cut(on));
            kids
        }
    };
    for (case, kid) in kids {
        let mark = places.len();
        places.push(case);
        lay(kid, places, out);
        places.truncate(mark);
    }
    places.truncate(mark);
}

/// Every place in a rule that names a fact.
pub fn facts(rule: &mut Rule) -> Vec<&mut FactId> {
    match rule {
        Rule::Conjunct { and: id, .. }
        | Rule::Negate { not: id }
        | Rule::Instance { forall: id, .. }
        | Rule::Witness { exists: id, .. }
        | Rule::Shape { is: id } => vec![id],
        Rule::Congruence { uses, .. } => uses.iter_mut().collect(),
        Rule::Linear { uses, .. } => uses.iter_mut().map(|(id, _)| id).collect(),
        Rule::Exhaust { .. }
        | Rule::Modulo { .. }
        | Rule::Read { .. }
        | Rule::Differ { .. }
        | Rule::SumLe { .. }
        | Rule::SumMember { .. } => Vec::new(),
    }
}

/// Every place in a step that names a term.
fn terms(step: &mut Step) -> Vec<&mut TermId> {
    match step {
        Step::Cut(t) => vec![t],
        Step::Rule(rule) => match rule {
            Rule::Congruence { gives: t, .. }
            | Rule::Linear { gives: t, .. }
            | Rule::Instance { at: t, .. }
            | Rule::Exhaust { of: t }
            | Rule::Modulo { of: t, .. }
            | Rule::Read { of: t } => vec![t],
            Rule::Differ { left, right, .. } | Rule::SumLe { left, right, .. } => vec![left, right],
            Rule::SumMember { sum, member, .. } => vec![sum, member],
            Rule::Conjunct { .. } | Rule::Negate { .. } | Rule::Witness { .. } | Rule::Shape { .. } => Vec::new(),
        },
        Step::Split(_) | Step::Close(_) => Vec::new(),
    }
}
