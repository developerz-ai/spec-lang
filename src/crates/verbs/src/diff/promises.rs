//! What a `fn` or a rule promises whoever calls it, where its notes say something else in the other program: what it may
//! write and what else it uses (`@uses`), and how it may fail beyond its guards (`@fails`). A wider promise is told
//! whether or not any run shows it.

use super::pair::{Pairs, Which};
use spec_lang_check::effects::{Effects, infer};
use spec_lang_ir::entries::Named;
use spec_lang_ir::*;
use std::collections::{BTreeMap, BTreeSet};

/// The notes of one declaration.
struct Notes<'p> {
    info: &'p DeclInfo,
    uses: &'p [String],
    /// Those of `uses` that name an entry.
    entries: &'p [Named],
    fails: &'p [ErrorRef],
}

/// The named entries of a state that may be written; `None`: any of them.
type Entries = Option<BTreeSet<String>>;

/// By the names that the declarations have in the new program.
#[derive(Default)]
struct Promise {
    /// Absent: without the note a private declaration promises nothing.
    uses: Option<Uses>,
    fails: Option<BTreeSet<String>>,
}

#[derive(Default)]
struct Uses {
    writes: BTreeMap<String, Entries>,
    /// `http.call`, `seats.read`.
    others: BTreeSet<String>,
}

fn notes(p: &Program, d: DeclRef) -> Option<Notes<'_>> {
    Some(match d {
        DeclRef::Fn(f) => {
            let f = p.func(f);
            Notes { info: &f.info, uses: &f.uses, entries: &[], fails: &f.fails }
        }
        DeclRef::Rule(r) => {
            let r = p.rule(r);
            Notes { info: &r.info, uses: &r.uses, entries: &r.entries, fails: &r.fails }
        }
        _ => return None,
    })
}

impl Promise {
    fn of(pairs: &Pairs<'_>, which: Which, d: DeclRef) -> Promise {
        let p = pairs.program(which);
        let Some(notes) = notes(p, d) else { return Promise::default() };
        let is_said = |there: bool| notes.info.is_pub || there;
        let error = |e: &ErrorRef| {
            let new = e.ty.and_then(|t| if which == Which::New { Some(t) } else { pairs.type_of(which, t) });
            new.map_or_else(|| e.name.clone(), |t| pairs.program(Which::New).ty(t).info.name.clone())
        };
        Promise {
            uses: is_said(!notes.uses.is_empty()).then(|| Uses::of(pairs, which, &notes)),
            fails: is_said(!notes.fails.is_empty()).then(|| notes.fails.iter().map(error).collect()),
        }
    }
}

impl Uses {
    fn of(pairs: &Pairs<'_>, which: Which, notes: &Notes<'_>) -> Uses {
        let mut out = Uses::default();
        for text in notes.uses {
            let named = notes.entries.iter().find(|n| n.text == *text);
            let label = named.map_or(text, |n| &n.label);
            let (what, effect) = label.rsplit_once('.').unwrap_or((label, ""));
            let what_now = now(pairs, which, notes.info.module, what);
            if effect != "write" {
                out.others.insert(format!("{what_now}.{effect}"));
                continue;
            }
            let entries = out.writes.entry(what_now.clone()).or_insert_with(|| Some(BTreeSet::new()));
            match (named, entries.as_mut()) {
                (Some(n), Some(entries)) => {
                    let text = n.text.strip_suffix(".write").unwrap_or(&n.text);
                    let key = text.strip_prefix(what).unwrap_or(text);
                    let key = key.split_whitespace().collect::<Vec<_>>().join(" ");
                    entries.insert(format!("{what_now}{key}"));
                }
                _ => *entries = None,
            }
        }
        out
    }
}

/// What the new program calls the state `name` that a note of `from` names, or the handler of that name. A renamed state
/// is the same state.
fn now(pairs: &Pairs<'_>, which: Which, from: ModuleId, name: &str) -> String {
    let p = pairs.program(which);
    let (state, rest) = name.split_once('.').map_or((name, ""), |(state, _)| (state, &name[state.len()..]));
    let ids = (0..).map(StateId).zip(&p.states);
    let of = ids.filter(|(_, s)| s.info.name == state).min_by_key(|(_, s)| s.info.module != from);
    let there = of.and_then(|(s, _)| if which == Which::New { Some(s) } else { pairs.state(which, s) });
    there.map_or_else(|| name.to_string(), |s| format!("{}{rest}", pairs.program(Which::New).state(s).info.name))
}

fn listed<'x>(all: impl IntoIterator<Item = &'x String>) -> String {
    all.into_iter().map(|x| format!("`{x}`")).collect::<Vec<_>>().join(" and ")
}

/// What `new` promises that `old` did not, and what no more: `may write any entry of `seats`; before, only
/// `seats[Seat(org, user: user)]``.
pub(super) fn said(pairs: &Pairs<'_>, [old, new]: [DeclRef; 2]) -> Vec<String> {
    let (old, new) = (Promise::of(pairs, Which::Old, old), Promise::of(pairs, Which::New, new));
    let mut out = Vec::new();
    if let (Some(old), Some(new)) = (&old.uses, &new.uses) {
        let states: BTreeSet<&String> = old.writes.keys().chain(new.writes.keys()).collect();
        out.extend(states.into_iter().filter_map(|s| wrote(s, old.writes.get(s), new.writes.get(s))));
        out.extend(others(&old.others, &new.others, ["uses", "too"], ["uses", "no more"]));
    }
    if let (Some(old), Some(new)) = (&old.fails, &new.fails) {
        out.extend(others(old, new, ["may fail", "too"], ["fails", "no more"]));
    }
    out
}

