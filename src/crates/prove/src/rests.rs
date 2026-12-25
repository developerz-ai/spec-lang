//! What a proof leans on and nobody has shown: a promise of what the declaration calls, or one of its own that a run gets
//! past before it comes to the claim. A run that breaks such a promise is stopped there, so the proof stands; what it does
//! not say is that the promise is kept, and of a `foreign` body nobody can. A run that comes to a hole ends there, too, and
//! what will stand in its place is no part of the proof.
//!
//! Where a call is known that breaks the promise, the proof is of what never happens there: it is not called one.

use crate::claim::{End, Owed};
use crate::copies;
use crate::draw::Decl;
use crate::run::{Level, Report, Ruling, hidden_body};
use spec_lang_ir::{FnId, RuleId};
use spec_lang_lir::{Contract, Info, Lir};
use spec_lang_syntax::Span;
use std::collections::{BTreeMap, BTreeSet};

/// A promise that a proof leans on, and that has none itself, or a hole.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Rest {
    /// `m.fast#post`, `m.later?hole`.
    pub claim: String,
    /// How it is known: `sampled`, `assumed` or `stated`.
    pub level: &'static str,
    pub why: String,
    /// The call that breaks it, where one is known.
    pub call: Option<String>,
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
        let c = &mut reports[i].claims[j];
        let mut broken = rests.iter().filter_map(|r| Some((&r.claim, r.call.as_ref()?)));
        if let Some((claim, call)) = broken.next() {
            let more = match broken.count() {
                0 => String::new(),
                n => format!("; and on {n} more"),
            };
            let why = format!("leans on `{claim}`, which a call breaks: {call}{more}");
            c.level = Level::Unknown { why, counter: None };
        }
        c.rests = rests;
    }
}

fn of(lir: &Lir, reports: &[Report], places: &Places, (own, c): ((usize, usize), &Ruling)) -> BTreeSet<Rest> {
    let mut out = c.rests.clone();
    // That a call of the declaration within it keeps the claim is what a proof of every call that ends may take as given.
    let mut seen = BTreeSet::from([own]);
    let mut work: Vec<(usize, &Owed)> = c.leans.iter().map(|owed| (own.0, owed)).collect();
    while let Some((by, owed)) = work.pop() {
        let Some(at) = owed.at else {
            // Whoever calls it answers for that, and is ruled on, but for these.
            let r = &reports[by];
            out.extend(r.unasked.iter().filter(|u| u.owes.is(&owed.end)).map(|u| u.rest(&r.name)));
            continue;
        };
        if owed.end == End::Body {
            out.extend(of_a_body(lir, reports, at));
            continue;
        }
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
                work.extend(c.leans.iter().map(|owed| (i, owed)));
                out.extend(c.rests.iter().cloned());
            } else {
                out.insert(not_proven(c));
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

/// What is open in a declaration that a proof does not follow, only that it is done: any promise in it, or a piece of it.
fn of_a_body(lir: &Lir, reports: &[Report], at: Span) -> BTreeSet<Rest> {
    let mut out = BTreeSet::new();
    let of: Vec<&Report> = reports.iter().filter(|r| place(r.span) == place(at)).collect();
    for r in &of {
        out.extend(r.claims.iter().filter(|c| c.kind.promised() && !is_proven(c)).map(not_proven));
        let piece = r.not_seen.first().map(|_| unseen(lir, r.decl));
        out.extend(piece);
    }
    if of.is_empty() {
        let fns = (0..).map(FnId).take(lir.fns.len()).map(Decl::Fn);
        let rules = (0..).map(RuleId).take(lir.rules.len()).map(Decl::Rule);
        out.extend(fns.chain(rules).find(|d| place(d.info(lir).span) == place(at)).map(|d| unseen(lir, d)));
    }
    out
}

/// A declaration with a piece that nobody looked into.
fn unseen(lir: &Lir, d: Decl) -> Rest {
    let (level, why) = hidden_body(d.body(lir)).unwrap_or(("stated", "nobody looked into all of it"));
    Rest { claim: d.info(lir).qualified.clone(), level, why: why.into(), call: None }
}

/// A promise with a ruling that is no proof.
fn not_proven(c: &Ruling) -> Rest {
    let level = if c.sampled().is_some() { "sampled" } else { "stated" };
    let (why, call) = match &c.level {
        Level::Refuted(k) | Level::Unknown { counter: Some(k), .. } => ("a call breaks it", Some(k.call.clone())),
        Level::Proven { .. } | Level::Unknown { counter: None, .. } => ("not proven", None),
    };
    Rest { claim: c.key.clone(), level, why: why.into(), call }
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
        let (level, why) = hidden_body(d.body(lir)).unwrap_or(("stated", "nobody looked into it"));
        Some(Rest { claim: format!("{}{what}", info.qualified), level, why: why.into(), call: None })
    };
    let said = fns.chain(rules).find_map(promises);
    said.unwrap_or(Rest { claim: "a promise".into(), level: "stated", why: "nobody looked into it".into(), call: None })
}
