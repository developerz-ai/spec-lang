//! What a program does that no check says: each small change that nobody would notice is a question to a person, asked
//! with the smallest input on which it shows. The answer is a check, so what is answered is not asked again.
//!
//! | Module | Holds |
//! |---|---|
//! | `cost` | which question comes first |
//! | `hidden` | what shows only with a private value: the rule, the change and what to look at, without the value |
//! | `tell` | the questions as text and JSON |
//!
//! Nothing is asked that was not run: the check for yes passes on the program and fails on the changed one, and the
//! check for no the other way round. A question is the story of the first.

mod cost;
mod hidden;
mod tell;

use crate::diff::{Answer, Parted, parting};
use crate::edit::{Change, Edit, Request, propose};
use crate::pin::{NotTold, Pin, Pinned, Teller, only};
use crate::story::Line;
use crate::test::{Fate, Judge, Trial, all, is_red};
use crate::{Loaded, Overlay, Project};
pub use cost::Cost;
use cost::Costs;
pub use hidden::Hidden;
use spec_lang_cache::{Follow, Store, run_heard};
use spec_lang_ir::*;
use spec_lang_mutate::{Mutant, Op, changes};
use spec_lang_syntax::Span;
use spec_lang_testing::{Config, Runner};
use spec_lang_types::Checked;
use spec_lang_wire::shown;
use spec_lang_world::stack::with_stack;
use std::collections::BTreeSet;
use std::path::Path;

/// So many are asked at a time: more is a list nobody reads to its end.
const TOGETHER: usize = 10;

/// So many changes are tried before it is seen whether that is enough.
const LOT: usize = 40;

/// The rules through which a change in a `fn` is looked for, before the `fn` itself is asked.
const THROUGH: usize = 4;

/// What nobody has said yet of some declarations.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    /// Those where a wrong answer costs most come first.
    pub questions: Vec<Question>,
    /// Changes that were tried.
    pub tried: usize,
    /// Those that wait until these questions are answered.
    pub waiting: usize,
    /// Of the tried ones: how many no check notices.
    pub unnoticed: usize,
    /// Those of them on which nothing was found to answer differently: they may mean the same.
    pub alike: usize,
    /// Those that show, but in no way that a test could say.
    pub unsaid: usize,
    /// Those that show only with a `@pii` or a `@secret` value, which no question may hold: what costs most comes first.
    pub hidden: Vec<Hidden>,
    /// Changes of which the checks said nothing: they took too many steps.
    pub undecided: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub about: Cost,
    /// The `fn` or the rule that is asked.
    pub decl: String,
    /// Given, where and when.
    pub lines: Vec<Line>,
    /// What it answers.
    pub today: Vec<String>,
    /// What the changed program answers.
    pub otherwise: Vec<String>,
    /// The place and the text that decide it, and the one with which it would be otherwise.
    pub op: Op,
    pub at: String,
    pub was: String,
    pub is: String,
    /// The answers, each a request to `edit`.
    pub yes: Request,
    pub no: Request,
    /// The change of the program that makes `no` green.
    pub mend: Option<Request>,
    /// How many of the changes that were tried the check for yes notices.
    pub settles: usize,
}

/// A question that could be asked, and the changed program.
struct Candidate {
    changed: Overlay,
    question: Question,
    yes: Pinned,
    no: Pinned,
}

/// What came of a change that no check notices.
enum Came {
    Alike,
    Unsaid,
    Hidden(Box<(Hidden, Overlay)>),
    Asks(Box<Candidate>),
}

/// The questions chosen so far, each with its check for yes and the name that one has among the others.
#[derive(Default)]
struct Chosen {
    questions: Vec<Question>,
    checks: Vec<(Pinned, String)>,
    names: BTreeSet<String>,
}

/// The declarations of one file of a project, by its path there.
pub fn in_file(project: &Project, loaded: &Loaded<Checked>, file: &Path) -> Result<Vec<DeclRef>, String> {
    let p = &loaded.program.prog;
    let is_there = |d: &DeclRef| {
        let of = p.sources.get(p.info(*d).span.file);
        of.and_then(|of| project.path_of(&of.path)).is_some_and(|path| path == file)
    };
    let found: Vec<DeclRef> = p.own().filter(is_there).collect();
    if found.is_empty() { Err(format!("the program has no file {}", shown(file))) } else { Ok(found) }
}

