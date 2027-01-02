//! What somebody can do and see who calls: a new declaration beside one that refuses some, and an answer that is another
//! one.

use super::refusals::states_of;
use super::weaker::{Finder, in_a_row, on_a_line, quoted};
use crate::diff::{Which, Witness};
use spec_lang_ir::{DeclRef, Program, StateId, Trigger};
use std::collections::BTreeSet;

/// The parameter that says who calls.
const CALLER: &str = "by";

/// What is written and read there: whose states.
type Does<'f> = &'f dyn Fn(DeclRef) -> BTreeSet<StateId>;

fn triggers(p: &Program, d: DeclRef) -> &[Trigger] {
    match d {
        DeclRef::Fn(f) => &p.func(f).triggers,
        DeclRef::Rule(r) => &p.rule(r).triggers,
        _ => &[],
    }
}

/// Whether nobody calls by this trigger: time or an event starts it.
fn is_by_itself(t: &Trigger) -> bool {
    matches!(t, Trigger::Event { .. } | Trigger::Word { timer: Some(_), .. })
}

pub(super) fn runs_by_itself(p: &Program, d: DeclRef) -> bool {
    triggers(p, d).iter().any(is_by_itself)
}

/// Whether somebody else can call it: another module, or whoever a trigger is for.
fn is_callable(p: &Program, d: DeclRef) -> bool {
    matches!(d, DeclRef::Fn(_) | DeclRef::Rule(_)) && (p.info(d).is_pub || !triggers(p, d).iter().all(is_by_itself))
}

/// The words by which somebody has it called, `http.post`: who comes that way is another one than who comes by `cli`, or than
/// another module. Or those by which it starts `by_itself`, `every` and the events.
fn ways_in(p: &Program, d: DeclRef, by_itself: bool) -> BTreeSet<String> {
    let word = |t: &Trigger| match t {
        Trigger::Word { word, .. } if word.library == word.name || by_itself => word.name.clone(),
        Trigger::Word { word, .. } => format!("{}.{}", word.library, word.name),
        Trigger::Event { event, .. } => p.qualified(&p.event(*event).info),
    };
    triggers(p, d).iter().filter(|t| is_by_itself(t) == by_itself).map(word).collect()
}

