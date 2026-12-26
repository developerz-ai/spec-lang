//! A `fn` that reads a state with an `@access`, and is called by one that says who asks, runs over the rows that they may
//! read (`crates/lir/README.md`, Rows). What it promises holds of these as well: a claim is proven when it is proven of the
//! `fn` in the text and of its copy, and what stands against it says over whose rows.

use crate::audit::Audit;
use crate::draw::Decl;
use crate::run::{Level, Report, Ruling};
use spec_lang_ir::FnId;
use spec_lang_lir::Lir;
use spec_lang_lir::facts::{Callee, Facts};
use std::collections::{BTreeMap, BTreeSet};

/// The copies of these declarations.
pub(crate) fn of(lir: &Lir, decls: &[Decl]) -> Vec<Decl> {
    let all = (0..).map(FnId).take(lir.fns.len()).map(Decl::Fn);
    all.filter(|d| d.copy_of(lir).is_some() && decls.contains(&d.origin(lir))).collect()
}

/// A message as the text has the names: a copy has one of its own, that nobody wrote.
pub(crate) fn plain(lir: &Lir, says: &str) -> String {
    let copies = lir.fns.iter().filter_map(|f| f.copy_of.as_ref().map(|c| (&f.info.name, &lir.func(c.func).info.name)));
    copies.fold(says.to_string(), |says, (copy, own)| says.replace(&format!("`{copy}`"), &format!("`{own}`")))
}

/// `over the rows that `mine` may read`, by every `fn` that says who asks and comes to the copy.
fn over(lir: &Lir, facts: &Facts, copy: Decl) -> String {
    let Decl::Fn(copy) = copy else { return String::new() };
    let asks = lir.queries.iter().filter(|q| facts.callee(Callee::Fn(**q)).calls.contains(&Callee::Fn(copy)));
    let names: Vec<String> = asks.map(|q| format!("`{}`", lir.func(*q).info.name)).collect();
    match names.as_slice() {
        [] => "over some of the rows".into(),
        [one] => format!("over the rows that {one} may read"),
        [first, rest @ ..] => format!("over the rows that {first} or {} may read", rest.join(" or ")),
    }
}

/// Makes one report of a declaration and its copies.
pub(crate) fn join(lir: &Lir, facts: &Facts, reports: &mut [Report], copies: Vec<Report>) {
    for copy in copies {
        let origin = copy.decl.origin(lir);
        if let Some(own) = reports.iter_mut().find(|r| r.decl == origin) {
            let over = over(lir, facts, copy.decl);
            add(own, copy, &over);
        }
    }
}

/// How far a ruling is from a proof.
fn rank(l: &Level) -> u8 {
    match l {
        Level::Proven { .. } => 0,
        Level::Unknown { counter: None, .. } => 1,
        Level::Unknown { counter: Some(_), .. } => 2,
        Level::Refuted(_) => 3,
    }
}

type Place = (u32, u32, u32, String);

/// The claim of the text that a ruling is on: the numbers behind equal names may differ between the two.
fn place(c: &Ruling) -> Place {
    let name = c.key.rsplit_once('~').map_or(c.key.as_str(), |(name, _)| name);
    (c.span.file.0, c.span.lo, c.span.hi, name.to_string())
}

fn add(own: &mut Report, copy: Report, over: &str) {
    let mut worst: BTreeMap<Place, &Ruling> = BTreeMap::new();
    for c in &copy.claims {
        let held = worst.entry(place(c)).or_insert(c);
        if rank(&c.level) > rank(&held.level) {
            *held = c;
        }
    }
    let mut asked = BTreeSet::new();
    for c in &mut own.claims {
        let at = place(c);
        let there = worst.get(&at).copied();
        asked.insert(at);
        match there {
            Some(there) if rank(&there.level) > rank(&c.level) => {
                (c.level, c.reached) = (there.level.clone(), there.reached);
                (c.rests, c.leans) = (there.rests.clone(), there.leans.clone());
                c.untested.clone_from(&there.untested);
                c.over = Some(over.to_string());
            }
            Some(there) => {
                if let (Level::Proven { steps, never }, Level::Proven { steps: more, never: too }) =
                    (&mut c.level, &there.level)
                {
                    (*steps, *never) = ((*steps).max(*more), *never && *too);
                    c.reached = c.reached.min(there.reached);
                    c.rests.extend(there.rests.iter().cloned());
                    c.leans.extend(there.leans.iter().cloned());
                    c.untested.extend(&there.untested);
                }
            }
            None => {
                // Behind a piece that nobody looked into there may be one that was never asked.
                if let (Some(piece), Level::Proven { .. }) = (copy.not_seen.first(), &c.level) {
                    c.level =
                        Level::Unknown { why: format!("a piece is not looked into: {}", piece.says()), counter: None };
                    c.over = Some(over.to_string());
                }
            }
        }
    }
    let new = worst.iter().filter(|(at, _)| !asked.contains(*at));
    let new: Vec<Ruling> = new.map(|(_, c)| Ruling { over: Some(over.to_string()), ..(*c).clone() }).collect();
    own.claims.extend(new);
    for n in copy.not_seen {
        if !own.not_seen.iter().any(|o| (o.span, &o.what) == (n.span, &n.what)) {
            own.not_seen.push(n);
        }
    }
    own.unasked.extend(copy.unasked);
    own.unsound.extend(copy.unsound.into_iter().map(|mut u| {
        u.by = format!("{} {over}", u.by);
        u
    }));
    own.refused.extend(copy.refused.into_iter().map(|r| format!("{r}, {over}")));
    own.took += copy.took;
    let Audit { runs, undecided, entered, untried, wrong, one_of: _, stopped, hides, branches, refuses, tried: _ } =
        copy.audit;
    let all = &mut own.audit;
    (all.runs, all.undecided) = (all.runs + runs, all.undecided + undecided);
    (all.entered, all.untried) = (all.entered + entered, all.untried + untried);
    all.wrong.extend(wrong);
    all.stopped.extend(stopped);
    all.hides |= hides;
    all.refuses.extend(refuses);
    all.branches.add(&branches);
}