/// Ask about `decls`. A program with a red check has another question to answer first.
pub fn ask(
    project: &Project,
    loaded: &Loaded<Checked>,
    decls: &[DeclRef],
    config: Config,
    store: &Store,
) -> Result<Asked, String> {
    let checks = run_heard(&loaded.program, loaded.index(), &all(loaded), config, store, Follow::default());
    if let Some(red) = checks.report.checks.iter().find(|c| is_red(c)) {
        return Err(format!("{} is red: what the program should do there is said, and it does not", red.name));
    }
    let trial = Trial::of(project, loaded, config, store);
    let judge = Judge::of(&trial);
    let asker = Asker { trial: &trial, costs: Costs::of(&loaded.program.prog) };
    // What can cost most is tried first: nothing that waits costs more than the first of it can.
    let mut all: Vec<(Cost, Mutant)> = decls.iter().flat_map(|d| asker.changes(*d)).collect();
    all.sort_by_key(|(most, _)| *most);
    let (mut out, mut found, mut chosen) = (Asked::default(), Vec::<Candidate>::new(), Chosen::default());
    let mut hidden: Vec<(Hidden, Overlay)> = Vec::new();
    let mut lots = all.chunks(LOT).peekable();
    while let Some(lot) = lots.next().filter(|_| chosen.questions.len() < TOGETHER) {
        out.tried += lot.len();
        for fate in Trial::each(lot, config.jobs, |(_, m)| judge.fate(m, |changed, _| asker.look(m, changed))) {
            match fate {
                Fate::Refused | Fate::Noticed(_) => {}
                Fate::Undecided(_) => out.undecided += 1,
                Fate::Unnoticed(came) => {
                    out.unnoticed += 1;
                    match came {
                        Came::Alike => out.alike += 1,
                        Came::Unsaid => out.unsaid += 1,
                        Came::Hidden(h) => hidden.push(*h),
                        Came::Asks(c) => found.push(*c),
                    }
                }
            }
        }
        found.sort_by_key(|c| c.question.about);
        let next = lots.peek().and_then(|lot| lot.first()).map(|(most, _)| *most);
        let ready = found.partition_point(|c| next.is_none_or(|next| c.question.about <= next));
        for c in found.drain(..ready) {
            if chosen.questions.len() < TOGETHER {
                asker.choose(c, &mut chosen);
            } else {
                out.waiting += 1;
            }
        }
    }
    out.waiting += all.len() - out.tried + found.len();
    hidden.sort_by_key(|(h, _)| h.about);
    out.hidden = hidden.into_iter().filter(|(_, there)| !asker.settles(there, &mut chosen)).map(|(h, _)| h).collect();
    out.questions = chosen.questions;
    Ok(out)
}

struct Asker<'a> {
    trial: &'a Trial<'a>,
    costs: Costs<'a>,
}

