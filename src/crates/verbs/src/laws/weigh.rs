//! What a guess would be good for: the small mistakes that it catches, and which of them no check of the program does.

use super::forms::Asks;
use super::scratch::Scratch;
use super::sieve::{EACH, Held, Verdict, asks, causes, hold};
use crate::test::{Trial, is_red};
use crate::{Loaded, Overlay, Project};
use spec_lang_cache::Store;
use spec_lang_ir::*;
use spec_lang_mutate::{Mutant, Op, changes};
use spec_lang_testing::{Allowance, Config, Survey};
use spec_lang_types::Checked;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

/// So many mistakes are tried before it is seen whether there are steps left for more.
const LOT: usize = 32;

/// After so many evaluation steps no more mistakes are tried.
const ENOUGH: u64 = 100_000_000;

/// What the checks of the program may take to notice one mistake.
const NOTICE: Allowance = Allowance { together: 5_000_000, each: 1_000_000 };

/// Traces that one mistake is looked for on, and runs of a law over values; fewer where a trace takes long.
const TRACES: u32 = 40;
const FEW: u32 = 4;

/// What each guess catches.
#[derive(Default)]
pub(super) struct Weighed {
    pub(super) mistakes: Vec<Mutant>,
    /// By guess, the numbers of the mistakes that it catches.
    pub(super) caught: Vec<BTreeSet<usize>>,
    /// Those that a law of the program is false of on the same traces.
    pub(super) by_laws: BTreeSet<usize>,
    pub(super) tried: usize,
    pub(super) waiting: usize,
}

/// The program with one small mistake, and what is false in it.
struct Tried {
    caught: Vec<usize>,
    by_a_law: bool,
    spent: u64,
}

pub(super) struct Scales<'a> {
    pub(super) project: &'a Project,
    /// The program with the guesses in it that held.
    pub(super) scratch: &'a Scratch,
    pub(super) held: &'a [Held],
    /// The evaluation steps of a trace, about.
    pub(super) of_a_trace: u64,
    pub(super) config: Config,
    pub(super) store: &'a Store,
}

impl Scales<'_> {
    fn p(&self) -> &Program {
        &self.scratch.loaded.program.prog
    }

    /// The mistakes somebody could make in what the guesses speak of: in the rules and functions they ask first, then in
    /// what those lean on.
    fn mistakes(&self) -> Vec<Mutant> {
        let p = self.p();
        let mut direct: BTreeSet<DeclRef> = BTreeSet::new();
        for h in self.held {
            match &h.guess.asks {
                Asks::Values { of, .. } => direct.extend(of.iter().map(|f| DeclRef::Fn(*f))),
                _ => direct.extend(h.rules.iter().map(|r| DeclRef::Rule(*r))),
            }
        }
        let roots: Vec<DeclRef> = direct.iter().copied().collect();
        let is_own = |d: &DeclRef| p.module(p.info(*d).module).library.is_none();
        let reached = self.scratch.loaded.index().reached(&roots).into_iter().map(|e| e.r);
        let further: Vec<DeclRef> = reached.filter(|d| !direct.contains(d)).collect();
        // Which of two refusals somebody gets is nothing that a world or a value shows.
        let of = |d: DeclRef| changes(p, d).into_iter().filter(|m| m.op != Op::GuardOrder).enumerate();
        let mut out: Vec<(usize, bool, Mutant)> = Vec::new();
        for (decls, is_further) in [(roots, false), (further, true)] {
            out.extend(decls.into_iter().filter(is_own).flat_map(of).map(|(nth, m)| (nth, is_further, m)));
        }
        // One of each, then a second of each: where the steps do not reach for all, no guess waits for another's.
        out.sort_by_key(|(nth, is_further, _)| (*is_further, *nth));
        out.into_iter().map(|(_, _, m)| m).collect()
    }

    pub(super) fn weigh(&self) -> Weighed {
        let mistakes = self.mistakes();
        let mut out = Weighed { caught: vec![BTreeSet::new(); self.held.len()], ..Weighed::default() };
        let mut spent = 0;
        for lot in mistakes.chunks(LOT) {
            if spent > ENOUGH {
                break;
            }
            for tried in Trial::each(lot, self.config.jobs, |m| self.try_out(m)) {
                spent += tried.spent;
                for h in tried.caught {
                    out.caught[h].insert(out.tried);
                }
                if tried.by_a_law {
                    out.by_laws.insert(out.tried);
                }
                out.tried += 1;
            }
        }
        out.waiting = mistakes.len() - out.tried;
        out.mistakes = mistakes;
        out
    }

    /// So many traces for each mistake that a lot of them does not take more than all the steps there are.
    fn traces(&self) -> u32 {
        let of_a_lot = self.of_a_trace.saturating_mul(LOT as u64).max(1);
        u32::try_from(ENOUGH / of_a_lot).unwrap_or(TRACES).clamp(FEW, TRACES)
    }

    /// The texts with the mistake: it stands where it stood, for a guess comes behind all that is written.
    fn overlay(&self, m: &Mutant) -> Option<Overlay> {
        with_mistake(self.project, self.p(), &self.scratch.texts, m)
    }

    fn try_out(&self, m: &Mutant) -> Tried {
        let mut out = Tried { caught: Vec::new(), by_a_law: false, spent: self.loading() };
        let leaning = self.scratch.loaded.index().leaning_on(m.decl);
        let of = |h: usize| self.scratch.laws[h].filter(|l| leaning.contains(&DeclRef::Law(*l)));
        let touched: Vec<(usize, LawId)> = (0..self.held.len()).filter_map(|h| Some((h, of(h)?))).collect();
        if touched.is_empty() {
            return out;
        }
        let changed = self.overlay(m).and_then(|texts| self.project.check_known(&texts, self.store).ok());
        let Some(changed) = changed else { return out };
        let config =
            Config { jobs: 1, digests: false, verdict_only: true, traces: self.traces(), runs: TRACES, ..self.config };
        let is_of_values = |h: &usize| matches!(self.held[*h].guess.asks, Asks::Values { .. });
        let (values, traces): (Vec<_>, Vec<_>) = touched.into_iter().partition(|(h, _)| is_of_values(h));
        let laws: Vec<LawId> = values.iter().map(|(_, l)| *l).collect();
        let (holds, took) = hold(&changed.program, &laws, config);
        out.spent += took;
        let is_caught = |(_, verdict): &(_, Verdict)| *verdict == Verdict::False;
        out.caught.extend(values.iter().zip(holds).filter(is_caught).map(|((h, _), _)| *h));
        for home in traces.iter().map(|(h, _)| self.held[*h].guess.home).collect::<BTreeSet<_>>() {
            let here: Vec<(usize, LawId)> =
                traces.iter().copied().filter(|(h, _)| self.held[*h].guess.home == home).collect();
            self.on_traces(&changed, home, &here, config, &mut out);
        }
        out
    }

    /// Steps in whose time a program of this size is loaded, more or less.
    fn loading(&self) -> u64 {
        let p = self.p();
        20_000 + 4 * p.own().map(|d| p.info(d).span).map(|at| u64::from(at.hi - at.lo)).sum::<u64>()
    }

    fn on_traces(
        &self,
        changed: &Loaded<Checked>,
        home: ModuleId,
        here: &[(usize, LawId)],
        config: Config,
        out: &mut Tried,
    ) {
        let p = &changed.program.prog;
        let calls: BTreeSet<RuleId> =
            self.held.iter().filter(|h| h.guess.home == home).flat_map(|h| h.rules.iter().copied()).collect();
        let guesses: BTreeSet<LawId> = self.scratch.laws.iter().flatten().copied().collect();
        // The laws that the program has already, of the same rules.
        let is_own = |l: &LawId| !guesses.contains(l) && Survey::takes(p, *l);
        let own = (0..).map(LawId).take(p.laws.len()).filter(is_own).filter_map(|l| {
            let (_, traced) = p.law(l).trace()?;
            let rules: BTreeSet<RuleId> = traced.rules.iter().copied().filter(|r| calls.contains(r)).collect();
            (!rules.is_empty()).then_some((l, rules))
        });
        let own: Vec<(LawId, BTreeSet<RuleId>)> = own.collect();
        let mut laws: Vec<(LawId, &BTreeSet<RuleId>)> = here.iter().map(|(h, l)| (*l, &self.held[*h].rules)).collect();
        laws.extend(own.iter().map(|(l, rules)| (*l, rules)));
        let survey = Survey::of(&changed.program, &calls, &guesses, config, EACH);
        let seen = survey.look(0..config.traces, &asks(&causes(p, &calls), &laws));
        out.spent += seen.steps;
        let broken = seen.laws.iter().enumerate().filter(|(_, said)| said.is_broken());
        for (i, _) in broken {
            match here.get(i) {
                Some((h, _)) => out.caught.push(*h),
                None => out.by_a_law = true,
            }
        }
    }
}