/// What the bodies of both programs do.
pub(crate) struct Done([(Vec<Effects>, Vec<Effects>); 2]);

impl Done {
    pub(crate) fn of(pairs: &Pairs<'_>) -> Done {
        Done([Which::Old, Which::New].map(|w| infer(pairs.program(w))))
    }

    /// What `d` may use: what its note says, else what its body does. Who writes a state may read it.
    fn uses(&self, pairs: &Pairs<'_>, which: Which, d: DeclRef) -> BTreeSet<String> {
        let (p, (fns, rules)) = (pairs.program(which), &self.0[which.i()]);
        let Some(notes) = notes(p, d) else { return BTreeSet::new() };
        let done = match d {
            DeclRef::Fn(f) => fns.get(f.index()),
            DeclRef::Rule(r) => rules.get(r.index()),
            _ => None,
        };
        let labels: BTreeSet<String> = if notes.uses.is_empty() {
            done.map(|e| e.labels(p, notes.info.module)).unwrap_or_default()
        } else {
            let label =
                |text: &String| notes.entries.iter().find(|n| n.text == *text).map_or(text, |n| &n.label).clone();
            notes.uses.iter().map(label).collect()
        };
        let named = labels.iter().map(|label| match label.rsplit_once('.') {
            Some((what, effect)) => format!("{}.{effect}", now(pairs, which, notes.info.module, what)),
            None => label.clone(),
        });
        let mut out: BTreeSet<String> = named.collect();
        let read: Vec<String> =
            out.iter().filter_map(|label| Some(format!("{}.read", label.strip_suffix(".write")?))).collect();
        out.extend(read);
        out
    }
}

/// What the new one may do that the old one might not: use something else, write more of a state, fail otherwise.
pub(crate) fn wider(pairs: &Pairs<'_>, done: &Done, [old, new]: [DeclRef; 2]) -> Vec<String> {
    let (was, is) = (done.uses(pairs, Which::Old, old), done.uses(pairs, Which::New, new));
    let more: Vec<&String> = is.difference(&was).collect();
    // Whoever writes a state now reads it too, and that is said once.
    let is_said = |label: &&String| {
        let writes = label.strip_suffix(".read").map(|state| format!("{state}.write"));
        !writes.is_some_and(|writes| more.contains(&&writes))
    };
    let new_ones: Vec<&String> = more.iter().copied().filter(|label| is_said(label)).collect();
    let mut out = Vec::new();
    out.extend((!new_ones.is_empty()).then(|| format!("uses {} too", listed(new_ones))));
    let (old, new) = (Promise::of(pairs, Which::Old, old), Promise::of(pairs, Which::New, new));
    if let (Some(old), Some(new)) = (&old.uses, &new.uses) {
        for (state, entries) in &new.writes {
            let is_more = match (old.writes.get(state), entries) {
                (Some(Some(was)), Some(now)) => !now.is_subset(was),
                (Some(Some(_)), None) => true,
                _ => false,
            };
            out.extend(wrote(state, old.writes.get(state), Some(entries)).filter(|_| is_more));
        }
    }
    if let (Some(old), Some(new)) = (&old.fails, &new.fails) {
        out.extend(
            others(old, new, ["may fail", "too"], ["fails", "no more"])
                .into_iter()
                .filter(|_| !new.is_subset(old))
                .take(1),
        );
    }
    out
}

fn others(old: &BTreeSet<String>, new: &BTreeSet<String>, more: [&str; 2], less: [&str; 2]) -> Vec<String> {
    let said = |all: Vec<&String>, [before, after]: [&str; 2]| {
        (!all.is_empty()).then(|| format!("{before} {} {after}", listed(all)))
    };
    let (more, less) = (said(new.difference(old).collect(), more), said(old.difference(new).collect(), less));
    more.into_iter().chain(less).collect()
}

/// How the writes of one state differ.
fn wrote(state: &str, old: Option<&Entries>, new: Option<&Entries>) -> Option<String> {
    Some(match (old, new) {
        (was, now) if was == now => return None,
        (None, _) => format!("may write `{state}`; before, nothing of it"),
        (_, None) => format!("may write nothing of `{state}` any more"),
        (Some(Some(was)), Some(None)) => format!("may write any entry of `{state}`; before, only {}", listed(was)),
        (Some(None), Some(Some(now))) => format!("may write only {}; before, any entry of `{state}`", listed(now)),
        (Some(Some(was)), Some(Some(now))) if was.is_subset(now) => {
            format!("may write {} too", listed(now.difference(was)))
        }
        (Some(Some(was)), Some(Some(now))) if now.is_subset(was) => {
            format!("may write {} no more", listed(was.difference(now)))
        }
        // Nothing here shows that two keys are the same, or that they are not.
        (Some(Some(was)), Some(Some(now))) => format!("may write {}; before, {}", listed(now), listed(was)),
        (Some(None), Some(None)) => return None,
    })
}
