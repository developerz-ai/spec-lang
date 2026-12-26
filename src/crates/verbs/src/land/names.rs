//! The program of before with the names of today. A new name is given there by the edit that gives one, which changes
//! nothing that the program says. So what has only another name reads the same in both, and what lost a guarantee
//! together with its old name is found by its new one.

use crate::diff::{Guess, Pairs, Which, alike, recalled};
use crate::edit::{Change, Edit, Request, propose};
use crate::pin::only;
use crate::{Loaded, Overlay, Project};
use spec_lang_ir::DeclRef;
use spec_lang_ledger::Lock;
use spec_lang_types::Checked;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// `old`, the program of `before`, with each declaration, field, variant and parameter that is in `new` too called as it is
/// there; and what is taken for one under two names, though the lock file does not say so. A guess that is not the only one
/// is not made: [`Names::as_if`] makes it for whoever asks.
pub(super) fn called<'a>(
    before: &'a Project,
    old: Loaded<Checked>,
    new: &'a Loaded<Checked>,
) -> (Names<'a>, Vec<Guess>) {
    let mut names = Names { before, new, old, edits: Overlay::new(), first: BTreeMap::new(), renamed: Vec::new() };
    // What neither the lock file nor its own name says to be there still.
    let unsaid: BTreeSet<String> = {
        let ids = |of: &Loaded<Checked>| of.index().decls.iter().map(|e| e.id.clone()).collect::<BTreeSet<_>>();
        let there = ids(new);
        names.old.index().decls.iter().filter(|e| !there.contains(&e.id)).map(|e| e.name.clone()).collect()
    };
    let others = names.both(&[]).into_iter().map(|x| x.names).filter(|[then, now]| then != now);
    let by_lock: Vec<[String; 2]> = others.filter(|[then, _]| !unsaid.contains(then)).collect();
    names.renamed = outermost(&by_lock);
    names.declarations(&[]);
    let guesses = {
        // The text says it of these: it is the same word for word.
        let renamed: Vec<[String; 2]> = names
            .both(&[])
            .into_iter()
            .map(|x| x.names)
            .filter(|[then, _]| unsaid.contains(names.then(then)))
            .collect();
        let mut all = alike(&names.pairs(), &|name| renamed.iter().any(|[then, _]| then == name));
        let sure = outermost(&renamed).into_iter().map(|[then, now]| {
            let is_only = !all.iter().any(|g| g.then == then);
            Guess { then, now, is_only }
        });
        all.splice(..0, sure.collect::<Vec<_>>());
        all.extend(
            names
                .under_old_names()
                .into_iter()
                .filter(|g| !all.iter().any(|x| (&x.then, &x.now) == (&g.then, &g.now)))
                .collect::<Vec<_>>(),
        );
        all
    };
    let sure: Vec<(String, String)> =
        guesses.iter().filter(|g| g.is_only && g.then != g.now).map(|g| (g.then.clone(), g.now.clone())).collect();
    names.declarations(&sure);
    names.members();
    (names, guesses)
}

pub(super) struct Names<'a> {
    before: &'a Project,
    new: &'a Loaded<Checked>,
    /// The program of before, called anew as far as that could be done.
    pub(super) old: Loaded<Checked>,
    /// What is another in the texts of `before`.
    edits: Overlay,
    /// What each was called there, by the name it was given.
    first: BTreeMap<String, String>,
    /// What the lock file says to have another name now: the one it had, and the one it has.
    pub(super) renamed: Vec<[String; 2]>,
}

/// A declaration of both.
struct Both {
    /// Its name and its module in the old program, then in the new one.
    names: [String; 2],
    modules: [String; 2],
}