impl<'a> Asker<'a> {
    fn p(&self) -> &'a Program {
        &self.trial.base.program.prog
    }

    fn teller(&self) -> Teller<'a> {
        let Trial { project, config, .. } = self.trial;
        Teller { project, program: self.p(), config: *config, store: &self.trial.store }
    }

    /// The changes of `d`, each with the most that it can cost.
    fn changes(&self, d: DeclRef) -> Vec<(Cost, Mutant)> {
        let all = changes(self.p(), d);
        let most = if all.is_empty() { Cost::Reason } else { self.costs.most(self.trial.base.index(), &self.asked(d)) };
        all.into_iter().map(|m| (self.costs.at_most(&m, most), m)).collect()
    }

    /// What tells the program from `there`, the one with `m`.
    fn look(&self, m: &Mutant, there: &Loaded<Checked>) -> Came {
        match parting(self.trial.base, there, &self.asked(m.decl), self.trial.config) {
            Parted::Alike => Came::Alike,
            Parted::Unsaid => Came::Unsaid,
            Parted::At(both) => {
                // Every declaration of the one is in the other, under the same number and with the same types.
                let pins = both.each_ref().map(|answer| Pin::of(&self.trial.base.program, answer));
                if pins.iter().any(|pin| !pin.holes().is_empty()) {
                    let there = self.trial.overlay(m).map(|there| (self.hidden(m, &both, &pins), there));
                    return there.map_or(Came::Unsaid, |h| Came::Hidden(Box::new(h)));
                }
                self.candidate(m, &both, &pins).map_or(Came::Unsaid, |c| Came::Asks(Box::new(c)))
            }
        }
    }

    fn candidate(&self, m: &Mutant, both: &[Answer; 2], [today, changed]: &[Pin<'_>; 2]) -> Option<Candidate> {
        let (yes, no) = (today.write()?, changed.write()?);
        let changed = self.trial.overlay(m)?;
        let question = self.question(m, both, &changed, [&yes, &no])?;
        Some(Candidate { changed, question, yes, no })
    }

    /// Whom to ask about `d`: a rule itself, and for a `fn` first the rules that come to it, for that is what somebody
    /// does.
    fn asked(&self, d: DeclRef) -> Vec<DeclRef> {
        let p = self.p();
        if let DeclRef::Rule(_) = d {
            return vec![d];
        }
        let leaning = self.trial.base.index().leaning_on(d);
        let comes_to = |r: &DeclRef| leaning.contains(r);
        let is_own = |r: &DeclRef| p.module(p.info(*r).module).library.is_none();
        let rules = p.own().filter(|r| matches!(r, DeclRef::Rule(_)) && is_own(r));
        let mut out: Vec<DeclRef> = rules.filter(comes_to).take(THROUGH).collect();
        out.extend(matches!(d, DeclRef::Fn(_)).then_some(d));
        out
    }

    /// Both answers written down and run, on both programs.
    fn question(&self, m: &Mutant, both: &[Answer; 2], changed: &Overlay, [yes, no]: [&Pinned; 2]) -> Option<Question> {
        let (p, unchanged, teller) = (self.p(), Overlay::new(), self.teller());
        let today = teller.told(&unchanged, yes).ok()?;
        let otherwise = teller.told(changed, no).ok()?;
        for (there, pinned) in [(changed, yes), (&unchanged, no)] {
            if !matches!(teller.told(there, pinned), Err(NotTold::Red)) {
                return None;
            }
        }
        Some(Question {
            about: self.costs.cost(m, both),
            decl: p.qualified(p.info(both[0].call.to)),
            lines: today.lines,
            today: today.then,
            otherwise: otherwise.then,
            op: m.op,
            at: p.location(m.span).to_string(),
            was: m.was(p).to_string(),
            is: m.text.clone(),
            yes: only(yes.edit(yes.name())),
            no: only(no.edit(no.name())),
            mend: self.mend(m),
            settles: 1,
        })
    }

    /// The change of `m` as a request to `edit`. Who may call only the one who answers can say, in their own words.
    fn mend(&self, m: &Mutant) -> Option<Request> {
        let p = self.p();
        let info = p.info(m.decl);
        let change = if m.op == Op::GuardGone {
            let DeclRef::Rule(r) = m.decl else { return None };
            let at = p.rule(r).guards.iter().position(|g| g.span.lo <= m.span.lo && m.span.hi <= g.span.hi)?;
            Change::Remove { at: Some(format!("guard[{at}]")) }
        } else {
            let (before, after) = (Span { hi: m.span.lo, ..info.span }, Span { lo: m.span.hi, ..info.span });
            Change::Replace { at: None, with: [p.snippet(before), &m.text, p.snippet(after)].concat() }
        };
        Some(only(Edit { target: p.qualified(info), base: None, change }))
    }

    /// Whether an answer to one that is asked settles this change too: its check notices it as well.
    fn settles(&self, changed: &Overlay, chosen: &mut Chosen) -> bool {
        let by = with_stack(|| self.settled(changed, &chosen.checks));
        by.inspect(|i| chosen.questions[*i].settles += 1).is_some()
    }

    /// Asks `c` too, unless an answer to one before it settles it.
    fn choose(&self, c: Candidate, chosen: &mut Chosen) {
        if self.settles(&c.changed, chosen) {
            return;
        }
        let [yes, no] = [&c.yes, &c.no].map(|x| self.teller().free(x.name(), &chosen.names));
        chosen.questions.push(Question { yes: only(c.yes.edit(&yes)), no: only(c.no.edit(&no)), ..c.question });
        chosen.names.extend([yes.clone(), no]);
        chosen.checks.push((c.yes, yes));
    }

    /// The first of the checks `pinned` that is red with this change.
    fn settled(&self, changed: &Overlay, pinned: &[(Pinned, String)]) -> Option<usize> {
        let (mut unwritten, mut rest) = (changed.clone(), pinned.iter().collect::<Vec<_>>());
        while !rest.is_empty() {
            // The first row of a `fn` may make its table, and the next goes into that one.
            let mut tables = BTreeSet::new();
            let first_there = |(x, _): &&(Pinned, String)| x.table().is_none_or(|f| tables.insert(f));
            let (now, later): (Vec<_>, Vec<_>) = rest.into_iter().partition(first_there);
            let request = Request { edits: now.iter().map(|(x, name)| x.edit(name)).collect(), ..Request::default() };
            unwritten = propose(self.trial.project, &unwritten, &request).ok()?.edits;
            rest = later;
        }
        let there = self.trial.project.check_known(&unwritten, &self.trial.store).ok()?;
        let mut runner = Runner::new(&there.program, self.trial.config);
        pinned.iter().position(|(x, name)| {
            let check = x.check(&there.program.prog, name);
            check.is_some_and(|c| is_red(&runner.check(c).check))
        })
    }
}