/// `texts` with a mistake in what the program itself has written.
pub(super) fn with_mistake(project: &Project, p: &Program, texts: &Overlay, m: &Mutant) -> Option<Overlay> {
    let path = project.path_of(&p.sources.get(m.span.file)?.path)?;
    let text = project.texts(texts).get(&path)?.clone();
    let mut out = texts.clone();
    out.insert(path, Some(m.apply(&text)?));
    Some(out)
}

/// Whether the checks of the program notice a mistake. Asked for few, and each once.
pub(super) struct Noticing<'a> {
    trial: Trial<'a>,
    known: RefCell<BTreeMap<usize, Option<String>>>,
}

impl<'a> Noticing<'a> {
    /// The checks are tried less hard than by `test`: whoever says that none notices a mistake asks them in full.
    pub(super) fn of(project: &'a Project, base: &'a Loaded<Checked>, config: Config, store: &Store) -> Self {
        let config = Config { traces: TRACES, runs: TRACES, ..config };
        Noticing { trial: Trial::of(project, base, config, store), known: RefCell::default() }
    }

    /// The first check that notices each of these mistakes, where one does. A check that has not enough steps to tell
    /// counts as one.
    pub(super) fn look(&self, mistakes: &[Mutant], which: &BTreeSet<usize>) {
        let new: Vec<usize> = which.iter().copied().filter(|i| !self.known.borrow().contains_key(i)).collect();
        let found = Trial::each(&new, self.trial.jobs, {
            let trial = &self.trial;
            |i: &usize| by_check(trial, &mistakes[*i])
        });
        self.known.borrow_mut().extend(new.into_iter().zip(found));
    }

    pub(super) fn by(&self, i: usize) -> Option<String> {
        self.known.borrow().get(&i).cloned().flatten()
    }

    pub(super) fn is_new(&self, i: usize) -> bool {
        self.known.borrow().get(&i).is_some_and(Option::is_none)
    }
}

fn by_check(trial: &Trial<'_>, m: &Mutant) -> Option<String> {
    let changed = trial.load(m)?;
    let checks = trial.touched(&changed);
    let mut runs = trial.runs(&changed, trial.config, NOTICE);
    checks.into_iter().map(|c| runs.check(c)).find(is_red).map(|c| c.name)
}
