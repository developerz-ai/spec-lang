//! What the checks and the clauses of a program read to hold what they hold: a `fn`, a constant, a rule or a state. Whoever
//! changes one of these changes what is asked, though the text of whoever asks stays.

use super::helpers::By;
use super::short::line;
use super::weaker::{Finder, Sides, in_a_row};
use crate::diff::{Compared, Difference, Which, diff_in_any_world};
use spec_lang_ir::{DeclRef, NameTarget, Program};
use spec_lang_syntax::Span;
use std::collections::{BTreeMap, BTreeSet};

fn body_of_check(p: &Program, d: DeclRef) -> Option<Span> {
    match d {
        DeclRef::Law(l) => Some(p.law(l).body.span),
        DeclRef::Test(t) => Some(p.test(t).body.span),
        _ => None,
    }
}

impl Finder<'_> {
    /// What a check or a clause of before asks by, and is another now.
    pub(super) fn asked_by(&mut self, sides: &Sides<'_>, difference: &Difference) {
        // A rule that was seen to refuse otherwise has said it.
        let is_said = |decl: &str| {
            self.found.weaker.iter().chain(&self.found.tighter).any(|w| w.is.decl == decl && !w.shown.is_empty())
        };
        let mut asked: BTreeMap<DeclRef, BTreeMap<By, Vec<String>>> = BTreeMap::new();
        let mut others: BTreeSet<DeclRef> = BTreeSet::new();
        for [a, b] in self.pairs.all() {
            let Some(who) = self.entry(Which::New, b) else { continue };
            let of = self.helpers[0].of_decl(a).into_iter();
            for (helper, by) in of.filter(|(_, by)| *by != By::Clause || !is_said(&who.name)) {
                let goes_over = self.helpers[0].goes_over(a, helper)
                    && self.pairs.there(Which::Old, helper).is_some_and(|now| self.helpers[1].goes_over(b, now));
                others.extend((by == By::Check && !goes_over).then_some(helper));
                asked.entry(helper).or_default().entry(by).or_default().push(format!("`{}`", who.name));
            }
        }
        // A type says what is drawn, whatever it leans on.
        let is_type = |c: &&Compared| {
            let d = self.pairs.index(Which::New).by_name(&c.is.decl).map(|e| e.r);
            matches!(d, Some(DeclRef::Type(_)))
        };
        let through: Vec<&Compared> = difference.through.iter().filter(is_type).collect();
        for c in difference.changed.iter().chain(through) {
            let Some(now) = self.pairs.index(Which::New).by_name(&c.is.decl) else { continue };
            let Some(was) = self.pairs.there(Which::New, now.r) else { continue };
            // The rows of a table are asked again.
            if c.through.is_empty() && self.entry(Which::Old, was).map(|e| e.runs) == Some(now.runs) {
                continue;
            }
            let Some(asked) = asked.remove(&was) else { continue };
            let is_same = |c: &Compared| c.witnesses.is_empty() && c.was_asked();
            let again = (asked.contains_key(&By::Check) && is_same(c))
                .then(|| diff_in_any_world(sides.old, sides.new, &[now.r], sides.config).ok())
                .flatten()
                .and_then(|again| again.changed.into_iter().next());
            let c = again.as_ref().filter(|again| !again.witnesses.is_empty()).unwrap_or(c);
            let is_same = is_same(c);
            // A clause asks by it, and what it says of something new nobody could ask before.
            let is_beyond = asked.contains_key(&By::Clause) && (c.beyond || self.new_variants(now.r).is_some());
            if is_same && c.limits.is_empty() && !is_beyond {
                continue;
            }
            let of = |by: By| asked.get(&by).map(|all| in_a_row(all));
            let mut what: Vec<String> = Vec::new();
            let has_grown = !others.contains(&was) && self.has_grown([was, now.r]);
            match of(By::Check) {
                Some(who) if has_grown => {
                    self.found.stronger.push((c.is.clone(), format!("it has more items, and {who} asks of each")));
                    if !asked.contains_key(&By::Clause) {
                        continue;
                    }
                }
                who => what.extend(who.map(|who| format!("what is asked by {who} is another thing with it"))),
            }
            what.extend(of(By::Clause).map(|who| format!("what is refused by {who} is another thing with it")));
            if what.is_empty() {
                let who = [By::Shared, By::Subject].iter().filter_map(|by| asked.get(by)).flatten().cloned();
                let who = in_a_row(&who.collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>());
                // It says how much is asked, and the text of whoever asks stays.
                if asked.contains_key(&By::Shared) {
                    self.found.by_runs.insert(c.is.decl.clone());
                }
                let mut answers = self.found.answers.iter_mut().filter(|(is, _)| is.decl == c.is.decl);
                answers
                    .next()
                    .into_iter()
                    .for_each(|(_, how)| *how += &format!("; it stands in what is asked by {who}"));
                continue;
            }
            let shown = c.witnesses.first().map(line);
            let there = self.at(c.is.clone());
            there.looked = shown.is_none().then(|| c.tried());
            there.what.extend(what.into_iter().chain(shown));
        }
        self.asked_by_a_default();
    }

    /// `n <= Plan().most` in a law or a test: what a field is when nobody gives it says how much is asked.
    fn asked_by_a_default(&mut self) {
        let p = self.pairs.program(Which::Old);
        let mut asked: BTreeMap<DeclRef, Vec<String>> = BTreeMap::new();
        for [a, b] in self.pairs.all() {
            let (at, Some(who)) = (body_of_check(p, a), self.entry(Which::New, b)) else { continue };
            let named = at.into_iter().flat_map(|at| p.names_in(at));
            let types: BTreeSet<DeclRef> = named
                .filter_map(|n| if let NameTarget::Decl(d @ DeclRef::Type(_)) = n.to { Some(d) } else { None })
                .collect();
            types.into_iter().for_each(|t| asked.entry(t).or_default().push(format!("`{}`", who.name)));
        }
        for (was, who) in asked {
            let Some(now) = self.pairs.there(Which::Old, was).filter(|now| self.has_another_default([was, *now]))
            else {
                continue;
            };
            let Some(is) = self.named(Which::New, now) else { continue };
            for (_, how) in self.found.answers.iter_mut().filter(|(of, _)| of.decl == is.decl) {
                *how += &format!("; it stands in what is asked by {}", in_a_row(&who));
            }
            self.found.by_runs.insert(is.decl);
        }
    }

    /// A check that compares two parts of the program, of which the one comes to the other now: it holds the program
    /// against itself.
    pub(super) fn against_itself(&mut self) {
        for [a, b] in self.pairs.all().collect::<Vec<_>>() {
            if !self.helpers[0].is_compared(a) {
                continue;
            }
            let there = |d: &DeclRef| self.pairs.there(Which::Old, *d);
            // To be of a type is not to come to a value.
            let is_value =
                |d: &DeclRef| matches!(d, DeclRef::Fn(_) | DeclRef::Rule(_) | DeclRef::Const(_) | DeclRef::State(_));
            let is_new = |x: &DeclRef, y: &DeclRef| {
                if !is_value(y) {
                    return None;
                }
                let [Some(x_now), Some(y_now)] = [there(x), there(y)] else { return None };
                let is_so = self.helpers[1].comes_to(x_now, y_now) && !self.helpers[0].comes_to(*x, *y);
                (is_so && y_now != b).then_some([x_now, y_now])
            };
            let pair = self.helpers[0].compared(a).into_iter().find_map(|[one, other]| {
                let mut all = one.iter().flat_map(|x| other.iter().map(move |y| (*x, *y)));
                all.find_map(|(x, y)| is_new(&x, &y).or_else(|| is_new(&y, &x)))
            });
            let Some([x, y]) = pair.map(|pair| pair.map(|d| self.entry(Which::New, d).map(|e| e.name.clone()))) else {
                continue;
            };
            let (Some(is), Some(x), Some(y)) = (self.named(Which::New, b), x, y) else { continue };
            let there = self.at(is);
            there.what.push(format!("it compares `{x}` with `{y}`, and `{x}` comes to that now"));
            for name in [x, y] {
                there.lean_on(name);
            }
        }
    }

    /// The rules that a law speaks of write no more what it reads, so nothing they do breaks it.
    pub(super) fn unmoved(&mut self) {
        for [a, b] in self.pairs.all().collect::<Vec<_>>() {
            let (DeclRef::Law(x), DeclRef::Law(y)) = (a, b) else { continue };
            let Some(is) = self.named(Which::New, b) else { continue };
            let [was, now] = [self.helpers[0].moved(x), self.helpers[1].moved(y)];
            let there = was.iter().filter_map(|s| self.pairs.there(Which::Old, DeclRef::State(*s)));
            let gone = there.filter(|s| !matches!(s, DeclRef::State(s) if now.contains(s)));
            let names: Vec<String> =
                gone.filter_map(|s| Some(format!("`{}`", self.entry(Which::New, s)?.name))).collect();
            if !names.is_empty() {
                let what = format!("it reads {}, and no rule of its traces writes that any more", in_a_row(&names));
                self.at(is).what.push(what);
            }
        }
    }
}