impl<'a> Names<'a> {
    /// The same where `guess` is so; `None` where nobody can hold the one against the other.
    pub(super) fn as_if(&self, guess: &Guess) -> Option<Names<'a>> {
        if self.then(&guess.then) == guess.now {
            return self.by_name();
        }
        let old = self.before.check(&self.edits).ok()?;
        let mut names =
            Names { old, edits: self.edits.clone(), first: self.first.clone(), renamed: Vec::new(), ..*self };
        names.declarations(&[(guess.then.clone(), guess.now.clone())]);
        names.members();
        let there = |names: &Names<'_>| {
            let now = names.new.index().by_name(&guess.now)?.r;
            names.pairs().there(Which::New, now)
        };
        there(&names).is_some().then_some(names)
    }

    /// The program of before, where each declaration is the one that has its name now, whatever the lock file says.
    fn by_name(&self) -> Option<Names<'a>> {
        let new = self.new.index();
        let was = self.before.check(&Overlay::new()).ok()?;
        let one = |name: &String| Some((name.clone(), new.by_name(name)?.id.clone()));
        let mut moves: BTreeMap<String, String> = was.index().decls.iter().filter_map(|e| one(&e.name)).collect();
        moves.retain(|name, id| name != id);
        let edits = Overlay::from([(PathBuf::from(Lock::FILE), Some(Lock { moves }.to_string()))]);
        let old = self.before.check(&edits).ok()?;
        Some(Names { old, edits, first: BTreeMap::new(), renamed: Vec::new(), ..*self })
    }

    /// What `name` was called before.
    pub(super) fn then<'n>(&'n self, name: &'n str) -> &'n str {
        self.first.get(name).map_or(name, String::as_str)
    }

    /// What is another one now, by the lock file or by its text, and what has the name that it had: whoever says that
    /// name now means this one.
    fn under_old_names(&self) -> Vec<Guess> {
        let pairs = self.pairs();
        let [p, q] = [Which::Old, Which::New].map(|which| pairs.program(which));
        let taken = pairs.index(Which::Old).decls.iter().filter(|e| !p.is_part(e.r)).filter_map(|e| {
            let first = self.then(&e.name);
            let d = pairs.index(Which::New).by_name(first)?.r;
            let is_other = pairs.there(Which::New, d) != Some(e.r) && p.kind_of(e.r) == q.kind_of(d);
            is_other.then(|| Guess { then: e.name.clone(), now: first.to_string(), is_only: false })
        });
        taken.collect()
    }

    fn pairs(&self) -> Pairs<'_> {
        Pairs::of([&self.old.program.prog, &self.new.program.prog], self.old.index(), self.new.index())
    }

    /// Each declaration that is in both, in the order of the old text. What `more` says is one goes before what is found.
    fn both(&self, more: &[(String, String)]) -> Vec<Both> {
        let pairs = self.pairs();
        let one = |which: Which, d: DeclRef| {
            let (p, entry) = (pairs.program(which), pairs.index(which).get(d)?);
            (!p.is_part(d)).then(|| (entry.name.clone(), p.module(p.info(d).module).name.clone()))
        };
        let there = |d: DeclRef, name: &str| {
            let said =
                more.iter().find(|(then, _)| then == name).and_then(|(_, now)| pairs.index(Which::New).by_name(now));
            said.map(|e| e.r).or_else(|| pairs.there(Which::Old, d))
        };
        let old = pairs.index(Which::Old).decls.iter();
        let both = old.filter_map(|e| {
            let ((then, from), (now, to)) = (one(Which::Old, e.r)?, one(Which::New, there(e.r, &e.name)?)?);
            Some(Both { names: [then, now], modules: [from, to] })
        });
        both.collect()
    }

    /// Put each declaration where it stands now, and call it what it is called now.
    fn declarations(&mut self, more: &[(String, String)]) {
        let mut all = self.both(more);
        let before: Vec<String> = all.iter().map(|x| x.names[0].clone()).collect();
        if all.iter().all(|x| x.names[0] == x.names[1]) {
            return;
        }
        let mut goes: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, Both { names: [then, _], modules: [from, to] }) in all.iter().enumerate() {
            let is_member =
                then.strip_prefix(from.as_str()).is_some_and(|name| name.trim_start_matches('.').contains('.'));
            if from != to && !is_member {
                goes.entry(to.clone()).or_default().push(i);
            }
        }
        for (to, which) in goes {
            let edits = which.iter().map(|i| edit(&all[*i].names[0], Change::Move { to: to.clone() })).collect();
            // Those that go to one place may need each other there, so they go together.
            if self.makes(&Request { edits, ..Request::default() }) {
                for i in which {
                    let then = all[i].names[0].clone();
                    let last = then.rsplit('.').next().unwrap_or(&then);
                    now_is(&mut all, &then, &format!("{to}.{last}"));
                }
            }
        }
        for i in 0..all.len() {
            let [then, now] = all[i].names.clone();
            let (Some((outer, _)), Some((there, name))) = (then.rsplit_once('.'), now.rsplit_once('.')) else {
                continue;
            };
            if then != now
                && outer == there
                && self.makes(&only(edit(&then, Change::Rename { at: None, to: name.into() })))
            {
                now_is(&mut all, &then, &now);
            }
        }
        for (Both { names: [name, _], .. }, before) in all.iter().zip(before) {
            if *name != before {
                let first = self.first.remove(&before).unwrap_or(before);
                self.first.insert(name.clone(), first);
            }
        }
        self.load(&all);
    }

    /// Call every variant, field and parameter what it is called now.
    fn members(&mut self) {
        let pairs = self.pairs();
        let all = pairs.all().filter(|[a, _]| !pairs.program(Which::Old).is_part(*a));
        let of = |[a, b]: [DeclRef; 2]| Some((pairs.index(Which::Old).get(a)?.name.clone(), recalled(&pairs, [a, b])));
        let all: Vec<(String, Vec<(String, String)>)> = all.filter_map(of).filter(|(_, new)| !new.is_empty()).collect();
        for (of, new) in &all {
            for (at, to) in new {
                self.makes(&only(edit(of, Change::Rename { at: Some(at.clone()), to: to.clone() })));
            }
        }
        if !all.is_empty() {
            self.load(&self.both(&[]));
        }
    }

    /// Whether the edit can be made. One that cannot leaves the old name, and it is known by its identity alone: so what
    /// was no `pub` stays in its module, where something else names it.
    fn makes(&mut self, request: &Request) -> bool {
        let made = propose(self.before, &self.edits, request).map(|made| made.edits);
        let made = made.ok().filter(|edits| self.before.check(edits).is_ok());
        made.map(|edits| self.edits = edits).is_some()
    }

    /// The program with the edits. What is in both has one identity in both.
    fn load(&mut self, all: &[Both]) {
        let id_now = |now: &str| self.new.index().by_name(now).map(|e| e.id.clone());
        let mut moves: BTreeMap<String, String> =
            all.iter().filter_map(|Both { names: [then, now], .. }| Some((then.clone(), id_now(now)?))).collect();
        let taken: BTreeSet<String> = moves.values().cloned().collect();
        let others = self.old.index().decls.iter().filter(|e| e.id != e.name && !taken.contains(&e.id));
        let others: Vec<(String, String)> = others.map(|e| (e.name.clone(), e.id.clone())).collect();
        for (name, id) in others {
            moves.entry(name).or_insert(id);
        }
        moves.retain(|name, id| name != id);
        self.edits.insert(PathBuf::from(Lock::FILE), Some(Lock { moves }.to_string()));
        if let Ok(old) = self.before.check(&self.edits) {
            self.old = old;
        }
    }
}

/// Those that are not renamed for what they are written in.
fn outermost(renamed: &[[String; 2]]) -> Vec<[String; 2]> {
    let is_inside = |[then, now]: &&[String; 2]| {
        renamed.iter().any(|x| [then, now].iter().zip(x).all(|(name, outer)| is_in(name, outer)))
    };
    renamed.iter().filter(|x| !is_inside(x)).cloned().collect()
}

/// Whether what is called `name` is written inside of `outer`.
fn is_in(name: &str, outer: &str) -> bool {
    name.strip_prefix(outer).is_some_and(|rest| rest.starts_with('.'))
}

fn edit(target: &str, change: Change) -> Edit {
    Edit { target: target.into(), base: None, change }
}

/// What was called `then` is called `now`, and what is written inside of it goes with it.
fn now_is(all: &mut [Both], then: &str, now: &str) {
    for Both { names: [name, _], .. } in all {
        if let Some(rest) = name.strip_prefix(then).filter(|rest| rest.is_empty() || rest.starts_with('.')) {
            *name = format!("{now}{rest}");
        }
    }
}
