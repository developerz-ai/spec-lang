//! What a program does that no check says: each small change that nobody would notice is a question to a person, asked
//! with the smallest input on which it shows. The answer is a check, so what is answered is not asked again.
//!
//! | Module | Holds |
//! |---|---|
//! | `cost` | which question comes first |
//! | `pin` | an answer as a row or a test |
//! | `tell` | the questions as text and JSON |
//!
//! Nothing is asked that was not run: the check for yes passes on the program and fails on the changed one, and the
//! check for no the other way round. A question is the story of the first.

mod cost;
mod pin;
mod tell;

use crate::diff::{Parted, Parting, parting};
use crate::edit::{Change, Edit, Request, propose};
use crate::story::{Line, Word, story};
use crate::test::{Fate, Judge, Trial, all, is_red};
use crate::{Loaded, Overlay, Project};
pub use cost::Cost;
use cost::Costs;
use pin::{Pin, Pinned, Whose};
use spec_lang_cache::{Store, run_heard};
use spec_lang_ir::*;
use spec_lang_mutate::{Mutant, Op, changes};
use spec_lang_syntax::Span;
use spec_lang_testing::{Config, Runner, Status};
use spec_lang_types::Checked;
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
    /// Those that show only with a `@pii` or a `@secret` value, which no question may hold.
    pub hidden: usize,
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
    Hidden,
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
    if found.is_empty() { Err(format!("the program has no file {}", file.display())) } else { Ok(found) }
}

/// Ask about `decls`. A program with a red check has another question to answer first.
pub fn ask(
    project: &Project,
    loaded: &Loaded<Checked>,
    decls: &[DeclRef],
    config: Config,
    store: &Store,
) -> Result<Asked, String> {
    let checks = run_heard(&loaded.program, loaded.index(), &all(loaded), config, store, &|_| {});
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
                        Came::Hidden => out.hidden += 1,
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
            Parted::At(parting) => {
                let pin = Pin::of(&self.trial.base.program, &parting);
                if pin.hides() {
                    return Came::Hidden;
                }
                self.candidate(m, &parting, &pin).map_or(Came::Unsaid, |c| Came::Asks(Box::new(c)))
            }
        }
    }

    fn candidate(&self, m: &Mutant, parting: &Parting, pin: &Pin<'_>) -> Option<Candidate> {
        let changed = self.trial.overlay(m)?;
        let (yes, no) = (pin.write(Whose::Today)?, pin.write(Whose::Changed)?);
        let question = self.question(m, parting, &changed, [&yes, &no])?;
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
    fn question(&self, m: &Mutant, parting: &Parting, changed: &Overlay, [yes, no]: [&Pinned; 2]) -> Option<Question> {
        let (p, unchanged) = (self.p(), Overlay::new());
        let today = self.told(&unchanged, yes).ok()?;
        let otherwise = self.told(changed, no).ok()?;
        for (there, pinned) in [(changed, yes), (&unchanged, no)] {
            if !matches!(self.told(there, pinned), Err(NotTold::Red)) {
                return None;
            }
        }
        Some(Question {
            about: self.costs.cost(m, parting),
            decl: p.qualified(p.info(parting.call.to)),
            lines: today.0,
            today: today.1,
            otherwise: otherwise.1,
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

    /// A name that no declaration of the program and none of `others` has.
    fn free(&self, name: &str, others: &BTreeSet<String>) -> String {
        let p = self.p();
        let is_taken = |name: &str| others.contains(name) || p.own().any(|d| p.info(d).name == name);
        let numbered = (2..).map(|n| format!("{name}_{n}"));
        std::iter::once(name.to_string()).chain(numbered).find(|name| !is_taken(name)).unwrap_or_default()
    }

    /// The story of the check that `pinned` makes in the program with `unwritten`, when it passes: what leads there, and
    /// what comes of it.
    fn told(&self, unwritten: &Overlay, pinned: &Pinned) -> Result<(Vec<Line>, Vec<String>), NotTold> {
        let (project, name) = (self.trial.project, self.free(pinned.name(), &BTreeSet::new()));
        let there = propose(project, unwritten, &only(pinned.edit(&name))).map_err(|_| NotTold::NoProgram)?;
        let there = project.check_known(&there.edits, &self.trial.store).map_err(|_| NotTold::NoProgram)?;
        let check = pinned.check(&there.program.prog, &name).ok_or(NotTold::NoProgram)?;
        let judged = Runner::new(&there.program, self.trial.config).check(check);
        if judged.check.status != Status::Pass {
            return Err(NotTold::Red);
        }
        let mut lines = story(&there.program, check, &judged, self.trial.config).lines;
        let from = lines.iter().rposition(|l| l.word != Word::Then).map_or(0, |i| i + 1);
        let then = lines.split_off(from).into_iter().map(|l| l.text).collect();
        Ok((lines, then))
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

    /// Asks `c` too, unless an answer to one before it settles it: its check notices this change as well.
    fn choose(&self, c: Candidate, chosen: &mut Chosen) {
        if let Some(i) = with_stack(|| self.settled(&c.changed, &chosen.checks)) {
            chosen.questions[i].settles += 1;
            return;
        }
        let [yes, no] = [&c.yes, &c.no].map(|x| self.free(x.name(), &chosen.names));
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

/// Why a check has no story to ask with.
enum NotTold {
    NoProgram,
    Red,
}

fn only(edit: Edit) -> Request {
    Request { edits: vec![edit], ..Request::default() }
}
