//! What a proof leans on and nobody has shown: a promise of what the declaration calls, or one of its own that a run gets
//! past before it comes to the claim. A run that breaks such a promise is stopped there, so the proof stands; what it does
//! not say is that the promise is kept, and of a `foreign` body nobody can. A run that comes to a hole ends there, too, and
//! what will stand in its place is no part of the proof.

use crate::claim::End;
use crate::copies;
use crate::draw::Decl;
use crate::run::{Level, Report, Ruling};
use spec_lang_ir::{FnId, RuleId};
use spec_lang_lir::{Body, Contract, Info, Lir};
use spec_lang_syntax::Span;
use std::collections::{BTreeMap, BTreeSet};

/// A promise that a proof leans on, and that has none itself, or a hole.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Rest {
    /// `m.fast#post`, `m.later?hole`.
    pub claim: String,
    /// How it is known: `sampled`, `assumed` or `stated`.
    pub level: &'static str,
    pub why: &'static str,
}

/// The rulings on the claims of one place in the text, by report and claim: of a generic declaration one for each
/// instance.
type Places = BTreeMap<(u32, u32, u32), Vec<(usize, usize)>>;

/// Says of each proof in `reports` what it rests on, by way of the proofs it leans on too.
pub(crate) fn settle(lir: &Lir, reports: &mut [Report]) {
    let mut places = Places::new();
    for (i, r) in reports.iter().enumerate() {
        for (j, c) in r.claims.iter().enumerate() {
            places.entry(place(c.span)).or_default().push((i, j));
        }
    }
    let mut found = Vec::new();
    for (i, r) in reports.iter().enumerate() {
        for (j, c) in r.claims.iter().enumerate().filter(|(_, c)| !c.leans.is_empty() && is_proven(c)) {
            found.push(((i, j), of(lir, reports, &places, ((i, j), c))));
        }
    }
    for ((i, j), rests) in found {
        reports[i].claims[j].rests = rests;
    }
}

fn of(lir: &Lir, reports: &[Report], places: &Places, (own, c): ((usize, usize), &Ruling)) -> BTreeSet<Rest> {
    let mut out = c.rests.clone();
    // That a call of the declaration within it keeps the claim is what a proof of every call that ends may take as given.
    let (mut seen, mut work) = (BTreeSet::from([own]), c.leans.iter().collect::<Vec<_>>());
    while let Some(owed) = work.pop() {
        let Some(at) = owed.at else { continue };
        let here = places.get(&place(at)).into_iter().flatten();
        let mut here = here.filter(|(i, j)| same(lir, &reports[*i].claims[*j].end, &owed.end)).peekable();
        if here.peek().is_none() {
            out.insert(nobody_asked(lir, at, &owed.end));
        }
        for &(i, j) in here {
            let c = &reports[i].claims[j];
            if !seen.insert((i, j)) {
                continue;
            }
            if is_proven(c) {
                work.extend(&c.leans);
                out.extend(c.rests.iter().cloned());
            } else {
                let level = if c.sampled().is_some() { "sampled" } else { "stated" };
                let why = match c.level {
                    Level::Refuted(_) | Level::Unknown { counter: Some(_), .. } => "a call breaks it",
                    Level::Proven { .. } | Level::Unknown { counter: None, .. } => "not proven",
                };
                out.insert(Rest { claim: c.key.clone(), level, why });
            }
        }
    }
    out
}

/// Whether two ends are those of one promise: of a `fn` and of its copy over some of the rows.
fn same(lir: &Lir, a: &End, b: &End) -> bool {
    match (a, b) {
        (End::Stop { code, span, says }, End::Stop { code: with, span: at, says: words }) => {
            (code, span) == (with, at) && (says == words || copies::plain(lir, says) == copies::plain(lir, words))
        }
        _ => a == b,
    }
}

fn is_proven(c: &Ruling) -> bool {
    matches!(c.level, Level::Proven { .. })
}

fn place(at: Span) -> (u32, u32, u32) {
    (at.file.0, at.lo, at.hi)
}

/// A promise there is no ruling on: its declaration has a `foreign` body, is of a library or was not asked about, or the
/// looks ended before it.
fn nobody_asked(lir: &Lir, at: Span, end: &End) -> Rest {
    let fns = (0..).map(FnId).zip(&lir.fns).map(|(f, d)| (Decl::Fn(f), &d.info, &d.post));
    let rules = (0..).map(RuleId).zip(&lir.rules).map(|(r, d)| (Decl::Rule(r), &d.info, &d.post));
    let promises = |(d, info, post): (Decl, &Info, &Vec<Contract>)| {
        let what = if post.iter().any(|c| c.span == at) {
            "#post"
        } else if *end == End::of_result(info.span) {
            "#result"
        } else {
            let holds = |b: Span| b.file == at.file && b.lo <= at.lo && at.hi <= b.hi;
            d.body(lir).expr().filter(|e| holds(e.span)).map(|_| "")?
        };
        let (level, why) = match d.body(lir) {
            Body::Extern(_) => ("assumed", "a foreign body"),
            Body::Expr(_) | Body::Machine(_) | Body::Template => ("stated", "nobody looked into it"),
        };
        Some(Rest { claim: format!("{}{what}", info.qualified), level, why })
    };
    let said = fns.chain(rules).find_map(promises);
    said.unwrap_or(Rest { claim: "a promise".into(), level: "stated", why: "nobody looked into it" })
}