impl Finder<'_> {
    /// Whether a caller is told something of the states by `d`, and the two answers are not the same: who may see what is
    /// said there and in no clause.
    pub(super) fn tells_a_caller(&self, d: DeclRef, w: &Witness) -> bool {
        let p = self.pairs.program(Which::Old);
        let params = match d {
            DeclRef::Fn(f) => &p.func(f).params,
            DeclRef::Rule(r) => &p.rule(r).params,
            _ => return false,
        };
        let is_known = params.iter().any(|x| x.name == CALLER)
            || self.pairs.index(Which::Old).clauses(p, d).iter().any(|c| c.note == "access");
        let is_reply = w.old != w.new || w.differs.is_empty();
        let q = self.pairs.program(Which::New);
        let is_state = |place: &str| q.states.iter().any(|s| place.split('[').next() == Some(&s.info.name[..]));
        let is_sent = w.differs.iter().any(|(place, ..)| !is_state(place));
        let is_told = is_reply && (is_known || !triggers(p, d).is_empty()) || is_sent && is_known;
        is_told && !self.helpers[0].reads(d).is_empty()
    }

    /// What a declaration that somebody can call, and could not before, writes though another one refuses some who write
    /// it, or by what it writes; or gives to read, where another one asks who reads. Not where it has every clause that the
    /// other one has.
    pub(super) fn goes_round(&self, d: DeclRef) -> Vec<String> {
        let (q, does) = (self.pairs.program(Which::New), &self.helpers[1]);
        let there = self.pairs.there(Which::New, d);
        let is_new = match there {
            // What an event starts does what whoever announces it wants.
            None if is_callable(q, d) || runs_by_itself(q, d) => "is new".to_string(),
            Some(was) => {
                let p = self.pairs.program(Which::Old);
                let [called, started] = [false, true].map(|by_itself| {
                    let (now, then) = (ways_in(q, d, by_itself), ways_in(p, was, by_itself));
                    now.difference(&then).map(|w| format!("`{w}`")).collect::<Vec<_>>()
                });
                match (&called[..], &started[..]) {
                    _ if is_callable(q, d) && !is_callable(p, was) => "can be called now".into(),
                    ([], []) => return Vec::new(),
                    ([], by) => format!("is started by {} now", in_a_row(by)),
                    (by, _) => format!("can be called by {} now", in_a_row(by)),
                }
            }
            None => return Vec::new(),
        };
        let clauses = |d: DeclRef, notes: &[&str]| -> Vec<String> {
            let all = self.pairs.index(Which::New).clauses(q, d).into_iter();
            let refuse = all.filter(|c| notes.contains(&c.note.as_str()));
            refuse.map(|c| quoted(&c.note, &on_a_line(q.snippet(c.span)))).collect()
        };
        const ALL: [&str; 3] = ["access", "guard", "pre"];
        let own = clauses(d, &ALL);
        let names = |all: Vec<DeclRef>| -> String {
            in_a_row(&all.into_iter().map(|d| format!("`{}`", q.qualified(q.info(d)))).collect::<Vec<_>>())
        };
        let states = |all: &BTreeSet<StateId>| names(all.iter().map(|s| DeclRef::State(*s)).collect());
        // Those that were there before and have one of these clauses that the new one has not.
        let stricter = |notes: &[&str]| -> Vec<DeclRef> {
            let callable = q.own().filter(|x| matches!(x, DeclRef::Fn(_) | DeclRef::Rule(_)));
            let before = callable.filter(|x| self.pairs.there(Which::New, *x).is_some());
            before.filter(|x| clauses(*x, notes).iter().any(|clause| !own.contains(clause))).collect()
        };
        // Which of them do so with some of these `states`, and with which.
        let meets = |all: Vec<DeclRef>, states: &BTreeSet<StateId>, does: Does<'_>| {
            let all: Vec<DeclRef> = all.into_iter().filter(|x| !does(*x).is_disjoint(states)).collect();
            let met: BTreeSet<StateId> = all.iter().flat_map(|x| does(*x)).filter(|s| states.contains(s)).collect();
            (all, met)
        };
        let beside = |what: &str, notes: &[&str], (all, met): &(Vec<DeclRef>, BTreeSet<StateId>)| -> Option<String> {
            let first = *all.first()?;
            Some(if own.is_empty() {
                let has = if notes.len() == 1 { "`@access`" } else { "guard" };
                let have = if all.len() == 1 { "has" } else { "have" };
                format!("{is_new}: it {what} {} and has no {has}, as {} {have}", states(met), names(all.clone()))
            } else {
                let behind = in_a_row(&clauses(first, notes));
                let own = in_a_row(&own);
                format!(
                    "{is_new}: it {what} {}, as {} does behind {behind}; its own is {own}",
                    states(met),
                    names(vec![first])
                )
            })
        };
        let written = does.written(d);
        if written.is_empty() {
            // Whoever writes answers for what it writes.
            let read = |x: DeclRef| if does.written(x).is_empty() { does.reads(x) } else { BTreeSet::new() };
            let notes = ["access"];
            return beside("reads", &notes, &meets(stricter(&notes), &does.reads(d), &read)).into_iter().collect();
        }
        let guarded = meets(stricter(&ALL), &written, &|x| does.written(x));
        let mut out: Vec<String> = beside("writes", &ALL, &guarded).into_iter().collect();
        let left = written.difference(&guarded.1).copied().collect();
        let (refusing, met) = meets(stricter(&ALL), &left, &|x| states_of(&does.refuses_by(x)));
        if !refusing.is_empty() {
            let refuse = if refusing.len() == 1 { "refuses" } else { "refuse" };
            out.push(format!("{is_new}: it writes {}, by which {} {refuse}", states(&met), names(refusing)));
        }
        out
    }
}
